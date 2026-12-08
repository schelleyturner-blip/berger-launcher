//! Minecraft version files: what to download and which parts apply to this computer.
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Os {
    pub name: &'static str,
    pub arch: &'static str,
}

impl Os {
    pub fn current() -> Self {
        let name = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" };
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else if cfg!(target_pointer_width = "32") { "x86" } else { "x86_64" };
        Self { name, arch }
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    /// Rules that depend on launcher features (demo mode, custom resolution) never apply to libraries.
    #[serde(default)]
    pub features: Option<Value>,
}

/// Mojang's rule logic: with no rules a thing applies; otherwise the last matching rule decides.
pub fn allowed(rules: &[Rule], os: Os) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut ok = false;
    for r in rules {
        let matches = r.features.is_none()
            && r.os.as_ref().is_none_or(|o| {
                o.name.as_deref().is_none_or(|n| n == os.name) && o.arch.as_deref().is_none_or(|a| a == os.arch)
            });
        if matches {
            ok = r.action == "allow";
        }
    }
    ok
}

#[derive(Debug, Clone, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LibDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibDownloads>,
    /// Maven base URL, used by Fabric and Quilt libraries that have no `downloads` block.
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// Old-style natives: OS name to classifier, e.g. "windows" to "natives-windows".
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

/// One file a library needs: path under `libraries/`, where to get it, checksum.
#[derive(Debug, Clone, PartialEq)]
pub struct LibFile {
    pub path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// "org.ow2.asm:asm:9.7" becomes "org/ow2/asm/asm/9.7/asm-9.7.jar".
pub fn maven_path(name: &str) -> String {
    let name = name.split('@').next().unwrap_or(name);
    let mut p = name.split(':');
    let (group, artifact, version) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
    let classifier = p.next().map(|c| format!("-{c}")).unwrap_or_default();
    format!("{}/{artifact}/{version}/{artifact}-{version}{classifier}.jar", group.replace('.', "/"))
}

impl Library {
    /// Jars that go on the classpath.
    pub fn jar_files(&self, os: Os) -> Vec<LibFile> {
        if !allowed(&self.rules, os) {
            return vec![];
        }
        let dl = self.downloads.clone().unwrap_or_default();
        if let Some(a) = dl.artifact {
            return vec![LibFile { path: a.path.unwrap_or_else(|| maven_path(&self.name)), url: a.url, sha1: a.sha1, size: a.size }];
        }
        match (&self.url, dl.classifiers.is_none()) {
            (Some(base), true) => {
                let path = maven_path(&self.name);
                vec![LibFile { url: format!("{}/{path}", base.trim_end_matches('/')), path, sha1: self.sha1.clone(), size: self.size }]
            }
            _ => vec![],
        }
    }

    /// Old-style native jars (before 1.19). They are unpacked, not put on the classpath.
    pub fn native_files(&self, os: Os) -> Vec<LibFile> {
        if !allowed(&self.rules, os) {
            return vec![];
        }
        let (Some(natives), Some(classifiers)) = (&self.natives, self.downloads.as_ref().and_then(|d| d.classifiers.as_ref())) else {
            return vec![];
        };
        let Some(key) = natives.get(os.name) else { return vec![] };
        let key = key.replace("${arch}", if os.arch == "x86" { "32" } else { "64" });
        let Some(a) = classifiers.get(&key) else { return vec![] };
        let path = a.path.clone().unwrap_or_else(|| maven_path(&self.name).trim_end_matches(".jar").to_owned() + "-" + &key + ".jar");
        vec![LibFile { path, url: a.url.clone(), sha1: a.sha1.clone(), size: a.size }]
    }

    /// Everything this library needs downloaded.
    pub fn files(&self, os: Os) -> Vec<LibFile> {
        let mut v = self.jar_files(os);
        v.extend(self.native_files(os));
        v
    }

    /// "group:artifact" plus classifier, used to drop duplicates when merging.
    fn key(&self) -> String {
        let mut p = self.name.split(':');
        let (g, a, _v) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next());
        format!("{g}:{a}:{}", p.next().unwrap_or(""))
    }
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Value>,
    #[serde(default)]
    pub jvm: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Downloads {
    pub client: Artifact,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JavaVersion {
    pub component: String,
    #[serde(rename = "majorVersion")]
    pub major: u32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionMeta {
    pub id: String,
    #[serde(default, rename = "inheritsFrom")]
    pub inherits_from: Option<String>,
    #[serde(default, rename = "mainClass")]
    pub main_class: Option<String>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    /// Pre-1.13 versions use one string instead of `arguments`.
    #[serde(default, rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default, rename = "assetIndex")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub downloads: Option<Downloads>,
    #[serde(default, rename = "javaVersion")]
    pub java_version: Option<JavaVersion>,
}

impl VersionMeta {
    pub fn parse(json: &str) -> crate::Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    /// Apply a loader's version (`self`) on top of vanilla (`parent`).
    pub fn merge_onto(self, parent: VersionMeta) -> VersionMeta {
        let (pa, ca) = (parent.arguments.unwrap_or_default(), self.arguments.unwrap_or_default());
        let mut seen = HashSet::new();
        let libraries = self.libraries.into_iter().chain(parent.libraries).filter(|l| seen.insert(l.key())).collect();
        VersionMeta {
            id: self.id,
            inherits_from: None,
            main_class: self.main_class.or(parent.main_class),
            arguments: Some(Arguments {
                game: pa.game.into_iter().chain(ca.game).collect(),
                jvm: pa.jvm.into_iter().chain(ca.jvm).collect(),
            }),
            minecraft_arguments: self.minecraft_arguments.or(parent.minecraft_arguments),
            libraries,
            asset_index: self.asset_index.or(parent.asset_index),
            downloads: self.downloads.or(parent.downloads),
            java_version: self.java_version.or(parent.java_version),
        }
    }
}

/// The asset index file: names of sounds, languages and textures mapped to hashes.
#[derive(Debug, Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

impl AssetObject {
    pub fn url(&self) -> String {
        format!("https://resources.download.minecraft.net/{}/{}", &self.hash[..2], self.hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: Os = Os { name: "windows", arch: "x86_64" };
    const LIN: Os = Os { name: "linux", arch: "x86_64" };

    fn lib(json: &str) -> Library {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn maven_paths() {
        assert_eq!(maven_path("org.ow2.asm:asm:9.7"), "org/ow2/asm/asm/9.7/asm-9.7.jar");
        assert_eq!(maven_path("org.lwjgl:lwjgl:3.3.3:natives-windows"), "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar");
    }

    #[test]
    fn os_rules_pick_the_right_natives() {
        let l = lib(r#"{"name":"org.lwjgl:lwjgl:3.3.3:natives-windows",
            "rules":[{"action":"allow","os":{"name":"windows"}}],
            "downloads":{"artifact":{"path":"p/w.jar","url":"u","sha1":"s","size":1}}}"#);
        assert_eq!(l.files(WIN).len(), 1);
        assert!(l.files(LIN).is_empty());
    }

    #[test]
    fn disallow_rule_and_features_rule() {
        let l = lib(r#"{"name":"a:b:1","rules":[{"action":"allow"},{"action":"disallow","os":{"name":"linux"}}],
            "downloads":{"artifact":{"path":"p.jar","url":"u"}}}"#);
        assert!(l.files(LIN).is_empty());
        assert_eq!(l.files(WIN).len(), 1);
        let demo: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow","features":{"is_demo_user":true}}]"#).unwrap();
        assert!(!allowed(&demo, WIN));
    }

    #[test]
    fn fabric_style_library_uses_maven_url() {
        let l = lib(r#"{"name":"net.fabricmc:fabric-loader:0.16.9","url":"https://maven.fabricmc.net/"}"#);
        let f = l.files(WIN);
        assert_eq!(f[0].path, "net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar");
        assert_eq!(f[0].url, "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar");
    }

    #[test]
    fn old_style_natives_resolve_classifier() {
        let l = lib(r#"{"name":"org.lwjgl.lwjgl:lwjgl-platform:2.9.4","natives":{"windows":"natives-windows"},
            "downloads":{"classifiers":{"natives-windows":{"path":"x/natives.jar","url":"u","sha1":"s","size":5}}}}"#);
        let f = l.files(WIN);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].path, "x/natives.jar");
        assert!(l.files(LIN).is_empty());
    }

    #[test]
    fn merge_combines_arguments_and_dedupes_libraries() {
        let vanilla = VersionMeta::parse(r#"{"id":"1.21.1","mainClass":"net.minecraft.client.main.Main",
            "arguments":{"game":["--a"],"jvm":["-Xj"]},
            "libraries":[{"name":"org.ow2.asm:asm:9.6"},{"name":"com.x:y:1"}],
            "assetIndex":{"id":"17","url":"u"},"downloads":{"client":{"url":"c"}},
            "javaVersion":{"component":"java-runtime-delta","majorVersion":21}}"#).unwrap();
        let fabric = VersionMeta::parse(r#"{"id":"fabric-loader-0.16.9-1.21.1","inheritsFrom":"1.21.1",
            "mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
            "arguments":{"game":["--b"],"jvm":[]},
            "libraries":[{"name":"org.ow2.asm:asm:9.7"}]}"#).unwrap();
        let m = fabric.merge_onto(vanilla);
        assert_eq!(m.id, "fabric-loader-0.16.9-1.21.1");
        assert_eq!(m.main_class.as_deref(), Some("net.fabricmc.loader.impl.launch.knot.KnotClient"));
        assert_eq!(m.arguments.unwrap().game.len(), 2);
        let names: Vec<_> = m.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["org.ow2.asm:asm:9.7", "com.x:y:1"]);
        assert_eq!(m.asset_index.unwrap().id, "17");
        assert_eq!(m.java_version.unwrap().major, 21);
    }

    #[test]
    fn asset_urls_use_first_two_hash_chars() {
        let o = AssetObject { hash: "abcdef".into(), size: 1 };
        assert_eq!(o.url(), "https://resources.download.minecraft.net/ab/abcdef");
    }
}
