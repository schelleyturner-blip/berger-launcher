//! `audit.db`: registry answers (30 day TTL, kept by the caller) and scan results, both keyed by SHA-512.
//! A broken or unwritable cache never stops an audit: every call quietly does nothing.
use super::{registry::Registry, scan};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub(crate) struct Cache(Connection);

impl Cache {
    pub fn open(path: &Path) -> Option<Cache> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok()?;
        }
        let c = Connection::open(path).ok()?;
        c.busy_timeout(std::time::Duration::from_secs(5)).ok()?;
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS registry (sha512 TEXT PRIMARY KEY, fetched INTEGER NOT NULL, data TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS scans (sha512 TEXT PRIMARY KEY, scanner INTEGER NOT NULL, data TEXT NOT NULL);",
        )
        .ok()?;
        Some(Cache(c))
    }

    /// The saved answer and when it was fetched. The inner None means "looked, and nothing matches".
    pub fn registry(&self, sha512: &str) -> Option<(Option<Registry>, u64)> {
        let (at, data): (i64, String) = self.0.query_row("SELECT fetched, data FROM registry WHERE sha512 = ?1", [sha512], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()??;
        Some((serde_json::from_str(&data).ok()?, at.max(0) as u64))
    }

    pub fn put_registry(&self, sha512: &str, r: Option<&Registry>, at: u64) {
        let Ok(data) = serde_json::to_string(&r) else { return };
        let _ = self.0.execute("INSERT OR REPLACE INTO registry (sha512, fetched, data) VALUES (?1, ?2, ?3)", params![sha512, at as i64, data]);
    }

    /// A saved scan, only if the current rules made it.
    pub fn scan(&self, sha512: &str) -> Option<scan::Scan> {
        let data: String = self.0.query_row("SELECT data FROM scans WHERE sha512 = ?1 AND scanner = ?2", params![sha512, scan::SCANNER], |r| r.get(0)).optional().ok()??;
        serde_json::from_str(&data).ok()
    }

    pub fn put_scan(&self, sha512: &str, s: &scan::Scan) {
        let Ok(data) = serde_json::to_string(s) else { return };
        let _ = self.0.execute("INSERT OR REPLACE INTO scans (sha512, scanner, data) VALUES (?1, ?2, ?3)", params![sha512, scan::SCANNER, data]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("berger-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn registry_answers_round_trip_including_no_match() {
        let dir = tmp("reg");
        let c = Cache::open(&dir.join("audit.db")).unwrap();
        assert!(c.registry("aa").is_none());
        let r = Registry { source: "modrinth".into(), project_id: "P".into(), project: Some("Sodium".into()), version: Some("0.5".into()), matched_by: "sha512".into() };
        c.put_registry("aa", Some(&r), 1000);
        c.put_registry("bb", None, 2000);
        assert_eq!(c.registry("aa"), Some((Some(r), 1000)));
        assert_eq!(c.registry("bb"), Some((None, 2000)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scans_from_older_rules_are_ignored() {
        let dir = tmp("scan");
        let c = Cache::open(&dir.join("audit.db")).unwrap();
        let s = scan::Scan { classes: 3, obfuscation: "none".into(), ..Default::default() };
        c.put_scan("aa", &s);
        assert_eq!(c.scan("aa"), Some(s));
        c.0.execute("UPDATE scans SET scanner = scanner + 1", []).unwrap();
        assert!(c.scan("aa").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_unusable_location_gives_no_cache_instead_of_an_error() {
        let dir = tmp("bad");
        std::fs::create_dir_all(&dir).unwrap();
        let blocker = dir.join("file");
        std::fs::write(&blocker, b"x").unwrap();
        assert!(Cache::open(&blocker.join("sub").join("audit.db")).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
