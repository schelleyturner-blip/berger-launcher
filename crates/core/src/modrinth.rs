use crate::Result;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::{collections::HashMap, sync::Mutex, time::{Duration, Instant}};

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
    /// Where the result came from. CurseForge joins this once its key is approved.
    #[serde(default = "modrinth_name")]
    pub source: String,
}

fn modrinth_name() -> String {
    "modrinth".into()
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    hits: Vec<Hit>,
    #[serde(default)]
    total_hits: u64,
}

/// One page of search results plus how many results exist in all.
#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub hits: Vec<Hit>,
    pub total: u64,
}

/// What Modrinth lets us sort by.
pub const SORTS: [&str; 5] = ["relevance", "downloads", "follows", "newest", "updated"];
pub const PAGE_SIZE: u32 = 20;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProjectInfo {
    pub id: String,
    pub title: String,
    pub project_type: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
    /// "required", "optional" or "unsupported": does it work in the game window, and on a server.
    #[serde(default)]
    pub client_side: Option<String>,
    #[serde(default)]
    pub server_side: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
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
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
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
    #[serde(default)]
    pub changelog: Option<String>,
    #[serde(default)]
    pub date_published: String,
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

/// Answers are kept for five minutes, so browsing does not hit Modrinth's per-IP rate limit.
const CACHE_FOR: Duration = Duration::from_secs(300);

pub struct Modrinth {
    http: reqwest::Client,
    base: String,
    cache: Mutex<HashMap<String, (Instant, serde_json::Value)>>,
}

impl Modrinth {
    pub fn new(http: reqwest::Client) -> Self {
        Self::with_base(http, API.into())
    }

    pub fn with_base(http: reqwest::Client, base: String) -> Self {
        Self { http, base, cache: Mutex::new(HashMap::new()) }
    }

    async fn get<T: serde::de::DeserializeOwned>(&self, path: &str, query: &[(&str, String)]) -> Result<T> {
        let key = format!("{path}?{query:?}");
        if let Some((at, v)) = self.cache.lock().unwrap().get(&key) {
            if at.elapsed() < CACHE_FOR {
                return Ok(serde_json::from_value(v.clone())?);
            }
        }
        let v: serde_json::Value = self.http.get(format!("{}{path}", self.base)).query(query).send().await?.error_for_status()?.json().await?;
        let mut cache = self.cache.lock().unwrap();
        if cache.len() > 300 {
            cache.clear();
        }
        cache.insert(key, (Instant::now(), v.clone()));
        Ok(serde_json::from_value(v)?)
    }

    /// The version each jar hash belongs to, for jars Modrinth knows.
    pub async fn by_hashes(&self, hashes: &[String]) -> Result<HashMap<String, Version>> {
        self.version_files(hashes, "sha1").await
    }

    /// Same lookup with a choice of hash: "sha1" or "sha512". Jar Audit uses sha512 first.
    pub async fn version_files(&self, hashes: &[String], algorithm: &str) -> Result<HashMap<String, Version>> {
        if hashes.is_empty() {
            return Ok(HashMap::new());
        }
        let body = serde_json::json!({"hashes": hashes, "algorithm": algorithm});
        Ok(self.http.post(format!("{}/version_files", self.base)).json(&body).send().await?.error_for_status()?.json().await?)
    }

    /// Titles for several projects in one request.
    pub async fn projects(&self, ids: &[String]) -> Result<Vec<ProjectInfo>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let list = serde_json::to_string(ids)?;
        self.get("/projects", &[("ids", list)]).await
    }

    /// Search by type: "mod", "resourcepack", "shader" or "modpack". `loader` and `mc_version` are optional filters.
    /// `sort` is one of [`SORTS`] (anything else means relevance); `page` starts at 0.
    pub async fn search(&self, query: &str, project_type: &str, loader: Option<&str>, mc_version: Option<&str>, sort: &str, page: u32) -> Result<Page> {
        let index = if SORTS.contains(&sort) { sort } else { "relevance" };
        let mut facets = vec![vec![format!("project_type:{project_type}")]];
        if let Some(l) = loader {
            facets.push(vec![format!("categories:{l}")]);
        }
        if let Some(v) = mc_version {
            facets.push(vec![format!("versions:{v}")]);
        }
        let res: SearchResponse = self
            .get(
                "/search",
                &[
                    ("query", query.into()),
                    ("limit", PAGE_SIZE.to_string()),
                    ("offset", (page.min(500) * PAGE_SIZE).to_string()),
                    ("index", index.into()),
                    ("facets", serde_json::to_string(&facets)?),
                ],
            )
            .await?;
        Ok(Page { hits: res.hits, total: res.total_hits })
    }

    /// Works with an id or a slug.
    pub async fn project(&self, id: &str) -> Result<ProjectInfo> {
        self.get(&format!("/project/{id}"), &[]).await
    }

    pub async fn version(&self, id: &str) -> Result<Version> {
        self.get(&format!("/version/{id}"), &[]).await
    }

    /// Every version of a project, newest first. Modpacks carry their own game version and loader, so no filter is needed.
    pub async fn project_versions(&self, project: &str) -> Result<Vec<Version>> {
        self.get(&format!("/project/{project}/version"), &[("include_changelog", "false".into())]).await
    }

    /// Versions of a project for a Minecraft version (and loader, for mods), newest first.
    pub async fn versions(&self, project: &str, loader: Option<&str>, mc_version: &str) -> Result<Vec<Version>> {
        let mut q = vec![("game_versions", serde_json::to_string(&[mc_version])?), ("include_changelog", "false".into())];
        if let Some(l) = loader {
            q.push(("loaders", serde_json::to_string(&[l])?));
        }
        self.get(&format!("/project/{project}/version"), &q).await
    }

    /// For each jar hash, the newest version that fits one of the loaders and the Minecraft version.
    /// A hash missing from the answer means nothing fits.
    pub async fn latest_for_hashes(&self, hashes: &[String], algorithm: &str, loaders: &[String], mc_version: &str) -> Result<HashMap<String, Version>> {
        if hashes.is_empty() {
            return Ok(HashMap::new());
        }
        let body = serde_json::json!({
            "hashes": hashes,
            "algorithm": algorithm,
            "loaders": loaders,
            "game_versions": [mc_version],
        });
        Ok(self.http.post(format!("{}/version_files/update", self.base)).json(&body).send().await?.error_for_status()?.json().await?)
    }

    /// Versions of a project that fit any of the loaders and a Minecraft version, newest first.
    pub async fn versions_for(&self, project: &str, loaders: &[String], mc_version: &str) -> Result<Vec<Version>> {
        let mut q = vec![("game_versions", serde_json::to_string(&[mc_version])?), ("include_changelog", "false".into())];
        if !loaders.is_empty() {
            q.push(("loaders", serde_json::to_string(loaders)?));
        }
        self.get(&format!("/project/{project}/version"), &q).await
    }

    /// Several versions by id in one request.
    pub async fn versions_by_ids(&self, ids: &[String]) -> Result<Vec<Version>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        self.get("/versions", &[("ids", serde_json::to_string(ids)?)]).await
    }

    /// The most downloaded mods in a category that run on a loader and Minecraft version.
    pub async fn alternatives(&self, category: &str, loaders: &[String], mc_version: &str, limit: u32) -> Result<Vec<Hit>> {
        let mut facets = vec![vec!["project_type:mod".to_string()], vec![format!("categories:{category}")], vec![format!("versions:{mc_version}")]];
        if !loaders.is_empty() {
            facets.push(loaders.iter().map(|l| format!("categories:{l}")).collect());
        }
        let res: SearchResponse = self
            .get("/search", &[("query", String::new()), ("limit", limit.to_string()), ("index", "downloads".into()), ("facets", serde_json::to_string(&facets)?)])
            .await?;
        Ok(res.hits)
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

    /// A tiny local web server that answers every request with `body` and counts them.
    async fn serve(body: &'static str) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let h = hits.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = listener.accept().await else { break };
                h.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut buf = vec![0u8; 4096];
                let _ = s.read(&mut buf).await;
                let res = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = s.write_all(res.as_bytes()).await;
            }
        });
        (url, hits)
    }

    #[tokio::test]
    async fn repeated_lookups_come_from_the_cache() {
        let (url, hits) = serve(r#"{"id":"P","title":"Sodium","project_type":"mod"}"#).await;
        let m = Modrinth::with_base(reqwest::Client::new(), url);
        for _ in 0..3 {
            assert_eq!(m.project("sodium").await.unwrap().title, "Sodium");
        }
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
        m.project("other").await.unwrap();
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn lists_every_version_of_a_modpack() {
        let (url, _) = serve(r#"[{"id":"v2","project_id":"P","version_number":"2.0","version_type":"beta","game_versions":["1.21.1"],"loaders":["fabric"],"files":[{"url":"http://x/a.mrpack","filename":"a.mrpack","primary":true,"hashes":{}}]},{"id":"v1","project_id":"P","version_number":"1.0","version_type":"release","game_versions":["1.21.1"],"loaders":["fabric"],"files":[]}]"#).await;
        let m = Modrinth::with_base(reqwest::Client::new(), url);
        let v = m.project_versions("P").await.unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v.iter().find(|v| v.version_type == "release").unwrap().id, "v1");
        assert_eq!(v[0].primary_file().unwrap().filename, "a.mrpack");
    }

    #[tokio::test]
    async fn looks_up_jars_by_hash() {
        let (url, _) = serve(r#"{"abc":{"id":"v1","project_id":"P","version_number":"1.0","version_type":"release","game_versions":[],"loaders":[],"files":[]}}"#).await;
        let m = Modrinth::with_base(reqwest::Client::new(), url);
        let found = m.by_hashes(&["abc".into()]).await.unwrap();
        assert_eq!(found["abc"].project_id, "P");
    }

    #[tokio::test]
    async fn looks_up_jars_by_sha512_and_skips_empty_requests() {
        let (url, hits) = serve(r#"{"abc":{"id":"v1","project_id":"P","version_number":"1.0","version_type":"release","game_versions":[],"loaders":[],"files":[]}}"#).await;
        let m = Modrinth::with_base(reqwest::Client::new(), url);
        assert!(m.version_files(&[], "sha512").await.unwrap().is_empty());
        assert!(m.projects(&[]).await.unwrap().is_empty());
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(m.version_files(&["abc".into()], "sha512").await.unwrap()["abc"].project_id, "P");
    }

    #[tokio::test]
    #[ignore = "needs internet"]
    async fn live_search_and_versions() {
        let http = reqwest::Client::builder().user_agent(crate::USER_AGENT).build().unwrap();
        let m = Modrinth::new(http);
        let page = m.search("sodium", "mod", Some("fabric"), None, "downloads", 0).await.unwrap();
        assert!(!page.hits.is_empty() && page.total >= page.hits.len() as u64);
        let v = m.versions("sodium", Some("fabric"), "1.21.1").await.unwrap();
        assert!(!v.is_empty());
    }
}
