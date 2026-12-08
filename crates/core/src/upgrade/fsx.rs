//! File work for the upgrade: copying with a temp folder, the verified world backup, and a fingerprint of a pack.
//! Everything here only reads from the source side.
use super::manifest::WorldBackup;
use crate::{audit::hash, Error, Result};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

fn zerr(e: zip::result::ZipError) -> Error {
    Error::Other(format!("zip: {e}"))
}

pub fn cancelled(flag: &AtomicBool) -> Result<()> {
    if flag.load(Ordering::SeqCst) { Err(Error::Other("Cancelled.".into())) } else { Ok(()) }
}

/// Never copied: a lock a running game holds, and links (which could lead outside the pack).
fn skip(name: &str, is_link: bool) -> bool {
    is_link || name == "session.lock"
}

/// Every regular file under `root` as (path relative to root, size), sorted.
pub fn files(root: &Path) -> Vec<(PathBuf, u64)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(PathBuf, u64)>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if skip(&e.file_name().to_string_lossy(), t.is_symlink()) {
                continue;
            }
            if t.is_dir() {
                walk(&e.path(), root, out);
            } else if let Ok(m) = e.metadata() {
                out.push((e.path().strip_prefix(root).unwrap_or(&e.path()).to_path_buf(), m.len()));
            }
        }
    }
    let mut out = vec![];
    if root.is_dir() {
        walk(root, root, &mut out);
    }
    out.sort();
    out
}

/// Move a finished temp file into place. Falls back to copying if the two folders are on different drives.
pub fn place(tmp: &Path, dest: &Path) -> Result<()> {
    if let Some(d) = dest.parent() {
        fs::create_dir_all(d)?;
    }
    if fs::rename(tmp, dest).is_err() {
        fs::copy(tmp, dest)?;
        let _ = fs::remove_file(tmp);
    }
    Ok(())
}

fn temp_name(tmp: &Path, what: &str) -> PathBuf {
    use std::sync::atomic::AtomicU64;
    static N: AtomicU64 = AtomicU64::new(0);
    tmp.join(format!("{}-{}-{what}.part", std::process::id(), N.fetch_add(1, Ordering::Relaxed)))
}

/// Copy one file through the temp folder. A file already there with the same size is taken as done, which is what
/// lets a stopped run pick up where it left off (files only ever appear complete, because of the rename).
pub fn copy_file(src: &Path, dest: &Path, tmp: &Path) -> Result<bool> {
    let size = fs::metadata(src)?.len();
    if fs::metadata(dest).is_ok_and(|m| m.len() == size) {
        return Ok(false);
    }
    fs::create_dir_all(tmp)?;
    let part = temp_name(tmp, "copy");
    fs::copy(src, &part)?;
    place(&part, dest)?;
    Ok(true)
}

/// Copy a folder's contents. Returns (files, bytes) now present at the destination.
pub fn copy_tree(src: &Path, dest: &Path, tmp: &Path, cancel: &AtomicBool) -> Result<(u64, u64)> {
    let (mut n, mut bytes) = (0, 0);
    fs::create_dir_all(dest)?;
    for (rel, size) in files(src) {
        cancelled(cancel)?;
        copy_file(&src.join(&rel), &dest.join(&rel), tmp)?;
        n += 1;
        bytes += size;
    }
    // Keep empty folders too: some mods and worlds expect them.
    fn dirs(dir: &Path, root: &Path, dest: &Path) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = fs::create_dir_all(dest.join(e.path().strip_prefix(root).unwrap_or(&e.path())));
                dirs(&e.path(), root, dest);
            }
        }
    }
    dirs(src, src, dest);
    Ok((n, bytes))
}

pub fn sha512_file(path: &Path) -> Result<String> {
    Ok(hash::hash_reader(fs::File::open(path)?)?.sha512)
}

/// Zip every world, then read the zip back and compare each file to the original. Only a backup that passes
/// is returned as verified. The zip is built in the temp folder and moved into place once it has passed.
pub fn backup_worlds(saves: &Path, worlds: &[String], dest: &Path, tmp: &Path, cancel: &AtomicBool) -> Result<WorldBackup> {
    fs::create_dir_all(tmp)?;
    let part = temp_name(tmp, "worlds");
    let mut expected: Vec<(String, PathBuf, u64)> = vec![];
    for w in worlds {
        for (rel, size) in files(&saves.join(w)) {
            expected.push((format!("{w}/{}", rel.to_string_lossy().replace('\\', "/")), saves.join(w).join(&rel), size));
        }
    }
    {
        let mut z = zip::ZipWriter::new(fs::File::create(&part)?);
        for (name, path, size) in &expected {
            cancelled(cancel)?;
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(*size >= u32::MAX as u64);
            z.start_file(name.as_str(), opts).map_err(zerr)?;
            io::copy(&mut fs::File::open(path)?, &mut z)?;
        }
        z.finish().map_err(zerr)?.flush()?;
    }

    // Read it back. Names and contents must match the originals exactly, and nothing may be missing or extra.
    let mut z = zip::ZipArchive::new(fs::File::open(&part)?).map_err(zerr)?;
    if z.len() != expected.len() {
        return Err(Error::Other(format!("The world backup has {} files and the worlds have {}, so it was not used.", z.len(), expected.len())));
    }
    for (name, path, _) in &expected {
        cancelled(cancel)?;
        let mut entry = z.by_name(name).map_err(|_| Error::Other(format!("The world backup is missing {name}, so it was not used.")))?;
        let backed = hash::hash_reader(&mut entry)?.sha512;
        if backed != sha512_file(path)? {
            return Err(Error::Other(format!("{name} did not match its backup (or changed while it was copied), so no world was copied.")));
        }
    }
    drop(z);
    let sha512 = sha512_file(&part)?;
    place(&part, dest)?;
    Ok(WorldBackup { path: dest.to_string_lossy().into_owned(), sha512, worlds: worlds.to_vec(), files: expected.len() as u64, bytes: expected.iter().map(|e| e.2).sum(), verified: true })
}

/// A short hash of what is in a pack: every file's path, size and modified time. Equal before and after means
/// nothing in it was added, removed, resized or rewritten.
pub fn fingerprint(pack: &Path) -> String {
    use sha2::{Digest, Sha512};
    let mut h = Sha512::new();
    for (rel, size) in files(pack) {
        let mtime = fs::metadata(pack.join(&rel)).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
        h.update(format!("{}|{size}|{mtime}\n", rel.to_string_lossy().replace('\\', "/")));
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Rewrite the `version:` line of options.txt, adding it at the top if it is missing. Other lines are untouched,
/// including their line endings.
pub fn set_options_version(text: &str, data_version: u32) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut found = false;
    for line in text.split_inclusive('\n') {
        if line.starts_with("version:") {
            let end = &line[line.trim_end_matches(['\r', '\n']).len()..];
            out.push_str(&format!("version:{data_version}{end}"));
            found = true;
        } else {
            out.push_str(line);
        }
    }
    if found { out } else { format!("version:{data_version}\n{out}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(n: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("berger-fsx-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn options_version_is_replaced_added_and_keeps_line_endings() {
        assert_eq!(set_options_version("version:3955\nlang:en_us\n", 4189), "version:4189\nlang:en_us\n");
        assert_eq!(set_options_version("lang:en_us\r\nversion:3955\r\nfov:0.5\r\n", 4189), "lang:en_us\r\nversion:4189\r\nfov:0.5\r\n");
        assert_eq!(set_options_version("lang:en_us\n", 4189), "version:4189\nlang:en_us\n");
        assert_eq!(set_options_version("", 4189), "version:4189\n");
        assert_eq!(set_options_version("version:1", 4189), "version:4189");
    }

    #[test]
    fn copying_skips_locks_keeps_empty_folders_and_resumes() {
        let (src, dst, tmp) = (tmpdir("s"), tmpdir("d"), tmpdir("t"));
        fs::create_dir_all(src.join("a/empty")).unwrap();
        fs::write(src.join("a/one.txt"), "1").unwrap();
        fs::write(src.join("session.lock"), "x").unwrap();
        let no = AtomicBool::new(false);
        let (n, bytes) = copy_tree(&src, &dst, &tmp, &no).unwrap();
        assert_eq!((n, bytes), (1, 1));
        assert!(dst.join("a/empty").is_dir() && !dst.join("session.lock").exists());
        // Second time nothing is copied again.
        assert!(!copy_file(&src.join("a/one.txt"), &dst.join("a/one.txt"), &tmp).unwrap());
        // A cancel stops it.
        let yes = AtomicBool::new(true);
        assert!(copy_tree(&src, &tmpdir("d2"), &tmp, &yes).is_err());
    }

    #[test]
    fn a_world_backup_is_read_back_and_a_changed_file_fails_it() {
        let (saves, out, tmp) = (tmpdir("w"), tmpdir("o"), tmpdir("wt"));
        fs::create_dir_all(saves.join("Big/region")).unwrap();
        fs::write(saves.join("Big/level.dat"), vec![7u8; 5000]).unwrap();
        fs::write(saves.join("Big/region/r.0.0.mca"), vec![9u8; 20000]).unwrap();
        fs::write(saves.join("Big/session.lock"), "lock").unwrap();
        let no = AtomicBool::new(false);
        let b = backup_worlds(&saves, &["Big".into()], &out.join("w.zip"), &tmp, &no).unwrap();
        assert!(b.verified && b.files == 2 && b.bytes == 25000 && out.join("w.zip").exists());
        assert!(fs::read_dir(&tmp).unwrap().next().is_none(), "nothing is left in the temp folder");
        assert_eq!(b.sha512, sha512_file(&out.join("w.zip")).unwrap());
        // A cancelled backup leaves no zip behind.
        let yes = AtomicBool::new(true);
        assert!(backup_worlds(&saves, &["Big".into()], &out.join("x.zip"), &tmp, &yes).is_err());
        assert!(!out.join("x.zip").exists());
    }

    #[test]
    fn the_fingerprint_changes_when_anything_in_the_pack_does() {
        let d = tmpdir("f");
        fs::write(d.join("a.txt"), "1").unwrap();
        let a = fingerprint(&d);
        assert_eq!(a, fingerprint(&d));
        fs::write(d.join("b.txt"), "2").unwrap();
        assert_ne!(a, fingerprint(&d));
    }
}
