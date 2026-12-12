//! Running an upgrade: builds the new pack from a plan, in stages, and records each step in the manifest so it can
//! be resumed. The original pack is only ever read. Nothing here deletes anything except `rollback`, which removes
//! the new pack and only the new pack.
use super::{
    assets, fsx,
    manifest::{self, Copied, Download, Manifest, State, Status, WorldCopy, STAGES},
    plan::{ModVerdict, Options, Plan, Summary},
    preview::{self, LoaderBuild},
};
use crate::{
    backup,
    content::{self, Kind},
    download::{Progress, Report},
    install::{self, Record},
    loader, Core, Error, Result,
};
use futures::{future::BoxFuture, StreamExt};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, OnceLock},
};

const CANCELLED: &str = "Cancelled.";
pub const REPORT_FILE: &str = "upgrade-report.json";

pub fn is_cancel(e: &Error) -> bool {
    matches!(e, Error::Other(m) if m == CANCELLED)
}

/// The two things that need the internet beyond Modrinth, so tests can stand in for them.
pub trait Hooks: Send + Sync {
    fn loader_build<'a>(&'a self, core: &'a Core, loader: &'a str, target: &'a str) -> BoxFuture<'a, LoaderBuild>;
    fn install_game<'a>(&'a self, core: &'a Core, id: &'a str, report: &'a Report) -> BoxFuture<'a, Result<()>>;
}

pub struct Live;

impl Hooks for Live {
    fn loader_build<'a>(&'a self, core: &'a Core, loader_name: &'a str, target: &'a str) -> BoxFuture<'a, LoaderBuild> {
        Box::pin(async move {
            match loader::available(&core.http, loader_name, target).await {
                Ok(Some(v)) => LoaderBuild::Found(v),
                Ok(None) => LoaderBuild::None,
                Err(e) => LoaderBuild::Unknown(e.to_string()),
            }
        })
    }
    fn install_game<'a>(&'a self, core: &'a Core, id: &'a str, report: &'a Report) -> BoxFuture<'a, Result<()>> {
        Box::pin(core.install_game(id, report))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RunEvent {
    pub source_id: String,
    pub new_id: String,
    /// 0 to 7, an index into [`STAGES`].
    pub stage: usize,
    pub name: String,
    /// "running", "done", "failed", "cancelled" or "finished"
    pub state: String,
    pub done: u64,
    pub total: u64,
    pub message: String,
}

pub type Notify = Arc<dyn Fn(RunEvent) + Send + Sync>;

#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    pub id: String,
    pub target: String,
    #[serde(default)]
    pub options: Options,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Outcome {
    pub ready: usize,
    pub replaced: usize,
    pub added: usize,
    pub beta: usize,
    pub no_target: usize,
    pub bundled: usize,
    /// Jar files actually put in the new pack.
    pub installed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Skipped {
    pub title: String,
    pub verdict: ModVerdict,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TestLaunch {
    pub passed: bool,
    pub outcome: String,
    pub code: Option<i32>,
    pub secs: u64,
    pub log_tail: Vec<String>,
}

/// upgrade-report.json
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct UpgradeReport {
    pub schema: u32,
    pub generated_at: u64,
    pub source: super::plan::PackRef,
    pub new_pack: NewPack,
    /// The counts the preview showed.
    pub preview: Summary,
    /// What the run actually did.
    pub outcome: Outcome,
    pub counts_match_preview: bool,
    pub mods_skipped: Vec<Skipped>,
    pub copied: Copied,
    pub worlds: Vec<WorldCopy>,
    pub world_backup: Option<manifest::WorldBackup>,
    pub checks: Vec<Check>,
    pub warnings: Vec<String>,
    pub source_unchanged: bool,
    pub test_launch: Option<TestLaunch>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewPack {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunResult {
    pub new_id: String,
    /// "done" or "cancelled"
    pub status: String,
    pub report: Option<UpgradeReport>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Incomplete {
    pub new_id: String,
    pub name: String,
    pub source_id: String,
    pub target: String,
    /// Name of the stage it stopped in.
    pub stage: String,
    pub message: String,
}

/// One run per pack per data folder.
fn key(core: &Core, id: &str) -> String {
    format!("{}|{id}", core.dirs.root.display())
}

/// Upgrades running now, each with its cancel flag.
/// True while any pack upgrade is running.
pub fn busy() -> bool {
    !active().lock().unwrap().is_empty()
}

fn active() -> &'static Mutex<std::collections::HashMap<String, Arc<AtomicBool>>> {
    static A: OnceLock<Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
    A.get_or_init(Default::default)
}

/// Ask a running upgrade of this pack to stop. It stops between files and leaves the new pack marked incomplete.
pub fn cancel(core: &Core, id: &str) -> bool {
    active().lock().unwrap().get(&key(core, id)).map(|f| f.store(true, Ordering::SeqCst)).is_some()
}

/// Upgrades that stopped before the end, newest first. Includes ones left "running" by a crash.
pub fn incomplete(core: &Core) -> Vec<Incomplete> {
    unfinished(core, true)
}

/// `hide_running` leaves out upgrades that are running right now. A run looks for its own unfinished pack with it off.
fn unfinished(core: &Core, hide_running: bool) -> Vec<Incomplete> {
    let live: HashSet<String> = if hide_running { active().lock().unwrap().keys().cloned().collect() } else { HashSet::new() };
    core.instances
        .list()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| {
            let m = core.instances.dir(&i.id).ok().and_then(|d| manifest::load(&d))?;
            if m.status == Status::Done || live.contains(&key(core, &m.source_id)) {
                return None;
            }
            let at = m.stages.iter().position(|s| s.state != State::Done && s.state != State::Skipped).unwrap_or(0);
            let message = m.last_error.clone().unwrap_or_else(|| "Stopped before it finished.".into());
            Some(Incomplete { new_id: i.id, name: i.name, source_id: m.source_id, target: m.target, stage: STAGES[at].into(), message })
        })
        .collect()
}

/// Delete the pack an upgrade made. Refuses anything that is not an upgrade's new pack, so this can never be
/// pointed at the original. The original pack is not touched by this or by anything else here.
pub fn rollback(core: &Core, new_id: &str) -> Result<()> {
    let dir = core.instances.dir(new_id)?;
    let m = manifest::load(&dir).ok_or_else(|| Error::Other("That pack was not made by an upgrade, so Berger will not delete it from here.".into()))?;
    if m.new_id != new_id || m.source_id == new_id {
        return Err(Error::Other("That pack does not match its upgrade record, so Berger will not delete it from here.".into()));
    }
    if active().lock().unwrap().contains_key(&key(core, &m.source_id)) {
        return Err(Error::Other("That upgrade is still running. Cancel it first.".into()));
    }
    if core.running.lock().unwrap().contains_key(new_id) {
        return Err(Error::Other("That pack is running. Close the game first.".into()));
    }
    core.instances.delete(new_id)?;
    let _ = std::fs::remove_dir_all(core.dirs.root.join("upgrade-backups").join(new_id));
    Ok(())
}

pub(crate) fn free_bytes(path: &Path) -> Option<u64> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks.list().iter().filter(|d| path.starts_with(d.mount_point())).max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| d.available_space())
}

/// What the new pack needs on disk: the downloads, every copied file, and the worlds twice (backup and copy).
pub fn bytes_needed(plan: &Plan, game_files_missing: bool) -> u64 {
    let mods: u64 = plan.mods.iter().filter_map(|m| m.to.as_ref()).map(|b| b.size).sum();
    let copied: u64 = plan.resource_packs.iter().chain(&plan.shaders).map(|r| r.size).sum::<u64>() + plan.settings.iter().filter(|r| r.name != "Not copied").map(|r| r.size).sum::<u64>();
    let worlds: u64 = plan.worlds.iter().map(|r| r.size).sum();
    mods + copied + worlds * 2 + if game_files_missing { 600_000_000 } else { 0 }
}

struct Ctx<'a> {
    core: &'a Core,
    hooks: &'a dyn Hooks,
    notify: Notify,
    cancel: Arc<AtomicBool>,
    m: Arc<Mutex<Manifest>>,
    src: PathBuf,
}

impl Ctx<'_> {
    fn new_id(&self) -> String {
        self.m.lock().unwrap().new_id.clone()
    }
    fn new_dir(&self) -> Result<PathBuf> {
        self.core.instances.dir(&self.new_id())
    }
    fn plan(&self) -> Plan {
        self.m.lock().unwrap().plan.clone()
    }
    /// Save the manifest, once the new pack exists to hold it.
    fn commit(&self) -> Result<()> {
        let m = self.m.lock().unwrap().clone();
        if m.new_id.is_empty() {
            return Ok(());
        }
        manifest::save(&self.core.instances.dir(&m.new_id)?, &m)
    }
    fn emit(&self, stage: usize, state: &str, done: u64, total: u64, message: &str) {
        let m = self.m.lock().unwrap();
        (self.notify)(RunEvent { source_id: m.source_id.clone(), new_id: m.new_id.clone(), stage, name: STAGES[stage].into(), state: state.into(), done, total, message: message.into() });
    }
    fn set(&self, stage: usize, state: State, message: &str) -> Result<()> {
        self.m.lock().unwrap().stage(stage, state, message);
        self.commit()
    }
    fn check_cancel(&self) -> Result<()> {
        fsx::cancelled(&self.cancel)
    }

    // ---- 1. Create Instance ----
    fn create_instance(&self) -> Result<String> {
        if !self.new_id().is_empty() {
            return Ok("The new pack already exists.".into());
        }
        let plan = self.plan();
        let src = self.core.instances.get(&plan.source.id)?;
        let inst = self.core.instances.create(&plan.target.new_name, &plan.target.loader, &plan.target.mc_version)?;
        let dir = self.core.instances.dir(&inst.id)?;
        let mut i = inst.clone();
        i.notes = src.notes.clone();
        i.overrides = src.overrides.clone();
        i.mute_updates = src.mute_updates;
        if self.src.join("cover.jpg").is_file() && std::fs::copy(self.src.join("cover.jpg"), dir.join("cover.jpg")).is_ok() {
            i.cover = true;
        }
        self.core.instances.save(&i)?;
        let mut tags = src.tags.clone();
        tags.push("incomplete".into());
        self.core.instances.set_tags(&inst.id, tags)?;
        self.m.lock().unwrap().new_id = inst.id.clone();
        self.commit()?;
        Ok(format!("Created {}.", plan.target.new_name))
    }

    // ---- 2. Install Loader ----
    async fn install_loader(&self) -> Result<String> {
        let (id, plan) = (self.new_id(), self.plan());
        let mut inst = self.core.instances.get(&id)?;
        // Pin the build the preview reported, so what runs is what was shown.
        if plan.target.loader != "vanilla" {
            inst.loader_version = plan.target.loader_build.clone();
        }
        self.core.instances.save(&inst)?;
        let notify = self.notify.clone();
        let (source_id, nid) = (plan.source.id.clone(), id.clone());
        let report: Report = Arc::new(move |p: Progress| {
            notify(RunEvent { source_id: source_id.clone(), new_id: nid.clone(), stage: 2, name: STAGES[2].into(), state: "running".into(), done: p.done, total: p.total, message: p.stage });
        });
        self.hooks.install_game(self.core, &id, &report).await?;
        // The game files are in. The pack is not ready to play until the last stage says so.
        let mut inst = self.core.instances.get(&id)?;
        inst.ready = false;
        self.core.instances.save(&inst)?;
        Ok(format!("{} {} is installed.", plan.target.loader, plan.target.loader_build.clone().unwrap_or_else(|| plan.target.mc_version.clone())))
    }

    // ---- 3. Download Mods ----
    async fn download_mods(&self) -> Result<String> {
        let (id, plan) = (self.new_id(), self.plan());
        let dir = self.core.instances.dir(&id)?;
        let mods_dir = dir.join(Kind::Mod.dir());
        std::fs::create_dir_all(&mods_dir)?;

        {
            let mut m = self.m.lock().unwrap();
            if m.downloads.is_empty() {
                let mut used: HashSet<String> = HashSet::new();
                for row in plan.mods.iter().filter(|r| matches!(r.verdict, ModVerdict::Ready | ModVerdict::Replaced | ModVerdict::Added)) {
                    let Some(b) = &row.to else { continue };
                    if b.sha512.is_empty() {
                        return Err(Error::Other(format!("Modrinth gave no checksum for {}, so Berger will not download it.", row.title)));
                    }
                    let mut name = content::safe_name(&b.file_name)?.to_owned();
                    if !used.insert(name.to_lowercase()) {
                        name = format!("{}-{name}", b.version_id);
                        used.insert(name.to_lowercase());
                    }
                    let file = if row.enabled { name } else { format!("{name}.disabled") };
                    m.downloads.push(Download { file, project_id: row.project_id.clone().unwrap_or_default(), version_id: b.version_id.clone(), title: row.title.clone(), version_number: b.version_number.clone(), url: b.url.clone(), sha512: b.sha512.to_lowercase(), size: b.size, state: State::Pending, error: None });
                }
            }
            // A run that stopped halfway retries whatever was not finished.
            for d in m.downloads.iter_mut().filter(|d| d.state != State::Done) {
                d.state = State::Pending;
                d.error = None;
            }
        }
        self.commit()?;

        let total = self.m.lock().unwrap().downloads.len() as u64;
        let todo: Vec<usize> = { let m = self.m.lock().unwrap(); (0..m.downloads.len()).filter(|i| m.downloads[*i].state != State::Done).collect() };
        let parallel = (self.core.settings.get().max_downloads as usize).clamp(4, 8);
        let done = std::sync::atomic::AtomicU64::new(total - todo.len() as u64);
        self.emit(3, "running", done.load(Ordering::SeqCst), total, "Downloading mods");
        let results: Vec<Result<()>> = futures::stream::iter(todo)
            .map(|i| {
                let (mods_dir, done) = (&mods_dir, &done);
                async move {
                    self.check_cancel()?;
                    let d = self.m.lock().unwrap().downloads[i].clone();
                    let outcome = fetch_verified(&self.core.http, &d, &mods_dir.join(&d.file), &self.core.dirs.tmp()).await;
                    {
                        let mut m = self.m.lock().unwrap();
                        match &outcome {
                            Ok(()) => m.downloads[i].state = State::Done,
                            Err(e) => {
                                m.downloads[i].state = State::Failed;
                                m.downloads[i].error = Some(e.to_string());
                            }
                        }
                    }
                    self.commit()?;
                    self.emit(3, "running", done.fetch_add(1, Ordering::SeqCst) + 1, total, &d.title);
                    Ok(())
                }
            })
            .buffer_unordered(parallel)
            .collect()
            .await;
        for r in results {
            r?;
        }
        let failed: Vec<String> = self.m.lock().unwrap().downloads.iter().filter(|d| d.state == State::Failed).map(|d| format!("{} ({})", d.title, d.error.clone().unwrap_or_default())).collect();
        if !failed.is_empty() {
            return Err(Error::Other(format!("{} of {total} mods could not be downloaded: {}. Run the upgrade again to retry just those.", failed.len(), failed.join("; "))));
        }

        // So update checks, the Mods tab and Audit know where each file came from.
        let records: Vec<Record> = self.m.lock().unwrap().downloads.iter().map(|d| Record { project_id: d.project_id.clone(), version_id: d.version_id.clone(), title: d.title.clone(), version_number: d.version_number.clone(), file: d.file.trim_end_matches(".disabled").to_owned(), kind: Kind::Mod, icon: None }).collect();
        install::save(&dir, &records)?;
        Ok(format!("{total} mods downloaded and checked."))
    }

    // ---- 4. Copy Assets ----
    async fn copy_assets(&self) -> Result<String> {
        let (dir, plan) = (self.new_dir()?, self.plan());
        let (src, tmp, cancel) = (self.src.clone(), self.core.dirs.tmp(), self.cancel.clone());
        let dv = plan.target.data_version.or_else(|| data_version_from_jar(&self.core.dirs.version_jar(&plan.target.mc_version)));
        let copied = tokio::task::spawn_blocking(move || -> Result<Copied> {
            let mut c = Copied::default();
            let top = |name: &str| assets::entries(&src.join(name));
            for (name, count) in [("resourcepacks", 0usize), ("shaderpacks", 1)] {
                for (n, p, is_dir) in top(name) {
                    if is_dir { fsx::copy_tree(&p, &dir.join(name).join(&n), &tmp, &cancel)?; } else { fsx::copy_file(&p, &dir.join(name).join(&n), &tmp)?; }
                    if count == 0 { c.resource_packs += 1 } else { c.shaders += 1 }
                }
            }
            if src.join("config").is_dir() {
                c.config_files = fsx::copy_tree(&src.join("config"), &dir.join("config"), &tmp, &cancel)?.0;
            }
            for (n, p, is_dir) in assets::entries(&src) {
                if assets::HANDLED.contains(&n.as_str()) || assets::LEFT_BEHIND.iter().any(|(l, _)| *l == n) || assets::OWN.contains(&n.as_str()) {
                    continue;
                }
                if is_dir { fsx::copy_tree(&p, &dir.join(&n), &tmp, &cancel)?; } else { fsx::copy_file(&p, &dir.join(&n), &tmp)?; }
                c.other_entries += 1;
            }
            if src.join("servers.dat").is_file() {
                fsx::copy_file(&src.join("servers.dat"), &dir.join("servers.dat"), &tmp)?;
                c.servers_dat = true;
            }
            if let Ok(text) = std::fs::read_to_string(src.join("options.txt")) {
                let out = match dv {
                    Some(v) => fsx::set_options_version(&text, v),
                    None => {
                        c.warnings.push("options.txt was copied with its old version: line, because the new version's data version could not be found.".into());
                        text
                    }
                };
                std::fs::write(dir.join("options.txt"), out)?;
                c.options_txt = true;
            }
            Ok(c)
        })
        .await
        .map_err(|e| Error::Other(e.to_string()))??;
        let msg = format!("{} resource packs, {} shader packs, {} config files copied.", copied.resource_packs, copied.shaders, copied.config_files);
        self.m.lock().unwrap().copied = Some(copied);
        Ok(msg)
    }

    // ---- 5. Backup & Copy Worlds ----
    async fn worlds(&self) -> Result<(State, String)> {
        let (id, dir) = (self.new_id(), self.new_dir()?);
        let names: Vec<String> = assets::entries(&self.src.join("saves")).into_iter().filter(|e| e.2).map(|e| e.0).collect();
        if names.is_empty() {
            return Ok((State::Skipped, "No worlds to copy.".into()));
        }
        let (tmp, cancel) = (self.core.dirs.tmp(), self.cancel.clone());
        // 1. A full backup that has been read back and checked. Nothing is copied unless this passes.
        let existing = self.m.lock().unwrap().backup.clone().filter(|b| b.verified && Path::new(&b.path).is_file() && fsx::sha512_file(Path::new(&b.path)).is_ok_and(|h| h == b.sha512));
        let backup = match existing {
            Some(b) => b,
            None => {
                let started = self.m.lock().unwrap().started;
                let dest = self.core.dirs.root.join("upgrade-backups").join(&id).join(format!("worlds-{started}.zip"));
                let (saves, n2, d2, t2, c2) = (self.src.join("saves"), names.clone(), dest, tmp.clone(), cancel.clone());
                self.emit(5, "running", 0, 2, "Backing up worlds");
                let b = tokio::task::spawn_blocking(move || {
                    if let Some(p) = d2.parent() {
                        std::fs::create_dir_all(p)?;
                    }
                    fsx::backup_worlds(&saves, &n2, &d2, &t2, &c2)
                })
                .await
                .map_err(|e| Error::Other(e.to_string()))??;
                self.m.lock().unwrap().backup = Some(b.clone());
                self.commit()?;
                b
            }
        };
        if !backup.verified {
            return Err(Error::Other("The world backup was not verified, so no world was copied.".into()));
        }
        // 2. Only now are world files written.
        self.emit(5, "running", 1, 2, "Copying worlds");
        let (src, c2) = (self.src.join("saves"), cancel);
        let copies = tokio::task::spawn_blocking(move || -> Result<Vec<WorldCopy>> {
            names.iter().map(|n| fsx::copy_tree(&src.join(n), &dir.join("saves").join(n), &tmp, &c2).map(|(files, bytes)| WorldCopy { name: n.clone(), files, bytes })).collect()
        })
        .await
        .map_err(|e| Error::Other(e.to_string()))??;
        let msg = format!("{} worlds backed up ({} files, checked) and copied.", copies.len(), backup.files);
        self.m.lock().unwrap().worlds = copies;
        Ok((State::Done, msg))
    }

    // ---- 6. Verify & Health Check ----
    async fn verify(&self) -> Result<String> {
        let (id, dir) = (self.new_id(), self.new_dir()?);
        let m = self.m.lock().unwrap().clone();
        let plan = m.plan.clone();
        let (src, new) = (self.src.clone(), dir.clone());
        let (downloads, copied, worlds, backup, fingerprint) = (m.downloads.clone(), m.copied.clone().unwrap_or_default(), m.worlds.clone(), m.backup.clone(), m.source_fingerprint.clone());
        let (worlds_in, backup_in) = (worlds.clone(), backup.clone());
        let dv = plan.target.data_version;
        let version_json = self.core.instances.get(&id).ok().and_then(|i| i.version_id).map(|v| self.core.dirs.version_json(&v));

        let checks = tokio::task::spawn_blocking(move || {
            let mut out: Vec<Check> = vec![];
            let mut add = |name: &str, ok: bool, detail: String| out.push(Check { name: name.into(), ok, detail });

            let bad: Vec<&str> = downloads.iter().filter(|d| !fsx::sha512_file(&new.join("mods").join(&d.file)).is_ok_and(|h| h == d.sha512)).map(|d| d.file.as_str()).collect();
            add("Every mod matches its checksum", bad.is_empty(), if bad.is_empty() { format!("{} files", downloads.len()) } else { format!("Wrong or missing: {}", bad.join(", ")) });

            let recorded = install::load(&new).len();
            add("Mods are recorded for update checks", recorded == downloads.len(), format!("{recorded} records"));

            let mut missing = 0usize;
            let mut total = 0usize;
            for sub in ["resourcepacks", "shaderpacks", "config"] {
                for (rel, size) in fsx::files(&src.join(sub)) {
                    total += 1;
                    if !std::fs::metadata(new.join(sub).join(&rel)).is_ok_and(|m| m.len() == size) {
                        missing += 1;
                    }
                }
            }
            add("Resource packs, shaders and config copied", missing == 0, format!("{} of {total} files present", total - missing));

            let mut world_problems = vec![];
            for w in &worlds_in {
                let (a, b) = (fsx::files(&src.join("saves").join(&w.name)), fsx::files(&new.join("saves").join(&w.name)));
                if a != b {
                    world_problems.push(w.name.clone());
                }
            }
            add("Worlds match the originals", world_problems.is_empty(), if world_problems.is_empty() { format!("{} worlds, every file and size", worlds_in.len()) } else { format!("Different: {}", world_problems.join(", ")) });

            if !worlds_in.is_empty() {
                let ok = backup_in.as_ref().is_some_and(|b| b.verified && fsx::sha512_file(Path::new(&b.path)).is_ok_and(|h| h == b.sha512));
                add("World backup is intact", ok, backup_in.as_ref().map(|b| format!("{} files in {}", b.files, b.path)).unwrap_or_else(|| "No backup recorded".into()));
            }
            if let Some(v) = dv {
                let text = std::fs::read_to_string(new.join("options.txt"));
                if copied.options_txt {
                    add("options.txt names the new version", text.as_ref().is_ok_and(|t| t.lines().any(|l| l == format!("version:{v}"))), format!("version:{v}"));
                }
            }
            if copied.servers_dat {
                add("Server list copied unchanged", std::fs::read(src.join("servers.dat")).ok() == std::fs::read(new.join("servers.dat")).ok(), "servers.dat".into());
            }
            add("Game files are installed", version_json.as_ref().is_some_and(|p| p.is_file()), version_json.map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|| "No version file".into()));
            add("The original pack was not changed", fsx::fingerprint(&src) == fingerprint, "Compared every file's name, size and time with how it was at the start".into());
            out
        })
        .await
        .map_err(|e| Error::Other(e.to_string()))?;

        let outcome = outcome_of(&plan);
        let summary = plan.summary.clone();
        let counts_match = outcome.ready == summary.ready && outcome.replaced == summary.replaced && outcome.added == summary.added && outcome.beta == summary.beta && outcome.no_target == summary.no_target && outcome.bundled == summary.bundled && outcome.installed == m.downloads.len() && m.downloads.iter().all(|d| d.state == State::Done);
        let mut warnings = copied.warnings.clone();
        if plan.problem_count() > 0 {
            warnings.push(format!("{} items were flagged Problem in the preview and were copied anyway. Check them before playing.", plan.problem_count()));
        }
        let skipped: Vec<Skipped> = plan.mods.iter().filter(|r| matches!(r.verdict, ModVerdict::NoTarget | ModVerdict::Beta) && r.nested_in.is_none()).map(|r| Skipped { title: r.title.clone(), verdict: r.verdict, reason: r.reason.clone() }).collect();
        let all_ok = checks.iter().all(|c| c.ok);
        let report = UpgradeReport {
            schema: 1,
            generated_at: crate::auth::now(),
            source: plan.source.clone(),
            new_pack: NewPack { id: id.clone(), name: plan.target.new_name.clone() },
            preview: summary,
            outcome,
            counts_match_preview: counts_match,
            mods_skipped: skipped,
            copied,
            worlds,
            world_backup: backup,
            source_unchanged: checks.iter().any(|c| c.name == "The original pack was not changed" && c.ok),
            checks,
            warnings,
            test_launch: None,
        };
        std::fs::write(dir.join(REPORT_FILE), serde_json::to_vec_pretty(&report)?)?;
        if !all_ok || !counts_match {
            let n = report.checks.iter().filter(|c| !c.ok).count();
            return Err(Error::Other(if all_ok { "What was installed does not match the preview's counts. See upgrade-report.json.".into() } else { format!("The health check found {n} {}. See upgrade-report.json in the new pack.", if n == 1 { "problem" } else { "problems" }) }));
        }
        // Everything checked out: the new pack is playable.
        let mut inst = self.core.instances.get(&id)?;
        inst.ready = true;
        self.core.instances.save(&inst)?;
        let tags: Vec<String> = inst.tags.iter().filter(|t| *t != "incomplete").cloned().chain(std::iter::once("upgraded".to_string())).collect();
        self.core.instances.set_tags(&id, tags)?;
        Ok(format!("{} checks passed.", report.checks.len()))
    }
}

impl Plan {
    fn problem_count(&self) -> usize {
        self.summary.problem
    }
}

fn outcome_of(plan: &Plan) -> Outcome {
    let n = |v: ModVerdict| plan.mods.iter().filter(|m| m.verdict == v && m.nested_in.is_none() && true).count();
    Outcome {
        ready: n(ModVerdict::Ready),
        replaced: n(ModVerdict::Replaced),
        added: n(ModVerdict::Added),
        beta: n(ModVerdict::Beta),
        no_target: n(ModVerdict::NoTarget),
        bundled: plan.mods.iter().filter(|m| m.nested_in.is_some()).count(),
        installed: plan.mods.iter().filter(|m| matches!(m.verdict, ModVerdict::Ready | ModVerdict::Replaced | ModVerdict::Added) && m.to.is_some()).count(),
    }
}

/// Download one file, check its SHA-512, and only then move it into place. A file already there that matches is kept.
async fn fetch_verified(http: &reqwest::Client, d: &Download, dest: &Path, tmp: &Path) -> Result<()> {
    if dest.is_file() && fsx::sha512_file(dest).is_ok_and(|h| h == d.sha512) {
        return Ok(());
    }
    let mut last = Error::Other("download failed".into());
    for _ in 0..3 {
        match http.get(&d.url).send().await.and_then(|r| r.error_for_status()) {
            Ok(res) => match res.bytes().await {
                Ok(bytes) => {
                    let got: String = Sha512::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
                    if got != d.sha512 {
                        last = Error::Other(format!("checksum mismatch (expected {}..., got {}...)", &d.sha512[..12.min(d.sha512.len())], &got[..12]));
                        continue;
                    }
                    tokio::fs::create_dir_all(tmp).await?;
                    let part = tmp.join(format!("{}-{}.part", std::process::id(), d.version_id));
                    tokio::fs::write(&part, &bytes).await?;
                    fsx::place(&part, dest)?;
                    return Ok(());
                }
                Err(e) => last = e.into(),
            },
            Err(e) => last = e.into(),
        }
    }
    Err(last)
}

/// The data version a game jar reports, from the `world_version` in its version.json.
pub fn data_version_from_jar(jar: &Path) -> Option<u32> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
    let mut text = String::new();
    z.by_name("version.json").ok()?.take(1 << 20).read_to_string(&mut text).ok()?;
    serde_json::from_str::<serde_json::Value>(&text).ok()?["world_version"].as_u64().map(|n| n as u32)
}

/// Run (or resume) an upgrade. Stages 1 to 7 happen here. Returns `cancelled` if `cancel` was set.
pub async fn run(core: &Core, hooks: &dyn Hooks, req: Request, notify: Notify, cancel: Arc<AtomicBool>) -> Result<RunResult> {
    {
        let mut a = active().lock().unwrap();
        if a.contains_key(&key(core, &req.id)) {
            return Err(Error::Other("This pack is already being upgraded.".into()));
        }
        a.insert(key(core, &req.id), cancel.clone());
    }
    let out = run_inner(core, hooks, &req, notify, cancel).await;
    active().lock().unwrap().remove(&key(core, &req.id));
    out
}

async fn run_inner(core: &Core, hooks: &dyn Hooks, req: &Request, notify: Notify, cancel: Arc<AtomicBool>) -> Result<RunResult> {
    let src = core.instances.dir(&req.id)?;
    let say = |m: &Manifest, stage: usize, state: &str, message: &str| notify(RunEvent { source_id: req.id.clone(), new_id: m.new_id.clone(), stage, name: STAGES[stage].into(), state: state.into(), done: 0, total: 0, message: message.into() });

    // ---- 0. Preflight ----
    let resumable = unfinished(core, false).into_iter().find(|i| i.source_id == req.id && i.target == req.target);
    let (manifest, resumed) = match resumable {
        Some(i) => {
            let dir = core.instances.dir(&i.new_id)?;
            let mut m = manifest::load(&dir).ok_or_else(|| Error::Other("The unfinished pack's record is damaged. Delete the pack and start again.".into()))?;
            if fsx::fingerprint(&src) != m.source_fingerprint {
                return Err(Error::Other(format!("{} changed since this upgrade started, so it cannot be safely resumed. Delete the unfinished pack and start again.", m.plan.source.name)));
            }
            // Writing into a pack that already has content: back it up first.
            let _ = backup::create(&dir, "before resuming upgrade", core.settings.get().max_backups, false);
            m.status = Status::Running;
            m.last_error = None;
            (m, true)
        }
        None => {
            if core.running.lock().unwrap().contains_key(&req.id) {
                return Err(Error::Other("Close the game first. Berger will not copy a pack while it is running.".into()));
            }
            let progress = |s: &str| notify(RunEvent { source_id: req.id.clone(), new_id: String::new(), stage: 0, name: STAGES[0].into(), state: "running".into(), done: 0, total: 0, message: s.into() });
            let build = hooks.loader_build(core, &core.instances.get(&req.id)?.loader, &req.target).await;
            let plan = preview::preview_with(core, &req.id, &req.target, req.options.clone(), build, &progress).await?;
            if !plan.target.loader_ok {
                return Err(Error::Other(format!("{} has no build for Minecraft {} yet, so the pack cannot be upgraded to it.", plan.target.loader, req.target)));
            }
            let need = bytes_needed(&plan, !core.dirs.version_jar(&req.target).exists());
            if let Some(free) = free_bytes(&core.dirs.root) {
                if free < need {
                    return Err(Error::Other(format!("Not enough disk space: the new pack needs about {} MB and {} MB is free.", need / 1_000_000, free / 1_000_000)));
                }
            }
            (Manifest::new(&req.id, plan, fsx::fingerprint(&src)), false)
        }
    };
    let ctx = Ctx { core, hooks, notify: notify.clone(), cancel, m: Arc::new(Mutex::new(manifest)), src };
    if resumed {
        ctx.commit()?;
    }
    ctx.m.lock().unwrap().stage(0, State::Done, if resumed { "Resumed. The original pack is unchanged." } else { "Checked." });
    ctx.emit(0, "done", 0, 0, "Preflight passed");

    for stage in 1..=6usize {
        let st = ctx.m.lock().unwrap().stages[stage].state;
        // On a resume, finished stages are not repeated. The health check always runs again.
        if resumed && (st == State::Skipped || (st == State::Done && stage != 6)) {
            continue;
        }
        let cancelled_now = ctx.check_cancel();
        let step = async {
            cancelled_now?;
            ctx.set(stage, State::Running, "")?;
            ctx.emit(stage, "running", 0, 0, "");
            let r: Result<(State, String)> = match stage {
                1 => ctx.create_instance().map(|m| (State::Done, m)),
                2 => ctx.install_loader().await.map(|m| (State::Done, m)),
                3 => ctx.download_mods().await.map(|m| (State::Done, m)),
                4 => ctx.copy_assets().await.map(|m| (State::Done, m)),
                5 => ctx.worlds().await,
                _ => ctx.verify().await.map(|m| (State::Done, m)),
            };
            r
        };
        match step.await {
            Ok((state, msg)) => {
                ctx.set(stage, state, &msg)?;
                ctx.emit(stage, "done", 0, 0, &msg);
            }
            Err(e) => {
                let cancelled = is_cancel(&e);
                {
                    let mut m = ctx.m.lock().unwrap();
                    m.stage(stage, if cancelled { State::Pending } else { State::Failed }, &e.to_string());
                    m.status = Status::Incomplete;
                    m.last_error = Some(e.to_string());
                }
                let _ = ctx.commit();
                let snapshot = ctx.m.lock().unwrap().clone();
                say(&snapshot, stage, if cancelled { "cancelled" } else { "failed" }, &e.to_string());
                return if cancelled { Ok(RunResult { new_id: snapshot.new_id, status: "cancelled".into(), report: None }) } else { Err(e) };
            }
        }
    }

    {
        let mut m = ctx.m.lock().unwrap();
        m.stage(7, State::Skipped, "Not requested.");
        m.status = Status::Done;
        m.finished = Some(crate::auth::now());
    }
    ctx.commit()?;
    let dir = ctx.new_dir()?;
    let report: UpgradeReport = serde_json::from_slice(&std::fs::read(dir.join(REPORT_FILE))?)?;
    let snapshot = ctx.m.lock().unwrap().clone();
    say(&snapshot, 7, "finished", "Upgrade finished");
    Ok(RunResult { new_id: snapshot.new_id, status: "done".into(), report: Some(report) })
}

/// Decide a test launch from what happened: the game must still be running when the time is up.
pub fn judge_launch(exit: Option<(Option<i32>, u64)>, window_secs: u64) -> (bool, String) {
    match exit {
        None => (true, format!("The game was still running after {window_secs} seconds.")),
        Some((code, secs)) => (false, format!("The game closed after {secs} seconds{}.", code.map(|c| format!(" with code {c}")).unwrap_or_default())),
    }
}

/// Start the new pack for up to `secs` seconds, stop it, and add the result to upgrade-report.json.
pub async fn test_launch(core: &Arc<Core>, new_id: &str, account: Option<&str>, secs: u64) -> Result<TestLaunch> {
    use crate::play::GameEvent;
    let dir = core.instances.dir(new_id)?;
    let mut report: UpgradeReport = serde_json::from_slice(&std::fs::read(dir.join(REPORT_FILE)).map_err(|_| Error::Other("There is no upgrade report for this pack, so it was not made by a finished upgrade.".into()))?)?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Option<(Option<i32>, u64)>>();
    let tail: Arc<Mutex<Vec<String>>> = Default::default();
    let tail2 = tail.clone();
    let events: crate::play::Events = Arc::new(move |e| match e {
        GameEvent::Log(l) => {
            let mut t = tail2.lock().unwrap();
            t.push(l);
            let n = t.len();
            if n > 40 {
                t.drain(..n - 40);
            }
        }
        GameEvent::Exit { code, secs } => {
            let _ = tx.send(Some((code, secs)));
        }
    });
    core.launch(new_id, account, events).await?;
    let exit = tokio::select! {
        e = rx.recv() => e.flatten(),
        _ = tokio::time::sleep(std::time::Duration::from_secs(secs)) => None,
    };
    if exit.is_none() {
        core.kill(new_id);
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), rx.recv()).await;
    }
    let (passed, outcome) = judge_launch(exit, secs);
    let result = TestLaunch { passed, outcome, code: exit.and_then(|e| e.0), secs: exit.map(|e| e.1).unwrap_or(secs), log_tail: tail.lock().unwrap().clone() };
    report.test_launch = Some(result.clone());
    std::fs::write(dir.join(REPORT_FILE), serde_json::to_vec_pretty(&report)?)?;
    if let Some(mut m) = manifest::load(&dir) {
        m.stage(7, State::Done, &result.outcome);
        let _ = manifest::save(&dir, &m);
    }
    Ok(result)
}
