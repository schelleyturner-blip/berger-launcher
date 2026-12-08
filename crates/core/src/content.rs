//! What is inside a pack (mods, resource packs, shaders, worlds), and adding things by drag and drop.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Mod,
    ResourcePack,
    ShaderPack,
    World,
}

impl Kind {
    /// Folder inside the pack.
    pub fn dir(self) -> &'static str {
        match self {
            Kind::Mod => "mods",
            Kind::ResourcePack => "resourcepacks",
            Kind::ShaderPack => "shaderpacks",
            Kind::World => "saves",
        }
    }
    /// Modrinth's name for this kind of project.
    pub fn project_type(self) -> Option<&'static str> {
        match self {
            Kind::Mod => Some("mod"),
            Kind::ResourcePack => Some("resourcepack"),
            Kind::ShaderPack => Some("shader"),
            Kind::World => None,
        }
    }
}

/// Is `rest` a file at the top of the archive, or one folder down (many packs are wrapped in a folder)?
fn file_at(n: &str, rest: &str) -> bool {
    n == rest || n.split_once('/').is_some_and(|(_, t)| t == rest)
}

/// Is `n` inside a folder named `dir`, at the top or one folder down?
fn dir_at(n: &str, dir: &str) -> bool {
    let inside = |s: &str| s.strip_prefix(dir).is_some_and(|r| r.starts_with('/'));
    inside(n) || n.split_once('/').is_some_and(|(_, t)| inside(t))
}

/// Decide what a zip or folder is from the names inside it.
pub fn classify_names(names: &[String]) -> Result<Kind> {
    let any = |f: &dyn Fn(&str) -> bool| names.iter().any(|n| f(n));
    if any(&|n| file_at(n, "level.dat")) {
        return Err(Error::Other("That looks like a world. Drop the unzipped world folder instead.".into()));
    }
    if any(&|n| dir_at(n, "shaders")) {
        return Ok(Kind::ShaderPack);
    }
    if any(&|n| file_at(n, "pack.mcmeta")) {
        if any(&|n| dir_at(n, "data")) && !any(&|n| dir_at(n, "assets")) {
            return Err(Error::Other("That is a data pack. Data packs go inside a world, so it was not added.".into()));
        }
        return Ok(Kind::ResourcePack);
    }
    Err(Error::Other("Berger does not recognize that. Mods are .jar files, resource packs and shaders are .zip files.".into()))
}

/// Decide what a dropped file or folder is.
pub fn classify(path: &Path) -> Result<Kind> {
    if path.is_dir() {
        // A world folder is the one thing folders are for.
        if path.join("level.dat").is_file() {
            return Ok(Kind::World);
        }
        let mut names = vec![];
        for e in fs::read_dir(path)?.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            names.push(if e.path().is_dir() { format!("{n}/x") } else { n });
        }
        return classify_names(&names);
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "jar" => Ok(Kind::Mod),
        "mrpack" => Err(Error::Other("Modpack files (.mrpack) cannot be imported yet.".into())),
        "zip" => {
            let zip = zip::ZipArchive::new(fs::File::open(path)?).map_err(|e| Error::Other(format!("Could not read that zip: {e}")))?;
            let names: Vec<String> = zip.file_names().map(str::to_owned).collect();
            classify_names(&names)
        }
        _ => classify_names(&[]),
    }
}

/// "name.jar" becomes "name (2).jar" if "name.jar" is taken.
fn unique(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| name.into());
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|c| !c.exists()).unwrap()
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else {
            fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Copy one dropped file or folder into the right place in the pack.
pub fn add(inst_dir: &Path, src: &Path) -> Result<(Kind, String)> {
    let kind = classify(src)?;
    let name = src.file_name().ok_or_else(|| Error::Other("That path has no name".into()))?.to_string_lossy().into_owned();
    let dir = inst_dir.join(kind.dir());
    fs::create_dir_all(&dir)?;
    let dest = unique(&dir, &name);
    if src.is_dir() {
        copy_dir(src, &dest)?;
    } else {
        fs::copy(src, &dest)?;
    }
    Ok((kind, dest.file_name().unwrap().to_string_lossy().into_owned()))
}

/// The result for one dropped item, for the UI to show.
#[derive(Debug, Serialize)]
pub struct Added {
    pub name: String,
    pub kind: Option<Kind>,
    pub ok: bool,
    pub message: String,
}

pub fn add_many(inst_dir: &Path, paths: &[PathBuf]) -> Vec<Added> {
    paths
        .iter()
        .map(|p| {
            let shown = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match add(inst_dir, p) {
                Ok((kind, name)) => Added { name, kind: Some(kind), ok: true, message: String::new() },
                Err(e) => Added { name: shown, kind: None, ok: false, message: e.to_string() },
            }
        })
        .collect()
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Item {
    pub name: String,
    pub size: u64,
    pub enabled: bool,
    pub is_dir: bool,
}

fn wanted(kind: Kind, name: &str, is_dir: bool) -> bool {
    let base = name.strip_suffix(".disabled").unwrap_or(name).to_ascii_lowercase();
    match kind {
        Kind::Mod => !is_dir && base.ends_with(".jar"),
        Kind::ResourcePack | Kind::ShaderPack => is_dir || base.ends_with(".zip"),
        Kind::World => is_dir,
    }
}

pub fn list(inst_dir: &Path, kind: Kind) -> Result<Vec<Item>> {
    let Ok(rd) = fs::read_dir(inst_dir.join(kind.dir())) else { return Ok(vec![]) };
    let mut items: Vec<Item> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let meta = e.metadata().ok()?;
            wanted(kind, &name, meta.is_dir()).then(|| Item { enabled: !name.ends_with(".disabled"), size: if meta.is_dir() { 0 } else { meta.len() }, is_dir: meta.is_dir(), name })
        })
        .collect();
    items.sort_by_key(|i| i.name.to_lowercase());
    Ok(items)
}

/// File names come from the UI, so refuse anything that is not a plain name.
pub fn safe_name(name: &str) -> Result<&str> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', ':']) {
        return Err(Error::Other(format!("Bad file name: {name}")));
    }
    Ok(name)
}

/// Turn a mod off (or on) by adding or removing ".disabled". Returns the new name.
pub fn toggle(inst_dir: &Path, kind: Kind, name: &str) -> Result<String> {
    if kind != Kind::Mod {
        return Err(Error::Other("Only mods can be turned off".into()));
    }
    let name = safe_name(name)?;
    let new = name.strip_suffix(".disabled").map(str::to_owned).unwrap_or_else(|| format!("{name}.disabled"));
    let dir = inst_dir.join(kind.dir());
    fs::rename(dir.join(name), dir.join(&new))?;
    Ok(new)
}

pub fn remove(inst_dir: &Path, kind: Kind, name: &str) -> Result<()> {
    let path = inst_dir.join(kind.dir()).join(safe_name(name)?);
    if path.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("berger-content-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn make_zip(path: &Path, files: &[&str]) {
        let mut z = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for f in files {
            z.start_file(*f, opts).unwrap();
            z.write_all(b"x").unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn classifies_by_contents() {
        assert_eq!(classify_names(&names(&["shaders/a.fsh", "shaders/b.vsh"])).unwrap(), Kind::ShaderPack);
        assert_eq!(classify_names(&names(&["BSL_v8/shaders/a.fsh"])).unwrap(), Kind::ShaderPack);
        assert_eq!(classify_names(&names(&["pack.mcmeta", "assets/minecraft/x.png"])).unwrap(), Kind::ResourcePack);
        assert_eq!(classify_names(&names(&["Pack/pack.mcmeta", "Pack/assets/x"])).unwrap(), Kind::ResourcePack);
        assert!(classify_names(&names(&["pack.mcmeta", "data/x/y.json"])).unwrap_err().to_string().contains("data pack"));
        assert!(classify_names(&names(&["level.dat", "region/r.0.0.mca"])).unwrap_err().to_string().contains("world"));
        assert!(classify_names(&names(&["readme.txt"])).is_err());
    }

    #[test]
    fn classifies_real_files_and_folders() {
        let d = tmp("classify");
        fs::write(d.join("sodium.jar"), b"x").unwrap();
        fs::write(d.join("x.mrpack"), b"x").unwrap();
        fs::write(d.join("notes.txt"), b"x").unwrap();
        make_zip(&d.join("shader.zip"), &["shaders/a.fsh"]);
        make_zip(&d.join("res.zip"), &["pack.mcmeta", "assets/a"]);
        fs::create_dir_all(d.join("MyWorld")).unwrap();
        fs::write(d.join("MyWorld/level.dat"), b"x").unwrap();
        assert_eq!(classify(&d.join("sodium.jar")).unwrap(), Kind::Mod);
        assert_eq!(classify(&d.join("shader.zip")).unwrap(), Kind::ShaderPack);
        assert_eq!(classify(&d.join("res.zip")).unwrap(), Kind::ResourcePack);
        assert_eq!(classify(&d.join("MyWorld")).unwrap(), Kind::World);
        assert!(classify(&d.join("x.mrpack")).is_err());
        assert!(classify(&d.join("notes.txt")).is_err());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn add_puts_files_in_the_right_folder_and_avoids_overwrites() {
        let d = tmp("add");
        let inst = d.join("pack");
        fs::write(d.join("sodium.jar"), b"1").unwrap();
        make_zip(&d.join("shader.zip"), &["shaders/a.fsh"]);
        let r = add_many(&inst, &[d.join("sodium.jar"), d.join("sodium.jar"), d.join("shader.zip"), d.join("missing.zip")]);
        assert!(r[0].ok && r[1].ok && r[2].ok && !r[3].ok);
        assert_eq!(r[0].name, "sodium.jar");
        assert_eq!(r[1].name, "sodium (2).jar");
        assert!(inst.join("mods/sodium (2).jar").is_file());
        assert!(inst.join("shaderpacks/shader.zip").is_file());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn list_toggle_remove() {
        let d = tmp("list");
        fs::create_dir_all(d.join("mods")).unwrap();
        fs::write(d.join("mods/b.jar"), b"12").unwrap();
        fs::write(d.join("mods/a.jar"), b"1").unwrap();
        fs::write(d.join("mods/readme.txt"), b"1").unwrap();
        let l = list(&d, Kind::Mod).unwrap();
        assert_eq!(l.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["a.jar", "b.jar"]);
        assert_eq!(toggle(&d, Kind::Mod, "a.jar").unwrap(), "a.jar.disabled");
        assert!(!list(&d, Kind::Mod).unwrap()[0].enabled);
        assert_eq!(toggle(&d, Kind::Mod, "a.jar.disabled").unwrap(), "a.jar");
        remove(&d, Kind::Mod, "a.jar").unwrap();
        assert_eq!(list(&d, Kind::Mod).unwrap().len(), 1);
        assert!(list(&d, Kind::World).unwrap().is_empty()); // missing folder is fine
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn names_cannot_escape() {
        let d = tmp("safe");
        assert!(safe_name("../x").is_err());
        assert!(safe_name("a/b.jar").is_err());
        assert!(safe_name("a\\b.jar").is_err());
        assert!(safe_name("").is_err());
        assert!(remove(&d, Kind::Mod, "../../etc").is_err());
        assert!(toggle(&d, Kind::ResourcePack, "x.zip").is_err());
        let _ = fs::remove_dir_all(d);
    }
}
