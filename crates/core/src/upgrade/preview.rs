//! The read-only preview. It reads the source pack and asks Modrinth, the loader's meta servers and the pack's saved
//! servers questions. It writes no file, downloads no jar and creates no pack, whatever the answers are.
use super::{
    assets::{self, ShaderMod},
    migrations,
    mods::{self, Cx, Jar},
    plan::{summarize, ModRow, ModVerdict, Options, PackRef, Plan, TargetRef, SCHEMA},
    servers, tables,
};
use crate::{audit::hash, content::{self, Kind}, loader, Core, Error, Result};
use std::{cmp::Ordering, path::Path, time::Duration};

/// What the loader's own servers said about the target version.
#[derive(Debug, Clone)]
pub enum LoaderBuild {
    Found(String),
    None,
    /// The question could not be asked (offline, server down).
    Unknown(String),
}

pub async fn preview(core: &Core, id: &str, target: &str, options: Options, progress: &(dyn Fn(&str) + Sync)) -> Result<Plan> {
    let inst = core.instances.get(id)?;
    progress("Checking the loader");
    let build = match loader::available(&core.http, &inst.loader, target).await {
        Ok(Some(v)) => LoaderBuild::Found(v),
        Ok(None) => LoaderBuild::None,
        Err(e) => LoaderBuild::Unknown(e.to_string()),
    };
    preview_with(core, id, target, options, build, progress).await
}

/// Same as [`preview`] with the loader answer given, so tests do not need the real loader servers.
pub async fn preview_with(core: &Core, id: &str, target: &str, options: Options, build: LoaderBuild, progress: &(dyn Fn(&str) + Sync)) -> Result<Plan> {
    let inst = core.instances.get(id)?;
    let dir = core.instances.dir(id)?;
    let settings = core.settings.get();

    // Upgrades only.
    match tables::mc_cmp(target, &inst.mc_version) {
        Some(Ordering::Greater) => {}
        Some(_) => return Err(Error::Other(format!("{target} is not newer than {}. Berger only upgrades packs, it never moves them back to an older version.", inst.mc_version))),
        None => return Err(Error::Other(format!("Berger upgrades packs to release versions. {target} is not one."))),
    }
    let rel = tables::release(target);

    progress("Reading the pack");
    let jars = read_jars(&dir).await?;

    let loaders: Vec<String> = match inst.loader.as_str() {
        "vanilla" => vec![],
        "quilt" => vec!["quilt".into(), "fabric".into()],
        other => vec![other.to_owned()],
    };
    let learned = core.dirs.root.join("upgrade-learned.toml");
    let cx = Cx { mr: &core.modrinth, loaders: loaders.clone(), pack_loader: inst.loader.clone(), source_mc: inst.mc_version.clone(), target: target.to_owned(), options: options.clone(), migrations: migrations::load(&learned), progress };

    let mut notes = vec![];
    let (loader_ok, loader_build) = match &build {
        LoaderBuild::Found(v) => (true, Some(v.clone())),
        LoaderBuild::None => {
            notes.push(format!("{} has no build for Minecraft {target} yet, so the pack cannot be upgraded to it. Mods and files below are still checked so you can see how close it is.", inst.loader));
            (false, None)
        }
        LoaderBuild::Unknown(why) => {
            notes.push(format!("Could not ask the {} servers whether {target} is supported ({why}). Everything else was checked.", inst.loader));
            (false, None)
        }
    };

    let out = if loaders.is_empty() {
        let rows = jars
            .iter()
            .map(|j| {
                let mut r = blank_row(j);
                r.reason = "A vanilla pack does not load mods, so this file is not used and would not be copied.".to_string();
                r
            })
            .collect();
        mods::Out { rows, notes: vec![], slugs: Default::default(), titles: Default::default() }
    } else {
        mods::resolve(&cx, &jars).await?
    };
    notes.extend(out.notes.clone());

    // Shaders need a mod to run them.
    progress("Checking resource packs, shaders and worlds");
    let shader_dir_has = std::fs::read_dir(dir.join("shaderpacks")).map(|mut d| d.next().is_some()).unwrap_or(false);
    let shader_mod = if !shader_dir_has || loaders.is_empty() {
        ShaderMod::NoLoader
    } else {
        let (slug, name) = if inst.loader == "forge" { ("oculus", "Oculus") } else { ("iris", "Iris") };
        if out.slugs.contains(slug) {
            ShaderMod::InPack(name.into())
        } else {
            match core.modrinth.versions_for(slug, &loaders, target).await {
                Ok(list) if list.iter().any(|v| v.version_type == "release") => ShaderMod::CanAdd { name: name.into(), slug: slug.into() },
                Ok(_) => ShaderMod::Unavailable(format!("Shaders are copied, but {name} has no release for {target} on Modrinth yet, so nothing in the new pack could run them.")),
                Err(e) => ShaderMod::Unavailable(format!("Shaders are copied, but Berger could not check whether {name} has a build for {target} ({e}).")),
            }
        }
    };

    let (d2, t2, r2) = (dir.clone(), target.to_owned(), rel.cloned());
    let (resource_packs, shaders, worlds, settings_rows) = tokio::task::spawn_blocking(move || {
        (assets::resource_packs(&d2, &t2, r2.as_ref()), assets::shader_packs(&d2, &shader_mod), assets::worlds(&d2, &t2, r2.as_ref()), assets::settings(&d2, &t2, r2.as_ref()))
    })
    .await
    .map_err(|e| Error::Other(e.to_string()))?;

    // Saved servers.
    progress("Checking saved servers");
    let list = servers::read_list(&dir);
    let server_rows = if settings.ping_servers { servers::check(&list, target, Duration::from_secs(2)).await } else { servers::unchecked(&list) };

    if rel.is_none() {
        notes.push(format!("Berger's table has no entry for Minecraft {target} yet, so pack formats and world versions could not be compared. Items that depend on it say so."));
    }

    // A name for the new pack that is not already taken.
    let taken: Vec<String> = core.instances.list()?.into_iter().map(|i| i.name).collect();
    let base = format!("{} ({target})", inst.name);
    let new_name = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base} {n}") }).find(|n| !taken.contains(n)).unwrap_or(base.clone());
    if new_name != base {
        notes.push(format!("A pack called \"{base}\" already exists, so the new one would be called \"{new_name}\"."));
    }

    let (summary, readiness) = summarize(&out.rows, [&resource_packs, &shaders, &worlds, &settings_rows], &server_rows);
    Ok(Plan {
        schema: SCHEMA,
        generated_at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        source: PackRef { id: inst.id.clone(), name: inst.name.clone(), loader: inst.loader.clone(), mc_version: inst.mc_version.clone() },
        target: TargetRef { mc_version: target.into(), loader: inst.loader.clone(), new_name, data_version: rel.map(|r| r.data_version), resource_format: rel.map(|r| r.resource_format), loader_build, loader_ok },
        options,
        mods: out.rows,
        resource_packs,
        shaders,
        worlds,
        servers: server_rows,
        settings: settings_rows,
        summary,
        readiness,
        notes,
    })
}

fn blank_row(j: &Jar) -> ModRow {
    ModRow { file: j.file.clone(), enabled: j.enabled, title: j.file.trim_end_matches(".disabled").trim_end_matches(".jar").into(), project_id: None, slug: None, verdict: ModVerdict::NoTarget, reason: String::new(), from: None, to: None, blocked_by: None, needed_by: vec![], nested_in: None, alternatives: vec![], notes: vec![] }
}

/// Hash every jar in the pack's mods folder and list the jars bundled inside each. Reads only.
pub async fn read_jars(pack: &Path) -> Result<Vec<Jar>> {
    let items = content::list(pack, Kind::Mod)?;
    let mods_dir = pack.join(Kind::Mod.dir());
    tokio::task::spawn_blocking(move || {
        items
            .into_iter()
            .map(|it| {
                let path = mods_dir.join(&it.name);
                let h = std::fs::File::open(&path).and_then(hash::hash_reader)?;
                Ok(Jar { file: it.name.clone(), enabled: it.enabled, sha1: h.sha1, sha512: h.sha512, nested: nested_jars(&path) })
            })
            .collect::<Result<Vec<_>>>()
    })
    .await
    .map_err(|e| Error::Other(e.to_string()))?
}

/// File names of jars inside META-INF/jarjar/ (NeoForge and Forge) and META-INF/jars/ (Fabric).
fn nested_jars(path: &Path) -> Vec<String> {
    let Ok(f) = std::fs::File::open(path) else { return vec![] };
    let Ok(z) = zip::ZipArchive::new(f) else { return vec![] };
    let mut out: Vec<String> = z
        .file_names()
        .filter(|n| {
            let l = n.to_ascii_lowercase();
            (l.starts_with("meta-inf/jarjar/") || l.starts_with("meta-inf/jars/")) && l.ends_with(".jar")
        })
        .map(|n| n.rsplit('/').next().unwrap_or(n).to_owned())
        .collect();
    out.sort();
    out
}
