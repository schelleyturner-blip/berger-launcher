//! Installing a Modrinth project into a pack, along with the mods it requires.
use crate::{content::Kind, download::{self, File}, instance::Instance, modrinth::{Dependency, Modrinth, Version}, Error, Result};
use serde::{Deserialize, Serialize};
use std::{collections::{HashSet, VecDeque}, fs, path::Path};

/// What we installed and where it came from, saved as `installed.json` in the pack.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub project_id: String,
    pub version_id: String,
    pub title: String,
    pub version_number: String,
    pub file: String,
    pub kind: Kind,
}

pub fn load(inst_dir: &Path) -> Vec<Record> {
    fs::read(inst_dir.join("installed.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub(crate) fn save(inst_dir: &Path, records: &[Record]) -> Result<()> {
    fs::write(inst_dir.join("installed.json"), serde_json::to_vec_pretty(records)?)?;
    Ok(())
}

/// Project ids that are still in the pack. Files the person deleted by hand do not count.
pub fn installed_ids(inst_dir: &Path) -> Vec<String> {
    load(inst_dir)
        .into_iter()
        .filter(|r| {
            let p = inst_dir.join(r.kind.dir()).join(&r.file);
            p.exists() || p.with_file_name(format!("{}.disabled", r.file)).exists()
        })
        .map(|r| r.project_id)
        .collect()
}

/// Newest release if there is one, otherwise the newest of anything. Input is newest first.
pub fn pick_best(versions: Vec<Version>) -> Option<Version> {
    let i = versions.iter().position(|v| v.version_type == "release").unwrap_or(0);
    versions.into_iter().nth(i)
}

/// Dependencies this version cannot run without, minus ones the pack already has.
pub fn required_deps(v: &Version, have: &HashSet<String>) -> Vec<Dependency> {
    v.dependencies
        .iter()
        .filter(|d| d.dependency_type == "required" && d.project_id.as_ref().is_none_or(|p| !have.contains(p)))
        .cloned()
        .collect()
}

enum Target {
    Project(String, Kind),
    Version(String),
}

/// Install a project and everything it requires. Returns what was newly added (empty if already there).
pub async fn install_project(mr: &Modrinth, http: &reqwest::Client, inst: &Instance, inst_dir: &Path, project: &str, kind: Kind) -> Result<Vec<Record>> {
    if kind == Kind::Mod && inst.loader == "vanilla" {
        return Err(Error::Other("Vanilla packs cannot use mods. Make a Fabric or Quilt pack.".into()));
    }
    let mut records = load(inst_dir);
    let mut have: HashSet<String> = installed_ids(inst_dir).into_iter().collect();
    let mut added = vec![];
    let mut queue = VecDeque::from([Target::Project(project.to_owned(), kind)]);

    while let Some(target) = queue.pop_front() {
        let (info, ver, kind) = match target {
            Target::Project(p, k) => {
                let info = mr.project(&p).await?;
                if have.contains(&info.id) {
                    continue;
                }
                let loader = (k == Kind::Mod).then_some(inst.loader.as_str());
                let ver = pick_best(mr.versions(&info.id, loader, &inst.mc_version).await?)
                    .ok_or_else(|| Error::Other(format!("{} has no version for {} {}", info.title, inst.loader, inst.mc_version)))?;
                (info, ver, k)
            }
            Target::Version(v) => {
                let ver = mr.version(&v).await?;
                let info = mr.project(&ver.project_id).await?;
                if have.contains(&info.id) {
                    continue;
                }
                (info, ver, Kind::Mod)
            }
        };
        let file = ver.primary_file().ok_or_else(|| Error::Other(format!("{} has no downloadable file", info.title)))?;
        let name = file.filename.replace(['/', '\\', ':'], "_");
        let path = inst_dir.join(kind.dir()).join(&name);
        download::fetch(http, &File { url: file.url.clone(), path, sha1: file.hashes.get("sha1").cloned(), size: None }).await?;

        have.insert(info.id.clone());
        let rec = Record { project_id: info.id, version_id: ver.id.clone(), title: info.title, version_number: ver.version_number.clone(), file: name, kind };
        records.retain(|r| r.project_id != rec.project_id);
        records.push(rec.clone());
        save(inst_dir, &records)?;
        added.push(rec);

        for d in required_deps(&ver, &have) {
            match (d.project_id, d.version_id) {
                (Some(p), _) => queue.push_back(Target::Project(p, Kind::Mod)),
                (None, Some(v)) => queue.push_back(Target::Version(v)),
                _ => {}
            }
        }
    }
    Ok(added)
}

/// Where a record's file is now, whether the mod is on or off.
pub fn on_disk(dir: &Path, r: &Record) -> Option<(std::path::PathBuf, bool)> {
    let p = dir.join(r.kind.dir()).join(&r.file);
    if p.exists() {
        return Some((p, true));
    }
    let off = p.with_file_name(format!("{}.disabled", r.file));
    off.exists().then_some((off, false))
}

fn sha1_file(p: &Path) -> Option<String> {
    fs::read(p).ok().map(|b| crate::modrinth::sha1_hex(&b))
}

/// Jars dropped in by hand: ask Modrinth who they are, and remember the ones it knows so they can be updated.
pub async fn track_jars(mr: &Modrinth, dir: &Path, files: &[String]) -> Result<Vec<Record>> {
    let mods = dir.join("mods");
    let hashes: Vec<(String, String)> = files.iter().filter_map(|f| sha1_file(&mods.join(f)).map(|h| (f.clone(), h))).collect();
    if hashes.is_empty() {
        return Ok(vec![]);
    }
    let found = mr.by_hashes(&hashes.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>()).await?;
    let mut records = load(dir);
    let mut added = vec![];
    for (file, hash) in hashes {
        let Some(v) = found.get(&hash) else { continue };
        if records.iter().any(|r| r.project_id == v.project_id) {
            continue;
        }
        let title = mr.project(&v.project_id).await.map(|p| p.title).unwrap_or_else(|_| file.clone());
        let rec = Record { project_id: v.project_id.clone(), version_id: v.id.clone(), title, version_number: v.version_number.clone(), file, kind: Kind::Mod };
        records.push(rec.clone());
        added.push(rec);
    }
    save(dir, &records)?;
    Ok(added)
}

/// A mod that has a newer version for this pack.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Update {
    pub project_id: String,
    pub title: String,
    pub from: String,
    pub to: String,
    pub version_id: String,
    pub version_type: String,
}

pub async fn check_updates(mr: &Modrinth, inst: &Instance, dir: &Path) -> Result<Vec<Update>> {
    let tracked: Vec<(Record, String)> = load(dir).into_iter().filter(|r| r.kind == Kind::Mod).filter_map(|r| on_disk(dir, &r).and_then(|(p, _)| sha1_file(&p)).map(|h| (r, h))).collect();
    if tracked.is_empty() || inst.loader == "vanilla" {
        return Ok(vec![]);
    }
    let found = mr.latest_for_hashes(&tracked.iter().map(|(_, h)| h.clone()).collect::<Vec<_>>(), "sha1", std::slice::from_ref(&inst.loader), &inst.mc_version).await?;
    Ok(tracked
        .into_iter()
        .filter_map(|(r, h)| {
            let v = found.get(&h)?;
            (v.id != r.version_id).then(|| Update { project_id: r.project_id, title: r.title, from: r.version_number, to: v.version_number.clone(), version_id: v.id.clone(), version_type: v.version_type.clone() })
        })
        .collect())
}

/// Install one exact version of a project, replacing whatever version of it the pack has. Used for updates and for picking an older version.
pub async fn install_version(mr: &Modrinth, http: &reqwest::Client, inst: &Instance, dir: &Path, version_id: &str) -> Result<Record> {
    let ver = mr.version(version_id).await?;
    let info = mr.project(&ver.project_id).await?;
    let kind = match info.project_type.as_str() {
        "resourcepack" => Kind::ResourcePack,
        "shader" => Kind::ShaderPack,
        _ => Kind::Mod,
    };
    let file = ver.primary_file().ok_or_else(|| Error::Other(format!("{} has no downloadable file", info.title)))?;
    let name = file.filename.replace(['/', '\\', ':'], "_");
    download::fetch(http, &File { url: file.url.clone(), path: dir.join(kind.dir()).join(&name), sha1: file.hashes.get("sha1").cloned(), size: None }).await?;

    let mut records = load(dir);
    for old in records.iter().filter(|r| r.project_id == info.id) {
        if let Some((p, _)) = on_disk(dir, old) {
            if p != dir.join(kind.dir()).join(&name) {
                let _ = fs::remove_file(p);
            }
        }
    }
    records.retain(|r| r.project_id != info.id);
    let rec = Record { project_id: info.id, version_id: ver.id.clone(), title: info.title, version_number: ver.version_number.clone(), file: name, kind };
    records.push(rec.clone());
    save(dir, &records)?;

    // Anything the new version requires that the pack lacks. A failure here shows up in the health check, so it does not undo the update.
    let have: HashSet<String> = installed_ids(dir).into_iter().collect();
    for d in required_deps(&ver, &have) {
        if let Some(p) = d.project_id {
            let _ = install_project(mr, http, inst, dir, &p, Kind::Mod).await;
        }
    }
    Ok(rec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ver(id: &str, kind: &str, deps: &[(&str, &str)]) -> Version {
        Version {
            id: id.into(),
            project_id: "p".into(),
            version_number: "1".into(),
            version_type: kind.into(),
            game_versions: vec![],
            loaders: vec![],
            files: vec![],
            dependencies: deps
                .iter()
                .map(|(p, t)| Dependency { version_id: None, project_id: Some((*p).into()), dependency_type: (*t).into() })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn prefers_newest_release_over_newer_beta() {
        let best = pick_best(vec![ver("beta", "beta", &[]), ver("rel", "release", &[]), ver("old", "release", &[])]).unwrap();
        assert_eq!(best.id, "rel");
        assert_eq!(pick_best(vec![ver("b", "beta", &[]), ver("a", "alpha", &[])]).unwrap().id, "b");
        assert!(pick_best(vec![]).is_none());
    }

    #[test]
    fn only_missing_required_deps_are_queued() {
        let v = ver("x", "release", &[("fabric-api", "required"), ("have", "required"), ("opt", "optional"), ("bad", "incompatible")]);
        let have: HashSet<String> = ["have".to_string()].into();
        let d = required_deps(&v, &have);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].project_id.as_deref(), Some("fabric-api"));
    }

    #[test]
    fn deleted_files_are_not_counted_as_installed() {
        let dir = std::env::temp_dir().join(format!("berger-rec-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("mods")).unwrap();
        let rec = |id: &str, file: &str| Record { project_id: id.into(), version_id: "v".into(), title: id.into(), version_number: "1".into(), file: file.into(), kind: Kind::Mod };
        save(&dir, &[rec("a", "a.jar"), rec("b", "b.jar"), rec("c", "c.jar")]).unwrap();
        fs::write(dir.join("mods/a.jar"), b"x").unwrap();
        fs::write(dir.join("mods/b.jar.disabled"), b"x").unwrap(); // turned off still counts
        let mut ids = installed_ids(&dir);
        ids.sort();
        assert_eq!(ids, ["a", "b"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn vanilla_packs_refuse_mods() {
        let http = reqwest::Client::new();
        let mr = Modrinth::new(http.clone());
        let inst: Instance = serde_json::from_str(r#"{"id":"v","name":"V","loader":"vanilla","mc_version":"1.21.1","created":1}"#).unwrap();
        let err = install_project(&mr, &http, &inst, Path::new("/nonexistent"), "sodium", Kind::Mod).await.unwrap_err();
        assert!(err.to_string().contains("Vanilla"));
    }
}
