//! Fabric and Quilt: both publish a ready-made version file for each loader and Minecraft version.
use crate::{download::{self, File, Progress, Report}, layout::Dirs, Error, Result};
use std::path::Path;
use serde_json::Value;

fn base(loader: &str) -> Result<&'static str> {
    match loader {
        "fabric" => Ok("https://meta.fabricmc.net/v2/versions/loader"),
        "quilt" => Ok("https://meta.quiltmc.org/v3/versions/loader"),
        "forge" | "neoforge" => Err(Error::Other("Forge and NeoForge are set up by their own installer.".into())),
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

/// Forge and NeoForge are set up by running their installer, unlike Fabric and Quilt.
pub fn uses_installer(loader: &str) -> bool {
    matches!(loader, "forge" | "neoforge")
}

fn numbers(v: &str) -> Vec<u32> {
    v.split(['.', '-']).map(|p| p.parse().unwrap_or(0)).collect()
}

/// Forge's promotions list: the recommended build if there is one, else the latest.
pub fn pick_forge(promos: &Value, mc: &str) -> Option<String> {
    let p = &promos["promos"];
    p[format!("{mc}-recommended")].as_str().or(p[format!("{mc}-latest")].as_str()).map(str::to_owned)
}

/// NeoForge numbers its builds after Minecraft: 1.21.1 is 21.1.x, and 1.21 is 21.0.x. It starts at 1.20.2.
pub fn neoforge_prefix(mc: &str) -> Option<String> {
    let n = numbers(mc);
    let (minor, patch) = (*n.get(1)?, n.get(2).copied().unwrap_or(0));
    (n[0] == 1 && (minor > 20 || (minor == 20 && patch >= 2))).then(|| format!("{minor}.{patch}."))
}

/// Newest stable NeoForge build for a Minecraft version. Falls back to a beta if that is all there is.
pub fn pick_neoforge(versions: &[String], mc: &str) -> Option<String> {
    let prefix = neoforge_prefix(mc)?;
    let all: Vec<&String> = versions.iter().filter(|v| v.starts_with(&prefix)).collect();
    let stable: Vec<&String> = all.iter().copied().filter(|v| !v.contains('-')).collect();
    let pool = if stable.is_empty() { all } else { stable };
    pool.into_iter().max_by_key(|v| numbers(v)).cloned()
}

/// The loader build Berger would install for a Minecraft version, or None if the loader has no build for it yet.
/// Only asks which builds exist. Nothing is downloaded or installed.
pub async fn available(http: &reqwest::Client, loader: &str, mc: &str) -> Result<Option<String>> {
    match loader {
        "vanilla" => Ok(Some(mc.to_owned())),
        "fabric" | "quilt" => {
            let list: Value = http.get(format!("{}/{mc}", base(loader)?)).send().await?.error_for_status()?.json().await?;
            Ok(pick_version(&list))
        }
        _ => match latest_installer_version(http, loader, mc).await {
            Ok(v) => Ok(Some(v)),
            Err(Error::Other(_)) => Ok(None),
            Err(e) => Err(e),
        },
    }
}

pub async fn latest_installer_version(http: &reqwest::Client, loader: &str, mc: &str) -> Result<String> {
    let none = || Error::Other(format!("{loader} has no build for Minecraft {mc}"));
    if loader == "forge" {
        let v: Value = http.get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json").send().await?.error_for_status()?.json().await?;
        return pick_forge(&v, mc).ok_or_else(none);
    }
    if neoforge_prefix(mc).is_none() {
        return Err(Error::Other("NeoForge supports Minecraft 1.20.2 and newer. Try Forge for older versions.".into()));
    }
    let v: Value = http.get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge").send().await?.error_for_status()?.json().await?;
    let list: Vec<String> = v["versions"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    pick_neoforge(&list, mc).ok_or_else(none)
}

pub fn installer_url(loader: &str, mc: &str, ver: &str) -> String {
    match loader {
        "forge" => format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{mc}-{ver}/forge-{mc}-{ver}-installer.jar"),
        _ => format!("https://maven.neoforged.net/releases/net/neoforged/neoforge/{ver}/neoforge-{ver}-installer.jar"),
    }
}

/// The version id the installer creates under meta/versions.
pub fn installed_id(loader: &str, mc: &str, ver: &str) -> String {
    if loader == "forge" { format!("{mc}-forge-{ver}") } else { format!("neoforge-{ver}") }
}

/// Download and run the installer into the shared meta folder. Returns the new version id.
pub async fn run_installer(http: &reqwest::Client, dirs: &Dirs, loader: &str, mc: &str, ver: &str, java: &Path, report: &Report) -> Result<String> {
    let id = installed_id(loader, mc, ver);
    if dirs.version_json(&id).exists() {
        return Ok(id);
    }
    report(Progress { stage: "Loader".into(), done: 0, total: 2 });
    let jar = dirs.meta().join("installers").join(format!("{loader}-{mc}-{ver}-installer.jar"));
    download::fetch(http, &File { url: installer_url(loader, mc, ver), path: jar.clone(), sha1: None, size: None }).await?;
    report(Progress { stage: "Loader".into(), done: 1, total: 2 });
    // The installers expect a game folder with this file in it.
    let profiles = dirs.meta().join("launcher_profiles.json");
    if !profiles.exists() {
        std::fs::write(&profiles, r#"{"profiles":{}}"#)?;
    }
    let mut cmd = std::process::Command::new(java);
    cmd.args(["-Djava.awt.headless=true", "-jar"]).arg(&jar).arg("--installClient").arg(dirs.meta()).current_dir(dirs.meta());
    crate::hide_window(&mut cmd);
    let out = tokio::time::timeout(std::time::Duration::from_secs(900), tokio::process::Command::from(cmd).output())
        .await
        .map_err(|_| Error::Other(format!("The {loader} installer took too long")))??;
    if !out.status.success() || !dirs.version_json(&id).exists() {
        let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = text.lines().rev().take(6).collect();
        return Err(Error::Other(format!("The {loader} installer failed: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" | "))));
    }
    report(Progress { stage: "Loader".into(), done: 2, total: 2 });
    Ok(id)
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
    fn installer_loaders_have_no_profile_url() {
        assert!(base("neoforge").is_err());
        assert!(uses_installer("forge") && !uses_installer("fabric"));
    }

    #[test]
    fn forge_prefers_recommended() {
        let p = json!({"promos": {"1.20.1-latest": "47.3.0", "1.20.1-recommended": "47.2.0", "1.21-latest": "51.0.1"}});
        assert_eq!(pick_forge(&p, "1.20.1").as_deref(), Some("47.2.0"));
        assert_eq!(pick_forge(&p, "1.21").as_deref(), Some("51.0.1"));
        assert_eq!(pick_forge(&p, "1.8"), None);
    }

    #[test]
    fn neoforge_numbers_follow_minecraft() {
        assert_eq!(neoforge_prefix("1.21.1").as_deref(), Some("21.1."));
        assert_eq!(neoforge_prefix("1.21").as_deref(), Some("21.0."));
        assert_eq!(neoforge_prefix("1.20.4").as_deref(), Some("20.4."));
        assert_eq!(neoforge_prefix("1.20.1"), None);
        let v: Vec<String> = ["21.1.9", "21.1.172", "21.1.200-beta", "21.0.5", "21.10.3"].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick_neoforge(&v, "1.21.1").as_deref(), Some("21.1.172"));
        let only_beta: Vec<String> = vec!["21.4.1-beta".into()];
        assert_eq!(pick_neoforge(&only_beta, "1.21.4").as_deref(), Some("21.4.1-beta"));
    }

    #[test]
    fn installer_names_match_what_they_create() {
        assert_eq!(installer_url("forge", "1.20.1", "47.2.0"), "https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1-47.2.0/forge-1.20.1-47.2.0-installer.jar");
        assert!(installer_url("neoforge", "1.21.1", "21.1.172").ends_with("/21.1.172/neoforge-21.1.172-installer.jar"));
        assert_eq!(installed_id("forge", "1.20.1", "47.2.0"), "1.20.1-forge-47.2.0");
        assert_eq!(installed_id("neoforge", "1.21.1", "21.1.172"), "neoforge-21.1.172");
    }
}
