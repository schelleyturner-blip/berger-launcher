//! The pack's saved server list, and a plain Server List Ping to see what each server runs.
//! This is the same request the game makes when it draws its server screen.
use super::{
    nbt::{self, Tag},
    plan::{Level, ServerRow},
    tables,
};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub name: String,
    pub address: String,
}

/// Entries from servers.dat. A missing or unreadable file is an empty list, never an error.
pub fn read_list(pack: &std::path::Path) -> Vec<Saved> {
    let Ok(raw) = std::fs::read(pack.join("servers.dat")) else { return vec![] };
    let Ok(root) = nbt::parse_maybe_gzip(&raw) else { return vec![] };
    root.get("servers")
        .map(|l| l.as_list())
        .unwrap_or(&[])
        .iter()
        .filter_map(|e| {
            let address = e.get("ip").and_then(Tag::as_str)?.trim().to_owned();
            (!address.is_empty()).then(|| Saved { name: e.get("name").and_then(Tag::as_str).unwrap_or(&address).to_owned(), address })
        })
        .collect()
}

fn varint(mut n: u32, out: &mut Vec<u8>) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

async fn read_varint(s: &mut TcpStream) -> std::io::Result<u32> {
    let (mut n, mut shift) = (0u32, 0);
    loop {
        let b = s.read_u8().await?;
        n |= ((b & 0x7f) as u32) << shift;
        if b & 0x80 == 0 {
            return Ok(n);
        }
        shift += 7;
        if shift > 28 {
            return Err(std::io::Error::other("bad varint"));
        }
    }
}

/// Split "host", "host:port" into a host and port. IPv6 in brackets is handled.
pub fn split_address(addr: &str) -> (String, u16) {
    let addr = addr.trim();
    if let Some(rest) = addr.strip_prefix('[') {
        if let Some((host, tail)) = rest.split_once(']') {
            return (host.to_owned(), tail.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(25565));
        }
    }
    match addr.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h.to_owned(), p.parse().unwrap_or(25565)),
        _ => (addr.to_owned(), 25565),
    }
}

/// Asks one server for its status. Gives the JSON it answered with and how many milliseconds the answer took.
/// Errors are plain words for the reason line.
async fn query(address: &str, wait: Duration) -> Result<(serde_json::Value, u64), String> {
    let (host, port) = split_address(address);
    let go = async {
        let mut s = TcpStream::connect((host.as_str(), port)).await.map_err(|e| format!("could not connect ({e})"))?;
        let mut hs = vec![0u8];
        varint(u32::MAX, &mut hs); // -1: "no particular version", as status pings do
        varint(host.len() as u32, &mut hs);
        hs.extend(host.as_bytes());
        hs.extend(port.to_be_bytes());
        varint(1, &mut hs);
        let mut pkt = Vec::new();
        varint(hs.len() as u32, &mut pkt);
        pkt.extend(hs);
        pkt.extend([1, 0]); // status request
        let sent = std::time::Instant::now();
        s.write_all(&pkt).await.map_err(|e| e.to_string())?;
        let len = read_varint(&mut s).await.map_err(|e| e.to_string())? as usize;
        let ms = sent.elapsed().as_millis() as u64;
        if len == 0 || len > 1 << 20 {
            return Err("sent a reply that was not a status".to_string());
        }
        let mut body = vec![0u8; len];
        s.read_exact(&mut body).await.map_err(|e| e.to_string())?;
        // packet id (0), then the length of the JSON text
        let mut at = 0;
        let mut next = |body: &[u8]| {
            let (mut n, mut shift) = (0u32, 0);
            while at < body.len() {
                let b = body[at];
                at += 1;
                n |= ((b & 0x7f) as u32) << shift;
                if b & 0x80 == 0 {
                    return Some(n);
                }
                shift += 7;
            }
            None
        };
        if next(&body) != Some(0) {
            return Err("sent a reply that was not a status".to_string());
        }
        let n = next(&body).ok_or("sent a reply that was cut short")? as usize;
        let json = body.get(at..at + n).ok_or("sent a reply that was cut short")?;
        let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| "sent a status Berger could not read".to_string())?;
        Ok((v, ms))
    };
    timeout(wait, go).await.map_err(|_| format!("did not answer within {} seconds", wait.as_secs().max(1)))?
}

/// What the server calls its version, like "Paper 1.21.4". Errors are plain words for the reason line.
pub async fn ping(address: &str, wait: Duration) -> Result<String, String> {
    let (v, _) = query(address, wait).await?;
    v["version"]["name"].as_str().map(str::to_owned).ok_or_else(|| "did not say which version it runs".to_string())
}

/// What a server said about itself, for the "is it up" dot.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Status {
    pub online: bool,
    pub players: u32,
    pub max: u32,
    /// How long the answer took, in milliseconds.
    pub ms: u64,
    pub version: String,
    /// The message of the day with colour codes taken out. May be empty.
    pub motd: String,
    /// When it is not online: the reason in plain words.
    pub why: String,
}

/// Flattens a server's description, which is a string or a tree of text parts, and drops colour codes.
pub fn plain_motd(d: &serde_json::Value) -> String {
    fn walk(v: &serde_json::Value, out: &mut String) {
        match v {
            serde_json::Value::String(s) => out.push_str(s),
            serde_json::Value::Object(o) => {
                if let Some(t) = o.get("text").and_then(|t| t.as_str()) {
                    out.push_str(t);
                }
                if let Some(e) = o.get("extra").and_then(|e| e.as_array()) {
                    e.iter().for_each(|x| walk(x, out));
                }
            }
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut raw = String::new();
    walk(d, &mut raw);
    let mut out = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\u{a7}' {
            chars.next(); // the colour or style letter after the section sign
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub async fn status(address: &str, wait: Duration) -> Status {
    match query(address, wait).await {
        Ok((v, ms)) => Status {
            online: true,
            players: v["players"]["online"].as_u64().unwrap_or(0) as u32,
            max: v["players"]["max"].as_u64().unwrap_or(0) as u32,
            ms,
            version: v["version"]["name"].as_str().unwrap_or("").to_owned(),
            motd: plain_motd(&v["description"]),
            why: String::new(),
        },
        Err(why) => Status { online: false, players: 0, max: 0, ms: 0, version: String::new(), motd: String::new(), why },
    }
}

/// The verdict for one server, from what it reported and the target version.
pub fn judge(saved: &Saved, answer: Result<String, String>, target: &str) -> ServerRow {
    let (name, address) = (saved.name.clone(), saved.address.clone());
    match answer {
        Ok(reports) => {
            let token = tables::version_token(&reports);
            if token.as_deref() == Some(target) {
                ServerRow { name, address, level: Level::Ready, reason: format!("Reports {reports}, which matches {target}."), reports: Some(reports) }
            } else {
                let shown = token.unwrap_or_else(|| reports.clone());
                ServerRow {
                    name,
                    address,
                    level: Level::Caution,
                    reason: format!("Reports {shown}, and the new pack runs {target}. If the server uses ViaVersion it may still let you in, otherwise it will not."),
                    reports: Some(reports),
                }
            }
        }
        Err(why) => ServerRow { name, address, level: Level::Unchecked, reports: None, reason: format!("Not checked: it {why}.") },
    }
}

/// Ping every saved server at once. `wait` is two seconds in the app.
pub async fn check(list: &[Saved], target: &str, wait: Duration) -> Vec<ServerRow> {
    let answers = futures::future::join_all(list.iter().map(|s| ping(&s.address, wait))).await;
    list.iter().zip(answers).map(|(s, a)| judge(s, a, target)).collect()
}

/// Same list, with nothing sent anywhere. Used when pinging is turned off.
pub fn unchecked(list: &[Saved]) -> Vec<ServerRow> {
    list.iter().map(|s| ServerRow { name: s.name.clone(), address: s.address.clone(), level: Level::Unchecked, reports: None, reason: "Not checked: pinging servers is turned off in Settings.".into() }).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::upgrade::nbt::build::*;

    /// A stand-in server that answers one status request with the given version name.
    pub(crate) async fn fake_server(version: &'static str) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0u8; 256];
                let _ = s.read(&mut buf).await;
                let json = format!(r#"{{"version":{{"name":"{version}","protocol":769}},"players":{{"max":20,"online":1}}}}"#);
                let mut body = vec![0u8];
                varint(json.len() as u32, &mut body);
                body.extend(json.as_bytes());
                let mut out = Vec::new();
                varint(body.len() as u32, &mut out);
                out.extend(body);
                let _ = s.write_all(&out).await;
            }
        });
        addr
    }

    #[test]
    fn reads_saved_servers_and_survives_a_missing_file() {
        let dir = std::env::temp_dir().join(format!("berger-srv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read_list(&dir).is_empty());
        let raw = compound("", vec![list_of_compounds("servers", vec![vec![text("name", "Home"), text("ip", "play.example.com")], vec![text("ip", "10.0.0.2:25570")], vec![text("name", "Empty"), text("ip", "")]])]);
        std::fs::write(dir.join("servers.dat"), raw).unwrap();
        let l = read_list(&dir);
        assert_eq!(l, vec![Saved { name: "Home".into(), address: "play.example.com".into() }, Saved { name: "10.0.0.2:25570".into(), address: "10.0.0.2:25570".into() }]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn motd_loses_colour_codes_and_joins_parts() {
        assert_eq!(plain_motd(&serde_json::json!("\u{a7}aWelcome \u{a7}lhome")), "Welcome home");
        assert_eq!(plain_motd(&serde_json::json!({"text": "A", "extra": [{"text": " B"}, " C"]})), "A B C");
        assert_eq!(plain_motd(&serde_json::json!(null)), "");
    }

    #[tokio::test]
    async fn status_reports_players_and_a_dead_server_in_words() {
        let up = fake_server("Paper 1.21.4").await;
        let s = status(&up, Duration::from_secs(2)).await;
        assert!(s.online && s.players == 1 && s.max == 20 && s.version == "Paper 1.21.4" && s.why.is_empty());
        // Nothing listens on a port that was just freed.
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let dead = l.local_addr().unwrap().to_string();
        drop(l);
        let s = status(&dead, Duration::from_secs(2)).await;
        // Linux refuses at once ("could not connect"). Windows keeps retrying until the timeout ("did not answer"). Both are a dead server.
        assert!(!s.online && !s.why.is_empty() && s.players == 0, "{s:?}");
    }

    #[test]
    fn splits_addresses() {
        assert_eq!(split_address("play.example.com"), ("play.example.com".into(), 25565));
        assert_eq!(split_address("10.0.0.2:25570"), ("10.0.0.2".into(), 25570));
        assert_eq!(split_address("[::1]:25566"), ("::1".into(), 25566));
        assert_eq!(split_address("[::1]"), ("::1".into(), 25565));
    }

    #[tokio::test]
    async fn pings_in_parallel_and_judges_each_against_the_target() {
        let (a, b) = (fake_server("Paper 1.21.4").await, fake_server("1.20.4").await);
        let list = vec![Saved { name: "A".into(), address: a }, Saved { name: "B".into(), address: b }];
        let rows = check(&list, "1.21.4", Duration::from_secs(2)).await;
        assert_eq!((rows[0].level, rows[1].level), (Level::Ready, Level::Caution));
        assert_eq!(rows[1].reports.as_deref(), Some("1.20.4"));
        assert!(rows[1].reason.contains("ViaVersion") && rows[1].reason.contains("1.20.4"));
    }

    #[tokio::test]
    async fn a_silent_or_closed_server_is_unchecked_after_the_timeout() {
        let quiet = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = quiet.local_addr().unwrap().to_string();
        tokio::spawn(async move {
            let mut held = vec![];
            while let Ok(c) = quiet.accept().await {
                held.push(c); // accept and say nothing
            }
        });
        let started = std::time::Instant::now();
        let rows = check(&[Saved { name: "Q".into(), address: addr }, Saved { name: "Closed".into(), address: "127.0.0.1:1".into() }], "1.21.4", Duration::from_millis(300)).await;
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(rows.iter().all(|r| r.level == Level::Unchecked));
        assert!(rows[0].reason.contains("did not answer"));
        assert_eq!(unchecked(&[Saved { name: "x".into(), address: "y".into() }])[0].level, Level::Unchecked);
    }
}
