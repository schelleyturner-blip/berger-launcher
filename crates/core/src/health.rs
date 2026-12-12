//! Pack health: does everything in the pack fit together?
use crate::{
    content::Kind,
    install::{self, Record},
    instance::Instance,
    modrinth::{Modrinth, Version},
    Result,
};
use futures::future::join_all;
use serde::Serialize;
use std::{collections::{HashMap, HashSet}, fs, path::Path};

#[derive(Debug, Serialize, PartialEq)]
pub struct Issue {
    /// "error" breaks the game, "warn" might, "info" is just good to know.
    pub level: &'static str,
    pub text: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Health {
    /// 0 to 100.
    pub score: u32,
    pub issues: Vec<Issue>,
    pub checked: usize,
}

/// Everything the check needs, gathered first so the judging is plain logic.
pub struct Data {
    /// Mods Berger installed: the record, whether it is switched on, and its Modrinth version if we could fetch it.
    pub mods: Vec<(Record, bool, Option<Version>)>,
    /// project id to name
    pub titles: HashMap<String, String>,
    /// (file name, sha1) of every jar in the mods folder
    pub jars: Vec<(String, String)>,
}

pub fn evaluate(inst: &Instance, d: &Data) -> Health {
    let mut issues = vec![];
    let installed: HashSet<&str> = d.mods.iter().filter(|(_, on, _)| *on).map(|(r, _, _)| r.project_id.as_str()).collect();
    let name = |id: &str| d.titles.get(id).cloned().or_else(|| d.mods.iter().find(|(r, _, _)| r.project_id == id).map(|(r, _, _)| r.title.clone())).unwrap_or_else(|| id.to_owned());
    let mut push = |level, text: String| issues.push(Issue { level, text });

    for (rec, on, ver) in &d.mods {
        let (true, Some(v)) = (*on, ver) else { continue };
        let fits_loader = v.loaders.iter().any(|l| *l == inst.loader || (inst.loader == "quilt" && l == "fabric"));
        if !v.loaders.is_empty() && !fits_loader {
            push("error", format!("{} is built for {}, not {}.", rec.title, v.loaders.join(", "), inst.loader));
        }
        if !v.game_versions.is_empty() && !v.game_versions.contains(&inst.mc_version) {
            push("warn", format!("{} {} is not marked for Minecraft {}.", rec.title, rec.version_number, inst.mc_version));
        }
        for dep in &v.dependencies {
            let Some(p) = &dep.project_id else { continue };
            match dep.dependency_type.as_str() {
                "required" if !installed.contains(p.as_str()) => push("warn", format!("{} needs {}, which is not installed or is turned off.", rec.title, name(p))),
                "incompatible" if installed.contains(p.as_str()) => push("error", format!("{} does not work together with {}.", rec.title, name(p))),
                _ => {}
            }
        }
    }

    let mut by_hash: HashMap<&str, Vec<&str>> = HashMap::new();
    for (file, h) in &d.jars {
        by_hash.entry(h).or_default().push(file);
    }
    for files in by_hash.values().filter(|f| f.len() > 1) {
        push("warn", format!("{} are the same mod. Keep one.", files.join(" and ")));
    }
    let tracked: HashSet<&str> = d.mods.iter().map(|(r, _, _)| r.file.as_str()).collect();
    let loose = d.jars.iter().filter(|(f, _)| !tracked.contains(f.as_str())).count();
    if loose > 0 {
        push("info", format!("{loose} mod{} added by hand, so Berger cannot check {}.", if loose == 1 { " was" } else { "s were" }, if loose == 1 { "it" } else { "them" }));
    }

    let errors = issues.iter().filter(|i| i.level == "error").count() as u32;
    let warns = issues.iter().filter(|i| i.level == "warn").count() as u32;
    Health { score: 100u32.saturating_sub(errors * 20 + warns * 8), issues, checked: d.mods.len() + d.jars.len() - tracked.iter().filter(|f| d.jars.iter().any(|(j, _)| j == **f)).count() }
}

pub async fn check(mr: &Modrinth, inst: &Instance, dir: &Path) -> Result<Health> {
    let records: Vec<(Record, bool)> = install::load(dir).into_iter().filter(|r| r.kind == Kind::Mod).filter_map(|r| install::on_disk(dir, &r).map(|(_, on)| (r, on))).collect();
    // A few at a time, so a big pack does not flood Modrinth.
    let mut versions: Vec<Option<Version>> = vec![];
    for chunk in records.chunks(8) {
        let calls: Vec<_> = chunk.iter().map(|(r, _)| mr.version(&r.version_id)).collect();
        versions.extend(join_all(calls).await.into_iter().map(Result::ok));
    }
    let mods: Vec<(Record, bool, Option<Version>)> = records.into_iter().zip(versions).map(|((r, on), v)| (r, on, v)).collect();

    let mut titles: HashMap<String, String> = mods.iter().map(|(r, _, _)| (r.project_id.clone(), r.title.clone())).collect();
    let missing: Vec<String> = mods.iter().filter_map(|(_, _, v)| v.as_ref()).flat_map(|v| v.dependencies.iter().filter_map(|d| d.project_id.clone())).filter(|p| !titles.contains_key(p)).collect::<HashSet<_>>().into_iter().take(20).collect();
    for chunk in missing.chunks(8) {
        let calls: Vec<_> = chunk.iter().map(|id| mr.project(id)).collect();
        for (id, found) in chunk.iter().zip(join_all(calls).await) {
            if let Ok(p) = found {
                titles.insert(id.clone(), p.title);
            }
        }
    }

    let mut jars = vec![];
    for e in fs::read_dir(dir.join("mods")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.ends_with(".jar") {
            if let Ok(b) = fs::read(e.path()) {
                jars.push((n, crate::modrinth::sha1_hex(&b)));
            }
        }
    }
    jars.sort();
    Ok(evaluate(inst, &Data { mods, titles, jars }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{modrinth::Dependency, settings::Overrides};

    fn inst(loader: &str) -> Instance {
        Instance { id: "p".into(), name: "P".into(), loader: loader.into(), mc_version: "1.21.1".into(), favorite: false, tags: vec![], created: 0, ready: true, loader_version: None, version_id: None, overrides: Overrides::default(), playtime_secs: 0, last_played: 0, shared_mods: None, cover: false, notes: String::new(), mute_updates: false, no_game_sync: false, link: None, share_out: None }
    }

    fn rec(id: &str, file: &str) -> Record {
        Record { project_id: id.into(), version_id: format!("v-{id}"), title: id.to_uppercase(), version_number: "1".into(), file: file.into(), kind: Kind::Mod, icon: None }
    }

    fn ver(loaders: &[&str], games: &[&str], deps: &[(&str, &str)]) -> Version {
        Version {
            loaders: loaders.iter().map(|s| s.to_string()).collect(),
            game_versions: games.iter().map(|s| s.to_string()).collect(),
            dependencies: deps.iter().map(|(p, t)| Dependency { version_id: None, project_id: Some(p.to_string()), dependency_type: t.to_string() }).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_clean_pack_scores_100() {
        let d = Data { mods: vec![(rec("a", "a.jar"), true, Some(ver(&["fabric"], &["1.21.1"], &[("b", "required")]))), (rec("b", "b.jar"), true, Some(ver(&["fabric"], &["1.21.1"], &[])))], titles: HashMap::new(), jars: vec![("a.jar".into(), "1".into()), ("b.jar".into(), "2".into())] };
        let h = evaluate(&inst("fabric"), &d);
        assert_eq!((h.score, h.issues.len()), (100, 0));
    }

    #[test]
    fn finds_missing_wrong_and_clashing_mods() {
        let mut titles = HashMap::new();
        titles.insert("lib".to_string(), "Fabric API".to_string());
        let d = Data {
            mods: vec![
                (rec("a", "a.jar"), true, Some(ver(&["fabric"], &["1.21.1"], &[("lib", "required"), ("b", "incompatible")]))),
                (rec("b", "b.jar"), true, Some(ver(&["forge"], &["1.20.1"], &[]))),
                (rec("off", "off.jar.disabled"), false, Some(ver(&["fabric"], &["1.21.1"], &[("zzz", "required")]))),
            ],
            titles,
            jars: vec![("a.jar".into(), "1".into()), ("b.jar".into(), "2".into()), ("copy.jar".into(), "2".into()), ("hand.jar".into(), "9".into())],
        };
        let h = evaluate(&inst("fabric"), &d);
        let text: Vec<&str> = h.issues.iter().map(|i| i.text.as_str()).collect();
        assert!(text.iter().any(|t| t.contains("A needs Fabric API")));
        assert!(text.iter().any(|t| t.contains("A does not work together with B")));
        assert!(text.iter().any(|t| t.contains("B is built for forge")));
        assert!(text.iter().any(|t| t.contains("B 1 is not marked for Minecraft 1.21.1")));
        assert!(text.iter().any(|t| t.contains("b.jar and copy.jar are the same mod")));
        assert!(text.iter().any(|t| t.contains("added by hand")));
        assert!(!text.iter().any(|t| t.contains("OFF")), "switched-off mods are not judged");
        assert!(h.score < 60);
    }

    #[test]
    fn quilt_accepts_fabric_mods_and_score_never_goes_below_zero() {
        let d = Data { mods: vec![(rec("a", "a.jar"), true, Some(ver(&["fabric"], &["1.21.1"], &[])))], titles: HashMap::new(), jars: vec![("a.jar".into(), "1".into())] };
        assert_eq!(evaluate(&inst("quilt"), &d).score, 100);
        let many: Vec<_> = (0..20).map(|i| (rec(&format!("m{i}"), &format!("{i}.jar")), true, Some(ver(&["forge"], &[], &[])))).collect();
        assert_eq!(evaluate(&inst("fabric"), &Data { mods: many, titles: HashMap::new(), jars: vec![] }).score, 0);
    }
}
