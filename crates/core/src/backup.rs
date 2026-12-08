//! Backups of a pack's mods and settings, taken before any change so one click can undo it.
use crate::{auth::now, content::safe_name, Error, Result};
use serde::Serialize;
use std::{fs, io::Write, path::{Path, PathBuf}};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Backup {
    /// File name, like "1765000000-before-install.zip"
    pub name: String,
    pub reason: String,
    pub created: u64,
    pub size: u64,
}

/// What a backup holds. Worlds and resource packs are big and have their own copies, so they are left out.
const PARTS: [&str; 2] = ["mods", "config"];

fn dir(pack: &Path) -> PathBuf {
    pack.join("backups")
}

fn parse(name: &str, size: u64) -> Option<Backup> {
    let (secs, rest) = name.strip_suffix(".zip")?.split_once('-')?;
    Some(Backup { name: name.into(), reason: rest.replace('-', " "), created: secs.parse().ok()?, size })
}

/// Newest first.
pub fn list(pack: &Path) -> Vec<Backup> {
    let mut all: Vec<Backup> = fs::read_dir(dir(pack)).into_iter().flatten().flatten().filter_map(|e| parse(&e.file_name().to_string_lossy(), e.metadata().ok()?.len())).collect();
    all.sort_by_key(|b| std::cmp::Reverse(b.created));
    all
}

fn add_dir(z: &mut zip::ZipWriter<fs::File>, root: &Path, rel: &Path) -> Result<()> {
    let opts = zip::write::SimpleFileOptions::default();
    for e in fs::read_dir(root.join(rel)).into_iter().flatten().flatten() {
        let r = rel.join(e.file_name());
        let name = r.to_string_lossy().replace('\\', "/");
        if e.metadata()?.is_dir() {
            add_dir(z, root, &r)?;
        } else {
            z.start_file(name, opts).map_err(|e| Error::Other(e.to_string()))?;
            z.write_all(&fs::read(e.path())?)?;
        }
    }
    Ok(())
}

fn slug(reason: &str) -> String {
    let s: String = reason.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "backup".into() } else { s }
}

/// Back up mods and config. Skips if there is nothing to save, or if one was taken a moment ago.
/// Keeps the newest `keep` backups.
pub fn create(pack: &Path, reason: &str, keep: u32, force: bool) -> Result<Option<Backup>> {
    let has = |p: &str| fs::read_dir(pack.join(p)).is_ok_and(|mut r| r.next().is_some());
    if !PARTS.iter().any(|p| has(p)) {
        return Ok(None);
    }
    let stamp = now();
    if !force && list(pack).first().is_some_and(|b| stamp.saturating_sub(b.created) < 30) {
        return Ok(None);
    }
    fs::create_dir_all(dir(pack))?;
    let name = format!("{stamp}-{}.zip", slug(reason));
    let path = dir(pack).join(&name);
    let mut z = zip::ZipWriter::new(fs::File::create(&path)?);
    for p in PARTS {
        add_dir(&mut z, pack, Path::new(p))?;
    }
    if let Ok(b) = fs::read(pack.join("installed.json")) {
        z.start_file("installed.json", zip::write::SimpleFileOptions::default()).map_err(|e| Error::Other(e.to_string()))?;
        z.write_all(&b)?;
    }
    z.finish().map_err(|e| Error::Other(e.to_string()))?;
    for old in list(pack).into_iter().skip(keep.max(1) as usize) {
        let _ = fs::remove_file(dir(pack).join(old.name));
    }
    Ok(parse(&name, fs::metadata(&path)?.len()))
}

/// Put mods, config and the install record back as they were. A fresh backup of the current state is taken first, so a restore can be undone too.
pub fn restore(pack: &Path, name: &str, keep: u32) -> Result<()> {
    let name = safe_name(name)?;
    let file = dir(pack).join(name);
    let mut zip = zip::ZipArchive::new(fs::File::open(&file).map_err(|_| Error::Other("That backup is gone.".into()))?).map_err(|e| Error::Other(e.to_string()))?;
    create(pack, "before restore", keep.max(2), true)?;
    // Clear what the backup covers. Mods are removed file by file so a shared mods folder link stays in place.
    for e in fs::read_dir(pack.join("mods")).into_iter().flatten().flatten() {
        if e.metadata().is_ok_and(|m| m.is_file()) {
            fs::remove_file(e.path())?;
        }
    }
    let _ = fs::remove_dir_all(pack.join("config"));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).map_err(|e| Error::Other(e.to_string()))?;
        let Some(rel) = e.enclosed_name().and_then(|r| crate::clean_rel(&r)) else { continue };
        let top = rel.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        if e.is_dir() || !(PARTS.contains(&top.as_str()) || rel == Path::new("installed.json")) {
            continue;
        }
        let out = pack.join(&rel);
        if let Some(d) = out.parent() {
            fs::create_dir_all(d)?;
        }
        std::io::copy(&mut e, &mut fs::File::create(out)?)?;
    }
    Ok(())
}

pub fn delete(pack: &Path, name: &str) -> Result<()> {
    fs::remove_file(dir(pack).join(safe_name(name)?))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("berger-backup-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("mods")).unwrap();
        fs::create_dir_all(d.join("config/sub")).unwrap();
        d
    }

    #[test]
    fn nothing_to_save_means_no_backup() {
        let d = pack("empty");
        fs::remove_dir(d.join("config/sub")).unwrap();
        assert_eq!(create(&d, "x", 10, true).unwrap(), None);
        assert!(list(&d).is_empty());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn backup_then_restore_brings_things_back() {
        let d = pack("roundtrip");
        fs::write(d.join("mods/a.jar"), b"A").unwrap();
        fs::write(d.join("config/sub/x.toml"), b"one").unwrap();
        fs::write(d.join("installed.json"), b"[]").unwrap();
        let b = create(&d, "Before install!", 10, true).unwrap().unwrap();
        assert!(b.name.ends_with("-before-install.zip") && b.reason == "before install");
        // Make a mess.
        fs::remove_file(d.join("mods/a.jar")).unwrap();
        fs::write(d.join("mods/b.jar"), b"B").unwrap();
        fs::write(d.join("config/sub/x.toml"), b"two").unwrap();
        restore(&d, &b.name, 10).unwrap();
        assert_eq!(fs::read(d.join("mods/a.jar")).unwrap(), b"A");
        assert!(!d.join("mods/b.jar").exists());
        assert_eq!(fs::read(d.join("config/sub/x.toml")).unwrap(), b"one");
        // The mess was saved too, so the restore can be undone.
        assert!(list(&d).iter().any(|x| x.reason == "before restore"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn quick_repeats_are_skipped_and_old_ones_pruned() {
        let d = pack("prune");
        fs::write(d.join("mods/a.jar"), b"A").unwrap();
        assert!(create(&d, "one", 10, false).unwrap().is_some());
        assert!(create(&d, "two", 10, false).unwrap().is_none(), "second one within 30s is skipped");
        for (i, secs) in [100u64, 200, 300].iter().enumerate() {
            fs::write(dir(&d).join(format!("{secs}-old{i}.zip")), b"z").unwrap();
        }
        create(&d, "three", 2, true).unwrap();
        assert_eq!(list(&d).len(), 2);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn names_cannot_escape() {
        let d = pack("names");
        assert!(restore(&d, "../x.zip", 5).is_err());
        assert!(delete(&d, "a/b.zip").is_err());
        let _ = fs::remove_dir_all(d);
    }
}
