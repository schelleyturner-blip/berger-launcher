//! Frame Cost per mod, in two honest tiers.
//!
//! Tier 1 (`tick`): reads a profile the person made with Spark and shows how the sampled time splits between mods.
//! That is tick time, not frame rate, and nothing here ever calls it fps.
//! Tier 2 (`bench`): runs Berger Probe in a throwaway copy of the pack and measures real frame times.
//!
//! Nothing here sends anything anywhere. The one network call is fetching a Spark link the person pasted.
pub mod bench;
pub mod owners;
pub mod spark;
pub mod tick;

#[cfg(test)]
mod tests;
