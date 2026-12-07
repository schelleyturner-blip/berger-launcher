use crate::{Error, Result};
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
}

/// Instances live as folders: `<root>/<id>/instance.json` plus a `mods` folder.
pub struct Store {
    root: PathBuf,
}

/// "Survival+ 2" becomes "survival-2".
fn slug(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

impl Store {
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    pub fn mods_dir(&self, id: &str) -> PathBuf {
        self.root.join(id).join("mods")
    }

    fn file(&self, id: &str) -> PathBuf {
        self.root.join(id).join("instance.json")
    }

    pub fn create(&self, name: &str, loader: &str, mc_version: &str) -> Result<Instance> {
        let base = slug(name);
        if base.is_empty() {
            return Err(Error::Other("Give the pack a name".into()));
        }
        // Find a free folder name: survival, survival-2, survival-3...
        let id = (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") })
            .find(|id| !self.root.join(id).exists())
            .unwrap();
        fs::create_dir_all(self.mods_dir(&id))?;
        let inst = Instance {
            id,
            name: name.trim().into(),
            loader: loader.into(),
            mc_version: mc_version.into(),
            favorite: false,
            tags: vec![],
            created: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        };
        self.save(&inst)?;
        Ok(inst)
    }

    pub fn save(&self, inst: &Instance) -> Result<()> {
        fs::write(self.file(&inst.id), serde_json::to_vec_pretty(inst)?)?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Instance> {
        Ok(serde_json::from_slice(&fs::read(self.file(id))?)?)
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

    pub fn delete(&self, id: &str) -> Result<()> {
        fs::remove_dir_all(self.root.join(id))?;
        Ok(())
    }

    /// (filename, sha1) for every jar in the pack's mods folder.
    pub fn mod_hashes(&self, id: &str) -> Result<Vec<(String, String)>> {
        let mut out = vec![];
        for e in fs::read_dir(self.mods_dir(id))?.filter_map(|e| e.ok()) {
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

    fn store() -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("berger-test-{}", std::process::id() as u128 * 1000 + rand_bit()));
        let _ = fs::remove_dir_all(&dir);
        (Store::open(dir.clone()).unwrap(), dir)
    }

    // Cheap uniqueness so parallel tests get separate folders.
    fn rand_bit() -> u128 {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().subsec_nanos() as u128
    }

    #[test]
    fn slugs_are_clean() {
        assert_eq!(slug("Survival+ 2"), "survival-2");
        assert_eq!(slug("  !!  "), "");
    }

    #[test]
    fn create_list_favorite_delete() {
        let (s, dir) = store();
        let a = s.create("Survival+", "fabric", "1.21.1").unwrap();
        let b = s.create("Survival+", "fabric", "1.21.4").unwrap();
        assert_eq!(a.id, "survival");
        assert_eq!(b.id, "survival-2");

        s.set_favorite("survival-2", true).unwrap();
        let list = s.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, "survival-2");

        s.delete("survival").unwrap();
        assert_eq!(s.list().unwrap().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn empty_name_is_rejected() {
        let (s, dir) = store();
        assert!(s.create("  ", "fabric", "1.21.1").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn hashes_only_jars() {
        let (s, dir) = store();
        let i = s.create("Hash Pack", "fabric", "1.21.1").unwrap();
        fs::write(s.mods_dir(&i.id).join("a.jar"), b"abc").unwrap();
        fs::write(s.mods_dir(&i.id).join("notes.txt"), b"hi").unwrap();
        let h = s.mod_hashes(&i.id).unwrap();
        assert_eq!(h, vec![("a.jar".to_string(), "a9993e364706816aba3e25717850c26c9cd0d89d".to_string())]);
        let _ = fs::remove_dir_all(dir);
    }
}
