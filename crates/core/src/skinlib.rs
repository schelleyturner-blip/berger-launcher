//! Skins you keep in Berger, so you can switch between them without hunting for the file again.
//! Each skin is a PNG in the `skins` folder, plus a small `index.json` with its name and arm style.
use crate::{cover, Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_SKINS: usize = 24;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Saved {
    pub id: String,
    pub name: String,
    /// "classic" or "slim".
    pub variant: String,
}

fn index(dir: &Path) -> PathBuf {
    dir.join("index.json")
}

pub fn list(dir: &Path) -> Vec<Saved> {
    let all: Vec<Saved> = fs::read(index(dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // A skin whose picture went missing is left out, so the list never shows something that cannot be worn.
    all.into_iter().filter(|s| file(dir, &s.id).map(|f| f.is_file()).unwrap_or(false)).collect()
}

fn write(dir: &Path, all: &[Saved]) -> Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join("index.json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(all).map_err(|e| Error::Other(e.to_string()))?)?;
    fs::rename(tmp, index(dir))?;
    Ok(())
}

/// Where a skin's picture is. The id is only ever letters and digits, so it cannot point outside the folder.
pub fn file(dir: &Path, id: &str) -> Result<PathBuf> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(Error::Other("That skin is not in your list.".into()));
    }
    Ok(dir.join(format!("{id}.png")))
}

pub fn add(dir: &Path, from: &Path, name: &str, variant: &str) -> Result<Saved> {
    cover::skin_data(from)?; // checks it is a real skin-sized PNG
    let mut all = list(dir);
    if all.len() >= MAX_SKINS {
        return Err(Error::Other(format!("You can keep {MAX_SKINS} skins. Delete one first.")));
    }
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("{nanos:x}");
    let name = name.trim();
    let name: String = if name.is_empty() { format!("Skin {}", all.len() + 1) } else { name.chars().take(40).collect() };
    fs::create_dir_all(dir)?;
    fs::copy(from, file(dir, &id)?)?;
    let saved = Saved { id, name, variant: if variant == "slim" { "slim".into() } else { "classic".into() } };
    all.push(saved.clone());
    write(dir, &all)?;
    Ok(saved)
}

pub fn rename(dir: &Path, id: &str, name: &str) -> Result<()> {
    let mut all = list(dir);
    let s = all.iter_mut().find(|s| s.id == id).ok_or_else(|| Error::Other("That skin is not in your list.".into()))?;
    let name = name.trim();
    if !name.is_empty() {
        s.name = name.chars().take(40).collect();
    }
    write(dir, &all)
}

pub fn remove(dir: &Path, id: &str) -> Result<()> {
    let path = file(dir, id)?;
    let mut all = list(dir);
    all.retain(|s| s.id != id);
    write(dir, &all)?;
    let _ = fs::remove_file(path);
    Ok(())
}

pub fn data(dir: &Path, id: &str) -> Result<String> {
    cover::skin_data(&file(dir, id)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn png(path: &Path, w: u32, h: u32) {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90]));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        fs::write(path, out).unwrap();
    }
    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("berger-skinlib-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn saved_skins_can_be_added_listed_renamed_and_removed() {
        let root = tmp("a");
        let (lib, src) = (root.join("skins"), root.join("in.png"));
        png(&src, 64, 64);
        let a = add(&lib, &src, "  Red hoodie ", "slim").unwrap();
        let b = add(&lib, &src, "", "weird").unwrap();
        assert_eq!((a.name.as_str(), a.variant.as_str()), ("Red hoodie", "slim"));
        assert_eq!((b.name.as_str(), b.variant.as_str()), ("Skin 2", "classic"));
        assert_eq!(list(&lib).len(), 2);
        assert!(data(&lib, &a.id).unwrap().starts_with("data:image/png;base64,"));
        rename(&lib, &a.id, "Blue").unwrap();
        assert_eq!(list(&lib)[0].name, "Blue");
        remove(&lib, &a.id).unwrap();
        assert_eq!(list(&lib).len(), 1);
        assert!(!file(&lib, &a.id).unwrap().exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn only_real_skins_are_kept_and_ids_cannot_escape_the_folder() {
        let root = tmp("b");
        let (lib, src) = (root.join("skins"), root.join("bad.png"));
        png(&src, 100, 100);
        assert!(add(&lib, &src, "x", "classic").is_err());
        fs::write(&src, b"not a png").unwrap();
        assert!(add(&lib, &src, "x", "classic").is_err());
        assert!(file(&lib, "../secret").is_err());
        assert!(file(&lib, "").is_err());
        assert!(remove(&lib, "..\\x").is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_skin_whose_picture_is_gone_drops_out_of_the_list() {
        let root = tmp("c");
        let (lib, src) = (root.join("skins"), root.join("in.png"));
        png(&src, 64, 32);
        let a = add(&lib, &src, "Old layout", "classic").unwrap();
        fs::remove_file(file(&lib, &a.id).unwrap()).unwrap();
        assert!(list(&lib).is_empty());
        let _ = fs::remove_dir_all(root);
    }
}
