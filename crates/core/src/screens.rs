//! Screenshots the game saved in each pack.
use crate::{content::safe_name, Error, Result};
use base64::Engine;
use serde::Serialize;
use std::{fs, path::Path, time::UNIX_EPOCH};

#[derive(Debug, Serialize, PartialEq)]
pub struct Shot {
    pub pack: String,
    pub name: String,
    pub modified: u64,
    pub size: u64,
}

fn is_image(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.ends_with(".png") || n.ends_with(".jpg") || n.ends_with(".jpeg")
}

/// Screenshots in one pack folder, newest first.
pub fn list(pack_id: &str, pack_dir: &Path) -> Vec<Shot> {
    let mut v: Vec<Shot> = fs::read_dir(pack_dir.join("screenshots"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let m = e.metadata().ok()?;
            (m.is_file() && is_image(&name)).then(|| Shot { pack: pack_id.into(), name, modified: m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0), size: m.len() })
        })
        .collect();
    v.sort_by_key(|s| std::cmp::Reverse(s.modified));
    v
}

/// The picture as a data URL the page can show. Big files are refused so the app stays quick.
pub fn read(pack_dir: &Path, name: &str) -> Result<String> {
    let name = safe_name(name)?;
    if !is_image(name) {
        return Err(Error::Other("Not an image".into()));
    }
    let path = pack_dir.join("screenshots").join(name);
    if fs::metadata(&path)?.len() > 12_000_000 {
        return Err(Error::Other("That screenshot is too big to preview. Open the folder to see it.".into()));
    }
    let mime = if name.to_ascii_lowercase().ends_with(".png") { "image/png" } else { "image/jpeg" };
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(fs::read(path)?)))
}

/// Where one screenshot is on disk, after checking the name is a plain image name.
pub fn path(pack_dir: &Path, name: &str) -> Result<std::path::PathBuf> {
    let name = safe_name(name)?;
    if !is_image(name) {
        return Err(Error::Other("Not an image".into()));
    }
    Ok(pack_dir.join("screenshots").join(name))
}

pub fn delete(pack_dir: &Path, name: &str) -> Result<()> {
    let name = safe_name(name)?;
    if !is_image(name) {
        return Err(Error::Other("Not an image".into()));
    }
    fs::remove_file(pack_dir.join("screenshots").join(name))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_reads_and_deletes_only_images() {
        let d = std::env::temp_dir().join(format!("berger-shots-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("screenshots")).unwrap();
        fs::write(d.join("screenshots/a.png"), b"\x89PNG").unwrap();
        fs::write(d.join("screenshots/notes.txt"), b"x").unwrap();
        fs::write(d.join("instance.json"), b"{}").unwrap();
        let l = list("p", &d);
        assert_eq!(l.len(), 1);
        assert!(read(&d, "a.png").unwrap().starts_with("data:image/png;base64,"));
        assert!(read(&d, "../instance.json").is_err());
        assert!(read(&d, "notes.txt").is_err());
        assert!(delete(&d, "notes.txt").is_err());
        delete(&d, "a.png").unwrap();
        assert!(list("p", &d).is_empty());
        let _ = fs::remove_dir_all(d);
    }
}
