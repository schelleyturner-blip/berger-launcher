//! App settings, per-pack overrides, and the performance presets.
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::Mutex};

/// The colors a person can change, per light or dark mode. Anything else is dropped when settings are saved.
pub const COLOR_KEYS: [&str; 14] = [
    "bg-base", "bg-sidebar", "bg-raised", "bg-overlay", "bg-input", "text-1", "text-2", "text-3", "btn-primary-bg", "btn-primary-fg", "ok", "warn", "bad", "info",
];

/// Keep only known color names with a plain #rrggbb value.
pub fn clean_colors(m: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    m.iter()
        .filter(|(k, v)| COLOR_KEYS.contains(&k.as_str()) && v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit()))
        .map(|(k, v)| (k.clone(), v.to_ascii_lowercase()))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // Appearance
    /// A preset name like "graphite", or a custom "#rrggbb" color.
    pub accent: String,
    /// "dark" (Charcoal, the default), "light" (Paper) or "system".
    pub theme: String,
    /// Ping the servers in a pack's server list while previewing an upgrade.
    pub ping_servers: bool,
    // Performance
    pub memory_mb: u32,
    /// "default", "optimized" or "custom"
    pub jvm_preset: String,
    pub jvm_args: String,
    /// None means Berger picks the right Java for each Minecraft version.
    pub java_path: Option<String>,
    pub max_downloads: u32,
    // Game window
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    /// "keep", "minimize" or "close": what the launcher does once the game starts
    pub after_launch: String,
    pub show_console: bool,
    // Launch hooks (run when launching exists)
    pub pre_launch: String,
    pub wrapper: String,
    pub post_exit: String,
    /// One KEY=VALUE per line
    pub env: String,
    // Launcher
    pub check_updates: bool,
    /// Only for developers: use a different Azure app id than the one built in. Empty means the built-in one.
    pub client_id: String,
    /// Offer snapshots and pre-releases when making a pack.
    pub show_snapshots: bool,
    /// Hide CurseForge results once they exist.
    pub hide_curseforge: bool,
    /// Opt in to crash reports. Nothing is sent yet; this only records the choice.
    pub crash_reports: bool,
    /// How many automatic backups to keep per pack.
    pub max_backups: u32,
    /// Show "Playing Minecraft with Berger Launcher" on Discord. Needs the Discord app open on this computer.
    pub discord_presence: bool,
    /// Also say which pack is being played. Off by default, since a pack name can be personal.
    pub discord_show_pack: bool,
    /// A Discord application id to use instead of Berger's own. For developers.
    pub discord_app_id: String,
    /// The mascot wears a hat that matches the season.
    pub mascot_hats: bool,
    /// Tiny click sounds in the launcher.
    pub ui_sounds: bool,
    /// Save a backup of a pack's mods and settings before Berger changes them (install, update, remove, add files).
    pub backup_first: bool,
    /// Tell me when mods in my packs have updates.
    pub notify_mods: bool,
    // Jar Audit
    /// When on, Jar Audit makes no network calls and answers from its local cache and scan only.
    pub audit_offline: bool,
    /// When on, a jar flagged by the scan stops the game from launching. Off by default: flagged only warns.
    pub block_flagged: bool,
    /// Address of a CurseForge lookup proxy. Empty means CurseForge is not asked.
    pub curseforge_proxy: String,
    // Shared game settings across packs. Each is off until you turn it on.
    pub sync_options: bool,
    pub sync_servers: bool,
    pub sync_resourcepacks: bool,
    /// Keep the mods you added, turned off or removed when a shared pack updates.
    pub keep_tweaks: bool,
    // Developer mode. Off until you turn it on, and each tool has its own switch.
    pub developer: bool,
    pub dev_server: bool,
    // Customize colors. Only the colors you changed are stored, one set per mode.
    pub colors_light: BTreeMap<String, String>,
    pub colors_dark: BTreeMap<String, String>,
    /// Small transitions and fades. Turn off for none at all.
    pub animations: bool,
    // Background of the main part of the window. The top bar and the side bar stay solid.
    /// "stars" (the default), "solid", "gradient" or "picture"
    pub bg_kind: String,
    /// Gradient look: "dithered", "straight" or "diagonal"
    pub bg_style: String,
    /// Gradient pixel size: "chunky", "medium" or "fine"
    pub bg_pixel: String,
    /// How far the gradient is pushed from the plain color, 30 to 200.
    pub bg_contrast: u32,
    /// How much of a darkening veil sits over a picture, 0 to 90, so text stays readable.
    pub bg_veil: u32,
    /// Turn the picture into chunky pixels.
    pub bg_pixelate: bool,
    /// How many lone stars the constellation background has, 1 (nearly empty) to 5 (packed). 3 is the classic sky.
    pub bg_star_density: u32,
    /// How many constellations the background has, 1 to 5. Pegasus is not more likely at any level.
    pub bg_const_density: u32,
}

/// Berger's own Microsoft (Azure) app id. It is public by design: it names the app, it is not a secret.
pub const BUILT_IN_APP_ID: &str = "10e8ab37-dc49-4f80-a5d8-5c5bbffdddc8";

impl Settings {
    /// Keeps the background choices to values the UI knows, whatever was typed into the file.
    fn clean_background(&mut self) {
        let pick = |v: &mut String, ok: &[&str], dflt: &str| {
            if !ok.contains(&v.as_str()) {
                *v = dflt.into();
            }
        };
        pick(&mut self.bg_kind, &["stars", "solid", "gradient", "picture"], "stars");
        pick(&mut self.bg_style, &["dithered", "straight", "diagonal"], "dithered");
        pick(&mut self.bg_pixel, &["chunky", "medium", "fine"], "chunky");
        self.bg_contrast = self.bg_contrast.clamp(30, 200);
        self.bg_veil = self.bg_veil.min(90);
        self.bg_star_density = self.bg_star_density.clamp(1, 5);
        self.bg_const_density = self.bg_const_density.clamp(1, 5);
    }

    /// The Microsoft app id to sign in with: the built-in one, unless a developer typed their own.
    pub fn app_id(&self) -> &str {
        let own = self.client_id.trim();
        if own.is_empty() { BUILT_IN_APP_ID } else { own }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            accent: "cream".into(),
            theme: "dark".into(),
            ping_servers: true,
            memory_mb: 4096,
            jvm_preset: "default".into(),
            jvm_args: String::new(),
            java_path: None,
            max_downloads: 8,
            width: 1280,
            height: 720,
            fullscreen: false,
            after_launch: "keep".into(),
            show_console: false,
            pre_launch: String::new(),
            wrapper: String::new(),
            post_exit: String::new(),
            env: String::new(),
            check_updates: true,
            client_id: String::new(),
            show_snapshots: false,
            hide_curseforge: false,
            crash_reports: false,
            max_backups: 10,
            backup_first: true,
            discord_presence: false,
            discord_show_pack: false,
            discord_app_id: String::new(),
            mascot_hats: true,
            ui_sounds: true,
            notify_mods: true,
            audit_offline: false,
            block_flagged: false,
            curseforge_proxy: String::new(),
            sync_options: false,
            sync_servers: false,
            sync_resourcepacks: false,
            keep_tweaks: false,
            developer: false,
            dev_server: false,
            colors_light: BTreeMap::new(),
            colors_dark: BTreeMap::new(),
            animations: true,
            bg_kind: "stars".into(),
            bg_style: "dithered".into(),
            bg_pixel: "chunky".into(),
            bg_contrast: 70,
            bg_veil: 55,
            bg_pixelate: false,
            bg_star_density: 3,
            bg_const_density: 3,
        }
    }
}

/// Settings a single pack can change. Anything left empty uses the global value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overrides {
    pub memory_mb: Option<u32>,
    pub jvm_preset: Option<String>,
    pub jvm_args: Option<String>,
    pub java_path: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fullscreen: Option<bool>,
}

impl Settings {
    /// The settings that actually apply to a pack.
    pub fn resolve(&self, o: &Overrides) -> Settings {
        let mut s = self.clone();
        if let Some(v) = o.memory_mb { s.memory_mb = v }
        if let Some(v) = &o.jvm_preset { s.jvm_preset = v.clone() }
        if let Some(v) = &o.jvm_args { s.jvm_args = v.clone() }
        if let Some(v) = &o.java_path { s.java_path = Some(v.clone()) }
        if let Some(v) = o.width { s.width = v }
        if let Some(v) = o.height { s.height = v }
        if let Some(v) = o.fullscreen { s.fullscreen = v }
        s
    }
}

/// G1 settings tuned for clients, from the AllTheMods client guide: short pauses, big regions.
const OPTIMIZED: &str = "-XX:+UnlockExperimentalVMOptions -XX:+UseG1GC -XX:G1NewSizePercent=20 -XX:G1ReservePercent=20 -XX:MaxGCPauseMillis=50 -XX:G1HeapRegionSize=32M";

pub fn jvm_flags(preset: &str, custom: &str) -> Vec<String> {
    let text = match preset {
        "optimized" => OPTIMIZED,
        "custom" => custom,
        _ => "",
    };
    text.split_whitespace().map(str::to_owned).collect()
}

/// A starting point for the memory slider, based on how many mods the pack has.
/// Never more than half the computer's RAM, never less than 2 GB.
pub fn recommended_memory_mb(mod_count: usize, total_mb: u64) -> u32 {
    let want: u32 = match mod_count {
        0 => 3072,
        1..=49 => 4096,
        50..=149 => 6144,
        _ => 8192,
    };
    want.min((total_mb / 2) as u32).max(2048)
}

pub fn total_memory_mb() -> u64 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.total_memory() / (1024 * 1024)
}

/// Saved as `settings.json`. Missing or broken files just fall back to defaults.
pub struct Store {
    path: PathBuf,
    cur: Mutex<Settings>,
}

impl Store {
    pub fn open(path: PathBuf) -> Self {
        let mut cur: Settings = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // The teal and the Graphite that older versions used as the default are now the Cream preset.
        if cur.accent == "#5eead4" || cur.accent == "graphite" {
            cur.accent = "cream".into();
        }
        cur.clean_background();
        Self { path, cur: Mutex::new(cur) }
    }
    pub fn get(&self) -> Settings {
        self.cur.lock().unwrap().clone()
    }
    pub fn set(&self, mut s: Settings) -> Result<()> {
        s.colors_light = clean_colors(&s.colors_light);
        s.colors_dark = clean_colors(&s.colors_dark);
        s.clean_background();
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&self.path, serde_json::to_vec_pretty(&s)?)?;
        *self.cur.lock().unwrap() = s;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_app_id_is_used_unless_a_developer_sets_their_own() {
        let mut s = Settings::default();
        assert_eq!(s.app_id(), BUILT_IN_APP_ID);
        s.client_id = "   ".into();
        assert_eq!(s.app_id(), BUILT_IN_APP_ID);
        s.client_id = " 11111111-2222-3333-4444-555555555555 ".into();
        assert_eq!(s.app_id(), "11111111-2222-3333-4444-555555555555");
    }

    #[test]
    fn densities_default_to_the_classic_sky_and_stay_between_one_and_five() {
        let d = Settings::default();
        assert_eq!((d.bg_star_density, d.bg_const_density), (3, 3));
        let mut s = Settings { bg_star_density: 0, bg_const_density: 99, ..Settings::default() };
        s.clean_background();
        assert_eq!((s.bg_star_density, s.bg_const_density), (1, 5));
    }

    #[test]
    fn background_defaults_to_constellations_and_stays_in_range() {
        let d = Settings::default();
        assert_eq!((d.bg_kind.as_str(), d.bg_style.as_str(), d.bg_pixel.as_str(), d.bg_contrast), ("stars", "dithered", "chunky", 70));
        let dir = std::env::temp_dir().join(format!("berger-bg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::open(dir.join("s.json"));
        store.set(Settings { bg_kind: "laser".into(), bg_contrast: 9000, bg_veil: 500, bg_pixel: "x".into(), ..Settings::default() }).unwrap();
        let s = store.get();
        assert_eq!((s.bg_kind.as_str(), s.bg_contrast, s.bg_veil, s.bg_pixel.as_str()), ("stars", 200, 90, "chunky"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn overrides_only_change_what_they_set() {
        let g = Settings::default();
        let o = Overrides { memory_mb: Some(8192), fullscreen: Some(true), ..Default::default() };
        let r = g.resolve(&o);
        assert_eq!(r.memory_mb, 8192);
        assert!(r.fullscreen);
        assert_eq!(r.width, g.width);
        assert_eq!(g.resolve(&Overrides::default()), g);
    }

    #[test]
    fn only_real_colors_are_kept() {
        let mut m = BTreeMap::new();
        m.insert("bg-base".to_owned(), "#ABCDEF".to_owned());
        m.insert("bg-sidebar".to_owned(), "red".to_owned());
        m.insert("evil".to_owned(), "#000000".to_owned());
        m.insert("text-1".to_owned(), "#12345".to_owned());
        let c = clean_colors(&m);
        assert_eq!(c.len(), 1);
        assert_eq!(c["bg-base"], "#abcdef");
        assert!(Settings::default().animations);
    }

    #[test]
    fn presets_make_flags() {
        assert!(jvm_flags("default", "ignored").is_empty());
        assert!(jvm_flags("optimized", "").contains(&"-XX:+UseG1GC".to_string()));
        assert_eq!(jvm_flags("custom", "-Xa  -Xb"), ["-Xa", "-Xb"]);
    }

    #[test]
    fn memory_recommendation_is_capped() {
        assert_eq!(recommended_memory_mb(0, 16384), 3072);
        assert_eq!(recommended_memory_mb(60, 16384), 6144);
        assert_eq!(recommended_memory_mb(300, 16384), 8192);
        assert_eq!(recommended_memory_mb(300, 8192), 4096); // half of 8 GB
        assert_eq!(recommended_memory_mb(300, 2048), 2048); // never under 2 GB
    }

    #[test]
    fn store_round_trips_and_survives_garbage() {
        let dir = std::env::temp_dir().join(format!("berger-set-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");
        let s = Store::open(path.clone());
        assert_eq!(s.get(), Settings::default());
        let changed = Settings { accent: "#f87171".into(), ..Settings::default() };
        s.set(changed.clone()).unwrap();
        assert_eq!(Store::open(path.clone()).get(), changed);
        fs::write(&path, "not json").unwrap();
        assert_eq!(Store::open(path).get(), Settings::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn old_files_missing_new_fields_still_load() {
        let s: Settings = serde_json::from_str(r##"{"accent":"#fff"}"##).unwrap();
        assert_eq!(s.memory_mb, 4096);
        assert_eq!(s.theme, "dark");
        // Jar Audit starts out online, never blocking, with no CurseForge proxy.
        assert!(!s.audit_offline && !s.block_flagged && s.curseforge_proxy.is_empty());
    }

    #[test]
    fn old_default_accents_become_cream() {
        let dir = std::env::temp_dir().join(format!("berger-set2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r##"{"accent":"#5eead4"}"##).unwrap();
        assert_eq!(Store::open(path.clone()).get().accent, "cream");
        fs::write(&path, r##"{"accent":"graphite"}"##).unwrap();
        assert_eq!(Store::open(path.clone()).get().accent, "cream");
        fs::write(&path, r##"{"accent":"#f87171"}"##).unwrap();
        assert_eq!(Store::open(path).get().accent, "#f87171");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn this_machine_has_some_ram() {
        assert!(total_memory_mb() > 0);
    }
}
