//! Downloading files with checksum checks, retries and progress.
use crate::{Error, Result};
use futures::stream::{self, StreamExt};
use serde::Serialize;
use std::{path::{Path, PathBuf}, sync::Arc};

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub stage: String,
    pub done: u64,
    pub total: u64,
}

/// The core calls this as work moves along. The app turns it into UI events.
pub type Report = Arc<dyn Fn(Progress) + Send + Sync>;

pub fn quiet() -> Report {
    Arc::new(|_| {})
}

#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

fn sha1_of(bytes: &[u8]) -> String {
    crate::modrinth::sha1_hex(bytes)
}

/// True when the file is already there and matches what we expect.
async fn is_valid(f: &File) -> bool {
    let Ok(meta) = tokio::fs::metadata(&f.path).await else { return false };
    if let Some(want) = &f.sha1 {
        return match tokio::fs::read(&f.path).await {
            Ok(b) => sha1_of(&b).eq_ignore_ascii_case(want),
            Err(_) => false,
        };
    }
    f.size.is_some_and(|s| s == meta.len())
}

/// Download one file. Skips it if a valid copy exists. Retries 3 times.
pub async fn fetch(http: &reqwest::Client, f: &File) -> Result<()> {
    if is_valid(f).await {
        return Ok(());
    }
    if let Some(dir) = f.path.parent() {
        tokio::fs::create_dir_all(dir).await?;
    }
    let mut last = Error::Other("download failed".into());
    for _ in 0..3 {
        match http.get(&f.url).send().await.and_then(|r| r.error_for_status()) {
            Ok(res) => match res.bytes().await {
                Ok(bytes) => {
                    if let Some(want) = &f.sha1 {
                        if !sha1_of(&bytes).eq_ignore_ascii_case(want) {
                            last = Error::Other(format!("checksum mismatch for {}", f.url));
                            continue;
                        }
                    }
                    // Write beside the target, then rename, so a crash never leaves half a file.
                    let tmp = with_suffix(&f.path, ".part");
                    tokio::fs::write(&tmp, &bytes).await?;
                    tokio::fs::rename(&tmp, &f.path).await?;
                    return Ok(());
                }
                Err(e) => last = e.into(),
            },
            Err(e) => last = e.into(),
        }
    }
    Err(last)
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Download many files at once (`parallel` at a time), reporting progress per file.
pub async fn fetch_all(
    http: &reqwest::Client,
    files: Vec<File>,
    parallel: usize,
    stage: &str,
    report: &Report,
) -> Result<()> {
    let total = files.len() as u64;
    report(Progress { stage: stage.into(), done: 0, total });
    let mut done = 0u64;
    let mut results = stream::iter(files)
        .map(|f| async move { fetch(http, &f).await })
        .buffer_unordered(parallel.max(1));
    while let Some(r) = results.next().await {
        r?;
        done += 1;
        report(Progress { stage: stage.into(), done, total });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};

    /// Tiny local web server that answers every request with `body` and counts requests.
    async fn serve(body: &'static [u8]) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        tokio::spawn(async move {
            loop {
                let (mut sock, _) = listener.accept().await.unwrap();
                h.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut buf = [0u8; 2048];
                    let _ = sock.read(&mut buf).await;
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = sock.write_all(head.as_bytes()).await;
                    let _ = sock.write_all(body).await;
                });
            }
        });
        (url, hits)
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("berger-dl-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[tokio::test]
    async fn downloads_verifies_and_skips_existing() {
        let (url, hits) = serve(b"abc").await;
        let dir = tmp("ok");
        let f = File { url, path: dir.join("a/b.txt"), sha1: Some("a9993e364706816aba3e25717850c26c9cd0d89d".into()), size: None };
        let http = reqwest::Client::new();
        fetch(&http, &f).await.unwrap();
        assert_eq!(std::fs::read(&f.path).unwrap(), b"abc");
        fetch(&http, &f).await.unwrap(); // already valid, no second request
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn rejects_wrong_checksum_and_leaves_no_file() {
        let (url, _) = serve(b"abc").await;
        let dir = tmp("bad");
        let f = File { url, path: dir.join("x.bin"), sha1: Some("0000000000000000000000000000000000000000".into()), size: None };
        assert!(fetch(&reqwest::Client::new(), &f).await.is_err());
        assert!(!f.path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn fetch_all_reports_progress() {
        let (url, _) = serve(b"abc").await;
        let dir = tmp("many");
        let files: Vec<File> = (0..5).map(|i| File { url: url.clone(), path: dir.join(format!("{i}.bin")), sha1: None, size: None }).collect();
        let seen = Arc::new(std::sync::Mutex::new(vec![]));
        let s = seen.clone();
        let report: Report = Arc::new(move |p| s.lock().unwrap().push(p.done));
        fetch_all(&reqwest::Client::new(), files, 3, "Test", &report).await.unwrap();
        let v = seen.lock().unwrap().clone();
        assert_eq!(v.first(), Some(&0));
        assert_eq!(v.last(), Some(&5));
        let _ = std::fs::remove_dir_all(dir);
    }
}
