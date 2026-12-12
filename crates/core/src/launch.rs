//! Turning an installed pack into a java command line.
use crate::{
    instance::Instance,
    layout::Dirs,
    minecraft::{Os, Rule, VersionMeta},
    settings::{jvm_flags, Settings},
    Error, Result,
};
use serde_json::Value;
use std::{collections::{HashMap, HashSet}, fs, io::Read, path::{Path, PathBuf}};

/// Who is playing. Built from a signed-in account.
pub struct Player {
    pub name: String,
    pub uuid: String,
    pub token: String,
}

/// A program to run, ready to hand to the operating system.
#[derive(Debug, PartialEq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
}

/// Read a version file, joining it with the Minecraft version it builds on.
pub fn load_meta(dirs: &Dirs, version_id: &str) -> Result<VersionMeta> {
    let read = |id: &str| -> Result<VersionMeta> {
        let text = fs::read_to_string(dirs.version_json(id)).map_err(|_| Error::Other(format!("Version {id} is not downloaded. Open the pack and press Download.")))?;
        VersionMeta::parse(&text)
    };
    let meta = read(version_id)?;
    match meta.inherits_from.clone() {
        Some(parent) => Ok(meta.merge_onto(read(&parent)?)),
        None => Ok(meta),
    }
}

/// A rule from an argument list. Features like "has_custom_resolution" are on only if listed.
fn rules_ok(rules: &[Rule], os: Os, on: &[&str]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut ok = false;
    for r in rules {
        let feats = r.features.as_ref().and_then(|f| f.as_object()).map(|m| m.iter().all(|(k, v)| on.contains(&k.as_str()) == v.as_bool().unwrap_or(false))).unwrap_or(true);
        let os_ok = r.os.as_ref().is_none_or(|o| o.name.as_deref().is_none_or(|n| n == os.name) && o.arch.as_deref().is_none_or(|a| a == os.arch));
        if feats && os_ok {
            ok = r.action == "allow";
        }
    }
    ok
}

/// Replace ${name} with its value. Unknown names become empty.
fn expand(s: &str, vars: &HashMap<&str, String>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("${") {
        out.push_str(&rest[..i]);
        match rest[i..].find('}') {
            Some(j) => {
                out.push_str(vars.get(&rest[i + 2..i + j]).map(String::as_str).unwrap_or(""));
                rest = &rest[i + j + 1..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out + rest
}

/// Version files mix plain strings with `{rules, value}` entries. This flattens them for this computer.
fn flatten(list: &[Value], os: Os, on: &[&str], vars: &HashMap<&str, String>) -> Vec<String> {
    let mut out = vec![];
    for item in list {
        let values: Vec<&Value> = match item {
            Value::String(_) => vec![item],
            Value::Object(o) => {
                let rules: Vec<Rule> = o.get("rules").and_then(|r| serde_json::from_value(r.clone()).ok()).unwrap_or_default();
                if !rules_ok(&rules, os, on) {
                    continue;
                }
                match o.get("value") {
                    Some(Value::Array(a)) => a.iter().collect(),
                    Some(v) => vec![v],
                    None => vec![],
                }
            }
            _ => vec![],
        };
        out.extend(values.into_iter().filter_map(Value::as_str).map(|s| expand(s, vars)));
    }
    out
}

pub fn parse_env(text: &str) -> Vec<(String, String)> {
    text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())).filter(|(k, _)| !k.is_empty()).collect()
}

/// Every jar the game runs from: libraries first, then the Minecraft jar.
pub fn classpath(dirs: &Dirs, meta: &VersionMeta, mc: &str, os: Os) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out: Vec<PathBuf> = meta.libraries.iter().flat_map(|l| l.jar_files(os)).map(|f| dirs.libraries().join(f.path)).filter(|p| seen.insert(p.clone())).collect();
    out.push(dirs.version_jar(mc));
    out
}

/// Pre-1.19 versions ship native libraries inside jars. Unpack them for this launch.
pub fn extract_natives(dirs: &Dirs, meta: &VersionMeta, version_id: &str, os: Os) -> Result<PathBuf> {
    let dir = dirs.meta().join("natives").join(version_id);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    for lib in &meta.libraries {
        for f in lib.native_files(os) {
            let Ok(file) = fs::File::open(dirs.libraries().join(&f.path)) else { continue };
            let Ok(mut zip) = zip::ZipArchive::new(file) else { continue };
            for i in 0..zip.len() {
                let Ok(mut e) = zip.by_index(i) else { continue };
                let name = e.name().to_owned();
                // Skip folders, signatures, and anything that could write outside the natives folder.
                if e.is_dir() || name.starts_with("META-INF") || name.contains("..") || name.contains('/') {
                    continue;
                }
                let mut bytes = vec![];
                e.read_to_end(&mut bytes)?;
                fs::write(dir.join(&name), bytes)?;
            }
        }
    }
    Ok(dir)
}

pub fn build(dirs: &Dirs, inst: &Instance, pack_dir: &Path, meta: &VersionMeta, s: &Settings, player: &Player, java: &Path) -> Result<Command> {
    let os = Os::current();
    let version_id = inst.version_id.as_deref().ok_or_else(|| Error::Other("This pack has not finished downloading.".into()))?;
    let main = meta.main_class.clone().ok_or_else(|| Error::Other("Version file has no main class".into()))?;
    let asset_id = meta.asset_index.as_ref().map(|a| a.id.clone()).unwrap_or_default();
    let natives = extract_natives(dirs, meta, version_id, os)?;
    let sep = if os.name == "windows" { ";" } else { ":" };
    let cp = classpath(dirs, meta, &inst.mc_version, os).iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join(sep);

    let vars: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", player.name.clone()),
        ("auth_uuid", player.uuid.clone()),
        ("auth_access_token", player.token.clone()),
        ("auth_session", format!("token:{}:{}", player.token, player.uuid)),
        ("user_type", "msa".into()),
        ("user_properties", "{}".into()),
        ("version_name", version_id.to_owned()),
        ("version_type", "Berger".into()),
        ("game_directory", pack_dir.to_string_lossy().into_owned()),
        ("assets_root", dirs.assets().to_string_lossy().into_owned()),
        ("game_assets", dirs.assets().to_string_lossy().into_owned()),
        ("assets_index_name", asset_id),
        ("natives_directory", natives.to_string_lossy().into_owned()),
        ("library_directory", dirs.libraries().to_string_lossy().into_owned()),
        ("classpath_separator", sep.into()),
        ("classpath", cp),
        ("launcher_name", "Berger".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
        ("resolution_width", s.width.to_string()),
        ("resolution_height", s.height.to_string()),
    ]);

    let on = ["has_custom_resolution"];
    let new_style = meta.arguments.is_some();
    let args = meta.arguments.clone().unwrap_or_default();
    let mut jvm = flatten(&args.jvm, os, &on, &vars);
    if args.jvm.is_empty() {
        jvm = ["-Djava.library.path=${natives_directory}", "-Dminecraft.launcher.brand=${launcher_name}", "-Dminecraft.launcher.version=${launcher_version}", "-cp", "${classpath}"]
            .iter()
            .map(|a| expand(a, &vars))
            .collect();
    }
    let mut game = if new_style {
        flatten(&args.game, os, &on, &vars)
    } else {
        meta.minecraft_arguments.as_deref().unwrap_or("").split_whitespace().map(|a| expand(a, &vars)).collect()
    };
    if !new_style {
        game.extend(["--width".into(), s.width.to_string(), "--height".into(), s.height.to_string()]);
    }
    if s.fullscreen {
        game.push("--fullscreen".into());
    }
    // A benchmark copy opens its own world straight away.
    if new_style && crate::framecost::bench::supports_quick_play(&inst.mc_version) {
        if let Some(world) = crate::framecost::bench::quick_play_world(pack_dir) {
            game.extend(["--quickPlaySingleplayer".into(), world]);
        }
    }

    let mut all = vec![format!("-Xmx{}M", s.memory_mb)];
    all.extend(jvm_flags(&s.jvm_preset, &s.jvm_args));
    all.extend(jvm);
    all.push(main);
    all.extend(game);

    let java = java.to_string_lossy().into_owned();
    let wrapper: Vec<String> = s.wrapper.split_whitespace().map(str::to_owned).collect();
    let (program, args) = match wrapper.split_first() {
        Some((w, rest)) => (w.clone(), rest.iter().cloned().chain([java]).chain(all).collect()),
        None => (java, all),
    };
    Ok(Command { program, args, cwd: pack_dir.to_path_buf(), env: parse_env(&s.env) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Overrides;
    use serde_json::json;

    fn inst() -> Instance {
        Instance {
            id: "p".into(),
            name: "P".into(),
            loader: "fabric".into(),
            mc_version: "1.21.1".into(),
            favorite: false,
            tags: vec![],
            created: 0,
            ready: true,
            loader_version: None,
            version_id: Some("fabric-1.21.1".into()),
            overrides: Overrides::default(),
            playtime_secs: 0,
            last_played: 0,
            shared_mods: None, cover: false, notes: String::new(), mute_updates: false, no_game_sync: false, link: None, share_out: None,
        }
    }

    fn meta() -> VersionMeta {
        VersionMeta::parse(
            &json!({
                "id": "fabric-1.21.1", "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "assetIndex": {"id": "17", "url": "u"},
                "libraries": [
                    {"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "url": "u"}}},
                    {"name": "a:b:1", "downloads": {"artifact": {"path": "a/b/1/b-1.jar", "url": "u"}}},
                    {"name": "x:y:2", "rules": [{"action": "allow", "os": {"name": "osx"}}], "downloads": {"artifact": {"path": "x/y/2/y-2.jar", "url": "u"}}}
                ],
                "arguments": {
                    "jvm": ["-Djava.library.path=${natives_directory}", {"rules": [{"action": "allow", "os": {"name": "plan9"}}], "value": "-Dnope"}, "-cp", "${classpath}"],
                    "game": ["--username", "${auth_player_name}", "--accessToken", "${auth_access_token}", "--gameDir", "${game_directory}",
                             {"rules": [{"action": "allow", "features": {"has_custom_resolution": true}}], "value": ["--width", "${resolution_width}", "--height", "${resolution_height}"]},
                             {"rules": [{"action": "allow", "features": {"is_demo_user": true}}], "value": "--demo"}]
                }
            })
            .to_string(),
        )
        .unwrap()
    }

    #[test]
    fn expands_and_blanks_unknown_names() {
        let v = HashMap::from([("a", "1".to_string())]);
        assert_eq!(expand("x${a}y${zz}z", &v), "x1yz");
        assert_eq!(expand("broken ${a", &v), "broken ${a");
    }

    #[test]
    fn builds_a_full_command() {
        let root = std::env::temp_dir().join(format!("berger-launch-{}", crate::auth::now()));
        let dirs = Dirs::new(root.clone());
        let s = Settings { memory_mb: 6144, jvm_preset: "optimized".into(), env: "A=1\nbad line\nB = 2".into(), ..Settings::default() };
        let p = Player { name: "Turner".into(), uuid: "u".into(), token: "tok".into() };
        let c = build(&dirs, &inst(), &root.join("profiles/p"), &meta(), &s, &p, Path::new("/j/java")).unwrap();
        assert_eq!(c.program, "/j/java");
        assert_eq!(c.args[0], "-Xmx6144M");
        assert!(c.args.contains(&"-XX:+UseG1GC".to_string()));
        assert!(!c.args.iter().any(|a| a == "-Dnope" || a == "--demo"));
        let main = c.args.iter().position(|a| a.contains("KnotClient")).unwrap();
        assert!(c.args[..main].contains(&"-cp".to_string()));
        assert_eq!(&c.args[main + 1..main + 5], ["--username", "Turner", "--accessToken", "tok"]);
        assert!(c.args.windows(2).any(|w| w == ["--width", "1280"]));
        // The duplicate and the other-OS library are dropped, the game jar is last.
        let cp = &c.args[c.args.iter().position(|a| a == "-cp").unwrap() + 1];
        assert_eq!(cp.matches("b-1.jar").count(), 1);
        assert!(!cp.contains("y-2.jar"));
        assert!(cp.ends_with("1.21.1.jar"));
        assert_eq!(c.env, [("A".to_string(), "1".to_string()), ("B".to_string(), "2".to_string())]);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn wrapper_goes_first_and_fullscreen_is_added() {
        let root = std::env::temp_dir().join(format!("berger-launch2-{}", crate::auth::now()));
        let dirs = Dirs::new(root.clone());
        let s = Settings { wrapper: "gamemoderun".into(), fullscreen: true, ..Settings::default() };
        let p = Player { name: "n".into(), uuid: "u".into(), token: "t".into() };
        let c = build(&dirs, &inst(), &root, &meta(), &s, &p, Path::new("java")).unwrap();
        assert_eq!(c.program, "gamemoderun");
        assert_eq!(c.args[0], "java");
        assert_eq!(c.args.last().unwrap(), "--fullscreen");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn only_a_benchmark_copy_opens_its_world_straight_away() {
        let root = std::env::temp_dir().join(format!("berger-launch-bench-{}-{}", std::process::id(), crate::auth::now()));
        let dirs = Dirs::new(root.clone());
        let p = Player { name: "n".into(), uuid: "u".into(), token: "t".into() };
        fs::create_dir_all(&root).unwrap();
        let args = |dir: &Path| build(&dirs, &inst(), dir, &meta(), &Settings::default(), &p, Path::new("java")).unwrap().args;
        assert!(!args(&root).contains(&"--quickPlaySingleplayer".to_string()), "an ordinary pack never does");
        let flag = |on: bool| format!(r#"{{"benchmark":{on},"run_id":"r","world":"Bench","render_distance":12,"warmup_frames":200,"passes":3,"pass_seconds":20,"time_of_day":6000,"source_pack":"p"}}"#);
        fs::write(root.join("berger-benchmark.json"), flag(false)).unwrap();
        assert!(!args(&root).contains(&"--quickPlaySingleplayer".to_string()), "benchmark: false is not a benchmark");
        fs::write(root.join("berger-benchmark.json"), flag(true)).unwrap();
        let a = args(&root);
        let i = a.iter().position(|x| x == "--quickPlaySingleplayer").expect("flagged copy opens its world");
        assert_eq!(a[i + 1], "Bench");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn old_versions_use_the_single_string() {
        let root = std::env::temp_dir().join(format!("berger-launch3-{}", crate::auth::now()));
        let dirs = Dirs::new(root.clone());
        let m = VersionMeta::parse(&json!({"id": "1.8.9", "mainClass": "net.minecraft.client.main.Main", "minecraftArguments": "--username ${auth_player_name} --version ${version_name}", "libraries": []}).to_string()).unwrap();
        let mut i = inst();
        i.version_id = Some("1.8.9".into());
        let p = Player { name: "n".into(), uuid: "u".into(), token: "t".into() };
        let c = build(&dirs, &i, &root, &m, &Settings::default(), &p, Path::new("java")).unwrap();
        assert!(c.args.iter().any(|a| a.starts_with("-Djava.library.path=")));
        assert!(c.args.windows(2).any(|w| w == ["--username", "n"]));
        assert!(c.args.windows(2).any(|w| w == ["--width", "1280"]));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_a_pack_that_is_not_downloaded() {
        let mut i = inst();
        i.version_id = None;
        let p = Player { name: "n".into(), uuid: "u".into(), token: "t".into() };
        assert!(build(&Dirs::new("/x".into()), &i, Path::new("/x"), &meta(), &Settings::default(), &p, Path::new("java")).is_err());
    }

    #[test]
    fn natives_unpack_without_escaping() {
        use std::io::Write;
        let root = std::env::temp_dir().join(format!("berger-nat-{}", crate::auth::now()));
        let dirs = Dirs::new(root.clone());
        let jar = dirs.libraries().join("l/n/1/n-1-natives.jar");
        fs::create_dir_all(jar.parent().unwrap()).unwrap();
        let mut z = zip::ZipWriter::new(fs::File::create(&jar).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("lwjgl.dll", o).unwrap();
        z.write_all(b"dll").unwrap();
        z.start_file("META-INF/x.sf", o).unwrap();
        z.write_all(b"sig").unwrap();
        z.start_file("../evil.dll", o).unwrap();
        z.write_all(b"bad").unwrap();
        z.finish().unwrap();
        let os = Os { name: "linux", arch: "x86_64" };
        let m = VersionMeta::parse(&json!({"id": "v", "libraries": [{"name": "l:n:1", "natives": {"linux": "natives"}, "downloads": {"classifiers": {"natives": {"path": "l/n/1/n-1-natives.jar", "url": "u"}}}}]}).to_string()).unwrap();
        let dir = extract_natives(&dirs, &m, "v", os).unwrap();
        assert!(dir.join("lwjgl.dll").exists());
        assert!(!dir.join("x.sf").exists());
        assert!(!root.join("meta/evil.dll").exists() && !dir.join("evil.dll").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn feature_rules_need_the_feature_on() {
        let os = Os { name: "linux", arch: "x86_64" };
        let r: Vec<Rule> = serde_json::from_value(json!([{"action": "allow", "features": {"is_demo_user": true}}])).unwrap();
        assert!(!rules_ok(&r, os, &["has_custom_resolution"]));
        assert!(rules_ok(&r, os, &["is_demo_user"]));

    }
}
