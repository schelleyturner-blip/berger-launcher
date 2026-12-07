// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use berger_core::{instance::Instance, modrinth::Hit, upgrade, Core};
use serde::Serialize;
use tauri::State;

/// Tauri wants errors as strings the UI can show.
type Res<T> = Result<T, String>;
fn s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[tauri::command]
fn list_instances(core: State<Core>) -> Res<Vec<Instance>> {
    core.instances.list().map_err(s)
}

#[tauri::command]
fn create_instance(core: State<Core>, name: String, loader: String, mc_version: String) -> Res<Instance> {
    core.instances.create(&name, &loader, &mc_version).map_err(s)
}

#[tauri::command]
fn set_favorite(core: State<Core>, id: String, favorite: bool) -> Res<()> {
    core.instances.set_favorite(&id, favorite).map_err(s)
}

#[tauri::command]
fn delete_instance(core: State<Core>, id: String) -> Res<()> {
    core.instances.delete(&id).map_err(s)
}

#[tauri::command]
async fn mc_versions(core: State<'_, Core>) -> Res<Vec<String>> {
    let m = core.mojang.manifest().await.map_err(s)?;
    Ok(m.releases().iter().map(|v| v.id.clone()).collect())
}

#[tauri::command]
async fn search_mods(
    core: State<'_, Core>,
    query: String,
    loader: Option<String>,
    mc_version: Option<String>,
) -> Res<Vec<Hit>> {
    core.modrinth.search(&query, "mod", loader.as_deref(), mc_version.as_deref()).await.map_err(s)
}

#[derive(Serialize)]
struct UpgradeReport {
    rows: Vec<upgrade::Row>,
    summary: upgrade::Summary,
}

#[tauri::command]
async fn upgrade_check(core: State<'_, Core>, id: String, target: String) -> Res<UpgradeReport> {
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
        .manage(core)
        .invoke_handler(tauri::generate_handler![
            list_instances,
            create_instance,
            set_favorite,
            delete_instance,
            mc_versions,
            search_mods,
            upgrade_check
        ])
        .run(tauri::generate_context!())
        .expect("error while running Berger Launcher");
}
