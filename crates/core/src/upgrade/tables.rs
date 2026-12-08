//! What Berger knows about each Minecraft release, from `assets/upgrade/versions.toml`.
use serde::Deserialize;
use std::{cmp::Ordering, sync::OnceLock};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Release {
    pub id: String,
    pub data_version: u32,
    pub protocol: u32,
    pub resource_format: u32,
}

#[derive(Deserialize)]
struct File {
    release: Vec<Release>,
}

static TABLE: OnceLock<Vec<Release>> = OnceLock::new();

pub fn releases() -> &'static [Release] {
    TABLE.get_or_init(|| toml::from_str::<File>(include_str!("../../assets/upgrade/versions.toml")).map(|f| f.release).unwrap_or_default())
}

pub fn release(id: &str) -> Option<&'static Release> {
    releases().iter().find(|r| r.id == id)
}

/// Compare dotted release numbers like "1.21.1" and "26.1". None for anything with a letter in it (snapshots).
pub fn mc_cmp(a: &str, b: &str) -> Option<Ordering> {
    let parse = |v: &str| v.split('.').map(|p| p.parse::<u32>().ok()).collect::<Option<Vec<u32>>>();
    let (mut a, mut b) = (parse(a)?, parse(b)?);
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    Some(a.cmp(&b))
}

/// The first thing in a server's version text that looks like a Minecraft version: "Paper 1.21.4" gives "1.21.4".
pub fn version_token(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|t| t.trim_matches('.'))
        .find(|t| t.contains('.') && t.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_loads_and_knows_the_releases_that_matter() {
        assert!(releases().len() >= 30);
        let r = release("1.21.4").unwrap();
        assert_eq!((r.data_version, r.protocol, r.resource_format), (4189, 769, 46));
        assert_eq!(release("1.18").unwrap().data_version, 2860);
        assert!(release("99.9").is_none());
    }

    #[test]
    fn compares_versions_numerically() {
        assert_eq!(mc_cmp("1.21.1", "1.21"), Some(Ordering::Greater));
        assert_eq!(mc_cmp("1.9", "1.21"), Some(Ordering::Less));
        assert_eq!(mc_cmp("26.1", "1.21.11"), Some(Ordering::Greater));
        assert_eq!(mc_cmp("1.21", "1.21.0"), Some(Ordering::Equal));
        assert_eq!(mc_cmp("24w14a", "1.21"), None);
    }

    #[test]
    fn finds_the_version_in_a_server_banner() {
        assert_eq!(version_token("Paper 1.21.4").as_deref(), Some("1.21.4"));
        assert_eq!(version_token("1.20.4").as_deref(), Some("1.20.4"));
        assert_eq!(version_token("Velocity 1.7.2-1.21.4").as_deref(), Some("1.7.2"));
        assert_eq!(version_token("Spigot"), None);
    }
}
