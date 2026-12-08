//! The shape of an upgrade plan. The preview builds one; Phase 3 will run it. Every item gets a verdict and a reason.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Schema of upgrade-plan.json. Bump it when a field changes meaning.
pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModVerdict {
    /// A release build exists for the target.
    Ready,
    /// Only a beta or alpha exists, and you did not ask for one.
    Beta,
    /// A different project takes over (from the migration table, or one you picked).
    Replaced,
    /// Not in the pack now, but something in it needs it.
    Added,
    /// Bundled inside another mod's jar, so it moves with that mod.
    Unchanged,
    /// Nothing usable for the target. The reason says why.
    NoTarget,
}

/// For resource packs, shaders, worlds, servers and settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Ready,
    Caution,
    Problem,
    /// Not looked at (a server that did not answer, or pinging is off).
    Unchecked,
}

/// A build to download later. Nothing is downloaded by the preview.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Build {
    pub version_id: String,
    pub version_number: String,
    pub version_type: String,
    pub file_name: String,
    pub url: String,
    pub sha512: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Alternative {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub downloads: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModRow {
    /// File name in the source pack. Empty for added mods.
    pub file: String,
    pub enabled: bool,
    pub title: String,
    pub project_id: Option<String>,
    pub slug: Option<String>,
    pub verdict: ModVerdict,
    pub reason: String,
    /// Version in the source pack, when Modrinth knows the file.
    pub from: Option<String>,
    pub to: Option<Build>,
    /// Set when a required dependency has no usable build.
    pub blocked_by: Option<String>,
    /// For added mods: the files that need them.
    pub needed_by: Vec<String>,
    /// For bundled mods: the jar they travel inside.
    pub nested_in: Option<String>,
    pub alternatives: Vec<Alternative>,
    /// Extra facts, such as a pinned dependency or an incompatibility. Information only.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Action {
    /// "add_mod"
    pub kind: String,
    pub label: String,
    /// What to add: a project slug.
    pub target: String,
}

/// A resource pack, shader pack, world or settings entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssetRow {
    pub name: String,
    pub size: u64,
    pub level: Level,
    pub reason: String,
    pub details: Vec<String>,
    pub action: Option<Action>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ServerRow {
    pub name: String,
    pub address: String,
    pub level: Level,
    /// What the server said it runs.
    pub reports: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackRef {
    pub id: String,
    pub name: String,
    pub loader: String,
    pub mc_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TargetRef {
    pub mc_version: String,
    /// Always the same as the source pack's loader.
    pub loader: String,
    /// The new pack is called this. The source pack is never touched.
    pub new_name: String,
    pub data_version: Option<u32>,
    pub resource_format: Option<u32>,
    /// None when the loader has no build for the target.
    pub loader_build: Option<String>,
    pub loader_ok: bool,
}

/// What the person chose in the preview. Running the preview again with the same options gives the same plan.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Options {
    /// Project slugs or ids to add, such as "iris".
    pub add: Vec<String>,
    /// Files whose beta build is acceptable.
    pub allow_beta: Vec<String>,
    /// File name to the project id that should replace it.
    pub pick: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Summary {
    /// Mods in the source pack, not counting ones bundled inside another jar.
    pub mods: usize,
    pub ready: usize,
    pub replaced: usize,
    pub beta: usize,
    pub no_target: usize,
    /// Mods added because something needs them, or because you asked.
    pub added: usize,
    /// Jars found inside other mods' jars. They move with their host.
    pub bundled: usize,
    pub caution: usize,
    pub problem: usize,
    pub affected_servers: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub schema: u32,
    pub generated_at: u64,
    pub source: PackRef,
    pub target: TargetRef,
    pub options: Options,
    pub mods: Vec<ModRow>,
    pub resource_packs: Vec<AssetRow>,
    pub shaders: Vec<AssetRow>,
    pub worlds: Vec<AssetRow>,
    pub servers: Vec<ServerRow>,
    pub settings: Vec<AssetRow>,
    pub summary: Summary,
    /// 0 to 100: mods that will work on the target out of the mods in the pack.
    pub readiness: u32,
    pub notes: Vec<String>,
}

/// Counts and the readiness score: the share of the pack's mods that will work on the target (ready or replaced).
pub fn summarize(mods: &[ModRow], others: [&[AssetRow]; 4], servers: &[ServerRow]) -> (Summary, u32) {
    let mut s = Summary::default();
    for m in mods {
        if m.nested_in.is_some() {
            s.bundled += 1;
            continue;
        }
        match m.verdict {
            ModVerdict::Added => s.added += 1,
            ModVerdict::Ready => s.ready += 1,
            ModVerdict::Replaced => s.replaced += 1,
            ModVerdict::Beta => s.beta += 1,
            ModVerdict::NoTarget => s.no_target += 1,
            ModVerdict::Unchanged => {}
        }
        if m.verdict != ModVerdict::Added {
            s.mods += 1;
        }
    }
    for r in others.iter().flat_map(|l| l.iter()) {
        match r.level {
            Level::Caution => s.caution += 1,
            Level::Problem => s.problem += 1,
            _ => {}
        }
    }
    s.affected_servers = servers.iter().filter(|r| r.level == Level::Caution).count();
    let readiness = if s.mods == 0 { 100 } else { (((s.ready + s.replaced) as f64 / s.mods as f64) * 100.0).round() as u32 };
    (s, readiness)
}
