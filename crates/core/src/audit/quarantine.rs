//! Quarantine: move a jar to `<pack>/mods-disabled/` with a `.disabled` suffix, keep a record, and put it back on request.
//! Nothing here deletes a jar. A restore refuses to overwrite and checks the file came back unchanged.
use super::hash;
use crate::{auth::now, content::safe_name, Error, Result};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::{Path, PathBuf}};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quarantined {
    /// The file name it had in the mods folder.
    pub name: String,
    /// The file name inside mods-disabled.
    pub stored: String,
    pub sha512: String,
    pub at: u64,
    pub reason: String,
}

fn folder(pack: &Path) -> PathBuf {
    pack.join("mods-disabled")
}

fn manifest(pack: &Path) -> PathBuf {
    folder(pack).join("quarantine.json")
}

pub fn list(pack: &Path) -> Vec<Quarantined> {
    fs::read(manifest(pack)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(pack: &Path, all: &[Quarantined]) -> Result<()> {
    fs::create_dir_all(folder(pack))?;
    let tmp = folder(pack).join("quarantine.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(all)?)?;
    fs::rename(tmp, manifest(pack))?;
    Ok(())
}

fn log(pack: &Path, what: &str, name: &str, detail: &str) {
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(folder(pack).join("quarantine.log")) {
        let _ = writeln!(f, "{}\t{what}\t{name}\t{}", now(), detail.replace(['\n', '\t'], " "));
    }
}

fn sha512_of(path: &Path) -> Result<String> {
    Ok(hash::hash_reader(fs::File::open(path)?)?.sha512)
}

/// Rename, or copy then check then remove when the two folders are on different drives.
fn move_file(from: &Path, to: &Path) -> Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let before = sha512_of(from)?;
    fs::copy(from, to)?;
    if sha512_of(to)? != before {
        let _ = fs::remove_file(to);
        return Err(Error::Other("The copy did not match the original, so nothing was moved.".into()));
    }
    fs::remove_file(from)?;
    Ok(())
}

pub fn quarantine(pack: &Path, name: &str, reason: &str) -> Result<Quarantined> {
    safe_name(name)?;
    let src = pack.join("mods").join(name);
    if !src.is_file() {
        return Err(Error::Other(format!("{name} is not in the mods folder.")));
    }
    let stored = if name.ends_with(".disabled") { name.to_string() } else { format!("{name}.disabled") };
    let dest = folder(pack).join(&stored);
    if dest.exists() {
        return Err(Error::Other(format!("{stored} is already in quarantine. Restore or rename it first.")));
    }
    fs::create_dir_all(folder(pack))?;
    let sha512 = sha512_of(&src)?;
    move_file(&src, &dest)?;
    let entry = Quarantined { name: name.into(), stored, sha512, at: now(), reason: reason.into() };
    let mut all = list(pack);
    all.push(entry.clone());
    save(pack, &all)?;
    log(pack, "quarantine", name, reason);
    Ok(entry)
}

/// Put a quarantined jar back under its old name. Returns that name.
pub fn restore(pack: &Path, stored: &str) -> Result<String> {
    safe_name(stored)?;
    let mut all = list(pack);
    let i = all.iter().position(|q| q.stored == stored).ok_or_else(|| Error::Other(format!("{stored} is not in quarantine.")))?;
    let q = all[i].clone();
    let from = folder(pack).join(&q.stored);
    let to = pack.join("mods").join(&q.name);
    if to.exists() {
        return Err(Error::Other(format!("{} already exists in the mods folder, so it was not restored.", q.name)));
    }
    if !from.is_file() {
        return Err(Error::Other(format!("{stored} is missing from the quarantine folder.")));
    }
    fs::create_dir_all(pack.join("mods"))?;
    move_file(&from, &to)?;
    if sha512_of(&to)? != q.sha512 {
        log(pack, "restore-mismatch", &q.name, "contents differ from when it was quarantined");
    }
    all.remove(i);
    save(pack, &all)?;
    log(pack, "restore", &q.name, "");
    Ok(q.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("berger-quar-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("mods")).unwrap();
        p
    }

    #[test]
    fn quarantine_then_restore_is_byte_identical() {
        let p = pack("rt");
        let bytes: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        fs::write(p.join("mods/cool.jar"), &bytes).unwrap();
        let before = hash::hash(&bytes).sha512;

        let q = quarantine(&p, "cool.jar", "flagged by scan").unwrap();
        assert_eq!(q.stored, "cool.jar.disabled");
        assert!(!p.join("mods/cool.jar").exists());
        assert_eq!(sha512_of(&p.join("mods-disabled/cool.jar.disabled")).unwrap(), before);
        assert_eq!(list(&p), vec![q.clone()]);
        assert!(fs::read_to_string(p.join("mods-disabled/quarantine.log")).unwrap().contains("quarantine\tcool.jar"));

        assert_eq!(restore(&p, "cool.jar.disabled").unwrap(), "cool.jar");
        assert_eq!(sha512_of(&p.join("mods/cool.jar")).unwrap(), before);
        assert_eq!(fs::read(p.join("mods/cool.jar")).unwrap(), bytes);
        assert!(list(&p).is_empty());
        assert!(!p.join("mods-disabled/cool.jar.disabled").exists());
        let _ = fs::remove_dir_all(p);
    }

    #[test]
    fn nothing_is_overwritten_or_double_suffixed() {
        let p = pack("safe");
        fs::write(p.join("mods/a.jar.disabled"), b"off").unwrap();
        assert_eq!(quarantine(&p, "a.jar.disabled", "").unwrap().stored, "a.jar.disabled");
        fs::write(p.join("mods/a.jar.disabled"), b"another").unwrap();
        assert!(quarantine(&p, "a.jar.disabled", "").is_err());
        assert_eq!(fs::read(p.join("mods/a.jar.disabled")).unwrap(), b"another");
        // restoring over a file that is there again is refused
        assert!(restore(&p, "a.jar.disabled").is_err());
        assert_eq!(fs::read(p.join("mods/a.jar.disabled")).unwrap(), b"another");
        assert!(quarantine(&p, "../x.jar", "").is_err());
        assert!(quarantine(&p, "missing.jar", "").is_err());
        assert!(restore(&p, "unknown.jar").is_err());
        let _ = fs::remove_dir_all(p);
    }
}
