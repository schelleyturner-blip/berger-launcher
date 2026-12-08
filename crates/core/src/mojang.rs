use crate::Result;
use serde::{Deserialize, Serialize};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Version {
    pub id: String,
    /// "release", "snapshot", "old_beta" or "old_alpha"
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
}

#[derive(Debug, Deserialize)]
pub struct Manifest {
    latest: Latest,
    versions: Vec<Version>,
}

#[derive(Debug, Deserialize)]
struct Latest {
    release: String,
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn latest_release(&self) -> &str {
        &self.latest.release
    }

    pub fn find(&self, id: &str) -> Option<&Version> {
        self.versions.iter().find(|v| v.id == id)
    }

    /// Releases, plus snapshots and pre-releases when asked. Newest first.
    pub fn list(&self, snapshots: bool) -> Vec<&Version> {
        self.versions.iter().filter(|v| v.kind == "release" || (snapshots && v.kind == "snapshot")).collect()
    }

    /// Releases only, newest first (the manifest is already in that order).
    pub fn releases(&self) -> Vec<&Version> {
        self.versions.iter().filter(|v| v.kind == "release").collect()
    }
}

pub struct Mojang {
    http: reqwest::Client,
}

impl Mojang {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn manifest(&self) -> Result<Manifest> {
        let body = self.http.get(MANIFEST_URL).send().await?.error_for_status()?.text().await?;
        Manifest::parse(&body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "latest": {"release": "1.21.4", "snapshot": "25w02a"},
        "versions": [
            {"id": "25w02a", "type": "snapshot", "url": "u1", "releaseTime": "2025-01-08T00:00:00+00:00"},
            {"id": "1.21.4", "type": "release", "url": "u2", "releaseTime": "2024-12-03T00:00:00+00:00"},
            {"id": "1.21.1", "type": "release", "url": "u3", "releaseTime": "2024-08-08T00:00:00+00:00"}
        ]
    }"#;

    #[test]
    fn parses_and_filters_releases() {
        let m = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(m.latest_release(), "1.21.4");
        let ids: Vec<_> = m.releases().iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, ["1.21.4", "1.21.1"]);
    }

    #[test]
    fn snapshots_only_when_asked() {
        let m = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(m.list(false).len(), 2);
        assert_eq!(m.list(true)[0].id, "25w02a");
    }

    #[test]
    fn rejects_garbage() {
        assert!(Manifest::parse("not json").is_err());
    }

    #[tokio::test]
    #[ignore = "needs internet"]
    async fn live_manifest() {
        let m = Mojang::new(reqwest::Client::new()).manifest().await.unwrap();
        assert!(!m.releases().is_empty());
    }
}
