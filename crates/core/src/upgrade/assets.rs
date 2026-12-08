//! Everything in a pack that is not a mod: resource packs, shaders, worlds and settings files.
//! Every function here only reads.
use super::{
    nbt::{self, Tag},
    plan::{Action, AssetRow, Level},
    tables::Release,
};
use crate::usage::dir_size;
use serde_json::Value;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub(crate) fn entries(dir: &Path) -> Vec<(String, PathBuf, bool)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            (!name.starts_with('.')).then(|| (name, e.path(), e.file_type().map(|t| t.is_dir()).unwrap_or(false)))
        })
        .collect();
    v.sort_by_key(|(n, _, _)| n.to_lowercase());
    v
}

fn size_of(path: &Path, is_dir: bool) -> u64 {
    if is_dir { dir_size(path) } else { fs::metadata(path).map(|m| m.len()).unwrap_or(0) }
}

fn row(name: String, size: u64, level: Level, reason: String) -> AssetRow {
    AssetRow { name, size, level, reason, details: vec![], action: None }
}

// ---- Resource packs ----

/// The range of pack formats a pack.mcmeta says it supports. Reads every way the file has been written:
/// `pack_format`, `supported_formats` (a number, a pair, or min/max keys) and the newer `min_format` / `max_format`.
pub fn format_range(meta: &Value) -> Option<(u32, u32)> {
    let pack = meta.get("pack")?;
    let num = |v: &Value| v.as_u64().or_else(|| v.as_array().and_then(|a| a.first()).and_then(Value::as_u64)).map(|n| n as u32);
    let mut lo_hi: Option<(u32, u32)> = None;
    let mut widen = |lo: u32, hi: u32| lo_hi = Some(lo_hi.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
    if let Some(n) = pack.get("pack_format").and_then(num) {
        widen(n, n);
    }
    match pack.get("supported_formats") {
        Some(Value::Number(n)) => n.as_u64().into_iter().for_each(|n| widen(n as u32, n as u32)),
        Some(Value::Array(a)) if a.len() == 2 => {
            if let (Some(x), Some(y)) = (a[0].as_u64(), a[1].as_u64()) {
                widen(x as u32, y as u32)
            }
        }
        Some(o @ Value::Object(_)) => {
            if let (Some(x), Some(y)) = (o["min_inclusive"].as_u64(), o["max_inclusive"].as_u64()) {
                widen(x as u32, y as u32)
            }
        }
        _ => {}
    }
    if let (Some(x), Some(y)) = (pack.get("min_format").and_then(num), pack.get("max_format").and_then(num)) {
        widen(x, y);
    }
    lo_hi
}

fn read_mcmeta(path: &Path, is_dir: bool) -> Option<Value> {
    let mut text = String::new();
    if is_dir {
        text = fs::read_to_string(path.join("pack.mcmeta")).ok()?;
    } else {
        let mut z = zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
        z.by_name("pack.mcmeta").ok()?.take(1 << 20).read_to_string(&mut text).ok()?;
    }
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// Judge one pack's formats against the target's.
pub fn judge_format(range: Option<(u32, u32)>, target_fmt: Option<u32>, target: &str) -> (Level, String) {
    let Some(t) = target_fmt else { return (Level::Caution, format!("Berger does not have the pack format for {target} in its table yet, so it cannot compare. It will be copied as it is.")) };
    let Some((lo, hi)) = range else { return (Level::Caution, "Could not read pack.mcmeta, so the format is unknown. It will be copied as it is.".into()) };
    if (lo..=hi).contains(&t) {
        (Level::Ready, format!("Made for format {}, which includes the one {target} uses ({t}).", if lo == hi { lo.to_string() } else { format!("{lo} to {hi}") }))
    } else if t > hi {
        let behind = t - hi;
        let level = if behind <= 2 { Level::Caution } else { Level::Problem };
        let how = if behind <= 2 { "Some textures may be missing or look wrong." } else { "Many textures will probably not load." };
        (level, format!("Made for format {hi}, and {target} uses {t}. That is {behind} {} behind. {how}", if behind == 1 { "format" } else { "formats" }))
    } else {
        (Level::Caution, format!("Made for format {lo}, which is newer than the {t} that {target} uses. It may use things {target} does not have."))
    }
}

pub fn resource_packs(pack: &Path, target: &str, rel: Option<&Release>) -> Vec<AssetRow> {
    entries(&pack.join("resourcepacks"))
        .into_iter()
        .filter(|(n, _, d)| *d || n.to_lowercase().ends_with(".zip"))
        .map(|(name, path, is_dir)| {
            let range = read_mcmeta(&path, is_dir).as_ref().and_then(format_range);
            let (level, reason) = judge_format(range, rel.map(|r| r.resource_format), target);
            row(name, size_of(&path, is_dir), level, reason)
        })
        .collect()
}

// ---- Shaders ----

/// What the new pack will have for running shaders.
#[derive(Debug, Clone, PartialEq)]
pub enum ShaderMod {
    /// The mod is in the resolved list and has a build.
    InPack(String),
    /// Not in the pack, but it has a build we could add.
    CanAdd { name: String, slug: String },
    /// There is no usable build for the target.
    Unavailable(String),
    /// A vanilla pack has no loader to put it on.
    NoLoader,
}

pub fn shader_packs(pack: &Path, shader_mod: &ShaderMod) -> Vec<AssetRow> {
    entries(&pack.join("shaderpacks"))
        .into_iter()
        .filter(|(n, _, d)| *d || n.to_lowercase().ends_with(".zip"))
        .map(|(name, path, is_dir)| {
            let size = size_of(&path, is_dir);
            match shader_mod {
                ShaderMod::InPack(m) => row(name, size, Level::Ready, format!("Copied. {m} will be in the new pack to run it.")),
                ShaderMod::CanAdd { name: m, slug } => AssetRow {
                    action: Some(Action { kind: "add_mod".into(), label: format!("Add {m}"), target: slug.clone() }),
                    ..row(name, size, Level::Caution, format!("Copied, but the new pack would have no shader mod. Shaders need {m}."))
                },
                ShaderMod::Unavailable(why) => row(name, size, Level::Problem, why.clone()),
                ShaderMod::NoLoader => row(name, size, Level::Caution, "Copied, but a vanilla pack cannot run shader packs. They need a mod loader and a shader mod.".into()),
            }
        })
        .collect()
}

// ---- Worlds ----

const DEFAULT_DIMENSIONS: [&str; 3] = ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"];
/// DataVersion of 1.18, the release that changed world height.
const HEIGHT_CHANGE: u32 = 2860;

/// Dimension names that datapacks define, from `data/<namespace>/dimension/<name>.json` inside each datapack.
fn datapack_dimensions(dir: &Path) -> Vec<String> {
    let mut out = vec![];
    for (_, path, is_dir) in entries(dir) {
        if is_dir {
            for (ns, nsp, _) in entries(&path.join("data")) {
                for (f, _, _) in entries(&nsp.join("dimension")) {
                    out.push(format!("{ns}:{}", f.trim_end_matches(".json")));
                }
            }
        } else if let Ok(mut z) = fs::File::open(&path).map_err(|_| ()).and_then(|f| zip::ZipArchive::new(f).map_err(|_| ())) {
            for i in 0..z.len().min(5000) {
                let Ok(f) = z.by_index(i) else { continue };
                let parts: Vec<&str> = f.name().split('/').collect();
                if let [data, ns, dim, file] = parts[..] {
                    if data == "data" && dim == "dimension" && file.ends_with(".json") {
                        out.push(format!("{ns}:{}", file.trim_end_matches(".json")));
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn worlds(pack: &Path, target: &str, rel: Option<&Release>) -> Vec<AssetRow> {
    entries(&pack.join("saves"))
        .into_iter()
        .filter(|(_, _, d)| *d)
        .map(|(name, path, _)| {
            let size = dir_size(&path);
            let Some(level_dat) = fs::read(path.join("level.dat")).ok().and_then(|b| nbt::parse_maybe_gzip(&b).ok()) else {
                return row(name, size, Level::Caution, "Could not read level.dat, so Berger cannot tell what version saved this world. It would be copied as it is.".into());
            };
            let data = level_dat.get("Data").unwrap_or(&level_dat);
            let dv = data.get("DataVersion").and_then(Tag::as_i64).map(|n| n as u32);
            let saved_by = data.path(&["Version", "Name"]).and_then(Tag::as_str).map(str::to_owned);
            let mut details = vec![];
            if let Some(v) = &saved_by {
                details.push(format!("Last saved in Minecraft {v}"));
            }

            let mut level = Level::Ready;
            let mut flags: Vec<String> = vec![];
            if let (Some(dv), Some(t)) = (dv, rel.map(|r| r.data_version)) {
                if dv > t {
                    level = Level::Problem;
                    flags.push(format!("It was saved by a newer Minecraft than {target}, which cannot open it."));
                }
            }
            if dv.is_some_and(|d| d < HEIGHT_CHANGE) {
                level = level.max_caution();
                flags.push("It was saved before Minecraft 1.18, which changed world height. New terrain will not line up perfectly with old terrain at the edges.".into());
            }
            let packs: Vec<String> = entries(&path.join("datapacks")).into_iter().map(|(n, _, _)| n).collect();
            if !packs.is_empty() {
                level = level.max_caution();
                flags.push(format!("It has {} {}. Datapacks are copied, but one written for an older version may stop working.", packs.len(), if packs.len() == 1 { "datapack" } else { "datapacks" }));
                details.push(format!("Datapacks: {}", packs.join(", ")));
            }
            let mut dims: Vec<String> = data
                .path(&["WorldGenSettings", "dimensions"])
                .and_then(|d| if let Tag::Compound(m) = d { Some(m.keys().cloned().collect()) } else { None })
                .unwrap_or_default();
            dims.extend(datapack_dimensions(&path.join("datapacks")));
            dims.retain(|d| !DEFAULT_DIMENSIONS.contains(&d.as_str()));
            dims.sort();
            dims.dedup();
            if !dims.is_empty() {
                level = level.max_caution();
                flags.push(format!("It has custom dimensions ({}). These are the most likely thing to break in a new version.", dims.join(", ")));
            }
            let reason = if flags.is_empty() {
                format!("Backed up and checked first, then copied. Minecraft upgrades it the first time you open it in {target}.")
            } else {
                format!("Backed up and checked first, then copied. {}", flags.join(" "))
            };
            AssetRow { details, ..row(name, size, level, reason) }
        })
        .collect()
}

impl Level {
    /// Caution unless it is already worse.
    fn max_caution(self) -> Level {
        if self == Level::Problem { self } else { Level::Caution }
    }
}

// ---- Settings and everything else ----

/// Folders and files the preview treats specially, or leaves behind.
pub(crate) const HANDLED: [&str; 7] = ["mods", "resourcepacks", "shaderpacks", "saves", "config", "options.txt", "servers.dat"];
pub(crate) const LEFT_BEHIND: [(&str, &str); 6] = [
    ("logs", "Old logs."),
    ("crash-reports", "Old crash reports."),
    ("backups", "Berger's backups of the original pack stay with it."),
    ("exports", "Exported files stay with the original pack."),
    ("mods-disabled", "Quarantined mods stay with the original pack."),
    ("screenshots", "Screenshots stay with the original pack. Nothing is lost."),
];
/// Berger's own files for the pack. The new pack gets its own.
pub(crate) const OWN: [&str; 3] = ["instance.json", "installed.json", "cover.jpg"];

pub fn settings(pack: &Path, target: &str, rel: Option<&Release>) -> Vec<AssetRow> {
    let mut out = vec![];

    // options.txt: copied, with the version: line moved to the target's DataVersion.
    let opt = pack.join("options.txt");
    match fs::read_to_string(&opt) {
        Ok(text) => {
            let old = text.lines().find_map(|l| l.strip_prefix("version:")).and_then(|v| v.trim().parse::<u32>().ok());
            let size = fs::metadata(&opt).map(|m| m.len()).unwrap_or(0);
            out.push(match (old, rel) {
                (Some(o), Some(r)) => row("options.txt".into(), size, Level::Ready, format!("Copied. The version: line changes from {o} to {} so {target} knows which version wrote it.", r.data_version)),
                (None, Some(r)) => row("options.txt".into(), size, Level::Ready, format!("Copied. It has no version: line, so one set to {} is added.", r.data_version)),
                (_, None) => row("options.txt".into(), size, Level::Caution, format!("Copied. Berger does not have {target}'s data version in its table yet, so it will be read from the game files during the upgrade.")),
            });
        }
        Err(_) => out.push(row("options.txt".into(), 0, Level::Ready, "There is no options.txt yet, so the new pack starts with the game's defaults.".into())),
    }

    // config/: copied exactly.
    let config = pack.join("config");
    if config.is_dir() {
        let count = count_files(&config);
        out.push(row(
            format!("config ({count} files)"),
            dir_size(&config),
            Level::Ready,
            "Copied exactly as they are. Berger never merges or edits them and keeps any keys it does not know. A mod that changed its config format may ignore or reset its file.".into(),
        ));
    }

    // Everything else that is not handled elsewhere is copied too.
    let other: Vec<String> = entries(pack)
        .into_iter()
        .filter(|(n, _, _)| !HANDLED.contains(&n.as_str()) && !LEFT_BEHIND.iter().any(|(l, _)| l == n) && !OWN.contains(&n.as_str()))
        .map(|(n, p, d)| (n, size_of(&p, d)))
        .map(|(n, s)| format!("{n} ({})", human(s)))
        .collect();
    if !other.is_empty() {
        let total: u64 = entries(pack).into_iter().filter(|(n, _, _)| !HANDLED.contains(&n.as_str()) && !LEFT_BEHIND.iter().any(|(l, _)| l == n) && !OWN.contains(&n.as_str())).map(|(_, p, d)| size_of(&p, d)).sum();
        out.push(AssetRow { details: other, ..row("Other files and folders".into(), total, Level::Ready, "Copied as they are, because some mods keep their data there.".into()) });
    }

    // Left behind, said out loud so nothing disappears quietly.
    let mut behind = vec![];
    let mut size = 0;
    for (n, why) in LEFT_BEHIND {
        if let Some((_, p, d)) = entries(pack).into_iter().find(|(e, _, _)| e == n) {
            size += size_of(&p, d);
            behind.push(format!("{n}: {why}"));
        }
    }
    behind.push("session.lock: never copied, it only means a world is open.".into());
    out.push(AssetRow { details: behind, ..row("Not copied".into(), size, Level::Ready, "These stay with the original pack, which is never changed.".into()) });
    out.push(row("Cover, tags and notes".into(), 0, Level::Ready, "Carried over to the new pack.".into()));
    out
}

fn human(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1} GB", n as f64 / 1e9),
        n if n >= 1_000_000 => format!("{:.1} MB", n as f64 / 1e6),
        n if n >= 1_000 => format!("{} KB", n / 1000),
        n => format!("{n} B"),
    }
}

fn count_files(dir: &Path) -> usize {
    entries(dir).into_iter().map(|(_, p, d)| if d { count_files(&p) } else { 1 }).sum()
}
