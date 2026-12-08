//! Downloading everything a pack needs to run: game jar, libraries, assets, loader and Java.
use crate::{
    download::{self, File, Progress, Report},
    instance::Instance,
    java, layout::Dirs, loader,
    minecraft::{AssetIndex, Os, VersionMeta},
    mojang::Mojang,
    Error, Result,
};
use std::fs;

pub struct Installed {
    /// The version file to launch.
    pub version_id: String,
    pub loader_version: Option<String>,
}

fn write(path: &std::path::Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, text)?;
    Ok(())
}

pub async fn install(http: &reqwest::Client, dirs: &Dirs, inst: &Instance, parallel: usize, report: &Report) -> Result<Installed> {
    let mc = &inst.mc_version;
    report(Progress { stage: "Version list".into(), done: 0, total: 1 });
    let manifest = Mojang::new(http.clone()).manifest().await?;
    let entry = manifest.find(mc).ok_or_else(|| Error::Other(format!("Minecraft {mc} was not found")))?;
    let text = http.get(&entry.url).send().await?.error_for_status()?.text().await?;
    write(&dirs.version_json(mc), &text)?;
    let vanilla = VersionMeta::parse(&text)?;
    let installer = loader::uses_installer(&inst.loader);

    // Fabric and Quilt hand us a version file up front. Forge and NeoForge need the game first (below).
    let (mut version_id, mut meta, mut loader_version) = (mc.clone(), vanilla.clone(), None);
    if inst.loader != "vanilla" && !installer {
        report(Progress { stage: "Loader".into(), done: 0, total: 1 });
        let (id, ltext, lver) = loader::profile(http, &inst.loader, mc, inst.loader_version.as_deref()).await?;
        write(&dirs.version_json(&id), &ltext)?;
        (version_id, meta, loader_version) = (id, VersionMeta::parse(&ltext)?.merge_onto(vanilla.clone()), Some(lver));
    }

    // The game jar and libraries
    let client = vanilla.downloads.as_ref().map(|d| &d.client).ok_or_else(|| Error::Other("Version has no game download".into()))?;
    let jar = File { url: client.url.clone(), path: dirs.version_jar(mc), sha1: client.sha1.clone(), size: client.size };
    download::fetch_all(http, vec![jar], parallel, "Game files", report).await?;
    download_libraries(http, dirs, &meta, parallel, report).await?;

    // Assets: sounds, languages and textures, named by hash
    let ai = meta.asset_index.as_ref().ok_or_else(|| Error::Other("Version has no asset index".into()))?;
    let index_path = dirs.assets().join("indexes").join(format!("{}.json", ai.id));
    download::fetch(http, &File { url: ai.url.clone(), path: index_path.clone(), sha1: ai.sha1.clone(), size: ai.size }).await?;
    let index: AssetIndex = serde_json::from_slice(&fs::read(&index_path)?)?;
    let objects = dirs.assets().join("objects");
    let assets: Vec<File> = index
        .objects
        .values()
        .map(|o| File { url: o.url(), path: objects.join(&o.hash[..2]).join(&o.hash), sha1: Some(o.hash.clone()), size: Some(o.size) })
        .collect();
    download::fetch_all(http, assets, parallel * 2, "Assets", report).await?;

    // Java for this version, unless the person picked their own
    let component = meta.java_version.as_ref().map(|j| j.component.as_str()).unwrap_or("jre-legacy");
    let java = java::ensure_runtime(http, dirs, component, parallel, report).await?;

    if installer {
        let ver = match &inst.loader_version {
            Some(v) => v.clone(),
            None => loader::latest_installer_version(http, &inst.loader, mc).await?,
        };
        version_id = loader::run_installer(http, dirs, &inst.loader, mc, &ver, &java, report).await?;
        meta = crate::launch::load_meta(dirs, &version_id)?;
        download_libraries(http, dirs, &meta, parallel, report).await?;
        loader_version = Some(ver);
    }

    Ok(Installed { version_id, loader_version })
}

/// Libraries with no download link were made by an installer. They must already be on disk.
async fn download_libraries(http: &reqwest::Client, dirs: &Dirs, meta: &VersionMeta, parallel: usize, report: &Report) -> Result<()> {
    let os = Os::current();
    let mut libs = vec![];
    for l in meta.libraries.iter().flat_map(|l| l.files(os)) {
        let path = dirs.libraries().join(&l.path);
        if l.url.is_empty() {
            if !path.exists() {
                return Err(Error::Other(format!("A loader library is missing: {}", l.path)));
            }
            continue;
        }
        libs.push(File { url: l.url, path, sha1: l.sha1, size: l.size });
    }
    download::fetch_all(http, libs, parallel, "Libraries", report).await
}
