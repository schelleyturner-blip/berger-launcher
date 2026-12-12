//! Modrinth modpacks (.mrpack): check, import and export.
use crate::{
    content::Kind,
    download::{self, File, Report},
    install,
    instance::Instance,
    modrinth::Modrinth,
    Error, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::HashMap, fs, io::{Read, Write}, path::{Path, PathBuf}};

/// Hosts a pack may download from, per the .mrpack format.
const HOSTS: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

#[derive(Debug, Deserialize)]
struct Env {
    #[serde(default)]
    client: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    path: String,
    hashes: HashMap<String, String>,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default, rename = "fileSize")]
    file_size: Option<u64>,
    #[serde(default)]
    env: Option<Env>,
}

#[derive(Debug, Deserialize)]
struct Index {
    #[serde(rename = "formatVersion")]
    format: u32,
    game: String,
    #[serde(default)]
    name: String,
    #[serde(default, rename = "versionId")]
    version_id: String,
    files: Vec<Entry>,
    dependencies: HashMap<String, String>,
}

/// What the check found, for the UI to show before importing.
#[derive(Debug, Serialize, PartialEq)]
pub struct PackReport {
    pub name: String,
    pub version: String,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub files: usize,
    pub overrides: usize,
    /// Problems that stop the import.
    pub problems: Vec<String>,
}

fn safe_rel(p: &str) -> bool {
    let path = Path::new(p);
    !p.is_empty() && !p.contains('\\') && !p.contains(':') && path.is_relative() && path.components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

fn host(url: &str) -> Option<&str> {
    url.strip_prefix("https://")?.split('/').next()
}

fn loader_of(deps: &HashMap<String, String>) -> (String, Option<String>) {
    for (key, name) in [("fabric-loader", "fabric"), ("quilt-loader", "quilt"), ("neoforge", "neoforge"), ("forge", "forge")] {
        if let Some(v) = deps.get(key) {
            return (name.into(), Some(v.clone()));
        }
    }
    ("vanilla".into(), None)
}

fn read_index(path: &Path) -> Result<(Index, zip::ZipArchive<fs::File>)> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?).map_err(|e| Error::Other(format!("Could not read that file: {e}")))?;
    let mut text = String::new();
    let found = match zip.by_name("modrinth.index.json") {
        Ok(mut f) => f.read_to_string(&mut text).map(|_| true)?,
        Err(_) => false,
    };
    if !found {
        return Err(Error::Other(if zip.by_name("manifest.json").is_ok() {
            "That is a CurseForge pack. CurseForge support needs an API key and is not set up yet.".into()
        } else {
            "That is not a Modrinth modpack (no modrinth.index.json inside).".into()
        }));
    }
    let index: Index = serde_json::from_str(&text).map_err(|e| Error::Other(format!("The pack's index is damaged: {e}")))?;
    Ok((index, zip))
}

/// Read a pack file and list anything wrong with it, without touching disk.
pub fn check(path: &Path) -> Result<PackReport> {
    let (index, zip) = read_index(path)?;
    let mut problems = vec![];
    if index.format != 1 {
        problems.push(format!("Pack format {} is not supported (only 1).", index.format));
    }
    if index.game != "minecraft" {
        problems.push(format!("This pack is for {}, not Minecraft.", index.game));
    }
    let mc = index.dependencies.get("minecraft").cloned().unwrap_or_default();
    if mc.is_empty() {
        problems.push("The pack does not say which Minecraft version it needs.".into());
    }
    let (loader, loader_version) = loader_of(&index.dependencies);
    for f in &index.files {
        if !safe_rel(&f.path) {
            problems.push(format!("Unsafe file path: {}", f.path));
        } else if f.env.as_ref().and_then(|e| e.client.as_deref()) == Some("unsupported") {
            continue;
        } else if !f.hashes.contains_key("sha1") {
            problems.push(format!("{} has no checksum.", f.path));
        }
        match f.downloads.iter().find(|u| host(u).is_none_or(|h| !HOSTS.contains(&h))) {
            Some(u) => problems.push(format!("{} downloads from a site that is not allowed: {u}", f.path)),
            None if f.downloads.is_empty() => problems.push(format!("{} has no download link.", f.path)),
            None => {}
        }
    }
    let overrides = zip.file_names().filter(|n| (n.starts_with("overrides/") || n.starts_with("client-overrides/")) && !n.ends_with('/')).count();
    Ok(PackReport { name: index.name, version: index.version_id, mc_version: mc, loader, loader_version, files: index.files.len(), overrides, problems })
}

/// Download a pack's files and unpack its overrides into the pack folder.
pub async fn import(http: &reqwest::Client, dir: &Path, path: &Path, parallel: usize, report: &Report) -> Result<()> {
    let rep = check(path)?;
    if !rep.problems.is_empty() {
        return Err(Error::Other(rep.problems.join(" ")));
    }
    let (index, mut zip) = read_index(path)?;
    let files: Vec<File> = index
        .files
        .iter()
        .filter(|f| f.env.as_ref().and_then(|e| e.client.as_deref()) != Some("unsupported"))
        .map(|f| File { url: f.downloads[0].clone(), path: dir.join(&f.path), sha1: f.hashes.get("sha1").cloned(), size: f.file_size })
        .collect();
    download::fetch_all(http, files, parallel, "Pack files", report).await?;
    // Overrides first, then client-overrides on top (the format says so).
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut e = zip.by_index(i).map_err(|e| Error::Other(e.to_string()))?;
            let Some(rel) = e.enclosed_name() else { continue };
            let Some(rel) = rel.strip_prefix(prefix.trim_end_matches('/')).ok().and_then(crate::clean_rel) else { continue };
            if e.is_dir() || rel.as_os_str().is_empty() {
                continue;
            }
            let out = dir.join(rel);
            if let Some(d) = out.parent() {
                fs::create_dir_all(d)?;
            }
            std::io::copy(&mut e, &mut fs::File::create(out)?)?;
        }
    }
    Ok(())
}

fn loader_key(loader: &str) -> Option<&'static str> {
    Some(match loader {
        "fabric" => "fabric-loader",
        "quilt" => "quilt-loader",
        "forge" => "forge",
        "neoforge" => "neoforge",
        _ => return None,
    })
}

pub(crate) fn add_file(z: &mut zip::ZipWriter<fs::File>, name: &str, bytes: &[u8]) -> Result<()> {
    z.start_file(name, zip::write::SimpleFileOptions::default()).map_err(|e| Error::Other(e.to_string()))?;
    z.write_all(bytes)?;
    Ok(())
}

pub(crate) fn add_tree(z: &mut zip::ZipWriter<fs::File>, root: &Path, rel: &Path, to: &str) -> Result<()> {
    for e in fs::read_dir(root.join(rel)).into_iter().flatten().flatten() {
        let r = rel.join(e.file_name());
        if e.metadata()?.is_dir() {
            add_tree(z, root, &r, to)?;
        } else {
            add_file(z, &format!("{to}/{}", r.to_string_lossy().replace('\\', "/")), &fs::read(e.path())?)?;
        }
    }
    Ok(())
}

/// Write a .mrpack. Things Berger installed from Modrinth become links; everything else (config, files added by hand) is packed inside.
pub async fn export(mr: &Modrinth, inst: &Instance, dir: &Path, dest: &Path, version: &str) -> Result<()> {
    let loader_version = inst.loader_version.clone();
    let mut deps = json!({"minecraft": inst.mc_version});
    if let Some(key) = loader_key(&inst.loader) {
        let v = loader_version.ok_or_else(|| Error::Other("Download the pack's game files first, so its loader version is known.".into()))?;
        deps[key] = json!(v);
    }
    let records = install::load(dir);
    let mut files = vec![];
    let mut linked: Vec<PathBuf> = vec![];
    for r in records.iter().filter(|r| install::on_disk(dir, r).is_some_and(|(_, on)| on)) {
        let ver = mr.version(&r.version_id).await?;
        let Some(f) = ver.files.iter().find(|f| f.filename.replace(['/', '\\', ':'], "_") == r.file) else { continue };
        let (Some(sha1), Some(sha512)) = (f.hashes.get("sha1"), f.hashes.get("sha512")) else { continue };
        files.push(json!({"path": format!("{}/{}", r.kind.dir(), r.file), "hashes": {"sha1": sha1, "sha512": sha512}, "env": {"client": "required", "server": "required"}, "downloads": [f.url], "fileSize": f.size}));
        linked.push(PathBuf::from(r.kind.dir()).join(&r.file));
    }
    let index = json!({"formatVersion": 1, "game": "minecraft", "versionId": version, "name": inst.name, "files": files, "dependencies": deps});
    let mut z = zip::ZipWriter::new(fs::File::create(dest)?);
    add_file(&mut z, "modrinth.index.json", &serde_json::to_vec_pretty(&index)?)?;
    add_tree(&mut z, dir, Path::new("config"), "overrides")?;
    for kind in [Kind::Mod, Kind::ResourcePack, Kind::ShaderPack] {
        for e in fs::read_dir(dir.join(kind.dir())).into_iter().flatten().flatten() {
            let rel = PathBuf::from(kind.dir()).join(e.file_name());
            let name = e.file_name().to_string_lossy().into_owned();
            if !linked.contains(&rel) && e.metadata()?.is_file() && !name.ends_with(".disabled") {
                add_file(&mut z, &format!("overrides/{}/{name}", kind.dir()), &fs::read(e.path())?)?;
            }
        }
    }
    z.finish().map_err(|e| Error::Other(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn pack(tag: &str, index: Value, extra: &[(&str, &str)]) -> PathBuf {
        let p = std::env::temp_dir().join(format!("berger-mr-{}-{tag}.mrpack", std::process::id()));
        let mut z = zip::ZipWriter::new(fs::File::create(&p).unwrap());
        add_file(&mut z, "modrinth.index.json", index.to_string().as_bytes()).unwrap();
        for (n, c) in extra {
            add_file(&mut z, n, c.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        p
    }

    fn good() -> Value {
        json!({"formatVersion": 1, "game": "minecraft", "versionId": "1.2", "name": "Cool Pack",
               "files": [{"path": "mods/sodium.jar", "hashes": {"sha1": "aa"}, "downloads": ["https://cdn.modrinth.com/data/x/sodium.jar"], "fileSize": 5}],
               "dependencies": {"minecraft": "1.21.1", "fabric-loader": "0.16.9"}})
    }

    #[test]
    fn checks_a_good_pack() {
        let p = pack("good", good(), &[("overrides/config/a.toml", "x"), ("client-overrides/options.txt", "y")]);
        let r = check(&p).unwrap();
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!((r.name.as_str(), r.mc_version.as_str(), r.loader.as_str(), r.loader_version.as_deref()), ("Cool Pack", "1.21.1", "fabric", Some("0.16.9")));
        assert_eq!((r.files, r.overrides), (1, 2));
    }

    #[test]
    fn flags_bad_paths_hosts_and_missing_checksums() {
        let mut idx = good();
        idx["files"] = json!([
            {"path": "../evil.jar", "hashes": {"sha1": "a"}, "downloads": ["https://cdn.modrinth.com/x"]},
            {"path": "mods/a.jar", "hashes": {"sha1": "a"}, "downloads": ["https://evil.example/a.jar"]},
            {"path": "mods/b.jar", "hashes": {}, "downloads": ["https://cdn.modrinth.com/b"]},
            {"path": "mods/c.jar", "hashes": {"sha1": "a"}, "downloads": ["http://cdn.modrinth.com/c"]},
            {"path": "mods/skip.jar", "hashes": {}, "downloads": ["https://cdn.modrinth.com/s"], "env": {"client": "unsupported"}}
        ]);
        let r = check(&pack("bad", idx, &[])).unwrap();
        let all = r.problems.join("\n");
        assert!(all.contains("Unsafe file path"));
        assert!(all.contains("not allowed: https://evil.example"));
        assert!(all.contains("b.jar has no checksum"));
        assert!(all.contains("c.jar downloads from a site that is not allowed"));
        assert!(!all.contains("skip.jar has no checksum"));
    }

    #[test]
    fn explains_other_kinds_of_files() {
        let p = std::env::temp_dir().join(format!("berger-cf-{}.zip", std::process::id()));
        let mut z = zip::ZipWriter::new(fs::File::create(&p).unwrap());
        add_file(&mut z, "manifest.json", b"{}").unwrap();
        z.finish().unwrap();
        assert!(check(&p).unwrap_err().to_string().contains("CurseForge"));
        let q = std::env::temp_dir().join(format!("berger-nope-{}.zip", std::process::id()));
        let mut z = zip::ZipWriter::new(fs::File::create(&q).unwrap());
        add_file(&mut z, "readme.txt", b"hi").unwrap();
        z.finish().unwrap();
        assert!(check(&q).unwrap_err().to_string().contains("not a Modrinth modpack"));
    }

    #[test]
    fn vanilla_packs_and_loader_names() {
        let mut idx = good();
        idx["dependencies"] = json!({"minecraft": "1.20.1", "neoforge": "21.1.1"});
        assert_eq!(check(&pack("neo", idx, &[])).unwrap().loader, "neoforge");
        let mut idx = good();
        idx["dependencies"] = json!({"minecraft": "1.20.1"});
        assert_eq!(check(&pack("van", idx, &[])).unwrap().loader, "vanilla");
    }

    /// A pack with overrides but no files needs no network, so import can be tested end to end.
    #[tokio::test]
    async fn import_unpacks_overrides_and_client_overrides_win() {
        let mut idx = good();
        idx["files"] = json!([]);
        let p = pack("imp", idx, &[("overrides/config/a.toml", "base"), ("overrides/options.txt", "o"), ("client-overrides/options.txt", "client"), ("overrides/../evil.txt", "x")]);
        let dir = std::env::temp_dir().join(format!("berger-mr-imp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        import(&reqwest::Client::new(), &dir, &p, 2, &download::quiet()).await.unwrap();
        assert_eq!(fs::read_to_string(dir.join("config/a.toml")).unwrap(), "base");
        assert_eq!(fs::read_to_string(dir.join("options.txt")).unwrap(), "client");
        assert!(!dir.parent().unwrap().join("evil.txt").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn import_refuses_a_pack_with_problems() {
        let mut idx = good();
        idx["files"] = json!([{"path": "../x", "hashes": {"sha1": "a"}, "downloads": ["https://cdn.modrinth.com/x"]}]);
        let dir = std::env::temp_dir().join("berger-mr-refuse");
        assert!(import(&reqwest::Client::new(), &dir, &pack("refuse", idx, &[]), 2, &download::quiet()).await.is_err());
        assert!(!dir.join("../x").exists());
    }

    #[test]
    fn exports_untracked_files_as_overrides() {
        let dir = std::env::temp_dir().join(format!("berger-mr-exp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("mods")).unwrap();
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(dir.join("mods/hand.jar"), b"jar").unwrap();
        fs::write(dir.join("mods/off.jar.disabled"), b"no").unwrap();
        fs::write(dir.join("config/a.toml"), b"cfg").unwrap();
        let inst = Instance { id: "p".into(), name: "My Pack".into(), loader: "fabric".into(), mc_version: "1.21.1".into(), favorite: false, tags: vec![], created: 0, ready: true, loader_version: Some("0.16.9".into()), version_id: None, overrides: Default::default(), playtime_secs: 0, last_played: 0, shared_mods: None, cover: false, notes: String::new(), mute_updates: false, no_game_sync: false, link: None, share_out: None };
        let out = dir.join("out.mrpack");
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(export(&Modrinth::new(reqwest::Client::new()), &inst, &dir, &out, "1.0")).unwrap();
        let r = check(&out).unwrap();
        assert_eq!((r.name.as_str(), r.loader.as_str(), r.loader_version.as_deref()), ("My Pack", "fabric", Some("0.16.9")));
        assert_eq!(r.overrides, 2);
        let mut z = zip::ZipArchive::new(fs::File::open(&out).unwrap()).unwrap();
        assert!(z.by_name("overrides/mods/hand.jar").is_ok());
        assert!(z.by_name("overrides/mods/off.jar.disabled").is_err());
        assert!(z.by_name("overrides/config/a.toml").is_ok());
        // Not downloaded yet means no loader version, which the export refuses.
        let mut bad = inst.clone();
        bad.loader_version = None;
        assert!(rt.block_on(export(&Modrinth::new(reqwest::Client::new()), &bad, &dir, &out, "1")).is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
