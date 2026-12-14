//! Play a world or a saved server straight from Berger. The game's own quick play options open it on start-up,
//! so there is no menu to click through. Needs Minecraft 1.20 or newer.
use crate::{upgrade::servers, Error, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, time::UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "lowercase")]
pub enum Target {
    /// The world's folder name inside saves.
    World(String),
    /// A server address, "host" or "host:port".
    Server(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct World {
    /// Folder name, which is also what the game is told to open.
    pub name: String,
    /// Seconds since 1970 that the world was last saved.
    pub modified: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Server {
    pub name: String,
    pub address: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Places {
    pub worlds: Vec<World>,
    pub servers: Vec<Server>,
    /// Why Play buttons are not offered, if they are not.
    pub unsupported: Option<String>,
}

/// Worlds are folders in saves that hold a level.dat. Most recently played first.
pub fn worlds(pack: &Path) -> Vec<World> {
    let mut out: Vec<World> = fs::read_dir(pack.join("saves"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let level = e.path().join("level.dat");
            let m = fs::metadata(&level).ok()?;
            let modified = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
            Some(World { name: e.file_name().to_string_lossy().into_owned(), modified })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)));
    out
}

pub fn places(pack: &Path, mc_version: &str) -> Places {
    let unsupported = (!crate::framecost::bench::supports_quick_play(mc_version)).then(|| format!("Minecraft {mc_version} cannot open a world or server on start-up. This needs 1.20 or newer."));
    Places {
        worlds: worlds(pack),
        servers: servers::read_list(pack).into_iter().map(|s| Server { name: s.name, address: s.address }).collect(),
        unsupported,
    }
}

/// The game arguments for a target, after checking the target is real.
pub fn args(pack: &Path, mc_version: &str, target: &Target) -> Result<Vec<String>> {
    if !crate::framecost::bench::supports_quick_play(mc_version) {
        return Err(Error::Other(format!("Minecraft {mc_version} cannot open a world or server on start-up. This needs 1.20 or newer.")));
    }
    match target {
        Target::World(name) => {
            if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." || !pack.join("saves").join(name).join("level.dat").is_file() {
                return Err(Error::Other("That world is not in this pack.".into()));
            }
            Ok(vec!["--quickPlaySingleplayer".into(), name.clone()])
        }
        Target::Server(addr) => {
            let a = addr.trim();
            if a.is_empty() || a.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return Err(Error::Other("That server address is not valid.".into()));
            }
            Ok(vec!["--quickPlayMultiplayer".into(), a.to_owned()])
        }
    }
}

const LAST_FILE: &str = "quickplay.json";
static LAST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The last world or server Berger opened a pack into, and when.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Last {
    pub kind: String,
    pub name: String,
    /// Seconds since 1970.
    pub at: u64,
}

fn load_last(root: &Path) -> std::collections::HashMap<String, Last> {
    fs::read(root.join(LAST_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn last_for(root: &Path, pack_id: &str) -> Option<Last> {
    load_last(root).remove(pack_id)
}

/// Remembers what a pack was opened into. Failing to write is not worth stopping the game for.
pub fn remember(root: &Path, pack_id: &str, target: &Target, now: u64) {
    let _g = LAST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut all = load_last(root);
    let (kind, name) = match target {
        Target::World(n) => ("world", n),
        Target::Server(a) => ("server", a),
    };
    all.insert(pack_id.to_owned(), Last { kind: kind.into(), name: name.clone(), at: now });
    if let Ok(b) = serde_json::to_vec(&all) {
        let tmp = root.join("quickplay.json.tmp");
        if fs::write(&tmp, b).is_ok() {
            let _ = fs::rename(&tmp, root.join(LAST_FILE));
        }
    }
}

/// Where "jump back in" takes a pack.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Resume {
    /// "world", "server", or "pack" when there is nothing to jump into and the pack just starts.
    pub kind: String,
    /// The world's folder name or the server's address. Empty for "pack".
    pub name: String,
    /// What to show: the world's name or the server's saved name.
    pub label: String,
}

/// A server wins when Berger opened it more recently than any world was saved. A world played through the game's own menu
/// saves later than the record, so it wins then. Needs Minecraft 1.20 or newer, otherwise the pack just starts.
pub fn resume(pack: &Path, mc_version: &str, last: Option<&Last>) -> Resume {
    let none = Resume { kind: "pack".into(), name: String::new(), label: String::new() };
    if !crate::framecost::bench::supports_quick_play(mc_version) {
        return none;
    }
    let world = worlds(pack).into_iter().next();
    let server = last
        .filter(|l| l.kind == "server")
        .and_then(|l| servers::read_list(pack).into_iter().find(|s| s.address == l.name).map(|s| (s, l.at)));
    match (world, server) {
        (Some(w), Some((_, at))) if w.modified > at => Resume { kind: "world".into(), label: w.name.clone(), name: w.name },
        (_, Some((s, _))) => Resume { kind: "server".into(), label: s.name, name: s.address },
        (Some(w), None) => Resume { kind: "world".into(), label: w.name.clone(), name: w.name },
        (None, None) => none,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(tag: &str) -> std::path::PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("berger-qp-{tag}-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&p);
        for w in ["Old World", "New World"] {
            fs::create_dir_all(p.join("saves").join(w)).unwrap();
            fs::write(p.join("saves").join(w).join("level.dat"), b"x").unwrap();
        }
        fs::create_dir_all(p.join("saves/Not A World")).unwrap();
        fs::File::options().write(true).open(p.join("saves/Old World/level.dat")).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000)).unwrap();
        fs::File::options().write(true).open(p.join("saves/New World/level.dat")).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(2_000)).unwrap();
        p
    }

    #[test]
    fn worlds_are_folders_with_a_level_file_newest_first() {
        let p = pack("list");
        let w = worlds(&p);
        assert_eq!(w.iter().map(|w| (w.name.as_str(), w.modified)).collect::<Vec<_>>(), [("New World", 2000), ("Old World", 1000)]);
        assert!(worlds(&p.join("nothing")).is_empty());
    }

    #[test]
    fn places_say_when_the_version_is_too_old() {
        let p = pack("places");
        assert!(places(&p, "1.21.1").unsupported.is_none());
        assert!(places(&p, "1.19.4").unsupported.unwrap().contains("1.20 or newer"));
        assert_eq!(places(&p, "1.21.1").worlds.len(), 2);
    }

    #[test]
    fn a_world_target_must_be_a_real_world_in_this_pack() {
        let p = pack("world");
        assert_eq!(args(&p, "1.21.1", &Target::World("New World".into())).unwrap(), ["--quickPlaySingleplayer", "New World"]);
        for bad in ["", "..", ".", "../New World", "New World/..", "Not A World", "Missing", "a\\b"] {
            assert!(args(&p, "1.21.1", &Target::World(bad.into())).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_server_target_must_look_like_an_address() {
        let p = pack("server");
        assert_eq!(args(&p, "1.21.1", &Target::Server(" play.example.net:25570 ".into())).unwrap(), ["--quickPlayMultiplayer", "play.example.net:25570"]);
        for bad in ["", "   ", "two words", "a\nb", "a\u{0}b"] {
            assert!(args(&p, "1.21.1", &Target::Server(bad.into())).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn jump_back_picks_the_newest_of_the_world_and_the_server() {
        let p = pack("resume");
        let root = std::env::temp_dir().join(format!("berger-qp-root-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let raw = crate::upgrade::nbt::build::compound("", vec![crate::upgrade::nbt::build::list_of_compounds("servers", vec![vec![crate::upgrade::nbt::build::text("name", "Home"), crate::upgrade::nbt::build::text("ip", "play.example.com")]])]);
        fs::write(p.join("servers.dat"), raw).unwrap();
        // Nothing remembered: the newest world.
        assert_eq!(resume(&p, "1.21.1", None), Resume { kind: "world".into(), name: "New World".into(), label: "New World".into() });
        // The server was joined after the newest world was saved (2000).
        remember(&root, "p", &Target::Server("play.example.com".into()), 3000);
        let last = last_for(&root, "p");
        assert_eq!(resume(&p, "1.21.1", last.as_ref()).kind, "server");
        assert_eq!(resume(&p, "1.21.1", last.as_ref()).label, "Home");
        // The world was saved later, say through the game's own menu.
        remember(&root, "p", &Target::Server("play.example.com".into()), 1500);
        assert_eq!(resume(&p, "1.21.1", last_for(&root, "p").as_ref()).kind, "world");
        // A server that is no longer in the list is not offered.
        remember(&root, "p", &Target::Server("gone.example.com".into()), 9000);
        assert_eq!(resume(&p, "1.21.1", last_for(&root, "p").as_ref()).kind, "world");
        // Old versions and empty packs just start.
        assert_eq!(resume(&p, "1.19.4", None).kind, "pack");
        assert_eq!(resume(&p.join("nothing"), "1.21.1", None).kind, "pack");
        assert!(last_for(&root, "other").is_none());
    }

    #[test]
    fn old_versions_are_refused_with_the_reason() {
        let p = pack("old");
        let e = args(&p, "1.19.2", &Target::World("New World".into())).unwrap_err().to_string();
        assert!(e.contains("1.20 or newer"), "{e}");
        assert!(args(&p, "1.20", &Target::World("New World".into())).is_ok());
        assert!(args(&p, "1.20.1", &Target::Server("x".into())).is_ok());
    }

    #[test]
    fn a_target_is_read_from_the_ui_shape() {
        let t: Target = serde_json::from_str(r#"{"kind":"world","name":"New World"}"#).unwrap();
        assert_eq!(t, Target::World("New World".into()));
        let t: Target = serde_json::from_str(r#"{"kind":"server","name":"a.b"}"#).unwrap();
        assert_eq!(t, Target::Server("a.b".into()));
    }
}
