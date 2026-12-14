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

/// The log with runs of repeated lines folded into one, and how many lines that hid.
#[derive(Debug, PartialEq)]
pub struct Compacted {
    pub text: String,
    pub lines: usize,
    pub hidden: usize,
}

/// A log line without its leading `[12:34:56]` time, so the same message at different moments counts as a repeat.
fn body(line: &str) -> &str {
    let b = line.as_bytes();
    if b.len() > 10 && b[0] == b'[' && b[3] == b':' && b[6] == b':' && b[9] == b']' && b[1..9].iter().enumerate().all(|(i, c)| i == 2 || i == 5 || c.is_ascii_digit()) {
        line[10..].trim_start()
    } else {
        line
    }
}

/// Fold runs where the same one to four lines come round again and again. A game stuck in a loop can write hundreds of
/// thousands of lines, which freezes a text view and buries the part that matters. The first copy is kept in full, and
/// one note says how many more followed. Nothing else is touched, so it is safe to read as a log.
pub fn compact(text: &str) -> Compacted {
    const MIN_REPEATS: usize = 4;
    let lines: Vec<&str> = text.lines().collect();
    let keys: Vec<&str> = lines.iter().map(|l| body(l)).collect();
    let mut out = String::with_capacity(text.len() / 2);
    let (mut i, mut hidden) = (0, 0);
    while i < lines.len() {
        // The block length that covers the most lines wins, shortest first on a tie.
        let mut best: Option<(usize, usize)> = None; // (block length, copies)
        for l in 1..=4usize {
            if i + l * MIN_REPEATS > lines.len() {
                break;
            }
            let mut copies = 1;
            while i + (copies + 1) * l <= lines.len() && keys[i..i + l] == keys[i + copies * l..i + (copies + 1) * l] {
                copies += 1;
            }
            if copies >= MIN_REPEATS && best.is_none_or(|(bl, bc)| copies * l > bl * bc) {
                best = Some((l, copies));
            }
        }
        match best {
            Some((l, copies)) => {
                for line in &lines[i..i + l] {
                    out.push_str(line);
                    out.push('\n');
                }
                let more = (copies - 1) * l;
                out.push_str(&format!("    ... the {} above came round {} more time{} ({} line{} hidden)\n", if l == 1 { "line".to_string() } else { format!("{l} lines") }, copies - 1, if copies == 2 { "" } else { "s" }, more, if more == 1 { "" } else { "s" }));
                hidden += more;
                i += copies * l;
            }
            None => {
                out.push_str(lines[i]);
                out.push('\n');
                i += 1;
            }
        }
    }
    Compacted { text: out, lines: lines.len(), hidden }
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

/// What went wrong in the game that just closed, gathered for the crash screen.
#[derive(Debug, Serialize, PartialEq)]
pub struct CrashInfo {
    /// The crash report or log this came from, as the Logs tab names it. Empty if there was nothing to read.
    pub source: String,
    pub findings: Vec<Finding>,
    /// Mods the crash report names, like "Sodium (sodium)".
    pub suspects: Vec<String>,
    /// The few lines that say what failed, in the order they appear.
    pub key_lines: Vec<String>,
    /// A plain text version for pasting into a help chat.
    pub report: String,
}

fn cut(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max { t.to_owned() } else { format!("{}...", t.chars().take(max).collect::<String>()) }
}

/// Builds the crash summary from a log's text. Kept apart from the file reading so it can be tested.
pub fn summarize(source: &str, text: &str) -> CrashInfo {
    let findings = explain(text);
    let suspects: Vec<String> = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("Suspected Mods:"))
        .map(|list| list.split("),").map(str::trim).filter(|m| !m.is_empty() && !m.eq_ignore_ascii_case("none")).map(|m| if m.contains('(') && !m.ends_with(')') { format!("{m})") } else { m.to_owned() }).collect())
        .unwrap_or_default();
    let mut key_lines: Vec<String> = vec![];
    for l in text.lines() {
        let t = l.trim();
        let hit = t.starts_with("Caused by:") || t.starts_with("Description:") || t.contains("/FATAL]") || t.contains("/ERROR]") && (t.contains("Exception") || t.contains("Error")) || t.starts_with("java.lang.") && t.contains("Error");
        if hit {
            let c = cut(t, 200);
            if !key_lines.contains(&c) {
                key_lines.push(c);
            }
        }
        if key_lines.len() >= 8 {
            break;
        }
    }
    let mut report = format!("Berger crash report\nFrom: {}\n", if source.is_empty() { "(no log found)" } else { source });
    for f in &findings {
        report.push_str(&format!("\n{}\n{}\n", f.title, f.detail));
    }
    if !key_lines.is_empty() {
        report.push_str("\nKey lines:\n");
        for l in &key_lines {
            report.push_str(&format!("  {l}\n"));
        }
    }
    CrashInfo { source: source.to_owned(), findings, suspects, key_lines, report }
}

/// Looks at the newest crash report (if one was written in the last 10 minutes), else the end of latest.log.
pub fn crash_info(pack: &Path) -> CrashInfo {
    let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let files = list(pack);
    let pick = files.iter().find(|f| f.kind == "crash" && now.saturating_sub(f.modified) < 600).or_else(|| files.iter().find(|f| f.name == "logs/latest.log"));
    match pick {
        Some(f) => match read(pack, &f.name) {
            Ok(text) => summarize(&f.name, &text),
            Err(_) => summarize("", ""),
        },
        None => summarize("", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_lines_fold_and_everything_else_is_kept_in_order() {
        let mut log = String::from("[10:00:00] [main/INFO]: Starting\n");
        for i in 0..5000 {
            log.push_str(&format!("[10:00:{:02}] [Render thread/WARN]: Failed to load texture\n", i % 60));
        }
        log.push_str("[10:01:40] [main/ERROR]: Ticking entity\njava.lang.NullPointerException\n\tat a.b(C.java:1)\n");
        let c = compact(&log);
        assert_eq!((c.lines, c.hidden), (5004, 4999));
        let lines: Vec<&str> = c.text.lines().collect();
        assert_eq!(lines.len(), 6, "{lines:?}");
        assert_eq!(lines[0], "[10:00:00] [main/INFO]: Starting");
        assert!(lines[1].ends_with("Failed to load texture") && lines[2].contains("came round 4999 more times (4999 lines hidden)"));
        assert_eq!(lines[3..], ["[10:01:40] [main/ERROR]: Ticking entity", "java.lang.NullPointerException", "\tat a.b(C.java:1)"]);
    }

    #[test]
    fn alternating_lines_fold_as_a_block_and_short_runs_are_left_alone() {
        let mut log = String::new();
        for i in 0..300 {
            log.push_str(&format!("[01:00:{:02}] A happened\n[01:00:{:02}] B happened\n", i % 60, i % 60));
        }
        log.push_str("same\nsame\nsame\nother\n");
        let c = compact(&log);
        assert_eq!(c.hidden, 598);
        assert!(c.text.contains("the 2 lines above came round 299 more times (598 lines hidden)"), "{}", c.text);
        assert!(c.text.ends_with("same\nsame\nsame\nother\n"), "three in a row is not worth folding");
        let plain = "a\nb\nc\nd\n";
        assert_eq!(compact(plain), Compacted { text: plain.into(), lines: 4, hidden: 0 });
        assert_eq!(compact("").hidden, 0);
    }

    #[test]
    fn different_text_is_never_folded_even_when_it_looks_alike() {
        let log: String = (0..50).map(|i| format!("[01:00:00] chunk {i} saved\n")).collect();
        assert_eq!(compact(&log).hidden, 0);
        // A stack trace repeating inside a bigger report is folded as a block, but only exact repeats.
        let trace = "\tat a.B(C.java:1)\n\tat a.B(C.java:2)\n".repeat(6);
        let c = compact(&trace);
        assert_eq!(c.hidden, 10);
        let odd = "x\nx\nx\ny\nx\nx\nx\n";
        assert_eq!(compact(odd).hidden, 0);
    }

    #[test]
    fn the_time_prefix_is_only_recognised_in_its_exact_shape() {
        assert_eq!(body("[12:34:56] [main/INFO]: hi"), "[main/INFO]: hi");
        assert_eq!(body("[1:34:56] hi"), "[1:34:56] hi");
        assert_eq!(body("[ab:cd:ef] hi"), "[ab:cd:ef] hi");
        assert_eq!(body("short"), "short");
        assert_eq!(body("[12:34:56]"), "[12:34:56]");
    }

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

    #[test]
    fn a_crash_is_boiled_down_to_the_few_lines_that_matter() {
        let log = "Description: Ticking entity\nSuspected Mods: Sodium (sodium), Create (create)\n[10:00:00] [main/ERROR]: Unhandled Exception in thread\nCaused by: java.lang.NullPointerException: x\nCaused by: java.lang.NullPointerException: x\n[10:00:01] [main/INFO]: fine";
        let c = summarize("crash-reports/crash-1.txt", log);
        assert_eq!(c.suspects, vec!["Sodium (sodium)".to_string(), "Create (create)".to_string()]);
        // The repeated line is listed once, and the harmless INFO line is left out.
        assert_eq!(c.key_lines.iter().filter(|l| l.starts_with("Caused by:")).count(), 1);
        assert!(!c.key_lines.iter().any(|l| l.contains("INFO")));
        assert!(c.report.contains("crash-reports/crash-1.txt") && c.report.contains("Key lines:"));
        // Nothing to read still gives a calm, empty summary.
        let e = summarize("", "");
        assert!(e.findings.is_empty() && e.suspects.is_empty() && e.report.contains("(no log found)"));
    }

    #[test]
    fn a_stale_crash_report_is_not_blamed_for_a_new_exit() {
        let d = std::env::temp_dir().join(format!("berger-crash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("logs")).unwrap();
        fs::write(d.join("logs/latest.log"), "OutOfMemoryError").unwrap();
        let c = crash_info(&d);
        assert_eq!(c.source, "logs/latest.log");
        assert_eq!(c.findings[0].title, "Ran out of memory");
        assert_eq!(crash_info(&d.join("nothing")).source, "");
        let _ = fs::remove_dir_all(&d);
    }
}
