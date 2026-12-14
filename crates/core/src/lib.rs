//! Berger Launcher core. No UI code lives here, so it is easy to test.

pub mod appupdate;
pub mod audit;
pub mod auth;
pub mod backup;
pub mod content;
pub mod cover;
pub mod datamove;
pub mod download;
pub mod framecost;
pub mod gamesync;
pub mod files;
pub mod game;
pub mod hardware;
pub mod health;
pub mod importer;
pub mod install;
pub mod instance;
pub mod java;
pub mod launch;
pub mod layout;
pub mod logs;
pub mod loader;
pub mod minecraft;
pub mod modrinth;
pub mod mojang;
pub mod modpack;
pub mod mrpack;
pub mod play;
pub mod presence;
pub mod quickplay;
pub mod screens;
pub mod sessions;
pub mod settings;
pub mod skinlib;
pub mod server;
pub mod speedup;
pub mod share;
pub mod upgrade;
pub mod storage;
pub mod usage;
pub mod wallpaper;

use std::path::{Path, PathBuf};

/// One error type for the whole core. The UI only ever sees its text.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network: {0}")]
    Http(#[from] reqwest::Error),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
    #[error("data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// User agent sent to Modrinth. They ask for a unique one that names the app.
pub const USER_AGENT: &str = concat!(
    "schelleyturner-blip/berger-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (github.com/schelleyturner-blip/berger-launcher)"
);

/// Where Berger keeps its data (packs, game files, settings) on this computer.
pub fn data_dir() -> PathBuf {
    datamove::location(&default_data_dir())
}

/// The folder Berger uses unless the person moved it. It also holds the note about where it moved to.
pub fn default_data_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "berger-launcher")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("berger-data"))
}

/// Everything the app needs, built once at startup.
/// Where the big play button takes you.
#[derive(Debug, Clone, serde::Serialize)]
pub struct JumpBack {
    pub pack_id: String,
    pub pack_name: String,
    /// "world", "server" or "pack".
    pub kind: String,
    pub name: String,
    pub label: String,
}

pub struct Core {
    pub dirs: layout::Dirs,
    pub http: reqwest::Client,
    pub instances: instance::Store,
    pub modrinth: modrinth::Modrinth,
    pub mojang: mojang::Mojang,
    pub settings: settings::Store,
    pub accounts: auth::Store,
    /// Packs whose game is running right now, each with a way to stop it.
    pub(crate) running: std::sync::Mutex<std::collections::HashMap<String, tokio::sync::oneshot::Sender<()>>>,
    /// Talks to Discord, if the person turned that on.
    pub presence: presence::Presence,
}

impl Core {
    pub fn new() -> Result<Self> {
        Self::at(data_dir())
    }

    pub fn at(root: PathBuf) -> Result<Self> {
        let dirs = layout::Dirs::new(root);
        // Packs used to live in "instances". Move them to "profiles" the first time.
        let old = dirs.root.join("instances");
        if old.is_dir() && !dirs.profiles().exists() {
            std::fs::rename(&old, dirs.profiles())?;
        }
        // Anything left here is a half-written file from a run that was interrupted.
        let _ = std::fs::remove_dir_all(dirs.tmp());
        let http = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
        let core = Self {
            instances: instance::Store::open(dirs.profiles())?,
            modrinth: modrinth::Modrinth::new(http.clone()),
            mojang: mojang::Mojang::new(http.clone()),
            settings: settings::Store::open(dirs.settings_file()),
            accounts: auth::Store::open(dirs.root.join("accounts.json")),
            running: Default::default(),
            presence: Default::default(),
            http,
            dirs,
        };
        // A benchmark copy left behind by a crash is only ever Berger's own scratch pack.
        framecost::bench::sweep_scratch(&core);
        Ok(core)
    }

    /// Download everything a pack needs, then mark it ready.
    pub async fn install_game(&self, id: &str, report: &download::Report) -> Result<()> {
        let mut inst = self.instances.get(id)?;
        let parallel = self.settings.get().max_downloads as usize;
        let done = game::install(&self.http, &self.dirs, &inst, parallel, report).await?;
        inst.version_id = Some(done.version_id);
        inst.loader_version = done.loader_version;
        inst.ready = true;
        self.instances.save(&inst)
    }

    /// What installing this would add, including what it needs. Writes nothing.
    pub async fn plan_install(&self, id: &str, project: &str, kind: content::Kind) -> Result<Vec<install::Planned>> {
        let inst = self.instances.get(id)?;
        let dir = self.instances.dir(id)?;
        install::plan_project(&self.modrinth, &inst, &dir, project, kind).await
    }

    /// Install a Modrinth project (and its required mods) into a pack.
    pub async fn install_project(&self, id: &str, project: &str, kind: content::Kind) -> Result<Vec<install::Record>> {
        let inst = self.instances.get(id)?;
        let dir = self.instances.dir(id)?;
        self.snapshot(id, "before install");
        install::install_project(&self.modrinth, &self.http, &inst, &dir, project, kind).await
    }

    /// What Berger knows about each installed project: name, version and file.
    pub fn records(&self, id: &str) -> Result<Vec<install::Record>> {
        let dir = self.instances.dir(id)?;
        Ok(install::load(&dir).into_iter().filter(|r| install::on_disk(&dir, r).is_some()).collect())
    }

    /// Records with their pictures. Packs made before pictures were kept get them filled in here, in one request, then saved.
    pub async fn records_with_icons(&self, id: &str) -> Result<Vec<install::Record>> {
        let dir = self.instances.dir(id)?;
        // A failed lookup just means no pictures this time. The list still works.
        let _ = install::track_packs(&self.modrinth, &dir).await;
        let mut all = install::load(&dir);
        let missing: Vec<String> = all.iter().filter(|r| r.icon.is_none()).map(|r| r.project_id.clone()).collect::<std::collections::HashSet<_>>().into_iter().collect();
        if !missing.is_empty() {
            let mut icons = std::collections::HashMap::new();
            for part in missing.chunks(100) {
                // A failed lookup just means no pictures this time. The list still works.
                for p in self.modrinth.projects(part).await.unwrap_or_default() {
                    if let Some(u) = install::icon_of(&p.icon_url) {
                        icons.insert(p.id, u);
                    }
                }
            }
            let mut changed = false;
            for r in all.iter_mut().filter(|r| r.icon.is_none()) {
                if let Some(u) = icons.get(&r.project_id) {
                    r.icon = Some(u.clone());
                    changed = true;
                }
            }
            if changed {
                install::save(&dir, &all)?;
            }
        }
        Ok(all.into_iter().filter(|r| install::on_disk(&dir, r).is_some()).collect())
    }

    pub fn installed_projects(&self, id: &str) -> Result<Vec<String>> {
        Ok(install::installed_ids(&self.instances.dir(id)?))
    }

    pub fn add_files(&self, id: &str, paths: &[PathBuf]) -> Result<Vec<content::Added>> {
        self.snapshot(id, "before adding files");
        Ok(content::add_many(&self.instances.dir(id)?, paths))
    }

    pub fn list_content(&self, id: &str, kind: content::Kind) -> Result<Vec<content::Item>> {
        content::list(&self.instances.dir(id)?, kind)
    }

    pub fn toggle_content(&self, id: &str, kind: content::Kind, name: &str) -> Result<String> {
        content::toggle(&self.instances.dir(id)?, kind, name)
    }

    pub fn remove_content(&self, id: &str, kind: content::Kind, name: &str) -> Result<()> {
        if kind == content::Kind::Mod {
            self.snapshot(id, "before removing a mod");
        }
        content::remove(&self.instances.dir(id)?, kind, name)
    }

    /// A folder inside a pack that the UI may open. `sub` must be one of the pack's own folders.
    pub fn pack_folder(&self, id: &str, sub: Option<&str>) -> Result<PathBuf> {
        let dir = self.instances.dir(id)?;
        match sub {
            None | Some("") => Ok(dir),
            Some(s) if instance::FOLDERS.contains(&s) => Ok(dir.join(s)),
            Some(s) => Err(Error::Other(format!("Unknown folder: {s}"))),
        }
    }

    /// Make a pack. With `shared`, its mods folder is a link to a folder other packs can use too.
    pub fn create_instance(&self, name: &str, loader: &str, mc: &str, shared: Option<&str>) -> Result<instance::Instance> {
        let mut inst = self.instances.create(name, loader, mc)?;
        if let Some(s) = shared.map(str::trim).filter(|s| !s.is_empty()) {
            let slug: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
            let slug = slug.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
            let linked = if slug.is_empty() { Err(Error::Other("Name the shared folder using letters or numbers".into())) } else { instance::link_mods(&self.instances.dir(&inst.id)?, &self.dirs.root.join("shared").join(&slug)) };
            if let Err(e) = linked {
                let _ = self.instances.delete(&inst.id);
                return Err(e);
            }
            inst.shared_mods = Some(slug);
            self.instances.save(&inst)?;
        }
        Ok(inst)
    }

    /// Names of the shared mods folders that already exist.
    pub fn shared_folders(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.dirs.root.join("shared")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    /// Quietly back a pack up before changing it. A failed backup never blocks the change.
    fn snapshot(&self, id: &str, reason: &str) {
        if !self.settings.get().backup_first {
            return;
        }
        if let Ok(dir) = self.instances.dir(id) {
            let _ = backup::create(&dir, reason, self.settings.get().max_backups, false);
        }
    }

    pub fn backups(&self, id: &str) -> Result<Vec<backup::Backup>> {
        Ok(backup::list(&self.instances.dir(id)?))
    }

    pub fn create_backup(&self, id: &str) -> Result<Option<backup::Backup>> {
        backup::create(&self.instances.dir(id)?, "manual", self.settings.get().max_backups, true)
    }

    pub fn restore_backup(&self, id: &str, name: &str) -> Result<()> {
        backup::restore(&self.instances.dir(id)?, name, self.settings.get().max_backups)
    }

    pub fn delete_backup(&self, id: &str, name: &str) -> Result<()> {
        backup::delete(&self.instances.dir(id)?, name)
    }

    /// Copy one pack's own settings (memory, Java, window) onto another. Only the settings the first pack has changed
    /// move over, and settings it leaves at the default are cleared on the second so the two match.
    pub fn copy_pack_settings(&self, from: &str, to: &str) -> Result<()> {
        if from == to {
            return Err(Error::Other("Pick a different pack to copy from.".into()));
        }
        let o = self.instances.get(from)?.overrides;
        self.instances.set_overrides(to, o)
    }

    /// Why Berger must not close right now, if it must not. Updating restarts the app, so it waits for these.
    pub fn busy_reason(&self) -> Option<String> {
        if !self.running.lock().unwrap().is_empty() {
            Some("Close the game first. Updating closes Berger.".into())
        } else if datamove::busy() {
            Some("Berger is moving its data folder. Wait for that to finish first.".into())
        } else if upgrade::run::busy() {
            Some("A pack upgrade is running. Wait for it to finish first.".into())
        } else {
            None
        }
    }

    /// Worlds and saved servers that can be opened straight from Berger.
    pub fn places(&self, id: &str) -> Result<quickplay::Places> {
        let inst = self.instances.get(id)?;
        Ok(quickplay::places(&self.instances.dir(id)?, &inst.mc_version))
    }

    /// The one pack and place the big play button opens: the pack played most recently, and the world or server it was last in.
    /// Nothing when no pack is ready.
    pub fn jump_back(&self) -> Option<JumpBack> {
        let inst = self.instances.list().ok()?.into_iter().filter(|i| i.ready && i.last_played > 0).max_by_key(|i| i.last_played)?;
        // While that pack is running there is nothing to jump into.
        if self.running.lock().unwrap().contains_key(&inst.id) {
            return None;
        }
        let dir = self.instances.dir(&inst.id).ok()?;
        let r = quickplay::resume(&dir, &inst.mc_version, quickplay::last_for(&self.dirs.root, &inst.id).as_ref());
        Some(JumpBack { pack_id: inst.id, pack_name: inst.name, kind: r.kind, name: r.name, label: r.label })
    }

    /// Is a saved server up, how many are on, and how fast it answers. Nothing is sent when pinging is turned off.
    pub async fn server_status(&self, address: &str) -> Option<upgrade::servers::Status> {
        if !self.settings.get().ping_servers {
            return None;
        }
        Some(upgrade::servers::status(address, std::time::Duration::from_secs(3)).await)
    }

    /// Where the disk space goes, as a tree: packs (with their worlds, mods and backups), shared game files and Java.
    pub fn storage(&self) -> storage::Report {
        let names = self.instances.list().unwrap_or_default().into_iter().map(|i| (i.id, i.name)).collect();
        storage::scan(&self.dirs, &names)
    }

    pub fn files_list(&self, id: &str, rel: &str) -> Result<Vec<files::Entry>> {
        files::list(&self.instances.dir(id)?, rel)
    }

    pub fn files_read(&self, id: &str, rel: &str) -> Result<files::TextFile> {
        files::read(&self.instances.dir(id)?, rel)
    }

    pub fn files_write(&self, id: &str, rel: &str, text: &str, expected_ms: u64) -> Result<()> {
        let running = self.running.lock().unwrap().contains_key(id);
        files::write(&self.instances.dir(id)?, rel, text, expected_ms, running)
    }

    pub fn files_versions(&self, id: &str, rel: &str) -> Result<Vec<(String, u64)>> {
        Ok(files::versions(&self.instances.dir(id)?, rel))
    }

    pub fn files_read_version(&self, id: &str, name: &str) -> Result<String> {
        files::read_version(&self.instances.dir(id)?, name)
    }

    pub fn logs(&self, id: &str) -> Result<Vec<logs::LogFile>> {
        Ok(logs::list(&self.instances.dir(id)?))
    }

    /// The log text, with long runs of repeated lines folded unless `full` is asked for. What probably went wrong is
    /// worked out from the whole text first, so folding never hides a cause.
    pub fn read_log(&self, id: &str, name: &str, full: bool) -> Result<(logs::Compacted, Vec<logs::Finding>)> {
        let raw = logs::read(&self.instances.dir(id)?, name)?;
        let findings = logs::explain(&raw);
        let shown = if full { logs::Compacted { lines: raw.lines().count(), hidden: 0, text: raw } } else { logs::compact(&raw) };
        Ok((shown, findings))
    }

    /// Mods this pack needs and does not have switched on.
    pub async fn pack_needs(&self, id: &str) -> Result<Vec<health::Need>> {
        health::needs(&self.modrinth, &self.instances.get(id)?, &self.instances.dir(id)?).await
    }

    /// What went wrong in the game that just closed.
    pub fn crash_info(&self, id: &str) -> Result<logs::CrashInfo> {
        Ok(logs::crash_info(&self.instances.dir(id)?))
    }

    // ---- Modrinth depth ----

    /// Drop-ins: ask Modrinth who each new jar is, so it can be updated later.
    pub async fn track_files(&self, id: &str, files: &[String]) -> Result<Vec<install::Record>> {
        install::track_jars(&self.modrinth, &self.instances.dir(id)?, files).await
    }

    pub async fn check_updates(&self, id: &str) -> Result<Vec<install::Update>> {
        install::check_updates(&self.modrinth, &self.instances.get(id)?, &self.instances.dir(id)?).await
    }

    /// Install one exact version (an update, or an older version the person picked).
    pub async fn install_version(&self, id: &str, version_id: &str) -> Result<install::Record> {
        let (inst, dir) = (self.instances.get(id)?, self.instances.dir(id)?);
        self.snapshot(id, "before update");
        install::install_version(&self.modrinth, &self.http, &inst, &dir, version_id).await
    }

    /// Versions of a project that fit this pack, newest first.
    pub async fn project_versions(&self, id: &str, project: &str) -> Result<Vec<modrinth::Version>> {
        let inst = self.instances.get(id)?;
        let loader = (inst.loader != "vanilla").then_some(inst.loader.as_str());
        self.modrinth.versions(project, loader, &inst.mc_version).await
    }

    pub async fn version_info(&self, version_id: &str) -> Result<modrinth::Version> {
        self.modrinth.version(version_id).await
    }

    pub async fn health(&self, id: &str) -> Result<health::Health> {
        health::check(&self.modrinth, &self.instances.get(id)?, &self.instances.dir(id)?).await
    }

    /// The usual performance mods for this pack's loader. Returns (installed names, ones that had no fitting version).
    pub async fn install_speed_pack(&self, id: &str) -> Result<(Vec<String>, Vec<String>)> {
        let inst = self.instances.get(id)?;
        let slugs: &[&str] = match inst.loader.as_str() {
            "fabric" | "quilt" => &["sodium", "lithium", "ferrite-core", "modernfix", "immediatelyfast", "entityculling"],
            "neoforge" => &["embeddium", "ferrite-core", "modernfix", "entityculling", "immediatelyfast"],
            "forge" => &["embeddium", "ferrite-core", "modernfix", "entityculling"],
            _ => return Err(Error::Other("Vanilla packs cannot use mods. Make a Fabric or Quilt pack.".into())),
        };
        let (mut done, mut skipped) = (vec![], vec![]);
        for s in slugs {
            match self.install_project(id, s, content::Kind::Mod).await {
                Ok(added) => done.extend(added.into_iter().map(|r| r.title)),
                Err(_) => skipped.push((*s).to_owned()),
            }
        }
        Ok((done, skipped))
    }

    /// What "Make it faster" would do for a pack, without changing anything: the memory setting, the Java flags,
    /// and which performance mods fit this pack's Minecraft version and loader.
    pub async fn speed_plan(&self, id: &str) -> Result<speedup::Plan> {
        let inst = self.instances.get(id)?;
        let dir = self.instances.dir(id)?;
        let mod_count = self.list_content(id, content::Kind::Mod)?.len();
        let total = settings::total_memory_mb();
        let eff = self.settings.get().resolve(&inst.overrides);
        let have: Vec<install::Record> = install::load(&dir).into_iter().filter(|r| r.kind == content::Kind::Mod && install::on_disk(&dir, r).is_some()).collect();
        let loaders: Vec<String> = vec![inst.loader.clone()];
        let wanted = speedup::catalog(&inst.loader);
        let looked = futures::future::join_all(wanted.iter().map(|c| async {
            let info = self.modrinth.project(c.slug).await.ok();
            let ok = !self.modrinth.versions_for(c.slug, &loaders, &inst.mc_version).await.map(|v| v.is_empty()).unwrap_or(true);
            (info, ok)
        }))
        .await;
        let titles: Vec<String> = have.iter().map(|r| r.title.to_lowercase()).collect();
        let mods = wanted
            .iter()
            .zip(looked)
            .map(|(c, (info, ok))| {
                let id_have = info.as_ref().is_some_and(|i| have.iter().any(|r| r.project_id == i.id));
                speedup::Item {
                    slug: c.slug.to_owned(),
                    title: info.as_ref().map(|i| i.title.clone()).unwrap_or_else(|| c.slug.to_owned()),
                    why: c.why.to_owned(),
                    icon: info.as_ref().and_then(|i| install::icon_of(&i.icon_url)),
                    state: speedup::state_of(c, id_have, &titles, ok),
                }
            })
            .collect();
        Ok(speedup::plan(mod_count, total, eff.memory_mb, &eff.jvm_preset, mods))
    }

    pub fn check_mrpack(&self, path: &Path) -> Result<mrpack::PackReport> {
        mrpack::check(path)
    }

    /// Downloads a Modrinth modpack's `.mrpack` file into Berger's temp folder and returns where it is.
    /// Takes the newest full release, or the newest version of any kind if there is no release.
    pub async fn download_modpack(&self, project: &str) -> Result<(std::path::PathBuf, modrinth::Version)> {
        if project.is_empty() || !project.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(Error::Other("That is not a Modrinth project.".into()));
        }
        let versions = self.modrinth.project_versions(project).await?;
        let v = modpack::newest(&versions).ok_or_else(|| Error::Other("That modpack has no versions yet.".into()))?;
        let f = v.files.iter().find(|f| f.primary && f.filename.ends_with(".mrpack")).or_else(|| v.files.iter().find(|f| f.filename.ends_with(".mrpack"))).ok_or_else(|| Error::Other("That modpack is not in the Modrinth pack format, so Berger cannot install it.".into()))?;
        let dir = self.dirs.root.join("tmp");
        std::fs::create_dir_all(&dir)?;
        let id: String = v.id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let path = dir.join(format!("{id}.mrpack"));
        download::fetch(&self.http, &download::File { url: f.url.clone(), path: path.clone(), sha1: f.hashes.get("sha1").cloned(), size: Some(f.size).filter(|s| *s > 0) }).await?;
        Ok((path, v.clone()))
    }

    /// Remember that a pack came from a Modrinth modpack, so a newer version of it can be found later.
    pub fn save_modpack_link(&self, id: &str, project: &str, title: &str, v: &modrinth::Version) -> Result<()> {
        modpack::save(&self.instances.dir(id)?, &modpack::Link { project_id: project.to_owned(), version_id: v.id.clone(), version_number: v.version_number.clone(), title: title.to_owned() })
    }

    /// Whether there is a Discord application id to use, so the switch in Settings can actually do something.
    pub fn discord_available(&self) -> bool {
        !presence::BUILT_IN_APP_ID.is_empty() || !self.settings.get().discord_app_id.trim().is_empty()
    }

    /// Makes Discord match the settings and what is happening: nothing if it is off, "in the launcher" when idle, "playing" while a game runs.
    pub fn presence_refresh(&self) {
        let s = self.settings.get();
        let own = s.discord_app_id.trim();
        let app_id = if own.is_empty() { presence::BUILT_IN_APP_ID } else { own };
        if !s.discord_presence || app_id.is_empty() {
            self.presence.clear();
            return;
        }
        let playing = self.running.lock().unwrap().keys().next().cloned().and_then(|id| self.instances.get(&id).ok()).map(|i| i.name);
        let (details, state) = presence::texts(s.discord_show_pack, playing.as_deref());
        self.presence.set(app_id, details, state, playing.as_ref().map(|_| self.presence.since()));
    }

    /// Every play session, oldest first.
    pub fn play_sessions(&self) -> Vec<sessions::Session> {
        sessions::load(&self.dirs.root)
    }

    pub fn modpack_link(&self, id: &str) -> Option<modpack::Link> {
        modpack::load(&self.instances.dir(id).ok()?)
    }

    /// A newer version of the modpack this pack was made from, if there is one. None for packs that did not come from a modpack.
    pub async fn modpack_update(&self, id: &str) -> Result<Option<modpack::Update>> {
        let Some(link) = modpack::load(&self.instances.dir(id)?) else { return Ok(None) };
        let versions = self.modrinth.project_versions(&link.project_id).await?;
        let Some(v) = modpack::newer(&versions, &link.version_id) else { return Ok(None) };
        let changelog = self.modrinth.version(&v.id).await.ok().and_then(|f| f.changelog).unwrap_or_default();
        Ok(Some(modpack::Update { title: link.title, project_id: link.project_id, current: link.version_number, latest: v.version_number.clone(), version_id: v.id.clone(), changelog }))
    }

    /// Step 1 of importing a modpack: make the pack. The files come in `finish_mrpack`.
    pub fn begin_mrpack(&self, path: &Path) -> Result<instance::Instance> {
        let rep = mrpack::check(path)?;
        if !rep.problems.is_empty() {
            return Err(Error::Other(rep.problems.join(" ")));
        }
        let name = if rep.name.trim().is_empty() { "Imported pack" } else { rep.name.trim() };
        let mut inst = self.instances.create(name, &rep.loader, &rep.mc_version)?;
        inst.loader_version = rep.loader_version;
        self.instances.save(&inst)?;
        Ok(inst)
    }

    /// Step 2: pack files and overrides, then the game itself.
    pub async fn finish_mrpack(&self, id: &str, path: &Path, report: &download::Report) -> Result<()> {
        let dir = self.instances.dir(id)?;
        mrpack::import(&self.http, &dir, path, self.settings.get().max_downloads as usize, report).await?;
        self.install_game(id, report).await?;
        // Let Modrinth recognize the mods so they can be updated. Not needed to play, so a failure is fine.
        let jars: Vec<String> = std::fs::read_dir(dir.join("mods")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".jar")).collect();
        let _ = install::track_jars(&self.modrinth, &dir, &jars).await;
        Ok(())
    }

    pub async fn export_mrpack(&self, id: &str, dest: &Path) -> Result<()> {
        mrpack::export(&self.modrinth, &self.instances.get(id)?, &self.instances.dir(id)?, dest, "1.0.0").await
    }

    // ---- Accounts: skins and capes ----

    pub async fn skin_profile(&self, account: Option<&str>) -> Result<auth::Profile> {
        auth::profile(&self.http, &self.fresh_account(account).await?.mc_token).await
    }

    pub async fn texture_data(&self, url: &str) -> Result<String> {
        auth::texture_data(&self.http, url).await
    }

    pub async fn upload_skin(&self, account: Option<&str>, path: &Path, variant: &str) -> Result<()> {
        let variant = if variant == "slim" { "slim" } else { "classic" };
        let bytes = std::fs::read(path).map_err(|_| Error::Other("Could not read that file.".into()))?;
        auth::upload_skin(&self.http, &self.fresh_account(account).await?.mc_token, bytes, variant).await
    }

    // ---- Skins kept in Berger ----

    pub fn set_wallpaper(&self, src: &Path) -> Result<()> {
        wallpaper::set(&self.dirs.root, src)
    }
    pub fn wallpaper_data(&self) -> Option<String> {
        wallpaper::data(&self.dirs.root)
    }
    pub fn clear_wallpaper(&self) {
        wallpaper::clear(&self.dirs.root)
    }

    fn skin_dir(&self) -> std::path::PathBuf {
        self.dirs.root.join("skins")
    }
    pub fn saved_skins(&self) -> Vec<skinlib::Saved> {
        skinlib::list(&self.skin_dir())
    }
    pub fn save_skin(&self, from: &Path, name: &str, variant: &str) -> Result<skinlib::Saved> {
        skinlib::add(&self.skin_dir(), from, name, variant)
    }
    pub fn rename_saved_skin(&self, id: &str, name: &str) -> Result<()> {
        skinlib::rename(&self.skin_dir(), id, name)
    }
    pub fn delete_saved_skin(&self, id: &str) -> Result<()> {
        skinlib::remove(&self.skin_dir(), id)
    }
    pub fn saved_skin_data(&self, id: &str) -> Result<String> {
        skinlib::data(&self.skin_dir(), id)
    }
    /// Puts a kept skin on the account, the same way a dropped file would be.
    pub async fn wear_saved_skin(&self, account: Option<&str>, id: &str) -> Result<()> {
        let s = self.saved_skins().into_iter().find(|s| s.id == id).ok_or_else(|| Error::Other("That skin is not in your list.".into()))?;
        self.upload_skin(account, &skinlib::file(&self.skin_dir(), id)?, &s.variant).await
    }

    pub async fn set_cape(&self, account: Option<&str>, cape: Option<&str>) -> Result<()> {
        auth::set_cape(&self.http, &self.fresh_account(account).await?.mc_token, cape).await
    }

    // ---- Screenshots ----

    pub fn screenshots(&self, id: Option<&str>) -> Result<Vec<screens::Shot>> {
        let ids: Vec<String> = match id {
            Some(i) => vec![i.to_owned()],
            None => self.instances.list()?.into_iter().map(|i| i.id).collect(),
        };
        let mut all: Vec<screens::Shot> = vec![];
        for i in ids {
            all.extend(screens::list(&i, &self.instances.dir(&i)?));
        }
        all.sort_by_key(|s| std::cmp::Reverse(s.modified));
        Ok(all)
    }

    pub fn screenshot_data(&self, id: &str, name: &str) -> Result<String> {
        screens::read(&self.instances.dir(id)?, name)
    }

    pub fn delete_screenshot(&self, id: &str, name: &str) -> Result<()> {
        screens::delete(&self.instances.dir(id)?, name)
    }

    // ---- Import from other launchers ----

    pub fn scan_launchers(&self) -> Vec<importer::Found> {
        importer::scan_all()
    }

    /// Every instance inside a folder the person picked.
    pub fn scan_launcher_folder(&self, path: &Path) -> Vec<importer::Found> {
        importer::scan_folder(path)
    }

    /// Is this folder an instance from another launcher?
    pub fn check_launcher_folder(&self, path: &Path) -> Option<importer::Found> {
        importer::detect(path)
    }

    /// Step 1: make the pack, quickly. The copying happens in `finish_import`.
    pub fn begin_import(&self, path: &Path) -> Result<instance::Instance> {
        let found = importer::detect(path).ok_or_else(|| Error::Other("That folder is not an instance from Prism, MultiMC, the CurseForge app or the Modrinth App.".into()))?;
        self.instances.create(&found.name, &found.loader, &found.mc_version)
    }

    /// Step 2: copy mods, config, worlds and settings over, then download the game and let Modrinth recognize the mods.
    pub async fn finish_import(&self, id: &str, path: &Path, report: &download::Report) -> Result<()> {
        let found = importer::detect(path).ok_or_else(|| Error::Other("That instance is not there any more.".into()))?;
        let (game, dir) = (importer::game_dir(&found), self.instances.dir(id)?);
        let items = importer::items(&game);
        for (i, item) in items.iter().enumerate() {
            report(download::Progress { stage: format!("Copying {item}"), done: i as u64, total: items.len() as u64 });
            let (g, d, it) = (game.clone(), dir.clone(), item.clone());
            let copied = tokio::task::spawn_blocking(move || importer::copy_item(&g, &d, &it)).await.map_err(|e| Error::Other(e.to_string()))?;
            if let Err(e) = copied {
                // The new pack is only our half-made copy, so removing it never touches the original.
                let _ = self.instances.delete(id);
                return Err(e);
            }
        }
        self.install_game(id, report).await?;
        let jars: Vec<String> = std::fs::read_dir(dir.join("mods")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".jar")).collect();
        let _ = install::track_jars(&self.modrinth, &dir, &jars).await;
        Ok(())
    }

    // ---- Pack editing and cover art ----

    pub fn rename_instance(&self, id: &str, name: &str) -> Result<()> {
        self.instances.rename(id, name)
    }

    pub fn set_notes(&self, id: &str, notes: &str) -> Result<()> {
        self.instances.set_notes(id, notes)
    }

    fn mark_cover(&self, id: &str, on: bool) -> Result<()> {
        let mut inst = self.instances.get(id)?;
        inst.cover = on;
        self.instances.save(&inst)
    }

    pub fn set_cover_file(&self, id: &str, file: &Path) -> Result<()> {
        cover::set_from_file(&self.instances.dir(id)?, file)?;
        self.mark_cover(id, true)
    }

    pub fn set_cover_data(&self, id: &str, data: &str) -> Result<()> {
        cover::set_from_base64(&self.instances.dir(id)?, data)?;
        self.mark_cover(id, true)
    }

    pub fn set_cover_screenshot(&self, id: &str, name: &str) -> Result<()> {
        let dir = self.instances.dir(id)?;
        cover::set_from_file(&dir, &screens::path(&dir, name)?)?;
        self.mark_cover(id, true)
    }

    pub fn clear_cover(&self, id: &str) -> Result<()> {
        cover::clear(&self.instances.dir(id)?);
        self.mark_cover(id, false)
    }

    pub fn cover_data(&self, id: &str) -> Result<Option<String>> {
        Ok(cover::read(&self.instances.dir(id)?))
    }

    pub fn skin_file_data(&self, file: &Path) -> Result<String> {
        cover::skin_data(file)
    }

    /// A copy of a pack under a new name. Worlds are copied only if asked, since they can be huge.
    pub fn duplicate_instance(&self, id: &str, name: &str, with_worlds: bool) -> Result<instance::Instance> {
        let src = self.instances.get(id)?;
        let (from, mut copy) = (self.instances.dir(id)?, self.instances.create(name, &src.loader, &src.mc_version)?);
        let to = self.instances.dir(&copy.id)?;
        let done = (|| -> Result<()> {
            if let Some(shared) = &src.shared_mods {
                instance::link_mods(&to, &self.dirs.root.join("shared").join(shared))?;
            }
            let mut dirs = vec!["resourcepacks", "shaderpacks", "config"];
            if src.shared_mods.is_none() {
                dirs.push("mods");
            }
            if with_worlds {
                dirs.push("saves");
            }
            for d in dirs {
                importer::copy_tree(&from.join(d), &to.join(d))?;
            }
            for f in ["installed.json", "options.txt", "servers.dat", "cover.jpg"] {
                if from.join(f).is_file() {
                    std::fs::copy(from.join(f), to.join(f))?;
                }
            }
            Ok(())
        })();
        if let Err(e) = done {
            let _ = self.instances.delete(&copy.id);
            return Err(e);
        }
        (copy.loader_version, copy.version_id, copy.ready, copy.overrides) = (src.loader_version, src.version_id, src.ready, src.overrides);
        (copy.tags, copy.notes, copy.cover, copy.shared_mods) = (src.tags, src.notes, src.cover && to.join("cover.jpg").is_file(), src.shared_mods);
        self.instances.save(&copy)?;
        Ok(copy)
    }

    // ---- Update notices ----

    /// Packs that have mod updates waiting. Empty when the person turned these notices off, and skips muted packs.
    pub async fn scan_updates(&self) -> Vec<PackUpdates> {
        if !self.settings.get().notify_mods {
            return vec![];
        }
        let mut out = vec![];
        for inst in self.instances.list().unwrap_or_default() {
            if inst.mute_updates || !inst.ready {
                continue;
            }
            if let Ok(updates) = self.check_updates(&inst.id).await {
                if !updates.is_empty() {
                    out.push(PackUpdates { id: inst.id, name: inst.name, updates });
                }
            }
        }
        out
    }

    /// A newer Berger version, if there is one and the person has not turned the check off.
    pub async fn app_update(&self) -> Option<appupdate::AppUpdate> {
        if !self.settings.get().check_updates {
            return None;
        }
        appupdate::latest(&self.http, env!("CARGO_PKG_VERSION")).await.ok().flatten()
    }

    /// Deletes a pack and everything in it, worlds included. Refused while its game is running.
    pub fn delete_instance(&self, id: &str) -> Result<()> {
        if self.running.lock().unwrap().contains_key(id) {
            return Err(Error::Other("Close the game first, then delete this pack.".into()));
        }
        self.instances.delete(id)
    }

    pub fn root(&self) -> &Path {
        &self.dirs.root
    }

    /// Suggested memory for a pack, from how many mods it has and how much RAM this computer has.
    pub fn recommended_memory(&self, id: &str) -> Result<u32> {
        let mods = self.list_content(id, content::Kind::Mod)?.len();
        Ok(settings::recommended_memory_mb(mods, settings::total_memory_mb()))
    }
}

/// One pack and the mod updates it has waiting.
#[derive(Debug, serde::Serialize)]
pub struct PackUpdates {
    pub id: String,
    pub name: String,
    pub updates: Vec<install::Update>,
}

/// A path from inside an archive, if it only goes downward (no "..", no drive or root). Zip files are untrusted.
pub(crate) fn clean_rel(p: &Path) -> Option<PathBuf> {
    p.components().all(|c| matches!(c, std::path::Component::Normal(_))).then(|| p.to_path_buf())
}

/// Keep Windows from flashing a console window when we start a helper program.
pub(crate) fn hide_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Open a folder in the system file manager.
pub fn open_path(p: &Path) -> Result<()> {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(program).arg(p).spawn()?;
    Ok(())
}

/// Hosts Berger will open in the browser. Anything else is refused.
pub fn url_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !url.contains(char::is_whitespace)
        && ["microsoft.com", "live.com", "microsoftonline.com", "xbox.com", "modrinth.com", "github.com"]
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// Open a web page in the default browser.
pub fn open_url(url: &str) -> Result<()> {
    if !url_allowed(url) {
        return Err(Error::Other("That link is not one Berger opens.".into()));
    }
    open_path(Path::new(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_https_hosts_open() {
        assert!(url_allowed("https://www.microsoft.com/link"));
        assert!(url_allowed("https://microsoft.com/link?otc=1"));
        assert!(!url_allowed("http://microsoft.com/link"));
        assert!(!url_allowed("https://evilmicrosoft.com/"));
        assert!(!url_allowed("https://microsoft.com.evil.io/"));
        assert!(!url_allowed("https://microsoft.com@evil.io/"));
        assert!(!url_allowed("file:///etc/passwd"));
    }

    #[test]
    fn the_backup_before_changes_switch_is_honoured() {
        let root = std::env::temp_dir().join(format!("berger-bf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let core = Core::at(root.clone()).unwrap();
        let inst = core.instances.create("B", "fabric", "1.21.1").unwrap();
        let dir = core.instances.dir(&inst.id).unwrap();
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        std::fs::write(dir.join("mods/a.jar"), b"x").unwrap();
        assert!(core.settings.get().backup_first, "on by default");
        core.snapshot(&inst.id, "test");
        assert_eq!(core.backups(&inst.id).unwrap().len(), 1);
        let mut s = core.settings.get();
        s.backup_first = false;
        core.settings.set(s).unwrap();
        std::fs::write(dir.join("mods/b.jar"), b"y").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        core.snapshot(&inst.id, "test two");
        assert_eq!(core.backups(&inst.id).unwrap().len(), 1, "switched off: no new backup");
        // A backup the person asks for is always made.
        assert!(core.create_backup(&inst.id).unwrap().is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn is_send<T: Send>(_: T) {}

    /// The app runs these on background threads. This fails to compile if one stops being thread-safe.
    #[test]
    fn async_operations_are_send() {
        let core = Core::at(std::env::temp_dir().join(format!("berger-core-{}", std::process::id()))).unwrap();
        let report = download::quiet();
        is_send(core.install_game("x", &report));
        is_send(core.install_project("x", "sodium", content::Kind::Mod));
        is_send(core.plan_install("x", "sodium", content::Kind::Mod));
        is_send(core.modrinth.search("q", "mod", None, None, "relevance", 0));
        is_send(core.mojang.manifest());
        is_send(core.scan_updates());
        is_send(core.app_update());
        is_send(upgrade::preview::preview(&core, "x", "1.21.4", Default::default(), &|_| {}));
        let notify: upgrade::run::Notify = std::sync::Arc::new(|_| {});
        is_send(upgrade::run::run(&core, &upgrade::run::Live, upgrade::run::Request { id: "x".into(), target: "1.21.4".into(), options: Default::default() }, notify, std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))));
        is_send(framecost::tick::import_link(&core, "x", "https://spark.lucko.me/abc123", None, "http://127.0.0.1:1"));
        let bn: framecost::bench::Notify = std::sync::Arc::new(|_| {});
        let breq = framecost::bench::Request { id: "x".into(), world: "w".into(), account: None, render_distance: 12, isolate: vec![], run_timeout_secs: None, poll_ms: None, passes: None, pass_seconds: None };
        let shared_core = std::sync::Arc::new(Core::at(std::env::temp_dir().join(format!("berger-core3-{}", std::process::id()))).unwrap());
        is_send(framecost::bench::run(&shared_core, &framecost::bench::Live, breq, bn, std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))));
        let rep2 = download::quiet();
        is_send(core.finish_import("x", std::path::Path::new("x"), &rep2));
        let ev: play::Events = std::sync::Arc::new(|_| {});
        let shared = std::sync::Arc::new(Core::at(std::env::temp_dir().join(format!("berger-core2-{}", std::process::id()))).unwrap());
        is_send(shared.launch("x", None, ev.clone()));
        is_send(shared.launch_into("x", None, ev, None));
        is_send(core.sign_in_start());
        is_send(core.sign_in_poll("x"));
        is_send(core.check_updates("x"));
        is_send(core.install_version("x", "v"));
        is_send(core.health("x"));
        is_send(core.audit("x", false));
        is_send(core.flagged_jars("x"));
        is_send(core.install_speed_pack("x"));
        is_send(core.finish_mrpack("x", Path::new("p"), &report));
        is_send(core.export_mrpack("x", Path::new("p")));
        is_send(core.track_files("x", &[]));
        is_send(core.skin_profile(None));
        is_send(core.upload_skin(None, Path::new("p"), "classic"));
        let _ = std::fs::remove_dir_all(shared.root());
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[test]
    fn old_instances_folder_moves_to_profiles() {
        let root = std::env::temp_dir().join(format!("berger-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("instances/old-pack")).unwrap();
        let core = Core::at(root.clone()).unwrap();
        assert!(root.join("profiles/old-pack").is_dir());
        assert!(!root.join("instances").exists());
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[test]
    fn copying_pack_settings_matches_the_second_pack_to_the_first_and_touches_nothing_else() {
        let root = std::env::temp_dir().join(format!("berger-copyset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let core = Core::at(root.clone()).unwrap();
        let a = core.create_instance("Source", "fabric", "1.21.1", None).unwrap();
        let b = core.create_instance("Target", "fabric", "1.20.1", None).unwrap();
        core.instances.set_overrides(&a.id, settings::Overrides { memory_mb: Some(8192), width: Some(1920), height: Some(1080), ..Default::default() }).unwrap();
        core.instances.set_overrides(&b.id, settings::Overrides { java_path: Some("C:/java".into()), fullscreen: Some(true), ..Default::default() }).unwrap();
        core.copy_pack_settings(&a.id, &b.id).unwrap();
        let after = core.instances.get(&b.id).unwrap();
        assert_eq!((after.overrides.memory_mb, after.overrides.width, after.overrides.height), (Some(8192), Some(1920), Some(1080)));
        assert_eq!((after.overrides.java_path, after.overrides.fullscreen), (None, None), "what the source leaves at the default is cleared, so the two match");
        assert_eq!((after.mc_version.as_str(), after.name.as_str()), ("1.20.1", "Target"), "version and name are untouched");
        assert_eq!(core.instances.get(&a.id).unwrap().overrides.memory_mb, Some(8192), "the source is untouched");
        assert!(core.copy_pack_settings(&a.id, &a.id).is_err());
        assert!(core.copy_pack_settings(&a.id, "nope").is_err());
        assert!(core.copy_pack_settings("nope", &a.id).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn shared_mods_folder_is_shared_and_survives_delete() {
        let root = std::env::temp_dir().join(format!("berger-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let core = Core::at(root.clone()).unwrap();
        let a = core.create_instance("A", "fabric", "1.21.1", Some("My Mods")).unwrap();
        let b = core.create_instance("B", "fabric", "1.21.1", Some("my mods")).unwrap();
        assert_eq!(a.shared_mods.as_deref(), Some("my-mods"));
        std::fs::write(core.instances.dir("a").unwrap().join("mods/sodium.jar"), b"x").unwrap();
        assert!(core.instances.dir(&b.id).unwrap().join("mods/sodium.jar").exists());
        core.instances.delete("a").unwrap();
        assert!(root.join("shared/my-mods/sodium.jar").exists(), "shared files must survive");
        assert_eq!(core.shared_folders(), ["my-mods"]);
        // A normal pack is unaffected.
        let c = core.create_instance("C", "vanilla", "1.21.1", None).unwrap();
        assert!(c.shared_mods.is_none());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn changing_mods_makes_a_backup_first() {
        let root = std::env::temp_dir().join(format!("berger-snap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let core = Core::at(root.clone()).unwrap();
        let p = core.instances.create("P", "fabric", "1.21.1").unwrap();
        let dir = core.instances.dir(&p.id).unwrap();
        std::fs::write(dir.join("mods/a.jar"), b"A").unwrap();
        core.remove_content(&p.id, content::Kind::Mod, "a.jar").unwrap();
        let b = core.backups(&p.id).unwrap();
        assert_eq!(b.len(), 1);
        core.restore_backup(&p.id, &b[0].name).unwrap();
        assert!(dir.join("mods/a.jar").exists());
        core.instances.set_tags(&p.id, vec![" Tech ".into(), "tech".into(), "".into(), "Farm".into()]).unwrap();
        assert_eq!(core.instances.get(&p.id).unwrap().tags, ["tech", "farm"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn only_known_folders_can_be_opened() {
        let root = std::env::temp_dir().join(format!("berger-fold-{}", std::process::id()));
        let core = Core::at(root.clone()).unwrap();
        core.instances.create("P", "fabric", "1.21.1").unwrap();
        assert!(core.pack_folder("p", Some("mods")).unwrap().ends_with("p/mods"));
        assert!(core.pack_folder("p", Some("../..")).is_err());
        assert!(core.pack_folder("../x", None).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
