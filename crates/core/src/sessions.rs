//! A log of every time the game was played: which pack, when it started and how long it ran.
//! The Timeline and the per-pack charts are drawn from this. It only holds times, nothing about what was played.
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::Mutex};

const FILE: &str = "sessions.json";
/// Keep the newest this many, so the file stays small for years.
const KEEP: usize = 5000;
/// A launch that ended almost at once (a crash on start, a closed window) is not play time.
const MIN_SECS: u64 = 5;

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub pack: String,
    /// The pack's name when it was played, in case the pack is later renamed or deleted.
    pub name: String,
    /// Seconds since 1970, UTC. The screen turns this into the person's own day and hour.
    pub start: u64,
    pub secs: u64,
}

pub fn load(root: &Path) -> Vec<Session> {
    fs::read(root.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Adds one session. A log that cannot be read starts over rather than blocking the game from closing cleanly.
pub fn append(root: &Path, s: Session) {
    if s.secs < MIN_SECS {
        return;
    }
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = load(root);
    all.push(s);
    if all.len() > KEEP {
        all.drain(..all.len() - KEEP);
    }
    if let Ok(b) = serde_json::to_vec(&all) {
        let tmp = root.join("sessions.json.tmp");
        if fs::write(&tmp, b).is_ok() {
            let _ = fs::rename(&tmp, root.join(FILE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(pack: &str, start: u64, secs: u64) -> Session {
        Session { pack: pack.into(), name: pack.to_uppercase(), start, secs }
    }

    #[test]
    fn sessions_are_kept_in_order_and_blips_are_ignored() {
        let d = std::env::temp_dir().join(format!("berger-sess-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        assert!(load(&d).is_empty());
        append(&d, s("a", 100, 3600));
        append(&d, s("b", 200, 2));
        append(&d, s("a", 5000, 60));
        let all = load(&d);
        assert_eq!(all.iter().map(|x| (x.pack.as_str(), x.start)).collect::<Vec<_>>(), vec![("a", 100), ("a", 5000)]);
        // A damaged file is treated as empty, and the next session starts a fresh log.
        fs::write(d.join(FILE), b"{oops").unwrap();
        assert!(load(&d).is_empty());
        append(&d, s("c", 9, 99));
        assert_eq!(load(&d).len(), 1);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_log_never_grows_past_its_cap() {
        let d = std::env::temp_dir().join(format!("berger-sess-cap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let big: Vec<Session> = (0..KEEP as u64).map(|i| s("a", i, 60)).collect();
        fs::write(d.join(FILE), serde_json::to_vec(&big).unwrap()).unwrap();
        append(&d, s("a", 99999, 60));
        let all = load(&d);
        assert_eq!(all.len(), KEEP);
        assert_eq!(all.last().unwrap().start, 99999);
        assert_eq!(all[0].start, 1);
        let _ = fs::remove_dir_all(&d);
    }
}
