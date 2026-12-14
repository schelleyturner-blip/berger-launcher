//! Cover art for a pack. Whatever picture is given gets cropped to 16:9, shrunk and saved as `cover.jpg`,
//! so covers stay small and a strange file can never end up in the pack folder.
use crate::{Error, Result};
use base64::Engine;
use std::{fs, io::Cursor, path::Path};

const W: u32 = 640;
const H: u32 = 360;
const MAX_INPUT: u64 = 25_000_000;

pub fn set_from_bytes(pack: &Path, bytes: &[u8]) -> Result<()> {
    if bytes.len() as u64 > MAX_INPUT {
        return Err(Error::Other("That picture is too big. Pick one under 25 MB.".into()));
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| Error::Other("Could not read that picture.".into()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(10_000);
    limits.max_image_height = Some(10_000);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|_| Error::Other("That is not a picture Berger can open. Use a PNG, JPG or WebP.".into()))?;
    let rgb = img.resize_to_fill(W, H, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85).encode_image(&rgb).map_err(|_| Error::Other("Could not save the cover.".into()))?;
    fs::write(pack.join("cover.jpg"), out)?;
    Ok(())
}

/// A picture sent as base64 text, with or without a `data:image/png;base64,` start. Used for the built in burger covers.
pub fn set_from_base64(pack: &Path, data: &str) -> Result<()> {
    let raw = data.split_once(',').map_or(data, |(_, b)| b);
    if raw.len() as u64 > MAX_INPUT * 4 / 3 + 8 {
        return Err(Error::Other("That picture is too big. Pick one under 25 MB.".into()));
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(raw.trim()).map_err(|_| Error::Other("Could not read that picture.".into()))?;
    set_from_bytes(pack, &bytes)
}

pub fn set_from_file(pack: &Path, file: &Path) -> Result<()> {
    let ext = file.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err(Error::Other("Covers are PNG, JPG or WebP pictures.".into()));
    }
    if fs::metadata(file).map_err(|_| Error::Other("Could not read that file.".into()))?.len() > MAX_INPUT {
        return Err(Error::Other("That picture is too big. Pick one under 25 MB.".into()));
    }
    set_from_bytes(pack, &fs::read(file)?)
}

pub fn clear(pack: &Path) {
    let _ = fs::remove_file(pack.join("cover.jpg"));
}

/// The cover as a data URL, or None if the pack has none.
pub fn read(pack: &Path) -> Option<String> {
    let bytes = fs::read(pack.join("cover.jpg")).ok()?;
    Some(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// A skin file as a data URL, for the preview before it is uploaded. Skins are tiny PNGs.
pub fn skin_data(file: &Path) -> Result<String> {
    let bytes = fs::read(file).map_err(|_| Error::Other("Could not read that file.".into()))?;
    if bytes.len() > 200_000 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(Error::Other("A skin is a small PNG file.".into()));
    }
    // 64x64 or the old 64x32 layout. The size sits at a fixed spot in the PNG header.
    let (w, h) = (u32::from_be_bytes(bytes.get(16..20).unwrap_or(&[0; 4]).try_into().unwrap()), u32::from_be_bytes(bytes.get(20..24).unwrap_or(&[0; 4]).try_into().unwrap()));
    if w != 64 || (h != 64 && h != 32) {
        return Err(Error::Other("Skins are 64 by 64 pixels (or the old 64 by 32).".into()));
    }
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 120]));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    }

    fn tmp(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("berger-cover-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn any_picture_becomes_a_small_16_by_9_jpeg() {
        let d = tmp("a");
        assert!(read(&d).is_none());
        set_from_bytes(&d, &png(1920, 1080)).unwrap();
        set_from_bytes(&d, &png(300, 900)).unwrap();
        let got = image::open(d.join("cover.jpg")).unwrap();
        assert_eq!((got.width(), got.height()), (640, 360));
        assert!(read(&d).unwrap().starts_with("data:image/jpeg;base64,"));
        clear(&d);
        assert!(read(&d).is_none());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn non_pictures_are_refused() {
        let d = tmp("b");
        assert!(set_from_bytes(&d, b"MZ this is a program").is_err());
        fs::write(d.join("x.exe"), b"x").unwrap();
        assert!(set_from_file(&d, &d.join("x.exe")).is_err());
        assert!(!d.join("cover.jpg").exists());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn skins_must_be_real_skin_pngs() {
        let d = tmp("c");
        fs::write(d.join("s.png"), png(64, 64)).unwrap();
        fs::write(d.join("old.png"), png(64, 32)).unwrap();
        fs::write(d.join("big.png"), png(128, 128)).unwrap();
        fs::write(d.join("no.png"), b"nope").unwrap();
        assert!(skin_data(&d.join("s.png")).unwrap().starts_with("data:image/png;base64,"));
        assert!(skin_data(&d.join("old.png")).is_ok());
        assert!(skin_data(&d.join("big.png")).is_err());
        assert!(skin_data(&d.join("no.png")).is_err());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn a_picture_sent_as_text_becomes_the_cover_and_junk_is_refused() {
        let d = std::env::temp_dir().join(format!("berger-cover-b64-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let mut png = Vec::new();
        image::DynamicImage::new_rgb8(32, 18).write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
        set_from_base64(&d, &format!("data:image/png;base64,{b64}")).unwrap();
        assert!(d.join("cover.jpg").is_file());
        fs::remove_file(d.join("cover.jpg")).unwrap();
        set_from_base64(&d, &b64).unwrap();
        assert!(d.join("cover.jpg").is_file());
        assert!(set_from_base64(&d, "data:image/png;base64,@@@@").is_err());
        assert!(set_from_base64(&d, &base64::engine::general_purpose::STANDARD.encode(b"not a picture")).is_err());
        let _ = fs::remove_dir_all(&d);
    }
}
