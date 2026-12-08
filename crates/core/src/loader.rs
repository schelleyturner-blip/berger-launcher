//! Fabric and Quilt: both publish a ready-made version file for each loader and Minecraft version.
use crate::{Error, Result};
use serde_json::Value;

fn base(loader: &str) -> Result<&'static str> {
    match loader {
        "fabric" => Ok("https://meta.fabricmc.net/v2/versions/loader"),
        "quilt" => Ok("https://meta.quiltmc.org/v3/versions/loader"),
        "forge" | "neoforge" => Err(Error::Other("Forge and NeoForge installs are not built yet. Fabric, Quilt and Vanilla work.".into())),
        other => Err(Error::Other(format!("Unknown loader: {other}"))),
    }
}

/// Newest stable loader version from the list the meta server returns.
pub fn pick_version(list: &Value) -> Option<String> {
    let entries = list.as_array()?;
    let version = |e: &Value| e["loader"]["version"].as_str().map(str::to_owned);
    entries
        .iter()
        // Fabric marks stability with a flag. Quilt does not, so a dash (like "-beta.1") means pre-release.
        .find(|e| e["loader"]["stable"].as_bool().unwrap_or_else(|| version(e).is_some_and(|v| !v.contains('-'))))
        .or_else(|| entries.first())
        .and_then(version)
}

/// Returns (version id, version JSON text, loader version).
pub async fn profile(http: &reqwest::Client, loader: &str, mc: &str, wanted: Option<&str>) -> Result<(String, String, String)> {
    let base = base(loader)?;
    let ver = match wanted {
        Some(v) => v.to_owned(),
        None => {
            let list: Value = http.get(format!("{base}/{mc}")).send().await?.error_for_status()?.json().await?;
            pick_version(&list).ok_or_else(|| Error::Other(format!("{loader} has no version for Minecraft {mc}")))?
        }
    };
    let text = http.get(format!("{base}/{mc}/{ver}/profile/json")).send().await?.error_for_status()?.text().await?;
    let id = serde_json::from_str::<Value>(&text)?["id"].as_str().ok_or_else(|| Error::Other("loader profile has no id".into()))?.to_owned();
    Ok((id, text, ver))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fabric_picks_first_stable() {
        let l = json!([{"loader":{"version":"0.20.0","stable":false}},{"loader":{"version":"0.19.2","stable":true}}]);
        assert_eq!(pick_version(&l).as_deref(), Some("0.19.2"));
    }

    #[test]
    fn quilt_skips_prerelease_by_name() {
        let l = json!([{"loader":{"version":"0.27.0-beta.1"}},{"loader":{"version":"0.26.4"}}]);
        assert_eq!(pick_version(&l).as_deref(), Some("0.26.4"));
    }

    #[test]
    fn falls_back_to_first_when_nothing_is_stable() {
        let l = json!([{"loader":{"version":"1.0.0-beta","stable":false}}]);
        assert_eq!(pick_version(&l).as_deref(), Some("1.0.0-beta"));
        assert_eq!(pick_version(&json!([])), None);
    }

    #[test]
    fn forge_is_reported_as_not_built() {
        assert!(base("neoforge").unwrap_err().to_string().contains("not built"));
    }
}
