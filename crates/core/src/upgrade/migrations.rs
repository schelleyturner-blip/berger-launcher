//! "This mod became that mod" pairs, from the seed in `assets/upgrade/migrations.toml` and the pairs you confirmed
//! (`upgrade-learned.toml` in Berger's data folder). Nothing here is applied silently: each use is a Replaced row with its reason.
use super::tables::mc_cmp;
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, path::Path};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Migration {
    /// Slug of the old project on Modrinth.
    pub from: String,
    /// "merged": dropped when `into` is in the pack. "renamed": `into` is used in its place.
    pub kind: String,
    /// Slug of the project that took over.
    pub into: String,
    /// Only applies when the target Minecraft version is at least this.
    #[serde(default)]
    pub min_mc: Option<String>,
    pub reason: String,
}

#[derive(Deserialize, Serialize, Default)]
struct File {
    #[serde(default)]
    migration: Vec<Migration>,
}

const SEED: &str = include_str!("../../assets/upgrade/migrations.toml");

pub fn parse(text: &str) -> Vec<Migration> {
    toml::from_str::<File>(text).map(|f| f.migration).unwrap_or_default()
}

/// The seed plus anything learned. A learned pair for the same `from` replaces the seed's.
pub fn load(learned: &Path) -> Vec<Migration> {
    let mut all = parse(SEED);
    for m in std::fs::read_to_string(learned).map(|t| parse(&t)).unwrap_or_default() {
        all.retain(|a| a.from != m.from);
        all.push(m);
    }
    all
}

/// The pair for this project, if it applies to this target.
pub fn find<'a>(all: &'a [Migration], slug: &str, target: &str) -> Option<&'a Migration> {
    all.iter().find(|m| m.from == slug && m.min_mc.as_deref().is_none_or(|min| mc_cmp(target, min).is_some_and(|o| o != Ordering::Less)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seed_loads_and_only_applies_from_its_minimum_version() {
        let all = load(Path::new("/nonexistent/learned.toml"));
        let m = find(&all, "indium", "1.21.4").unwrap();
        assert_eq!((m.kind.as_str(), m.into.as_str()), ("merged", "sodium"));
        assert!(m.reason.contains("0.6.0"));
        assert!(find(&all, "indium", "1.20.1").is_none());
        assert!(find(&all, "indium", "26.1").is_some());
        assert!(find(&all, "sodium", "1.21.4").is_none());
    }

    #[test]
    fn learned_pairs_are_added_and_override_the_seed() {
        let dir = std::env::temp_dir().join(format!("berger-mig2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("learned.toml");
        std::fs::write(&f, "[[migration]]\nfrom = \"oldmod\"\nkind = \"renamed\"\ninto = \"newmod\"\nreason = \"You said so.\"\n\n[[migration]]\nfrom = \"indium\"\nkind = \"renamed\"\ninto = \"other\"\nreason = \"Mine.\"\n").unwrap();
        let all = load(&f);
        assert_eq!(find(&all, "oldmod", "1.21").unwrap().into, "newmod");
        assert_eq!(find(&all, "indium", "1.21").unwrap().into, "other");
        std::fs::write(&f, "this is not toml [[").unwrap();
        assert_eq!(load(&f).len(), 1); // a broken learned file never breaks the preview
        let _ = std::fs::remove_dir_all(dir);
    }
}
