//! The picture behind the main part of the window. One picture, kept as a small JPEG in Berger's own folder,
//! so the original can be moved or deleted without the background going missing.
use crate::{Error, Result};
use base64::Engine;
use std::fs;
use std::path::{Path, PathBuf};

const FILE: &str = "wallpaper.jpg";
const MAX_IN: u64 = 40_000_000;
const MAX_W: u32 = 1920;
const MAX_H: u32 = 1200;

fn path(root: &Path) -> PathBuf {
    root.join(FILE)
}

/// Reads a picture the person chose, shrinks it to screen size and keeps it.
pub fn set(root: &Path, src: &Path) -> Result<()> {
    let meta = fs::metadata(src).map_err(|_| Error::Other("Could not read that file.".into()))?;
    if !meta.is_file() || meta.len() > MAX_IN {
        return Err(Error::Other("Pick a picture under 40 MB.".into()));
    }
    let img = image::ImageReader::open(src)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| Error::Other("Could not read that file.".into()))?
        .decode()
        .map_err(|_| Error::Other("That is not a picture Berger can open. Use a PNG, JPG or WebP.".into()))?;
    let img = if img.width() > MAX_W || img.height() > MAX_H { img.resize(MAX_W, MAX_H, image::imageops::FilterType::Triangle) } else { img };
    let rgb = img.to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 86).encode_image(&rgb).map_err(|e| Error::Other(e.to_string()))?;
    fs::create_dir_all(root)?;
    let tmp = root.join("wallpaper.jpg.part");
    fs::write(&tmp, out)?;
    fs::rename(&tmp, path(root))?;
    Ok(())
}

/// The kept picture as a data URL, or None when there is none.
pub fn data(root: &Path) -> Option<String> {
    let bytes = fs::read(path(root)).ok()?;
    Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

pub fn clear(root: &Path) {
    let _ = fs::remove_file(path(root));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("berger-wall-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn keeps_a_shrunken_copy_and_can_clear_it() {
        let d = tmp("ok");
        let src = d.join("big.png");
        image::RgbaImage::from_fn(3000, 2000, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, 120, 200])).save(&src).unwrap();
        assert!(data(&d).is_none());
        set(&d, &src).unwrap();
        let url = data(&d).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
        let kept = image::open(d.join(FILE)).unwrap();
        assert!(kept.width() <= MAX_W && kept.height() <= MAX_H);
        clear(&d);
        assert!(data(&d).is_none());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn rejects_files_that_are_not_pictures() {
        let d = tmp("bad");
        let src = d.join("note.png");
        fs::write(&src, b"not a picture").unwrap();
        assert!(set(&d, &src).is_err());
        assert!(set(&d, &d.join("missing.png")).is_err());
        assert!(data(&d).is_none());
        let _ = fs::remove_dir_all(d);
    }
}
