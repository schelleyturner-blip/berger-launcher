use super::{
    owners::Owners,
    spark::{self, Node, Profile, Thread},
    tick::{self, Confidence},
};
use crate::{
    audit::scan::tests::{fake_class, jar},
    Core,
};
use serde_json::json;
use std::{path::PathBuf, sync::atomic::{AtomicUsize, Ordering}};

fn temp(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let p = std::env::temp_dir().join(format!("berger-fc-{name}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn mod_jar(id: &str, name: &str, class_dirs: &[&str]) -> Vec<u8> {
    let meta = format!(r#"{{"id":"{id}","name":"{name}"}}"#).into_bytes();
    let classes: Vec<(String, Vec<u8>)> = class_dirs.iter().map(|d| (format!("{d}/Main.class"), fake_class(&["java/lang/Object"]))).collect();
    let mut files: Vec<(&str, Vec<u8>)> = vec![("fabric.mod.json", meta)];
    for (n, b) in &classes {
        files.push((n.as_str(), b.clone()));
    }
    jar(&files)
}

struct World {
    core: Core,
    id: String,
}

fn world(jars: &[(&str, Vec<u8>)]) -> World {
    let core = Core::at(temp("core")).unwrap();
    let inst = core.instances.create("Pack", "fabric", "1.21.1").unwrap();
    let dir = core.instances.dir(&inst.id).unwrap();
    for (n, b) in jars {
        std::fs::write(dir.join("mods").join(n), b).unwrap();
    }
    World { core, id: inst.id }
}

fn standard() -> World {
    world(&[("sodium.jar", mod_jar("sodium", "Sodium", &["me/jellysquid/sodium", "me/jellysquid/sodium/render"])), ("lithium.jar", mod_jar("lithium", "Lithium", &["me/lithium"]))])
}

fn node(class: &str, method: &str, total: f64, refs: &[usize]) -> Node {
    Node { class: class.into(), method: method.into(), total, refs: refs.to_vec() }
}

/// One server thread: 1000 ms, of which 100 is sleeping.
fn nodes() -> Vec<Node> {
    vec![
        node("net.minecraft.server.MinecraftServer", "tickServer", 1000.0, &[1, 2, 3, 4]),
        node("me.jellysquid.sodium.render.Chunks", "build", 300.0, &[]),
        node("me.lithium.Fast", "tick", 100.0, &[]),
        node("java.lang.Thread", "sleep", 100.0, &[]),
        node("net.minecraft.class_1", "handler$zzz$lithium$shortcut", 50.0, &[]),
    ]
}

fn profile() -> Profile {
    Profile { threads: vec![Thread { name: "Server thread".into(), nodes: nodes(), roots: vec![0] }, Thread { name: "Idle helper".into(), nodes: vec![node("a.B", "c", 5.0, &[])], roots: vec![0] }], interval_us: 4000, start_ms: Some(1_000), end_ms: Some(61_000), ..Default::default() }
}

fn as_json(p: &Profile) -> serde_json::Value {
    json!({
        "type": "sampler",
        "metadata": { "interval": p.interval_us, "startTime": p.start_ms, "endTime": p.end_ms },
        "threads": p.threads.iter().map(|t| json!({
            "name": t.name,
            "children": t.nodes.iter().map(|n| json!({ "className": n.class, "methodName": n.method, "times": [n.total / 2.0, n.total / 2.0], "childrenRefs": n.refs })).collect::<Vec<_>>(),
            "childrenRefs": t.roots,
        })).collect::<Vec<_>>(),
    })
}

// ---- A minimal protobuf writer, the same wire format Spark's .sparkprofile uses ----
fn varint(mut v: u64, out: &mut Vec<u8>) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}
fn len(field: u32, body: &[u8], out: &mut Vec<u8>) {
    varint(u64::from(field) << 3 | 2, out);
    varint(body.len() as u64, out);
    out.extend(body);
}
fn num(field: u32, v: u64, out: &mut Vec<u8>) {
    varint(u64::from(field) << 3, out);
    varint(v, out);
}
fn proto(p: &Profile) -> Vec<u8> {
    let mut out = vec![];
    let mut meta = vec![];
    num(2, p.start_ms.unwrap() as u64, &mut meta);
    num(3, p.interval_us, &mut meta);
    num(11, p.end_ms.unwrap() as u64, &mut meta);
    len(1, &meta, &mut out);
    for t in &p.threads {
        let mut tb = vec![];
        len(1, t.name.as_bytes(), &mut tb);
        for n in &t.nodes {
            let mut nb = vec![];
            len(3, n.class.as_bytes(), &mut nb);
            len(4, n.method.as_bytes(), &mut nb);
            len(8, &n.total.to_le_bytes(), &mut nb); // packed doubles
            let mut refs = vec![];
            n.refs.iter().for_each(|r| varint(*r as u64, &mut refs));
            if !refs.is_empty() {
                len(9, &refs, &mut nb);
            }
            len(3, &nb, &mut tb);
        }
        let mut roots = vec![];
        t.roots.iter().for_each(|r| varint(*r as u64, &mut roots));
        len(5, &roots, &mut tb);
        len(2, &tb, &mut out);
    }
    out
}

fn row<'a>(r: &'a tick::TickReport, id: &str) -> &'a tick::Row {
    r.rows.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("no row for {id}: {:?}", r.rows.iter().map(|r| &r.id).collect::<Vec<_>>()))
}

#[test]
fn mods_get_their_share_of_busy_time_and_waiting_is_left_out() {
    let w = standard();
    let json = serde_json::to_vec(&as_json(&profile())).unwrap();
    let r = tick::import_bytes(&w.core, &w.id, "profile.json", &json, None).unwrap();
    assert_eq!(r.thread, "Server thread", "the game's own thread is the default");
    // 1000 ms total, 100 sleeping, 450 left in Minecraft itself, 300 + 100 + 50 in mods.
    assert_eq!(row(&r, "sodium").share, 33.3);
    assert_eq!(row(&r, "lithium").share, 16.6, "its own class plus the mixin code it put into Minecraft");
    assert_eq!(r.groups.iter().find(|g| g.name == "Minecraft").unwrap().share, 50.0);
    assert_eq!(r.idle_share, 10.0);
    assert_eq!(r.samples, 225, "900 ms at 4 ms a sample");
    assert_eq!(r.duration_s, Some(60));
    let total: f64 = r.rows.iter().map(|x| x.share).sum::<f64>() + r.groups.iter().map(|g| g.share).sum::<f64>();
    assert!(total <= 100.0 + 1e-9 && total > 99.0, "shares add up to at most 100, got {total}");
    // Names come from the jar, and the rows are sorted biggest first.
    assert_eq!(row(&r, "sodium").title, "Sodium");
    assert!(r.rows.windows(2).all(|p| p[0].share >= p[1].share));
    assert_eq!(row(&r, "sodium").hot[0].name, "Chunks.build");
    assert_eq!(r.footnote, "Sampled over 60s of tick time only. This is not frame rate.");
}

#[test]
fn few_samples_are_low_confidence() {
    let w = standard();
    let r = tick::import_bytes(&w.core, &w.id, "p.json", &serde_json::to_vec(&as_json(&profile())).unwrap(), None).unwrap();
    // Sodium has 300 ms / 4 ms = 75 samples, under the 200 line.
    assert_eq!((row(&r, "sodium").samples, row(&r, "sodium").confidence), (75, Confidence::Low));
    let mut big = profile();
    big.threads[0].nodes[1].total = 4000.0;
    big.threads[0].nodes[0].total = 4700.0;
    let r = tick::import_bytes(&w.core, &w.id, "p.json", &serde_json::to_vec(&as_json(&big)).unwrap(), None).unwrap();
    assert_eq!((row(&r, "sodium").samples, row(&r, "sodium").confidence), (1000, Confidence::Ok));
    assert_eq!(row(&r, "lithium").confidence, Confidence::Low);
}

#[test]
fn the_binary_sparkprofile_reads_the_same_as_the_json() {
    let w = standard();
    let a = tick::import_bytes(&w.core, &w.id, "p.json", &serde_json::to_vec(&as_json(&profile())).unwrap(), None).unwrap();
    let b = tick::import_bytes(&w.core, &w.id, "p.sparkprofile", &proto(&profile()), None).unwrap();
    let strip = |mut r: tick::TickReport| {
        r.generated_at = 0;
        r.source_name.clear();
        r
    };
    assert_eq!(strip(a), strip(b));
}

#[test]
fn a_package_two_mods_share_belongs_to_neither() {
    let w = world(&[("a.jar", mod_jar("alpha", "Alpha", &["com/shared/lib", "alpha/core"])), ("b.jar", mod_jar("beta", "Beta", &["com/shared/lib", "beta/core"]))]);
    let o = Owners::load(&w.core.instances.dir(&w.id).unwrap());
    assert_eq!(o.of_class("alpha.core.Thing").map(|i| o.mods[i].id.as_str()), Some("alpha"));
    assert_eq!(o.of_class("beta.core.sub.Deep").map(|i| o.mods[i].id.as_str()), Some("beta"), "the longest known package wins");
    assert_eq!(o.of_class("com.shared.lib.Util"), None, "a bundled library is nobody's");
    assert_eq!(o.of_class("net.minecraft.Foo"), None);
}

#[test]
fn spark_can_name_the_source_of_a_class_itself() {
    let w = standard();
    let mut v = as_json(&profile());
    v["classSources"] = json!({ "net.minecraft.class_1": "Sodium" });
    let r = tick::import_bytes(&w.core, &w.id, "p.json", &serde_json::to_vec(&v).unwrap(), None).unwrap();
    // The mixin class is now Sodium's, so Lithium loses its 50 ms to it.
    assert_eq!(row(&r, "lithium").share, 11.1);
    assert_eq!(row(&r, "sodium").share, 38.8);
}

#[test]
fn another_thread_can_be_chosen_and_a_wrong_one_is_refused() {
    let w = standard();
    let bytes = serde_json::to_vec(&as_json(&profile())).unwrap();
    let r = tick::import_bytes(&w.core, &w.id, "p.json", &bytes, Some("Idle helper")).unwrap();
    assert_eq!(r.thread, "Idle helper");
    assert_eq!(r.threads.iter().filter(|t| t.selected).count(), 1);
    assert_eq!(r.threads.len(), 2);
    assert!(tick::import_bytes(&w.core, &w.id, "p.json", &bytes, Some("Nope")).is_err());
}

#[test]
fn files_that_are_not_profiles_are_refused_with_a_reason() {
    let w = standard();
    for (bytes, why) in [(&b""[..], "empty"), (b"{\"type\":\"heap\"}", "no threads"), (b"\x0a\xff\xff\xff\xff\xff", "damaged")] {
        let e = tick::import_bytes(&w.core, &w.id, "x", bytes, None).unwrap_err().to_string();
        assert!(e.contains("Spark profile"), "{why}: {e}");
    }
}

#[test]
fn a_minecraft_debug_report_only_names_mods_in_its_section_names() {
    let w = standard();
    let text = "---- Minecraft Profiler Results ----\n// comment\nVersion: 1.21.1\nTime span: 10005 ms\nTick span: 200 ticks\n\n--- BEGIN PROFILE DUMP ---\n\n[00] root - 100.00%/100.00%\n[01]   | tick - 80.00%/80.00%\n[02]   |   | lithium_ai - 20.00%/16.00%\n[01]   | render - 20.00%/20.00%\n\n--- END PROFILE DUMP ---\n";
    let r = tick::import_bytes(&w.core, &w.id, "report.txt", text.as_bytes(), None).unwrap();
    assert_eq!(r.kind, "debug-report");
    assert_eq!(row(&r, "lithium").share, 16.0);
    assert_eq!(r.groups[0].share, 84.0, "everything not named for a mod stays under Minecraft");
    assert_eq!((r.samples, row(&r, "lithium").confidence), (200, Confidence::Ok));
    assert!(r.notes.iter().any(|n| n.contains("names sections, not mods")));
}

#[test]
fn tick_data_is_never_called_fps() {
    let w = standard();
    let r = tick::import_bytes(&w.core, &w.id, "p.json", &serde_json::to_vec(&as_json(&profile())).unwrap(), None).unwrap();
    let text = serde_json::to_string(&r).unwrap().to_lowercase();
    assert!(!text.contains("fps") && !text.contains("frame rate\"") , "{text}");
    assert!(r.footnote.contains("not frame rate"));
    let src = include_str!("tick.rs");
    let literals: Vec<&str> = src.lines().filter(|l| l.contains('"') && l.to_lowercase().contains("fps")).collect();
    assert!(literals.iter().all(|l| l.trim_start().starts_with("//")), "tick.rs shows the word fps to people: {literals:?}");
}

#[test]
fn the_last_report_is_kept_per_pack() {
    let w = standard();
    assert!(tick::latest(&w.core, &w.id).is_none());
    let r = tick::import_bytes(&w.core, &w.id, "p.json", &serde_json::to_vec(&as_json(&profile())).unwrap(), None).unwrap();
    assert_eq!(tick::latest(&w.core, &w.id), Some(r));
}

#[test]
fn only_spark_links_are_accepted() {
    assert_eq!(tick::link_id("https://spark.lucko.me/AbC123xyz"), Some("AbC123xyz".into()));
    assert_eq!(tick::link_id("https://spark.lucko.me/AbC123xyz?hl=1#x"), Some("AbC123xyz".into()));
    assert_eq!(tick::link_id("AbC123xyz"), Some("AbC123xyz".into()));
    for bad in ["https://evil.example/AbC123xyz", "https://spark.lucko.me.evil.example/AbC123xyz", "https://spark.lucko.me/", "../etc/passwd", "ab", "http://127.0.0.1/abc123"] {
        assert_eq!(tick::link_id(bad), None, "{bad}");
    }
}

/// A tiny web server that counts requests. Returns its address and the log.
async fn serve(body: Vec<u8>, status: u16) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let log: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = format!("http://{}", l.local_addr().unwrap());
    let log2 = log.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let (log, body) = (log2.clone(), body.clone());
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let line = String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_owned();
                log.lock().unwrap().push(line);
                let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&body).await;
            });
        }
    });
    (addr, log)
}

#[tokio::test]
async fn a_pasted_link_is_fetched_once_and_then_read_from_the_saved_copy() {
    let w = standard();
    let (base, log) = serve(serde_json::to_vec(&as_json(&profile())).unwrap(), 200).await;
    let a = tick::import_link(&w.core, &w.id, "https://spark.lucko.me/AbC123xyz", None, &base).await.unwrap();
    assert_eq!(a.source_name, "spark.lucko.me/AbC123xyz");
    assert_eq!(row(&a, "sodium").share, 33.3);
    assert_eq!(log.lock().unwrap().as_slice(), ["GET /AbC123xyz?raw=1&full=true HTTP/1.1"], "only the profile id is sent");
    let b = tick::import_link(&w.core, &w.id, "AbC123xyz", Some("Server thread"), &base).await.unwrap();
    assert_eq!(b.rows, a.rows);
    assert_eq!(log.lock().unwrap().len(), 1, "the second import used the saved copy");
}

#[tokio::test]
async fn a_link_that_fails_or_is_not_a_profile_is_explained_and_not_saved() {
    let w = standard();
    let (gone, _) = serve(vec![], 404).await;
    let e = tick::import_link(&w.core, &w.id, "AbC123xyz", None, &gone).await.unwrap_err().to_string();
    assert!(e.contains("status 404"), "{e}");
    let (junk, _) = serve(b"<html>hi</html>".to_vec(), 200).await;
    assert!(tick::import_link(&w.core, &w.id, "ZzZ999yyy", None, &junk).await.is_err());
    assert!(!w.core.dirs.root.join("cache/spark/ZzZ999yyy.json").exists(), "a page that is not a profile is not cached");
    let e = tick::import_link(&w.core, &w.id, "https://example.com/AbC123xyz", None, &junk).await.unwrap_err().to_string();
    assert!(e.contains("not a spark.lucko.me link"));
}

#[test]
fn the_import_leaves_the_pack_alone() {
    let w = standard();
    let dir = w.core.instances.dir(&w.id).unwrap();
    let before: Vec<_> = walk(&dir);
    tick::import_bytes(&w.core, &w.id, "p.json", &serde_json::to_vec(&as_json(&profile())).unwrap(), None).unwrap();
    assert_eq!(walk(&dir), before, "nothing was written into the pack");
    let _ = spark::parse;
}

fn walk(p: &std::path::Path) -> Vec<(String, u64)> {
    let mut out = vec![];
    for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
        let m = e.metadata().unwrap();
        if m.is_dir() {
            out.extend(walk(&e.path()));
        } else {
            out.push((e.path().to_string_lossy().into_owned(), m.len()));
        }
    }
    out.sort();
    out
}

// ---- Tier 2: measured frame cost ----

use super::bench::{self, Flag, Request, Runner};
use crate::play::{Events, GameEvent};
use futures::future::BoxFuture;
use std::sync::{atomic::AtomicBool, Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Normal,
    /// Starts and never reports.
    Hang,
    /// Closes at once.
    Crash,
    /// Closes unless needed.jar is enabled, like a mod others depend on.
    NeedsMod,
}

struct Seen {
    mods: Vec<String>,
    flagged: bool,
    world: bool,
}

struct FakeGame {
    mode: Mode,
    seen: Mutex<Vec<Seen>>,
    started: AtomicUsize,
}

impl FakeGame {
    fn new(mode: Mode) -> Self {
        FakeGame { mode, seen: Default::default(), started: AtomicUsize::new(0) }
    }
}

impl Runner for FakeGame {
    fn start<'a>(&'a self, core: &'a Arc<Core>, id: &'a str, _: Option<&'a str>, events: Events) -> BoxFuture<'a, crate::Result<()>> {
        Box::pin(async move {
            self.started.fetch_add(1, Ordering::SeqCst);
            let dir = core.instances.dir(id)?;
            let flag: Option<Flag> = std::fs::read(dir.join(bench::FLAG_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok());
            let mut mods: Vec<String> = std::fs::read_dir(dir.join("mods"))?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            mods.sort();
            let world = flag.as_ref().is_some_and(|f| dir.join("saves").join(&f.world).join("level.dat").is_file());
            self.seen.lock().unwrap().push(Seen { mods: mods.clone(), flagged: flag.as_ref().is_some_and(|f| f.benchmark), world });
            let (tx, rx) = tokio::sync::oneshot::channel::<()>();
            core.running.lock().unwrap().insert(id.to_owned(), tx);
            let (core, id, mode) = (core.clone(), id.to_owned(), self.mode);
            tokio::spawn(async move {
                let has = |n: &str| mods.iter().any(|m| m == n);
                // The Probe does nothing without the flag, exactly like the real one.
                let works = flag.as_ref().is_some_and(|f| f.benchmark) && has("berger-probe.jar");
                if mode == Mode::Crash || (mode == Mode::NeedsMod && !has("needed.jar")) {
                    events(GameEvent::Log(format!("Exception in thread main at {}/saves", std::env::var("HOME").unwrap_or_default())));
                    core.running.lock().unwrap().remove(&id);
                    events(GameEvent::Exit { code: Some(1), secs: 3 });
                    return;
                }
                if works && mode != Mode::Hang {
                    let f = flag.unwrap();
                    let ms = 8.0 + if has("heavy.jar") { 4.0 } else { 0.0 } + if has("light.jar") { 1.0 } else { 0.0 };
                    let passes: Vec<_> = (0..f.passes).map(|_| json!({ "frame_ms": (0..120).map(|i| ms + (i % 5) as f64 * 0.01).collect::<Vec<_>>() })).collect();
                    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
                    std::fs::write(core.instances.dir(&id).unwrap().join(bench::RESULT_FILE), serde_json::to_vec(&json!({ "run_id": f.run_id, "complete": true, "passes": passes })).unwrap()).unwrap();
                }
                let _ = rx.await; // the launcher closes the game
                core.running.lock().unwrap().remove(&id);
                events(GameEvent::Exit { code: Some(0), secs: 1 });
            });
            Ok(())
        })
    }
}

struct Bench {
    core: Arc<Core>,
    id: String,
}

fn bench_world(loader: &str) -> Bench {
    let core = Arc::new(Core::at(temp("bench")).unwrap());
    let mut inst = core.instances.create("Pack", loader, "1.21.1").unwrap();
    inst.ready = true;
    inst.version_id = Some("fabric-loader-0.16.9-1.21.1".into());
    inst.loader_version = Some("0.16.9".into());
    core.instances.save(&inst).unwrap();
    let dir = core.instances.dir(&inst.id).unwrap();
    for n in ["heavy", "light", "needed"] {
        std::fs::write(dir.join("mods").join(format!("{n}.jar")), mod_jar(n, n, &[n])).unwrap();
    }
    std::fs::write(dir.join("mods/off.jar.disabled"), mod_jar("off", "off", &["off"])).unwrap();
    std::fs::write(dir.join("config/heavy.json"), "{}").unwrap();
    std::fs::write(dir.join("options.txt"), "renderDistance:32\n").unwrap();
    std::fs::create_dir_all(dir.join("saves/Bench/region")).unwrap();
    std::fs::write(dir.join("saves/Bench/level.dat"), b"nbt").unwrap();
    std::fs::write(dir.join("saves/Bench/region/r.0.0.mca"), vec![9u8; 5000]).unwrap();
    let probe = mod_jar("berger-probe", "Berger Probe", &["dev/berger/probe"]);
    std::fs::create_dir_all(core.dirs.root.join("probe")).unwrap();
    std::fs::write(bench::probe_path(&core, "fabric"), probe).unwrap();
    Bench { core, id: inst.id }
}

fn req(b: &Bench, isolate: &[&str]) -> Request {
    Request { id: b.id.clone(), world: "Bench".into(), account: None, render_distance: 12, isolate: isolate.iter().map(|s| s.to_string()).collect(), run_timeout_secs: Some(10), poll_ms: Some(10), passes: Some(3), pass_seconds: Some(1) }
}

async fn go_bench(b: &Bench, game: &FakeGame, r: Request) -> crate::Result<bench::Outcome> {
    bench::run(&b.core, game, r, Arc::new(|_| {}), Arc::new(AtomicBool::new(false))).await
}

#[tokio::test]
async fn a_benchmark_measures_the_pack_then_each_mod_taken_out_and_leaves_nothing_behind() {
    let b = bench_world("fabric");
    let src = b.core.instances.dir(&b.id).unwrap();
    let before = walk(&src);
    let game = FakeGame::new(Mode::Normal);
    let out = go_bench(&b, &game, req(&b, &["heavy.jar", "light.jar"])).await.unwrap();
    assert_eq!(out.status, "done");
    let r = out.report.unwrap();
    assert_eq!(r.label, "measured fps", "only this tier says fps");

    // 13 ms a frame for the whole pack, 9 without the heavy mod, 12 without the light one.
    assert_eq!(r.baseline.status, "ok");
    assert_eq!(r.baseline.passes.len(), 3);
    assert!((r.baseline.fps_avg - 1000.0 / 13.02).abs() < 0.5, "{}", r.baseline.fps_avg);
    let heavy = &r.isolations[0];
    let light = &r.isolations[1];
    assert_eq!((heavy.file.as_str(), light.file.as_str()), ("heavy.jar", "light.jar"));
    assert!(heavy.gain_fps > 30.0 && light.gain_fps > 3.0 && heavy.gain_fps > light.gain_fps * 5.0, "{} {}", heavy.gain_fps, light.gain_fps);
    assert!(heavy.delta_p95_ms < -3.5 && light.delta_p95_ms < -0.5, "{} {}", heavy.delta_p95_ms, light.delta_p95_ms);

    // Three game starts, each in a flagged copy that had the Probe, the world, and the right mod switched off.
    let seen = game.seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    assert!(seen.iter().all(|s| s.flagged && s.world && s.mods.contains(&"berger-probe.jar".to_string())));
    assert!(seen[0].mods.contains(&"heavy.jar".into()) && seen[0].mods.contains(&"off.jar.disabled".into()));
    assert!(!seen[1].mods.contains(&"heavy.jar".into()) && seen[1].mods.contains(&"heavy.jar.disabled".into()) && seen[1].mods.contains(&"light.jar".into()));
    assert!(seen[2].mods.contains(&"light.jar.disabled".into()) && seen[2].mods.contains(&"heavy.jar".into()));

    // The real pack is byte for byte what it was, every copy is gone, and nothing is still running.
    assert_eq!(walk(&src), before);
    assert_eq!(b.core.instances.list().unwrap().len(), 1);
    assert!(b.core.running.lock().unwrap().is_empty());
    assert_eq!(bench::latest(&b.core, &b.id), Some(r));
    assert!(!bench::is_flagged(&src));
}

#[tokio::test]
async fn cancelling_closes_the_game_and_deletes_the_copy() {
    let b = bench_world("fabric");
    let game = FakeGame::new(Mode::Hang);
    let (core, id) = (b.core.clone(), b.id.clone());
    let notify: bench::Notify = Arc::new(move |e| {
        if e.stage == "baseline" && e.message.starts_with("Measuring") {
            assert!(bench::cancel(&core, &id));
        }
    });
    let out = bench::run(&b.core, &game, req(&b, &["heavy.jar"]), notify, Arc::new(AtomicBool::new(false))).await.unwrap();
    assert_eq!((out.status.as_str(), out.report.is_none()), ("cancelled", true));
    assert_eq!(game.started.load(Ordering::SeqCst), 1, "it did not go on to the next run");
    assert!(b.core.running.lock().unwrap().is_empty(), "the game was told to close");
    assert_eq!(b.core.instances.list().unwrap().len(), 1, "the copy was deleted");
    assert!(bench::latest(&b.core, &b.id).is_none());
    assert!(!bench::cancel(&b.core, &b.id), "nothing is running to cancel any more");
}

#[tokio::test]
async fn a_game_that_never_reports_is_stopped_at_the_time_limit() {
    let b = bench_world("fabric");
    let game = FakeGame::new(Mode::Hang);
    let mut r = req(&b, &[]);
    r.run_timeout_secs = Some(1);
    let e = go_bench(&b, &game, r).await.unwrap_err().to_string();
    assert!(e.contains("baseline run did not finish") && e.contains("within 1 seconds"), "{e}");
    assert!(b.core.running.lock().unwrap().is_empty());
    assert_eq!(b.core.instances.list().unwrap().len(), 1);
}

#[tokio::test]
async fn a_crash_is_reported_with_its_last_line_and_the_home_folder_hidden() {
    let b = bench_world("fabric");
    let e = go_bench(&b, &FakeGame::new(Mode::Crash), req(&b, &[])).await.unwrap_err().to_string();
    assert!(e.contains("closed after 3 seconds with code 1") && e.contains("Exception in thread main"), "{e}");
    if let Ok(h) = std::env::var("HOME") {
        if h.len() > 2 {
            assert!(!e.contains(&h) && e.contains('~'), "{e}");
        }
    }
    assert_eq!(b.core.instances.list().unwrap().len(), 1);
}

#[tokio::test]
async fn a_mod_the_game_cannot_start_without_gets_no_number_but_the_rest_still_do() {
    let b = bench_world("fabric");
    let out = go_bench(&b, &FakeGame::new(Mode::NeedsMod), req(&b, &["needed.jar", "heavy.jar"])).await.unwrap();
    let r = out.report.unwrap();
    assert_eq!(r.isolations[0].measure.status, "failed");
    assert!(r.isolations[0].measure.error.as_ref().unwrap().contains("closed after"));
    assert_eq!(r.isolations[1].measure.status, "ok");
    assert!(r.notes.iter().any(|n| n.contains("probably needed by other mods")));
    assert_eq!(b.core.instances.list().unwrap().len(), 1);
}

#[tokio::test]
async fn bad_requests_are_refused_before_anything_is_copied() {
    // No Probe installed.
    let b = bench_world("fabric");
    std::fs::remove_file(bench::probe_path(&b.core, "fabric")).unwrap();
    let e = go_bench(&b, &FakeGame::new(Mode::Normal), req(&b, &[])).await.unwrap_err().to_string();
    assert!(e.contains("Berger Probe is not installed"), "{e}");
    // A file in its place that is not the Probe.
    std::fs::write(bench::probe_path(&b.core, "fabric"), mod_jar("something-else", "x", &["x"])).unwrap();
    assert!(go_bench(&b, &FakeGame::new(Mode::Normal), req(&b, &[])).await.unwrap_err().to_string().contains("not a Berger Probe jar"));
    std::fs::write(bench::probe_path(&b.core, "fabric"), mod_jar("berger-probe", "p", &["p"])).unwrap();
    // Other loaders are not supported yet.
    let q = bench_world("neoforge");
    assert!(go_bench(&q, &FakeGame::new(Mode::Normal), req(&q, &[])).await.unwrap_err().to_string().contains("Fabric packs for now"));
    // A world that is not there, a mod that is not there, too many mods, and a running game.
    let g = FakeGame::new(Mode::Normal);
    let mut r = req(&b, &[]);
    r.world = "Nope".into();
    assert!(go_bench(&b, &g, r).await.unwrap_err().to_string().contains("no world called Nope"));
    assert!(go_bench(&b, &g, req(&b, &["missing.jar"])).await.unwrap_err().to_string().contains("not an enabled mod"));
    assert!(go_bench(&b, &g, req(&b, &["off.jar.disabled"])).await.unwrap_err().to_string().contains("not an enabled mod"));
    assert!(go_bench(&b, &g, req(&b, &["a.jar"; 7])).await.unwrap_err().to_string().contains("at most 6"));
    let (tx, _rx) = tokio::sync::oneshot::channel();
    b.core.running.lock().unwrap().insert(b.id.clone(), tx);
    assert!(go_bench(&b, &g, req(&b, &[])).await.unwrap_err().to_string().contains("Close the game first"));
    assert_eq!(g.started.load(Ordering::SeqCst), 0, "no game was started for any of them");
    assert_eq!(b.core.instances.list().unwrap().len(), 1, "and no copy was left behind");
}

#[tokio::test]
async fn a_benchmark_copy_cannot_be_benchmarked_and_leftovers_are_swept_on_start() {
    let b = bench_world("fabric");
    // A copy left by a crash, and an ordinary pack that merely has benchmark in its name.
    let left = b.core.instances.create("Benchmark Pack", "fabric", "1.21.1").unwrap();
    let ld = b.core.instances.dir(&left.id).unwrap();
    std::fs::write(ld.join(bench::FLAG_FILE), serde_json::to_vec(&json!({"benchmark":true,"run_id":"x","world":"W","render_distance":12,"warmup_frames":200,"passes":3,"pass_seconds":20,"time_of_day":6000,"source_pack":"pack"})).unwrap()).unwrap();
    let lookalike = b.core.instances.create("Benchmark Notes", "fabric", "1.21.1").unwrap();
    std::fs::write(b.core.instances.dir(&lookalike.id).unwrap().join(bench::FLAG_FILE), r#"{"benchmark":false,"run_id":"x","world":"","render_distance":12,"warmup_frames":1,"passes":1,"pass_seconds":1,"time_of_day":0,"source_pack":""}"#).unwrap();
    let mut flagged = b.core.instances.get(&left.id).unwrap();
    flagged.ready = true;
    flagged.version_id = Some("v".into());
    b.core.instances.save(&flagged).unwrap();
    let mut r = req(&b, &[]);
    r.id = left.id.clone();
    assert!(go_bench(&b, &FakeGame::new(Mode::Normal), r).await.unwrap_err().to_string().contains("benchmark copy"));

    let root = b.core.dirs.root.clone();
    let reopened = Core::at(root).unwrap();
    let names: Vec<String> = reopened.instances.list().unwrap().into_iter().map(|i| i.name).collect();
    assert!(!names.contains(&"Benchmark Pack".to_string()), "the flagged copy is gone: {names:?}");
    assert!(names.contains(&"Benchmark Notes".to_string()) && names.contains(&"Pack".to_string()), "benchmark: false is left alone: {names:?}");
}

#[test]
fn only_an_explicit_true_flag_makes_a_benchmark_copy() {
    let d = temp("flag");
    assert!(!bench::is_flagged(&d) && bench::quick_play_world(&d).is_none());
    for (text, flagged) in [("", false), ("{}", false), ("not json", false), (r#"{"benchmark":"true"}"#, false)] {
        std::fs::write(d.join(bench::FLAG_FILE), text).unwrap();
        assert_eq!(bench::is_flagged(&d), flagged, "{text}");
    }
    assert!(bench::supports_quick_play("1.20") && bench::supports_quick_play("1.21.4") && bench::supports_quick_play("26.1"));
    assert!(!bench::supports_quick_play("1.19.4") && !bench::supports_quick_play("24w14a"));
}

#[test]
fn frame_numbers_are_worked_out_the_plain_way() {
    let frames: Vec<f64> = (1..=100).map(f64::from).collect();
    let p = bench::pass_of(&frames);
    assert_eq!((p.frames, p.p50_ms, p.p95_ms, p.p99_ms), (100, 50.0, 95.0, 99.0));
    assert_eq!(p.fps_avg, 19.8, "100 frames in 5.05 seconds");
    assert_eq!(bench::percentile(&[], 50.0), 0.0);
    assert_eq!(bench::pass_of(&[f64::NAN, -1.0, 0.0]).frames, 0, "bad numbers are not frames");
}

#[test]
fn a_result_that_does_not_belong_to_the_run_or_is_incomplete_is_not_used() {
    let want = Flag { benchmark: true, run_id: "r1".into(), world: "W".into(), render_distance: 12, warmup_frames: 200, passes: 2, pass_seconds: 20, time_of_day: 6000, source_pack: "p".into() };
    let judged = |v: serde_json::Value| bench::judge_for_test("x", &v, &want);
    let frames = |n: usize| json!({ "frame_ms": vec![10.0; n] });
    let good = judged(json!({"run_id":"r1","complete":true,"passes":[frames(60),frames(60)]}));
    assert_eq!((good.status.as_str(), good.fps_avg, good.p50_ms), ("ok", 100.0, 10.0));
    let why = |v: serde_json::Value| judged(v).error.unwrap_or_else(|| "accepted".into());
    assert!(why(json!({"run_id":"other","complete":true,"passes":[frames(60),frames(60)]})).contains("different run"));
    assert!(why(json!({"run_id":"r1","complete":true,"passes":[frames(60)]})).contains("1 of 2"));
    assert!(why(json!({"run_id":"r1","complete":false,"passes":[frames(60),frames(60)]})).contains("2 of 2"), "a run that did not say it was complete is not used");
    assert!(why(json!({"run_id":"r1","complete":true,"passes":[frames(60),frames(5)]})).contains("too few"));
    assert!(why(json!({"run_id":"r1","error":"no world","passes":[]})).contains("Probe stopped: no world"));
}
