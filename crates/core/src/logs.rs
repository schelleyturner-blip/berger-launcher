//! Game logs and crash reports, and a plain-words guess at what went wrong.
use crate::{Error, Result};
use serde::Serialize;
use std::{fs, path::Path, time::UNIX_EPOCH};

#[derive(Debug, Serialize, PartialEq)]
pub struct LogFile {
    /// "crash-reports/crash-2026-12-07.txt" or "logs/latest.log"
    pub name: String,
    pub kind: &'static str,
    pub size: u64,
    pub modified: u64,
}

/// Crash reports and logs, newest first.
pub fn list(pack: &Path) -> Vec<LogFile> {
    let mut out = vec![];
    for (folder, kind, ext) in [("crash-reports", "crash", ".txt"), ("logs", "log", ".log")] {
        for e in fs::read_dir(pack.join(folder)).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(m) = e.metadata() else { continue };
            if m.is_file() && name.ends_with(ext) {
                let modified = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
                out.push(LogFile { name: format!("{folder}/{name}"), kind, size: m.len(), modified });
            }
        }
    }
    out.sort_by_key(|l| std::cmp::Reverse(l.modified));
    out
}

/// The end of a log (the last 300 KB), since the start is rarely the interesting part.
pub fn read(pack: &Path, name: &str) -> Result<String> {
    let ok = name.split_once('/').is_some_and(|(d, f)| matches!(d, "crash-reports" | "logs") && !f.is_empty() && !f.contains(['/', '\\']) && f != "..");
    if !ok {
        return Err(Error::Other(format!("Bad log name: {name}")));
    }
    let bytes = fs::read(pack.join(name))?;
    let start = bytes.len().saturating_sub(300_000);
    Ok(String::from_utf8_lossy(&bytes[start..]).into_owned())
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Finding {
    pub title: String,
    pub detail: String,
}

fn find(title: &str, detail: impl Into<String>) -> Finding {
    Finding { title: title.into(), detail: detail.into() }
}

/// Look for the usual causes of a crash. It only reads the text, and it is a guess, not a verdict.
pub fn explain(log: &str) -> Vec<Finding> {
    let has = |s: &str| log.contains(s);
    let mut out = vec![];
    if has("OutOfMemoryError") {
        out.push(find("Ran out of memory", "Give this pack more memory in its Settings tab."));
    }
    if has("Could not reserve enough space") || has("Invalid maximum heap size") {
        out.push(find("Memory setting is too high", "Java could not get that much memory. Lower it in the pack's Settings tab."));
    }
    if has("UnsupportedClassVersionError") || has("Unsupported class file major version") {
        out.push(find("Wrong Java version", "A mod or the game needs a newer Java. Set the Java installation to Automatic."));
    }
    if has("Incompatible mods found") || has("Mod resolution failed") || has("Could not resolve") && has("mods") {
        let lines: Vec<&str> = log.lines().map(str::trim).filter(|l| l.starts_with("- Mod ") || l.starts_with("- Replace mod") || l.contains("requires")).take(6).collect();
        out.push(find("Mods that do not fit together", if lines.is_empty() { "A mod needs another mod or version that is missing. Open the log and look for the lines under the error.".into() } else { lines.join("\n") }));
    }
    if has("Missing or unsupported mandatory dependencies") {
        let lines: Vec<&str> = log.lines().map(str::trim).filter(|l| l.starts_with("Mod ID:")).take(6).collect();
        out.push(find("A mod is missing something it needs", lines.join("\n")));
    }
    if has("Mixin apply failed") || has("InvalidInjectionException") || has("MixinTransformerError") {
        let who: Vec<&str> = log.split_whitespace().filter(|w| w.contains(".mixins.json") || w.contains("mixins.") && w.ends_with(".json")).collect();
        out.push(find("A mod clashed with another mod or the game", if who.is_empty() { "Try removing the most recently added mod.".into() } else { format!("Look at the mod behind {}", who[0].trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '-' && c != '_')) }));
    }
    if has("NoClassDefFoundError") || has("ClassNotFoundException") || has("NoSuchMethodError") {
        out.push(find("A mod is missing a library, or is for another version", "Check that every mod matches this pack's Minecraft version and loader, and that required libraries like Fabric API are installed."));
    }
    if has("EXCEPTION_ACCESS_VIOLATION") || has("GLFW error") || has("OpenGL") && has("Failed") {
        out.push(find("Graphics problem", "Update your graphics driver. If you use shaders or a rendering mod, try without them."));
    }
    // Fabric, Quilt, Forge and NeoForge crash reports name the mods they suspect.
    if let Some(list) = log.lines().find_map(|l| l.trim().strip_prefix("Suspected Mods:")) {
        let mods: Vec<String> = list.split("),").map(str::trim).filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case("none")).map(|m| if m.contains('(') && !m.ends_with(')') { format!("{m})") } else { m.to_owned() }).take(5).collect();
        if !mods.is_empty() {
            out.insert(0, find("The crash points at", format!("{}\nTry turning it off in the Mods tab, or update it. \"Find the crashing mod\" in Health can confirm it.", mods.join(", "))));
        }
    }
    if let Some(line) = log.lines().find(|l| l.trim_start().starts_with("Description:")) {
        out.push(find("What the game says", line.trim().trim_start_matches("Description:").trim()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_reads_and_refuses_escapes() {
        let d = std::env::temp_dir().join(format!("berger-logs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("crash-reports")).unwrap();
        fs::create_dir_all(d.join("logs")).unwrap();
        fs::write(d.join("crash-reports/crash-1.txt"), "boom").unwrap();
        fs::write(d.join("logs/latest.log"), "hello").unwrap();
        fs::write(d.join("logs/old.log.gz"), "x").unwrap();
        let l = list(&d);
        assert_eq!(l.len(), 2);
        assert_eq!(read(&d, "logs/latest.log").unwrap(), "hello");
        assert!(read(&d, "../instance.json").is_err());
        assert!(read(&d, "logs/../x").is_err());
        assert!(read(&d, "mods/a.jar").is_err());
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn big_logs_are_trimmed_from_the_front() {
        let d = std::env::temp_dir().join(format!("berger-logs2-{}", std::process::id()));
        fs::create_dir_all(d.join("logs")).unwrap();
        fs::write(d.join("logs/latest.log"), format!("{}END", "a".repeat(400_000))).unwrap();
        let s = read(&d, "logs/latest.log").unwrap();
        assert_eq!(s.len(), 300_000);
        assert!(s.ends_with("END"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn explains_common_crashes() {
        let f = explain("java.lang.OutOfMemoryError: Java heap space");
        assert_eq!(f[0].title, "Ran out of memory");
        let f = explain("Incompatible mods found!\n\t- Mod 'Create' (create) requires any version of flywheel, which is missing!");
        assert!(f[0].detail.contains("Create"));
        let f = explain("Description: Ticking entity\nCaused by: java.lang.NoClassDefFoundError: x");
        assert_eq!(f.len(), 2);
        let f = explain("Mixin apply failed sodium.mixins.json:core.Foo -> bar");
        assert!(f[0].detail.contains("sodium.mixins.json"));
        assert!(explain("all fine").is_empty());
        let f = explain("Suspected Mods: Sodium (sodium), Create (create)\nDescription: Rendering");
        assert_eq!(f[0].title, "The crash points at");
        assert!(f[0].detail.starts_with("Sodium (sodium), Create (create)"));
        assert!(explain("Suspected Mods: None").is_empty());
        assert!(explain("\tSuspected Mods: NONE").is_empty());
    }
}
