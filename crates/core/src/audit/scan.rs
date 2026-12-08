//! Static scan of a jar. The jar is read as a zip in memory and nothing is written to disk.
//! This is an inspection tool, not an antivirus: it reports what it saw and the exact strings behind every finding.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io::{Cursor, Read},
    time::{Duration, Instant},
};

/// Bump when the rules change, so cached scans are made again.
pub const SCANNER: u32 = 1;
pub const MAX_ENTRIES: usize = 5000;
pub const MAX_JAR_BYTES: u64 = 200 * 1024 * 1024;
const MAX_RESOURCE: u64 = 1024 * 1024;
const BIG_STRING: usize = 100 * 1024;
pub const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weight {
    Low,
    Medium,
    High,
}

/// One finding: which rule, in which class, and the exact strings that matched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleHit {
    pub rule: String,
    pub weight: Weight,
    pub class: String,
    pub matched: Vec<String>,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Scan {
    /// Loaders the jar says it is built for: fabric, quilt, forge, neoforge.
    pub loaders: Vec<String>,
    pub mod_id: Option<String>,
    pub nested_jars: u32,
    pub mixin_configs: u32,
    pub access_wideners: u32,
    /// META-INF has a signature. A weak good sign, nothing more.
    pub signed: bool,
    pub classes: u32,
    pub short_names: u32,
    pub non_ascii_names: u32,
    /// "none", "some" or "heavy". Plenty of honest mods are obfuscated, so this never flags a jar by itself.
    pub obfuscation: String,
    pub hits: Vec<RuleHit>,
    pub flagged: bool,
    /// Set when the scan stopped early, with the reason.
    pub incomplete: Option<String>,
}

/// Every CONSTANT_Utf8 string in a class file. Returns None for anything that is not a well-formed constant pool.
pub fn constant_strings(class: &[u8]) -> Option<Vec<String>> {
    let rd = |at: usize, n: usize| class.get(at..at + n);
    if rd(0, 4)? != [0xCA, 0xFE, 0xBA, 0xBE] {
        return None;
    }
    let count = u16::from_be_bytes(rd(8, 2)?.try_into().ok()?) as usize;
    let (mut at, mut i, mut out) = (10usize, 1usize, vec![]);
    while i < count {
        let tag = *class.get(at)?;
        at += 1;
        match tag {
            1 => {
                let len = u16::from_be_bytes(rd(at, 2)?.try_into().ok()?) as usize;
                out.push(String::from_utf8_lossy(rd(at + 2, len)?).into_owned());
                at += 2 + len;
            }
            3 | 4 | 9 | 10 | 11 | 12 | 17 | 18 => at += 4,
            5 | 6 => {
                at += 8;
                i += 1; // long and double take two slots
            }
            7 | 8 | 16 | 19 | 20 => at += 2,
            15 => at += 3,
            _ => return None,
        }
        i += 1;
    }
    Some(out)
}

fn is_ipv4_host(s: &str) -> bool {
    let (scheme, rest) = s.split_once("://").map_or((false, s), |(_, r)| (true, r));
    let host_port = rest.split('/').next().unwrap_or("");
    let (host, port) = host_port.split_once(':').map_or((host_port, false), |(h, _)| (h, true));
    let parts: Vec<&str> = host.split('.').collect();
    // A version number looks like an address, so only count ones with a scheme or a port.
    (scheme || port)
        && parts.len() == 4
        && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.parse::<u16>().is_ok_and(|n| n <= 255))
        && !matches!(parts[0], "0" | "10" | "127" | "255")
        && !(parts[0] == "192" && parts[1] == "168")
        && !(parts[0] == "169" && parts[1] == "254")
}

fn b64_or_hex(s: &str) -> bool {
    let ok = s.bytes().filter(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')).count();
    ok * 100 >= s.len() * 95
}

fn entropy(data: &[u8]) -> f64 {
    let mut counts = [0usize; 256];
    data.iter().for_each(|b| counts[*b as usize] += 1);
    counts.iter().filter(|c| **c > 0).map(|c| {
        let p = *c as f64 / data.len() as f64;
        -p * p.log2()
    }).sum()
}

struct Found<'a> {
    strings: &'a [String],
}

impl Found<'_> {
    fn exact(&self, wanted: &[&str]) -> Vec<String> {
        wanted.iter().filter(|w| self.strings.iter().any(|s| s == **w)).map(|w| w.to_string()).collect()
    }
    fn has(&self, w: &str) -> bool {
        self.strings.iter().any(|s| s == w)
    }
    fn containing(&self, needles: &[&str]) -> Vec<String> {
        let mut out = vec![];
        for s in self.strings.iter().filter(|s| s.len() < 2000) {
            let low = s.to_ascii_lowercase();
            if needles.iter().any(|n| low.contains(n)) {
                out.push(s.clone());
            }
        }
        out.dedup();
        out.truncate(5);
        out
    }
}

/// Rules for one class. A class is flagged by one high-weight finding or by three different medium ones together.
fn class_rules(class: &str, strings: &[String]) -> Vec<RuleHit> {
    let f = Found { strings };
    let hit = |rule: &str, weight, matched: Vec<String>, why: &str| RuleHit { rule: rule.into(), weight, class: class.into(), matched, why: why.into() };
    let mut mediums: Vec<RuleHit> = vec![];
    let mut highs: Vec<RuleHit> = vec![];

    let exec = if f.has("java/lang/ProcessBuilder") {
        f.exact(&["java/lang/ProcessBuilder"])
    } else if f.has("java/lang/Runtime") && f.has("getRuntime") && f.has("exec") {
        f.exact(&["java/lang/Runtime", "getRuntime", "exec"])
    } else {
        vec![]
    };
    let net = if f.has("java/net/URL") && f.has("openConnection") {
        f.exact(&["java/net/URL", "openConnection"])
    } else {
        f.exact(&["java/net/Socket"])
    };
    let mut encode = f.exact(&["java/util/Base64"]);
    encode.extend(strings.iter().filter(|s| s.starts_with("javax/crypto/")).take(3).cloned());
    let classload = f.exact(&["defineClass", "java/net/URLClassLoader"]);
    let mut shell = f.containing(&["powershell", "cmd.exe", "chmod "]);
    if f.has("chmod") {
        shell.push("chmod".into());
    }
    let paste = f.containing(&["pastebin.com"]);
    let ips: Vec<String> = strings.iter().filter(|s| s.len() < 100 && is_ipv4_host(s)).take(5).cloned().collect();

    if !exec.is_empty() { mediums.push(hit("runs-programs", Weight::Medium, exec.clone(), "Starts another program on the computer")); }
    if !net.is_empty() { mediums.push(hit("opens-network", Weight::Medium, net.clone(), "Opens a network connection")); }
    if !encode.is_empty() { mediums.push(hit("encodes-data", Weight::Medium, encode.clone(), "Uses Base64 or encryption")); }
    if !classload.is_empty() { mediums.push(hit("loads-code", Weight::Medium, classload.clone(), "Defines or loads classes at run time")); }
    if !shell.is_empty() { mediums.push(hit("shell-commands", Weight::Medium, shell.clone(), "Mentions a shell or a file permission command")); }
    if !paste.is_empty() { mediums.push(hit("pastebin-link", Weight::Medium, paste.clone(), "Links to Pastebin")); }
    if !ips.is_empty() { mediums.push(hit("raw-ip-address", Weight::Medium, ips.clone(), "Contains a raw IP address")); }

    let webhook = f.containing(&["discord.com/api/webhooks", "discordapp.com/api/webhooks"]);
    if !webhook.is_empty() { highs.push(hit("discord-webhook", Weight::High, webhook, "Contains a Discord webhook address")); }
    if !exec.is_empty() && !net.is_empty() && !encode.is_empty() {
        let all = [exec.clone(), net.clone(), encode.clone()].concat();
        highs.push(hit("exec-network-encoded", Weight::High, all, "Runs programs, uses the network and encodes data in one class"));
    }
    if !classload.is_empty() && !net.is_empty() {
        highs.push(hit("remote-code", Weight::High, [classload.clone(), net.clone()].concat(), "Can load classes while it talks to the network"));
    }
    if !exec.is_empty() && !shell.is_empty() && (!net.is_empty() || !paste.is_empty() || !ips.is_empty()) {
        highs.push(hit("shell-download", Weight::High, [exec, shell, net].concat(), "Runs shell commands and reaches the network"));
    }
    // The JVM caps one string constant at 65,535 bytes, so a big payload is split over many. Add up the encoded ones.
    let encoded: Vec<&String> = strings.iter().filter(|s| s.len() >= 1024 && b64_or_hex(s)).collect();
    let total: usize = encoded.iter().map(|s| s.len()).sum();
    if total > BIG_STRING {
        let first = encoded[0];
        highs.push(hit("large-encoded-string", Weight::High, vec![format!("{} constants, {} characters of Base64 or hex in total, the first starting {}", encoded.len(), total, &first[..24.min(first.len())])], "Holds a very large encoded payload"));
    }

    let mut out = vec![];
    if !highs.is_empty() || mediums.len() >= 3 {
        out.extend(mediums);
        out.extend(highs);
        let low = f.exact(&["setAccessible"]);
        if !low.is_empty() {
            out.push(hit("reflection-access", Weight::Low, low, "Opens up private members with reflection"));
        }
    }
    out
}

/// Scan a jar's bytes. `budget` is the wall-clock limit.
pub fn scan(data: &[u8], budget: Duration) -> Scan {
    let start = Instant::now();
    let mut out = Scan { obfuscation: "none".into(), ..Scan::default() };
    if data.len() as u64 > MAX_JAR_BYTES {
        out.incomplete = Some("Larger than 200 MB, so it was not scanned".into());
        return out;
    }
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(data)) else {
        out.incomplete = Some("Not a readable zip file".into());
        return out;
    };
    let total = zip.len();
    if total > MAX_ENTRIES {
        out.incomplete = Some(format!("{total} entries. Only the first {MAX_ENTRIES} were scanned"));
    }
    let mut resource_hits: Vec<RuleHit> = vec![];
    let mut seen_loaders: HashSet<&str> = HashSet::new();

    for i in 0..total.min(MAX_ENTRIES) {
        if start.elapsed() > budget {
            out.incomplete = Some(format!("Stopped after {} seconds", budget.as_secs()));
            break;
        }
        let Ok(mut file) = zip.by_index(i) else { continue };
        if file.is_dir() {
            continue;
        }
        let name = file.name().to_string();
        let lower = name.to_ascii_lowercase();
        let size = file.size();

        // Nothing here needs the contents, so these are counted without reading.
        if lower.starts_with("meta-inf/") && !lower["meta-inf/".len()..].contains('/') && [".sf", ".rsa", ".dsa", ".ec"].iter().any(|e| lower.ends_with(e)) {
            out.signed = true;
        }
        if (lower.starts_with("meta-inf/jarjar/") || lower.starts_with("meta-inf/jars/")) && lower.ends_with(".jar") {
            out.nested_jars += 1;
            continue;
        }
        if lower.ends_with(".accesswidener") || lower.ends_with(".cfg") && lower.contains("accesstransformer") {
            out.access_wideners += 1;
        }
        if lower.ends_with(".mixins.json") || (lower.rsplit('/').next().is_some_and(|f| f.starts_with("mixins.") && f.ends_with(".json"))) {
            out.mixin_configs += 1;
        }
        let meta = match lower.as_str() {
            "fabric.mod.json" => Some("fabric"),
            "quilt.mod.json" => Some("quilt"),
            "meta-inf/mods.toml" => Some("forge"),
            "meta-inf/neoforge.mods.toml" => Some("neoforge"),
            _ => None,
        };
        let is_class = lower.ends_with(".class");
        let bare = !is_class && !name.rsplit('/').next().unwrap_or("").contains('.');
        if !(is_class || meta.is_some() || bare) {
            continue;
        }
        // Resources over 1 MB are skipped by design. That is not an error.
        if size > MAX_RESOURCE {
            continue;
        }
        let mut buf = Vec::with_capacity(size as usize);
        if file.by_ref().take(MAX_RESOURCE + 1).read_to_end(&mut buf).is_err() {
            continue;
        }
        if let Some(loader) = meta {
            if seen_loaders.insert(loader) {
                out.loaders.push(loader.into());
            }
            if out.mod_id.is_none() {
                out.mod_id = mod_id(loader, &buf);
            }
        } else if is_class {
            out.classes += 1;
            let simple = name.rsplit('/').next().unwrap_or("").trim_end_matches(".class");
            let simple = simple.split('$').next().unwrap_or(simple);
            if (1..=2).contains(&simple.len()) && simple.bytes().all(|b| b.is_ascii_lowercase()) {
                out.short_names += 1;
            }
            if !simple.is_ascii() {
                out.non_ascii_names += 1;
            }
            if let Some(strings) = constant_strings(&buf) {
                out.hits.extend(class_rules(&name, &strings));
            }
        } else if buf.len() >= 4096 && !lower.starts_with("meta-inf/") && entropy(&buf) > 7.5 {
            resource_hits.push(RuleHit {
                rule: "high-entropy-resource".into(),
                weight: Weight::Medium,
                class: name.clone(),
                matched: vec![format!("{} bytes with no file extension, entropy {:.2} bits per byte", buf.len(), entropy(&buf))],
                why: "Looks like packed or encrypted data".into(),
            });
        }
    }
    // Resources count together as a group: three odd blobs flag a jar, one does not.
    if resource_hits.len() >= 3 {
        out.hits.extend(resource_hits);
    }
    if out.classes > 0 {
        let short = out.short_names as f32 / out.classes as f32;
        let wide = out.non_ascii_names as f32 / out.classes as f32;
        out.obfuscation = if short > 0.5 || wide > 0.3 { "heavy" } else if short > 0.2 || wide > 0.05 { "some" } else { "none" }.into();
    }
    out.flagged = out.hits.iter().any(|h| h.weight != Weight::Low);
    out
}

pub(crate) fn mod_id(loader: &str, buf: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(buf).ok()?;
    match loader {
        "fabric" => serde_json::from_str::<serde_json::Value>(text).ok()?.get("id")?.as_str().map(String::from),
        "quilt" => serde_json::from_str::<serde_json::Value>(text).ok()?.get("quilt_loader")?.get("id")?.as_str().map(String::from),
        _ => {
            let line = text.lines().find(|l| l.trim_start().starts_with("modId"))?;
            Some(line.split('=').nth(1)?.trim().trim_matches(['"', '\'']).to_string())
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// A class file that has only a constant pool, which is all the scanner reads.
    pub fn fake_class(strings: &[&str]) -> Vec<u8> {
        let mut v = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 52];
        v.extend((strings.len() as u16 + 1).to_be_bytes());
        for s in strings {
            v.push(1);
            v.extend((s.len() as u16).to_be_bytes());
            v.extend(s.as_bytes());
        }
        v.extend([0, 0x21, 0, 0]);
        v
    }

    pub fn jar(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (n, d) in files {
            w.start_file(*n, opts).unwrap();
            w.write_all(d).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    const EXEC: [&str; 3] = ["java/lang/Runtime", "getRuntime", "exec"];
    const NET: [&str; 2] = ["java/net/URL", "openConnection"];

    #[test]
    fn reads_every_constant_including_after_long_and_double() {
        let mut c = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 52, 0, 6];
        c.extend([5, 0, 0, 0, 0, 0, 0, 0, 1]); // a long takes slots 1 and 2
        c.extend([1, 0, 3, b'a', b'b', b'c']); // slot 3
        c.extend([7, 0, 3]); // slot 4: a class reference
        c.extend([1, 0, 2, b'h', b'i']); // slot 5
        assert_eq!(constant_strings(&c).unwrap(), vec!["abc", "hi"]);
        assert!(constant_strings(b"not a class").is_none());
        assert!(constant_strings(&c[..14]).is_none()); // cut short
    }

    #[test]
    fn exec_base64_and_url_in_one_class_is_flagged_with_all_three_rules() {
        let class = fake_class(&[EXEC.as_slice(), NET.as_slice(), &["java/util/Base64"]].concat());
        let s = scan(&jar(&[("evil/Dropper.class", class)]), TIMEOUT);
        assert!(s.flagged);
        let rules: Vec<&str> = s.hits.iter().map(|h| h.rule.as_str()).collect();
        for r in ["runs-programs", "opens-network", "encodes-data", "exec-network-encoded"] {
            assert!(rules.contains(&r), "missing {r} in {rules:?}");
        }
        let exec = s.hits.iter().find(|h| h.rule == "runs-programs").unwrap();
        assert_eq!(exec.class, "evil/Dropper.class");
        assert_eq!(exec.matched, vec!["java/lang/Runtime", "getRuntime", "exec"]);
    }

    #[test]
    fn three_medium_rules_flag_but_two_do_not() {
        let two = fake_class(&[EXEC.as_slice(), NET.as_slice()].concat());
        assert!(!scan(&jar(&[("A.class", two)]), TIMEOUT).flagged);
        let three = fake_class(&[NET.as_slice(), &["defineClass", "chmod", "x"]].concat());
        let s = scan(&jar(&[("A.class", three)]), TIMEOUT);
        assert!(s.flagged, "{:?}", s.hits);
    }

    #[test]
    fn spread_over_separate_classes_is_not_flagged() {
        let s = scan(&jar(&[("A.class", fake_class(&EXEC)), ("B.class", fake_class(&NET)), ("C.class", fake_class(&["java/util/Base64"]))]), TIMEOUT);
        assert!(!s.flagged);
    }

    #[test]
    fn a_discord_webhook_is_flagged_on_its_own() {
        let class = fake_class(&["https://discord.com/api/webhooks/123/abc"]);
        let s = scan(&jar(&[("W.class", class)]), TIMEOUT);
        assert!(s.flagged);
        assert_eq!(s.hits[0].rule, "discord-webhook");
        assert_eq!(s.hits[0].matched, vec!["https://discord.com/api/webhooks/123/abc"]);
    }

    #[test]
    fn ordinary_runtime_use_and_an_obfuscated_heavy_jar_are_not_flagged() {
        // availableProcessors only needs getRuntime, never exec
        let mut files: Vec<(String, Vec<u8>)> = vec![("net/caffeinemc/Sodium.class".into(), fake_class(&["java/lang/Runtime", "getRuntime", "availableProcessors", "java/net/URL", "java/util/Base64", "setAccessible"]))];
        for a in 'a'..='z' {
            for b in ['a', 'b', 'c', 'd'] {
                files.push((format!("net/caffeinemc/{a}{b}.class"), fake_class(&["x", "java/lang/Object"])));
            }
        }
        let refs: Vec<(&str, Vec<u8>)> = files.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
        let s = scan(&jar(&refs), TIMEOUT);
        assert!(!s.flagged, "{:?}", s.hits);
        assert_eq!(s.obfuscation, "heavy");
        assert!(s.short_names > 100);
    }

    #[test]
    fn huge_encoded_strings_are_flagged() {
        // one string constant tops out at 65,535 bytes, so a payload comes as several
        let part = "QUJD".repeat(15_000);
        let class = fake_class(&[part.as_str(), part.as_str()]);
        assert!(class.len() < MAX_RESOURCE as usize);
        let s = scan(&jar(&[("P.class", class)]), TIMEOUT);
        assert!(s.flagged);
        assert_eq!(s.hits[0].rule, "large-encoded-string");
    }

    #[test]
    fn reads_metadata_without_flagging() {
        let fabric = br#"{"schemaVersion":1,"id":"coolmod","version":"1"}"#.to_vec();
        let toml = b"modLoader=\"javafml\"\n[[mods]]\nmodId=\"coolmod\"\n".to_vec();
        let s = scan(
            &jar(&[
                ("fabric.mod.json", fabric),
                ("META-INF/mods.toml", toml),
                ("META-INF/jarjar/lib-1.0.jar", vec![0; 10]),
                ("cool.mixins.json", b"{}".to_vec()),
                ("cool.accesswidener", b"x".to_vec()),
                ("META-INF/CERT.RSA", vec![1]),
            ]),
            TIMEOUT,
        );
        assert_eq!(s.loaders, vec!["fabric", "forge"]);
        assert_eq!(s.mod_id.as_deref(), Some("coolmod"));
        assert_eq!((s.nested_jars, s.mixin_configs, s.access_wideners, s.signed, s.flagged), (1, 1, 1, true, false));
    }

    #[test]
    fn limits_are_reported_as_incomplete() {
        let s = scan(&jar(&[("A.class", fake_class(&["x"]))]), Duration::ZERO);
        assert!(s.incomplete.unwrap().contains("Stopped after"));
        let many: Vec<(String, Vec<u8>)> = (0..5100).map(|i| (format!("r/{i}.txt"), vec![0])).collect();
        let refs: Vec<(&str, Vec<u8>)> = many.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
        assert!(scan(&jar(&refs), TIMEOUT).incomplete.unwrap().contains("5100 entries"));
        assert_eq!(scan(b"garbage", TIMEOUT).incomplete.as_deref(), Some("Not a readable zip file"));
    }

    #[test]
    fn big_classes_are_skipped_not_read() {
        let big = fake_class(&["java/lang/ProcessBuilder", &"x".repeat(60_000)]);
        let mut pad = big.clone();
        pad.resize(MAX_RESOURCE as usize + 10, 0);
        let s = scan(&jar(&[("Big.class", pad)]), TIMEOUT);
        assert_eq!(s.classes, 0);
        assert!(!s.flagged);
    }

    #[test]
    fn packed_blobs_with_no_extension_flag_only_in_threes() {
        // pseudo-random bytes from a simple generator
        let mut x = 12345u32;
        let blob: Vec<u8> = (0..8192).map(|_| { x = x.wrapping_mul(1664525).wrapping_add(1013904223); (x >> 24) as u8 }).collect();
        let one = scan(&jar(&[("data/blob", blob.clone())]), TIMEOUT);
        assert!(!one.flagged);
        let three = scan(&jar(&[("d/a", blob.clone()), ("d/b", blob.clone()), ("d/c", blob)]), TIMEOUT);
        assert!(three.flagged);
    }

    #[test]
    fn raw_addresses_need_a_scheme_or_port() {
        assert!(is_ipv4_host("http://45.12.99.3/x"));
        assert!(is_ipv4_host("45.12.99.3:8080"));
        assert!(!is_ipv4_host("1.20.1.0"));
        assert!(!is_ipv4_host("http://127.0.0.1:25565"));
        assert!(!is_ipv4_host("http://192.168.1.4/a"));
    }
}
