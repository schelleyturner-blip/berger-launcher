use crate::{settings::Overrides, Error, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Instance {
    /// Folder name, built from the display name.
    pub id: String,
    pub name: String,
    /// "vanilla", "fabric", "forge", "neoforge" or "quilt"
    pub loader: String,
    pub mc_version: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Seconds since 1970.
    pub created: u64,
    /// True once the game files are downloaded.
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub loader_version: Option<String>,
    /// The version file to launch, like "fabric-loader-0.16.9-1.21.1" (or the plain Minecraft version).
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub overrides: Overrides,
    /// Seconds played, counted while the game runs.
    #[serde(default)]
    pub playtime_secs: u64,
    /// Seconds since 1970 of the last launch (0 if never).
    #[serde(default)]
    pub last_played: u64,
    /// Name of a shared mods folder this pack uses instead of its own.
    #[serde(default)]
    pub shared_mods: Option<String>,
    /// True when the pack has cover art (`cover.jpg` in its folder).
    #[serde(default)]
    pub cover: bool,
    /// Free text the person keeps about the pack.
    #[serde(default)]
    pub notes: String,
    /// Skip this pack when looking for mod updates to tell the person about.
    #[serde(default)]
    pub mute_updates: bool,
    /// This pack keeps its own game settings even when sharing is on.
    #[serde(default)]
    pub no_game_sync: bool,
    /// Set when the pack came from a shared pack code. Lets a newer code from the same person update it.
    #[serde(default)]
    pub link: Option<ShareLink>,
    /// Set once the person lets friends take updates from this pack.
    #[serde(default)]
    pub share_out: Option<ShareOut>,
}

/// What a pack remembers about the share codes it gave out.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ShareOut {
    pub id: String,
    pub rev: u32,
    /// The mod versions in the last code, so the number only goes up when something really changed.
    #[serde(default)]
    pub last: Vec<String>,
}

/// Where a pack came from, when it came from a friend's share code.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ShareLink {
    pub share_id: String,
    pub rev: u32,
    /// Whether this pack may take updates from that code. Off until the person turns it on.
    #[serde(default)]
    pub accept_updates: bool,
    /// The (project, version) pairs that code gave last time, so the next update can tell what the person changed since.
    #[serde(default)]
    pub base: Vec<(String, String)>,
}

/// Instances live as folders: `<root>/<id>/instance.json` plus the game folders.
pub struct Store {
    root: PathBuf,
}

/// The folders every pack gets, same as the Modrinth App.
pub const FOLDERS: [&str; 6] = ["mods", "resourcepacks", "shaderpacks", "saves", "config", "screenshots"];

/// "Survival+ 2" becomes "survival-2".
fn slug(name: &str) -> String {
    let s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// Point a pack's mods folder at a shared folder. On Windows this is a junction, which needs no admin rights.
pub fn link_mods(pack: &std::path::Path, shared: &std::path::Path) -> Result<()> {
    fs::create_dir_all(shared)?;
    let mods = pack.join("mods");
    fs::remove_dir(&mods).map_err(|_| Error::Other("This pack's mods folder is not empty, so it cannot be shared.".into()))?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(shared, &mods)?;
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "mklink", "/J"]).arg(&mods).arg(shared);
        crate::hide_window(&mut c);
        if !c.output()?.status.success() {
            let _ = fs::create_dir_all(&mods);
            return Err(Error::Other("Windows would not create the shared folder link.".into()));
        }
    }
    Ok(())
}

/// Pack ids come from the UI, so refuse anything that could point outside the profiles folder.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl Store {
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    pub fn dir(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(Error::Other(format!("Bad pack id: {id}")));
        }
        Ok(self.root.join(id))
    }

    pub fn create(&self, name: &str, loader: &str, mc_version: &str) -> Result<Instance> {
        let base = slug(name);
        if base.is_empty() {
            return Err(Error::Other("Give the pack a name using letters or numbers".into()));
        }
        // Find a free folder name: survival, survival-2, survival-3...
        let id = (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
            .find(|id| !self.root.join(id).exists())
            .unwrap();
        for f in FOLDERS {
            fs::create_dir_all(self.root.join(&id).join(f))?;
        }
        let inst = Instance {
            id,
            name: name.trim().into(),
            loader: loader.into(),
            mc_version: mc_version.into(),
            favorite: false,
            tags: vec![],
            created: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
            ready: false,
            loader_version: None,
            version_id: None,
            overrides: Overrides::default(),
            playtime_secs: 0,
            last_played: 0,
            shared_mods: None, cover: false, notes: String::new(), mute_updates: false, no_game_sync: false, link: None, share_out: None,
        };
        self.save(&inst)?;
        Ok(inst)
    }

    pub fn save(&self, inst: &Instance) -> Result<()> {
        fs::write(self.dir(&inst.id)?.join("instance.json"), serde_json::to_vec_pretty(inst)?)?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Instance> {
        Ok(serde_json::from_slice(&fs::read(self.dir(id)?.join("instance.json"))?)?)
    }

    /// All instances, favorites first, then newest first.
    pub fn list(&self) -> Result<Vec<Instance>> {
        let mut all: Vec<Instance> = fs::read_dir(&self.root)?
            .filter_map(|e| e.ok())
            .filter_map(|e| fs::read(e.path().join("instance.json")).ok())
            .filter_map(|b| serde_json::from_slice(&b).ok())
            .collect();
        all.sort_by(|a, b| b.favorite.cmp(&a.favorite).then(b.created.cmp(&a.created)));
        Ok(all)
    }

    pub fn set_favorite(&self, id: &str, favorite: bool) -> Result<()> {
        let mut inst = self.get(id)?;
        inst.favorite = favorite;
        self.save(&inst)
    }

    pub fn set_overrides(&self, id: &str, o: Overrides) -> Result<()> {
        let mut inst = self.get(id)?;
        inst.overrides = o;
        self.save(&inst)
    }

    /// Tags are short lowercase words. Blank and repeated ones are dropped.
    pub fn set_tags(&self, id: &str, tags: Vec<String>) -> Result<()> {
        let mut clean: Vec<String> = vec![];
        for t in tags.iter().map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()) {
            let t: String = t.chars().take(24).collect();
            if !clean.contains(&t) {
                clean.push(t);
            }
        }
        clean.truncate(12);
        let mut inst = self.get(id)?;
        inst.tags = clean;
        self.save(&inst)
    }

    /// The name shown in the app. The folder name stays the same, so nothing on disk moves.
    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.contains(char::is_control) {
            return Err(Error::Other("A pack name needs 1 to 60 characters.".into()));
        }
        let mut inst = self.get(id)?;
        inst.name = name.into();
        self.save(&inst)
    }

    pub fn set_notes(&self, id: &str, notes: &str) -> Result<()> {
        let mut inst = self.get(id)?;
        inst.notes = notes.chars().take(2000).collect();
        self.save(&inst)
    }

    pub fn set_mute_updates(&self, id: &str, mute: bool) -> Result<()> {
        let mut inst = self.get(id)?;
        inst.mute_updates = mute;
        self.save(&inst)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.dir(id)?;
        // If the mods folder is a link to a shared folder, remove only the link, never the shared files.
        let mods = dir.join("mods");
        if fs::symlink_metadata(&mods).is_ok_and(|m| m.file_type().is_symlink()) || self.get(id).is_ok_and(|i| i.shared_mods.is_some()) {
            let _ = fs::remove_file(&mods).or_else(|_| fs::remove_dir(&mods));
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    /// (filename, sha1) for every enabled jar in the pack's mods folder.
    pub fn mod_hashes(&self, id: &str) -> Result<Vec<(String, String)>> {
        let mut out = vec![];
        for e in fs::read_dir(self.dir(id)?.join("mods"))?.filter_map(|e| e.ok()) {
            let path = e.path();
            if path.extension().is_some_and(|x| x == "jar") {
                let name = e.file_name().to_string_lossy().into_owned();
                out.push((name, crate::modrinth::sha1_hex(&fs::read(&path)?)));
            }
        }
        out.sort();
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(tag: &str) -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("berger-inst-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        (Store::open(dir.clone()).unwrap(), dir)
    }

    #[test]
    fn rename_notes_and_mute() {
        let (s, dir) = store("edit");
        let a = s.create("Survival", "fabric", "1.21.1").unwrap();
        s.rename(&a.id, "  Survival Reborn ").unwrap();
        s.set_notes(&a.id, &"x".repeat(3000)).unwrap();
        s.set_mute_updates(&a.id, true).unwrap();
        let got = s.get(&a.id).unwrap();
        assert_eq!((got.name.as_str(), got.id.as_str(), got.notes.len(), got.mute_updates), ("Survival Reborn", "survival", 2000, true));
        assert!(s.rename(&a.id, "   ").is_err());
        assert!(s.rename(&a.id, &"n".repeat(61)).is_err());
        assert!(s.rename(&a.id, "a\u{7}b").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn slugs_are_clean() {
        assert_eq!(slug("Survival+ 2"), "survival-2");
        assert_eq!(slug("  !!  "), "");
    }

    #[test]
    fn ids_cannot_escape_the_folder() {
        assert!(valid_id("survival-2"));
        assert!(!valid_id("../x"));
        assert!(!valid_id("a/b"));
        assert!(!valid_id(""));
        let (s, dir) = store("esc");
        assert!(s.dir("..").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn create_makes_the_modrinth_style_folders() {
        let (s, dir) = store("create");
        let a = s.create("Survival+", "fabric", "1.21.1").unwrap();
        for f in FOLDERS {
            assert!(dir.join("survival").join(f).is_dir(), "{f}");
        }
        assert!(!a.ready);
        let b = s.create("Survival+", "fabric", "1.21.4").unwrap();
        assert_eq!((a.id.as_str(), b.id.as_str()), ("survival", "survival-2"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn list_favorite_overrides_delete() {
        let (s, dir) = store("list");
        s.create("A", "fabric", "1.21.1").unwrap();
        s.create("B", "fabric", "1.21.1").unwrap();
        s.set_favorite("b", true).unwrap();
        assert_eq!(s.list().unwrap()[0].id, "b");
        s.set_overrides("a", Overrides { memory_mb: Some(6000), ..Default::default() }).unwrap();
        assert_eq!(s.get("a").unwrap().overrides.memory_mb, Some(6000));
        s.delete("a").unwrap();
        assert_eq!(s.list().unwrap().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn empty_name_is_rejected() {
        let (s, dir) = store("empty");
        assert!(s.create("  ", "fabric", "1.21.1").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn old_instance_files_still_load() {
        let i: Instance = serde_json::from_str(r#"{"id":"x","name":"X","loader":"fabric","mc_version":"1.21.1","created":1}"#).unwrap();
        assert!(!i.ready && i.overrides == Overrides::default());
    }

    #[test]
    fn hashes_only_jars() {
        let (s, dir) = store("hash");
        let i = s.create("Hash Pack", "fabric", "1.21.1").unwrap();
        fs::write(dir.join(&i.id).join("mods/a.jar"), b"abc").unwrap();
        fs::write(dir.join(&i.id).join("mods/notes.txt"), b"hi").unwrap();
        assert_eq!(s.mod_hashes(&i.id).unwrap(), vec![("a.jar".to_string(), "a9993e364706816aba3e25717850c26c9cd0d89d".to_string())]);
        let _ = fs::remove_dir_all(dir);
    }
}
