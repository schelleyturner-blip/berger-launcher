//! Berger Launcher core. No UI code lives here, so it is easy to test.

pub mod instance;
pub mod modrinth;
pub mod mojang;
pub mod upgrade;

use std::path::PathBuf;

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

/// Where Berger keeps its data (instances, cache) on this computer.
pub fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("", "", "berger-launcher")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("berger-data"))
}

/// Everything the app needs, built once at startup.
pub struct Core {
    pub instances: instance::Store,
    pub modrinth: modrinth::Modrinth,
    pub mojang: mojang::Mojang,
}

impl Core {
    pub fn new() -> Result<Self> {
        let http = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
        Ok(Self {
            instances: instance::Store::open(data_dir().join("instances"))?,
            modrinth: modrinth::Modrinth::new(http.clone()),
            mojang: mojang::Mojang::new(http),
        })
    }
}
