//! What a creator's edit just changed, before the part that will hold it: one small file beside the pointer, `now`, for
//! the open page of the creator who made the edit (gatewayd tells that page alone that there is one).
//!
//! It is no second description of the world. Its rows are the delta the open cut would publish by rows were it cut at
//! once ([`super::PublicWriter::public_rows`], `PublicPlayer::row_delta`), of the nodes the edit changed and no other, so
//! it says nothing the part will not say within the same half second. It is not history: no part, pointer, baseline,
//! recovery object or backup names it, one name holds the newest, and it is taken away [`KEPT_FOR`] after it was written.
//!
//! It is written on a thread of its own, unsynced, and never waited for: a disk that stalls holds up neither the parts
//! nor the world, a newer one takes the place of one still waiting, and one that cannot be written is left out. The page
//! then waits for the part, as every other page does.
//!
//! `{1: 1, 2: the generation (its baseline's hash), 3: the number of the part that will hold it, 4: the delta}`; the
//! delta's version (its key 1) is past every entry of the edits it holds. A newer one holds all the open cut's edits, so
//! it takes the whole place of the one before: what it no longer names is as the last part left it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use replica::encode::Value;

/// Its name in the stream's directory.
pub(super) const NAME: &str = "now";
/// The most bytes it holds: about 256 things of up to 1 KB each. Past this it is a ground's tiles, or many houses with
/// their rooms in one edit (`replica::edit::OPS_WITH_PARTS_MOST`), which the page takes from the part.
pub(super) const MOST: usize = 256 * 1024;
/// How long it stays: twice a part's time, by when the part that holds it is out.
pub(super) const KEPT_FOR: Duration = Duration::from_secs(1);

enum Step {
    Write(Vec<u8>),
    Remove,
}

#[derive(Default)]
struct Slot {
    /// What the thread does next: the newest alone.
    next: Option<Step>,
    busy: bool,
    stop: bool,
}

pub(super) struct Early {
    path: PathBuf,
    shared: Arc<(Mutex<Slot>, Condvar)>,
    thread: Option<JoinHandle<()>>,
    /// When the newest was handed over, until it is taken away.
    since: Option<Instant>,
}

fn held(m: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Early {
    /// For the stream in `dir`. One a killed world left there is taken away.
    pub(super) fn new(dir: &Path) -> Early {
        let path = dir.join(NAME);
        let _ = std::fs::remove_file(&path);
        Early {
            path,
            shared: Arc::default(),
            thread: None,
            since: None,
        }
    }

    #[allow(clippy::disallowed_methods)] // How long the file lies there is real time, off the world's clock.
    pub(super) fn write(&mut self, bytes: Vec<u8>) {
        self.since = Some(Instant::now());
        self.hand(Step::Write(bytes));
    }

    /// Takes it away once it is [`KEPT_FOR`] old; asked at each turn of the stream's thread.
    #[allow(clippy::disallowed_methods)] // Real time, as in `write`.
    pub(super) fn let_go(&mut self) {
        if self.since.is_some_and(|at| at.elapsed() >= KEPT_FOR) {
            self.since = None;
            self.hand(Step::Remove);
        }
    }

    fn hand(&mut self, step: Step) {
        if self.thread.is_none() {
            let (shared, path) = (Arc::clone(&self.shared), self.path.clone());
            // No thread to be had: it is left out, and asked for again at the next.
            self.thread = std::thread::Builder::new()
                .name("stream-now".into())
                .spawn(move || run(&shared, &path))
                .ok();
            if self.thread.is_none() {
                return;
            }
        }
        let (slot, wake) = &*self.shared;
        held(slot).next = Some(step);
        wake.notify_all();
    }

    /// As if it had been written [`KEPT_FOR`] ago.
    #[cfg(test)]
    pub(super) fn age(&mut self) {
        self.since = self.since.and_then(|at| at.checked_sub(KEPT_FOR));
    }

    /// Waits until what was handed over is done.
    #[cfg(test)]
    pub(super) fn settle(&self) {
        let (slot, wake) = &*self.shared;
        let mut s = held(slot);
        while s.next.is_some() || s.busy {
            s = wake.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl Drop for Early {
    fn drop(&mut self) {
        let (slot, wake) = &*self.shared;
        held(slot).stop = true;
        wake.notify_all();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        let _ = std::fs::remove_file(&self.path);
    }
}

fn run(shared: &(Mutex<Slot>, Condvar), path: &Path) {
    let (slot, wake) = shared;
    let tmp = path.with_extension("tmp");
    loop {
        let step = {
            let mut s = held(slot);
            loop {
                if s.stop {
                    return;
                }
                if let Some(step) = s.next.take() {
                    s.busy = true;
                    break step;
                }
                s = wake.wait(s).unwrap_or_else(|e| e.into_inner());
            }
        };
        let _ = match step {
            Step::Write(bytes) => {
                std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path))
            }
            Step::Remove => std::fs::remove_file(path),
        };
        held(slot).busy = false;
        wake.notify_all();
    }
}

/// Takes `v`'s bytes, about, from `left`; false once there are more. Read in place, so a ground's megabytes of tiles are
/// never copied to learn that they are too many.
pub(super) fn fits(v: &Value, left: &mut usize) -> bool {
    let own = match v {
        Value::Bytes(b) => b.len() + 3,
        Value::Text(t) => t.as_str().len() + 3,
        Value::Array(_) | Value::Map(_) => 3,
        _ => 5,
    };
    if own > *left {
        return false;
    }
    *left -= own;
    match v {
        Value::Array(a) => a.iter().all(|v| fits(v, left)),
        Value::Map(m) => m.values().all(|v| fits(v, left)),
        _ => true,
    }
}
