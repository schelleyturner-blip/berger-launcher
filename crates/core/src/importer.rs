//! Bring packs over from other launchers: Prism and MultiMC instances, CurseForge app instances, and Modrinth App profiles.
//! Reading only. The original folder is never changed or deleted.
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Found {
    /// "Prism / MultiMC", "CurseForge app" or "Modrinth App"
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

/// Where the Modrinth App keeps its data. Its profiles are in a `profiles` folder inside, and a database lists them.
pub fn modrinth_roots() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut v = vec![];
    if let Some(c) = env("THESEUS_CONFIG_DIR") {
        v.push(c);
    }
    if let Some(a) = env("APPDATA") {
        v.push(a.join("ModrinthApp"));
        v.push(a.join("com.modrinth.theseus"));
    }
    if let Some(x) = env("XDG_DATA_HOME") {
        v.push(x.join("ModrinthApp"));
    }
    if let Some(h) = env("USERPROFILE").or_else(|| env("HOME")) {
        v.push(h.join(".local/share/ModrinthApp"));
        v.push(h.join("Library/Application Support/ModrinthApp"));
    }
    v.dedup();
    v
}

/// Everything Berger can find in the usual places: Prism, MultiMC, CurseForge and the Modrinth App.
pub fn scan_all() -> Vec<Found> {
    let mut out = scan(&default_roots());
    for r in modrinth_roots() {
        for f in scan_modrinth(&r) {
            if !out.iter().any(|o| o.path == f.path) {
                out.push(f);
            }
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

/// Look inside a folder the person chose. It can be one instance, a launcher's instances folder, or a launcher's whole data
/// folder (like the Modrinth App's), and Berger lists every instance it finds so one can be picked.
pub fn scan_folder(dir: &Path) -> Vec<Found> {
    let mut out: Vec<Found> = vec![];
    let mut add = |fs: Vec<Found>| {
        for f in fs {
            if !out.iter().any(|o| o.path == f.path) {
                out.push(f);
            }
        }
    };
    add(detect(dir).into_iter().collect());
    add(scan(&[dir.to_owned()]));
    add(scan_modrinth(dir));
    for sub in ["instances", "Instances", "minecraft/Instances", "profiles"] {
        let d = dir.join(sub);
        if d.is_dir() {
            add(scan(&[d]));
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

/// One profile row from the Modrinth App's database: (folder name, display name, Minecraft version, loader).
type MrRow = (String, String, String, String);

fn mr_loader(s: &str) -> &'static str {
    match s.to_lowercase().as_str() {
        "fabric" => "fabric",
        "quilt" => "quilt",
        "forge" => "forge",
        "neoforge" => "neoforge",
        _ => "vanilla",
    }
}

/// Reads the profile list from `app.db`. A copy is read, because the Modrinth App may have the original open.
fn modrinth_db_rows(app_dir: &Path) -> Vec<MrRow> {
    let db = app_dir.join("app.db");
    if !db.is_file() {
        return vec![];
    }
    let tmp = std::env::temp_dir().join(format!("berger-mrdb-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    if fs::create_dir_all(&tmp).is_err() {
        return vec![];
    }
    for name in ["app.db", "app.db-wal", "app.db-shm"] {
        let from = app_dir.join(name);
        if from.is_file() {
            let _ = fs::copy(&from, tmp.join(name));
        }
    }
    let rows = (|| -> Option<Vec<MrRow>> {
        let conn = rusqlite::Connection::open(tmp.join("app.db")).ok()?;
        let mut stmt = conn.prepare("SELECT * FROM profiles").ok()?;
        let cols: Vec<String> = stmt.column_names().iter().map(|c| c.to_lowercase()).collect();
        let at = |names: &[&str]| names.iter().find_map(|n| cols.iter().position(|c| c == n));
        let (p, n, g, l) = (at(&["path"])?, at(&["name"]), at(&["game_version"])?, at(&["mod_loader", "loader"]));
        let mapped = stmt
            .query_map([], |r| {
                let get = |i: usize| r.get::<_, Option<String>>(i).ok().flatten().unwrap_or_default();
                Ok((get(p), n.map(get).unwrap_or_default(), get(g), l.map(get).unwrap_or_default()))
            })
            .ok()?;
        Some(mapped.flatten().collect())
    })();
    let _ = fs::remove_dir_all(&tmp);
    rows.unwrap_or_default()
}

/// Profiles older Modrinth App versions kept in `profile.json` inside each profile folder.
fn modrinth_legacy(dir: &Path) -> Option<MrRow> {
    let v: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("profile.json")).ok()?).ok()?;
    let m = v.get("metadata")?;
    let mc = m.get("game_version")?.as_str()?.to_owned();
    let loader = m.get("loader").and_then(|l| l.as_str()).unwrap_or("vanilla").to_owned();
    let name = m.get("name").and_then(|n| n.as_str()).map(str::to_owned).or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))?;
    Some((dir.file_name()?.to_string_lossy().into_owned(), name, mc, loader))
}

fn modrinth_found(profiles: &Path, row: &MrRow) -> Option<Found> {
    let dir = profiles.join(&row.0);
    if row.0.is_empty() || row.0.contains(['/', '\\']) || row.0 == ".." || !dir.is_dir() || row.2.is_empty() {
        return None;
    }
    let name = if row.1.trim().is_empty() { row.0.clone() } else { row.1.clone() };
    Some(Found { source: "Modrinth App".into(), name, path: dir.clone(), mc_version: row.2.clone(), loader: mr_loader(&row.3).into(), mods: count_mods(&dir) })
}

/// Every Modrinth App profile under a data folder (the one that has `app.db` and `profiles`).
pub fn scan_modrinth(app_dir: &Path) -> Vec<Found> {
    let profiles = app_dir.join("profiles");
    if !profiles.is_dir() {
        return vec![];
    }
    let mut out: Vec<Found> = modrinth_db_rows(app_dir).iter().filter_map(|r| modrinth_found(&profiles, r)).collect();
    for e in fs::read_dir(&profiles).into_iter().flatten().flatten() {
        if out.iter().any(|f| f.path == e.path()) {
            continue;
        }
        if let Some(f) = modrinth_legacy(&e.path()).and_then(|r| modrinth_found(&profiles, &r)) {
            out.push(f);
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

/// Is this folder one Modrinth App profile? It lives in `<app data>/profiles/<name>`.
fn detect_modrinth(dir: &Path) -> Option<Found> {
    let profiles = dir.parent()?;
    if profiles.file_name()? != "profiles" {
        return None;
    }
    let app = profiles.parent()?;
    let me = dir.file_name()?.to_string_lossy().into_owned();
    modrinth_db_rows(app).iter().find(|r| r.0 == me).and_then(|r| modrinth_found(profiles, r)).or_else(|| modrinth_legacy(dir).and_then(|r| modrinth_found(profiles, &r)))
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
    detect_modrinth(dir)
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

    #[test]
    fn modrinth_app_profiles_are_found_from_its_database() {
        let app = tmp("mrapp");
        let pdir = app.join("profiles/Main Pack");
        fs::create_dir_all(pdir.join("mods")).unwrap();
        fs::write(pdir.join("mods/sodium.jar"), b"x").unwrap();
        fs::write(pdir.join("mods/old.jar.disabled"), b"x").unwrap();
        fs::create_dir_all(app.join("profiles/Gone")).unwrap();
        let conn = rusqlite::Connection::open(app.join("app.db")).unwrap();
        conn.execute("CREATE TABLE profiles (path TEXT PRIMARY KEY, name TEXT, game_version TEXT, mod_loader TEXT, mod_loader_version TEXT)", []).unwrap();
        conn.execute("INSERT INTO profiles VALUES ('Main Pack', 'My Main Pack', '1.21.1', 'fabric', '0.16.9')", []).unwrap();
        conn.execute("INSERT INTO profiles VALUES ('Missing', 'Not on disk', '1.20.1', 'forge', NULL)", []).unwrap();
        drop(conn);

        let found = scan_modrinth(&app);
        assert_eq!(found.len(), 1, "only profiles whose folder exists");
        let f = &found[0];
        assert_eq!((f.source.as_str(), f.name.as_str(), f.mc_version.as_str(), f.loader.as_str(), f.mods), ("Modrinth App", "My Main Pack", "1.21.1", "fabric", 2));
        assert_eq!(game_dir(f), pdir, "the game files are in the profile folder itself");

        // Picking the profile folder, the profiles folder, or the whole app folder all lead to it.
        assert_eq!(detect(&pdir).map(|f| f.name), Some("My Main Pack".to_owned()));
        assert_eq!(scan_folder(&pdir).len(), 1);
        assert_eq!(scan_folder(&app).len(), 1);
        assert_eq!(scan_folder(&app.join("profiles")).len(), 1);
        let _ = fs::remove_dir_all(app);
    }

    #[test]
    fn older_modrinth_profiles_with_a_json_file_are_found() {
        let app = tmp("mrold");
        let pdir = app.join("profiles/Old One");
        fs::create_dir_all(pdir.join("mods")).unwrap();
        fs::write(pdir.join("profile.json"), br#"{"metadata":{"name":"Old One","game_version":"1.19.2","loader":"forge"}}"#).unwrap();
        let found = scan_modrinth(&app);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].mc_version.as_str(), found[0].loader.as_str()), ("1.19.2", "forge"));
        let _ = fs::remove_dir_all(app);
    }
}
