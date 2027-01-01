//! The latest minutes of the public history, made from a checkpoint while the archiver makes the rest again (#12168).
//!
//! An archiver that starts makes the whole history again, oldest first, which takes a world with weeks of past half an
//! hour, and until it was through nobody could pause or go back a minute. A thread of its own reads one of the two
//! checkpoints the world keeps and the log after it, a few seconds' work whatever the world's age, then follows the log
//! ([`archive::live::Edge`]); the archiver's thread stores and names what it makes. It ends, and lets go of its copy of
//! the world, when the archiver has caught up. A fault of it costs only the time it would have saved.

use super::*;
use archive::live::{Edge, Said};
use replica::history::events::{ClosedKinds, KeptFields};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::time::{Duration, Instant};

/// What an edge starts from.
pub(super) struct Latest {
    /// The world's checkpoints.
    pub(super) checkpoints: PathBuf,
    /// The log's end when the world started: what is before it is on the disk.
    pub(super) end: u64,
    pub(super) header: Header,
    /// As the archiver's open has them ([`Archiver::keeping_fields`]).
    pub(super) closed: ClosedKinds,
    pub(super) kept: Option<KeptFields>,
}

/// How often it looks for more records once it has come to the log's end.
const LOOKS: Duration = Duration::from_millis(250);
/// How many of its answers wait for the archiver's thread, which may wait for the store: past them it waits itself.
const WAIT: usize = 4;
/// The most bytes of minutes in one answer.
const ANSWER: usize = 16 << 20;

/// Why an edge ended before the archiver let go of it.
enum Ended {
    Fault(Refusal),
    /// The archiver has caught up, or ended.
    Unasked,
}

impl From<Refusal> for Ended {
    fn from(e: Refusal) -> Ended {
        Ended::Fault(e)
    }
}

impl Latest {
    /// Starts an edge for an archiver that makes again what the store had, its newest minute the one that starts at
    /// `found`. None where no checkpoint spares the edge anything.
    pub(super) fn starts(
        &self,
        log: &Path,
        handover: &Arc<Handover>,
        found: i64,
    ) -> Option<Receiver<Said>> {
        if checkpoints(&self.checkpoints).is_empty() {
            return None;
        }
        let (tx, rx) = sync_channel(WAIT);
        let latest = Latest {
            checkpoints: self.checkpoints.clone(),
            header: self.header.clone(),
            closed: self.closed.clone(),
            kept: self.kept.clone(),
            ..*self
        };
        let (log, handover) = (log.to_path_buf(), Arc::clone(handover));
        let run = move || match latest.run(&log, &handover, found, &tx) {
            Ended::Unasked => {}
            Ended::Fault(e) => {
                let _ = writeln!(
                    std::io::stderr(),
                    "worldd: the history's latest minutes wait for the rest of it: {}",
                    refusal(e.clone())
                );
                let _ = tx.send(Said::Ended(e));
            }
        };
        let thread = std::thread::Builder::new().name("history-latest".into());
        thread.spawn(run).ok().map(|_| rx)
    }

    fn run(
        &self,
        log: &Path,
        handover: &Handover,
        found: i64,
        tx: &SyncSender<Said>,
    ) -> Ended {
        match self.follows(log, handover, found, tx) {
            Ok(never) => match never {},
            Err(ended) => ended,
        }
    }

    fn follows(
        &self,
        log: &Path,
        handover: &Handover,
        found: i64,
        tx: &SyncSender<Said>,
    ) -> Result<std::convert::Infallible, Ended> {
        let began = Instant::now();
        // Durable records only, as the archiver's: those there at the start, and those handed on since.
        let end = || handover.end().max(self.end);
        let (mut edge, mut reader, mut at) = self.begins(log, found, end())?;
        let (mut told, mut open) = (false, Instant::now());
        loop {
            let to = end();
            let mut read = false;
            while at < to {
                let was = reader.at;
                let (records, reached) = reader.batch(at, to)?;
                if records.is_empty() && reader.at == was {
                    break;
                }
                for (_, bytes) in records.iter().filter(|(_, b)| !recorder::is_input(b)) {
                    edge.feed(bytes)?;
                }
                (at, read) = (at.max(reached), true);
                if told && edge.waiting() > ANSWER {
                    says(tx, Said::Minutes(edge.take(false)?))?;
                }
                // The archiver may have let go of it meanwhile: with nothing in it, an answer is only asked that.
                alive(tx)?;
            }
            if at >= to && !told {
                let _ = writeln!(
                    std::io::stdout(),
                    "archive: the history's latest minutes are made from a checkpoint, {} ms after they were asked for",
                    began.elapsed().as_millis()
                );
            }
            // Nothing is told before it has come to the log's end: its last minute would pass for the world as it is.
            let due = !told || open.elapsed() >= VIEWS_EVERY;
            if at >= to && (read || due) {
                says(tx, Said::Minutes(edge.take(due)?))?;
                told = true;
                if due {
                    open = Instant::now();
                }
            }
            alive(tx)?;
            std::thread::sleep(LOOKS);
        }
    }

    /// An edge from the newest checkpoint that has a whole minute no later than the one at `found`, so that nothing lies
    /// between what the store has and what the edge makes; else from the newest. With the reader of the log after it, and the
    /// record it goes on from.
    fn begins(&self, log: &Path, found: i64, end: u64) -> Result<(Edge, LogReader, u64), Ended> {
        let mut newest = None;
        for path in checkpoints(&self.checkpoints) {
            // The writer of the next one may have removed it.
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Ok(r) = sim::checkpoint::read_bytes(&bytes) else {
                continue;
            };
            let mut reader = LogReader {
                path: log.to_path_buf(),
                at: r.root.log,
            };
            let from = match first_part(&mut reader, r.root.record, end) {
                // The log no longer holds what follows an older one: the newest has to do.
                Err(_) if newest.is_some() => break,
                from => from?,
            };
            let reader = LogReader {
                path: log.to_path_buf(),
                at: r.root.log,
            };
            let kept = (self.closed.clone(), self.kept.clone());
            let edge = || Edge::new(&r.tree, &self.header, kept.0, kept.1);
            if from.is_some_and(|at| Edge::first_whole(at) <= found) {
                return Ok((edge(), reader, r.root.record));
            }
            if newest.is_none() {
                newest = Some((edge(), reader, r.root.record));
            }
        }
        newest.ok_or_else(|| {
            Ended::Fault(Refusal {
                name: "checkpoint-none-good",
                detail: "none that the history could go on from".into(),
            })
        })
    }
}

fn says(tx: &SyncSender<Said>, said: Said) -> Result<(), Ended> {
    tx.send(said).map_err(|_| Ended::Unasked)
}

/// Whether the archiver still follows: an answer with nothing in it is taken, or there is no room for one.
fn alive(tx: &SyncSender<Said>) -> Result<(), Ended> {
    match tx.try_send(Said::Minutes(Default::default())) {
        Err(TrySendError::Disconnected(_)) => Err(Ended::Unasked),
        Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
    }
}

/// The world's checkpoints, newest first.
fn checkpoints(dir: &Path) -> Vec<PathBuf> {
    let names = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut all: Vec<PathBuf> = names
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let record = name.strip_prefix("ckpt-").unwrap_or_default();
            record.len() == 20 && record.bytes().all(|b| b.is_ascii_digit())
        })
        .collect();
    all.sort_unstable();
    all.reverse();
    all
}

/// The time of the first part from record `from` on that says one; none when the log ends before.
fn first_part(reader: &mut LogReader, from: u64, end: u64) -> Result<Option<i64>, Refusal> {
    let mut at = from;
    while at < end {
        let was = reader.at;
        let (records, reached) = reader.batch(at, end)?;
        for (_, bytes) in records.iter().filter(|(_, b)| !recorder::is_input(b)) {
            if let Some(e) = replica::effects::Part::read(bytes)?.effects.last() {
                return Ok(Some(e.envelope.at));
            }
        }
        if records.is_empty() && reader.at == was {
            break;
        }
        at = at.max(reached);
    }
    Ok(None)
}
