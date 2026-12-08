//! Jar Audit: tells you what each mod file is, without ever blocking the game by default.
//! Hashes identify a jar against Modrinth (and CurseForge, if a proxy is set). A static scan reads the jar in memory.
//! Nothing is deleted: a jar can be moved to quarantine and put back byte for byte.
pub mod hash;
pub mod quarantine;
pub mod scan;

mod cache;
mod registry;

use crate::{auth::now, content::{self, Kind}, Core, Error, Result};
use hash::Hashes;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
};

pub use quarantine::Quarantined;
pub use registry::Registry;

/// Registry answers are trusted for 30 days, then asked again.
pub const TTL_SECS: u64 = 30 * 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trust {
    /// The hash matches a published version, and we know which project.
    Verified,
    /// The hash matches a published file but the project could not be named.
    Known,
    /// No match anywhere. Plenty of good mods are like this (private builds, old files).
    Unknown,
    /// The static scan found enough to ask for a look. Never blocks by itself.
    Flagged,
}

/// What shows in the table for one jar.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub name: String,
    pub enabled: bool,
    pub size: u64,
    pub sha512: String,
    pub trust: Trust,
    pub registry: Option<Registry>,
    /// A registry answer exists (fresh or cached). False when offline or the lookup failed and nothing was cached.
    pub checked: bool,
    /// The registry answer came from the local cache.
    pub cached: bool,
    pub scan: Option<scan::Scan>,
    /// Set when the jar says it is for a different loader than the pack. Information only.
    pub loader_note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub entries: Vec<Entry>,
    pub offline: bool,
    pub note: Option<String>,
    pub unreadable: Vec<String>,
    pub quarantined: Vec<Quarantined>,
    pub audited_at: u64,
}

/// One jar after hashing and scanning.
pub(crate) struct Scanned {
    name: String,
    enabled: bool,
    size: u64,
    hashes: Hashes,
    scan: Option<scan::Scan>,
}

/// Trust level from what we know. A flagged scan wins, because that is what the person should look at first.
pub fn trust_of(scan: Option<&scan::Scan>, registry: Option<&Registry>) -> Trust {
    if scan.is_some_and(|s| s.flagged) {
        Trust::Flagged
    } else {
        match registry {
            Some(r) if r.project.is_some() => Trust::Verified,
            Some(_) => Trust::Known,
            None => Trust::Unknown,
        }
    }
}

/// Is this declared loader fine for the pack? Quilt runs Fabric mods and NeoForge runs Forge mods of its era.
fn loader_ok(pack: &str, declared: &str) -> bool {
    pack == declared || matches!((pack, declared), ("quilt", "fabric") | ("neoforge", "forge") | ("forge", "neoforge"))
}

pub fn loader_note(pack_loader: &str, scan: &scan::Scan) -> Option<String> {
    if scan.loaders.is_empty() || scan.loaders.iter().any(|l| loader_ok(pack_loader, l)) {
        return None;
    }
    Some(format!("Built for {}, and this pack uses {}", scan.loaders.join(" and "), pack_loader))
}

fn hash_and_scan(path: &Path, size: u64, cache: Option<&cache::Cache>) -> std::io::Result<(Hashes, Option<scan::Scan>)> {
    if size > scan::MAX_JAR_BYTES {
        let h = hash::hash_reader(std::fs::File::open(path)?)?;
        let note = scan::Scan { obfuscation: "none".into(), incomplete: Some("Larger than 200 MB, so it was not scanned".into()), ..Default::default() };
        return Ok((h, Some(note)));
    }
    let data = std::fs::read(path)?;
    let h = hash::hash(&data);
    let scan = match cache.and_then(|c| c.scan(&h.sha512)) {
        Some(s) => s,
        None => scan::scan(&data, scan::TIMEOUT),
    };
    Ok((h, Some(scan)))
}

/// Registry answers from the cache, by SHA-512, with the time each was fetched.
type Known = HashMap<String, (Option<Registry>, u64)>;

/// Hash and scan every jar in a pack's mods folder, several at a time. Scans are kept in the cache.
/// Registry answers already in the cache come back too, with the time they were fetched.
pub(crate) fn stage_local(pack: &Path, db: &Path) -> Result<(Vec<Scanned>, Known, Vec<String>)> {
    let items: Vec<content::Item> = content::list(pack, Kind::Mod)?.into_iter().filter(|i| !i.is_dir).collect();
    let mods = pack.join(Kind::Mod.dir());
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<std::io::Result<Scanned>>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8).min(items.len().max(1));
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                let cache = cache::Cache::open(db);
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(item) = items.get(i) else { break };
                    let done = hash_and_scan(&mods.join(&item.name), item.size, cache.as_ref())
                        .map(|(hashes, scan)| Scanned { name: item.name.clone(), enabled: item.enabled, size: item.size, hashes, scan });
                    slots.lock().unwrap()[i] = Some(done);
                }
            });
        }
    });
    let (mut ok, mut unreadable) = (vec![], vec![]);
    for (item, slot) in items.iter().zip(slots.into_inner().unwrap()) {
        match slot {
            Some(Ok(s)) => ok.push(s),
            _ => unreadable.push(item.name.clone()),
        }
    }
    let mut known = HashMap::new();
    if let Some(c) = cache::Cache::open(db) {
        for s in &ok {
            if let Some(scan) = s.scan.as_ref().filter(|s| s.incomplete.is_none()) {
                c.put_scan(&s.hashes.sha512, scan);
            }
            if let Some(r) = c.registry(&s.hashes.sha512) {
                known.insert(s.hashes.sha512.clone(), r);
            }
        }
    }
    Ok((ok, known, unreadable))
}

fn join_err(e: tokio::task::JoinError) -> Error {
    Error::Other(format!("Audit stopped: {e}"))
}

impl Core {
    /// Audit a pack's mods. `refresh` ignores cached registry answers. With `audit_offline` set, nothing touches the network.
    pub async fn audit(&self, id: &str, refresh: bool) -> Result<Report> {
        let inst = self.instances.get(id)?;
        let pack = self.instances.dir(id)?;
        let settings = self.settings.get();
        let db = self.dirs.audit_db();
        let offline = settings.audit_offline;

        let (p, d) = (pack.clone(), db.clone());
        let (scanned, mut known, unreadable) = tokio::task::spawn_blocking(move || stage_local(&p, &d)).await.map_err(join_err)??;

        let mut fresh: HashMap<String, Option<Registry>> = HashMap::new();
        let mut note = None;
        let stale = |at: u64| now().saturating_sub(at) >= TTL_SECS;
        let mut need: Vec<&Hashes> = vec![];
        for s in &scanned {
            let h = &s.hashes;
            let has_fresh = known.get(&h.sha512).is_some_and(|(_, at)| !stale(*at)) && !refresh;
            if !has_fresh && !need.iter().any(|n| n.sha512 == h.sha512) {
                need.push(h);
            }
        }
        if offline {
            if !need.is_empty() {
                note = Some("Audit is set to offline, so registry answers come from the local cache and the scan only.".to_string());
            }
        } else if !need.is_empty() {
            let proxy = settings.curseforge_proxy.trim().to_string();
            match registry::lookup(&self.modrinth, &self.http, &need, &proxy).await {
                Ok(found) => {
                    let (c_db, at) = (db.clone(), now());
                    // An answer is only kept when every lookup behind it worked.
                    let mut keep: Vec<(String, Option<Registry>)> = vec![];
                    for h in &need {
                        let r = found.matches.get(&h.sha512).cloned();
                        fresh.insert(h.sha512.clone(), r.clone());
                        if !found.uncacheable.contains(&h.sha512) {
                            keep.push((h.sha512.clone(), r));
                        }
                    }
                    let _ = tokio::task::spawn_blocking(move || {
                        if let Some(c) = cache::Cache::open(&c_db) {
                            for (sha, r) in &keep {
                                c.put_registry(sha, r.as_ref(), at);
                            }
                        }
                    })
                    .await;
                }
                Err(e) => note = Some(format!("Could not reach the registry ({e}). Showing cached answers and the local scan.")),
            }
        }

        let entries = scanned
            .into_iter()
            .map(|s| {
                let sha = s.hashes.sha512.clone();
                let (registry, checked, cached) = match fresh.remove(&sha) {
                    Some(r) => (r, true, false),
                    None => match known.remove(&sha) {
                        Some((r, _)) => (r, true, true),
                        None => (None, false, false),
                    },
                };
                let trust = trust_of(s.scan.as_ref(), registry.as_ref());
                let loader_note = s.scan.as_ref().and_then(|sc| loader_note(&inst.loader, sc));
                Entry { name: s.name, enabled: s.enabled, size: s.size, sha512: sha, trust, registry, checked, cached, scan: s.scan, loader_note }
            })
            .collect();
        Ok(Report { entries, offline, note, unreadable, quarantined: quarantine::list(&pack), audited_at: now() })
    }

    /// Names of jars the scan flags, from local work only. Used by the optional launch block.
    pub async fn flagged_jars(&self, id: &str) -> Result<Vec<String>> {
        let (pack, db) = (self.instances.dir(id)?, self.dirs.audit_db());
        let (scanned, _, _) = tokio::task::spawn_blocking(move || stage_local(&pack, &db)).await.map_err(join_err)??;
        Ok(scanned.into_iter().filter(|s| s.enabled && s.scan.as_ref().is_some_and(|sc| sc.flagged)).map(|s| s.name).collect())
    }

    /// Move a jar out of the mods folder into quarantine. A backup is taken first.
    pub fn quarantine_mod(&self, id: &str, name: &str, reason: &str) -> Result<Quarantined> {
        let pack = self.instances.dir(id)?;
        content::safe_name(name)?;
        self.snapshot(id, "before quarantine");
        quarantine::quarantine(&pack, name, reason)
    }

    /// Put a quarantined jar back where it came from.
    pub fn restore_mod(&self, id: &str, stored: &str) -> Result<String> {
        quarantine::restore(&self.instances.dir(id)?, stored)
    }

    pub fn quarantined(&self, id: &str) -> Result<Vec<Quarantined>> {
        Ok(quarantine::list(&self.instances.dir(id)?))
    }
}


#[cfg(test)]
mod tests {
    use super::scan::tests::{fake_class, jar};
    use super::*;
    use crate::modrinth::Modrinth;
    use std::{path::PathBuf, sync::{atomic::AtomicUsize, Arc}};

    /// A stand-in for Modrinth that knows exactly one SHA-512 and counts every request it gets.
    async fn fake_modrinth(known_sha512: String) -> (String, Arc<AtomicUsize>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = listener.accept().await else { break };
                h.fetch_add(1, Ordering::SeqCst);
                let mut buf = vec![0u8; 65536];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                let body = if req.starts_with("GET /projects") {
                    r#"[{"id":"PROJ","title":"Cool Mod","project_type":"mod"}]"#.to_string()
                } else if req.contains("\"sha512\"") {
                    format!(r#"{{"{known_sha512}":{{"id":"v1","project_id":"PROJ","version_number":"1.2.3","version_type":"release","game_versions":[],"loaders":[],"files":[]}}}}"#)
                } else {
                    "{}".to_string()
                };
                let res = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = s.write_all(res.as_bytes()).await;
            }
        });
        (url, hits)
    }

    fn setup(name: &str) -> (Core, String, PathBuf) {
        let root = std::env::temp_dir().join(format!("berger-audit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let core = Core::at(root.clone()).unwrap();
        let inst = core.instances.create("P", "fabric", "1.21.1").unwrap();
        let mods = core.instances.dir(&inst.id).unwrap().join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        (core, inst.id, mods)
    }

    fn good_jar() -> Vec<u8> {
        jar(&[("fabric.mod.json", br#"{"id":"coolmod"}"#.to_vec()), ("cool/Main.class", fake_class(&["java/lang/Object"]))])
    }

    #[tokio::test]
    async fn a_published_jar_is_verified_and_one_more_byte_makes_it_unknown() {
        let (mut core, id, mods) = setup("verify");
        let bytes = good_jar();
        let (url, _) = fake_modrinth(hash::hash(&bytes).sha512).await;
        core.modrinth = Modrinth::with_base(core.http.clone(), url);
        std::fs::write(mods.join("cool.jar"), &bytes).unwrap();
        let mut changed = bytes.clone();
        changed.push(0);
        std::fs::write(mods.join("cool-edited.jar"), &changed).unwrap();

        let r = core.audit(&id, false).await.unwrap();
        let by = |n: &str| r.entries.iter().find(|e| e.name == n).unwrap();
        let ok = by("cool.jar");
        assert_eq!(ok.trust, Trust::Verified);
        assert_eq!(ok.registry.as_ref().unwrap().project.as_deref(), Some("Cool Mod"));
        assert_eq!(ok.registry.as_ref().unwrap().matched_by, "sha512");
        assert!(ok.checked && !ok.cached);
        assert_eq!(by("cool-edited.jar").trust, Trust::Unknown);
        assert!(by("cool-edited.jar").checked);
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[tokio::test]
    async fn offline_setting_makes_no_network_calls_and_cached_answers_are_labeled() {
        let (mut core, id, mods) = setup("offline");
        let bytes = good_jar();
        let (url, hits) = fake_modrinth(hash::hash(&bytes).sha512).await;
        core.modrinth = Modrinth::with_base(core.http.clone(), url);
        std::fs::write(mods.join("cool.jar"), &bytes).unwrap();
        std::fs::write(mods.join("other.jar"), jar(&[("a.txt", vec![1])])).unwrap();

        // Offline from the start: nothing is asked, nothing is known.
        let mut st = core.settings.get();
        st.audit_offline = true;
        core.settings.set(st.clone()).unwrap();
        let r = core.audit(&id, false).await.unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 0);
        assert!(r.offline && r.entries.iter().all(|e| !e.checked && e.trust == Trust::Unknown));

        // Online once, to fill the cache.
        st.audit_offline = false;
        core.settings.set(st.clone()).unwrap();
        let r = core.audit(&id, false).await.unwrap();
        assert_eq!(r.entries.iter().find(|e| e.name == "cool.jar").unwrap().trust, Trust::Verified);
        let after_online = hits.load(Ordering::SeqCst);
        assert!(after_online >= 2);
        // A second run is answered from the cache alone.
        let r = core.audit(&id, false).await.unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), after_online);
        assert!(r.entries.iter().all(|e| e.cached));

        // Offline again, even with refresh asked for: still no calls, cached verdicts kept and labeled.
        st.audit_offline = true;
        core.settings.set(st).unwrap();
        let r = core.audit(&id, true).await.unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), after_online);
        let e = r.entries.iter().find(|e| e.name == "cool.jar").unwrap();
        assert_eq!((e.trust, e.cached, e.checked), (Trust::Verified, true, true));

        // Refresh while online asks again.
        let mut st = core.settings.get();
        st.audit_offline = false;
        core.settings.set(st).unwrap();
        core.audit(&id, true).await.unwrap();
        assert!(hits.load(Ordering::SeqCst) > after_online);
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[tokio::test]
    async fn an_unreachable_registry_falls_back_to_the_cache_with_a_note() {
        let (mut core, id, mods) = setup("down");
        std::fs::write(mods.join("cool.jar"), good_jar()).unwrap();
        // nothing listens on port 1
        core.modrinth = Modrinth::with_base(core.http.clone(), "http://127.0.0.1:1".into());
        let r = core.audit(&id, false).await.unwrap();
        assert!(r.note.unwrap().contains("Could not reach"));
        assert_eq!(r.entries[0].trust, Trust::Unknown);
        assert!(!r.entries[0].checked);
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[tokio::test]
    async fn a_dropper_is_flagged_with_its_rules_even_when_the_registry_knows_the_file() {
        let (mut core, id, mods) = setup("flag");
        let evil = jar(&[("evil/Dropper.class", fake_class(&["java/lang/Runtime", "getRuntime", "exec", "java/net/URL", "openConnection", "java/util/Base64"]))]);
        let (url, _) = fake_modrinth(hash::hash(&evil).sha512).await;
        core.modrinth = Modrinth::with_base(core.http.clone(), url);
        std::fs::write(mods.join("evil.jar"), &evil).unwrap();
        std::fs::write(mods.join("fine.jar"), good_jar()).unwrap();

        let r = core.audit(&id, false).await.unwrap();
        let e = r.entries.iter().find(|e| e.name == "evil.jar").unwrap();
        assert_eq!(e.trust, Trust::Flagged);
        assert!(e.registry.is_some(), "registry info is still shown");
        let rules: Vec<&str> = e.scan.as_ref().unwrap().hits.iter().map(|h| h.rule.as_str()).collect();
        assert!(["runs-programs", "opens-network", "encodes-data"].iter().all(|r| rules.contains(r)), "{rules:?}");
        assert_eq!(r.entries.iter().find(|e| e.name == "fine.jar").unwrap().trust, Trust::Unknown);
        assert_eq!(core.flagged_jars(&id).await.unwrap(), vec!["evil.jar"]);

        // quarantine takes it out of the mods folder and the flag list; restore brings it back identical
        let q = core.quarantine_mod(&id, "evil.jar", "flagged").unwrap();
        assert!(core.flagged_jars(&id).await.unwrap().is_empty());
        assert_eq!(core.quarantined(&id).unwrap(), vec![q.clone()]);
        assert_eq!(core.audit(&id, false).await.unwrap().quarantined.len(), 1);
        core.restore_mod(&id, &q.stored).unwrap();
        assert_eq!(hash::hash(&std::fs::read(mods.join("evil.jar")).unwrap()).sha512, q.sha512);
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[test]
    fn trust_levels_and_loader_notes() {
        let reg = |project: Option<&str>| Registry { source: "modrinth".into(), project_id: "P".into(), project: project.map(String::from), version: None, matched_by: "sha512".into() };
        let flagged = scan::Scan { flagged: true, ..Default::default() };
        assert_eq!(trust_of(None, Some(&reg(Some("X")))), Trust::Verified);
        assert_eq!(trust_of(None, Some(&reg(None))), Trust::Known);
        assert_eq!(trust_of(None, None), Trust::Unknown);
        assert_eq!(trust_of(Some(&flagged), Some(&reg(Some("X")))), Trust::Flagged);
        let forge = scan::Scan { loaders: vec!["forge".into()], ..Default::default() };
        assert!(loader_note("fabric", &forge).unwrap().contains("Built for forge"));
        assert!(loader_note("neoforge", &forge).is_none());
        assert!(loader_note("quilt", &scan::Scan { loaders: vec!["fabric".into()], ..Default::default() }).is_none());
        assert!(loader_note("fabric", &scan::Scan::default()).is_none());
    }

    /// Run with `cargo test --release -- --ignored hash_pass`. Debug builds hash far too slowly to mean anything.
    #[test]
    #[ignore = "timing check, release builds only"]
    fn hash_pass_over_100mb_of_mods_is_fast_when_warm() {
        let (core, id, mods) = setup("perf");
        let mut x = 7u32;
        for i in 0..20 {
            let blob: Vec<u8> = (0..5_000_000).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 24) as u8 }).collect();
            std::fs::write(mods.join(format!("m{i}.jar")), jar(&[("data.bin", blob), ("a/B.class", fake_class(&["x"]))])).unwrap();
        }
        let pack = core.instances.dir(&id).unwrap();
        let db = core.dirs.audit_db();
        let cold = std::time::Instant::now();
        stage_local(&pack, &db).unwrap();
        let cold = cold.elapsed();
        let warm = std::time::Instant::now();
        let (s, _, _) = stage_local(&pack, &db).unwrap();
        let warm = warm.elapsed();
        eprintln!("20 jars, {} MB: cold {cold:?}, warm {warm:?}", s.iter().map(|s| s.size).sum::<u64>() / 1_000_000);
        assert!(warm.as_secs_f32() < 3.0);
        let _ = std::fs::remove_dir_all(core.root());
    }
}
