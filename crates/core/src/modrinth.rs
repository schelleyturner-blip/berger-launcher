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
pub struct ProjectInfo {
    pub id: String,
    pub title: String,
    pub project_type: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct File {
    pub url: String,
    pub filename: String,
    pub primary: bool,
    pub hashes: HashMap<String, String>,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Dependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    /// "required", "optional", "incompatible" or "embedded"
    pub dependency_type: String,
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
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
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

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Result<T> {
        Ok(self.http.get(format!("{API}{path}")).query(query).send().await?.error_for_status()?.json().await?)
    }

    /// Search by type: "mod", "resourcepack", "shader" or "modpack". `loader` and `mc_version` are optional filters.
    pub async fn search(&self, query: &str, project_type: &str, loader: Option<&str>, mc_version: Option<&str>) -> Result<Vec<Hit>> {
        let mut facets = vec![vec![format!("project_type:{project_type}")]];
        if let Some(l) = loader {
            facets.push(vec![format!("categories:{l}")]);
        }
        if let Some(v) = mc_version {
            facets.push(vec![format!("versions:{v}")]);
        }
        let res: SearchResponse = self
            .get("/search", &[("query", query.into()), ("limit", "20".into()), ("facets", serde_json::to_string(&facets)?)])
            .await?;
        Ok(res.hits)
    }

    /// Works with an id or a slug.
    pub async fn project(&self, id: &str) -> Result<ProjectInfo> {
        self.get(&format!("/project/{id}"), &[]).await
    }

    pub async fn version(&self, id: &str) -> Result<Version> {
        self.get(&format!("/version/{id}"), &[]).await
    }

    /// Versions of a project for a Minecraft version (and loader, for mods), newest first.
    pub async fn versions(&self, project: &str, loader: Option<&str>, mc_version: &str) -> Result<Vec<Version>> {
        let mut q = vec![("game_versions", serde_json::to_string(&[mc_version])?), ("include_changelog", "false".into())];
        if let Some(l) = loader {
            q.push(("loaders", serde_json::to_string(&[l])?));
        }
        self.get(&format!("/project/{project}/version"), &q).await
    }

    /// For each jar hash, the newest version that fits the target loader and
    /// Minecraft version. A hash missing from the answer means nothing fits.
    pub async fn latest_for_hashes(&self, hashes: &[String], loader: &str, mc_version: &str) -> Result<HashMap<String, Version>> {
        let body = serde_json::json!({
            "hashes": hashes,
            "algorithm": "sha1",
            "loaders": [loader],
            "game_versions": [mc_version],
        });
        Ok(self.http.post(format!("{API}/version_files/update")).json(&body).send().await?.error_for_status()?.json().await?)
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
    fn parses_version_with_dependencies_and_picks_primary_file() {
        let json = r#"{
            "id": "v1", "project_id": "p1", "version_number": "1.0.0",
            "version_type": "release", "game_versions": ["1.21.4"], "loaders": ["fabric"],
            "files": [
                {"url": "a", "filename": "a-sources.jar", "primary": false, "hashes": {"sha1": "x"}, "size": 5},
                {"url": "b", "filename": "a.jar", "primary": true, "hashes": {"sha1": "y"}, "size": 9}
            ],
            "dependencies": [
                {"version_id": null, "project_id": "P2", "file_name": null, "dependency_type": "required"},
                {"version_id": "v9", "project_id": null, "dependency_type": "optional"}
            ]
        }"#;
        let v: Version = serde_json::from_str(json).unwrap();
        assert_eq!(v.primary_file().unwrap().filename, "a.jar");
        assert_eq!(v.dependencies.len(), 2);
        assert_eq!(v.dependencies[0].project_id.as_deref(), Some("P2"));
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
    async fn live_search_and_versions() {
        let http = reqwest::Client::builder().user_agent(crate::USER_AGENT).build().unwrap();
        let m = Modrinth::new(http);
        let hits = m.search("sodium", "mod", Some("fabric"), None).await.unwrap();
        assert!(!hits.is_empty());
        let v = m.versions("sodium", Some("fabric"), "1.21.1").await.unwrap();
        assert!(!v.is_empty());
    }
}
