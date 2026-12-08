//! Which installed mod owns a class. Built from the jars in the pack: each jar's packages, its mod id, and its
//! display name. A package two jars both contain (a bundled library) belongs to nobody.
use crate::{audit::scan, install};
use std::{
    collections::HashMap,
    io::Read,
    path::Path,
};

const NESTED_MAX: u64 = 32 << 20;

#[derive(Debug, Clone)]
pub struct Owner {
    pub id: String,
    pub title: String,
    pub file: String,
}

#[derive(Debug, Default)]
pub struct Owners {
    pub mods: Vec<Owner>,
    /// Dotted package to the mod that owns it. `usize::MAX` marks a package several mods contain.
    packages: HashMap<String, usize>,
    ids: HashMap<String, usize>,
}

impl Owners {
    /// Read every enabled jar in the pack's mods folder.
    pub fn load(pack: &Path) -> Owners {
        let titles: HashMap<String, String> = install::load(pack).into_iter().map(|r| (r.file, r.title)).collect();
        let mut o = Owners::default();
        let mut files: Vec<_> = std::fs::read_dir(pack.join("mods")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".jar")).collect();
        files.sort_by_key(|e| e.file_name());
        for e in files {
            let file = e.file_name().to_string_lossy().into_owned();
            let Ok(f) = std::fs::File::open(e.path()) else { continue };
            let Ok(mut z) = zip::ZipArchive::new(f) else { continue };
            let (mut id, mut display, mut pkgs) = (None, None, vec![]);
            let mut nested: Vec<Vec<u8>> = vec![];
            for i in 0..z.len() {
                let Ok(mut entry) = z.by_index(i) else { continue };
                let name = entry.name().to_owned();
                let lower = name.to_lowercase();
                if lower == "fabric.mod.json" || lower == "quilt.mod.json" || lower == "meta-inf/mods.toml" || lower == "meta-inf/neoforge.mods.toml" {
                    let mut buf = vec![];
                    if entry.by_ref().take(1 << 20).read_to_end(&mut buf).is_ok() {
                        let loader = if lower.starts_with("fabric") { "fabric" } else if lower.starts_with("quilt") { "quilt" } else { "forge" };
                        if id.is_none() {
                            id = scan::mod_id(loader, &buf);
                        }
                        if display.is_none() && loader == "fabric" {
                            display = serde_json::from_slice::<serde_json::Value>(&buf).ok().and_then(|v| v.get("name").and_then(|n| n.as_str().map(String::from)));
                        }
                    }
                } else if (lower.starts_with("meta-inf/jars/") || lower.starts_with("meta-inf/jarjar/")) && lower.ends_with(".jar") && entry.size() <= NESTED_MAX {
                    let mut buf = vec![];
                    if entry.by_ref().take(NESTED_MAX).read_to_end(&mut buf).is_ok() {
                        nested.push(buf);
                    }
                } else if lower.ends_with(".class") && !lower.starts_with("meta-inf/") {
                    if let Some((dir, _)) = name.rsplit_once('/') {
                        pkgs.push(dir.replace('/', "."));
                    }
                }
            }
            for buf in nested {
                if let Ok(mut inner) = zip::ZipArchive::new(std::io::Cursor::new(buf)) {
                    for i in 0..inner.len() {
                        if let Ok(en) = inner.by_index(i) {
                            let n = en.name();
                            if n.ends_with(".class") && !n.starts_with("META-INF/") {
                                if let Some((dir, _)) = n.rsplit_once('/') {
                                    pkgs.push(dir.replace('/', "."));
                                }
                            }
                        }
                    }
                }
            }
            let id = id.unwrap_or_else(|| file.trim_end_matches(".jar").to_owned());
            let title = titles.get(&file).cloned().or(display).unwrap_or_else(|| id.clone());
            let idx = o.mods.len();
            o.ids.entry(id.to_lowercase()).or_insert(idx);
            pkgs.sort();
            pkgs.dedup();
            for p in pkgs {
                match o.packages.get(&p) {
                    Some(prev) if *prev != idx => {
                        o.packages.insert(p, usize::MAX);
                    }
                    _ => {
                        o.packages.insert(p, idx);
                    }
                }
            }
            o.mods.push(Owner { id, title, file });
        }
        o
    }

    /// The mod that owns a class, by its longest matching package.
    pub fn of_class(&self, class: &str) -> Option<usize> {
        let mut pkg = class.rsplit_once('.')?.0;
        loop {
            match self.packages.get(pkg) {
                Some(&i) if i != usize::MAX => return Some(i),
                Some(_) => return None,
                None => {}
            }
            pkg = pkg.rsplit_once('.')?.0;
        }
    }

    /// Mixins copy a mod's code into Minecraft's classes under names like `handler$zzz$sodium$render` or
    /// `lithium$tick`. The mod id in the name says whose code it is.
    pub fn of_mixin(&self, method: &str) -> Option<usize> {
        if !method.contains('$') {
            return None;
        }
        method.split('$').filter(|part| part.len() >= 3).find_map(|part| self.ids.get(&part.to_lowercase()).copied())
    }

    /// Match a name Spark gives as a class's source to an installed mod, by id or title.
    pub fn of_source(&self, name: &str) -> Option<usize> {
        let n = name.to_lowercase();
        self.ids.get(&n).copied().or_else(|| self.mods.iter().position(|m| m.title.to_lowercase() == n))
    }
}
