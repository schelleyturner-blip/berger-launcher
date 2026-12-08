//! Is there a newer Berger Launcher? Asks GitHub's public releases list. Nothing about you is sent.
use crate::Result;
use serde::Serialize;

const URL: &str = "https://api.github.com/repos/schelleyturner-blip/berger-launcher/releases/latest";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AppUpdate {
    pub version: String,
    pub url: String,
}

fn parts(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect()
}

/// True when `latest` is a higher version than `current`. Versions look like 0.2.0 or v0.2.0.
pub fn newer(current: &str, latest: &str) -> bool {
    let (c, l) = (parts(current), parts(latest));
    !l.is_empty() && (0..c.len().max(l.len())).map(|i| (l.get(i).copied().unwrap_or(0), c.get(i).copied().unwrap_or(0))).find(|(a, b)| a != b).is_some_and(|(a, b)| a > b)
}

/// Read one release from GitHub's JSON. Drafts, pre-releases and links off GitHub are ignored.
pub fn parse(json: &serde_json::Value, current: &str) -> Option<AppUpdate> {
    if json["draft"].as_bool() == Some(true) || json["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = json["tag_name"].as_str()?;
    let url = json["html_url"].as_str()?;
    (newer(current, tag) && crate::url_allowed(url)).then(|| AppUpdate { version: tag.trim_start_matches(['v', 'V']).to_owned(), url: url.to_owned() })
}

pub async fn latest(http: &reqwest::Client, current: &str) -> Result<Option<AppUpdate>> {
    let r = http.get(URL).header("Accept", "application/vnd.github+json").send().await?;
    if !r.status().is_success() {
        // No release yet (404), or a rate limit. Either way there is nothing to tell the person.
        return Ok(None);
    }
    Ok(parse(&r.json().await?, current))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compares_versions() {
        assert!(newer("0.1.0", "v0.2.0"));
        assert!(newer("0.1.0", "0.1.1"));
        assert!(newer("0.9.0", "0.10.0"));
        assert!(newer("0.1", "0.1.1"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.2.0", "v0.1.9"));
        assert!(!newer("0.2.0", "nightly"));
        assert!(!newer("0.2.0", ""));
    }

    #[test]
    fn reads_releases() {
        let ok = json!({"tag_name": "v0.2.0", "html_url": "https://github.com/schelleyturner-blip/berger-launcher/releases/tag/v0.2.0"});
        assert_eq!(parse(&ok, "0.1.0").unwrap().version, "0.2.0");
        assert!(parse(&ok, "0.2.0").is_none());
        let draft = json!({"tag_name": "v9.0.0", "draft": true, "html_url": "https://github.com/x/y"});
        assert!(parse(&draft, "0.1.0").is_none());
        let pre = json!({"tag_name": "v9.0.0", "prerelease": true, "html_url": "https://github.com/x/y"});
        assert!(parse(&pre, "0.1.0").is_none());
        let evil = json!({"tag_name": "v9.0.0", "html_url": "https://evil.example/download"});
        assert!(parse(&evil, "0.1.0").is_none());
        assert!(parse(&json!({"message": "Not Found"}), "0.1.0").is_none());
    }
}
