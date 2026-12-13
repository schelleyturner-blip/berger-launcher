//! Moving Berger's data folder (packs, game files, worlds, settings, accounts) to another place, for example
//! a bigger drive. Everything is copied, every copied file is checked against the original, and only then does
//! Berger switch over. The old folder is left alone until the person says to delete it.
//!
//! Where the data lives is remembered in a small pointer file in the default folder, because the pointer has to
//! stay put when the data moves.

use crate::{upgrade::fsx, Core, Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex,
    },
};

pub const POINTER: &str = "data-location.json";
const WORKERS: usize = 4;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Pointer {
    path: Option<String>,
    /// The folder the data was in before the last move. Offered for deletion once, then forgotten.
    #[serde(default)]
    previous: Option<String>,
}

fn read_pointer(base: &Path) -> Pointer {
    fs::read(base.join(POINTER)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The folder Berger uses: the one in the pointer file if it is there, else `base` itself.
pub fn location(base: &Path) -> PathBuf {
    read_pointer(base).path.map(PathBuf::from).filter(|p| p.is_absolute() && p.is_dir()).unwrap_or_else(|| base.to_path_buf())
}

/// The folder recorded as the one before the last move, if it is still there.
pub fn previous(base: &Path) -> Option<PathBuf> {
    read_pointer(base).previous.map(PathBuf::from).filter(|p| p.is_dir())
}

fn write_pointer(base: &Path, dest: &Path, old: &Path) -> Result<()> {
    fs::create_dir_all(base)?;
    let part = base.join(format!("{POINTER}.part"));
    if dest == base {
        // Back in the default folder: no pointer is needed, only the note about the old one.
        fs::write(&part, serde_json::to_vec_pretty(&Pointer { path: None, previous: Some(old.to_string_lossy().into_owned()) })?)?;
    } else {
        fs::write(&part, serde_json::to_vec_pretty(&Pointer { path: Some(dest.to_string_lossy().into_owned()), previous: Some(old.to_string_lossy().into_owned()) })?)?;
    }
    fsx::place(&part, &base.join(POINTER))
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Preview {
    pub from: String,
    pub to: String,
    pub files: u64,
    pub bytes: u64,
    pub free: Option<u64>,
    pub ok: bool,
    pub problems: Vec<String>,
    /// A better folder when the one chosen is the top of a drive.
    pub suggested: Option<String>,
}

fn is_inside(inner: &Path, outer: &Path) -> bool {
    inner.starts_with(outer)
}

/// Whether `dest` holds nothing. The pointer file does not count.
fn is_empty_dir(dest: &Path) -> bool {
    fs::read_dir(dest).map(|d| d.flatten().all(|e| e.file_name() == POINTER)).unwrap_or(true)
}

/// Everything that moves: all files except the temp folder, as (relative path, size).
fn payload(root: &Path) -> Vec<(PathBuf, u64)> {
    fsx::files(root).into_iter().filter(|(rel, _)| !rel.starts_with("berger-tmp")).collect()
}

/// Checks a move without writing anything. `base` is the default folder, where the pointer lives.
pub fn preview_at(core: &Core, _base: &Path, dest: &Path) -> Preview {
    let from = core.root().to_path_buf();
    let all = payload(&from);
    let bytes: u64 = all.iter().map(|(_, s)| s).sum();
    let free = crate::upgrade::run::free_bytes(dest);
    let mut problems = vec![];
    let mut suggested = None;
    if !dest.is_absolute() {
        problems.push("Type or choose the whole folder path, such as D:\\Games\\Berger Launcher.".into());
    } else if dest.parent().is_none() {
        problems.push("That is the top of a drive. Berger needs its own folder inside it.".into());
        suggested = Some(dest.join("Berger Launcher").to_string_lossy().into_owned());
    } else if dest == from {
        problems.push("Berger already keeps its data there.".into());
    } else if is_inside(dest, &from) || is_inside(&from, dest) {
        problems.push("The new folder and the current one cannot be inside each other.".into());
    } else if dest.is_file() {
        problems.push("That path is a file, not a folder.".into());
    } else if dest.is_dir() && !is_empty_dir(dest) {
        problems.push("That folder is not empty. Pick a new or empty folder so nothing gets mixed together.".into());
    }
    if !core.running.lock().unwrap().is_empty() {
        problems.push("Close the game first.".into());
    }
    if problems.is_empty() {
        if let Some(f) = free {
            let need = bytes + bytes / 20 + 100_000_000;
            if f < need {
                problems.push(format!("Not enough room there. The move needs about {:.1} GB and the drive has {:.1} GB free.", need as f64 / 1e9, f as f64 / 1e9));
            }
        }
    }
    Preview { from: from.to_string_lossy().into_owned(), to: dest.to_string_lossy().into_owned(), files: all.len() as u64, bytes, free, ok: problems.is_empty(), problems, suggested }
}

pub fn preview(core: &Core, dest: &Path) -> Preview {
    preview_at(core, &crate::default_data_dir(), dest)
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    /// "copy", "check" or "finish"
    pub stage: String,
    pub done: u64,
    pub total: u64,
    pub message: String,
}

pub type Notify = Arc<dyn Fn(Progress) + Send + Sync>;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Moved {
    pub from: String,
    pub to: String,
    pub files: u64,
    pub bytes: u64,
    pub restart_required: bool,
}

fn active() -> &'static Mutex<Option<Arc<AtomicBool>>> {
    static A: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
    &A
}

/// True while the data folder is being moved.
pub fn busy() -> bool {
    active().lock().unwrap().is_some()
}

pub fn cancel() -> bool {
    active().lock().unwrap().as_ref().map(|f| f.store(true, Ordering::SeqCst)).is_some()
}

/// True when both files hold the same bytes.
pub fn same_file(a: &Path, b: &Path) -> bool {
    matches!((fsx::sha512_file(a), fsx::sha512_file(b)), (Ok(x), Ok(y)) if x == y)
}

/// Copy everything to `dest`, check it, then point Berger at it. The running app keeps using the old folder
/// until it restarts, so the person is asked to restart straight away.
pub fn run_at(core: &Core, base: &Path, dest: &Path, notify: Notify) -> Result<Moved> {
    let p = preview_at(core, base, dest);
    if !p.ok {
        return Err(Error::Other(p.problems.join(" ")));
    }
    let cancel_flag = {
        let mut a = active().lock().unwrap();
        if a.is_some() {
            return Err(Error::Other("A move is already running.".into()));
        }
        let f = Arc::new(AtomicBool::new(false));
        *a = Some(f.clone());
        f
    };
    let from = core.root().to_path_buf();
    let existed = dest.exists();
    let out = copy_and_check(&from, dest, &cancel_flag, &notify);
    *active().lock().unwrap() = None;
    match out {
        Ok((files, bytes)) => {
            notify(Progress { stage: "finish".into(), done: bytes, total: bytes, message: "Switching to the new folder".into() });
            if let Err(e) = write_pointer(base, dest, &from) {
                clean(dest, existed);
                return Err(e);
            }
            let _ = fs::remove_dir_all(dest.join(".move-tmp"));
            Ok(Moved { from: from.to_string_lossy().into_owned(), to: dest.to_string_lossy().into_owned(), files, bytes, restart_required: true })
        }
        Err(e) => {
            clean(dest, existed);
            Err(e)
        }
    }
}

pub fn run(core: &Core, dest: &Path, notify: Notify) -> Result<Moved> {
    run_at(core, &crate::default_data_dir(), dest, notify)
}

/// Remove what a failed or cancelled move wrote. The folder was empty or missing before, so all of it is ours.
fn clean(dest: &Path, existed: bool) {
    if !existed {
        let _ = fs::remove_dir_all(dest);
        return;
    }
    for e in fs::read_dir(dest).into_iter().flatten().flatten() {
        let p = e.path();
        if e.file_name() == POINTER {
            continue;
        }
        let _ = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
    }
}

fn copy_and_check(from: &Path, dest: &Path, cancel: &AtomicBool, notify: &Notify) -> Result<(u64, u64)> {
    fs::create_dir_all(dest)?;
    // Fail now, not after an hour of copying.
    let probe = dest.join(".berger-write-test");
    fs::write(&probe, b"x").map_err(|_| Error::Other("Berger cannot write to that folder.".into()))?;
    let _ = fs::remove_file(&probe);
    let tmp = dest.join(".move-tmp");
    fs::create_dir_all(&tmp)?;

    let list = payload(from);
    let total: u64 = list.iter().map(|(_, s)| s).sum();
    let done = AtomicU64::new(0);
    let next = AtomicUsize::new(0);
    let failure: Mutex<Option<String>> = Mutex::new(None);
    let fail = |m: String| {
        let mut f = failure.lock().unwrap();
        f.get_or_insert(m);
    };

    std::thread::scope(|s| {
        for _ in 0..WORKERS {
            s.spawn(|| loop {
                if cancel.load(Ordering::SeqCst) || failure.lock().unwrap().is_some() {
                    return;
                }
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some((rel, size)) = list.get(i) else { return };
                let (src, dst) = (from.join(rel), dest.join(rel));
                if let Err(e) = fsx::copy_file(&src, &dst, &tmp) {
                    fail(format!("Could not copy {}: {e}", rel.display()));
                    return;
                }
                if !same_file(&src, &dst) {
                    // A file that already existed with the same size is not trusted either; put it right once.
                    let _ = fs::remove_file(&dst);
                    if fsx::copy_file(&src, &dst, &tmp).is_err() || !same_file(&src, &dst) {
                        fail(format!("{} did not copy correctly. Nothing was changed.", rel.display()));
                        return;
                    }
                }
                let d = done.fetch_add(*size, Ordering::SeqCst) + size;
                notify(Progress { stage: "copy".into(), done: d, total, message: rel.to_string_lossy().into_owned() });
            });
        }
    });
    if cancel.load(Ordering::SeqCst) {
        return Err(Error::Other("Cancelled.".into()));
    }
    if let Some(m) = failure.lock().unwrap().take() {
        return Err(Error::Other(m));
    }
    // Empty folders too: some mods and worlds expect them.
    fn mirror_dirs(dir: &Path, root: &Path, dest: &Path) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()) && !(dir == root && e.file_name() == "berger-tmp") {
                let _ = fs::create_dir_all(dest.join(e.path().strip_prefix(root).unwrap_or(&e.path())));
                mirror_dirs(&e.path(), root, dest);
            }
        }
    }
    mirror_dirs(from, from, dest);
    // One last look: every file is there with the right size.
    for (rel, size) in &list {
        if fs::metadata(dest.join(rel)).map(|m| m.len()).ok() != Some(*size) {
            return Err(Error::Other(format!("{} is missing from the new folder. Nothing was changed.", rel.display())));
        }
    }
    notify(Progress { stage: "check".into(), done: total, total, message: "Every file was checked".into() });
    Ok((list.len() as u64, total))
}

/// The old folder left behind by the last move, and how much it holds.
pub fn old_folder() -> Option<(String, u64)> {
    let old = previous(&crate::default_data_dir())?;
    let bytes = fsx::files(&old).iter().filter(|(r, _)| r != Path::new(POINTER)).map(|(_, s)| s).sum();
    Some((old.to_string_lossy().into_owned(), bytes))
}

/// Delete the folder the data was in before the last move. Only that exact folder, and only when Berger is
/// running from somewhere else.
pub fn delete_previous_at(core: &Core, base: &Path) -> Result<u64> {
    let Some(old) = previous(base) else { return Err(Error::Other("There is no old folder to delete.".into())) };
    let now = core.root();
    if old == now || is_inside(now, &old) || is_inside(&old, now) {
        return Err(Error::Other("Berger is still using that folder. Restart Berger first.".into()));
    }
    if !core.running.lock().unwrap().is_empty() {
        return Err(Error::Other("Close the game first.".into()));
    }
    let freed: u64 = fsx::files(&old).iter().map(|(_, s)| s).sum();
    for e in fs::read_dir(&old)?.flatten() {
        // The pointer file lives in the default folder and must stay.
        if e.file_name() == POINTER {
            continue;
        }
        let p = e.path();
        if p.is_dir() { fs::remove_dir_all(&p)? } else { fs::remove_file(&p)? }
    }
    if old != base {
        let _ = fs::remove_dir(&old);
    }
    let mut ptr = read_pointer(base);
    ptr.previous = None;
    fs::write(base.join(POINTER), serde_json::to_vec_pretty(&ptr)?)?;
    Ok(freed)
}

pub fn delete_previous(core: &Core) -> Result<u64> {
    delete_previous_at(core, &crate::default_data_dir())
}

// ---- First run and missing drives ----

/// Written once the person has seen the "where should Berger keep your games" question, so it is asked only once.
pub const SETUP_MARK: &str = "storage-setup-done";

/// One drive the person could keep Berger's data on.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Drive {
    pub name: String,
    pub mount: String,
    pub free: u64,
    pub total: u64,
    pub removable: bool,
    /// The folder Berger would use there.
    pub suggested: String,
}

/// The drives worth offering: big enough to matter, and not the system's own odd mounts.
pub fn drives() -> Vec<Drive> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut out: Vec<Drive> = vec![];
    for d in disks.list() {
        let mount = d.mount_point().to_path_buf();
        let m = mount.to_string_lossy().into_owned();
        let skip = !cfg!(windows) && (m == "/" || ["/boot", "/snap", "/run", "/sys", "/proc", "/dev", "/var", "/usr", "/etc", "/tmp"].iter().any(|p| m.starts_with(p)));
        if skip || d.total_space() < 8_000_000_000 || out.iter().any(|o| o.mount == m) {
            continue;
        }
        out.push(Drive {
            name: d.name().to_string_lossy().into_owned(),
            suggested: mount.join("Berger Launcher").to_string_lossy().into_owned(),
            mount: m,
            free: d.available_space(),
            total: d.total_space(),
            removable: d.is_removable(),
        });
    }
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out
}

/// Where things stand at start: is this the very first run, and is the folder the pointer names missing (an unplugged drive).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Setup {
    pub needed: bool,
    pub missing: Option<String>,
    pub default_dir: String,
}

fn has_data(base: &Path) -> bool {
    base.join("settings.json").exists() || fs::read_dir(base.join("profiles")).map(|d| d.flatten().next().is_some()).unwrap_or(false) || base.join("accounts.json").exists()
}

pub fn setup_at(base: &Path) -> Setup {
    let ptr = read_pointer(base);
    let missing = ptr.path.filter(|p| !Path::new(p).is_dir());
    let mut needed = !base.join(SETUP_MARK).exists() && !base.join(POINTER).exists() && !has_data(base);
    // Someone who already had Berger is never asked. Remember that, so a later empty folder does not ask either.
    if !needed && !base.join(SETUP_MARK).exists() {
        let _ = fs::create_dir_all(base).and_then(|_| fs::write(base.join(SETUP_MARK), b"1"));
    }
    if missing.is_some() {
        needed = false;
    }
    Setup { needed, missing, default_dir: base.to_string_lossy().into_owned() }
}

/// First run: use `dest` for everything from now on (or the default place if `dest` is None). The data folder is
/// brand new, so nothing is copied. Berger has to restart to start using it.
pub fn choose_at(base: &Path, dest: Option<&Path>) -> Result<()> {
    fs::create_dir_all(base)?;
    if let Some(dest) = dest {
        if !dest.is_absolute() || dest.parent().is_none() {
            return Err(Error::Other("Pick a folder, not just a drive. Berger makes its own folder inside the drive.".into()));
        }
        if dest.is_file() {
            return Err(Error::Other("That path is a file, not a folder.".into()));
        }
        if dest != base && !is_empty_dir(dest) {
            return Err(Error::Other("That folder is not empty. Pick a new or empty folder so nothing gets mixed together.".into()));
        }
        fs::create_dir_all(dest).map_err(|e| Error::Other(format!("Berger could not make that folder: {e}")))?;
        let probe = dest.join(".berger-write-test");
        fs::write(&probe, b"ok").map_err(|e| Error::Other(format!("Berger cannot write there: {e}")))?;
        let _ = fs::remove_file(&probe);
        if let Some(free) = crate::upgrade::run::free_bytes(dest) {
            if free < 2_000_000_000 {
                return Err(Error::Other(format!("Only {:.1} GB is free there. Berger needs at least 2 GB to start, and games need much more.", free as f64 / 1e9)));
            }
        }
        if dest != base {
            let part = base.join(format!("{POINTER}.part"));
            fs::write(&part, serde_json::to_vec_pretty(&Pointer { path: Some(dest.to_string_lossy().into_owned()), previous: None })?)?;
            fsx::place(&part, &base.join(POINTER))?;
        }
    }
    fs::write(base.join(SETUP_MARK), b"1")?;
    Ok(())
}

/// The drive with the data is gone and the person chose to start over in the default place. The data on that
/// drive is not touched, and comes back if they move to it again later.
pub fn forget_at(base: &Path) -> Result<()> {
    let part = base.join(format!("{POINTER}.part"));
    fs::write(&part, serde_json::to_vec_pretty(&Pointer { path: None, previous: None })?)?;
    fsx::place(&part, &base.join(POINTER))?;
    fs::write(base.join(SETUP_MARK), b"1")?;
    Ok(())
}

pub fn setup() -> Setup {
    setup_at(&crate::default_data_dir())
}
pub fn choose(dest: Option<&Path>) -> Result<()> {
    choose_at(&crate::default_data_dir(), dest)
}
pub fn forget() -> Result<()> {
    forget_at(&crate::default_data_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Moves share one "is a move running" slot, as they do in the app, so the tests that run one take turns.
    static TURN: Mutex<()> = Mutex::new(());

    fn tmp(tag: &str) -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("berger-dm-{tag}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    /// A data folder with packs, game files and a file inside the temp folder that must not move.
    fn data(tag: &str) -> (Core, PathBuf) {
        let root = tmp(tag).join("data");
        let core = Core::at(root.clone()).unwrap();
        for (p, b) in [("profiles/a/mods/x.jar", vec![1u8; 3000]), ("profiles/a/saves/W/level.dat", vec![2u8; 500]), ("meta/versions/1/1.jar", vec![3u8; 9000]), ("settings.json", b"{}".to_vec())] {
            let f = root.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, b).unwrap();
        }
        fs::create_dir_all(root.join("profiles/a/empty-folder")).unwrap();
        fs::write(root.join("berger-tmp/leftover.part"), b"x").unwrap_or(());
        (core, root)
    }

    fn tree(root: &Path) -> Vec<(String, Vec<u8>)> {
        fsx::files(root).into_iter().filter(|(r, _)| !r.starts_with("berger-tmp")).map(|(r, _)| (r.to_string_lossy().replace('\\', "/"), fs::read(root.join(&r)).unwrap())).collect()
    }

    #[test]
    fn a_move_copies_and_checks_everything_then_switches_and_leaves_the_old_folder() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (core, root) = data("ok");
        let base = tmp("base");
        let dest = tmp("dest").join("Berger");
        let events = Arc::new(Mutex::new(vec![]));
        let ev = events.clone();
        let moved = run_at(&core, &base, &dest, Arc::new(move |p| ev.lock().unwrap().push(p))).unwrap();

        assert_eq!((moved.files, moved.restart_required), (4, true));
        assert_eq!(tree(&dest).iter().filter(|(n, _)| !n.starts_with(".move-tmp")).cloned().collect::<Vec<_>>(), tree(&root), "every file, byte for byte");
        assert!(dest.join("profiles/a/empty-folder").is_dir(), "empty folders come too");
        assert!(!dest.join("berger-tmp").exists() && !dest.join(".move-tmp").exists(), "no temp clutter");
        assert!(root.join("profiles/a/mods/x.jar").is_file(), "the old folder is untouched");
        assert_eq!(location(&base), dest, "next start uses the new folder");
        assert_eq!(previous(&base), Some(root.clone()));
        let seen = events.lock().unwrap();
        let mut stages: Vec<&str> = seen.iter().map(|p| p.stage.as_str()).collect();
        stages.dedup();
        assert_eq!(stages, ["copy", "check", "finish"], "progress ran from copy to check to the switch");
        let last = seen.iter().filter(|p| p.stage == "copy").map(|p| p.done).max().unwrap();
        assert_eq!(last, moved.bytes);
    }

    #[test]
    fn a_cancelled_move_removes_what_it_wrote_and_changes_nothing() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (core, _root) = data("cancel");
        let base = tmp("base");
        let dest = tmp("dest").join("Berger");
        let n: Notify = Arc::new(|p| {
            if p.stage == "copy" {
                assert!(cancel());
            }
        });
        let e = run_at(&core, &base, &dest, n).unwrap_err().to_string();
        assert_eq!(e, "Cancelled.");
        assert!(!dest.exists(), "the new folder is gone");
        assert!(!base.join(POINTER).exists(), "nothing points at it");
        assert_eq!(location(&base), base);
        // And the next move is not blocked by the cancelled one.
        assert!(active().lock().unwrap().is_none());
    }

    #[test]
    fn an_existing_empty_folder_is_used_and_emptied_again_if_the_move_fails() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (core, _root) = data("empty");
        let base = tmp("base");
        let dest = tmp("dest-existing");
        let n: Notify = Arc::new(|p| {
            if p.stage == "copy" {
                cancel();
            }
        });
        run_at(&core, &base, &dest, n).unwrap_err();
        assert!(dest.is_dir() && fs::read_dir(&dest).unwrap().next().is_none(), "the folder the person made is still there, and empty");
    }

    #[test]
    fn bad_destinations_are_explained_before_anything_is_copied() {
        let (core, root) = data("bad");
        let base = tmp("base");
        let why = |d: &Path| preview_at(&core, &base, d);
        assert!(why(Path::new("relative/dir")).problems[0].contains("whole folder path"));
        // A bare "/" is the top of a drive on Linux and Mac, but on Windows it has no drive letter, so use a real drive root there.
        let (top_path, want) = if cfg!(windows) { ("C:\\", "C:\\Berger Launcher") } else { ("/", "/Berger Launcher") };
        let top = why(Path::new(top_path));
        assert!(!top.ok && top.suggested.as_deref() == Some(want), "{top:?}");
        assert!(why(&root).problems[0].contains("already keeps"));
        assert!(why(&root.join("profiles/new")).problems[0].contains("inside each other"));
        assert!(why(root.parent().unwrap()).problems[0].contains("inside each other"));
        let full = tmp("full");
        fs::write(full.join("keep.txt"), b"x").unwrap();
        assert!(why(&full).problems[0].contains("not empty"));
        let file = full.join("keep.txt");
        assert!(why(&file).problems[0].contains("is a file"));
        // Nothing was created by any of that.
        assert!(!root.parent().unwrap().join("profiles").exists());
        // A game running blocks it.
        let (tx, _rx) = tokio::sync::oneshot::channel();
        core.running.lock().unwrap().insert("a".into(), tx);
        let p = why(&tmp("ok-dest").join("x"));
        assert!(!p.ok && p.problems.iter().any(|m| m.contains("Close the game")), "{p:?}");
        assert_eq!(p.files, 4);
    }

    #[test]
    fn the_pointer_is_read_safely() {
        let base = tmp("ptr");
        assert_eq!(location(&base), base, "no file: the default");
        fs::write(base.join(POINTER), "not json").unwrap();
        assert_eq!(location(&base), base);
        fs::write(base.join(POINTER), r#"{"path":"relative/x"}"#).unwrap();
        assert_eq!(location(&base), base, "a relative path is never followed");
        fs::write(base.join(POINTER), r#"{"path":"/this/folder/does/not/exist"}"#).unwrap();
        assert_eq!(location(&base), base, "a folder that is gone falls back to the default, not to nothing");
        let real = tmp("real");
        fs::write(base.join(POINTER), serde_json::to_vec(&Pointer { path: Some(real.to_string_lossy().into()), previous: None }).unwrap()).unwrap();
        assert_eq!(location(&base), real);
    }

    #[test]
    fn only_the_recorded_old_folder_can_be_deleted_and_only_once_berger_has_left_it() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (core, root) = data("del");
        let base = tmp("base");
        assert!(delete_previous_at(&core, &base).unwrap_err().to_string().contains("no old folder"));
        let dest = tmp("dest").join("Berger");
        run_at(&core, &base, &dest, Arc::new(|_| {})).unwrap();
        // Still running from the old folder: refused.
        assert!(delete_previous_at(&core, &base).unwrap_err().to_string().contains("still using"));
        assert!(root.join("settings.json").exists());
        // After a restart Berger runs from the new one.
        let restarted = Core::at(dest.clone()).unwrap();
        let freed = delete_previous_at(&restarted, &base).unwrap();
        assert_eq!(freed, 3000 + 500 + 9000 + 2);
        assert!(!root.exists() || fs::read_dir(&root).unwrap().next().is_none(), "the old data is gone");
        assert!(dest.join("profiles/a/mods/x.jar").is_file(), "the new data is not");
        assert!(previous(&base).is_none());
        assert!(delete_previous_at(&restarted, &base).is_err(), "and it cannot be done twice");
        assert!(base.join(POINTER).is_file(), "the pointer stays");
    }

    #[test]
    fn two_files_are_the_same_only_if_every_byte_is() {
        let d = tmp("same");
        fs::write(d.join("a"), b"hello").unwrap();
        fs::write(d.join("b"), b"hellp").unwrap();
        fs::write(d.join("c"), b"hello").unwrap();
        assert!(same_file(&d.join("a"), &d.join("c")));
        assert!(!same_file(&d.join("a"), &d.join("b")), "same size, different content");
        assert!(!same_file(&d.join("a"), &d.join("missing")));
    }

    #[test]
    fn first_run_is_asked_once_and_never_of_someone_who_already_has_data() {
        let base = tmp("setup").join("default");
        fs::create_dir_all(&base).unwrap();
        let s = setup_at(&base);
        assert!(s.needed && s.missing.is_none());
        // Asking does not use up the question. Answering does.
        assert!(setup_at(&base).needed);
        choose_at(&base, None).unwrap();
        assert!(!setup_at(&base).needed);

        // Someone with packs or settings already is never asked, and that is remembered.
        let old = tmp("setup-old").join("default");
        fs::create_dir_all(old.join("profiles/a")).unwrap();
        assert!(!setup_at(&old).needed);
        assert!(old.join(SETUP_MARK).exists());
    }

    #[test]
    fn choosing_a_drive_points_berger_at_it_and_refuses_bad_places() {
        let root = tmp("choose");
        let base = root.join("default");
        let dest = root.join("big").join("Berger Launcher");
        choose_at(&base, Some(&dest)).unwrap();
        assert_eq!(location(&base), dest);
        assert!(dest.is_dir() && !setup_at(&base).needed);

        // Not a whole-drive root, not a file, not a folder with things in it.
        let other = tmp("choose2").join("default");
        assert!(choose_at(&other, Some(Path::new("/"))).is_err());
        let full = root.join("full");
        fs::create_dir_all(&full).unwrap();
        fs::write(full.join("x.txt"), b"x").unwrap();
        assert!(choose_at(&other, Some(&full)).is_err());
        assert!(choose_at(&other, Some(Path::new("relative/path"))).is_err());
        assert!(!other.join(POINTER).exists(), "a refused choice changes nothing");
    }

    #[test]
    fn an_unplugged_drive_is_reported_not_silently_replaced() {
        let root = tmp("gone");
        let base = root.join("default");
        let dest = root.join("usb").join("Berger Launcher");
        choose_at(&base, Some(&dest)).unwrap();
        fs::remove_dir_all(root.join("usb")).unwrap();
        let s = setup_at(&base);
        assert_eq!(s.missing.as_deref(), Some(dest.to_string_lossy().as_ref()));
        assert!(!s.needed);
        // The drive comes back: all is well again.
        fs::create_dir_all(&dest).unwrap();
        assert!(setup_at(&base).missing.is_none());
        // Or they start over in the default place: the pointer is cleared, the other drive is not touched.
        fs::remove_dir_all(&dest).unwrap();
        forget_at(&base).unwrap();
        assert!(setup_at(&base).missing.is_none());
        assert_eq!(location(&base), base);
    }

    #[test]
    fn the_drive_list_has_only_sensible_entries() {
        for d in drives() {
            assert!(d.total >= 8_000_000_000 && d.suggested.ends_with("Berger Launcher"));
        }
    }

    #[test]
    fn starting_berger_in_an_empty_folder_does_not_use_up_the_first_run_question() {
        let base = tmp("fresh-core").join("default");
        let _core = Core::at(base.clone()).unwrap();
        assert!(setup_at(&base).needed, "files {:?}", fs::read_dir(&base).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
    }
}
