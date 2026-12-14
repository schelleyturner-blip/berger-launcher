//! Discord activity: "Playing Minecraft, with Berger Launcher" on the person's Discord profile.
//! It is off until the person turns it on. It talks only to the Discord app on the same computer, nothing goes over the internet from here.
//! By default it never shows which pack is being played. That is a separate switch.
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::{atomic::{AtomicU64, Ordering}, mpsc, Mutex};

/// Berger's own Discord application id. It is public, like the Microsoft one. Empty until it is filled in,
/// and until then the id typed in Settings (developer mode) is used.
pub const BUILT_IN_APP_ID: &str = "";

/// What the profile says: (first line, second line). `pack` is the pack being played, if the person allows it to be named.
pub fn texts(show_pack: bool, playing: Option<&str>) -> (String, Option<String>) {
    match playing {
        None => ("In the launcher".into(), Some("Berger Launcher".into())),
        Some(name) if show_pack && !name.trim().is_empty() => (format!("Playing {}", clip(name.trim(), 60)), Some("with Berger Launcher".into())),
        Some(_) => ("Playing Minecraft".into(), Some("with Berger Launcher".into())),
    }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_owned() } else { format!("{}...", s.chars().take(max.saturating_sub(3)).collect::<String>()) }
}

enum Msg {
    Set { app_id: String, details: String, state: Option<String>, since: Option<u64> },
    Clear,
}

/// Sends updates to Discord from its own thread, so a slow or missing Discord can never hold up the launcher or the game.
#[derive(Default)]
pub struct Presence {
    tx: Mutex<Option<mpsc::Sender<Msg>>>,
    since: AtomicU64,
}

impl Presence {
    /// Marks the moment a game started, for the "elapsed" clock on the profile.
    pub fn begin(&self, now: u64) {
        self.since.store(now, Ordering::Relaxed);
    }

    pub fn since(&self) -> u64 {
        self.since.load(Ordering::Relaxed)
    }

    fn send(&self, m: Msg) {
        let mut g = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            // Nothing to clear if the thread was never started.
            if matches!(m, Msg::Clear) {
                return;
            }
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new().name("discord-presence".into()).spawn(move || worker(rx)).is_err() {
                return;
            }
            *g = Some(tx);
        }
        if g.as_ref().is_some_and(|t| t.send(m).is_err()) {
            *g = None;
        }
    }

    pub fn set(&self, app_id: &str, details: String, state: Option<String>, since: Option<u64>) {
        self.send(Msg::Set { app_id: app_id.to_owned(), details, state, since });
    }

    pub fn clear(&self) {
        self.send(Msg::Clear);
    }
}

fn worker(rx: mpsc::Receiver<Msg>) {
    let mut client: Option<(String, DiscordIpcClient)> = None;
    for m in rx {
        match m {
            Msg::Clear => {
                if let Some((_, mut c)) = client.take() {
                    let _ = c.clear_activity();
                    let _ = c.close();
                }
            }
            Msg::Set { app_id, details, state, since } => {
                if client.as_ref().is_some_and(|(id, _)| *id != app_id) {
                    if let Some((_, mut c)) = client.take() {
                        let _ = c.close();
                    }
                }
                if client.is_none() {
                    let mut c = DiscordIpcClient::new(&app_id);
                    // Discord is not running, or does not accept it. Try again at the next change.
                    if c.connect().is_err() {
                        continue;
                    }
                    client = Some((app_id, c));
                }
                let Some((_, c)) = client.as_mut() else { continue };
                let mut a = activity::Activity::new().details(details.as_str());
                if let Some(s) = state.as_deref() {
                    a = a.state(s);
                }
                if let Some(t) = since {
                    a = a.timestamps(activity::Timestamps::new().start(t as i64));
                }
                if c.set_activity(a).is_err() {
                    client = None;
                }
            }
        }
    }
    if let Some((_, mut c)) = client {
        let _ = c.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pack_name_is_only_shown_when_allowed() {
        assert_eq!(texts(false, None), ("In the launcher".to_string(), Some("Berger Launcher".to_string())));
        assert_eq!(texts(false, Some("Secret Base")).0, "Playing Minecraft");
        assert_eq!(texts(true, Some("Secret Base")).0, "Playing Secret Base");
        // A blank name falls back to the plain text, and a long one is cut to fit.
        assert_eq!(texts(true, Some("   ")).0, "Playing Minecraft");
        let long = texts(true, Some(&"x".repeat(200))).0;
        assert!(long.chars().count() <= 70 && long.ends_with("..."));
        // Every line stays inside what Discord accepts (2 to 128 characters).
        for t in [texts(false, None), texts(true, Some("A")), texts(false, Some("A"))] {
            assert!((2..=128).contains(&t.0.chars().count()));
            assert!(t.1.is_none_or(|s| (2..=128).contains(&s.chars().count())));
        }
    }

    #[test]
    fn a_missing_discord_never_blocks_or_panics() {
        let p = Presence::default();
        p.clear(); // nothing started yet, nothing to do
        p.begin(100);
        assert_eq!(p.since(), 100);
        let t = std::time::Instant::now();
        p.set("123456789012345678", "In the launcher".into(), Some("Berger Launcher".into()), Some(100));
        p.set("123456789012345678", "Playing Minecraft".into(), None, None);
        p.clear();
        assert!(t.elapsed() < std::time::Duration::from_secs(1), "calls return at once");
    }
}
