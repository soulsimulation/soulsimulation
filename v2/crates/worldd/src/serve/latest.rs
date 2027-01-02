//! The latest minutes of the public history, made from a checkpoint while the archiver makes the rest again (#12168).
//!
//! An archiver that starts makes the whole history again, oldest first, which takes a world with weeks of past half an
//! hour, and until it was through nobody could pause or go back a minute. A thread of its own reads one of the two
//! checkpoints the world keeps and the log after it, a few seconds' work whatever the world's age, then follows the log
//! ([`archive::live::Edge`]); the archiver's thread stores and names what it makes. It ends, and lets go of its copy of
//! the world, when the archiver has caught up. A fault of it costs only the time it would have saved.
//!
//! It holds the world a few times over beside the archiver's own copies, so it begins only where the world's memory limit
//! leaves room for that, and lets go where the room gets short ([`Room`]). Without it the latest minutes wait for the rest.

use super::*;
use archive::live::{Edge, Found, Minutes};
use replica::history::events::{ClosedKinds, KeptFields};
use replica::views::Redactions;
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::time::{Duration, Instant};
use worldd::memory_room;

/// What an edge starts from.
#[derive(Clone)]
pub(super) struct Latest {
    pub(super) log: PathBuf,
    pub(super) handover: Arc<Handover>,
    /// The world's checkpoints.
    pub(super) checkpoints: PathBuf,
    /// How long it waits before it begins ([`SETTLES`]).
    pub(super) waits: Duration,
    pub(super) room: Room,
    /// The log's end when the world started: what is before it is on the disk.
    pub(super) end: u64,
    pub(super) header: Header,
    /// As the archiver's open has them ([`Archiver::keeping_fields`]).
    pub(super) closed: ClosedKinds,
    pub(super) kept: Option<KeptFields>,
    /// The world's texts, whose redactions a fork's archive goes by.
    pub(super) text: Option<Arc<sim::text::Store>>,
}

/// A start takes its most memory about when the world begins to listen. An edge begun then added some 200 MB to a closed
/// Eden's 1.4 GB; begun this much later it added nothing to the peak (#12168).
pub(super) const SETTLES: Duration = Duration::from_secs(12);
/// The memory an edge may take, as the limits of the world's group leave it; none where nothing limits it.
#[derive(Clone, Copy)]
pub(super) struct Room {
    /// What is left if the world takes again as much as it ever has: an edge begins with [`TAKES`] of it.
    pub(super) to_begin: fn() -> Option<u64>,
    /// What is left now: an edge goes on with [`FLOOR`] of it.
    pub(super) to_go_on: fn() -> Option<u64>,
}

impl Room {
    pub(super) const LIMITS: Room = Room {
        to_begin: memory_room::left_at_its_highest,
        to_go_on: memory_room::left,
    };
}

/// The room an edge asks for, in bytes for each byte of the checkpoint it begins from: what it takes at its highest, and what
/// the start itself still rises by just after. Most in a copied world, whose history holds the public's whole world written
/// out: a closed Eden's start rose by about 1,060 MB from there on, 101 for each byte of its checkpoint (#12168).
const TAKES: u64 = 128;
/// With less than this left, bytes, an edge ends.
pub(super) const FLOOR: u64 = 150 << 20;
/// How often one that has no room yet asks again.
const ASKS: Duration = Duration::from_secs(1);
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
    /// Starts an edge for an archiver that makes again what it `found` in the store. None where there is no checkpoint.
    pub(super) fn starts(&self, found: Found) -> Option<Receiver<Minutes>> {
        if checkpoints(&self.checkpoints).is_empty() {
            return None;
        }
        let (tx, rx) = sync_channel(WAIT);
        let latest = self.clone();
        let run = move || match latest.follows(found, &tx) {
            Ok(never) => match never {},
            Err(Ended::Unasked) => {}
            Err(Ended::Fault(e)) => {
                let _ = writeln!(
                    std::io::stderr(),
                    "worldd: the history's latest minutes wait for the rest of it: {}",
                    refusal(e)
                );
            }
        };
        let thread = std::thread::Builder::new().name("history-latest".into());
        thread.spawn(run).ok().map(|_| rx)
    }

    fn redactions(&self) -> Redactions {
        let text = self.text.as_ref();
        text.map(|t| t.redactions()).unwrap_or_default()
    }

    fn follows(
        &self,
        found: Found,
        tx: &SyncSender<Minutes>,
    ) -> Result<std::convert::Infallible, Ended> {
        let began = Instant::now();
        std::thread::sleep(self.waits);
        alive(tx)?;
        self.has_room(tx)?;
        // Durable records only, as the archiver's: those there at the start, and those handed on since.
        let end = || self.handover.end().max(self.end);
        let redactions = self.redactions();
        let (mut edge, mut reader, mut at) = self.begins(&found, &redactions, end())?;
        let (mut told, mut open) = (false, Instant::now());
        loop {
            let to = end();
            let mut read = false;
            // What may no longer be told goes at once; the archiver makes its history again without it.
            if self.redactions().hash() != redactions.hash() {
                return Err(Ended::Fault(Refusal {
                    name: "history-redacted",
                    detail: "the texts that may be told have changed".into(),
                }));
            }
            while at < to {
                self.goes_on()?;
                let was = reader.at;
                let (records, reached) = reader.batch(at, to)?;
                if records.is_empty() && reader.at == was {
                    break;
                }
                for (n, bytes) in records.iter().filter(|(_, b)| !recorder::is_input(b)) {
                    edge.feed(*n, bytes)?;
                }
                (at, read) = (at.max(reached), true);
                if told && edge.waiting() > ANSWER {
                    says(tx, edge.take(false)?)?;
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
                says(tx, edge.take(due)?)?;
                told = true;
                if due {
                    open = Instant::now();
                }
            }
            alive(tx)?;
            self.goes_on()?;
            std::thread::sleep(LOOKS);
        }
    }

    /// Waits until the world's limits leave room for an edge, or the archiver has caught up without one.
    fn has_room(&self, tx: &SyncSender<Minutes>) -> Result<(), Ended> {
        let mut said = false;
        loop {
            let newest = checkpoints(&self.checkpoints).into_iter().next();
            let size = newest.and_then(|p| std::fs::metadata(p).ok());
            let takes = size.map_or(0, |m| m.len()).saturating_mul(TAKES);
            let Some(left) = (self.room.to_begin)().filter(|left| *left < takes) else {
                return Ok(());
            };
            if !std::mem::replace(&mut said, true) {
                let _ = writeln!(
                    std::io::stdout(),
                    "archive: the history's latest minutes wait for memory: {} MB are left at the world's highest, they take up to {} MB",
                    left >> 20,
                    takes >> 20
                );
            }
            alive(tx)?;
            std::thread::sleep(ASKS);
        }
    }

    /// Ends an edge where the memory left gets short: the world needs it more.
    fn goes_on(&self) -> Result<(), Ended> {
        match (self.room.to_go_on)().filter(|left| *left < FLOOR) {
            None => Ok(()),
            Some(left) => Err(Ended::Fault(Refusal {
                name: "history-memory",
                detail: format!("{} MB are left under the world's limit", left >> 20),
            })),
        }
    }

    /// An edge from the newest checkpoint after which the newest minute `found` can be made whole, so that nothing lies
    /// between what the store has and what the edge makes; with the reader of the log after it, and the record it goes on
    /// from. Where there is none the edge ends, and the latest minutes wait for the rest: so in a world that was still
    /// before its checkpoints were taken, and where the store lagged behind them.
    fn begins(
        &self,
        found: &Found,
        redactions: &Redactions,
        end: u64,
    ) -> Result<(Edge, LogReader, u64), Ended> {
        let anchor = found.base.map(|_| found.newest);
        for path in checkpoints(&self.checkpoints) {
            // The writer of the next one may have removed it.
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Ok(r) = sim::checkpoint::read_bytes(&bytes) else {
                continue;
            };
            drop(bytes);
            // Only its tree is needed, not the records it was read from, which are as large.
            let (tree, root) = (r.tree, r.root);
            drop((r.blobs, r.rejected));
            let reader = || LogReader {
                path: self.log.clone(),
                at: root.log,
            };
            // The log may no longer hold what follows an older one.
            let Ok(Some(at)) = first_part(&mut reader(), root.record, end) else {
                continue;
            };
            if Edge::first_whole(at, anchor) > found.newest {
                continue;
            }
            let (closed, kept) = (self.closed.clone(), self.kept.clone());
            let state = tree.to_state();
            drop(tree);
            let edge = match found.base {
                Some(_) => {
                    let words = redactions.clone();
                    Edge::based(state, &self.header, (closed, kept), words, found)
                }
                None => Edge::new(state, &self.header, closed, kept),
            };
            return Ok((edge, reader(), root.record));
        }
        Err(Ended::Fault(Refusal {
            name: "history-apart",
            detail: "no checkpoint is from before the newest minute that is stored".into(),
        }))
    }
}

fn says(tx: &SyncSender<Minutes>, said: Minutes) -> Result<(), Ended> {
    tx.send(said).map_err(|_| Ended::Unasked)
}

/// Whether the archiver still follows: an answer with nothing in it is taken, or there is no room for one.
fn alive(tx: &SyncSender<Minutes>) -> Result<(), Ended> {
    match tx.try_send(Minutes::default()) {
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
