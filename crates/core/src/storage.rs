//! Where Berger's disk space goes, drawn as a tree on the Storage screen: each pack and what is inside it (worlds, mods,
//! backups and so on), the game files every pack shares, and Java. It only looks. Nothing here deletes anything.
use crate::{layout::Dirs, usage::dir_size};
use serde::Serialize;
use std::{collections::HashMap, fs, path::Path};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Node {
    pub name: String,
    /// "pack", "world", "mods", "backups", "shared" and so on. The screen picks an icon and colour from it.
    pub kind: String,
    pub bytes: u64,
    /// The pack's id, for a pack, so the screen can open it.
    pub id: Option<String>,
    /// True for a folder that is a link to one shared with other packs. It is counted once, where it really lives.
    pub shared: bool,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Report {
    pub total: u64,
    pub root: String,
    /// Space left on the drive Berger's data sits on, and the drive's size.
    pub free: Option<u64>,
    pub disk: Option<u64>,
    pub groups: Vec<Node>,
}

fn node(name: impl Into<String>, kind: &str, bytes: u64, children: Vec<Node>) -> Node {
    Node { name: name.into(), kind: kind.into(), bytes, id: None, shared: false, children }
}

fn size_of(path: &Path) -> u64 {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => dir_size(path),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

fn sorted(mut v: Vec<Node>) -> Vec<Node> {
    v.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.name.cmp(&b.name)));
    v
}

/// Every entry of a folder as a node of the given kind, biggest first.
fn entries(dir: &Path, kind: &str) -> Vec<Node> {
    sorted(fs::read_dir(dir).into_iter().flatten().flatten().map(|e| node(e.file_name().to_string_lossy().into_owned(), kind, size_of(&e.path()), vec![])).collect())
}

/// The biggest few entries, and one line for all the rest, so a folder of hundreds of mods stays readable.
fn biggest(dir: &Path, kind: &str, keep: usize) -> Vec<Node> {
    let all = entries(dir, kind);
    if all.len() <= keep + 1 {
        return all;
    }
    let rest = &all[keep..];
    let tail = node(format!("{} smaller ones", rest.len()), kind, rest.iter().map(|n| n.bytes).sum(), vec![]);
    let mut out = all[..keep].to_vec();
    out.push(tail);
    out
}

fn category(folder: &str) -> (&'static str, &'static str) {
    match folder {
        "saves" => ("Worlds", "worlds"),
        "mods" => ("Mods", "mods"),
        "resourcepacks" => ("Resource packs", "resourcepacks"),
        "shaderpacks" => ("Shaders", "shaderpacks"),
        "screenshots" => ("Screenshots", "screenshots"),
        "backups" => ("Backups", "backups"),
        "logs" | "crash-reports" => ("Logs and crash reports", "logs"),
        "config" => ("Mod settings", "config"),
        _ => ("", "other"),
    }
}

fn pack_node(dir: &Path, id: &str, name: &str) -> Node {
    let mut cats: Vec<Node> = vec![];
    let mut other_bytes = 0;
    let mut logs: Option<Node> = None;
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let folder = e.file_name().to_string_lossy().into_owned();
        let (label, kind) = category(&folder);
        if !p.is_dir() && !is_link(&p) || kind == "other" {
            other_bytes += size_of(&p);
            continue;
        }
        let children = match kind {
            _ if is_link(&p) => vec![],
            "worlds" => entries(&p, "world"),
            "backups" => entries(&p, "backup"),
            "mods" | "resourcepacks" | "shaderpacks" => biggest(&p, kind, 6),
            _ => vec![],
        };
        let mut n = node(label, kind, size_of(&p), children);
        n.shared = is_link(&p);
        if kind == "logs" {
            // logs and crash-reports are two folders but one idea
            match logs.as_mut() {
                Some(l) => l.bytes += n.bytes,
                None => logs = Some(n),
            }
        } else {
            cats.push(n);
        }
    }
    cats.extend(logs);
    if other_bytes > 0 {
        cats.push(node("Everything else", "other", other_bytes, vec![]));
    }
    let cats = sorted(cats);
    let mut n = node(name, "pack", cats.iter().map(|c| c.bytes).sum(), cats);
    n.id = Some(id.to_owned());
    n
}

fn shared_group(dirs: &Dirs) -> Vec<Node> {
    let parts = [("Game versions", dirs.versions()), ("Libraries", dirs.libraries()), ("Game assets (sounds and textures)", dirs.assets())];
    let kids: Vec<Node> = parts.iter().map(|(n, p)| node(*n, "shared", size_of(p), vec![])).filter(|n| n.bytes > 0).collect();
    let mut out = vec![];
    if !kids.is_empty() {
        let kids = sorted(kids);
        out.push(node("Game files all packs share", "shared", kids.iter().map(|k| k.bytes).sum(), kids));
    }
    let java = entries(&dirs.java(), "java");
    if !java.is_empty() {
        out.push(node("Java", "java", java.iter().map(|k| k.bytes).sum(), java));
    }
    out
}

/// Space free on the drive that holds `path`, with that drive's size.
fn drive_of(path: &Path) -> (Option<u64>, Option<u64>) {
    let norm = |p: &Path| p.to_string_lossy().replace('\\', "/").to_lowercase();
    let here = norm(path);
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let best = disks.iter().filter(|d| here.starts_with(&norm(d.mount_point()))).max_by_key(|d| norm(d.mount_point()).len());
    match best {
        Some(d) => (Some(d.available_space()), Some(d.total_space())),
        None => (None, None),
    }
}

pub fn scan(dirs: &Dirs, names: &HashMap<String, String>) -> Report {
    let mut groups: Vec<Node> = fs::read_dir(dirs.profiles())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let name = names.get(&id).cloned().unwrap_or_else(|| id.clone());
            pack_node(&e.path(), &id, &name)
        })
        .collect();
    groups.extend(shared_group(dirs));
    let other: u64 = fs::read_dir(&dirs.root).into_iter().flatten().flatten().filter(|e| !matches!(e.file_name().to_str(), Some("profiles" | "meta"))).map(|e| size_of(&e.path())).sum();
    if other > 0 {
        groups.push(node("Berger's own data", "other", other, vec![]));
    }
    let groups = sorted(groups);
    let (free, disk) = drive_of(&dirs.root);
    Report { total: groups.iter().map(|g| g.bytes).sum(), root: dirs.root.to_string_lossy().into_owned(), free, disk, groups }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(p: &Path, n: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![0u8; n]).unwrap();
    }

    #[test]
    fn sizes_add_up_from_worlds_to_the_total() {
        let root = std::env::temp_dir().join(format!("berger-storage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dirs = Dirs::new(root.clone());
        let pack = dirs.profiles().join("abc");
        put(&pack.join("saves/Big World/region/r.0.0.mca"), 5000);
        put(&pack.join("saves/Small World/level.dat"), 100);
        for i in 0..9 {
            put(&pack.join(format!("mods/m{i}.jar")), 100 * (i + 1));
        }
        put(&pack.join("backups/b1.zip"), 700);
        put(&pack.join("options.txt"), 30);
        put(&dirs.libraries().join("a.jar"), 2000);
        put(&dirs.java().join("jdk-21/bin/java"), 400);
        put(&root.join("sessions.json"), 20);
        let names = HashMap::from([("abc".to_string(), "Survival".to_string())]);
        let r = scan(&dirs, &names);

        let p = r.groups.iter().find(|g| g.kind == "pack").unwrap();
        assert_eq!((p.name.as_str(), p.id.as_deref(), p.bytes), ("Survival", Some("abc"), 5000 + 100 + 4500 + 700 + 30));
        // Worlds are listed one by one, biggest first.
        let worlds = p.children.iter().find(|c| c.kind == "worlds").unwrap();
        assert_eq!(worlds.children.iter().map(|w| (w.name.as_str(), w.bytes)).collect::<Vec<_>>(), [("Big World", 5000), ("Small World", 100)]);
        // Nine mods: the six biggest, then one line for the other three.
        let mods = p.children.iter().find(|c| c.kind == "mods").unwrap();
        assert_eq!(mods.children.len(), 7);
        assert_eq!(mods.children[6].name, "3 smaller ones");
        assert_eq!(mods.children.iter().map(|m| m.bytes).sum::<u64>(), mods.bytes);
        assert_eq!(p.children.last().map(|c| c.name.as_str()), Some("Everything else"));
        // Children never add up to more than their parent.
        for c in &p.children {
            assert!(c.children.iter().map(|k| k.bytes).sum::<u64>() <= c.bytes);
        }
        assert!(r.groups.iter().any(|g| g.name == "Java" && g.bytes == 400));
        assert!(r.groups.iter().any(|g| g.name == "Berger's own data" && g.bytes == 20));
        assert_eq!(r.total, r.groups.iter().map(|g| g.bytes).sum::<u64>());
        // Biggest group first.
        assert!(r.groups.windows(2).all(|w| w[0].bytes >= w[1].bytes));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn an_empty_data_folder_is_an_empty_report() {
        let root = std::env::temp_dir().join(format!("berger-storage-empty-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let r = scan(&Dirs::new(root.clone()), &HashMap::new());
        assert_eq!((r.total, r.groups.len()), (0, 0));
        let _ = fs::remove_dir_all(root);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_shared_folder_is_marked_and_not_counted_twice() {
        let root = std::env::temp_dir().join(format!("berger-storage-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let dirs = Dirs::new(root.clone());
        let shared = root.join("shared-mods");
        put(&shared.join("a.jar"), 900);
        let pack = dirs.profiles().join("p");
        fs::create_dir_all(&pack).unwrap();
        std::os::unix::fs::symlink(&shared, pack.join("mods")).unwrap();
        let r = scan(&dirs, &HashMap::new());
        let p = r.groups.iter().find(|g| g.kind == "pack").unwrap();
        assert!(p.children.iter().any(|c| c.kind == "mods" && c.shared && c.children.is_empty()));
        assert_eq!(p.bytes, 0);
        let _ = fs::remove_dir_all(root);
    }
}
