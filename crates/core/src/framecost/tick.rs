//! Tier 1: tick cost share. Splits sampled time between the mods in a pack.
//!
//! This is tick time from a profiler, not frame rate, so nothing here is ever called fps. Time is counted where the
//! sampler found the program: in a mod's own classes, in Minecraft, in the loader, or in Java. Time Minecraft spends
//! because a mod asked it to is counted under Minecraft, so this shows where the code runs, not who is to blame.
use super::{owners::Owners, spark};
use crate::{Core, Error, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path};

/// Rows with fewer samples than this are marked Low confidence.
pub const LOW_SAMPLES: u64 = 200;
const MAX_FILE: u64 = 200 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Ok,
    Low,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hot {
    pub name: String,
    pub ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub file: String,
    /// Percent of busy time, rounded down to 0.1.
    pub share: f64,
    pub samples: u64,
    pub confidence: Confidence,
    /// Where this mod's time went, biggest first.
    pub hot: Vec<Hot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub share: f64,
    pub samples: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreadInfo {
    pub name: String,
    pub ms: f64,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TickReport {
    pub schema: u32,
    pub generated_at: u64,
    pub pack_id: String,
    /// "spark" or "debug-report"
    pub kind: String,
    pub source_name: String,
    pub thread: String,
    pub threads: Vec<ThreadInfo>,
    pub samples: u64,
    pub duration_s: Option<u64>,
    /// Time spent waiting, which is healthy and not counted in the shares.
    pub idle_share: f64,
    pub rows: Vec<Row>,
    /// Minecraft, the mod loader, Java, and anything that could not be matched.
    pub groups: Vec<Group>,
    pub footnote: String,
    pub notes: Vec<String>,
}

pub fn footnote(duration_s: Option<u64>) -> String {
    match duration_s {
        Some(s) if s > 0 => format!("Sampled over {s}s of tick time only. This is not frame rate."),
        _ => "Sampled tick time only. This is not frame rate.".into(),
    }
}

fn floor1(x: f64) -> f64 {
    (x * 10.0).floor() / 10.0
}

/// Time spent waiting rather than working.
fn idle(class: &str, method: &str) -> bool {
    let runtime = ["java.", "jdk.", "sun."].iter().any(|p| class.starts_with(p));
    runtime && matches!(method, "sleep" | "sleep0" | "park" | "parkNanos" | "parkUntil" | "wait" | "wait0" | "await" | "awaitNanos" | "waitForTasks")
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Who {
    Mod(usize),
    Minecraft,
    Loader,
    Java,
    Unmatched,
}

fn group_of(class: &str) -> Who {
    let starts = |ps: &[&str]| ps.iter().any(|p| class.starts_with(p));
    if starts(&["net.minecraft.", "com.mojang."]) {
        Who::Minecraft
    } else if starts(&["net.fabricmc.", "net.neoforged.", "net.minecraftforge.", "cpw.mods.", "org.quiltmc.", "org.spongepowered."]) {
        Who::Loader
    } else if starts(&["java.", "javax.", "jdk.", "sun.", "com.sun.", "org.lwjgl.", "io.netty.", "it.unimi.", "com.google.", "org.apache.", "org.slf4j.", "org.objectweb."]) {
        Who::Java
    } else {
        Who::Unmatched
    }
}

struct Acc {
    ms: f64,
    hot: HashMap<String, f64>,
}

/// The default thread: the game's own, whichever side the profile came from.
fn default_thread(p: &spark::Profile) -> Option<usize> {
    for want in ["Server thread", "Render thread", "Client thread"] {
        if let Some(i) = p.threads.iter().position(|t| t.name == want && t.total() > 0.0) {
            return Some(i);
        }
    }
    p.threads.iter().enumerate().max_by(|a, b| a.1.total().total_cmp(&b.1.total())).map(|(i, _)| i)
}

pub fn analyze(profile: &spark::Profile, owners: &Owners, pack_id: &str, source_name: &str, thread: Option<&str>) -> Result<TickReport> {
    let ti = match thread {
        Some(name) => profile.threads.iter().position(|t| t.name == name).ok_or_else(|| Error::Other(format!("The profile has no thread called {name}.")))?,
        None => default_thread(profile).ok_or_else(|| Error::Other("The profile has no samples in it.".into()))?,
    };
    let t = &profile.threads[ti];
    let interval_ms = (profile.interval_us as f64 / 1000.0).max(0.001);

    let mut acc: HashMap<Who, Acc> = HashMap::new();
    let mut idle_ms = 0.0;
    let mut seen = vec![false; t.nodes.len()];
    let mut stack: Vec<usize> = t.roots.clone();
    while let Some(i) = stack.pop() {
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        let n = &t.nodes[i];
        let kids: Vec<usize> = n.refs.iter().copied().filter(|r| *r < t.nodes.len()).collect();
        let own = (n.total - kids.iter().map(|k| t.nodes[*k].total).sum::<f64>()).max(0.0);
        stack.extend(kids);
        if own <= 0.0 {
            continue;
        }
        if idle(&n.class, &n.method) {
            idle_ms += own;
            continue;
        }
        let who = profile
            .class_sources
            .get(&n.class)
            .and_then(|s| owners.of_source(s))
            .or_else(|| owners.of_class(&n.class))
            .or_else(|| owners.of_mixin(&n.method))
            .map(Who::Mod)
            .unwrap_or_else(|| group_of(&n.class));
        let a = acc.entry(who).or_insert_with(|| Acc { ms: 0.0, hot: HashMap::new() });
        a.ms += own;
        let short = n.class.rsplit('.').next().unwrap_or(&n.class);
        *a.hot.entry(format!("{short}.{}", n.method)).or_default() += own;
    }

    let busy: f64 = acc.values().map(|a| a.ms).sum();
    let total = busy + idle_ms;
    let samples_of = |ms: f64| (ms / interval_ms).round() as u64;
    let share_of = |ms: f64| if busy > 0.0 { floor1(ms / busy * 100.0) } else { 0.0 };

    let mut rows: Vec<Row> = acc
        .iter()
        .filter_map(|(w, a)| {
            let Who::Mod(i) = w else { return None };
            let o = &owners.mods[*i];
            let mut hot: Vec<Hot> = a.hot.iter().map(|(k, v)| Hot { name: k.clone(), ms: (v * 10.0).round() / 10.0 }).collect();
            hot.sort_by(|x, y| y.ms.total_cmp(&x.ms).then_with(|| x.name.cmp(&y.name)));
            hot.truncate(5);
            let samples = samples_of(a.ms);
            Some(Row { id: o.id.clone(), title: o.title.clone(), file: o.file.clone(), share: share_of(a.ms), samples, confidence: if samples < LOW_SAMPLES { Confidence::Low } else { Confidence::Ok }, hot })
        })
        .collect();
    rows.sort_by(|a, b| b.share.total_cmp(&a.share).then_with(|| b.samples.cmp(&a.samples)).then_with(|| a.title.cmp(&b.title)));

    let groups: Vec<Group> = [(Who::Minecraft, "Minecraft"), (Who::Loader, "Mod loader and mixins"), (Who::Java, "Java and libraries"), (Who::Unmatched, "Not matched to a mod")]
        .into_iter()
        .map(|(w, name)| {
            let ms = acc.get(&w).map(|a| a.ms).unwrap_or(0.0);
            Group { name: name.into(), share: share_of(ms), samples: samples_of(ms) }
        })
        .collect();

    let duration_s = match (profile.start_ms, profile.end_ms) {
        (Some(a), Some(b)) if b > a => Some(((b - a) as f64 / 1000.0).round() as u64),
        _ => None,
    };
    let mut notes = vec![];
    if busy <= 0.0 {
        notes.push("This thread has no busy time in it, only waiting.".into());
    }
    if !owners.mods.is_empty() && rows.is_empty() && busy > 0.0 {
        notes.push("No mod's classes appeared in the samples. Either the mods barely ran or the profile came from a different pack.".into());
    }
    notes.push("Time Minecraft spends because a mod asked for it is counted under Minecraft, so a mod can cost more than its row shows.".into());
    Ok(TickReport {
        schema: 1,
        generated_at: crate::auth::now(),
        pack_id: pack_id.into(),
        kind: "spark".into(),
        source_name: source_name.into(),
        thread: t.name.clone(),
        threads: profile.threads.iter().enumerate().map(|(i, x)| ThreadInfo { name: x.name.clone(), ms: x.total().round(), selected: i == ti }).collect(),
        samples: samples_of(busy),
        duration_s,
        idle_share: if total > 0.0 { floor1(idle_ms / total * 100.0) } else { 0.0 },
        rows,
        groups,
        footnote: footnote(duration_s),
        notes,
    })
}

// ---- Minecraft's own /debug report ----

fn looks_like_debug_report(text: &str) -> bool {
    text.contains("BEGIN PROFILE DUMP") || text.starts_with("---- Minecraft Profiler Results ----")
}

/// Minecraft's profiler groups time by named sections, not by packages. A section is given to a mod only when
/// its name contains that mod's id. Everything else stays under Minecraft.
pub fn analyze_debug_report(text: &str, owners: &Owners, pack_id: &str, source_name: &str) -> Result<TickReport> {
    let ticks: u64 = text.lines().find_map(|l| l.trim().strip_prefix("Tick span:")).and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse().ok()).unwrap_or(0);
    let secs: Option<u64> = text.lines().find_map(|l| l.trim().strip_prefix("Time span:")).and_then(|r| r.split_whitespace().next()).and_then(|n| n.parse::<f64>().ok()).map(|ms| (ms / 1000.0).round() as u64);

    // (depth, name, percent of whole)
    let mut nodes: Vec<(usize, String, f64)> = vec![];
    for line in text.lines() {
        let l = line.trim_end();
        let Some(rest) = l.strip_prefix('[') else { continue };
        let Some((num, body)) = rest.split_once(']') else { continue };
        if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Some((name, pcts)) = body.rsplit_once(" - ") else { continue };
        let Some((_, global)) = pcts.trim().split_once('/') else { continue };
        let Ok(g) = global.trim().trim_end_matches('%').parse::<f64>() else { continue };
        let depth = body.chars().take_while(|c| *c == ' ' || *c == '|').count();
        nodes.push((depth, name.trim().trim_start_matches('|').trim().to_owned(), g));
    }
    if nodes.is_empty() {
        return Err(Error::Other("This is not a Minecraft profiler report Berger can read.".into()));
    }
    // A section's own time is its total minus its children's.
    let mut own = vec![0.0; nodes.len()];
    for i in 0..nodes.len() {
        let depth = nodes[i].0;
        let (mut child_depth, mut kids) = (None, 0.0);
        for n in &nodes[i + 1..] {
            if n.0 <= depth {
                break;
            }
            if n.0 == *child_depth.get_or_insert(n.0) {
                kids += n.2;
            }
        }
        own[i] = (nodes[i].2 - kids).max(0.0);
    }
    let mut by_mod: HashMap<usize, (f64, HashMap<String, f64>)> = HashMap::new();
    let mut minecraft = 0.0;
    for (i, (_, name, _)) in nodes.iter().enumerate() {
        let lower = name.to_lowercase();
        let hit = owners.mods.iter().position(|m| m.id.len() >= 4 && lower.contains(&m.id.to_lowercase()));
        match hit {
            Some(m) => {
                let e = by_mod.entry(m).or_default();
                e.0 += own[i];
                *e.1.entry(name.clone()).or_default() += own[i];
            }
            None => minecraft += own[i],
        }
    }
    let busy: f64 = by_mod.values().map(|v| v.0).sum::<f64>() + minecraft;
    let share = |x: f64| if busy > 0.0 { floor1(x / busy * 100.0) } else { 0.0 };
    let mut rows: Vec<Row> = by_mod
        .iter()
        .map(|(i, (x, hot))| {
            let o = &owners.mods[*i];
            let mut hot: Vec<Hot> = hot.iter().map(|(k, v)| Hot { name: k.clone(), ms: (v * 100.0).round() / 100.0 }).collect();
            hot.sort_by(|a, b| b.ms.total_cmp(&a.ms));
            hot.truncate(5);
            Row { id: o.id.clone(), title: o.title.clone(), file: o.file.clone(), share: share(*x), samples: ticks, confidence: if ticks < LOW_SAMPLES { Confidence::Low } else { Confidence::Ok }, hot }
        })
        .collect();
    rows.sort_by(|a, b| b.share.total_cmp(&a.share).then_with(|| a.title.cmp(&b.title)));
    Ok(TickReport {
        schema: 1,
        generated_at: crate::auth::now(),
        pack_id: pack_id.into(),
        kind: "debug-report".into(),
        source_name: source_name.into(),
        thread: "Game tick".into(),
        threads: vec![],
        samples: ticks,
        duration_s: secs,
        idle_share: 0.0,
        rows,
        groups: vec![Group { name: "Minecraft".into(), share: share(minecraft), samples: ticks }],
        footnote: footnote(secs),
        notes: vec!["Minecraft's own report names sections, not mods. Only sections whose name contains a mod's id are given to that mod, so most time stays under Minecraft. A Spark profile gives a much better split.".into()],
    })
}

// ---- Entry points ----

fn latest_path(core: &Core, pack_id: &str) -> std::path::PathBuf {
    core.dirs.root.join("frame-cost").join(pack_id).join("tick-latest.json")
}

/// The last report made for this pack, if any.
pub fn latest(core: &Core, pack_id: &str) -> Option<TickReport> {
    serde_json::from_slice(&std::fs::read(latest_path(core, pack_id)).ok()?).ok()
}

fn remember(core: &Core, r: &TickReport) {
    let p = latest_path(core, &r.pack_id);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(b) = serde_json::to_vec_pretty(r) {
        let _ = std::fs::write(p, b);
    }
}

/// Read profile data and split it between the pack's mods.
pub fn import_bytes(core: &Core, pack_id: &str, name: &str, bytes: &[u8], thread: Option<&str>) -> Result<TickReport> {
    let pack = core.instances.dir(pack_id)?;
    let owners = Owners::load(&pack);
    let report = match std::str::from_utf8(bytes) {
        Ok(t) if looks_like_debug_report(t) => analyze_debug_report(t, &owners, pack_id, name)?,
        _ => analyze(&spark::parse(bytes)?, &owners, pack_id, name, thread)?,
    };
    remember(core, &report);
    Ok(report)
}

pub fn import_file(core: &Core, pack_id: &str, path: &Path, thread: Option<&str>) -> Result<TickReport> {
    let meta = std::fs::metadata(path).map_err(|_| Error::Other("Berger cannot open that file.".into()))?;
    if meta.len() > MAX_FILE {
        return Err(Error::Other("That file is over 200 MB, which is too big to be a Spark profile.".into()));
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    import_bytes(core, pack_id, &name, &std::fs::read(path)?, thread)
}

/// The profile id in a Spark link, or a bare id.
pub fn link_id(input: &str) -> Option<String> {
    let t = input.trim();
    let id = match t.strip_prefix("https://").or_else(|| t.strip_prefix("http://")) {
        Some(rest) => {
            let (host, path) = rest.split_once('/')?;
            if host != "spark.lucko.me" {
                return None;
            }
            path.split(['?', '#', '/']).next()?
        }
        None => t,
    };
    (id.len() >= 6 && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| id.to_owned())
}

/// Fetch a pasted Spark link once. A second import of the same link reads the saved copy and uses no network.
pub async fn import_link(core: &Core, pack_id: &str, link: &str, thread: Option<&str>, base: &str) -> Result<TickReport> {
    let id = link_id(link).ok_or_else(|| Error::Other("That is not a spark.lucko.me link. Paste the address Spark gave you, such as https://spark.lucko.me/abc123.".into()))?;
    let cache = core.dirs.root.join("cache").join("spark").join(format!("{id}.json"));
    let bytes = match std::fs::read(&cache) {
        Ok(b) => b,
        Err(_) => {
            let res = core.http.get(format!("{base}/{id}?raw=1&full=true")).send().await?;
            if !res.status().is_success() {
                return Err(Error::Other(format!("Spark did not return that profile (status {}). Check the link, or export the profile and import the file instead.", res.status().as_u16())));
            }
            if res.content_length().is_some_and(|n| n > MAX_FILE) {
                return Err(Error::Other("That profile is over 200 MB, which is too big to import.".into()));
            }
            let b = res.bytes().await?.to_vec();
            if b.len() as u64 > MAX_FILE {
                return Err(Error::Other("That profile is over 200 MB, which is too big to import.".into()));
            }
            // Only keep what reads as a profile.
            spark::parse(&b)?;
            if let Some(d) = cache.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&cache, &b)?;
            b
        }
    };
    let (core2, pid) = (core, pack_id.to_owned());
    let name = format!("spark.lucko.me/{id}");
    let pack = core2.instances.dir(&pid)?;
    let owners = tokio::task::spawn_blocking(move || Owners::load(&pack)).await.map_err(|e| Error::Other(e.to_string()))?;
    let report = analyze(&spark::parse(&bytes)?, &owners, pack_id, &name, thread)?;
    remember(core, &report);
    Ok(report)
}
