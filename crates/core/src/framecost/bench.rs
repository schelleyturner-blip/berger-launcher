//! Tier 2: measured frame cost. Berger copies the pack, adds the Berger Probe mod to the copy, opens one world in
//! it and records real frame times. The copy is flagged `benchmark: true`; the Probe does nothing anywhere else.
//! The copy is always deleted afterwards, and the real pack is only ever read.
//!
//! An A/B pass then removes the mods the person picked, one at a time, from further copies and measures again,
//! so the difference is the cost of that mod on this pack.
use crate::{
    play::{Events, GameEvent},
    upgrade::{fsx, run::free_bytes},
    Core, Error, Result,
};
use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

pub const FLAG_FILE: &str = "berger-benchmark.json";
pub const RESULT_FILE: &str = "berger-benchmark-result.json";
pub const PROBE_ID: &str = "berger-probe";
/// The most mods one benchmark will remove one by one. Each one is a full game start.
pub const MAX_ISOLATE: usize = 6;
const CANCELLED: &str = "Cancelled.";

pub fn is_cancel(e: &Error) -> bool {
    matches!(e, Error::Other(m) if m == CANCELLED)
}

/// The file that marks a pack as a benchmark copy. The Probe reads it, and refuses to do anything without it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Flag {
    pub benchmark: bool,
    pub run_id: String,
    pub world: String,
    pub render_distance: u32,
    pub warmup_frames: u32,
    pub passes: u32,
    pub pass_seconds: u32,
    pub time_of_day: u32,
    pub source_pack: String,
}

fn read_flag(dir: &Path) -> Option<Flag> {
    serde_json::from_slice(&std::fs::read(dir.join(FLAG_FILE)).ok()?).ok()
}

/// Is this pack a benchmark copy? Only an explicit `benchmark: true` counts.
pub fn is_flagged(dir: &Path) -> bool {
    read_flag(dir).is_some_and(|f| f.benchmark)
}

pub fn quick_play_world(dir: &Path) -> Option<String> {
    read_flag(dir).filter(|f| f.benchmark && !f.world.is_empty()).map(|f| f.world)
}

/// `--quickPlaySingleplayer` arrived in Minecraft 1.20.
pub fn supports_quick_play(mc: &str) -> bool {
    let mut parts = mc.split('.').map(|p| p.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(1), Some(m)) => m >= 20,
        (Some(major), _) => major > 1,
        _ => false,
    }
}

/// Delete any benchmark copy left behind, for example after a crash. Only packs carrying the flag are touched.
pub fn sweep_scratch(core: &Core) {
    for i in core.instances.list().unwrap_or_default() {
        if core.instances.dir(&i.id).is_ok_and(|d| is_flagged(&d)) {
            let _ = core.instances.delete(&i.id);
        }
    }
}

/// Where the Probe jar for a loader is looked for, and whether it is really the Probe.
pub fn probe_path(core: &Core, loader: &str) -> PathBuf {
    core.dirs.root.join("probe").join(format!("berger-probe-{loader}.jar"))
}

pub fn probe_jar(core: &Core, loader: &str) -> Result<PathBuf> {
    if loader != "fabric" {
        return Err(Error::Other(format!("Berger Probe works on Fabric packs for now. {loader} support comes after it.")));
    }
    let path = probe_path(core, loader);
    let missing = || Error::Other(format!("Berger Probe is not installed. Put berger-probe-{loader}.jar in {} (the Probe project builds it).", path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()));
    let f = std::fs::File::open(&path).map_err(|_| missing())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| Error::Other("That is not a Berger Probe jar.".into()))?;
    let mut text = String::new();
    z.by_name("fabric.mod.json").map_err(|_| Error::Other("That is not a Berger Probe jar.".into()))?.take(1 << 20).read_to_string(&mut text)?;
    let id = serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v.get("id").and_then(|i| i.as_str().map(String::from)));
    if id.as_deref() != Some(PROBE_ID) {
        return Err(Error::Other("That is not a Berger Probe jar.".into()));
    }
    Ok(path)
}

// ---- Measuring ----

/// The value at percentile `p` (0 to 100) of a sorted list, by nearest rank.
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p / 100.0) * sorted.len() as f64).ceil().max(1.0) as usize;
    sorted[rank.min(sorted.len()) - 1]
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub frames: u32,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub fps_avg: f64,
}

pub fn pass_of(frame_ms: &[f64]) -> Pass {
    let mut s: Vec<f64> = frame_ms.iter().copied().filter(|x| x.is_finite() && *x > 0.0).collect();
    s.sort_by(f64::total_cmp);
    let total_s: f64 = s.iter().sum::<f64>() / 1000.0;
    Pass { frames: s.len() as u32, p50_ms: round2(percentile(&s, 50.0)), p95_ms: round2(percentile(&s, 95.0)), p99_ms: round2(percentile(&s, 99.0)), fps_avg: if total_s > 0.0 { round2(s.len() as f64 / total_s) } else { 0.0 } }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measure {
    pub label: String,
    /// "ok" or "failed"
    pub status: String,
    pub error: Option<String>,
    pub passes: Vec<Pass>,
    /// The middle value of the passes.
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub fps_avg: f64,
}

impl Measure {
    fn failed(label: &str, why: String) -> Measure {
        Measure { label: label.into(), status: "failed".into(), error: Some(why), passes: vec![], p50_ms: 0.0, p95_ms: 0.0, p99_ms: 0.0, fps_avg: 0.0 }
    }
    fn from_passes(label: &str, passes: Vec<Pass>) -> Measure {
        let m = |f: fn(&Pass) -> f64| round2(median(passes.iter().map(f).collect()));
        Measure { label: label.into(), status: "ok".into(), error: None, p50_ms: m(|p| p.p50_ms), p95_ms: m(|p| p.p95_ms), p99_ms: m(|p| p.p99_ms), fps_avg: m(|p| p.fps_avg), passes }
    }
}

/// What the Probe writes: the raw frame times of each pass.
#[derive(Debug, Deserialize)]
struct ProbeResult {
    run_id: String,
    #[serde(default)]
    complete: bool,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    passes: Vec<ProbePass>,
}

#[derive(Debug, Deserialize)]
struct ProbePass {
    frame_ms: Vec<f64>,
}

fn judge(label: &str, r: ProbeResult, want: &Flag) -> Measure {
    if r.run_id != want.run_id {
        return Measure::failed(label, "The result was from a different run.".into());
    }
    if let Some(e) = r.error {
        return Measure::failed(label, format!("Berger Probe stopped: {e}"));
    }
    if !r.complete || r.passes.len() != want.passes as usize {
        return Measure::failed(label, format!("Berger Probe finished {} of {} passes.", r.passes.len(), want.passes));
    }
    let passes: Vec<Pass> = r.passes.iter().map(|p| pass_of(&p.frame_ms)).collect();
    if let Some(p) = passes.iter().find(|p| p.frames < 30) {
        return Measure::failed(label, format!("A pass recorded only {} frames, which is too few to trust.", p.frames));
    }
    Measure::from_passes(label, passes)
}

/// For tests: judge a result given as JSON.
#[cfg(test)]
pub fn judge_for_test(label: &str, v: &serde_json::Value, want: &Flag) -> Measure {
    match serde_json::from_value::<ProbeResult>(v.clone()) {
        Ok(r) => judge(label, r, want),
        Err(e) => Measure::failed(label, e.to_string()),
    }
}

// ---- Running ----

/// Starts the game for a pack. The real one uses the launcher; tests use a stand-in.
pub trait Runner: Send + Sync {
    fn start<'a>(&'a self, core: &'a Arc<Core>, id: &'a str, account: Option<&'a str>, events: Events) -> BoxFuture<'a, Result<()>>;
}

pub struct Live;

impl Runner for Live {
    fn start<'a>(&'a self, core: &'a Arc<Core>, id: &'a str, account: Option<&'a str>, events: Events) -> BoxFuture<'a, Result<()>> {
        Box::pin(core.launch(id, account, events))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    /// The pack to measure.
    pub id: String,
    /// A world in that pack's saves folder. A copy of it is opened.
    pub world: String,
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default = "default_rd")]
    pub render_distance: u32,
    /// Jar file names to remove one at a time for the A/B pass.
    #[serde(default)]
    pub isolate: Vec<String>,
    /// How long one game start may take before it is stopped.
    #[serde(default)]
    pub run_timeout_secs: Option<u64>,
    #[serde(default)]
    pub poll_ms: Option<u64>,
    #[serde(default)]
    pub passes: Option<u32>,
    #[serde(default)]
    pub pass_seconds: Option<u32>,
}

fn default_rd() -> u32 {
    12
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub pack_id: String,
    /// "preflight", "copy", "baseline", "isolate" or "cleanup"
    pub stage: String,
    pub message: String,
    pub done: u32,
    pub total: u32,
}

pub type Notify = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Isolation {
    pub file: String,
    pub title: String,
    pub measure: Measure,
    /// Average fps without the mod, minus the baseline. Positive means the mod costs frames.
    pub gain_fps: f64,
    /// 95th percentile frame time without the mod, minus the baseline. Negative means smoother without it.
    pub delta_p95_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchReport {
    pub schema: u32,
    pub generated_at: u64,
    pub pack_id: String,
    pub mc_version: String,
    pub loader: String,
    pub world: String,
    pub render_distance: u32,
    /// Always "measured fps". Only this tier may say fps.
    pub label: String,
    pub baseline: Measure,
    pub isolations: Vec<Isolation>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    /// "done" or "cancelled"
    pub status: String,
    pub report: Option<BenchReport>,
}

fn key(core: &Core, id: &str) -> String {
    format!("{}|{id}", core.dirs.root.display())
}

fn active() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
    static A: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
    A.get_or_init(Default::default)
}

/// Stop a benchmark. The game is closed and the copy is deleted.
pub fn cancel(core: &Core, id: &str) -> bool {
    active().lock().unwrap().get(&key(core, id)).map(|f| f.store(true, Ordering::SeqCst)).is_some()
}

/// What the panel needs to know before offering a measured run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProbeStatus {
    pub installed: bool,
    /// Where the jar goes, as text to show.
    pub path: String,
    /// Why a measured run cannot start for this pack, if it cannot.
    pub blocked: Option<String>,
}

pub fn probe_status(core: &Core, pack_id: &str) -> Result<ProbeStatus> {
    let inst = core.instances.get(pack_id)?;
    let path = probe_path(core, &inst.loader);
    // The real folder, because the person has to open it. Make it so it can be found. Logs are where home paths are hidden.
    let _ = std::fs::create_dir_all(core.dirs.root.join("probe"));
    let shown = probe_path(core, "fabric").to_string_lossy().into_owned();
    let blocked = match probe_jar(core, &inst.loader) {
        Ok(_) => None,
        Err(e) => Some(e.to_string()),
    };
    Ok(ProbeStatus { installed: path.is_file() && inst.loader == "fabric" && blocked.is_none(), path: shown, blocked })
}

/// Worlds in the pack that a benchmark copy can open, newest first. Names only; nothing is read from them.
pub fn worlds(core: &Core, pack_id: &str) -> Result<Vec<String>> {
    let saves = core.instances.dir(pack_id)?.join("saves");
    let mut found: Vec<_> = std::fs::read_dir(saves).into_iter().flatten().flatten().filter(|e| e.path().join("level.dat").is_file()).collect();
    found.sort_by_key(|e| std::cmp::Reverse(e.metadata().and_then(|m| m.modified()).ok()));
    Ok(found.into_iter().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
}

pub fn latest(core: &Core, pack_id: &str) -> Option<BenchReport> {
    serde_json::from_slice(&std::fs::read(core.dirs.root.join("frame-cost").join(pack_id).join("bench-latest.json")).ok()?).ok()
}

fn remember(core: &Core, r: &BenchReport) {
    let p = core.dirs.root.join("frame-cost").join(&r.pack_id).join("bench-latest.json");
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(b) = serde_json::to_vec_pretty(r) {
        let _ = std::fs::write(p, b);
    }
}

pub async fn run(core: &Arc<Core>, runner: &dyn Runner, req: Request, notify: Notify, cancel: Arc<AtomicBool>) -> Result<Outcome> {
    {
        let mut a = active().lock().unwrap();
        if a.contains_key(&key(core, &req.id)) {
            return Err(Error::Other("A benchmark is already running for this pack.".into()));
        }
        a.insert(key(core, &req.id), cancel.clone());
    }
    let made: Arc<Mutex<Vec<String>>> = Default::default();
    let out = run_inner(core, runner, &req, &notify, &cancel, &made).await;
    // The copies go whatever happened.
    let ids: Vec<String> = made.lock().unwrap().drain(..).collect();
    if !ids.is_empty() {
        notify(Event { pack_id: req.id.clone(), stage: "cleanup".into(), message: "Deleting the benchmark copy".into(), done: 0, total: 0 });
    }
    for id in ids {
        core.kill(&id);
        let _ = core.instances.delete(&id);
    }
    active().lock().unwrap().remove(&key(core, &req.id));
    match out {
        Err(e) if is_cancel(&e) => Ok(Outcome { status: "cancelled".into(), report: None }),
        other => other,
    }
}

async fn run_inner(core: &Arc<Core>, runner: &dyn Runner, req: &Request, notify: &Notify, cancel: &Arc<AtomicBool>, made: &Arc<Mutex<Vec<String>>>) -> Result<Outcome> {
    let say = |stage: &str, message: &str, done: u32, total: u32| notify(Event { pack_id: req.id.clone(), stage: stage.into(), message: message.into(), done, total });
    say("preflight", "Checking the pack", 0, 0);
    let src = core.instances.get(&req.id)?;
    let src_dir = core.instances.dir(&req.id)?;
    if is_flagged(&src_dir) {
        return Err(Error::Other("That pack is a benchmark copy. Benchmark the original pack instead.".into()));
    }
    let probe = probe_jar(core, &src.loader)?;
    if !src.ready || src.version_id.is_none() {
        return Err(Error::Other("Download this pack's game files first.".into()));
    }
    if !supports_quick_play(&src.mc_version) {
        return Err(Error::Other(format!("Benchmarks open the world automatically, which needs Minecraft 1.20 or newer. This pack is {}.", src.mc_version)));
    }
    if core.running.lock().unwrap().contains_key(&req.id) {
        return Err(Error::Other("Close the game first. Berger will not copy a pack while it is running.".into()));
    }
    let world = crate::content::safe_name(&req.world)?.to_owned();
    let world_dir = src_dir.join("saves").join(&world);
    if !world_dir.join("level.dat").is_file() {
        return Err(Error::Other(format!("There is no world called {world} in this pack.")));
    }
    if req.isolate.len() > MAX_ISOLATE {
        return Err(Error::Other(format!("Pick at most {MAX_ISOLATE} mods to remove one by one. Each one is a full game start.")));
    }
    for f in &req.isolate {
        if crate::content::safe_name(f).is_err() || !f.to_lowercase().ends_with(".jar") || !src_dir.join("mods").join(f).is_file() {
            return Err(Error::Other(format!("{f} is not an enabled mod in this pack.")));
        }
    }
    let size: u64 = ["mods", "config"].iter().flat_map(|d| fsx::files(&src_dir.join(d))).map(|f| f.1).sum::<u64>() + fsx::files(&world_dir).iter().map(|f| f.1).sum::<u64>() + (50 << 20);
    if let Some(free) = free_bytes(&core.dirs.root) {
        if free < size {
            return Err(Error::Other(format!("Not enough disk space: the benchmark copy needs about {} MB and {} MB is free.", size / 1_000_000, free / 1_000_000)));
        }
    }

    let template = Flag { benchmark: true, run_id: String::new(), world: world.clone(), render_distance: req.render_distance.clamp(2, 32), warmup_frames: 200, passes: req.passes.unwrap_or(3).clamp(1, 10), pass_seconds: req.pass_seconds.unwrap_or(20).clamp(1, 120), time_of_day: 6000, source_pack: req.id.clone() };
    let timeout = Duration::from_secs(req.run_timeout_secs.unwrap_or(600));
    let poll = Duration::from_millis(req.poll_ms.unwrap_or(250));
    let total = 1 + req.isolate.len() as u32;

    let go = |label: String, disable: Vec<String>, n: u32| {
        let (template, probe, src, src_dir, world) = (template.clone(), probe.clone(), src.clone(), src_dir.clone(), world.clone());
        async move {
            let stage = if n == 0 { "baseline" } else { "isolate" };
            say(stage, &format!("Copying the pack for: {label}"), n, total);
            let mut flag = template;
            flag.run_id = format!("{}-{n}", crate::auth::now());
            let sid = make_copy(core, &src, &src_dir, &world, &probe, &flag, &disable, cancel, made).await?;
            say(stage, &format!("Measuring: {label}"), n, total);
            measure(core, runner, &sid, req.account.as_deref(), &label, &flag, timeout, poll, cancel).await
        }
    };

    let baseline = go("Full pack".into(), vec![], 0).await?;
    if baseline.status != "ok" {
        return Err(Error::Other(format!("The baseline run did not finish, so there is nothing to compare against. {}", baseline.error.clone().unwrap_or_default())));
    }
    let titles: HashMap<String, String> = crate::install::load(&src_dir).into_iter().map(|r| (r.file, r.title)).collect();
    let mut isolations = vec![];
    for (i, file) in req.isolate.iter().enumerate() {
        let title = titles.get(file).cloned().unwrap_or_else(|| file.trim_end_matches(".jar").to_owned());
        let m = go(format!("Without {title}"), vec![file.clone()], i as u32 + 1).await?;
        let (gain, d95) = if m.status == "ok" { (round2(m.fps_avg - baseline.fps_avg), round2(m.p95_ms - baseline.p95_ms)) } else { (0.0, 0.0) };
        isolations.push(Isolation { file: file.clone(), title, measure: m, gain_fps: gain, delta_p95_ms: d95 });
    }
    let mut notes = vec!["Measured on a throwaway copy of this pack, in one world, with weather, time and render distance fixed. Your real pack and worlds were not touched.".to_owned()];
    if isolations.iter().any(|i| i.measure.status != "ok") {
        notes.push("A mod that would not start the game without it is probably needed by other mods, so it has no number.".into());
    }
    let report = BenchReport { schema: 1, generated_at: crate::auth::now(), pack_id: req.id.clone(), mc_version: src.mc_version.clone(), loader: src.loader.clone(), world, render_distance: template.render_distance, label: "measured fps".into(), baseline, isolations, notes };
    remember(core, &report);
    Ok(Outcome { status: "done".into(), report: Some(report) })
}

/// Build one benchmark copy: the pack's mods and config, one world, the Probe, and the flag file.
#[allow(clippy::too_many_arguments)]
async fn make_copy(core: &Arc<Core>, src: &crate::instance::Instance, src_dir: &Path, world: &str, probe: &Path, flag: &Flag, disable: &[String], cancel: &Arc<AtomicBool>, made: &Arc<Mutex<Vec<String>>>) -> Result<String> {
    fsx::cancelled(cancel)?;
    let mut inst = core.instances.create(&format!("Benchmark {}", src.name), &src.loader, &src.mc_version)?;
    let dir = core.instances.dir(&inst.id)?;
    // From here on the caller deletes it, however this ends.
    made.lock().unwrap().push(inst.id.clone());
    // The flag goes in first, so a copy that is interrupted half-built is still recognised and swept.
    std::fs::write(dir.join(FLAG_FILE), serde_json::to_vec_pretty(flag)?)?;
    inst.version_id = src.version_id.clone();
    inst.loader_version = src.loader_version.clone();
    inst.ready = true;
    inst.tags = vec!["benchmark".into()];
    core.instances.save(&inst)?;
    let id = inst.id.clone();
    let (src_dir, dir2, probe, world, disable, cancel, tmp) = (src_dir.to_owned(), dir, probe.to_owned(), world.to_owned(), disable.to_vec(), cancel.clone(), core.dirs.tmp());
    let r = tokio::task::spawn_blocking(move || -> Result<()> {
        for (rel, _) in fsx::files(&src_dir.join("mods")) {
            fsx::cancelled(&cancel)?;
            let name = rel.to_string_lossy().into_owned();
            let to = if disable.contains(&name) { format!("{name}.disabled") } else { name };
            fsx::copy_file(&src_dir.join("mods").join(&rel), &dir2.join("mods").join(to), &tmp)?;
        }
        if src_dir.join("config").is_dir() {
            fsx::copy_tree(&src_dir.join("config"), &dir2.join("config"), &tmp, &cancel)?;
        }
        if src_dir.join("options.txt").is_file() {
            fsx::copy_file(&src_dir.join("options.txt"), &dir2.join("options.txt"), &tmp)?;
        }
        fsx::copy_tree(&src_dir.join("saves").join(&world), &dir2.join("saves").join(&world), &tmp, &cancel)?;
        fsx::copy_file(&probe, &dir2.join("mods").join("berger-probe.jar"), &tmp)?;
        Ok(())
    })
    .await
    .map_err(|e| Error::Other(e.to_string()))?;
    r?;
    Ok(id)
}

/// Start the copy, wait for the Probe's result (or the game to end, or the time to run out), then stop the game.
#[allow(clippy::too_many_arguments)]
async fn measure(core: &Arc<Core>, runner: &dyn Runner, id: &str, account: Option<&str>, label: &str, flag: &Flag, timeout: Duration, poll: Duration, cancel: &Arc<AtomicBool>) -> Result<Measure> {
    let dir = core.instances.dir(id)?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(Option<i32>, u64)>();
    let tail: Arc<Mutex<Vec<String>>> = Default::default();
    let tail2 = tail.clone();
    let events: Events = Arc::new(move |e| match e {
        GameEvent::Log(l) => {
            let mut t = tail2.lock().unwrap();
            t.push(l);
            let n = t.len();
            if n > 12 {
                t.drain(..n - 12);
            }
        }
        GameEvent::Exit { code, secs } => {
            let _ = tx.send((code, secs));
        }
    });
    runner.start(core, id, account, events).await?;
    let started = Instant::now();
    let result_path = dir.join(RESULT_FILE);
    let read = || std::fs::read(&result_path).ok().and_then(|b| serde_json::from_slice::<ProbeResult>(&b).ok());
    let mut exited = false;
    let outcome = loop {
        if cancel.load(Ordering::SeqCst) {
            break Err(Error::Other(CANCELLED.into()));
        }
        if let Some(r) = read() {
            break Ok(judge(label, r, flag));
        }
        if let Ok(code) = rx.try_recv() {
            exited = true;
            // The game may have written its result just before closing.
            break Ok(match read() {
                Some(r) => judge(label, r, flag),
                None => {
                    let why = tail.lock().unwrap().iter().rev().find(|l| !l.trim().is_empty()).cloned().unwrap_or_default();
                    Measure::failed(label, format!("The game closed after {} seconds{} before the Probe finished.{}", code.1, code.0.map(|c| format!(" with code {c}")).unwrap_or_default(), if why.is_empty() { String::new() } else { format!(" Last line: {}", redact_home(&why)) }))
                }
            });
        }
        if started.elapsed() > timeout {
            break Ok(Measure::failed(label, format!("The game did not finish within {} seconds, so it was stopped.", timeout.as_secs())));
        }
        tokio::time::sleep(poll).await;
    };
    // Stop the game and wait for it to let go of the files, so the copy can be deleted.
    if !exited {
        core.kill(id);
        let _ = tokio::time::timeout(Duration::from_secs(15), rx.recv()).await;
    }
    outcome
}

/// Logs show `~` and not the person's home folder.
fn redact_home(s: &str) -> String {
    match std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        Ok(h) if h.len() > 2 => s.replace(&h, "~"),
        _ => s.to_owned(),
    }
}
