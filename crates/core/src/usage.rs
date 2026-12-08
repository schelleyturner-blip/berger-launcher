//! How much disk Berger uses, for the summary card in the sidebar.
use crate::{layout::Dirs, settings::Settings};
use serde::Serialize;
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Summary {
    /// Everything under profiles/: mods, worlds, configs, backups.
    pub disk_bytes: u64,
    /// The backups folders alone (a part of disk_bytes).
    pub backup_bytes: u64,
    pub packs: usize,
    /// "Automatic" or the folder name of the Java chosen in Settings.
    pub java: String,
}

/// Total size of a folder. Links are not followed, so a mods folder shared between packs counts once.
pub fn dir_size(path: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(path) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// Number of enabled mods in each pack, keyed by pack id. A shared mods folder is read through the link.
pub fn mod_counts(dirs: &Dirs) -> HashMap<String, usize> {
    let Ok(rd) = fs::read_dir(dirs.profiles()) else { return HashMap::new() };
    rd.flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let n = fs::read_dir(e.path().join("mods")).map(|m| m.flatten().filter(|f| f.file_name().to_string_lossy().ends_with(".jar")).count()).unwrap_or(0);
            (e.file_name().to_string_lossy().into_owned(), n)
        })
        .collect()
}

pub fn summary(dirs: &Dirs, s: &Settings) -> Summary {
    let packs: Vec<_> = fs::read_dir(dirs.profiles()).map(|rd| rd.flatten().filter(|e| e.path().is_dir()).collect()).unwrap_or_default();
    let backup_bytes = packs.iter().map(|e| dir_size(&e.path().join("backups"))).sum();
    let disk_bytes = packs.iter().map(|e| dir_size(&e.path())).sum();
    // .../jdk-21/bin/java.exe -> jdk-21
    let java = s
        .java_path
        .as_deref()
        .and_then(|p| Path::new(p).parent()?.parent()?.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Automatic".into());
    Summary { disk_bytes, backup_bytes, packs: packs.len(), java }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("berger-usage-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn counts_files_and_backups() {
        let dirs = Dirs::new(tmp("a"));
        let pack = dirs.profiles().join("a");
        fs::create_dir_all(pack.join("backups")).unwrap();
        fs::create_dir_all(pack.join("mods")).unwrap();
        fs::write(pack.join("mods/x.jar"), [0u8; 100]).unwrap();
        fs::write(pack.join("backups/b.zip"), [0u8; 40]).unwrap();
        let mut s = Settings::default();
        let r = summary(&dirs, &s);
        assert_eq!((r.disk_bytes, r.backup_bytes, r.packs, r.java.as_str()), (140, 40, 1, "Automatic"));
        s.java_path = Some("/usr/lib/jvm/jdk-21/bin/java".into());
        assert_eq!(summary(&dirs, &s).java, "jdk-21");
    }

    #[test]
    fn counts_enabled_mods() {
        let dirs = Dirs::new(tmp("c"));
        let mods = dirs.profiles().join("p").join("mods");
        fs::create_dir_all(&mods).unwrap();
        for f in ["a.jar", "b.jar", "c.jar.disabled", "notes.txt"] {
            fs::write(mods.join(f), b"x").unwrap();
        }
        fs::create_dir_all(dirs.profiles().join("empty")).unwrap();
        let c = mod_counts(&dirs);
        assert_eq!((c["p"], c["empty"]), (2, 0));
    }

    #[test]
    fn missing_folder_is_empty() {
        let r = summary(&Dirs::new(tmp("b").join("nope")), &Settings::default());
        assert_eq!((r.disk_bytes, r.packs), (0, 0));
    }
}
