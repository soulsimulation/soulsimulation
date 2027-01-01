//! The creator's undo over a start: the world's history of edits (`sim::edit::undo`) in a file of its own in the world's
//! folder, which the next start reads. The log and the checkpoints hold none of it, so a build that doesn't know the
//! file opens the world as before, and leaves the file as it is.
//!
//! The clock hands over what it keeps after each edit, undo and redo; a thread of its own writes it, the newest alone
//! when several wait, so the clock waits for no disk. Between two writes it rests ten times as long as the last one
//! took: a large history costs the disk a tenth of its time at most. It is not synced: a file that a power cut tore
//! does not read, and the start has no history then. Nor has it one where the file is not the world's own course: the
//! caller says so (`fits`).

use replica::ids::Id;
use sim::edit::undo::{FILED_MOST, Filed, Snapshot};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Instant;

/// The file, in the world's folder.
pub const FILE: &str = "edits.kept";

/// How many times as long as a write took the thread rests after it.
const REST: u32 = 10;

struct Job {
    version: u64,
    taken: BTreeMap<Id, u64>,
    all: Snapshot,
}

/// What files the history. Dropped, it has written the newest.
pub struct Keeper {
    /// The last act of each creator that the history holds.
    taken: BTreeMap<Id, u64>,
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
}

/// The keeper of the history of `zone` at `path`, and what an earlier run left there, when it reads and `fits`.
pub fn open(
    path: PathBuf,
    zone: Id,
    fits: impl Fn(&Filed) -> bool,
) -> std::io::Result<(Keeper, Option<Filed>)> {
    let bytes = std::fs::read(&path).ok();
    let there = bytes.is_some();
    let filed = bytes.and_then(|b| Filed::read(&b));
    let filed = filed.filter(|f| f.zone == zone && fits(f));
    if there && filed.is_none() {
        eprintln!(
            "worldd: {FILE} is not of the world as it stands: no edit before this start can be undone"
        );
    }
    let (jobs, rx) = channel();
    let thread = std::thread::Builder::new()
        .name("kept-edits".into())
        .spawn(move || run(&path, zone, &rx))?;
    let keeper = Keeper {
        taken: filed.as_ref().map(|f| f.taken.clone()).unwrap_or_default(),
        jobs: Some(jobs),
        thread: Some(thread),
    };
    Ok((keeper, filed))
}

impl Keeper {
    /// Files `all`, the history at `version`, whose newest turn was `creator`'s act `sequence`.
    pub fn keep(&mut self, creator: Id, sequence: u64, version: u64, all: Snapshot) {
        let last = self.taken.entry(creator).or_default();
        *last = sequence.max(*last);
        let taken = self.taken.clone();
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(Job {
                version,
                taken,
                all,
            });
        }
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(path: &Path, zone: Id, rx: &Receiver<Job>) {
    while let Ok(mut job) = rx.recv() {
        let mut open = true;
        while open {
            job = rx.try_iter().last().unwrap_or(job);
            let began = Instant::now();
            if let Err(e) = write(path, zone, &job) {
                eprintln!("worldd: {FILE} was not written: {e}");
            }
            let until = Instant::now() + began.elapsed() * REST;
            let mut newer = None;
            open = loop {
                match rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(j) => newer = Some(j),
                    Err(RecvTimeoutError::Timeout) => break newer.is_some(),
                    Err(RecvTimeoutError::Disconnected) => break newer.is_some(),
                }
            };
            match newer {
                Some(j) => job = j,
                None => break,
            }
        }
    }
}

fn write(path: &Path, zone: Id, job: &Job) -> std::io::Result<()> {
    let bytes = job.all.bytes(zone, job.version, &job.taken, FILED_MOST);
    let new = path.with_extension("kept.new");
    std::fs::write(&new, bytes)?;
    std::fs::rename(&new, path)
}
