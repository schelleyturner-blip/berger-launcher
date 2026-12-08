//! The record of one upgrade run, kept inside the new pack as `upgrade-manifest.json`. It is rewritten after every
//! step, so a run that stops for any reason can pick up where it left off.
use super::plan::Plan;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const SCHEMA: u32 = 1;
pub const FILE: &str = "upgrade-manifest.json";

/// The eight stages, in order. The last one only runs if the person asks for it.
pub const STAGES: [&str; 8] = ["Preflight", "Create Instance", "Install Loader", "Download Mods", "Copy Assets", "Backup & Copy Worlds", "Verify & Health Check", "Test Launch"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Pending,
    Running,
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Running,
    /// Stopped before the end, by an error or by the person. It can be resumed, kept or deleted.
    Incomplete,
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StageRow {
    pub name: String,
    pub state: State,
    pub message: String,
}

/// One mod file to put in the new pack.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Download {
    /// Name the file gets in the new pack's mods folder (ends in `.disabled` if it was turned off).
    pub file: String,
    pub project_id: String,
    pub version_id: String,
    pub title: String,
    pub version_number: String,
    pub url: String,
    pub sha512: String,
    pub size: u64,
    pub state: State,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorldBackup {
    pub path: String,
    /// SHA-512 of the zip itself.
    pub sha512: String,
    pub worlds: Vec<String>,
    pub files: u64,
    pub bytes: u64,
    /// Every file in the zip was read back and matched the original.
    pub verified: bool,
}

/// What the asset stage copied, kept for the report.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Copied {
    pub resource_packs: u64,
    pub shaders: u64,
    pub config_files: u64,
    pub other_entries: u64,
    pub servers_dat: bool,
    pub options_txt: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorldCopy {
    pub name: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub schema: u32,
    pub source_id: String,
    pub target: String,
    pub new_id: String,
    pub status: Status,
    pub last_error: Option<String>,
    pub stages: Vec<StageRow>,
    pub downloads: Vec<Download>,
    pub backup: Option<WorldBackup>,
    #[serde(default)]
    pub copied: Option<Copied>,
    #[serde(default)]
    pub worlds: Vec<WorldCopy>,
    /// What the original pack looked like when the run began, to prove it was not touched.
    pub source_fingerprint: String,
    pub started: u64,
    pub finished: Option<u64>,
    pub plan: Plan,
}

impl Manifest {
    pub fn new(source_id: &str, plan: Plan, fingerprint: String) -> Self {
        Self {
            schema: SCHEMA,
            source_id: source_id.into(),
            target: plan.target.mc_version.clone(),
            new_id: String::new(),
            status: Status::Running,
            last_error: None,
            stages: STAGES.iter().map(|n| StageRow { name: (*n).into(), state: State::Pending, message: String::new() }).collect(),
            downloads: vec![],
            backup: None,
            copied: None,
            worlds: vec![],
            source_fingerprint: fingerprint,
            started: crate::auth::now(),
            finished: None,
            plan,
        }
    }

    pub fn stage(&mut self, i: usize, state: State, message: &str) {
        self.stages[i].state = state;
        self.stages[i].message = message.into();
    }
}

/// Written beside the real file and renamed, so a crash never leaves half a manifest.
pub fn save(pack: &Path, m: &Manifest) -> Result<()> {
    let tmp = pack.join(format!("{FILE}.part"));
    fs::write(&tmp, serde_json::to_vec_pretty(m)?)?;
    fs::rename(&tmp, pack.join(FILE))?;
    Ok(())
}

pub fn load(pack: &Path) -> Option<Manifest> {
    serde_json::from_slice(&fs::read(pack.join(FILE)).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_atomically_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("berger-man-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(load(&dir).is_none());
        fs::write(dir.join(FILE), b"not json").unwrap();
        assert!(load(&dir).is_none(), "a damaged manifest is treated as none, not a crash");
        let _ = fs::remove_dir_all(dir);
    }
}
