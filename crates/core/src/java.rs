//! Java: download the runtime Mojang ships for each Minecraft version, and find Javas already installed.
use crate::{download::{self, File, Report}, layout::Dirs, Error, Result};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

const ALL: &str = "https://piston-meta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// Mojang's name for this computer.
pub fn platform() -> &'static str {
    if cfg!(all(windows, target_arch = "aarch64")) {
        "windows-arm64"
    } else if cfg!(windows) {
        "windows-x64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "mac-os-arm64"
    } else if cfg!(target_os = "macos") {
        "mac-os"
    } else {
        "linux"
    }
}

pub fn java_exe(runtime_dir: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        runtime_dir.join("jre.bundle/Contents/Home/bin/java")
    } else if cfg!(windows) {
        runtime_dir.join("bin/java.exe")
    } else {
        runtime_dir.join("bin/java")
    }
}

#[derive(Debug, PartialEq)]
pub enum Entry {
    Dir(PathBuf),
    File { file: File, executable: bool },
    Link { path: PathBuf, target: String },
}

/// Turn Mojang's runtime manifest into a list of things to create under `dest`.
pub fn plan(manifest: &Value, dest: &Path) -> Vec<Entry> {
    let Some(files) = manifest["files"].as_object() else { return vec![] };
    files
        .iter()
        .filter_map(|(name, e)| {
            let path = dest.join(name);
            match e["type"].as_str()? {
                "directory" => Some(Entry::Dir(path)),
                "link" => Some(Entry::Link { path, target: e["target"].as_str()?.to_owned() }),
                "file" => {
                    let raw = &e["downloads"]["raw"];
                    Some(Entry::File {
                        file: File {
                            url: raw["url"].as_str()?.to_owned(),
                            path,
                            sha1: raw["sha1"].as_str().map(str::to_owned),
                            size: raw["size"].as_u64(),
                        },
                        executable: e["executable"].as_bool().unwrap_or(false),
                    })
                }
                _ => None,
            }
        })
        .collect()
}

/// The runtime for `component` if it is already on disk. Works offline, so launching needs no internet.
pub fn installed(dirs: &Dirs, component: &str) -> Option<PathBuf> {
    let dest = dirs.java().join(component);
    (dest.join(".berger-ok").exists() && java_exe(&dest).exists()).then(|| java_exe(&dest))
}

/// Make sure the runtime for `component` (like "java-runtime-delta") is installed. Returns the java executable.
pub async fn ensure_runtime(http: &reqwest::Client, dirs: &Dirs, component: &str, parallel: usize, report: &Report) -> Result<PathBuf> {
    let dest = dirs.java().join(component);
    let all: Value = http.get(ALL).send().await?.error_for_status()?.json().await?;
    let m = &all[platform()][component][0]["manifest"];
    let (url, sha1) = match (m["url"].as_str(), m["sha1"].as_str()) {
        (Some(u), Some(s)) => (u, s),
        _ => return Err(Error::Other(format!("Mojang has no Java runtime \"{component}\" for {}", platform()))),
    };
    let marker = dest.join(".berger-ok");
    if std::fs::read_to_string(&marker).is_ok_and(|s| s == sha1) && java_exe(&dest).exists() {
        return Ok(java_exe(&dest));
    }
    let manifest: Value = http.get(url).send().await?.error_for_status()?.json().await?;
    let entries = plan(&manifest, &dest);
    let mut files = vec![];
    for e in &entries {
        match e {
            Entry::Dir(p) => std::fs::create_dir_all(p)?,
            Entry::File { file, .. } => files.push(file.clone()),
            Entry::Link { .. } => {}
        }
    }
    download::fetch_all(http, files, parallel, "Java", report).await?;
    for e in &entries {
        match e {
            Entry::File { file, executable: true } => set_executable(&file.path)?,
            Entry::Link { path, target } => make_link(path, target),
            _ => {}
        }
    }
    std::fs::write(&marker, sha1)?;
    Ok(java_exe(&dest))
}

#[cfg(unix)]
fn set_executable(p: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}
#[cfg(not(unix))]
fn set_executable(_: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn make_link(path: &Path, target: &str) {
    let _ = std::fs::remove_file(path);
    let _ = std::os::unix::fs::symlink(target, path);
}
#[cfg(not(unix))]
fn make_link(_: &Path, _: &str) {}

#[derive(Debug, Clone, Serialize)]
pub struct JavaInfo {
    pub path: String,
    pub version: String,
    /// True for runtimes Berger downloaded itself.
    pub managed: bool,
}

/// Pull "21.0.5" out of the text `java -version` prints.
pub fn parse_version(output: &str) -> Option<String> {
    let rest = output.split("version \"").nth(1)?;
    Some(rest.split('"').next()?.to_owned())
}

fn exe_name() -> &'static str {
    if cfg!(windows) { "java.exe" } else { "java" }
}

fn probe(path: &Path, managed: bool) -> Option<JavaInfo> {
    let mut cmd = std::process::Command::new(path);
    cmd.arg("-version");
    crate::hide_window(&mut cmd);
    let out = cmd.output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    Some(JavaInfo { path: path.to_string_lossy().into_owned(), version: parse_version(&text)?, managed })
}

/// Look in the usual places for Java installs. Runs `java -version` on each, so call it off the UI thread.
pub fn detect(dirs: &Dirs) -> Vec<JavaInfo> {
    let mut found: Vec<JavaInfo> = vec![];
    let mut add = |p: PathBuf, managed: bool| {
        if p.exists() && !found.iter().any(|j| Path::new(&j.path) == p) {
            if let Some(j) = probe(&p, managed) {
                found.push(j);
            }
        }
    };
    if let Ok(rd) = std::fs::read_dir(dirs.java()) {
        for e in rd.flatten() {
            add(java_exe(&e.path()), true);
        }
    }
    if let Ok(home) = std::env::var("JAVA_HOME") {
        add(Path::new(&home).join("bin").join(exe_name()), false);
    }
    let roots: &[&str] = if cfg!(windows) {
        &["C:\\Program Files\\Java", "C:\\Program Files\\Eclipse Adoptium", "C:\\Program Files\\Microsoft", "C:\\Program Files\\Zulu", "C:\\Program Files\\Amazon Corretto"]
    } else {
        &["/usr/lib/jvm", "/Library/Java/JavaVirtualMachines"]
    };
    for root in roots {
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                add(e.path().join("bin").join(exe_name()), false);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plans_files_dirs_and_links() {
        let m = json!({"files": {
            "bin": {"type": "directory"},
            "bin/java": {"type": "file", "executable": true, "downloads": {"raw": {"url": "u1", "sha1": "s1", "size": 10}}},
            "lib/x": {"type": "link", "target": "../y"},
            "weird": {"type": "other"}
        }});
        let p = plan(&m, Path::new("/rt"));
        assert_eq!(p.len(), 3);
        assert!(p.contains(&Entry::Dir(PathBuf::from("/rt/bin"))));
        assert!(p.iter().any(|e| matches!(e, Entry::File { file, executable: true } if file.url == "u1" && file.sha1.as_deref() == Some("s1"))));
        assert!(p.contains(&Entry::Link { path: PathBuf::from("/rt/lib/x"), target: "../y".into() }));
    }

    #[test]
    fn reads_version_from_java_output() {
        assert_eq!(parse_version("openjdk version \"21.0.5\" 2024-10-15\nOpenJDK Runtime").as_deref(), Some("21.0.5"));
        assert_eq!(parse_version("java version \"1.8.0_392\""), Some("1.8.0_392".into()));
        assert_eq!(parse_version("nothing here"), None);
    }

    #[test]
    fn platform_is_known() {
        assert!(["windows-x64", "windows-arm64", "mac-os", "mac-os-arm64", "linux"].contains(&platform()));
    }
}
