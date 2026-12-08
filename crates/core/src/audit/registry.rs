//! Asking registries what a jar is. Modrinth by SHA-512 first, then SHA-1; CurseForge only through a configured proxy.
use super::hash::Hashes;
use crate::{modrinth::Modrinth, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registry {
    /// "modrinth" or "curseforge"
    pub source: String,
    pub project_id: String,
    /// The project's name, when we could look it up.
    pub project: Option<String>,
    /// Version number (Modrinth) or file name (CurseForge).
    pub version: Option<String>,
    /// "sha512", "sha1" or "fingerprint"
    pub matched_by: String,
}

#[derive(Default)]
pub(crate) struct Found {
    /// SHA-512 of the jar to what it matched.
    pub matches: HashMap<String, Registry>,
    /// Jars whose "no match" is not trustworthy because one of the lookups failed.
    pub uncacheable: HashSet<String>,
}

const BATCH: usize = 200;

/// Look up several jars. An error means the main Modrinth lookups failed and nothing should be trusted.
pub(crate) async fn lookup(modrinth: &Modrinth, http: &reqwest::Client, jars: &[&Hashes], curseforge_proxy: &str) -> Result<Found> {
    let mut out = Found::default();

    for chunk in jars.chunks(BATCH) {
        let shas: Vec<String> = chunk.iter().map(|h| h.sha512.clone()).collect();
        let by_512 = modrinth.version_files(&shas, "sha512").await?;
        let mut missed: Vec<&Hashes> = vec![];
        for h in chunk {
            match by_512.get(&h.sha512) {
                Some(v) => {
                    out.matches.insert(h.sha512.clone(), Registry { source: "modrinth".into(), project_id: v.project_id.clone(), project: None, version: Some(v.version_number.clone()), matched_by: "sha512".into() });
                }
                None => missed.push(h),
            }
        }
        // Older uploads are only indexed by SHA-1.
        let sha1s: Vec<String> = missed.iter().map(|h| h.sha1.clone()).collect();
        let by_1 = modrinth.version_files(&sha1s, "sha1").await?;
        for h in missed {
            if let Some(v) = by_1.get(&h.sha1) {
                out.matches.insert(h.sha512.clone(), Registry { source: "modrinth".into(), project_id: v.project_id.clone(), project: None, version: Some(v.version_number.clone()), matched_by: "sha1".into() });
            }
        }
    }

    if !curseforge_proxy.is_empty() {
        let todo: Vec<(&Hashes, u32)> = jars.iter().filter(|h| !out.matches.contains_key(&h.sha512)).filter_map(|h| Some((*h, h.fingerprint?))).collect();
        if !todo.is_empty() {
            match curseforge(http, curseforge_proxy, &todo.iter().map(|t| t.1).collect::<Vec<_>>()).await {
                Ok(found) => {
                    for (h, fp) in &todo {
                        if let Some(r) = found.get(fp) {
                            out.matches.insert(h.sha512.clone(), r.clone());
                        }
                    }
                }
                // Skipped quietly, but a missing answer must not be remembered as "no match".
                Err(_) => out.uncacheable.extend(todo.iter().map(|t| t.0.sha512.clone())),
            }
        }
    }

    // Name the Modrinth projects in one request.
    let mut ids: Vec<String> = out.matches.values().filter(|r| r.source == "modrinth").map(|r| r.project_id.clone()).collect();
    ids.sort();
    ids.dedup();
    let mut titles: HashMap<String, String> = HashMap::new();
    for chunk in ids.chunks(BATCH) {
        for p in modrinth.projects(chunk).await? {
            titles.insert(p.id, p.title);
        }
    }
    for r in out.matches.values_mut().filter(|r| r.source == "modrinth") {
        r.project = titles.get(&r.project_id).cloned();
    }
    Ok(out)
}

/// What the proxy's `POST /v1/fingerprints` answers: the files whose fingerprint matched exactly.
pub(crate) fn parse_curseforge(v: &serde_json::Value) -> HashMap<u32, Registry> {
    let mut out = HashMap::new();
    for m in v["data"]["exactMatches"].as_array().into_iter().flatten() {
        let file = &m["file"];
        let (Some(fp), Some(mod_id)) = (file["fileFingerprint"].as_u64(), file["modId"].as_u64().or_else(|| m["id"].as_u64())) else { continue };
        out.insert(
            fp as u32,
            Registry { source: "curseforge".into(), project_id: mod_id.to_string(), project: None, version: file["displayName"].as_str().map(String::from), matched_by: "fingerprint".into() },
        );
    }
    out
}

async fn curseforge(http: &reqwest::Client, proxy: &str, fingerprints: &[u32]) -> Result<HashMap<u32, Registry>> {
    let url = format!("{}/v1/fingerprints", proxy.trim_end_matches('/'));
    let v: serde_json::Value = http.post(url).json(&serde_json::json!({"fingerprints": fingerprints})).send().await?.error_for_status()?.json().await?;
    Ok(parse_curseforge(&v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_curseforge_exact_matches() {
        let v = serde_json::json!({"data": {"isCacheBuilt": true, "exactMatches": [
            {"id": 394468, "file": {"id": 5, "modId": 394468, "displayName": "sodium-fabric-0.5.3.jar", "fileFingerprint": 3_000_000_001u64}}
        ], "unmatchedFingerprints": [1]}});
        let m = parse_curseforge(&v);
        assert_eq!(m[&3_000_000_001].project_id, "394468");
        assert_eq!(m[&3_000_000_001].version.as_deref(), Some("sodium-fabric-0.5.3.jar"));
        assert!(parse_curseforge(&serde_json::json!({})).is_empty());
    }
}
