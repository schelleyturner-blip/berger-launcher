//! One set of game settings across packs: options, the server list and the resource packs you have switched on.
//! Everything is off until the person turns it on in Settings. Each switch is separate, and a pack can opt out.
//!
//! The idea is simple. Before a pack starts, take what the shared copy says. After it closes, give back what you changed.
//! The pack played most recently wins. Nothing is ever copied into a pack that cannot use it:
//! settings only replace settings the pack already has, and a resource pack is only switched on if its file is in that pack.
use crate::Result;
use std::{fs, path::Path};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Switches {
    pub options: bool,
    pub servers: bool,
    pub packs: bool,
}

impl Switches {
    pub fn any(&self) -> bool {
        self.options || self.servers || self.packs
    }
}

/// Settings that belong to one Minecraft version or one pack, so they are never shared.
const PRIVATE: [&str; 4] = ["version", "lastServer", "resourcePacks", "incompatibleResourcePacks"];

fn parse(text: &str) -> Vec<(String, String)> {
    text.lines().filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_owned(), v.to_owned())).collect()
}

fn render(lines: &[(String, String)]) -> String {
    lines.iter().map(|(k, v)| format!("{k}:{v}\n")).collect()
}

fn value<'a>(lines: &'a [(String, String)], key: &str) -> Option<&'a str> {
    lines.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn set(lines: &mut Vec<(String, String)>, key: &str, v: String) {
    match lines.iter_mut().find(|(k, _)| k == key) {
        Some(slot) => slot.1 = v,
        None => lines.push((key.to_owned(), v)),
    }
}

fn read(path: &Path) -> Vec<(String, String)> {
    fs::read_to_string(path).map(|t| parse(&t)).unwrap_or_default()
}

fn write(path: &Path, lines: &[(String, String)]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, render(lines))?;
    Ok(())
}

/// `["vanilla","file/Faithful.zip"]` to its entries. Anything that does not read as a list gives none.
fn pack_list(v: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(v.trim()).unwrap_or_default()
}

fn pack_value(list: &[String]) -> String {
    serde_json::to_string(list).unwrap_or_else(|_| "[]".into())
}

/// A resource pack entry that points at a file this pack does not have.
fn missing_here(entry: &str, pack: &Path) -> bool {
    entry.strip_prefix("file/").is_some_and(|f| !pack.join("resourcepacks").join(f).exists())
}

/// Before the game starts: take the shared copy.
pub fn pull(shared: &Path, pack: &Path, sw: Switches) -> Result<()> {
    let theirs = read(&shared.join("options.txt"));
    let own_path = pack.join("options.txt");
    let fresh = !own_path.exists();
    let mut own = read(&own_path);
    let mut changed = false;

    if sw.options {
        for (k, v) in &theirs {
            if PRIVATE.contains(&k.as_str()) {
                continue;
            }
            // A pack that already has options keeps its own list of keys: this version may not know the rest.
            if fresh || own.iter().any(|(o, _)| o == k) {
                set(&mut own, k, v.clone());
                changed = true;
            }
        }
    }
    if sw.packs {
        if let Some(list) = value(&theirs, "resourcePacks").map(pack_list) {
            let usable: Vec<String> = list.into_iter().filter(|e| !missing_here(e, pack)).collect();
            set(&mut own, "resourcePacks", pack_value(&usable));
            changed = true;
        }
    }
    if changed {
        write(&own_path, &own)?;
    }
    if sw.servers {
        let from = shared.join("servers.dat");
        if from.exists() {
            fs::copy(from, pack.join("servers.dat"))?;
        }
    }
    Ok(())
}

/// After the game closes: give back what changed.
pub fn push(shared: &Path, pack: &Path, sw: Switches) -> Result<()> {
    let own = read(&pack.join("options.txt"));
    let shared_path = shared.join("options.txt");
    let mut theirs = read(&shared_path);
    let mut changed = false;

    if sw.options {
        for (k, v) in &own {
            if !PRIVATE.contains(&k.as_str()) {
                set(&mut theirs, k, v.clone());
                changed = true;
            }
        }
    }
    if sw.packs {
        if let Some(mine) = value(&own, "resourcePacks").map(pack_list) {
            // Entries this pack cannot show stay in the shared list, at the bottom, so another pack still gets them.
            let kept: Vec<String> = value(&theirs, "resourcePacks").map(pack_list).unwrap_or_default().into_iter().filter(|e| missing_here(e, pack) && !mine.contains(e)).collect();
            let all: Vec<String> = kept.into_iter().chain(mine).collect();
            set(&mut theirs, "resourcePacks", pack_value(&all));
            changed = true;
        }
    }
    if changed {
        write(&shared_path, &theirs)?;
    }
    if sw.servers {
        let from = pack.join("servers.dat");
        if from.exists() {
            fs::create_dir_all(shared)?;
            fs::copy(from, shared.join("servers.dat"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("berger-gs-{name}-{}", crate::auth::now()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    const ALL: Switches = Switches { options: true, servers: true, packs: true };

    #[test]
    fn options_only_replace_keys_the_pack_already_has() {
        let (s, p) = (tmp("a-shared"), tmp("a-pack"));
        fs::write(s.join("options.txt"), "version:3955\nfov:1.0\nrenderDistance:24\nnewThing:1\nlastServer:x\n").unwrap();
        fs::write(p.join("options.txt"), "version:4189\nfov:0.0\nrenderDistance:8\nlastServer:mine\n").unwrap();
        pull(&s, &p, Switches { options: true, ..Default::default() }).unwrap();
        let got = fs::read_to_string(p.join("options.txt")).unwrap();
        assert!(got.contains("fov:1.0") && got.contains("renderDistance:24"));
        assert!(got.contains("version:4189"), "data version is never shared");
        assert!(got.contains("lastServer:mine"));
        assert!(!got.contains("newThing"), "a pack does not take keys it never had");
    }

    #[test]
    fn a_brand_new_pack_gets_the_whole_shared_set_except_private_keys() {
        let (s, p) = (tmp("b-shared"), tmp("b-pack"));
        fs::write(s.join("options.txt"), "version:3955\nfov:1.0\nnewThing:1\n").unwrap();
        pull(&s, &p, ALL).unwrap();
        let got = fs::read_to_string(p.join("options.txt")).unwrap();
        assert!(got.contains("fov:1.0") && got.contains("newThing:1") && !got.contains("version"));
    }

    #[test]
    fn nothing_happens_with_every_switch_off() {
        let (s, p) = (tmp("c-shared"), tmp("c-pack"));
        fs::write(s.join("options.txt"), "fov:1.0\n").unwrap();
        fs::write(s.join("servers.dat"), b"x").unwrap();
        pull(&s, &p, Switches::default()).unwrap();
        push(&s, &p, Switches::default()).unwrap();
        assert!(!p.join("options.txt").exists() && !p.join("servers.dat").exists());
    }

    #[test]
    fn push_gives_back_changes_but_not_private_keys() {
        let (s, p) = (tmp("d-shared"), tmp("d-pack"));
        fs::write(s.join("options.txt"), "fov:0.0\n").unwrap();
        fs::write(p.join("options.txt"), "version:4189\nfov:1.0\nlastServer:mine\nresourcePacks:[\"vanilla\"]\n").unwrap();
        push(&s, &p, Switches { options: true, ..Default::default() }).unwrap();
        let got = fs::read_to_string(s.join("options.txt")).unwrap();
        assert!(got.contains("fov:1.0") && !got.contains("version") && !got.contains("lastServer") && !got.contains("resourcePacks"));
    }

    #[test]
    fn resource_packs_are_only_switched_on_when_the_pack_has_the_file() {
        let (s, p) = (tmp("e-shared"), tmp("e-pack"));
        fs::write(s.join("options.txt"), "resourcePacks:[\"vanilla\",\"file/Have.zip\",\"file/Lack.zip\"]\n").unwrap();
        fs::create_dir_all(p.join("resourcepacks")).unwrap();
        fs::write(p.join("resourcepacks/Have.zip"), b"z").unwrap();
        fs::write(p.join("options.txt"), "fov:0.5\nresourcePacks:[\"vanilla\"]\n").unwrap();
        pull(&s, &p, Switches { packs: true, ..Default::default() }).unwrap();
        let got = fs::read_to_string(p.join("options.txt")).unwrap();
        assert!(got.contains("resourcePacks:[\"vanilla\",\"file/Have.zip\"]"), "{got}");
        // Giving back must not forget the pack this one cannot show.
        push(&s, &p, Switches { packs: true, ..Default::default() }).unwrap();
        let shared = fs::read_to_string(s.join("options.txt")).unwrap();
        assert!(shared.contains("file/Lack.zip") && shared.contains("file/Have.zip"), "{shared}");
    }

    #[test]
    fn the_server_list_travels_both_ways() {
        let (s, p) = (tmp("f-shared"), tmp("f-pack"));
        fs::write(p.join("servers.dat"), b"mine").unwrap();
        push(&s, &p, ALL).unwrap();
        assert_eq!(fs::read(s.join("servers.dat")).unwrap(), b"mine");
        let q = tmp("f-other");
        pull(&s, &q, ALL).unwrap();
        assert_eq!(fs::read(q.join("servers.dat")).unwrap(), b"mine");
    }
}
