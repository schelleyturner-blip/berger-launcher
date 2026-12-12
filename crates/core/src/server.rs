//! Server builder: turn a pack into the files a Minecraft server needs.
//!
//! Berger works out which mods belong on a server (Modrinth says which ones run there), shows the list so the person
//! can overrule it, then writes a folder and a zip: the mods, the config, a settings file, and either the server program
//! with start scripts (for a computer or VPS you run yourself) or just the files a hosting panel asks you to upload.
//! Nothing is uploaded anywhere. Berger only prepares the files.
use crate::{
    content::{self, Kind},
    download::{self, File, Progress, Report},
    install::Record,
    loader, Core, Error, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct HostInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// True when you run the server program yourself, so Berger adds it and start scripts.
    pub runs_jar: bool,
    pub note: &'static str,
}

const PANEL_NOTE: &str = "This host runs the server program for you. In its panel, pick the same Minecraft version and loader as the pack, then upload what is in the zip.";

pub const HOSTS: [HostInfo; 4] = [
    HostInfo { id: "pebble", name: "Pebble Host", runs_jar: false, note: PANEL_NOTE },
    HostInfo { id: "apex", name: "Apex Hosting", runs_jar: false, note: PANEL_NOTE },
    HostInfo { id: "panel", name: "Another hosting panel", runs_jar: false, note: PANEL_NOTE },
    HostInfo { id: "self", name: "My own computer or VPS", runs_jar: true, note: "Berger adds the server program and start scripts, so it runs with one double click." },
];

#[derive(Debug, Serialize)]
pub struct SoftwareInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub note: &'static str,
    /// Berger can download this one itself.
    pub can_fetch: bool,
}

pub const SOFTWARE: [SoftwareInfo; 3] = [
    SoftwareInfo { id: "auto", name: "Same as the pack", note: "Fabric packs get a Fabric server. Other loaders are not fetched yet.", can_fetch: true },
    SoftwareInfo { id: "paper", name: "Paper (plugins)", note: "Runs plugins, not mods. The pack's mods are left out.", can_fetch: true },
    SoftwareInfo { id: "vanilla", name: "Vanilla", note: "Plain Minecraft, no mods.", can_fetch: true },
];

#[derive(Debug, Serialize)]
pub struct PropInfo {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    /// "text", "number", "bool" or "choice"
    pub kind: &'static str,
    pub default: &'static str,
    pub choices: &'static [&'static str],
}

const fn prop(key: &'static str, label: &'static str, hint: &'static str, kind: &'static str, default: &'static str) -> PropInfo {
    PropInfo { key, label, hint, kind, default, choices: &[] }
}

pub const PROPS: [PropInfo; 20] = [
    prop("motd", "Message of the day", "The line players see under the server name.", "text", "A Minecraft Server"),
    prop("max-players", "Player limit", "How many people can be on at once.", "number", "20"),
    PropInfo { key: "difficulty", label: "Difficulty", hint: "How hard the game is for everyone.", kind: "choice", default: "easy", choices: &["peaceful", "easy", "normal", "hard"] },
    PropInfo { key: "gamemode", label: "Game mode", hint: "What new players start in.", kind: "choice", default: "survival", choices: &["survival", "creative", "adventure", "spectator"] },
    prop("hardcore", "Hardcore", "One life. Players die for good.", "bool", "false"),
    prop("pvp", "Players can hurt each other", "Turn off for a friendly server.", "bool", "true"),
    prop("online-mode", "Check accounts with Mojang", "Keep this on so only real accounts can join.", "bool", "true"),
    prop("white-list", "Whitelist", "Only people you add can join.", "bool", "false"),
    prop("enforce-whitelist", "Kick people not on the whitelist", "Applies when you change the whitelist while it is running.", "bool", "false"),
    prop("view-distance", "View distance", "How many chunks players see. Lower is lighter on the server.", "number", "10"),
    prop("simulation-distance", "Simulation distance", "How far from a player things like crops and mobs keep running.", "number", "10"),
    prop("server-port", "Port", "Leave this alone unless your host or router needs another one.", "number", "25565"),
    prop("level-name", "World folder name", "The folder the world is saved in.", "text", "world"),
    prop("level-seed", "World seed", "Leave empty for a random world.", "text", ""),
    prop("spawn-protection", "Spawn protection", "Blocks around spawn that only operators can change. 0 turns it off.", "number", "16"),
    prop("allow-flight", "Allow flying", "Needed by some mods. Off kicks people who float.", "bool", "false"),
    prop("allow-nether", "Nether", "Turn off to close the Nether.", "bool", "true"),
    prop("spawn-monsters", "Monsters", "Turn off for no hostile mobs.", "bool", "true"),
    prop("enable-command-block", "Command blocks", "Allow command blocks to run.", "bool", "false"),
    prop("max-world-size", "Biggest world radius", "How far from the center the world can grow, in blocks.", "number", "29999984"),
];

/// What the person chose for one pack's server. Saved next to the server folder.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ServerConfig {
    pub host: String,
    pub software: String,
    pub memory_mb: u32,
    /// The person said yes to the Minecraft EULA. Berger never writes it for them otherwise.
    pub accept_eula: bool,
    /// Only the settings that differ from Minecraft's own defaults.
    pub properties: BTreeMap<String, String>,
    /// File name to include or leave out, overriding what Berger worked out.
    pub overrides: BTreeMap<String, bool>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self { host: "panel".into(), software: "auto".into(), memory_mb: 4096, accept_eula: false, properties: BTreeMap::new(), overrides: BTreeMap::new() }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PlanItem {
    pub file: String,
    pub title: String,
    pub icon: Option<String>,
    /// "server", "both", "client", "unknown" or "off"
    pub side: &'static str,
    /// What goes in the build, after the person's overrides.
    pub include: bool,
    /// What Berger would do on its own.
    pub default_include: bool,
    pub why: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerPlan {
    pub items: Vec<PlanItem>,
    pub mc_version: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub java: u32,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Built {
    pub dir: String,
    pub zip: String,
    pub mods: usize,
    pub jar: Option<String>,
    pub notes: Vec<String>,
}

/// Does a mod belong on a server? Modrinth's two flags answer it. A file it does not know gets left out and flagged,
/// because a client-only mod on a server is a crash and a missing server mod is an easy fix.
pub fn decide(server_side: Option<&str>, client_side: Option<&str>, enabled: bool) -> (&'static str, bool, &'static str) {
    if !enabled {
        return ("off", false, "Turned off in the pack.");
    }
    match server_side {
        Some("unsupported") => ("client", false, "Client only. A server cannot load it."),
        Some("required") | Some("optional") => (if client_side == Some("unsupported") { "server" } else { "both" }, true, "Works on servers."),
        _ => ("unknown", false, "Not on Modrinth, so Berger cannot tell. Turn it on if it belongs on the server."),
    }
}

/// The Java a server of this Minecraft version needs.
pub fn java_for(mc: &str) -> u32 {
    let n: Vec<u32> = mc.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    let (minor, patch) = (n.get(1).copied().unwrap_or(0), n.get(2).copied().unwrap_or(0));
    if minor > 20 || (minor == 20 && patch >= 5) {
        21
    } else if minor >= 18 {
        17
    } else if minor == 17 {
        16
    } else {
        8
    }
}

/// `server.properties` text for just the settings the person changed. Unknown keys are dropped.
pub fn properties_text(props: &BTreeMap<String, String>) -> String {
    let mut out = String::from("#Minecraft server properties\n#Written by Berger Launcher\n");
    for (k, v) in props {
        if PROPS.iter().any(|p| p.key == k) {
            out.push_str(&format!("{k}={}\n", v.replace(['\n', '\r'], " ")));
        }
    }
    out
}

fn start_bat(memory_mb: u32) -> String {
    format!("@echo off\r\ncd /d \"%~dp0\"\r\njava -Xms{m}M -Xmx{m}M -jar server.jar nogui\r\npause\r\n", m = memory_mb)
}

fn start_sh(memory_mb: u32) -> String {
    format!("#!/bin/sh\ncd \"$(dirname \"$0\")\"\njava -Xms{m}M -Xmx{m}M -jar server.jar nogui\n", m = memory_mb)
}

/// The Paper download address from either of its two web APIs.
pub fn paper_url(v: &Value) -> Option<String> {
    let d = v.get("downloads")?.as_object()?;
    let pick = d.get("server:default").or_else(|| d.values().next())?;
    pick.get("url").and_then(Value::as_str).map(str::to_owned)
}

/// The older Paper API lists every build. Take the newest one and build its address.
pub fn paper_v2_url(mc: &str, builds: &Value) -> Option<String> {
    let b = builds.get("builds")?.as_array()?.last()?;
    let n = b.get("build")?.as_u64()?;
    let name = b.get("downloads")?.get("application")?.get("name")?.as_str()?;
    Some(format!("https://api.papermc.io/v2/projects/paper/versions/{mc}/builds/{n}/downloads/{name}"))
}

fn plain_name(f: &str) -> bool {
    !f.is_empty() && !f.contains(['/', '\\', ':']) && f != ".." && f != "."
}

fn copy_tree(from: &Path, to: &Path) -> Result<usize> {
    let mut n = 0;
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from).into_iter().flatten().flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if e.metadata()?.is_dir() {
            n += copy_tree(&src, &dst)?;
        } else {
            fs::copy(&src, &dst)?;
            n += 1;
        }
    }
    Ok(n)
}

fn zip_dir(root: &Path, dest: &Path) -> Result<()> {
    fn walk(z: &mut zip::ZipWriter<fs::File>, root: &Path, rel: &Path) -> Result<()> {
        for e in fs::read_dir(root.join(rel)).into_iter().flatten().flatten() {
            let r = rel.join(e.file_name());
            if e.metadata()?.is_dir() {
                walk(z, root, &r)?;
            } else {
                let name = r.to_string_lossy().replace('\\', "/");
                z.start_file(name, zip::write::SimpleFileOptions::default()).map_err(|e| Error::Other(e.to_string()))?;
                z.write_all(&fs::read(e.path())?)?;
            }
        }
        Ok(())
    }
    let mut z = zip::ZipWriter::new(fs::File::create(dest)?);
    walk(&mut z, root, Path::new(""))?;
    z.finish().map_err(|e| Error::Other(e.to_string()))?;
    Ok(())
}

impl Core {
    fn servers_dir(&self) -> PathBuf {
        self.dirs.root.join("servers")
    }

    /// The folder Berger writes a pack's server files to.
    pub fn server_dir(&self, id: &str) -> Result<PathBuf> {
        self.instances.get(id)?;
        Ok(self.servers_dir().join(id))
    }

    pub fn server_config(&self, id: &str) -> Result<ServerConfig> {
        self.instances.get(id)?;
        Ok(fs::read(self.servers_dir().join(format!("{id}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())
    }

    pub fn server_save(&self, id: &str, cfg: &ServerConfig) -> Result<()> {
        self.instances.get(id)?;
        let mut cfg = cfg.clone();
        if !HOSTS.iter().any(|h| h.id == cfg.host) {
            cfg.host = "panel".into();
        }
        if !SOFTWARE.iter().any(|s| s.id == cfg.software) {
            cfg.software = "auto".into();
        }
        cfg.memory_mb = cfg.memory_mb.clamp(512, 131_072);
        // Only real settings, and only the ones that differ from Minecraft's own.
        cfg.properties.retain(|k, v| PROPS.iter().any(|p| p.key == k && p.default != v.trim()));
        fs::create_dir_all(self.servers_dir())?;
        fs::write(self.servers_dir().join(format!("{id}.json")), serde_json::to_vec_pretty(&cfg)?)?;
        Ok(())
    }

    /// Which of the pack's mods go on the server, with the reason for each.
    pub async fn server_plan(&self, id: &str) -> Result<ServerPlan> {
        let inst = self.instances.get(id)?;
        let dir = self.instances.dir(id)?;
        let cfg = self.server_config(id)?;
        let records = self.records_with_icons(id).await?;
        let by_file: HashMap<&str, &Record> = records.iter().map(|r| (r.file.as_str(), r)).collect();
        let projects: Vec<String> = records.iter().filter(|r| r.kind == Kind::Mod).map(|r| r.project_id.clone()).collect::<HashSet<_>>().into_iter().collect();
        let mut sides: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
        let mut notes = vec![];
        for part in projects.chunks(100) {
            match self.modrinth.projects(part).await {
                Ok(list) => sides.extend(list.into_iter().map(|p| (p.id, (p.client_side, p.server_side)))),
                Err(_) => {
                    notes.push("Could not reach Modrinth, so Berger could not check which mods run on servers.".into());
                    break;
                }
            }
        }
        let mut items = vec![];
        for it in content::list(&dir, Kind::Mod)? {
            let base = it.name.trim_end_matches(".disabled").to_owned();
            let rec = by_file.get(base.as_str());
            let (client, server) = rec.and_then(|r| sides.get(&r.project_id)).cloned().unwrap_or((None, None));
            let (side, default_include, why) = decide(server.as_deref(), client.as_deref(), it.enabled);
            let include = cfg.overrides.get(&base).copied().unwrap_or(default_include);
            items.push(PlanItem { title: rec.map(|r| r.title.clone()).unwrap_or_else(|| base.clone()), icon: rec.and_then(|r| r.icon.clone()), file: base, side, include, default_include, why });
        }
        if loader_note(&inst.loader, &cfg.software) {
            notes.push("Paper runs plugins, so these mods will not load on it.".into());
        }
        Ok(ServerPlan { items, mc_version: inst.mc_version.clone(), loader: inst.loader.clone(), loader_version: inst.loader_version.clone(), java: java_for(&inst.mc_version), notes })
    }

    /// Write the server folder and its zip. No downloads here, so it is quick and testable.
    pub fn server_write(&self, id: &str, plan: &ServerPlan, cfg: &ServerConfig) -> Result<Built> {
        let inst = self.instances.get(id)?;
        let pack = self.instances.dir(id)?;
        let out = self.server_dir(id)?;
        let host = HOSTS.iter().find(|h| h.id == cfg.host).unwrap_or(&HOSTS[2]);
        let mut notes = plan.notes.clone();

        // Our own folders are rebuilt every time. Anything else in there, like a world, is left alone.
        let _ = fs::remove_dir_all(out.join("mods"));
        fs::create_dir_all(&out)?;
        let mut mods = 0;
        if cfg.software != "paper" && cfg.software != "vanilla" {
            fs::create_dir_all(out.join("mods"))?;
            for it in plan.items.iter().filter(|i| i.include) {
                if !plain_name(&it.file) {
                    continue;
                }
                let src = pack.join("mods").join(&it.file);
                if src.is_file() {
                    fs::copy(&src, out.join("mods").join(&it.file))?;
                    mods += 1;
                }
            }
        } else if cfg.software == "vanilla" && plan.items.iter().any(|i| i.include) {
            notes.push("Vanilla has no mods, so none were added.".into());
        }
        if pack.join("config").is_dir() && cfg.software != "vanilla" {
            let _ = fs::remove_dir_all(out.join("config"));
            copy_tree(&pack.join("config"), &out.join("config"))?;
        }
        if !cfg.properties.is_empty() {
            fs::write(out.join("server.properties"), properties_text(&cfg.properties))?;
        } else {
            let _ = fs::remove_file(out.join("server.properties"));
        }
        if host.runs_jar {
            fs::write(out.join("start.bat"), start_bat(cfg.memory_mb))?;
            fs::write(out.join("start.sh"), start_sh(cfg.memory_mb))?;
            if cfg.accept_eula {
                fs::write(out.join("eula.txt"), "#You agreed to the Minecraft EULA in Berger Launcher.\neula=true\n")?;
            } else {
                let _ = fs::remove_file(out.join("eula.txt"));
                notes.push("The server will not start until you accept the Minecraft EULA. Tick the box in Berger, or edit eula.txt yourself.".into());
            }
        }
        let loader_line = match &plan.loader_version {
            Some(v) => format!("{} {}", plan.loader, v),
            None => plan.loader.clone(),
        };
        let setup = format!(
            "Server files made by Berger Launcher\n\nPack: {}\nMinecraft: {}\nLoader: {}\nJava: {} or newer\nMods included: {}\n\n{}\n",
            inst.name, plan.mc_version, loader_line, plan.java, mods, host.note
        );
        fs::write(out.join("BERGER-SETUP.txt"), setup)?;

        let zip = self.servers_dir().join(format!("{id}.zip"));
        zip_dir(&out, &zip)?;
        Ok(Built { dir: out.to_string_lossy().into_owned(), zip: zip.to_string_lossy().into_owned(), mods, jar: None, notes })
    }

    /// Everything: the plan, the folder, the server program when you run it yourself, and the zip.
    pub async fn server_build(&self, id: &str, report: &Report) -> Result<Built> {
        let inst = self.instances.get(id)?;
        let cfg = self.server_config(id)?;
        let host = HOSTS.iter().find(|h| h.id == cfg.host).unwrap_or(&HOSTS[2]);
        let software = if cfg.software == "auto" { inst.loader.clone() } else { cfg.software.clone() };
        if host.runs_jar && !matches!(software.as_str(), "fabric" | "paper" | "vanilla") {
            return Err(Error::Other(format!("Berger cannot fetch a {software} server yet. Pick a panel host to get the mods and config, or choose Paper or Vanilla.")));
        }
        report(Progress { stage: "Working out the mods".into(), done: 0, total: 3 });
        let plan = self.server_plan(id).await?;
        report(Progress { stage: "Writing the files".into(), done: 1, total: 3 });
        let mut cfg_w = cfg.clone();
        cfg_w.software = software.clone();
        let mut built = self.server_write(id, &plan, &cfg_w)?;
        if host.runs_jar {
            report(Progress { stage: "Downloading the server".into(), done: 2, total: 3 });
            let (url, sha1) = self.server_jar_url(&software, &plan).await?;
            let jar = PathBuf::from(&built.dir).join("server.jar");
            download::fetch(&self.http, &File { url, path: jar, sha1, size: None }).await?;
            built.jar = Some("server.jar".into());
            // The zip made above has no program in it yet.
            zip_dir(Path::new(&built.dir), Path::new(&built.zip))?;
        }
        report(Progress { stage: "Done".into(), done: 3, total: 3 });
        Ok(built)
    }

    async fn server_jar_url(&self, software: &str, plan: &ServerPlan) -> Result<(String, Option<String>)> {
        let mc = &plan.mc_version;
        match software {
            "fabric" => {
                let loader_ver = match &plan.loader_version {
                    Some(v) => v.clone(),
                    None => {
                        let list: Value = self.http.get(format!("https://meta.fabricmc.net/v2/versions/loader/{mc}")).send().await?.error_for_status()?.json().await?;
                        loader::pick_version(&list).ok_or_else(|| Error::Other(format!("Fabric has no loader for Minecraft {mc}")))?
                    }
                };
                let installers: Value = self.http.get("https://meta.fabricmc.net/v2/versions/installer").send().await?.error_for_status()?.json().await?;
                let installer = installers.as_array().and_then(|a| a.iter().find(|e| e["stable"].as_bool() == Some(true)).or(a.first())).and_then(|e| e["version"].as_str()).ok_or_else(|| Error::Other("Fabric has no installer version".into()))?;
                Ok((format!("https://meta.fabricmc.net/v2/versions/loader/{mc}/{loader_ver}/{installer}/server/jar"), None))
            }
            "paper" => {
                let v3 = async { self.http.get(format!("https://fill.papermc.io/v3/projects/paper/versions/{mc}/builds/latest")).send().await?.error_for_status()?.json::<Value>().await };
                if let Some(url) = v3.await.ok().and_then(|v| paper_url(&v)) {
                    return Ok((url, None));
                }
                let builds: Value = self.http.get(format!("https://api.papermc.io/v2/projects/paper/versions/{mc}/builds")).send().await?.error_for_status()?.json().await?;
                paper_v2_url(mc, &builds).map(|u| (u, None)).ok_or_else(|| Error::Other(format!("Paper has no build for Minecraft {mc}")))
            }
            _ => {
                let manifest = self.mojang.manifest().await?;
                let v = manifest.find(mc).ok_or_else(|| Error::Other(format!("Minecraft {mc} is not in Mojang's list")))?;
                let doc: Value = self.http.get(&v.url).send().await?.error_for_status()?.json().await?;
                let s = &doc["downloads"]["server"];
                let url = s["url"].as_str().ok_or_else(|| Error::Other(format!("Minecraft {mc} has no server download")))?;
                Ok((url.to_owned(), s["sha1"].as_str().map(str::to_owned)))
            }
        }
    }

    pub fn server_open(&self, id: &str) -> Result<()> {
        let dir = self.server_dir(id)?;
        fs::create_dir_all(&dir)?;
        crate::open_path(&dir)
    }
}

fn loader_note(loader: &str, software: &str) -> bool {
    software == "paper" && loader != "vanilla"
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn modrinth_flags_decide_what_goes_on_a_server() {
        assert_eq!(decide(Some("required"), Some("required"), true), ("both", true, "Works on servers."));
        assert_eq!(decide(Some("optional"), Some("unsupported"), true).0, "server");
        assert!(!decide(Some("unsupported"), Some("required"), true).1);
        assert!(!decide(None, None, true).1, "an unknown file is left out and flagged");
        assert_eq!(decide(Some("required"), Some("required"), false).0, "off");
    }

    #[test]
    fn java_follows_the_minecraft_version() {
        assert_eq!(java_for("1.21.1"), 21);
        assert_eq!(java_for("1.20.5"), 21);
        assert_eq!(java_for("1.20.4"), 17);
        assert_eq!(java_for("1.18.2"), 17);
        assert_eq!(java_for("1.17.1"), 16);
        assert_eq!(java_for("1.16.5"), 8);
    }

    #[test]
    fn only_real_settings_are_written() {
        let mut p = BTreeMap::new();
        p.insert("motd".to_owned(), "Hi\nthere".to_owned());
        p.insert("rcon.password".to_owned(), "x".to_owned());
        let t = properties_text(&p);
        assert!(t.contains("motd=Hi there\n") && !t.contains("rcon"));
    }

    #[test]
    fn paper_addresses_come_from_either_api() {
        let v3 = json!({"id": 5, "downloads": {"server:default": {"name": "paper.jar", "url": "https://fill-data.papermc.io/x/paper.jar"}}});
        assert_eq!(paper_url(&v3).as_deref(), Some("https://fill-data.papermc.io/x/paper.jar"));
        let v2 = json!({"builds": [{"build": 1, "downloads": {"application": {"name": "a.jar"}}}, {"build": 7, "downloads": {"application": {"name": "paper-1.21.1-7.jar"}}}]});
        assert_eq!(paper_v2_url("1.21.1", &v2).as_deref(), Some("https://api.papermc.io/v2/projects/paper/versions/1.21.1/builds/7/downloads/paper-1.21.1-7.jar"));
        assert!(paper_url(&json!({})).is_none());
    }

    fn item(file: &str, include: bool) -> PlanItem {
        PlanItem { file: file.into(), title: file.into(), icon: None, side: "both", include, default_include: include, why: "" }
    }

    #[test]
    fn a_server_folder_has_the_chosen_mods_config_settings_and_a_zip() {
        let root = std::env::temp_dir().join(format!("berger-srv-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let core = Core::at(root.clone()).unwrap();
        let p = core.instances.create("Srv", "fabric", "1.21.1").unwrap();
        let dir = core.instances.dir(&p.id).unwrap();
        fs::write(dir.join("mods/keep.jar"), b"K").unwrap();
        fs::write(dir.join("mods/client.jar"), b"C").unwrap();
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(dir.join("config/a.toml"), b"x=1").unwrap();
        let plan = ServerPlan { items: vec![item("keep.jar", true), item("client.jar", false), item("../evil.jar", true)], mc_version: "1.21.1".into(), loader: "fabric".into(), loader_version: Some("0.16.9".into()), java: 21, notes: vec![] };
        let mut cfg = ServerConfig { host: "self".into(), software: "fabric".into(), ..Default::default() };
        cfg.properties.insert("motd".into(), "Hello".into());

        let b = core.server_write(&p.id, &plan, &cfg).unwrap();
        let out = PathBuf::from(&b.dir);
        assert_eq!(b.mods, 1);
        assert!(out.join("mods/keep.jar").exists() && !out.join("mods/client.jar").exists());
        assert!(out.join("config/a.toml").exists() && out.join("start.bat").exists() && out.join("start.sh").exists());
        assert!(fs::read_to_string(out.join("server.properties")).unwrap().contains("motd=Hello"));
        assert!(!out.join("eula.txt").exists(), "the EULA is never accepted for the person");
        assert!(b.notes.iter().any(|n| n.contains("EULA")));
        assert!(Path::new(&b.zip).is_file());

        // A world next to the mods survives a rebuild, and a changed choice changes the mods.
        fs::create_dir_all(out.join("world")).unwrap();
        fs::write(out.join("world/level.dat"), b"W").unwrap();
        cfg.accept_eula = true;
        let plan2 = ServerPlan { items: vec![item("client.jar", true)], ..plan };
        core.server_write(&p.id, &plan2, &cfg).unwrap();
        assert!(out.join("world/level.dat").exists() && out.join("mods/client.jar").exists() && !out.join("mods/keep.jar").exists());
        assert!(fs::read_to_string(out.join("eula.txt")).unwrap().contains("eula=true"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn saved_choices_are_cleaned_and_survive_a_reload() {
        let root = std::env::temp_dir().join(format!("berger-srv2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let core = Core::at(root.clone()).unwrap();
        let p = core.instances.create("Srv", "fabric", "1.21.1").unwrap();
        let mut cfg = ServerConfig { host: "nope".into(), memory_mb: 5, ..Default::default() };
        cfg.properties.insert("motd".into(), "Mine".into());
        cfg.properties.insert("pvp".into(), "true".into());
        cfg.properties.insert("evil".into(), "1".into());
        core.server_save(&p.id, &cfg).unwrap();
        let got = core.server_config(&p.id).unwrap();
        assert_eq!(got.host, "panel");
        assert_eq!(got.memory_mb, 512);
        assert_eq!(got.properties.keys().collect::<Vec<_>>(), ["motd"], "defaults and unknown keys are not kept");
        let _ = fs::remove_dir_all(root);
    }
}
