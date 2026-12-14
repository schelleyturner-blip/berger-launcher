// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use berger_core::{
    auth::{AccountInfo, DeviceCode, Profile},
    appupdate::AppUpdate,
    backup::Backup,
    content::{Added, Item, Kind},
    download::{Progress, Report},
    hardware::{self, Hardware, Tier},
    health::Health,
    importer::Found,
    install::{Planned, Record, Update},
    instance::Instance,
    java::JavaInfo,
    logs::{Finding, LogFile},
    modrinth::Version,
    mrpack::PackReport,
    play::{Events, GameEvent},
    screens::Shot,
    settings::{self, Overrides, Settings},
    datamove, framecost, upgrade, Core, PackUpdates,
};
use serde::Serialize;
use std::{path::{Path, PathBuf}, sync::Arc};
use tauri_plugin_updater::UpdaterExt;
use tauri::{AppHandle, Emitter, Manager, State};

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

/// Download a pack's game files in the background. With a modpack file, its mods come first.
/// What to do for a new pack after it exists: just download the game, or first fill it from a file or folder.
enum Job {
    Game,
    Mrpack(PathBuf),
    /// A modpack downloaded from Modrinth. Its file is Berger's own temp copy, so it is deleted afterwards.
    Modpack(PathBuf),
    Import(PathBuf),
    Share(String),
}

fn start_install(app: AppHandle, core: Arc<Core>, id: String, job: Job) {
    tauri::async_runtime::spawn(async move {
        let (app2, id2) = (app.clone(), id.clone());
        let report: Report = Arc::new(move |p: Progress| {
            let _ = app2.emit(
                "install-progress",
                InstallEvent { id: id2.clone(), state: "running", stage: p.stage, done: p.done, total: p.total, message: String::new() },
            );
        });
        let result = match &job {
            Job::Mrpack(path) => core.finish_mrpack(&id, path, &report).await,
            Job::Modpack(path) => {
                let r = core.finish_mrpack(&id, path, &report).await;
                let _ = std::fs::remove_file(path);
                r
            }
            Job::Import(path) => core.finish_import(&id, path, &report).await,
            Job::Share(code) => core.share_finish(&id, code, &report).await,
            Job::Game => core.install_game(&id, &report).await,
        };
        let (state, message) = match result {
            Ok(()) => ("done", String::new()),
            Err(e) => ("error", e.to_string()),
        };
        let _ = app.emit("install-progress", InstallEvent { id, state, stage: String::new(), done: 0, total: 0, message });
    });
}

#[tauri::command]
fn list_instances(core: Shared) -> Res<Vec<Instance>> {
    let mut all = core.instances.list().map_err(s)?;
    // A benchmark copy exists for a few minutes and is deleted. It is not one of the person's packs.
    all.retain(|i| core.instances.dir(&i.id).map(|d| !framecost::bench::is_flagged(&d)).unwrap_or(true));
    Ok(all)
}

/// Makes the pack, then starts downloading its game files in the background.
#[tauri::command]
fn create_instance(app: AppHandle, core: Shared, name: String, loader: String, mc_version: String, shared: Option<String>) -> Res<Instance> {
    let inst = core.create_instance(&name, &loader, &mc_version, shared.as_deref()).map_err(s)?;
    start_install(app, core.inner().clone(), inst.id.clone(), Job::Game);
    Ok(inst)
}

/// Also used to retry after a failed download.
#[tauri::command]
fn install_game(app: AppHandle, core: Shared, id: String) -> Res<()> {
    core.instances.get(&id).map_err(s)?;
    start_install(app, core.inner().clone(), id, Job::Game);
    Ok(())
}

#[tauri::command]
fn set_favorite(core: Shared, id: String, favorite: bool) -> Res<()> {
    core.instances.set_favorite(&id, favorite).map_err(s)
}

#[tauri::command]
fn delete_instance(core: Shared, id: String) -> Res<()> {
    core.delete_instance(&id).map_err(s)
}

#[tauri::command]
async fn mc_versions(core: Shared<'_>) -> Res<Vec<String>> {
    let m = core.mojang.manifest().await.map_err(s)?;
    Ok(m.list(core.settings.get().show_snapshots).iter().map(|v| v.id.clone()).collect())
}

#[tauri::command]
async fn search_mods(core: Shared<'_>, query: String, project_type: String, loader: Option<String>, mc_version: Option<String>, sort: Option<String>, page: Option<u32>) -> Res<berger_core::modrinth::Page> {
    core.modrinth.search(&query, &project_type, loader.as_deref(), mc_version.as_deref(), sort.as_deref().unwrap_or("relevance"), page.unwrap_or(0)).await.map_err(s)
}

#[tauri::command]
async fn pack_counts(core: Shared<'_>) -> Res<std::collections::HashMap<String, usize>> {
    let dirs = core.dirs.clone();
    tauri::async_runtime::spawn_blocking(move || berger_core::usage::mod_counts(&dirs)).await.map_err(s)
}

/// Walks the profiles folder, so it runs off the UI thread.
#[tauri::command]
async fn resource_summary(core: Shared<'_>) -> Res<berger_core::usage::Summary> {
    let (dirs, settings) = (core.dirs.clone(), core.settings.get());
    tauri::async_runtime::spawn_blocking(move || berger_core::usage::summary(&dirs, &settings)).await.map_err(s)
}

/// What an install would add, with what it needs. Writes nothing.
#[tauri::command]
async fn plan_install(core: Shared<'_>, id: String, project: String, kind: Kind) -> Res<Vec<Planned>> {
    core.plan_install(&id, &project, kind).await.map_err(s)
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
fn installed_records(core: Shared, id: String) -> Res<Vec<Record>> {
    core.records(&id).map_err(s)
}

#[tauri::command]
async fn installed_icons(core: Shared<'_>, id: String) -> Res<Vec<Record>> {
    core.records_with_icons(&id).await.map_err(s)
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
async fn add_files(core: Shared<'_>, id: String, paths: Vec<PathBuf>) -> Res<Vec<Added>> {
    let added = core.add_files(&id, &paths).map_err(s)?;
    // Ask Modrinth who the new mods are, so they can be updated later. Not needed to add them, so a failure is fine.
    let mods: Vec<String> = added.iter().filter(|a| a.ok && a.kind == Some(Kind::Mod)).map(|a| a.name.clone()).collect();
    if !mods.is_empty() {
        let _ = core.track_files(&id, &mods).await;
    }
    Ok(added)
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
fn open_url(url: String) -> Res<()> {
    berger_core::open_url(&url).map_err(s)
}

#[tauri::command]
fn get_settings(core: Shared) -> Settings {
    core.settings.get()
}

/// Berger's own starting values, so the UI can offer "reset to default" without keeping a second copy of them.
#[tauri::command]
fn default_settings() -> Settings {
    Settings::default()
}

#[tauri::command]
fn save_settings(core: Shared, settings: Settings) -> Res<()> {
    core.settings.set(settings).map_err(s)?;
    // Turning Discord on or off, or changing what it shows, takes effect at once.
    core.presence_refresh();
    Ok(())
}

#[tauri::command]
fn discord_available(core: Shared) -> bool {
    core.discord_available()
}

/// Gives one pack the same per-pack settings as another (memory, Java, window). Nothing else about it changes.
#[tauri::command]
fn copy_pack_settings(core: Shared, from: String, to: String) -> Res<()> {
    core.copy_pack_settings(&from, &to).map_err(s)
}

#[tauri::command]
fn save_overrides(core: Shared, id: String, overrides: Overrides) -> Res<()> {
    core.instances.set_overrides(&id, overrides).map_err(s)
}

#[derive(Serialize)]
struct SystemInfo {
    version: &'static str,
    total_memory_mb: u64,
    data_dir: String,
    os: &'static str,
}

#[tauri::command]
fn system_info(core: Shared) -> SystemInfo {
    SystemInfo {
        version: env!("CARGO_PKG_VERSION"),
        total_memory_mb: settings::total_memory_mb(),
        data_dir: core.root().to_string_lossy().into_owned(),
        os: std::env::consts::OS,
    }
}

/// The public half of the key that signs Berger releases, written by `cargo tauri signer generate`. Until it is filled
/// in, this build has no way to verify an update, so in-app updates stay off and the window says so.
const UPDATER_KEY: &str = include_str!("../updater.pub");

fn updater_key() -> Option<&'static str> {
    let k = UPDATER_KEY.trim();
    (!k.is_empty() && !k.starts_with("PLACEHOLDER")).then_some(k)
}

#[derive(Serialize)]
struct AppUpdateInfo {
    version: String,
    notes: Option<String>,
}

#[derive(Serialize)]
struct AppUpdateState {
    /// False when this build has no key to check updates with.
    setup: bool,
    current: String,
    update: Option<AppUpdateInfo>,
}

#[derive(Clone, Serialize)]
struct AppProgress {
    stage: &'static str,
    done: u64,
    total: u64,
}

/// Asks the release feed whether a newer, signed Berger exists. Nothing about you is sent.
#[tauri::command]
async fn app_update_check(app: AppHandle) -> Res<AppUpdateState> {
    let current = app.package_info().version.to_string();
    if updater_key().is_none() {
        return Ok(AppUpdateState { setup: false, current, update: None });
    }
    let found = match app.updater().map_err(s)?.check().await {
        Ok(f) => f,
        // No published release yet is the same as having the newest one.
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => None,
        Err(e) => return Err(format!("Could not check for updates: {e}")),
    };
    Ok(AppUpdateState { setup: true, current, update: found.map(|u| AppUpdateInfo { version: u.version, notes: u.body }) })
}

/// Downloads the update with progress events, checks its signature, and installs it. On Windows the installer closes
/// Berger and opens it again; elsewhere this returns and the UI restarts the app.
#[tauri::command]
async fn app_update_install(app: AppHandle, core: Shared<'_>) -> Res<()> {
    if let Some(why) = core.busy_reason() {
        return Err(why);
    }
    if updater_key().is_none() {
        return Err("This build cannot check updates.".into());
    }
    let update = app.updater().map_err(s)?.check().await.map_err(s)?.ok_or("Berger is already up to date.")?;
    let (mut done, mut last) = (0u64, std::time::Instant::now() - std::time::Duration::from_secs(1));
    let (a, b) = (app.clone(), app.clone());
    update
        .download_and_install(
            move |chunk, total| {
                done += chunk as u64;
                // Hundreds of tiny chunks arrive each second; the bar only needs a few updates a second.
                if last.elapsed() >= std::time::Duration::from_millis(100) || total == Some(done) {
                    last = std::time::Instant::now();
                    let _ = a.emit("app-update", AppProgress { stage: "download", done, total: total.unwrap_or(0) });
                }
            },
            move || {
                let _ = b.emit("app-update", AppProgress { stage: "install", done: 0, total: 0 });
                // The installer closes Berger right after this. A short wait lets the burger animation finish.
                std::thread::sleep(std::time::Duration::from_millis(1600));
            },
        )
        .await
        .map_err(|e| format!("The update did not finish: {e}"))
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

#[derive(Clone, Serialize)]
struct UpgradeProgress {
    id: String,
    message: String,
}

/// Read-only. Works out what the pack would become on the target version and writes nothing.
#[tauri::command]
async fn upgrade_preview(app: AppHandle, core: Shared<'_>, id: String, target: String, options: Option<upgrade::plan::Options>) -> Res<upgrade::Plan> {
    let pack = id.clone();
    let progress = move |message: &str| {
        let _ = app.emit("upgrade-progress", UpgradeProgress { id: pack.clone(), message: message.into() });
    };
    upgrade::preview::preview(&core, &id, &target, options.unwrap_or_default(), &progress).await.map_err(s)
}

/// Writes upgrade-plan.json and upgrade-plan.md in a new folder under Berger's own exports folder, never in the pack.
#[tauri::command]
async fn export_upgrade_plan(core: Shared<'_>, plan: upgrade::Plan) -> Res<String> {
    let root = core.dirs.root.clone();
    let dir = tauri::async_runtime::spawn_blocking(move || upgrade::export::write(&plan, &root)).await.map_err(s)?.map_err(s)?;
    Ok(dir.to_string_lossy().into_owned())
}

// ---- Upgrading (Phase 3) ----

/// Builds the new pack from a plan. Progress comes as "upgrade-run" events. Running it again on an unfinished upgrade resumes it.
#[tauri::command]
async fn upgrade_run(app: AppHandle, core: Shared<'_>, id: String, target: String, options: Option<upgrade::plan::Options>) -> Res<upgrade::run::RunResult> {
    let notify: upgrade::run::Notify = Arc::new(move |e| {
        let _ = app.emit("upgrade-run", e);
    });
    let req = upgrade::run::Request { id, target, options: options.unwrap_or_default() };
    upgrade::run::run(&core, &upgrade::run::Live, req, notify, Arc::new(std::sync::atomic::AtomicBool::new(false))).await.map_err(s)
}

#[tauri::command]
fn upgrade_cancel(core: Shared, id: String) -> bool {
    upgrade::run::cancel(&core, &id)
}

#[tauri::command]
fn upgrade_incomplete(core: Shared) -> Vec<upgrade::run::Incomplete> {
    upgrade::run::incomplete(&core)
}

/// Deletes the new pack an upgrade made (and its world backup). Refuses anything else, and never touches the original.
#[tauri::command]
async fn upgrade_rollback(core: Shared<'_>, new_id: String) -> Res<()> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || upgrade::run::rollback(&c, &new_id)).await.map_err(s)?.map_err(s)
}

#[tauri::command]
fn upgrade_report(core: Shared, new_id: String) -> Option<upgrade::run::UpgradeReport> {
    let dir = core.instances.dir(&new_id).ok()?;
    serde_json::from_slice(&std::fs::read(dir.join(upgrade::run::REPORT_FILE)).ok()?).ok()
}

/// Starts the new pack for up to `secs` seconds (at most 120), stops it, and records whether it stayed up.
#[tauri::command]
async fn upgrade_test_launch(core: Shared<'_>, new_id: String, account: Option<String>, secs: Option<u64>) -> Res<upgrade::run::TestLaunch> {
    upgrade::run::test_launch(core.inner(), &new_id, account.as_deref(), secs.unwrap_or(120).clamp(10, 120)).await.map_err(s)
}

// ---- Moving the data folder ----

#[tauri::command]
fn data_move_preview(core: Shared, dest: String) -> datamove::Preview {
    datamove::preview(&core, &PathBuf::from(dest))
}

/// Copies and checks everything, then points Berger at the new folder. Progress comes as "data-move" events.
#[tauri::command]
async fn data_move_run(app: AppHandle, core: Shared<'_>, dest: String) -> Res<datamove::Moved> {
    let c = core.inner().clone();
    let notify: datamove::Notify = Arc::new(move |p| {
        let _ = app.emit("data-move", p);
    });
    tauri::async_runtime::spawn_blocking(move || datamove::run(&c, &PathBuf::from(dest), notify)).await.map_err(s)?.map_err(s)
}

#[tauri::command]
fn data_move_cancel() -> bool {
    datamove::cancel()
}

/// The folder left behind by the last move and what it holds, or nothing.
#[tauri::command]
async fn data_old_folder() -> Option<(String, u64)> {
    tauri::async_runtime::spawn_blocking(datamove::old_folder).await.ok().flatten()
}

#[tauri::command]
async fn data_delete_old(core: Shared<'_>) -> Res<u64> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || datamove::delete_previous(&c)).await.map_err(s)?.map_err(s)
}

/// First run and unplugged-drive checks. They do not need the core, because the core may be running in the wrong place.
#[tauri::command]
fn storage_status() -> datamove::Setup {
    datamove::setup()
}

#[tauri::command]
async fn storage_drives() -> Vec<datamove::Drive> {
    tauri::async_runtime::spawn_blocking(datamove::drives).await.unwrap_or_default()
}

/// First run: keep everything on this folder from now on (or the default place when none is given). Restart afterwards.
#[tauri::command]
fn storage_choose(dest: Option<String>) -> Res<()> {
    datamove::choose(dest.as_deref().map(Path::new)).map_err(s)
}

/// The drive with the data is not there and the person chose to start over in the default place.
#[tauri::command]
fn storage_forget() -> Res<()> {
    datamove::forget().map_err(s)
}

/// Starts Berger again so it opens the new data folder.
#[tauri::command]
fn restart_app(app: AppHandle) {
    app.restart()
}

// ---- Frame cost (Phase 4) ----

/// Reads a Spark export (or a Minecraft debug report) the person dropped or chose. Nothing is written to the pack.
#[tauri::command]
async fn tick_import_file(core: Shared<'_>, id: String, path: String, thread: Option<String>) -> Res<framecost::tick::TickReport> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || framecost::tick::import_file(&c, &id, &PathBuf::from(path), thread.as_deref())).await.map_err(s)?.map_err(s)
}

/// Fetches a Spark link once, keeps it, and reads it. This is the only frame cost call that uses the network.
#[tauri::command]
async fn tick_import_link(core: Shared<'_>, id: String, link: String, thread: Option<String>) -> Res<framecost::tick::TickReport> {
    framecost::tick::import_link(&core, &id, &link, thread.as_deref(), "https://spark.lucko.me").await.map_err(s)
}

#[tauri::command]
fn tick_latest(core: Shared, id: String) -> Option<framecost::tick::TickReport> {
    framecost::tick::latest(&core, &id)
}

#[tauri::command]
fn bench_probe_status(core: Shared, id: String) -> Res<framecost::bench::ProbeStatus> {
    framecost::bench::probe_status(&core, &id).map_err(s)
}

#[tauri::command]
async fn bench_worlds(core: Shared<'_>, id: String) -> Res<Vec<String>> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || framecost::bench::worlds(&c, &id)).await.map_err(s)?.map_err(s)
}

/// Copies the pack, measures the copy, deletes the copy. Progress comes as "frame-cost-bench" events.
#[tauri::command]
async fn bench_run(app: AppHandle, core: Shared<'_>, id: String, world: String, account: Option<String>, render_distance: Option<u32>, isolate: Vec<String>) -> Res<framecost::bench::Outcome> {
    let notify: framecost::bench::Notify = Arc::new(move |e| {
        let _ = app.emit("frame-cost-bench", e);
    });
    let req = framecost::bench::Request { id, world, account, render_distance: render_distance.unwrap_or(12), isolate, run_timeout_secs: None, poll_ms: None, passes: None, pass_seconds: None };
    framecost::bench::run(core.inner(), &framecost::bench::Live, req, notify, Arc::new(std::sync::atomic::AtomicBool::new(false))).await.map_err(s)
}

/// Stops the game, if it is running, and removes the copy.
#[tauri::command]
fn bench_cancel(core: Shared, id: String) -> bool {
    framecost::bench::cancel(&core, &id)
}

#[tauri::command]
fn bench_latest(core: Shared, id: String) -> Option<framecost::bench::BenchReport> {
    framecost::bench::latest(&core, &id)
}

// ---- Playing ----

#[derive(Clone, Serialize)]
struct GameLine {
    id: String,
    line: String,
}

#[derive(Clone, Serialize)]
struct GameExit {
    id: String,
    code: Option<i32>,
    secs: u64,
}

#[tauri::command]
async fn launch(app: AppHandle, core: Shared<'_>, id: String, account: Option<String>, target: Option<berger_core::quickplay::Target>) -> Res<()> {
    let (a, i) = (app.clone(), id.clone());
    let events: Events = Arc::new(move |e| match e {
        GameEvent::Log(line) => {
            let _ = a.emit("game-log", GameLine { id: i.clone(), line });
        }
        GameEvent::Exit { code, secs } => {
            let _ = a.emit("game-exit", GameExit { id: i.clone(), code, secs });
        }
    });
    core.inner().launch_into(&id, account.as_deref(), events, target).await.map_err(s)?;
    let _ = app.emit("game-started", id.clone());
    match core.settings.get().after_launch.as_str() {
        "minimize" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.minimize();
            }
        }
        "close" => app.exit(0),
        _ => {}
    }
    Ok(())
}

#[tauri::command]
fn kill_game(core: Shared, id: String) -> bool {
    core.kill(&id)
}

#[tauri::command]
fn running_games(core: Shared) -> Vec<String> {
    core.running()
}

// ---- Accounts ----

#[tauri::command]
fn list_accounts(core: Shared) -> Vec<AccountInfo> {
    core.accounts.list()
}

#[tauri::command]
async fn check_accounts(core: Shared<'_>) -> Res<()> {
    core.check_accounts().await;
    Ok(())
}

#[tauri::command]
async fn sign_in_start(core: Shared<'_>) -> Res<DeviceCode> {
    core.sign_in_start().await.map_err(s)
}

#[tauri::command]
async fn sign_in_poll(core: Shared<'_>, device_code: String) -> Res<bool> {
    core.sign_in_poll(&device_code).await.map_err(s)
}

#[tauri::command]
fn set_active_account(core: Shared, id: String) -> Res<()> {
    core.accounts.set_active(&id).map_err(s)
}

#[tauri::command]
fn remove_account(core: Shared, id: String) -> Res<()> {
    core.accounts.remove(&id).map_err(s)
}

#[tauri::command]
async fn skin_profile(core: Shared<'_>, account: Option<String>) -> Res<Profile> {
    core.skin_profile(account.as_deref()).await.map_err(s)
}

#[tauri::command]
async fn texture_data(core: Shared<'_>, url: String) -> Res<String> {
    core.texture_data(&url).await.map_err(s)
}

#[tauri::command]
async fn upload_skin(core: Shared<'_>, account: Option<String>, path: PathBuf, variant: String) -> Res<()> {
    core.upload_skin(account.as_deref(), &path, &variant).await.map_err(s)
}

#[tauri::command]
fn saved_skins(core: Shared) -> Vec<berger_core::skinlib::Saved> {
    core.saved_skins()
}

#[tauri::command]
fn save_skin(core: Shared, path: PathBuf, name: String, variant: String) -> Res<berger_core::skinlib::Saved> {
    core.save_skin(&path, &name, &variant).map_err(s)
}

#[tauri::command]
fn rename_saved_skin(core: Shared, id: String, name: String) -> Res<()> {
    core.rename_saved_skin(&id, &name).map_err(s)
}

#[tauri::command]
fn delete_saved_skin(core: Shared, id: String) -> Res<()> {
    core.delete_saved_skin(&id).map_err(s)
}

#[tauri::command]
fn saved_skin_data(core: Shared, id: String) -> Res<String> {
    core.saved_skin_data(&id).map_err(s)
}

#[tauri::command]
async fn wear_saved_skin(core: Shared<'_>, account: Option<String>, id: String) -> Res<()> {
    core.wear_saved_skin(account.as_deref(), &id).await.map_err(s)
}

/// A native file picker for a skin PNG.
#[tauri::command]
async fn pick_skin_file() -> Option<PathBuf> {
    tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().set_title("Choose a skin").add_filter("Skin picture", &["png"]).pick_file()).await.ok().flatten()
}

/// A native file picker for the background picture.
#[tauri::command]
async fn pick_wallpaper_file() -> Option<PathBuf> {
    tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().set_title("Choose a background picture").add_filter("Picture", &["png", "jpg", "jpeg", "webp"]).pick_file()).await.ok().flatten()
}

/// Keeps a shrunken copy of the picture as the background, and returns it for showing.
#[tauri::command]
async fn set_wallpaper(core: Shared<'_>, path: PathBuf) -> Res<String> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        c.set_wallpaper(&path)?;
        c.wallpaper_data().ok_or_else(|| berger_core::Error::Other("Could not keep that picture.".into()))
    })
    .await
    .map_err(s)?
    .map_err(s)
}

#[tauri::command]
async fn wallpaper_data(core: Shared<'_>) -> Res<Option<String>> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || c.wallpaper_data()).await.map_err(s)
}

#[tauri::command]
fn clear_wallpaper(core: Shared) {
    core.clear_wallpaper();
}

#[tauri::command]
async fn set_cape(core: Shared<'_>, account: Option<String>, cape: Option<String>) -> Res<()> {
    core.set_cape(account.as_deref(), cape.as_deref()).await.map_err(s)
}

// ---- Other launchers, pack editing, update notices ----

#[tauri::command]
fn scan_launchers(core: Shared) -> Vec<Found> {
    core.scan_launchers()
}

#[tauri::command]
fn check_launcher_folder(core: Shared, path: PathBuf) -> Option<Found> {
    core.check_launcher_folder(&path)
}

#[tauri::command]
fn scan_launcher_folder(core: Shared, path: PathBuf) -> Vec<Found> {
    core.scan_launcher_folder(&path)
}

/// A native folder picker, for choosing where another launcher keeps its instances.
#[tauri::command]
async fn pick_folder(title: String) -> Option<PathBuf> {
    tauri::async_runtime::spawn_blocking(move || rfd::FileDialog::new().set_title(title).pick_folder()).await.ok().flatten()
}

#[tauri::command]
fn import_launcher(app: AppHandle, core: Shared, path: PathBuf) -> Res<Instance> {
    let inst = core.begin_import(&path).map_err(s)?;
    start_install(app, core.inner().clone(), inst.id.clone(), Job::Import(path));
    Ok(inst)
}

#[tauri::command]
fn rename_instance(core: Shared, id: String, name: String) -> Res<()> {
    core.rename_instance(&id, &name).map_err(s)
}

#[tauri::command]
fn set_notes(core: Shared, id: String, notes: String) -> Res<()> {
    core.set_notes(&id, &notes).map_err(s)
}

#[tauri::command]
fn set_cover_file(core: Shared, id: String, path: PathBuf) -> Res<()> {
    core.set_cover_file(&id, &path).map_err(s)
}

#[tauri::command]
fn set_cover_data(core: Shared, id: String, data: String) -> Res<()> {
    core.set_cover_data(&id, &data).map_err(s)
}

#[tauri::command]
fn set_cover_screenshot(core: Shared, id: String, name: String) -> Res<()> {
    core.set_cover_screenshot(&id, &name).map_err(s)
}

#[tauri::command]
fn clear_cover(core: Shared, id: String) -> Res<()> {
    core.clear_cover(&id).map_err(s)
}

#[tauri::command]
fn cover_data(core: Shared, id: String) -> Res<Option<String>> {
    core.cover_data(&id).map_err(s)
}

#[tauri::command]
fn duplicate_instance(core: Shared, id: String, name: String, with_worlds: bool) -> Res<Instance> {
    core.duplicate_instance(&id, &name, with_worlds).map_err(s)
}

#[tauri::command]
fn mute_pack_updates(core: Shared, id: String, muted: bool) -> Res<()> {
    core.instances.set_mute_updates(&id, muted).map_err(s)
}

#[tauri::command]
async fn scan_updates(core: Shared<'_>) -> Res<Vec<PackUpdates>> {
    Ok(core.scan_updates().await)
}

#[tauri::command]
async fn app_update(core: Shared<'_>) -> Res<Option<AppUpdate>> {
    Ok(core.app_update().await)
}

#[tauri::command]
fn skin_file_data(core: Shared, path: PathBuf) -> Res<String> {
    core.skin_file_data(&path).map_err(s)
}

// ---- Pack safety, logs, tags ----

#[tauri::command]
fn list_backups(core: Shared, id: String) -> Res<Vec<Backup>> {
    core.backups(&id).map_err(s)
}

/// Jar Audit. Hashing and scanning run off the UI thread inside the core.
#[tauri::command]
async fn audit_mods(core: Shared<'_>, id: String, refresh: bool) -> Res<berger_core::audit::Report> {
    core.audit(&id, refresh).await.map_err(s)
}

#[tauri::command]
fn quarantine_mod(core: Shared, id: String, name: String, reason: String) -> Res<berger_core::audit::Quarantined> {
    core.quarantine_mod(&id, &name, &reason).map_err(s)
}

#[tauri::command]
fn restore_mod(core: Shared, id: String, stored: String) -> Res<String> {
    core.restore_mod(&id, &stored).map_err(s)
}

#[tauri::command]
fn list_quarantined(core: Shared, id: String) -> Res<Vec<berger_core::audit::Quarantined>> {
    core.quarantined(&id).map_err(s)
}

#[tauri::command]
fn create_backup(core: Shared, id: String) -> Res<Option<Backup>> {
    core.create_backup(&id).map_err(s)
}

#[tauri::command]
fn restore_backup(core: Shared, id: String, name: String) -> Res<()> {
    core.restore_backup(&id, &name).map_err(s)
}

#[tauri::command]
fn delete_backup(core: Shared, id: String, name: String) -> Res<()> {
    core.delete_backup(&id, &name).map_err(s)
}

#[tauri::command]
fn list_places(core: Shared, id: String) -> Res<berger_core::quickplay::Places> {
    core.places(&id).map_err(s)
}

#[tauri::command]
fn jump_back(core: Shared) -> Option<berger_core::JumpBack> {
    core.jump_back()
}

#[tauri::command]
async fn server_status(core: Shared<'_>, address: String) -> Res<Option<berger_core::upgrade::servers::Status>> {
    Ok(core.server_status(&address).await)
}

#[tauri::command]
async fn storage_report(core: Shared<'_>) -> Res<berger_core::storage::Report> {
    let c = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || c.storage()).await.map_err(s)
}

#[tauri::command]
fn files_list(core: Shared, id: String, path: String) -> Res<Vec<berger_core::files::Entry>> {
    core.files_list(&id, &path).map_err(s)
}

#[tauri::command]
fn files_read(core: Shared, id: String, path: String) -> Res<berger_core::files::TextFile> {
    core.files_read(&id, &path).map_err(s)
}

#[tauri::command]
fn files_write(core: Shared, id: String, path: String, text: String, expected_ms: u64) -> Res<()> {
    core.files_write(&id, &path, &text, expected_ms).map_err(s)
}

#[tauri::command]
fn files_versions(core: Shared, id: String, path: String) -> Res<Vec<(String, u64)>> {
    core.files_versions(&id, &path).map_err(s)
}

#[tauri::command]
fn files_read_version(core: Shared, id: String, name: String) -> Res<String> {
    core.files_read_version(&id, &name).map_err(s)
}

/// The mods this pack needs and does not have switched on, and whether each can be downloaded for this pack.
#[tauri::command]
async fn pack_needs(core: Shared<'_>, id: String) -> Res<Vec<berger_core::health::Need>> {
    core.pack_needs(&id).await.map_err(s)
}

#[tauri::command]
fn crash_info(core: Shared, id: String) -> Res<berger_core::logs::CrashInfo> {
    core.crash_info(&id).map_err(s)
}

#[tauri::command]
fn list_logs(core: Shared, id: String) -> Res<Vec<LogFile>> {
    core.logs(&id).map_err(s)
}

#[derive(Serialize)]
struct LogText {
    text: String,
    findings: Vec<Finding>,
    /// Lines in the part of the log that was read, and how many of them are folded away.
    lines: usize,
    hidden: usize,
}

#[tauri::command]
fn read_log(core: Shared, id: String, name: String, full: Option<bool>) -> Res<LogText> {
    core.read_log(&id, &name, full.unwrap_or(false)).map(|(c, findings)| LogText { text: c.text, findings, lines: c.lines, hidden: c.hidden }).map_err(s)
}

#[tauri::command]
fn set_tags(core: Shared, id: String, tags: Vec<String>) -> Res<()> {
    core.instances.set_tags(&id, tags).map_err(s)
}

#[tauri::command]
fn shared_folders(core: Shared) -> Vec<String> {
    core.shared_folders()
}

// ---- Modrinth depth ----

#[tauri::command]
async fn check_updates(core: Shared<'_>, id: String) -> Res<Vec<Update>> {
    core.check_updates(&id).await.map_err(s)
}

#[tauri::command]
async fn install_version(core: Shared<'_>, id: String, version_id: String) -> Res<Record> {
    core.install_version(&id, &version_id).await.map_err(s)
}

#[tauri::command]
async fn project_versions(core: Shared<'_>, id: String, project: String) -> Res<Vec<Version>> {
    core.project_versions(&id, &project).await.map_err(s)
}

#[tauri::command]
async fn version_info(core: Shared<'_>, version_id: String) -> Res<Version> {
    core.version_info(&version_id).await.map_err(s)
}

#[tauri::command]
async fn pack_health(core: Shared<'_>, id: String) -> Res<Health> {
    core.health(&id).await.map_err(s)
}

#[derive(Serialize)]
struct SpeedResult {
    installed: Vec<String>,
    skipped: Vec<String>,
}

#[tauri::command]
async fn speed_pack(core: Shared<'_>, id: String) -> Res<SpeedResult> {
    core.install_speed_pack(&id).await.map(|(installed, skipped)| SpeedResult { installed, skipped }).map_err(s)
}

/// What "Make it faster" would change for this pack. Nothing is changed until the person says so.
#[tauri::command]
async fn speed_plan(core: Shared<'_>, id: String) -> Res<berger_core::speedup::Plan> {
    core.speed_plan(&id).await.map_err(s)
}

#[tauri::command]
fn check_mrpack(core: Shared, path: PathBuf) -> Res<PackReport> {
    core.check_mrpack(&path).map_err(s)
}

/// Gets a modpack from Modrinth and makes a pack out of it. The mods download in the background, like any new pack.
#[tauri::command]
async fn install_modrinth_pack(app: AppHandle, core: Shared<'_>, project: String) -> Res<Instance> {
    let (path, version) = core.download_modpack(&project).await.map_err(s)?;
    match core.begin_mrpack(&path) {
        Ok(inst) => {
            let _ = core.save_modpack_link(&inst.id, &project, &inst.name, &version);
            start_install(app, core.inner().clone(), inst.id.clone(), Job::Modpack(path));
            Ok(inst)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(s(e))
        }
    }
}

#[tauri::command]
fn play_sessions(core: Shared) -> Vec<berger_core::sessions::Session> {
    core.play_sessions()
}

/// A newer version of the modpack this pack came from, or nothing.
#[tauri::command]
async fn modpack_update(core: Shared<'_>, id: String) -> Res<Option<berger_core::modpack::Update>> {
    core.modpack_update(&id).await.map_err(s)
}

/// Gets the newest version of this pack's modpack as a NEW pack, and leaves the old one exactly as it is.
#[tauri::command]
async fn update_modpack(app: AppHandle, core: Shared<'_>, id: String) -> Res<Instance> {
    let link = core.modpack_link(&id).ok_or_else(|| "This pack did not come from a Modrinth modpack.".to_string())?;
    let (path, version) = core.download_modpack(&link.project_id).await.map_err(s)?;
    match core.begin_mrpack(&path) {
        Ok(inst) => {
            let name = format!("{} {}", link.title, version.version_number);
            let _ = core.rename_instance(&inst.id, &name);
            let _ = core.save_modpack_link(&inst.id, &link.project_id, &link.title, &version);
            start_install(app, core.inner().clone(), inst.id.clone(), Job::Modpack(path));
            core.instances.get(&inst.id).map_err(s)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            Err(s(e))
        }
    }
}

#[tauri::command]
fn import_mrpack(app: AppHandle, core: Shared, path: PathBuf) -> Res<Instance> {
    let inst = core.begin_mrpack(&path).map_err(s)?;
    start_install(app, core.inner().clone(), inst.id.clone(), Job::Mrpack(path));
    Ok(inst)
}

// ---- Server builder (developer mode) ----

#[derive(serde::Serialize)]
struct ServerCatalog {
    hosts: &'static [berger_core::server::HostInfo],
    software: &'static [berger_core::server::SoftwareInfo],
    props: &'static [berger_core::server::PropInfo],
}

#[tauri::command]
fn server_catalog() -> ServerCatalog {
    ServerCatalog { hosts: &berger_core::server::HOSTS, software: &berger_core::server::SOFTWARE, props: &berger_core::server::PROPS }
}

#[tauri::command]
fn server_config(core: Shared, id: String) -> Res<berger_core::server::ServerConfig> {
    core.server_config(&id).map_err(s)
}

#[tauri::command]
fn server_save(core: Shared, id: String, config: berger_core::server::ServerConfig) -> Res<()> {
    core.server_save(&id, &config).map_err(s)
}

#[tauri::command]
async fn server_plan(core: Shared<'_>, id: String) -> Res<berger_core::server::ServerPlan> {
    core.server_plan(&id).await.map_err(s)
}

#[tauri::command]
async fn server_build(core: Shared<'_>, id: String) -> Res<berger_core::server::Built> {
    core.server_build(&id, &berger_core::download::quiet()).await.map_err(s)
}

#[tauri::command]
fn server_open(core: Shared, id: String) -> Res<()> {
    core.server_open(&id).map_err(s)
}

// ---- Sharing a pack as a code ----

/// A code for a pack. With `updates`, friends who turn on updates can take later changes.
#[tauri::command]
fn share_export(core: Shared, id: String, updates: bool) -> Res<String> {
    core.share_export(&id, updates).map_err(s)
}

#[tauri::command]
async fn share_preview(core: Shared<'_>, code: String) -> Res<berger_core::share::Preview> {
    core.share_preview(&code).await.map_err(s)
}

/// Makes the pack at once and fills it in the background, like importing a modpack file.
#[tauri::command]
fn share_install(app: AppHandle, core: Shared, code: String) -> Res<Instance> {
    let inst = core.share_begin(&code).map_err(s)?;
    start_install(app, core.inner().clone(), inst.id.clone(), Job::Share(code));
    Ok(inst)
}

#[tauri::command]
async fn share_apply(core: Shared<'_>, id: String, code: String) -> Res<berger_core::share::Applied> {
    core.share_apply(&id, &code, &berger_core::download::quiet()).await.map_err(s)
}

#[tauri::command]
fn set_accept_updates(core: Shared, id: String, on: bool) -> Res<()> {
    core.set_accept_updates(&id, on).map_err(s)
}

#[tauri::command]
fn set_game_sync(core: Shared, id: String, share: bool) -> Res<()> {
    core.set_game_sync(&id, share).map_err(s)
}

/// Writes `<pack>/exports/<id>.mrpack` and returns where it went.
#[tauri::command]
async fn export_mrpack(core: Shared<'_>, id: String) -> Res<String> {
    let dir = core.pack_folder(&id, None).map_err(s)?.join("exports");
    std::fs::create_dir_all(&dir).map_err(s)?;
    let dest = dir.join(format!("{id}.mrpack"));
    core.export_mrpack(&id, &dest).await.map_err(s)?;
    Ok(dest.to_string_lossy().into_owned())
}

// ---- Computer and screenshots ----

#[tauri::command]
fn hardware_scan() -> Hardware {
    hardware::scan()
}

#[tauri::command]
fn hardware_tiers(ram_mb: u64, cores: usize) -> Vec<Tier> {
    hardware::tiers(ram_mb, cores)
}

#[tauri::command]
fn list_screenshots(core: Shared, id: Option<String>) -> Res<Vec<Shot>> {
    core.screenshots(id.as_deref()).map_err(s)
}

#[tauri::command]
fn screenshot_data(core: Shared, id: String, name: String) -> Res<String> {
    core.screenshot_data(&id, &name).map_err(s)
}

#[tauri::command]
fn delete_screenshot(core: Shared, id: String, name: String) -> Res<()> {
    core.delete_screenshot(&id, &name).map_err(s)
}

fn main() {
    let core = Core::new().expect("could not start Berger core");
    core.presence_refresh();
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().pubkey(updater_key().unwrap_or_default()).build())
        .manage(Arc::new(core))
        .invoke_handler(tauri::generate_handler![
            list_instances,
            audit_mods,
            quarantine_mod,
            restore_mod,
            list_quarantined,
            create_instance,
            install_game,
            set_favorite,
            delete_instance,
            mc_versions,
            search_mods,
            plan_install,
            install_project,
            installed_projects,
            installed_records,
            scan_launchers,
            check_launcher_folder,
            scan_launcher_folder,
            pick_folder,
            import_launcher,
            rename_instance,
            set_notes,
            set_cover_file,
            set_cover_screenshot,
            set_cover_data,
            clear_cover,
            cover_data,
            duplicate_instance,
            mute_pack_updates,
            scan_updates,
            app_update,
            skin_file_data,
            saved_skins,
            save_skin,
            rename_saved_skin,
            delete_saved_skin,
            saved_skin_data,
            wear_saved_skin,
            pick_skin_file,
            pick_wallpaper_file,
            set_wallpaper,
            wallpaper_data,
            clear_wallpaper,
            open_url,
            list_content,
            toggle_content,
            remove_content,
            add_files,
            open_folder,
            get_settings,
            save_settings,
            discord_available,
            save_overrides,
            default_settings,
            copy_pack_settings,
            system_info,
            recommended_memory,
            detect_java,
            resource_summary,
            pack_counts,
            upgrade_preview,
            upgrade_run,
            upgrade_cancel,
            upgrade_incomplete,
            upgrade_rollback,
            upgrade_report,
            upgrade_test_launch,
            export_upgrade_plan,
            storage_status,
            storage_drives,
            storage_choose,
            storage_forget,
            data_move_preview,
            data_move_run,
            data_move_cancel,
            data_old_folder,
            data_delete_old,
            restart_app,
            tick_import_file,
            tick_import_link,
            tick_latest,
            bench_probe_status,
            bench_worlds,
            bench_run,
            bench_cancel,
            bench_latest,
            launch,
            kill_game,
            running_games,
            list_accounts,
            sign_in_start,
            sign_in_poll,
            set_active_account,
            remove_account,
            skin_profile,
            check_accounts,
            texture_data,
            upload_skin,
            set_cape,
            list_backups,
            list_places,
            jump_back,
            server_status,
            storage_report,
            files_list,
            files_read,
            files_write,
            files_versions,
            files_read_version,
            create_backup,
            restore_backup,
            delete_backup,
            list_logs,
            crash_info,
            pack_needs,
            read_log,
            set_tags,
            shared_folders,
            check_updates,
            app_update_check,
            app_update_install,
            install_version,
            project_versions,
            version_info,
            pack_health,
            speed_pack,
            speed_plan,
            check_mrpack,
            import_mrpack,
            install_modrinth_pack,
            modpack_update,
            play_sessions,
            update_modpack,
            installed_icons,
            server_catalog,
            server_config,
            server_save,
            server_plan,
            server_build,
            server_open,
            share_export,
            share_preview,
            share_install,
            share_apply,
            set_accept_updates,
            set_game_sync,
            export_mrpack,
            hardware_scan,
            hardware_tiers,
            list_screenshots,
            screenshot_data,
            delete_screenshot
        ])
        .run(tauri::generate_context!())
        .expect("error while running Berger Launcher");
}
