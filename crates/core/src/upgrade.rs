//! Upgrade Center: preview what a pack would become on a newer Minecraft version, without touching anything.
//!
//! `preview` builds a [`plan::Plan`]. `export` writes it to disk (outside the pack). Phase 3 runs the plan.
pub mod assets;
pub mod export;
pub mod fsx;
pub mod manifest;
pub mod migrations;
pub mod mods;
pub mod nbt;
pub mod plan;
pub mod preview;
pub mod run;
pub mod servers;
pub mod tables;

pub use plan::Plan;

#[cfg(test)]
mod tests;
