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

    let (version_id, meta, loader_version) = if inst.loader == "vanilla" {
        (mc.clone(), vanilla, None)
    } else {
        report(Progress { stage: "Loader".into(), done: 0, total: 1 });
        let (id, ltext, lver) = loader::profile(http, &inst.loader, mc, inst.loader_version.as_deref()).await?;
        write(&dirs.version_json(&id), &ltext)?;
        (id, VersionMeta::parse(&ltext)?.merge_onto(vanilla), Some(lver))
    };

    // The game jar and libraries
    let client = meta.downloads.as_ref().map(|d| &d.client).ok_or_else(|| Error::Other("Version has no game download".into()))?;
    let jar = File { url: client.url.clone(), path: dirs.version_jar(mc), sha1: client.sha1.clone(), size: client.size };
    download::fetch_all(http, vec![jar], parallel, "Game files", report).await?;

    let os = Os::current();
    let libs: Vec<File> = meta
        .libraries
        .iter()
        .flat_map(|l| l.files(os))
        .map(|l| File { url: l.url, path: dirs.libraries().join(l.path), sha1: l.sha1, size: l.size })
        .collect();
    download::fetch_all(http, libs, parallel, "Libraries", report).await?;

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
    java::ensure_runtime(http, dirs, component, parallel, report).await?;

    Ok(Installed { version_id, loader_version })
}
