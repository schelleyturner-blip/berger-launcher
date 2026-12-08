//! End to end tests of the preview against a stand-in Modrinth that keeps a log of every request it gets.
use super::{
    export,
    nbt::build::*,
    plan::{Level, ModVerdict, Options, Plan},
    preview::{preview_with, LoaderBuild},
};
use crate::{audit::{hash, scan::tests::{fake_class, jar}}, modrinth::Modrinth, Core};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

// ---- A stand-in for Modrinth ----

type Handler = Arc<dyn Fn(&str, &str, &HashMap<String, String>, &Value) -> String + Send + Sync>;

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?'));
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Runs a tiny HTTP server. Returns its address and the log of "METHOD /path" lines it received.
async fn serve(handler: Handler) -> (String, Arc<Mutex<Vec<String>>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(vec![]));
    let l = log.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else { break };
            let (handler, l) = (handler.clone(), l.clone());
            tokio::spawn(async move {
                let mut raw = Vec::new();
                let mut buf = vec![0u8; 65536];
                let (head_end, want) = loop {
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(p) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&raw[..p]).to_lowercase();
                        let len = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                        break (p + 4, len);
                    }
                };
                while raw.len() < head_end + want {
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                }
                let text = String::from_utf8_lossy(&raw[..head_end]).into_owned();
                let first = text.lines().next().unwrap_or("");
                let mut parts = first.split(' ');
                let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                let q: HashMap<String, String> = query.split('&').filter(|p| !p.is_empty()).filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), decode(v))).collect();
                let body: Value = serde_json::from_slice(&raw[head_end..]).unwrap_or(Value::Null);
                l.lock().unwrap().push(format!("{method} {path}"));
                let out = handler(method, path, &q, &body);
                let res = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len());
                let _ = s.write_all(res.as_bytes()).await;
            });
        }
    });
    (url, log)
}

// ---- A small world of projects ----

struct Proj {
    id: &'static str,
    slug: &'static str,
    title: &'static str,
    cats: Vec<&'static str>,
    /// Builds for the target Minecraft version, newest first.
    target: Vec<Value>,
}

fn build(id: &str, project: &str, number: &str, kind: &str, deps: Vec<(&str, &str)>) -> Value {
    json!({
        "id": id, "project_id": project, "version_number": number, "version_type": kind, "game_versions": ["1.21.4"], "loaders": ["fabric"],
        "files": [{"url": format!("http://downloads.invalid/{id}.jar"), "filename": format!("{id}.jar"), "primary": true, "hashes": {"sha512": format!("{id}-512")}, "size": 1000}],
        "dependencies": deps.into_iter().map(|(p, t)| json!({"project_id": p, "version_id": null, "dependency_type": t})).collect::<Vec<_>>(),
    })
}

fn old(id: &str, project: &str, number: &str) -> Value {
    json!({"id": id, "project_id": project, "version_number": number, "version_type": "release", "game_versions": ["1.21.1"], "loaders": ["fabric"], "files": [], "dependencies": []})
}

struct World {
    projects: Vec<Proj>,
    /// Hash of a jar in the pack to the version it is.
    source: HashMap<String, Value>,
    /// The loaders asked for in each "update" request.
    loaders_seen: Arc<Mutex<Vec<Value>>>,
}

fn handler(w: Arc<World>) -> Handler {
    Arc::new(move |method, path, q, body| {
        let info = |p: &Proj| json!({"id": p.id, "slug": p.slug, "title": p.title, "project_type": "mod", "categories": p.cats, "downloads": 1000});
        let find = |key: &str| w.projects.iter().find(|p| p.id == key || p.slug == key);
        match (method, path) {
            ("POST", "/version_files") => {
                let mut out = serde_json::Map::new();
                for h in body["hashes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    if let Some(v) = w.source.get(h) {
                        out.insert(h.to_string(), v.clone());
                    }
                }
                Value::Object(out).to_string()
            }
            ("POST", "/version_files/update") => {
                w.loaders_seen.lock().unwrap().push(body["loaders"].clone());
                let mut out = serde_json::Map::new();
                if body["game_versions"] == json!(["1.21.4"]) {
                    for h in body["hashes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                        let Some(src) = w.source.get(h) else { continue };
                        if let Some(b) = src["project_id"].as_str().and_then(find).and_then(|p| p.target.first()) {
                            out.insert(h.to_string(), b.clone());
                        }
                    }
                }
                Value::Object(out).to_string()
            }
            ("GET", "/projects") => {
                let ids: Vec<String> = serde_json::from_str(q.get("ids").map(String::as_str).unwrap_or("[]")).unwrap_or_default();
                Value::Array(ids.iter().filter_map(|i| find(i)).map(info).collect()).to_string()
            }
            ("GET", "/versions") => "[]".into(),
            ("GET", "/search") => {
                let facets = q.get("facets").cloned().unwrap_or_default();
                let hits: Vec<Value> = w
                    .projects
                    .iter()
                    .filter(|p| !p.target.is_empty() && p.cats.iter().any(|c| facets.contains(&format!("categories:{c}"))))
                    .map(|p| json!({"project_id": p.id, "slug": p.slug, "title": p.title, "author": "a", "description": "d", "downloads": 500, "categories": p.cats}))
                    .collect();
                json!({"hits": hits, "total_hits": hits.len()}).to_string()
            }
            ("GET", p) if p.starts_with("/project/") => {
                let rest = &p["/project/".len()..];
                match rest.split_once('/') {
                    Some((key, "version")) => find(key).map(|p| Value::Array(p.target.clone())).unwrap_or(json!([])).to_string(),
                    None => find(rest).map(info).unwrap_or(Value::Null).to_string(),
                    _ => "{}".into(),
                }
            }
            _ => "{}".into(),
        }
    })
}

// ---- A pack to preview ----

struct Fixture {
    core: Core,
    id: String,
    dir: PathBuf,
    log: Arc<Mutex<Vec<String>>>,
    loaders_seen: Arc<Mutex<Vec<Value>>>,
}

fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("berger-up-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

fn mod_jar(n: &str) -> Vec<u8> {
    jar(&[("fabric.mod.json", format!(r#"{{"id":"{n}"}}"#).into_bytes()), (&format!("{n}/Main.class"), fake_class(&["java/lang/Object"]))])
}

/// The ten mods used by most tests. See the asserts in `the_matrix` for what each should become.
/// File name, bytes, and the Modrinth project the file is a version of (empty if it is not on Modrinth).
type Jars = Vec<(&'static str, Vec<u8>, &'static str)>;

fn matrix_world() -> (Jars, Vec<Proj>) {
    let host = jar(&[("fabric.mod.json", br#"{"id":"host"}"#.to_vec()), ("META-INF/jars/inner-lib-1.0.jar", vec![1, 2, 3]), ("host/Main.class", fake_class(&["java/lang/Object"]))]);
    let jars = vec![
        ("sodium.jar", mod_jar("sodium"), "SOD"),
        ("lithium.jar", mod_jar("lithium"), "LIT"),
        ("indium.jar", mod_jar("indium"), "IND"),
        ("fancy.jar", mod_jar("fancy"), "FANCY"),
        ("needy.jar", mod_jar("needy"), "NEEDY"),
        ("betaonly.jar", mod_jar("betaonly"), "BETA"),
        ("dead.jar", mod_jar("dead"), "DEAD"),
        ("needsdead.jar", mod_jar("needsdead"), "NEEDSDEAD"),
        ("host.jar", host, "HOST"),
        ("homemade.jar", mod_jar("homemade"), ""),
    ];
    let p = |id, slug, title, cats: Vec<&'static str>, target: Vec<Value>| Proj { id, slug, title, cats, target };
    let projects = vec![
        p("SOD", "sodium", "Sodium", vec!["optimization", "fabric"], vec![build("sod-t", "SOD", "0.6.5", "release", vec![])]),
        p("LIT", "lithium", "Lithium", vec!["optimization", "fabric"], vec![build("lit-t", "LIT", "0.14.0", "release", vec![])]),
        p("IND", "indium", "Indium", vec!["library", "fabric"], vec![]),
        p("FANCY", "fancy", "Fancy", vec!["decoration"], vec![build("fancy-t", "FANCY", "2.0", "release", vec![("LIB", "required"), ("LIB2", "required")])]),
        p("LIB", "lib", "Lib", vec!["library"], vec![]),
        p("LIB2", "lib2", "Lib Two", vec!["library"], vec![build("lib2-t", "LIB2", "1.0", "release", vec![])]),
        p("NEEDY", "needy", "Needy", vec!["adventure"], vec![build("needy-t", "NEEDY", "1.1", "release", vec![("FAPI", "required"), ("SOD", "incompatible")])]),
        p("FAPI", "fabric-api", "Fabric API", vec!["library"], vec![build("fapi-t", "FAPI", "0.110", "release", vec![])]),
        p("BETA", "betaonly", "Beta Only", vec!["utility"], vec![build("beta-t", "BETA", "3.0-beta.1", "beta", vec![])]),
        p("DEAD", "dead", "Dead Mod", vec!["magic"], vec![]),
        p("NEEDSDEAD", "needsdead", "Needs Dead", vec!["magic"], vec![build("nd-t", "NEEDSDEAD", "1.0", "release", vec![("DEAD", "required")])]),
        p("HOST", "host", "Host", vec!["utility"], vec![build("host-t", "HOST", "1.0", "release", vec![])]),
        p("OTHER", "other-magic", "Other Magic", vec!["magic"], vec![build("other-t", "OTHER", "1.0", "release", vec![])]),
        p("IRI", "iris", "Iris", vec!["decoration"], vec![build("iris-t", "IRI", "1.8", "release", vec![])]),
    ];
    (jars, projects)
}

async fn fixture(name: &str, loader: &str, jars: Jars, projects: Vec<Proj>) -> Fixture {
    let mut core = Core::at(temp(name)).unwrap();
    let inst = core.instances.create("Pack", loader, "1.21.1").unwrap();
    let dir = core.instances.dir(&inst.id).unwrap();
    std::fs::create_dir_all(dir.join("mods")).unwrap();
    let mut source = HashMap::new();
    for (file, bytes, project) in jars {
        std::fs::write(dir.join("mods").join(file), &bytes).unwrap();
        if !project.is_empty() {
            let h = hash::hash(&bytes);
            let v = old(&format!("{project}-old"), project, "1.0");
            source.insert(h.sha512, v.clone());
            source.insert(h.sha1, v);
        }
    }
    let loaders_seen = Arc::new(Mutex::new(vec![]));
    let (url, log) = serve(handler(Arc::new(World { projects, source, loaders_seen: loaders_seen.clone() }))).await;
    core.modrinth = Modrinth::with_base(core.http.clone(), url);
    Fixture { id: inst.id, dir, core, log, loaders_seen }
}

fn found() -> LoaderBuild {
    LoaderBuild::Found("0.16.9".into())
}

fn quiet(_: &str) {}

async fn run(f: &Fixture, options: Options) -> Plan {
    preview_with(&f.core, &f.id, "1.21.4", options, found(), &quiet).await.unwrap()
}

fn row<'a>(p: &'a Plan, file: &str) -> &'a super::plan::ModRow {
    p.mods.iter().find(|m| m.file == file).unwrap_or_else(|| panic!("no row for {file}"))
}

/// Add resource packs, shaders, worlds, settings and servers to the matrix pack.
fn add_files(dir: &Path) {
    let rp = |n: &str, fmt: u32| std::fs::write(dir.join("resourcepacks").join(n), jar(&[("pack.mcmeta", format!(r#"{{"pack":{{"pack_format":{fmt},"description":"x"}}}}"#).into_bytes())])).unwrap();
    std::fs::create_dir_all(dir.join("resourcepacks")).unwrap();
    rp("current.zip", 46);
    rp("close.zip", 45);
    rp("ancient.zip", 15);
    std::fs::create_dir_all(dir.join("shaderpacks")).unwrap();
    std::fs::write(dir.join("shaderpacks/Sample.zip"), b"shader").unwrap();
    for (name, dv, datapack) in [("Fresh", 3955, false), ("Ancient", 2000, true), ("Future", 99999, false)] {
        let w = dir.join("saves").join(name);
        std::fs::create_dir_all(&w).unwrap();
        let data = compound("", vec![compound("Data", vec![int("DataVersion", dv), compound("Version", vec![text("Name", "1.21.1")])])]);
        std::fs::write(w.join("level.dat"), gzip(&data)).unwrap();
        if datapack {
            std::fs::create_dir_all(w.join("datapacks/cool")).unwrap();
        }
    }
    std::fs::write(dir.join("options.txt"), "version:3955\nlang:en_us\n").unwrap();
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::write(dir.join("config/sodium.json"), r#"{"unknown_key":1}"#).unwrap();
    std::fs::create_dir_all(dir.join("screenshots")).unwrap();
    std::fs::write(dir.join("screenshots/a.png"), b"png").unwrap();
}

// ---- Tests ----

#[tokio::test]
async fn the_matrix() {
    let (jars, projects) = matrix_world();
    let f = fixture("matrix", "fabric", jars, projects).await;
    add_files(&f.dir);
    let p = run(&f, Options::default()).await;

    // Each mod gets the verdict and the reason it should.
    assert_eq!(row(&p, "sodium.jar").verdict, ModVerdict::Ready);
    assert_eq!(row(&p, "sodium.jar").to.as_ref().unwrap().version_number, "0.6.5");
    assert_eq!(row(&p, "sodium.jar").from.as_deref(), Some("1.0"));
    assert_eq!(row(&p, "lithium.jar").verdict, ModVerdict::Ready);

    let indium = row(&p, "indium.jar");
    assert_eq!(indium.verdict, ModVerdict::Replaced);
    assert!(indium.reason.contains("Sodium") && indium.reason.contains("0.6.0"), "{}", indium.reason);

    // A mod whose requirement has no build cannot be Ready, even though its own build exists.
    let fancy = row(&p, "fancy.jar");
    assert_eq!(fancy.verdict, ModVerdict::NoTarget);
    assert_eq!(fancy.blocked_by.as_deref(), Some("Lib"));
    assert!(fancy.reason.contains("2.0") && fancy.reason.contains("Lib"), "{}", fancy.reason);
    // Blocking spreads along a chain: needsdead needs dead, which has no build.
    assert_eq!(row(&p, "needsdead.jar").verdict, ModVerdict::NoTarget);
    assert_eq!(row(&p, "needsdead.jar").blocked_by.as_deref(), Some("Dead Mod"));

    // A missing requirement that has a build is added, and says who needs it.
    let needy = row(&p, "needy.jar");
    assert_eq!(needy.verdict, ModVerdict::Ready);
    let api = p.mods.iter().find(|m| m.title == "Fabric API").unwrap();
    assert_eq!((api.verdict, api.needed_by.clone()), (ModVerdict::Added, vec!["needy.jar".to_string()]));
    assert!(needy.notes.iter().any(|n| n.contains("Sodium")), "an incompatible mod in the pack is reported: {:?}", needy.notes);
    // ...but something only the blocked mod needed is not added.
    assert!(!p.mods.iter().any(|m| m.title == "Lib Two"), "a dependency of a mod that cannot be ready is dropped");

    // A beta is never picked on its own.
    let beta = row(&p, "betaonly.jar");
    assert_eq!(beta.verdict, ModVerdict::Beta);
    assert!(beta.reason.contains("beta") && beta.reason.contains("3.0-beta.1"));

    // Unknown files and files with no build say so, and dead mods get alternatives that the person must choose.
    assert_eq!(row(&p, "homemade.jar").verdict, ModVerdict::NoTarget);
    assert!(row(&p, "homemade.jar").reason.contains("cannot find"));
    let dead = row(&p, "dead.jar");
    assert_eq!(dead.verdict, ModVerdict::NoTarget);
    assert_eq!(dead.alternatives.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), vec!["Other Magic"]);

    // Bundled jars are listed and move with their host.
    let inner = p.mods.iter().find(|m| m.nested_in.as_deref() == Some("host.jar")).unwrap();
    assert_eq!((inner.verdict, inner.title.as_str()), (ModVerdict::Unchanged, "inner-lib-1.0.jar"));

    // Counts and score. 10 mods: ready sodium, lithium, needy, host. Replaced indium.
    let s = &p.summary;
    assert_eq!((s.mods, s.ready, s.replaced, s.beta, s.no_target, s.added, s.bundled), (10, 4, 1, 1, 4, 1, 1));
    assert_eq!(p.readiness, 50);

    // Resource packs.
    let rp = |n: &str| p.resource_packs.iter().find(|r| r.name == n).unwrap();
    assert_eq!(rp("current.zip").level, Level::Ready);
    assert_eq!(rp("close.zip").level, Level::Caution);
    assert_eq!(rp("ancient.zip").level, Level::Problem);
    assert!(rp("ancient.zip").reason.contains("31"), "{}", rp("ancient.zip").reason);

    // Worlds.
    let w = |n: &str| p.worlds.iter().find(|r| r.name == n).unwrap();
    assert_eq!(w("Fresh").level, Level::Ready);
    assert_eq!(w("Ancient").level, Level::Caution);
    assert!(w("Ancient").reason.contains("1.18") && w("Ancient").reason.contains("datapack"));
    assert_eq!(w("Future").level, Level::Problem);

    // Shaders: Iris is not in the pack but has a build, so it can be added in one click. Nothing is added unasked.
    let sh = &p.shaders[0];
    assert_eq!(sh.level, Level::Caution);
    assert_eq!(sh.action.as_ref().map(|a| (a.kind.as_str(), a.target.as_str())), Some(("add_mod", "iris")));
    assert!(!p.mods.iter().any(|m| m.title == "Iris"));

    // Settings and left-behind files are listed, with the new DataVersion.
    let opt = p.settings.iter().find(|r| r.name == "options.txt").unwrap();
    assert!(opt.reason.contains("3955") && opt.reason.contains("4189"), "{}", opt.reason);
    let config = p.settings.iter().find(|r| r.name.starts_with("config")).unwrap();
    assert!(config.reason.contains("unknown") || config.reason.contains("keeps any keys"));
    let left = p.settings.iter().find(|r| r.name == "Not copied").unwrap();
    assert!(left.details.iter().any(|d| d.starts_with("screenshots")) && left.details.iter().any(|d| d.starts_with("session.lock")));

    // The new pack is named after the old one and the target.
    assert_eq!(p.target.new_name, "Pack (1.21.4)");
    assert_eq!((p.target.data_version, p.target.resource_format), (Some(4189), Some(46)));
    assert!(p.target.loader_ok && p.target.loader == "fabric");
}

#[tokio::test]
async fn asking_for_iris_adds_it_and_clears_the_shader_caution() {
    let (jars, projects) = matrix_world();
    let f = fixture("iris", "fabric", jars, projects).await;
    add_files(&f.dir);
    let p = run(&f, Options { add: vec!["iris".into()], ..Default::default() }).await;
    let iris = p.mods.iter().find(|m| m.title == "Iris").unwrap();
    assert_eq!(iris.verdict, ModVerdict::Added);
    assert_eq!(p.shaders[0].level, Level::Ready);
    assert!(p.shaders[0].action.is_none());
    // The plan is the same for the same options, so a second run changes nothing.
    assert_eq!(p.mods, run(&f, Options { add: vec!["iris".into()], ..Default::default() }).await.mods);
}

#[tokio::test]
async fn picked_alternatives_and_allowed_betas_change_only_what_was_chosen() {
    let (jars, projects) = matrix_world();
    let f = fixture("picks", "fabric", jars, projects).await;
    let mut o = Options::default();
    o.pick.insert("dead.jar".into(), "OTHER".into());
    o.allow_beta.push("betaonly.jar".into());
    let p = run(&f, o).await;
    let dead = row(&p, "dead.jar");
    assert_eq!(dead.verdict, ModVerdict::Replaced);
    assert!(dead.title.contains("Other Magic") && dead.reason.contains("You picked"), "{} / {}", dead.title, dead.reason);
    assert_eq!(dead.to.as_ref().unwrap().version_number, "1.0");
    assert_eq!(row(&p, "betaonly.jar").verdict, ModVerdict::Ready);
    // needsdead needed dead.jar's project, which is now replaced by a different project, so it is still blocked.
    assert_eq!(row(&p, "needsdead.jar").verdict, ModVerdict::NoTarget);
    // Everything not chosen is as before.
    assert_eq!(row(&p, "fancy.jar").verdict, ModVerdict::NoTarget);
}

/// Everything under a folder: path, size and a hash of the content.
fn tree(root: &Path) -> BTreeMap<String, (u64, String)> {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<String, (u64, String)>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if p.is_dir() {
                out.insert(format!("{rel}/"), (0, String::new()));
                walk(&p, root, out);
            } else {
                let b = std::fs::read(&p).unwrap();
                out.insert(rel, (b.len() as u64, hash::hash(&b).sha512));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

#[tokio::test]
async fn a_preview_changes_nothing_on_disk_and_downloads_nothing() {
    let (jars, projects) = matrix_world();
    let f = fixture("readonly", "fabric", jars, projects).await;
    add_files(&f.dir);
    let (before_pack, before_all) = (tree(&f.dir), tree(&f.core.dirs.root));
    f.log.lock().unwrap().clear();

    let _ = run(&f, Options { add: vec!["iris".into()], ..Default::default() }).await;

    assert_eq!(tree(&f.dir), before_pack, "the pack is byte for byte the same");
    assert_eq!(tree(&f.core.dirs.root), before_all, "nothing was written anywhere in Berger's data folder either");
    // Only questions were asked. No request was for a jar, and nothing was sent anywhere but the API.
    let log = f.log.lock().unwrap().clone();
    assert!(!log.is_empty());
    assert!(log.iter().all(|l| l.starts_with("GET /") || l.starts_with("POST /version_files")), "{log:?}");
    assert!(log.iter().all(|l| !l.contains(".jar")), "{log:?}");
}

#[tokio::test]
async fn only_upgrades_are_allowed() {
    let (jars, projects) = matrix_world();
    let f = fixture("downgrade", "fabric", jars, projects).await;
    for target in ["1.21.1", "1.20.1", "1.21.4-pre1", "24w14a"] {
        let e = preview_with(&f.core, &f.id, target, Options::default(), found(), &quiet).await.unwrap_err().to_string();
        assert!(e.contains("never moves") || e.contains("release versions"), "{target}: {e}");
    }
    assert!(f.log.lock().unwrap().is_empty(), "refused before asking anyone anything");
}

#[tokio::test]
async fn a_loader_with_no_build_is_reported_and_the_rest_is_still_checked() {
    let (jars, projects) = matrix_world();
    let f = fixture("noloader", "fabric", jars, projects).await;
    let p = preview_with(&f.core, &f.id, "1.21.4", Options::default(), LoaderBuild::None, &quiet).await.unwrap();
    assert!(!p.target.loader_ok && p.target.loader_build.is_none());
    assert!(p.notes.iter().any(|n| n.contains("no build for Minecraft 1.21.4")));
    assert_eq!(p.summary.ready, 4);
    let p = preview_with(&f.core, &f.id, "1.21.4", Options::default(), LoaderBuild::Unknown("offline".into()), &quiet).await.unwrap();
    assert!(p.notes.iter().any(|n| n.contains("offline")));
}

#[tokio::test]
async fn a_quilt_pack_asks_for_fabric_builds_too_and_stays_quilt() {
    let (jars, projects) = matrix_world();
    let f = fixture("quilt", "quilt", jars, projects).await;
    let p = run(&f, Options::default()).await;
    assert_eq!(p.target.loader, "quilt");
    assert!(f.loaders_seen.lock().unwrap().iter().all(|l| l == &json!(["quilt", "fabric"])));
    assert!(p.notes.iter().any(|n| n.contains("Quilt") && n.contains("Fabric")));
}

#[tokio::test]
async fn two_hundred_mods_take_a_handful_of_requests() {
    let mut jars = vec![];
    let mut projects = vec![];
    let names: Vec<String> = (0..200).map(|i| format!("mod{i}")).collect();
    for n in &names {
        jars.push((Box::leak(format!("{n}.jar").into_boxed_str()) as &'static str, mod_jar(n), Box::leak(n.to_uppercase().into_boxed_str()) as &'static str));
        projects.push(Proj {
            id: Box::leak(n.to_uppercase().into_boxed_str()),
            slug: Box::leak(n.clone().into_boxed_str()),
            title: Box::leak(n.clone().into_boxed_str()),
            cats: vec!["utility"],
            target: vec![build(&format!("{n}-t"), &n.to_uppercase(), "2.0", "release", vec![])],
        });
    }
    let f = fixture("many", "fabric", jars, projects).await;
    let started = std::time::Instant::now();
    f.log.lock().unwrap().clear();
    let p = run(&f, Options::default()).await;
    assert!(started.elapsed().as_secs() < 15);
    assert_eq!((p.summary.mods, p.summary.ready, p.readiness), (200, 200, 100));
    let requests = f.log.lock().unwrap().len();
    assert!(requests <= 10, "200 mods were asked about in {requests} requests, so lookups are batched");
}

#[tokio::test]
async fn export_writes_both_files_outside_the_pack_and_the_json_reads_back() {
    let (jars, projects) = matrix_world();
    let f = fixture("export", "fabric", jars, projects).await;
    add_files(&f.dir);
    let p = run(&f, Options::default()).await;
    let before = tree(&f.dir);
    let out = export::write(&p, &f.core.dirs.root).unwrap();
    assert!(!out.starts_with(&f.dir));
    assert_eq!(tree(&f.dir), before);
    let back: Plan = serde_json::from_slice(&std::fs::read(out.join("upgrade-plan.json")).unwrap()).unwrap();
    assert_eq!(back, p);
    let md = std::fs::read_to_string(out.join("upgrade-plan.md")).unwrap();
    assert!(md.contains("5 of 10 mods ready") && md.contains("Pack (1.21.4)") && md.contains("Dead Mod") && md.contains("Other Magic"));
}

#[tokio::test]
async fn saved_servers_are_pinged_when_allowed_and_left_alone_when_not() {
    let (jars, projects) = matrix_world();
    let f = fixture("servers", "fabric", jars, projects).await;
    let addr = super::servers::tests::fake_server("1.20.4").await;
    let raw = compound("", vec![list_of_compounds("servers", vec![vec![text("name", "Friends"), text("ip", &addr)]])]);
    std::fs::write(f.dir.join("servers.dat"), raw).unwrap();
    let p = run(&f, Options::default()).await;
    assert_eq!((p.servers[0].level, p.summary.affected_servers), (Level::Caution, 1));
    assert_eq!(p.servers[0].reports.as_deref(), Some("1.20.4"));

    let mut s = f.core.settings.get();
    s.ping_servers = false;
    f.core.settings.set(s).unwrap();
    let before = tree(&f.dir);
    let p = run(&f, Options::default()).await;
    assert_eq!(p.servers[0].level, Level::Unchecked);
    assert_eq!(tree(&f.dir), before);
}

#[tokio::test]
async fn a_new_pack_name_that_is_taken_gets_a_number() {
    let (jars, projects) = matrix_world();
    let f = fixture("name", "fabric", jars, projects).await;
    f.core.instances.create("Pack (1.21.4)", "fabric", "1.21.4").unwrap();
    let p = run(&f, Options::default()).await;
    assert_eq!(p.target.new_name, "Pack (1.21.4) 2");
    assert!(p.notes.iter().any(|n| n.contains("already exists")));
}
