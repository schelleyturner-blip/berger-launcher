use crate::Result;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::HashMap;

const API: &str = "https://api.modrinth.com/v2";

/// One search result, trimmed to what the UI shows.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Hit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    #[serde(default)]
    pub categories: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    hits: Vec<Hit>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct File {
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub hashes: HashMap<String, String>,
}

/// One downloadable version of a project.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub version_number: String,
    /// "release", "beta" or "alpha"
    pub version_type: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub files: Vec<File>,
}

impl Version {
    pub fn primary_file(&self) -> Option<&File> {
        self.files.iter().find(|f| f.primary).or_else(|| self.files.first())
    }
}

/// SHA-1 of a file's bytes, which is how Modrinth identifies a jar.
pub fn sha1_hex(bytes: &[u8]) -> String {
    Sha1::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Modrinth {
    http: reqwest::Client,
}

impl Modrinth {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    /// Search mods. `loader` and `mc_version` are optional filters.
    pub async fn search(
        &self,
        query: &str,
        project_type: &str,
        loader: Option<&str>,
        mc_version: Option<&str>,
    ) -> Result<Vec<Hit>> {
        let mut facets = vec![vec![format!("project_type:{project_type}")]];
        if let Some(l) = loader {
            facets.push(vec![format!("categories:{l}")]);
        }
        if let Some(v) = mc_version {
            facets.push(vec![format!("versions:{v}")]);
        }
        let res: SearchResponse = self
            .http
            .get(format!("{API}/search"))
            .query(&[("query", query), ("limit", "20"), ("facets", &serde_json::to_string(&facets)?)])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(res.hits)
    }

    /// For each jar hash, the newest version that fits the target loader and
    /// Minecraft version. A hash missing from the answer means nothing fits.
    pub async fn latest_for_hashes(
        &self,
        hashes: &[String],
        loader: &str,
        mc_version: &str,
    ) -> Result<HashMap<String, Version>> {
        let body = serde_json::json!({
            "hashes": hashes,
            "algorithm": "sha1",
            "loaders": [loader],
            "game_versions": [mc_version],
        });
        Ok(self
            .http
            .post(format!("{API}/version_files/update"))
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }

    /// Which project each jar belongs to, from its hash.
    pub async fn versions_from_hashes(&self, hashes: &[String]) -> Result<HashMap<String, Version>> {
        let body = serde_json::json!({ "hashes": hashes, "algorithm": "sha1" });
        Ok(self
            .http
            .post(format!("{API}/version_files"))
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_known_value() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn parses_version_and_picks_primary_file() {
        let json = r#"{
            "id": "v1", "project_id": "p1", "version_number": "1.0.0",
            "version_type": "release", "game_versions": ["1.21.4"], "loaders": ["fabric"],
            "files": [
                {"url": "a", "filename": "a-sources.jar", "primary": false, "hashes": {"sha1": "x"}},
                {"url": "b", "filename": "a.jar", "primary": true, "hashes": {"sha1": "y"}}
            ]
        }"#;
        let v: Version = serde_json::from_str(json).unwrap();
        assert_eq!(v.primary_file().unwrap().filename, "a.jar");
    }

    #[test]
    fn parses_search_hits() {
        let json = r#"{"hits":[{"project_id":"P","slug":"s","title":"T","author":"A",
            "description":"D","icon_url":null,"downloads":5,"categories":["fabric"]}]}"#;
        let r: SearchResponse = serde_json::from_str(json).unwrap();
        assert_eq!(r.hits[0].title, "T");
    }

    #[tokio::test]
    #[ignore = "needs internet"]
    async fn live_search() {
        let http = reqwest::Client::builder().user_agent(crate::USER_AGENT).build().unwrap();
        let hits = Modrinth::new(http).search("sodium", "mod", Some("fabric"), None).await.unwrap();
        assert!(!hits.is_empty());
    }
}
