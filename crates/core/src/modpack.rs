//! Which Modrinth modpack a pack came from, and whether a newer version of it is out.
//! The link is kept in its own small file in the pack's folder, so older packs and packs not made from a modpack are unaffected.
use crate::modrinth::Version;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const FILE: &str = "modpack.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Link {
    pub project_id: String,
    pub version_id: String,
    pub version_number: String,
    pub title: String,
}

pub fn load(dir: &Path) -> Option<Link> {
    fs::read(dir.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

pub fn save(dir: &Path, link: &Link) -> crate::Result<()> {
    fs::write(dir.join(FILE), serde_json::to_vec_pretty(link)?)?;
    Ok(())
}

/// The version a modpack should be updated to: the newest full release, or the newest of any kind when there is no release.
/// `versions` is newest first, the way Modrinth lists them.
pub fn newest(versions: &[Version]) -> Option<&Version> {
    versions.iter().find(|v| v.version_type == "release").or_else(|| versions.first())
}

/// The newer version to offer, if there is one. It must have been published after the one the pack is on,
/// so a pack on a beta is not told to "update" to an older release.
pub fn newer<'a>(versions: &'a [Version], current_id: &str) -> Option<&'a Version> {
    let cand = newest(versions)?;
    if cand.id == current_id {
        return None;
    }
    match versions.iter().find(|v| v.id == current_id) {
        Some(cur) if cand.date_published <= cur.date_published => None,
        _ => Some(cand),
    }
}

/// What the pack page shows.
#[derive(Debug, Serialize, PartialEq)]
pub struct Update {
    pub title: String,
    pub project_id: String,
    pub current: String,
    pub latest: String,
    pub version_id: String,
    pub changelog: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(id: &str, num: &str, kind: &str, date: &str) -> Version {
        Version { id: id.into(), version_number: num.into(), version_type: kind.into(), date_published: date.into(), ..Default::default() }
    }

    #[test]
    fn a_newer_release_is_offered_and_an_older_or_same_one_is_not() {
        let all = vec![v("c", "3.0-beta", "beta", "2026-03"), v("b", "2.1", "release", "2026-02"), v("a", "2.0", "release", "2026-01")];
        // On 2.0: the newest release is 2.1, not the beta.
        assert_eq!(newer(&all, "a").unwrap().id, "b");
        // On 2.1: it is already the newest release.
        assert!(newer(&all, "b").is_none());
        // On the beta: the newest release is older than what is installed, so nothing is offered.
        assert!(newer(&all, "c").is_none());
        // A version Modrinth no longer lists still gets pointed at the newest release.
        assert_eq!(newer(&all, "gone").unwrap().id, "b");
        assert!(newer(&[], "a").is_none());
        // With no release at all, the newest of any kind is used.
        let betas = vec![v("y", "2", "beta", "2026-02"), v("x", "1", "beta", "2026-01")];
        assert_eq!(newer(&betas, "x").unwrap().id, "y");
    }

    #[test]
    fn the_link_is_kept_and_a_missing_file_means_no_modpack() {
        let d = std::env::temp_dir().join(format!("berger-mp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        assert!(load(&d).is_none());
        let l = Link { project_id: "p".into(), version_id: "v".into(), version_number: "1.0".into(), title: "T".into() };
        save(&d, &l).unwrap();
        assert_eq!(load(&d), Some(l));
        fs::write(d.join(FILE), b"not json").unwrap();
        assert!(load(&d).is_none());
        let _ = fs::remove_dir_all(&d);
    }
}
