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

    pub fn delete(&self, id: &str) -> Result<()> {
        fs::remove_dir_all(self.dir(id)?)?;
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
