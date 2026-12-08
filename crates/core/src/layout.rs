//! Where everything lives on disk. Mirrors the Modrinth App:
//!
//! ```text
//! <root>/settings.json
//! <root>/meta/{versions,libraries,assets,java}   shared by every pack
//! <root>/profiles/<pack>/{mods,resourcepacks,shaderpacks,saves,config,...}
//! ```
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Dirs {
    pub root: PathBuf,
}

impl Dirs {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
    pub fn profiles(&self) -> PathBuf {
        self.root.join("profiles")
    }
    pub fn meta(&self) -> PathBuf {
        self.root.join("meta")
    }
    pub fn versions(&self) -> PathBuf {
        self.meta().join("versions")
    }
    pub fn libraries(&self) -> PathBuf {
        self.meta().join("libraries")
    }
    pub fn assets(&self) -> PathBuf {
        self.meta().join("assets")
    }
    pub fn java(&self) -> PathBuf {
        self.meta().join("java")
    }
    pub fn settings_file(&self) -> PathBuf {
        self.root.join("settings.json")
    }
    /// Jar Audit's cache of registry answers and scans.
    /// The one folder for half-written files. Emptied every time the app starts, so a crash never leaves clutter.
    pub fn tmp(&self) -> PathBuf {
        self.root.join("berger-tmp")
    }

    pub fn audit_db(&self) -> PathBuf {
        self.root.join("audit.db")
    }
    /// `meta/versions/<id>/<id>.json`
    pub fn version_json(&self, id: &str) -> PathBuf {
        self.versions().join(id).join(format!("{id}.json"))
    }
    /// `meta/versions/<id>/<id>.jar`
    pub fn version_jar(&self, id: &str) -> PathBuf {
        self.versions().join(id).join(format!("{id}.jar"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_follow_the_layout() {
        let d = Dirs::new(PathBuf::from("/data"));
        assert_eq!(d.profiles(), PathBuf::from("/data/profiles"));
        assert_eq!(d.version_json("1.21.1"), PathBuf::from("/data/meta/versions/1.21.1/1.21.1.json"));
        assert_eq!(d.version_jar("1.21.1"), PathBuf::from("/data/meta/versions/1.21.1/1.21.1.jar"));
        assert_eq!(d.settings_file(), PathBuf::from("/data/settings.json"));
    }
}
