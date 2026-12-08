//! The Files tab: browse a pack's folder and edit its text files (configs, options, crash reports) without leaving
//! Berger. Paths are always inside the pack, a file is backed up before it is overwritten, and a file the game
//! changed since it was opened is never overwritten by an older copy.

use crate::{auth::now, Error, Result};
use serde::Serialize;
use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

/// Text files bigger than this are not opened in the editor.
pub const MAX_TEXT: u64 = 1 << 20;
const KEEP_BACKUPS: usize = 10;
const TEXT_EXT: [&str; 20] = ["txt", "json", "json5", "toml", "cfg", "conf", "properties", "yml", "yaml", "ini", "log", "md", "xml", "csv", "snbt", "mcmeta", "txt2", "lang", "js", "zs"];

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// Seconds since 1970.
    pub modified: u64,
    /// Can be opened in the editor.
    pub text: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TextFile {
    pub path: String,
    pub text: String,
    pub size: u64,
    /// Milliseconds since 1970. Sent back on save so a change by the game in the meantime is noticed.
    pub modified_ms: u64,
    /// Why saving is not offered, if it is not.
    pub read_only: Option<String>,
}

fn bad(msg: &str) -> Error {
    Error::Other(msg.into())
}

/// A path typed or clicked in the UI, resolved inside `pack`. Rejects `..`, absolute paths and links that lead out.
pub fn resolve(pack: &Path, rel: &str) -> Result<PathBuf> {
    let rel = rel.replace('\\', "/");
    // Paths from the UI are always relative to the pack. A leading slash or a drive letter means someone is aiming elsewhere.
    if rel.starts_with('/') || rel.contains(':') {
        return Err(bad("That path is outside the pack."));
    }
    let mut out = pack.to_path_buf();
    for c in Path::new(rel.trim_matches('/')).components() {
        match c {
            Component::Normal(n) => out.push(n),
            Component::CurDir => {}
            _ => return Err(bad("That path is outside the pack.")),
        }
    }
    // Resolve links so a folder link cannot lead out of the pack.
    if let (Ok(real), Ok(root)) = (out.canonicalize(), pack.canonicalize()) {
        if !real.starts_with(&root) {
            return Err(bad("That path is outside the pack."));
        }
    }
    Ok(out)
}

fn looks_text(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| TEXT_EXT.contains(&e.to_ascii_lowercase().as_str()))
        || path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == "options.txt" || n.starts_with("crash-") || n == "latest.log")
}

fn secs(m: &fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

fn millis(m: &fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Folders first, then files, each A to Z.
pub fn list(pack: &Path, rel: &str) -> Result<Vec<Entry>> {
    let dir = resolve(pack, rel)?;
    if !dir.is_dir() {
        return Err(bad("That folder is not there."));
    }
    let mut out: Vec<Entry> = fs::read_dir(&dir)?
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = m.is_dir();
            Some(Entry { text: !is_dir && m.len() <= MAX_TEXT && looks_text(&e.path()), name, dir: is_dir, size: if is_dir { 0 } else { m.len() }, modified: secs(&m) })
        })
        .collect();
    out.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

/// Where saving is not allowed, with the reason. Worlds, jars and Berger's own records are not for hand editing.
fn protected(rel: &str) -> Option<&'static str> {
    let r = rel.replace('\\', "/").trim_matches('/').to_lowercase();
    let first = r.split('/').next().unwrap_or("");
    if first == "saves" {
        Some("Worlds are not edited here. Berger backs them up and upgrades them in other ways.")
    } else if first == "backups" {
        Some("Backups are kept as they were saved.")
    } else if matches!(r.as_str(), "installed.json" | "instance.json" | "berger-benchmark.json" | "berger-benchmark-result.json" | "upgrade-manifest.json" | "upgrade-report.json") {
        Some("Berger keeps this file itself.")
    } else {
        None
    }
}

pub fn read(pack: &Path, rel: &str) -> Result<TextFile> {
    let p = resolve(pack, rel)?;
    let m = fs::metadata(&p).map_err(|_| bad("That file is not there."))?;
    if m.is_dir() {
        return Err(bad("That is a folder."));
    }
    if m.len() > MAX_TEXT {
        return Err(bad("That file is over 1 MB, which is too big to edit here. Open the folder to use another editor."));
    }
    let bytes = fs::read(&p)?;
    if bytes.contains(&0) {
        return Err(bad("That is not a text file."));
    }
    let text = String::from_utf8(bytes).map_err(|_| bad("That file is not plain UTF-8 text, so Berger will not risk changing it."))?;
    Ok(TextFile { path: rel.replace('\\', "/").trim_matches('/').to_string(), size: m.len(), modified_ms: millis(&m), read_only: protected(rel).map(String::from), text })
}

fn backup_dir(pack: &Path) -> PathBuf {
    pack.join("backups").join("files")
}

/// Save `text` over the file. `expected_ms` is the `modified_ms` it had when opened; if the file is different now,
/// nothing is written. The old content is copied to the pack's backups first, and only the newest few are kept.
pub fn write(pack: &Path, rel: &str, text: &str, expected_ms: u64, game_running: bool) -> Result<()> {
    if let Some(why) = protected(rel) {
        return Err(bad(why));
    }
    if game_running {
        return Err(bad("Close the game first. It would write its own copy of the file when it closes and undo your change."));
    }
    if text.len() as u64 > MAX_TEXT {
        return Err(bad("That is over 1 MB, which is too big to save here."));
    }
    let p = resolve(pack, rel)?;
    let m = fs::metadata(&p).map_err(|_| bad("That file is not there any more."))?;
    if !m.is_file() || !looks_text(&p) {
        return Err(bad("Berger only saves plain text files."));
    }
    if millis(&m) != expected_ms {
        return Err(bad("This file changed after you opened it. Close it and open it again so you do not overwrite the newer version."));
    }
    // The backup comes first. If it cannot be made, the file is not touched.
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let dir = backup_dir(pack);
    fs::create_dir_all(&dir)?;
    // Always later than every earlier copy of this file, so the newest copy is never mistaken for the oldest.
    let stamp = versions(pack, rel).first().map_or(0, |(_, t)| t + 1).max(now());
    fs::copy(&p, dir.join(format!("{stamp}-{name}")))?;
    let part = p.with_file_name(format!("{name}.berger-part"));
    fs::write(&part, text)?;
    if let Err(e) = fs::rename(&part, &p) {
        let _ = fs::remove_file(&part);
        return Err(e.into());
    }
    prune(&dir, &name);
    Ok(())
}

fn prune(dir: &Path, name: &str) {
    let suffix = format!("-{name}");
    let mut mine: Vec<(u64, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let stamp: u64 = n.strip_suffix(&suffix)?.parse().ok()?;
            Some((stamp, e.path()))
        })
        .collect();
    mine.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    for (_, p) in mine.into_iter().skip(KEEP_BACKUPS) {
        let _ = fs::remove_file(p);
    }
}

/// The saved copies of one file, newest first, as (file name in the backups folder, seconds).
pub fn versions(pack: &Path, rel: &str) -> Vec<(String, u64)> {
    let Some(name) = Path::new(rel.trim_matches('/')).file_name().map(|n| n.to_string_lossy().into_owned()) else { return vec![] };
    let suffix = format!("-{name}");
    let mut v: Vec<(String, u64)> = fs::read_dir(backup_dir(pack))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            let stamp: u64 = n.strip_suffix(&suffix)?.parse().ok()?;
            Some((n, stamp))
        })
        .collect();
    v.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
    v
}

/// The text of one saved copy, so it can be put back in the editor and saved again.
pub fn read_version(pack: &Path, name: &str) -> Result<String> {
    if name.contains(['/', '\\']) || name.contains("..") {
        return Err(bad("That is not a saved copy."));
    }
    let p = backup_dir(pack).join(name);
    String::from_utf8(fs::read(&p).map_err(|_| bad("That saved copy is not there any more."))?).map_err(|_| bad("That saved copy is not plain text."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(tag: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("berger-files-{tag}-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&p);
        for d in ["config", "mods", "saves/W", "logs", "crash-reports"] {
            fs::create_dir_all(p.join(d)).unwrap();
        }
        fs::write(p.join("config/sodium.json"), r#"{"a":1}"#).unwrap();
        fs::write(p.join("options.txt"), "renderDistance:12\n").unwrap();
        fs::write(p.join("mods/x.jar"), b"PK\x03\x04\0\0").unwrap();
        fs::write(p.join("saves/W/level.dat"), b"\x1f\x8b\0").unwrap();
        fs::write(p.join("crash-reports/crash-1.txt"), "---- Minecraft Crash Report ----").unwrap();
        fs::write(p.join("installed.json"), "[]").unwrap();
        p
    }

    #[test]
    fn paths_cannot_leave_the_pack() {
        let p = pack("path");
        for bad in ["../x", "config/../../x", "/etc/passwd", "C:\\Windows\\win.ini", "..\\x", "config/../.."] {
            assert!(resolve(&p, bad).is_err(), "{bad}");
        }
        assert_eq!(resolve(&p, "config/sodium.json").unwrap(), p.join("config").join("sodium.json"));
        assert_eq!(resolve(&p, "config\\sodium.json").unwrap(), p.join("config").join("sodium.json"));
        assert_eq!(resolve(&p, "").unwrap(), p);
        assert!(read(&p, "../options.txt").is_err() && list(&p, "../").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_inside_the_pack_cannot_lead_outside_it() {
        let p = pack("link");
        let outside = std::env::temp_dir().join(format!("berger-outside-{}", std::process::id()));
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("secret.txt"), "no").unwrap();
        std::os::unix::fs::symlink(&outside, p.join("config/out")).unwrap();
        assert!(list(&p, "config/out").is_err());
        assert!(read(&p, "config/out/secret.txt").is_err());
        let _ = fs::remove_dir_all(outside);
    }

    #[test]
    fn listing_puts_folders_first_and_marks_what_can_be_edited() {
        let p = pack("list");
        let top = list(&p, "").unwrap();
        let names: Vec<_> = top.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["config", "crash-reports", "logs", "mods", "saves", "installed.json", "options.txt"]);
        assert!(top.iter().find(|e| e.name == "options.txt").unwrap().text);
        assert!(top.iter().find(|e| e.name == "config").unwrap().dir);
        let mods = list(&p, "mods").unwrap();
        assert!(!mods[0].text, "a jar is not text");
        let big = p.join("config/big.json");
        fs::write(&big, vec![b'a'; MAX_TEXT as usize + 1]).unwrap();
        assert!(!list(&p, "config").unwrap().iter().find(|e| e.name == "big.json").unwrap().text, "too big to open");
        assert!(list(&p, "nope").is_err());
    }

    #[test]
    fn only_plain_text_is_opened() {
        let p = pack("read");
        let f = read(&p, "config/sodium.json").unwrap();
        assert_eq!((f.text.as_str(), f.size, f.read_only), (r#"{"a":1}"#, 7, None));
        assert!(f.modified_ms > 0);
        assert!(read(&p, "mods/x.jar").unwrap_err().to_string().contains("not a text file"));
        fs::write(p.join("config/latin.cfg"), [0xe9u8, b'x']).unwrap();
        assert!(read(&p, "config/latin.cfg").unwrap_err().to_string().contains("UTF-8"));
        assert!(read(&p, "config").unwrap_err().to_string().contains("folder"));
        assert!(read(&p, "nothing.txt").is_err());
        assert!(read(&p, "installed.json").unwrap().read_only.is_some(), "Berger's own record opens but cannot be saved");
        assert!(read(&p, "saves/W/level.dat").is_err());
    }

    #[test]
    fn saving_backs_up_the_old_file_first_and_keeps_only_the_newest_ten() {
        let p = pack("save");
        let rel = "config/sodium.json";
        for i in 0..12 {
            let f = read(&p, rel).unwrap();
            write(&p, rel, &format!("{{\"a\":{}}}", i + 2), f.modified_ms, false).unwrap();
            // The file's own time can repeat within a millisecond on a fast disk; make each save a distinct moment.
            let t = std::time::SystemTime::now() + std::time::Duration::from_millis(5 * (i + 1));
            fs::File::options().write(true).open(p.join(rel)).unwrap().set_modified(t).unwrap();
        }
        assert_eq!(fs::read_to_string(p.join(rel)).unwrap(), r#"{"a":13}"#);
        let v = versions(&p, rel);
        assert_eq!(v.len(), KEEP_BACKUPS, "{v:?}");
        let newest = fs::read_to_string(backup_dir(&p).join(&v[0].0)).unwrap();
        assert_eq!(newest, r#"{"a":12}"#, "the newest backup is what the file held just before the last save");
        assert!(!p.join("config/sodium.json.berger-part").exists(), "no half-written file left");
        // Backups are listed by the same pack backups code without confusing it.
        assert!(crate::backup::list(&p).is_empty());
    }

    #[test]
    fn a_file_the_game_changed_since_it_was_opened_is_not_overwritten() {
        let p = pack("stale");
        let f = read(&p, "options.txt").unwrap();
        fs::write(p.join("options.txt"), "renderDistance:32\n").unwrap();
        let t = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        fs::File::options().write(true).open(p.join("options.txt")).unwrap().set_modified(t).unwrap();
        let e = write(&p, "options.txt", "renderDistance:2\n", f.modified_ms, false).unwrap_err().to_string();
        assert!(e.contains("changed after you opened"), "{e}");
        assert_eq!(fs::read_to_string(p.join("options.txt")).unwrap(), "renderDistance:32\n");
        assert!(versions(&p, "options.txt").is_empty(), "and no backup was made for a save that did not happen");
    }

    #[test]
    fn a_saved_copy_can_be_read_back_but_only_from_the_backups_folder() {
        let p = pack("version");
        let f = read(&p, "options.txt").unwrap();
        write(&p, "options.txt", "renderDistance:4\n", f.modified_ms, false).unwrap();
        let v = versions(&p, "options.txt");
        assert_eq!(read_version(&p, &v[0].0).unwrap(), "renderDistance:12\n");
        assert!(read_version(&p, "../../options.txt").is_err() && read_version(&p, "a/b").is_err() && read_version(&p, "nope").is_err());
    }

    #[test]
    fn saving_is_refused_where_it_would_do_harm() {
        let p = pack("refuse");
        let ms = |rel: &str| millis(&fs::metadata(p.join(rel)).unwrap());
        let before = fs::read(p.join("options.txt")).unwrap();
        assert!(write(&p, "options.txt", "x", ms("options.txt"), true).unwrap_err().to_string().contains("Close the game"));
        assert!(write(&p, "installed.json", "[]", ms("installed.json"), false).unwrap_err().to_string().contains("Berger keeps"));
        assert!(write(&p, "saves/W/level.dat", "x", 0, false).unwrap_err().to_string().contains("Worlds"));
        assert!(write(&p, "mods/x.jar", "x", ms("mods/x.jar"), false).unwrap_err().to_string().contains("plain text"));
        assert!(write(&p, "../escape.txt", "x", 0, false).is_err());
        assert!(write(&p, "nothing.txt", "x", 0, false).is_err());
        assert!(write(&p, "options.txt", &"a".repeat(MAX_TEXT as usize + 1), ms("options.txt"), false).is_err());
        assert_eq!(fs::read(p.join("options.txt")).unwrap(), before, "nothing changed");
        assert!(!p.join("backups").exists(), "no backups for saves that did not happen");
    }
}
