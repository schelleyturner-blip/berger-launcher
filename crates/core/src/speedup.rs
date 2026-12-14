//! "Make it faster": what would help one pack run better, worked out without changing anything.
//! Memory comes from how many mods the pack has and how much RAM this computer has. Performance mods come from a short
//! list Berger trusts, filtered to the ones that exist for the pack's Minecraft version and loader.
use serde::Serialize;

/// One performance mod Berger knows about.
pub struct Candidate {
    pub slug: &'static str,
    pub why: &'static str,
    /// Mods in the same family do the same job and break each other, so only one of a family goes in.
    pub family: &'static [&'static str],
}

const RENDER: &[&str] = &["sodium", "embeddium", "rubidium", "xenon"];

pub fn catalog(loader: &str) -> Vec<Candidate> {
    let c = |slug, why, family| Candidate { slug, why, family };
    match loader {
        "fabric" | "quilt" => vec![
            c("sodium", "Draws the world much faster. The biggest FPS gain.", RENDER),
            c("lithium", "Makes game logic faster, so less lag in big worlds.", &["lithium"]),
            c("ferrite-core", "Uses less memory.", &["ferritecore", "ferrite"]),
            c("modernfix", "Faster loading and less memory.", &["modernfix"]),
            c("immediatelyfast", "Faster menus, text and the hotbar.", &["immediatelyfast"]),
            c("entityculling", "Skips drawing mobs you cannot see.", &["entity culling", "entityculling"]),
        ],
        "neoforge" => vec![
            c("embeddium", "Draws the world much faster. The biggest FPS gain.", RENDER),
            c("ferrite-core", "Uses less memory.", &["ferritecore", "ferrite"]),
            c("modernfix", "Faster loading and less memory.", &["modernfix"]),
            c("entityculling", "Skips drawing mobs you cannot see.", &["entity culling", "entityculling"]),
            c("immediatelyfast", "Faster menus, text and the hotbar.", &["immediatelyfast"]),
        ],
        "forge" => vec![
            c("embeddium", "Draws the world much faster. The biggest FPS gain.", RENDER),
            c("ferrite-core", "Uses less memory.", &["ferritecore", "ferrite"]),
            c("modernfix", "Faster loading and less memory.", &["modernfix"]),
            c("entityculling", "Skips drawing mobs you cannot see.", &["entity culling", "entityculling"]),
        ],
        _ => vec![],
    }
}

/// "add" can be installed. "have" is already in. "conflict" would clash with a mod of the same job already in.
/// "none" has no version for this pack.
pub fn state_of(c: &Candidate, already: bool, installed_titles: &[String], exists_for_pack: bool) -> &'static str {
    if already {
        return "have";
    }
    if installed_titles.iter().any(|t| c.family.iter().any(|f| t.contains(f))) {
        return "have_other";
    }
    if !exists_for_pack {
        return "none";
    }
    "add"
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Item {
    pub slug: String,
    pub title: String,
    pub why: String,
    pub icon: Option<String>,
    pub state: &'static str,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Ram {
    pub current_mb: u32,
    pub suggested_mb: u32,
    pub total_mb: u64,
    pub mod_count: usize,
    /// "raise", "lower" or "ok"
    pub verdict: &'static str,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Flags {
    pub current: String,
    pub suggested: &'static str,
    pub change: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Plan {
    pub ram: Ram,
    pub flags: Flags,
    pub mods: Vec<Item>,
}

/// Raise when the pack has less than it needs. Lower only when it has far more, because too much memory makes the
/// game pause for longer each time Java tidies up.
pub fn verdict(current_mb: u32, suggested_mb: u32) -> &'static str {
    if current_mb < suggested_mb {
        "raise"
    } else if current_mb > suggested_mb + 2048 {
        "lower"
    } else {
        "ok"
    }
}

pub fn plan(mod_count: usize, total_mb: u64, current_mb: u32, preset: &str, mods: Vec<Item>) -> Plan {
    let suggested_mb = crate::settings::recommended_memory_mb(mod_count, total_mb);
    Plan {
        ram: Ram { current_mb, suggested_mb, total_mb, mod_count, verdict: verdict(current_mb, suggested_mb) },
        flags: Flags { current: preset.to_owned(), suggested: "optimized", change: preset != "optimized" && preset != "custom" },
        mods,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_is_raised_when_short_and_lowered_only_when_far_too_much() {
        assert_eq!(verdict(2048, 6144), "raise");
        assert_eq!(verdict(6144, 6144), "ok");
        assert_eq!(verdict(8000, 6144), "ok");
        assert_eq!(verdict(12288, 6144), "lower");
    }

    #[test]
    fn a_plan_never_suggests_more_than_half_the_computers_ram() {
        let p = plan(300, 8192, 2048, "default", vec![]);
        assert_eq!(p.ram.suggested_mb, 4096);
        assert_eq!(p.ram.verdict, "raise");
        assert!(p.flags.change);
        // Someone with their own flags is left alone.
        assert!(!plan(10, 16384, 4096, "custom", vec![]).flags.change);
        assert!(!plan(10, 16384, 4096, "optimized", vec![]).flags.change);
    }

    #[test]
    fn mods_that_do_the_same_job_are_not_installed_twice() {
        let cat = catalog("fabric");
        let sodium = &cat[0];
        let titles = vec!["embeddium".to_string()];
        assert_eq!(state_of(sodium, false, &titles, true), "have_other");
        assert_eq!(state_of(sodium, true, &titles, true), "have");
        assert_eq!(state_of(sodium, false, &[], false), "none");
        assert_eq!(state_of(sodium, false, &[], true), "add");
        // Plain vanilla has nothing to add.
        assert!(catalog("vanilla").is_empty());
        // No loader offers two of the same family.
        for l in ["fabric", "quilt", "forge", "neoforge"] {
            let c = catalog(l);
            assert_eq!(c.iter().filter(|x| x.family == RENDER).count(), 1);
        }
    }
}
