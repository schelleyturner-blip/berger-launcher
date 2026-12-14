//! Signing in and starting the game.
use crate::{auth, java, launch, Core, Error, Result};
use std::{path::Path, process::Stdio, sync::Arc, time::Instant};
use tokio::io::{AsyncBufReadExt, BufReader};

pub enum GameEvent {
    /// One line the game printed.
    Log(String),
    /// The game closed. `secs` is how long it ran.
    Exit { code: Option<i32>, secs: u64 },
}

pub type Events = Arc<dyn Fn(GameEvent) + Send + Sync>;

/// Run a pre-launch or post-exit command with the system shell.
async fn run_hook(text: &str, dir: &Path) -> Result<()> {
    if text.trim().is_empty() {
        return Ok(());
    }
    let (sh, flag) = if cfg!(windows) { ("cmd", "/C") } else { ("sh", "-c") };
    let mut cmd = std::process::Command::new(sh);
    cmd.arg(flag).arg(text).current_dir(dir);
    crate::hide_window(&mut cmd);
    let status = tokio::process::Command::from(cmd).status().await?;
    if status.success() { Ok(()) } else { Err(Error::Other(format!("Your command \"{text}\" failed, so the game was not started."))) }
}

impl Core {
    pub async fn sign_in_start(&self) -> Result<auth::DeviceCode> {
        auth::device_code(&self.http, self.settings.get().app_id()).await
    }

    /// Returns true once the person has approved the code and the account is saved.
    pub async fn sign_in_poll(&self, device_code: &str) -> Result<bool> {
        match auth::poll(&self.http, self.settings.get().app_id(), device_code).await? {
            auth::Poll::Pending => Ok(false),
            auth::Poll::Done(a) => {
                self.accounts.put(a)?;
                Ok(true)
            }
        }
    }

    /// A signed-in account with a token that works right now.
    pub async fn fresh_account(&self, id: Option<&str>) -> Result<auth::Account> {
        let acct = self.accounts.get(id)?;
        let fresh = match auth::refresh(&self.http, self.settings.get().app_id(), &acct).await {
            Ok(f) => f,
            Err(e) => {
                // Only Microsoft saying no counts. A dropped connection must not look like a lost sign-in.
                if e.to_string().starts_with("Please sign in again") {
                    self.accounts.mark_stale(&acct.id, true);
                }
                return Err(e);
            }
        };
        self.accounts.mark_stale(&acct.id, false);
        if fresh != acct {
            self.accounts.update(fresh.clone())?;
        }
        Ok(fresh)
    }

    /// Take the shared game settings before the game starts (`start`), or give back what changed after it closes.
    /// A problem here never stops the game. It only means this pack's settings were not shared this time.
    pub(crate) fn game_sync(&self, inst: &crate::instance::Instance, pack_dir: &Path, start: bool) {
        let s = self.settings.get();
        let sw = crate::gamesync::Switches { options: s.sync_options, servers: s.sync_servers, packs: s.sync_resourcepacks };
        if inst.no_game_sync || !sw.any() {
            return;
        }
        let shared = self.dirs.root.join("shared-game");
        let _ = if start { crate::gamesync::pull(&shared, pack_dir, sw) } else { crate::gamesync::push(&shared, pack_dir, sw) };
    }

    /// Ask every saved account for a working token, so one that Microsoft turned down is noticed before Play fails.
    pub async fn check_accounts(&self) {
        for a in self.accounts.list() {
            let _ = self.fresh_account(Some(&a.id)).await;
        }
    }

    pub fn running(&self) -> Vec<String> {
        self.running.lock().unwrap().keys().cloned().collect()
    }

    /// Ask a running game to stop. False if it was not running.
    pub fn kill(&self, id: &str) -> bool {
        self.running.lock().unwrap().remove(id).is_some_and(|tx| tx.send(()).is_ok())
    }

    /// Start the game for a pack. Returns once it is running; `events` hears about the rest.
    pub async fn launch(self: &Arc<Self>, id: &str, account: Option<&str>, events: Events) -> Result<()> {
        self.launch_into(id, account, events, None).await
    }

    /// Like `launch`, but opens a world or server as the game starts.
    pub async fn launch_into(self: &Arc<Self>, id: &str, account: Option<&str>, events: Events, target: Option<crate::quickplay::Target>) -> Result<()> {
        if self.running.lock().unwrap().contains_key(id) {
            return Err(Error::Other("This pack is already running.".into()));
        }
        let mut inst = self.instances.get(id)?;
        let version_id = inst.version_id.clone().filter(|_| inst.ready).ok_or_else(|| Error::Other("Download this pack's game files first.".into()))?;
        let settings = self.settings.get().resolve(&inst.overrides);
        let acct = self.fresh_account(account).await?;
        let player = launch::Player { name: acct.name.clone(), uuid: acct.id.clone(), token: acct.mc_token.clone() };
        let meta = launch::load_meta(&self.dirs, &version_id)?;

        let java = match settings.java_path.as_deref().filter(|p| !p.trim().is_empty()) {
            Some(p) => p.into(),
            None => {
                let component = meta.java_version.as_ref().map(|j| j.component.as_str()).unwrap_or("jre-legacy");
                match java::installed(&self.dirs, component) {
                    Some(j) => j,
                    None => java::ensure_runtime(&self.http, &self.dirs, component, settings.max_downloads as usize, &crate::download::quiet()).await?,
                }
            }
        };
        let pack_dir = self.instances.dir(id)?;
        // Off unless the person turned it on in Settings. A flagged jar otherwise only shows a notice.
        if settings.block_flagged {
            let flagged = self.flagged_jars(id).await?;
            if !flagged.is_empty() {
                return Err(Error::Other(format!(
                    "Jar Audit flagged {}: {}. Open Audit Mods to review or quarantine, or turn off launch blocking in Settings.",
                    if flagged.len() == 1 { "1 mod".to_string() } else { format!("{} mods", flagged.len()) },
                    flagged.join(", ")
                )));
            }
        }
        let mut cmd = launch::build(&self.dirs, &inst, &pack_dir, &meta, &settings, &player, &java)?;
        // Game arguments come last on the command line, so these go at the very end. Checked before the hook runs.
        if let Some(t) = &target {
            if meta.arguments.is_none() {
                return Err(Error::Other("This version cannot open a world or server on start-up.".into()));
            }
            cmd.args.extend(crate::quickplay::args(&pack_dir, &inst.mc_version, t)?);
        }
        self.game_sync(&inst, &pack_dir, true);
        run_hook(&settings.pre_launch, &pack_dir).await?;

        let mut c = std::process::Command::new(&cmd.program);
        c.args(&cmd.args).current_dir(&cmd.cwd).envs(cmd.env.iter().cloned()).stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        crate::hide_window(&mut c);
        let mut child = tokio::process::Command::from(c).spawn().map_err(|e| Error::Other(format!("Could not start Java ({}): {e}", cmd.program)))?;

        if let Some(t) = &target {
            crate::quickplay::remember(&self.dirs.root, id, t, auth::now());
        }
        inst.last_played = auth::now();
        self.instances.save(&inst)?;
        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel();
        self.running.lock().unwrap().insert(id.to_owned(), stop_tx);
        self.presence.begin(auth::now());
        self.presence_refresh();

        let (out, err) = (child.stdout.take(), child.stderr.take());
        let readers = [out.map(|o| tokio::spawn(pump(o, events.clone()))), err.map(|e| tokio::spawn(pump(e, events.clone())))];
        let core = self.clone();
        let (id, post_exit) = (id.to_owned(), settings.post_exit.clone());
        tokio::spawn(async move {
            let started = Instant::now();
            let code = tokio::select! {
                status = child.wait() => status.ok().and_then(|s| s.code()),
                _ = &mut stop_rx => { let _ = child.kill().await; None }
            };
            for r in readers.into_iter().flatten() {
                // A helper the game started can keep the pipe open, so do not wait forever.
                let _ = tokio::time::timeout(std::time::Duration::from_secs(2), r).await;
            }
            core.running.lock().unwrap().remove(&id);
            core.presence_refresh();
            let secs = started.elapsed().as_secs();
            if let Ok(mut i) = core.instances.get(&id) {
                i.playtime_secs += secs;
                let _ = core.instances.save(&i);
                crate::sessions::append(&core.dirs.root, crate::sessions::Session { pack: id.clone(), name: i.name.clone(), start: crate::auth::now().saturating_sub(secs), secs });
            }
            if let (Ok(i), Ok(dir)) = (core.instances.get(&id), core.instances.dir(&id)) {
                core.game_sync(&i, &dir, false);
            }
            let _ = run_hook(&post_exit, &core.instances.dir(&id).unwrap_or_default()).await;
            events(GameEvent::Exit { code, secs });
        });
        Ok(())
    }
}

async fn pump<R: tokio::io::AsyncRead + Unpin>(r: R, events: Events) {
    let mut lines = BufReader::new(r).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        events(GameEvent::Log(line));
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt, sync::Mutex};

    #[tokio::test(flavor = "multi_thread")]
    async fn launches_streams_output_and_counts_playtime() {
        let root = std::env::temp_dir().join(format!("berger-play-{}", auth::now()));
        let core = Arc::new(Core::at(root.clone()).unwrap());
        // A pretend Java that prints one line and exits with 7.
        let java = root.join("fake-java.sh");
        fs::write(&java, "#!/bin/sh\necho hello-from-game\nexit 7\n").unwrap();
        fs::set_permissions(&java, fs::Permissions::from_mode(0o755)).unwrap();
        let mut s = core.settings.get();
        s.java_path = Some(java.to_string_lossy().into());
        s.pre_launch = "true".into();
        core.settings.set(s).unwrap();
        let mut inst = core.instances.create("Test", "vanilla", "1.21.1").unwrap();
        inst.ready = true;
        inst.version_id = Some("1.21.1".into());
        core.instances.save(&inst).unwrap();
        fs::create_dir_all(core.dirs.version_json("1.21.1").parent().unwrap()).unwrap();
        fs::write(core.dirs.version_json("1.21.1"), r#"{"id":"1.21.1","mainClass":"Main","libraries":[],"assetIndex":{"id":"1","url":"u"}}"#).unwrap();
        core.accounts.put(auth::Account { id: "uuid".into(), name: "Tester".into(), ms_refresh: "r".into(), mc_token: "t".into(), mc_expires: auth::now() + 9999 }).unwrap();

        let log = Arc::new(Mutex::new(vec![]));
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = Mutex::new(Some(tx));
        let l = log.clone();
        core.launch(&inst.id, None, Arc::new(move |e| match e {
            GameEvent::Log(s) => l.lock().unwrap().push(s),
            GameEvent::Exit { code, .. } => { if let Some(t) = tx.lock().unwrap().take() { let _ = t.send(code); } }
        })).await.unwrap();
        assert_eq!(rx.await.unwrap(), Some(7));
        assert_eq!(log.lock().unwrap().as_slice(), ["hello-from-game"]);
        assert!(core.running().is_empty());
        assert!(core.instances.get(&inst.id).unwrap().last_played > 0);
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn a_failing_hook_stops_the_launch() {
        assert!(run_hook("false", Path::new("/")).await.is_err());
        assert!(run_hook("", Path::new("/")).await.is_ok());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn kill_stops_a_running_game() {
        let root = std::env::temp_dir().join(format!("berger-kill-{}", auth::now()));
        let core = Arc::new(Core::at(root.clone()).unwrap());
        let java = root.join("slow.sh");
        fs::write(&java, "#!/bin/sh\nsleep 30\n").unwrap();
        fs::set_permissions(&java, fs::Permissions::from_mode(0o755)).unwrap();
        let mut s = core.settings.get();
        s.java_path = Some(java.to_string_lossy().into());
        core.settings.set(s).unwrap();
        let mut inst = core.instances.create("K", "vanilla", "1.21.1").unwrap();
        inst.ready = true;
        inst.version_id = Some("1.21.1".into());
        core.instances.save(&inst).unwrap();
        fs::create_dir_all(core.dirs.version_json("1.21.1").parent().unwrap()).unwrap();
        fs::write(core.dirs.version_json("1.21.1"), r#"{"id":"1.21.1","mainClass":"Main","libraries":[]}"#).unwrap();
        core.accounts.put(auth::Account { id: "u".into(), name: "T".into(), ms_refresh: "r".into(), mc_token: "t".into(), mc_expires: auth::now() + 9999 }).unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = Mutex::new(Some(tx));
        core.launch(&inst.id, None, Arc::new(move |e| if let GameEvent::Exit { code, .. } = e { if let Some(t) = tx.lock().unwrap().take() { let _ = t.send(code); } })).await.unwrap();
        assert!(core.launch(&inst.id, None, Arc::new(|_| {})).await.is_err(), "second launch must be refused");
        assert!(core.kill(&inst.id));
        assert_eq!(tokio::time::timeout(std::time::Duration::from_secs(10), rx).await.unwrap().unwrap(), None);
        let _ = fs::remove_dir_all(root);
    }
}
