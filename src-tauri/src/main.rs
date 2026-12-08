// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use berger_core::{
    content::{Added, Item, Kind},
    download::{Progress, Report},
    install::Record,
    instance::Instance,
    java::JavaInfo,
    modrinth::Hit,
    settings::{self, Overrides, Settings},
    upgrade, Core,
};
use serde::Serialize;
use std::{path::PathBuf, sync::Arc};
use tauri::{AppHandle, Emitter, State};

/// Tauri wants errors as strings the UI can show.
type Res<T> = Result<T, String>;
type Shared<'a> = State<'a, Arc<Core>>;

fn s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Sent to the UI while a pack's game files download.
#[derive(Clone, Serialize)]
struct InstallEvent {
    id: String,
    /// "running", "done" or "error"
    state: &'static str,
    stage: String,
    done: u64,
    total: u64,
    message: String,
}

fn start_install(app: AppHandle, core: Arc<Core>, id: String) {
    tauri::async_runtime::spawn(async move {
        let (app2, id2) = (app.clone(), id.clone());
        let report: Report = Arc::new(move |p: Progress| {
            let _ = app2.emit(
                "install-progress",
                InstallEvent { id: id2.clone(), state: "running", stage: p.stage, done: p.done, total: p.total, message: String::new() },
            );
        });
        let (state, message) = match core.install_game(&id, &report).await {
            Ok(()) => ("done", String::new()),
            Err(e) => ("error", e.to_string()),
        };
        let _ = app.emit("install-progress", InstallEvent { id, state, stage: String::new(), done: 0, total: 0, message });
    });
}

#[tauri::command]
fn list_instances(core: Shared) -> Res<Vec<Instance>> {
    core.instances.list().map_err(s)
}

/// Makes the pack, then starts downloading its game files in the background.
#[tauri::command]
fn create_instance(app: AppHandle, core: Shared, name: String, loader: String, mc_version: String) -> Res<Instance> {
    let inst = core.instances.create(&name, &loader, &mc_version).map_err(s)?;
    start_install(app, core.inner().clone(), inst.id.clone());
    Ok(inst)
}

/// Also used to retry after a failed download.
#[tauri::command]
fn install_game(app: AppHandle, core: Shared, id: String) -> Res<()> {
    core.instances.get(&id).map_err(s)?;
    start_install(app, core.inner().clone(), id);
    Ok(())
}

#[tauri::command]
fn set_favorite(core: Shared, id: String, favorite: bool) -> Res<()> {
    core.instances.set_favorite(&id, favorite).map_err(s)
}

#[tauri::command]
fn delete_instance(core: Shared, id: String) -> Res<()> {
    core.instances.delete(&id).map_err(s)
}

#[tauri::command]
async fn mc_versions(core: Shared<'_>) -> Res<Vec<String>> {
    let m = core.mojang.manifest().await.map_err(s)?;
    Ok(m.releases().iter().map(|v| v.id.clone()).collect())
}

#[tauri::command]
async fn search_mods(core: Shared<'_>, query: String, project_type: String, loader: Option<String>, mc_version: Option<String>) -> Res<Vec<Hit>> {
    core.modrinth.search(&query, &project_type, loader.as_deref(), mc_version.as_deref()).await.map_err(s)
}

#[tauri::command]
async fn install_project(core: Shared<'_>, id: String, project: String, kind: Kind) -> Res<Vec<Record>> {
    core.install_project(&id, &project, kind).await.map_err(s)
}

#[tauri::command]
fn installed_projects(core: Shared, id: String) -> Res<Vec<String>> {
    core.installed_projects(&id).map_err(s)
}

#[tauri::command]
fn list_content(core: Shared, id: String, kind: Kind) -> Res<Vec<Item>> {
    core.list_content(&id, kind).map_err(s)
}

#[tauri::command]
fn toggle_content(core: Shared, id: String, kind: Kind, name: String) -> Res<String> {
    core.toggle_content(&id, kind, &name).map_err(s)
}

#[tauri::command]
fn remove_content(core: Shared, id: String, kind: Kind, name: String) -> Res<()> {
    core.remove_content(&id, kind, &name).map_err(s)
}

/// Files dropped onto the window. Each one is sorted into mods, resource packs, shaders or worlds.
#[tauri::command]
fn add_files(core: Shared, id: String, paths: Vec<PathBuf>) -> Res<Vec<Added>> {
    core.add_files(&id, &paths).map_err(s)
}

/// With no pack: the Berger data folder. With a pack: the pack or one of its folders.
#[tauri::command]
fn open_folder(core: Shared, id: Option<String>, sub: Option<String>) -> Res<()> {
    let path = match id {
        Some(id) => core.pack_folder(&id, sub.as_deref()).map_err(s)?,
        None => core.root().to_path_buf(),
    };
    std::fs::create_dir_all(&path).map_err(s)?;
    berger_core::open_path(&path).map_err(s)
}

#[tauri::command]
fn get_settings(core: Shared) -> Settings {
    core.settings.get()
}

#[tauri::command]
fn save_settings(core: Shared, settings: Settings) -> Res<()> {
    core.settings.set(settings).map_err(s)
}

#[tauri::command]
fn save_overrides(core: Shared, id: String, overrides: Overrides) -> Res<()> {
    core.instances.set_overrides(&id, overrides).map_err(s)
}

#[derive(Serialize)]
struct SystemInfo {
    total_memory_mb: u64,
    data_dir: String,
    os: &'static str,
}

#[tauri::command]
fn system_info(core: Shared) -> SystemInfo {
    SystemInfo {
        total_memory_mb: settings::total_memory_mb(),
        data_dir: core.root().to_string_lossy().into_owned(),
        os: std::env::consts::OS,
    }
}

#[tauri::command]
fn recommended_memory(core: Shared, id: String) -> Res<u32> {
    core.recommended_memory(&id).map_err(s)
}

/// Runs `java -version` on each candidate, so it goes off the UI thread.
#[tauri::command]
async fn detect_java(core: Shared<'_>) -> Res<Vec<JavaInfo>> {
    let dirs = core.dirs.clone();
    tauri::async_runtime::spawn_blocking(move || berger_core::java::detect(&dirs)).await.map_err(s)
}

#[derive(Serialize)]
struct UpgradeReport {
    rows: Vec<upgrade::Row>,
    summary: upgrade::Summary,
}

#[tauri::command]
async fn upgrade_check(core: Shared<'_>, id: String, target: String) -> Res<UpgradeReport> {
    let inst = core.instances.get(&id).map_err(s)?;
    let jars = core.instances.mod_hashes(&id).map_err(s)?;
    let hashes: Vec<String> = jars.iter().map(|(_, h)| h.clone()).collect();
    let found = if hashes.is_empty() {
        Default::default()
    } else {
        core.modrinth.latest_for_hashes(&hashes, &inst.loader, &target).await.map_err(s)?
    };
    let rows = upgrade::classify(&jars, &found);
    Ok(UpgradeReport { summary: upgrade::summarize(&rows), rows })
}

fn main() {
    let core = Core::new().expect("could not start Berger core");
    tauri::Builder::default()
        .manage(Arc::new(core))
        .invoke_handler(tauri::generate_handler![
            list_instances,
            create_instance,
            install_game,
            set_favorite,
            delete_instance,
            mc_versions,
            search_mods,
            install_project,
            installed_projects,
            list_content,
            toggle_content,
            remove_content,
            add_files,
            open_folder,
            get_settings,
            save_settings,
            save_overrides,
            system_info,
            recommended_memory,
            detect_java,
            upgrade_check
        ])
        .run(tauri::generate_context!())
        .expect("error while running Berger Launcher");
}
