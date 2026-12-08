//! Bring packs over from other launchers: Prism and MultiMC instances, and CurseForge app instances.
//! Reading only. The original folder is never changed or deleted.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Found {
    /// "Prism / MultiMC" or "CurseForge app"
    pub source: String,
    pub name: String,
    pub path: PathBuf,
    pub mc_version: String,
    /// "vanilla", "fabric", "quilt", "forge" or "neoforge"
    pub loader: String,
    pub mods: usize,
}

/// Where the other launchers keep instances by default.
pub fn default_roots() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut v = vec![];
    if let Some(a) = env("APPDATA") {
        v.push(a.join("PrismLauncher").join("instances"));
    }
    if let Some(h) = env("USERPROFILE").or_else(|| env("HOME")) {
        v.push(h.join("curseforge").join("minecraft").join("Instances"));
        v.push(h.join(".local/share/PrismLauncher/instances"));
        v.push(h.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher/instances"));
    }
    if let Some(x) = env("XDG_DATA_HOME") {
        v.push(x.join("PrismLauncher").join("instances"));
    }
    v.dedup();
    v
}

/// Every instance found directly inside the given folders.
pub fn scan(roots: &[PathBuf]) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    for r in roots {
        for e in fs::read_dir(r).into_iter().flatten().flatten() {
            if let Some(f) = detect(&e.path()) {
                if !out.iter().any(|o| o.path == f.path) {
                    out.push(f);
                }
            }
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

#[derive(Deserialize)]
struct MmcPack {
    #[serde(default)]
    components: Vec<MmcComponent>,
}
#[derive(Deserialize)]
struct MmcComponent {
    uid: String,
    #[serde(default)]
    version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfInstance {
    #[serde(default)]
    name: String,
    #[serde(default)]
    game_version: String,
    base_mod_loader: Option<CfLoader>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfLoader {
    #[serde(default)]
    name: String,
    #[serde(default)]
    minecraft_version: String,
}

/// The folder with `mods`, `saves` and so on inside a Prism or MultiMC instance.
fn mmc_game_dir(dir: &Path) -> PathBuf {
    let a = dir.join("minecraft");
    if a.is_dir() { a } else { dir.join(".minecraft") }
}

fn count_mods(game: &Path) -> usize {
    fs::read_dir(game.join("mods")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".jar") || e.file_name().to_string_lossy().ends_with(".jar.disabled")).count()
}

/// Is this folder one launcher's instance? None if it is not, or is not readable.
pub fn detect(dir: &Path) -> Option<Found> {
    if !dir.is_dir() {
        return None;
    }
    if let (Ok(pack), true) = (fs::read(dir.join("mmc-pack.json")), dir.join("instance.cfg").is_file()) {
        let pack: MmcPack = serde_json::from_slice(&pack).ok()?;
        let mc = pack.components.iter().find(|c| c.uid == "net.minecraft")?.version.clone();
        let loader = pack
            .components
            .iter()
            .find_map(|c| match c.uid.as_str() {
                "net.fabricmc.fabric-loader" => Some("fabric"),
                "org.quiltmc.quilt-loader" => Some("quilt"),
                "net.minecraftforge" => Some("forge"),
                "net.neoforged" => Some("neoforge"),
                _ => None,
            })
            .unwrap_or("vanilla");
        let cfg = fs::read_to_string(dir.join("instance.cfg")).unwrap_or_default();
        let name = cfg.lines().find_map(|l| l.strip_prefix("name=")).map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))?;
        return Some(Found { source: "Prism / MultiMC".into(), name, path: dir.to_owned(), mc_version: mc, loader: loader.into(), mods: count_mods(&mmc_game_dir(dir)) });
    }
    if let Ok(bytes) = fs::read(dir.join("minecraftinstance.json")) {
        let cf: CfInstance = serde_json::from_slice(&bytes).ok()?;
        let base = cf.base_mod_loader.as_ref().map(|b| b.name.as_str()).unwrap_or("");
        let loader = ["neoforge", "fabric", "quilt", "forge"].into_iter().find(|l| base.to_lowercase().starts_with(l)).unwrap_or("vanilla");
        let mc = if cf.game_version.is_empty() { cf.base_mod_loader.map(|b| b.minecraft_version).unwrap_or_default() } else { cf.game_version };
        if mc.is_empty() {
            return None;
        }
        let name = if cf.name.trim().is_empty() { dir.file_name()?.to_string_lossy().into_owned() } else { cf.name };
        return Some(Found { source: "CurseForge app".into(), name, path: dir.to_owned(), mc_version: mc, loader: loader.into(), mods: count_mods(dir) });
    }
    None
}

/// What gets copied. Launcher-specific files (versions, libraries, logs) are left behind on purpose.
const KEEP_DIRS: [&str; 5] = ["mods", "config", "resourcepacks", "shaderpacks", "saves"];
const KEEP_FILES: [&str; 3] = ["options.txt", "servers.dat", "optionsshaders.txt"];

/// The folder the game files are in, for an instance `detect` accepted.
pub fn game_dir(found: &Found) -> PathBuf {
    if found.source.starts_with("Prism") { mmc_game_dir(&found.path) } else { found.path.clone() }
}

/// Number of top-level things `copy_into` will copy, so a progress bar can count them.
pub fn items(game: &Path) -> Vec<String> {
    let mut v: Vec<String> = KEEP_DIRS.iter().filter(|d| game.join(d).is_dir()).map(|d| d.to_string()).collect();
    v.extend(KEEP_FILES.iter().filter(|f| game.join(f).is_file()).map(|f| f.to_string()));
    v
}

/// Copy one top-level item (a folder or a file) into the new pack. Links are skipped, never followed.
pub fn copy_item(game: &Path, pack: &Path, item: &str) -> Result<()> {
    if !KEEP_DIRS.contains(&item) && !KEEP_FILES.contains(&item) {
        return Err(Error::Other(format!("Not something Berger copies: {item}")));
    }
    let (from, to) = (game.join(item), pack.join(item));
    // Never copy a folder into itself.
    if let (Ok(a), Ok(b)) = (fs::canonicalize(&from), fs::canonicalize(pack)) {
        if a.starts_with(&b) {
            return Err(Error::Other("That instance is already inside the new pack.".into()));
        }
    }
    copy_tree(&from, &to)
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
    } else if meta.is_file() {
        if let Some(p) = to.parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(from, to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("berger-imp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn prism(root: &Path) -> PathBuf {
        let d = root.join("Cool Pack");
        fs::create_dir_all(d.join("minecraft/mods")).unwrap();
        fs::create_dir_all(d.join("minecraft/saves/World1")).unwrap();
        fs::create_dir_all(d.join("minecraft/logs")).unwrap();
        fs::write(d.join("instance.cfg"), "InstanceType=OneSix\nname=Cool Pack\n").unwrap();
        fs::write(
            d.join("mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.9"}],"formatVersion":1}"#,
        )
        .unwrap();
        fs::write(d.join("minecraft/mods/a.jar"), b"a").unwrap();
        fs::write(d.join("minecraft/mods/b.jar.disabled"), b"b").unwrap();
        fs::write(d.join("minecraft/saves/World1/level.dat"), b"w").unwrap();
        fs::write(d.join("minecraft/logs/latest.log"), b"log").unwrap();
        fs::write(d.join("minecraft/options.txt"), b"fov:90").unwrap();
        d
    }

    #[test]
    fn reads_prism_instances() {
        let root = tmp("prism");
        let d = prism(&root);
        let f = detect(&d).unwrap();
        assert_eq!((f.name.as_str(), f.mc_version.as_str(), f.loader.as_str(), f.mods), ("Cool Pack", "1.21.1", "fabric", 2));
        assert_eq!(scan(std::slice::from_ref(&root)).len(), 1);
        assert!(detect(&root).is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn reads_curseforge_instances() {
        let root = tmp("cf");
        let d = root.join("All the Mods");
        fs::create_dir_all(d.join("mods")).unwrap();
        fs::write(d.join("minecraftinstance.json"), r#"{"name":"All the Mods","gameVersion":"1.20.1","baseModLoader":{"name":"forge-47.2.0","minecraftVersion":"1.20.1"}}"#).unwrap();
        let f = detect(&d).unwrap();
        assert_eq!((f.loader.as_str(), f.mc_version.as_str(), f.source.as_str()), ("forge", "1.20.1", "CurseForge app"));
        let d2 = root.join("Plain");
        fs::create_dir_all(&d2).unwrap();
        fs::write(d2.join("minecraftinstance.json"), r#"{"name":"Plain","gameVersion":"1.19.4","baseModLoader":null}"#).unwrap();
        assert_eq!(detect(&d2).unwrap().loader, "vanilla");
        let d3 = root.join("Neo");
        fs::create_dir_all(&d3).unwrap();
        fs::write(d3.join("minecraftinstance.json"), r#"{"name":"Neo","gameVersion":"1.21.1","baseModLoader":{"name":"neoforge-21.1.50"}}"#).unwrap();
        assert_eq!(detect(&d3).unwrap().loader, "neoforge");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn broken_instances_are_ignored() {
        let root = tmp("bad");
        let d = root.join("x");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("mmc-pack.json"), "not json").unwrap();
        fs::write(d.join("instance.cfg"), "name=x").unwrap();
        assert!(detect(&d).is_none());
        fs::write(d.join("minecraftinstance.json"), "{}").unwrap();
        assert!(detect(&d).is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn copies_game_files_and_leaves_the_rest() {
        let root = tmp("copy");
        let d = prism(&root);
        let found = detect(&d).unwrap();
        let game = game_dir(&found);
        let pack = root.join("new-pack");
        fs::create_dir_all(&pack).unwrap();
        let list = items(&game);
        assert!(list.contains(&"mods".to_string()) && list.contains(&"options.txt".to_string()) && !list.iter().any(|i| i == "logs"));
        for i in &list {
            copy_item(&game, &pack, i).unwrap();
        }
        assert!(pack.join("mods/a.jar").is_file() && pack.join("mods/b.jar.disabled").is_file());
        assert!(pack.join("saves/World1/level.dat").is_file());
        assert_eq!(fs::read(pack.join("options.txt")).unwrap(), b"fov:90");
        assert!(!pack.join("logs").exists());
        // The original is untouched.
        assert!(game.join("mods/a.jar").is_file());
        assert!(copy_item(&game, &pack, "../instance.cfg").is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let root = tmp("link");
        let d = prism(&root);
        let secret = root.join("secret.txt");
        fs::write(&secret, "private").unwrap();
        std::os::unix::fs::symlink(&secret, d.join("minecraft/mods/evil.jar")).unwrap();
        std::os::unix::fs::symlink(&root, d.join("minecraft/config")).unwrap();
        let found = detect(&d).unwrap();
        let pack = root.join("p");
        fs::create_dir_all(&pack).unwrap();
        for i in items(&game_dir(&found)) {
            copy_item(&game_dir(&found), &pack, &i).unwrap();
        }
        assert!(!pack.join("mods/evil.jar").exists());
        assert!(!pack.join("config").exists());
        let _ = fs::remove_dir_all(root);
    }
}
