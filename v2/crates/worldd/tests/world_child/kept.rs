//! `KEEP_WORLDS=<folder>`: every world a test serves is kept there as its end leaves it, for what is asked of a world
//! after its test: whether the live release's engine starts on it (`edit_served/goes_back.rs`). A test ends its world with
//! SIGKILL and removes the folder at once, so nothing can be copied then: while the world runs, its files are linked into
//! the kept folder thirty times a second, and a linked file stays whole when the test removes its own. A world started
//! again goes on in the same files, so what it was started from is copied first. Linux, as the tests' full runs are;
//! without the variable nothing here runs. The kept folder and the tests' temporary folder are on one file system.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The folder each world is kept in, by its own.
static KEPT: Mutex<BTreeMap<PathBuf, PathBuf>> = Mutex::new(BTreeMap::new());
static COUNT: AtomicUsize = AtomicUsize::new(0);

/// The world's folder in `worldd serve --dir <folder> ...`, when worlds are kept.
fn served(command: &Command) -> Option<(PathBuf, PathBuf)> {
    let under = std::env::var_os("KEEP_WORLDS")?;
    let args: Vec<&OsStr> = command.get_args().take(3).collect();
    let [serve, flag, dir] = args[..] else {
        return None;
    };
    (serve == "serve" && flag == "--dir").then(|| (dir.into(), under.into()))
}

/// Before a world is started: what an earlier one left in the same folder is copied, as it goes on in those files.
pub fn before(command: &Command) {
    let Some((dir, _)) = served(command) else {
        return;
    };
    let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner()).remove(&dir);
    if let Some(kept) = kept {
        let _ = std::fs::remove_dir_all(&kept);
        let _ = Command::new("cp").arg("-R").arg(&dir).arg(&kept).status();
    }
}

/// The world `command` started runs as `pid`: its files are kept until it ends.
pub fn while_it_runs(command: &Command, pid: u32) {
    let Some((dir, under)) = served(command) else {
        return;
    };
    let test = std::thread::current();
    let test = test.name().unwrap_or("another-thread").replace("::", ".");
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let to = under.join(format!("{}.{test}.{count:04}", env!("CARGO_CRATE_NAME")));
    KEPT.lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(dir.clone(), to.clone());
    std::thread::spawn(move || {
        while runs(pid) && is_kept(&dir, &to) {
            let mut seen = BTreeSet::new();
            link(&dir, &to, &mut seen);
            // What the world removed goes, unless it is the test that removes the folder.
            if runs(pid) && is_kept(&dir, &to) {
                clear(&to, &seen);
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
    });
}

/// Whether `to` is where the world in `dir` is still kept: no newer world runs in it.
fn is_kept(dir: &Path, to: &Path) -> bool {
    let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.get(dir).is_some_and(|k| k == to)
}

fn runs(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let state = stat.rsplit_once(") ").and_then(|(_, s)| s.chars().next());
    state.is_some_and(|s| s != 'Z' && s != 'X')
}

/// Every file under `from` linked under `to`, and named in `seen`.
fn link(from: &Path, to: &Path, seen: &mut BTreeSet<PathBuf>) {
    let _ = std::fs::create_dir_all(to);
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (a, b) = (entry.path(), to.join(entry.file_name()));
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        seen.insert(b.clone());
        if kind.is_dir() {
            link(&a, &b, seen);
        } else if kind.is_file() {
            let node = |p: &Path| std::fs::metadata(p).map(|m| m.ino()).ok();
            if node(&a) != node(&b) {
                let _ = std::fs::remove_file(&b);
                let _ = std::fs::hard_link(&a, &b);
            }
        }
    }
}

/// What is under `at` and not in `seen` is removed.
fn clear(at: &Path, seen: &BTreeSet<PathBuf>) {
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let path = entry.path();
        let folder = entry.file_type().is_ok_and(|t| t.is_dir());
        match (seen.contains(&path), folder) {
            (true, true) => clear(&path, seen),
            (true, false) => {}
            (false, true) => drop(std::fs::remove_dir_all(&path)),
            (false, false) => drop(std::fs::remove_file(&path)),
        }
    }
}
