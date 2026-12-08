//! Berger Launcher core. No UI code lives here, so it is easy to test.

pub mod content;
pub mod download;
pub mod game;
pub mod install;
pub mod instance;
pub mod java;
pub mod layout;
pub mod loader;
pub mod minecraft;
pub mod modrinth;
pub mod mojang;
pub mod settings;
pub mod upgrade;

use std::path::{Path, PathBuf};

/// One error type for the whole core. The UI only ever sees its text.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network: {0}")]
    Http(#[from] reqwest::Error),
    #[error("file: {0}")]
    Io(#[from] std::io::Error),
    #[error("data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// User agent sent to Modrinth. They ask for a unique one that names the app.
pub const USER_AGENT: &str = concat!(
    "schelleyturner-blip/berger-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (github.com/schelleyturner-blip/berger-launcher)"
);

/// Where Berger keeps its data (packs, game files, settings) on this computer.
pub fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "berger-launcher")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("berger-data"))
}

/// Everything the app needs, built once at startup.
pub struct Core {
    pub dirs: layout::Dirs,
    pub http: reqwest::Client,
    pub instances: instance::Store,
    pub modrinth: modrinth::Modrinth,
    pub mojang: mojang::Mojang,
    pub settings: settings::Store,
}

impl Core {
    pub fn new() -> Result<Self> {
        Self::at(data_dir())
    }

    pub fn at(root: PathBuf) -> Result<Self> {
        let dirs = layout::Dirs::new(root);
        // Packs used to live in "instances". Move them to "profiles" the first time.
        let old = dirs.root.join("instances");
        if old.is_dir() && !dirs.profiles().exists() {
            std::fs::rename(&old, dirs.profiles())?;
        }
        let http = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
        Ok(Self {
            instances: instance::Store::open(dirs.profiles())?,
            modrinth: modrinth::Modrinth::new(http.clone()),
            mojang: mojang::Mojang::new(http.clone()),
            settings: settings::Store::open(dirs.settings_file()),
            http,
            dirs,
        })
    }

    /// Download everything a pack needs, then mark it ready.
    pub async fn install_game(&self, id: &str, report: &download::Report) -> Result<()> {
        let mut inst = self.instances.get(id)?;
        let parallel = self.settings.get().max_downloads as usize;
        let done = game::install(&self.http, &self.dirs, &inst, parallel, report).await?;
        inst.version_id = Some(done.version_id);
        inst.loader_version = done.loader_version;
        inst.ready = true;
        self.instances.save(&inst)
    }

    /// Install a Modrinth project (and its required mods) into a pack.
    pub async fn install_project(&self, id: &str, project: &str, kind: content::Kind) -> Result<Vec<install::Record>> {
        let inst = self.instances.get(id)?;
        let dir = self.instances.dir(id)?;
        install::install_project(&self.modrinth, &self.http, &inst, &dir, project, kind).await
    }

    pub fn installed_projects(&self, id: &str) -> Result<Vec<String>> {
        Ok(install::installed_ids(&self.instances.dir(id)?))
    }

    pub fn add_files(&self, id: &str, paths: &[PathBuf]) -> Result<Vec<content::Added>> {
        Ok(content::add_many(&self.instances.dir(id)?, paths))
    }

    pub fn list_content(&self, id: &str, kind: content::Kind) -> Result<Vec<content::Item>> {
        content::list(&self.instances.dir(id)?, kind)
    }

    pub fn toggle_content(&self, id: &str, kind: content::Kind, name: &str) -> Result<String> {
        content::toggle(&self.instances.dir(id)?, kind, name)
    }

    pub fn remove_content(&self, id: &str, kind: content::Kind, name: &str) -> Result<()> {
        content::remove(&self.instances.dir(id)?, kind, name)
    }

    /// A folder inside a pack that the UI may open. `sub` must be one of the pack's own folders.
    pub fn pack_folder(&self, id: &str, sub: Option<&str>) -> Result<PathBuf> {
        let dir = self.instances.dir(id)?;
        match sub {
            None | Some("") => Ok(dir),
            Some(s) if instance::FOLDERS.contains(&s) => Ok(dir.join(s)),
            Some(s) => Err(Error::Other(format!("Unknown folder: {s}"))),
        }
    }

    pub fn root(&self) -> &Path {
        &self.dirs.root
    }

    /// Suggested memory for a pack, from how many mods it has and how much RAM this computer has.
    pub fn recommended_memory(&self, id: &str) -> Result<u32> {
        let mods = self.list_content(id, content::Kind::Mod)?.len();
        Ok(settings::recommended_memory_mb(mods, settings::total_memory_mb()))
    }
}

/// Open a folder in the system file manager.
pub fn open_path(p: &Path) -> Result<()> {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(program).arg(p).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_send<T: Send>(_: T) {}

    /// The app runs these on background threads. This fails to compile if one stops being thread-safe.
    #[test]
    fn async_operations_are_send() {
        let core = Core::at(std::env::temp_dir().join(format!("berger-core-{}", std::process::id()))).unwrap();
        let report = download::quiet();
        is_send(core.install_game("x", &report));
        is_send(core.install_project("x", "sodium", content::Kind::Mod));
        is_send(core.modrinth.search("q", "mod", None, None));
        is_send(core.mojang.manifest());
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[test]
    fn old_instances_folder_moves_to_profiles() {
        let root = std::env::temp_dir().join(format!("berger-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("instances/old-pack")).unwrap();
        let core = Core::at(root.clone()).unwrap();
        assert!(root.join("profiles/old-pack").is_dir());
        assert!(!root.join("instances").exists());
        let _ = std::fs::remove_dir_all(core.root());
    }

    #[test]
    fn only_known_folders_can_be_opened() {
        let root = std::env::temp_dir().join(format!("berger-fold-{}", std::process::id()));
        let core = Core::at(root.clone()).unwrap();
        core.instances.create("P", "fabric", "1.21.1").unwrap();
        assert!(core.pack_folder("p", Some("mods")).unwrap().ends_with("p/mods"));
        assert!(core.pack_folder("p", Some("../..")).is_err());
        assert!(core.pack_folder("../x", None).is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
