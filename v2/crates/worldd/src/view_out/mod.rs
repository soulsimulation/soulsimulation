//! The stream writer (Engine v2 V1, #2710): it follows one key of the view tier (R3) and writes its frames as the
//! numbered files of `replica::stream`, which a reader plays with no other connection. The formats and the reader are
//! there; this is the writer.
//!
//! 1. **Only what is on the disk.** The writer is a subscriber of the tier, which reads ticks once K4 has synced them,
//!    so a part never holds an effect the log could lose.
//! 2. **Decoded once before publishing.** The records of a stretch are assembled into one T6 part, read back
//!    (`Part::read`) and applied to the writer's own copy of the view (R1's replica): a part the copy refuses is never
//!    written, and the copy's state hash is what every tenth part carries.
//! 3. **A part is cut by world time**, every [`stream::PERIOD_US`], when the first record of a later stretch arrives
//!    (or once its time has passed, rule 11, or on [`Writer::flush`]); it is numbered in the order written. A stretch
//!    with no records writes no part.
//! 4. **Temporary name, then rename.** Each file is written whole under `<name>.tmp` and renamed to its name, so a
//!    writer killed mid-write leaves no broken file under a final name, and a cache never keeps half a part. The
//!    pointer is written after its part, the same way.
//! 5. **No wall clock here.** The world's clock hands the writer its anchor (a world time and the wall time it fell
//!    at) when the writer starts; the writer copies it into the pointer and never reads a clock (K7).
//! 6. **A gap ends the stream.** A subscriber that fell behind is handed a snapshot (R3 rule 6), which a numbered
//!    stream cannot carry yet: the writer stops with `stream-gap` rather than write a stream that skips.
//!
//! 7. **The view's gaps are declared.** A view skips the entries it does not hold (another audience's, or outside its
//!    node), so its records' sequences jump. Each jump is written in the part that holds the record after it
//!    (`replica::stream` rule 6), and the writer's copy applies the part with those gaps and no others.
//! 8. **A fork's stream starts at its head** (#3300; [`Writer::fork`]). A fork (K6) starts mid-sequence, with a state
//!    that a reader starting from the root alone has never seen. Its part 0 carries that state as ordinary T6
//!    entries: one that sets the root's fields, creates the view's nodes (parents first) and its links; one with the
//!    zone's time effects; one per node with timers. They are numbered just below the fork's next sequence, the
//!    sequences before them declared as one gap (rule 7), so any reader plays part 0 as it plays any part, and part 0
//!    always carries the state hash. The header written is the fork's, with the kinds the state rests on added, the
//!    root's first, when it does not list them (K6's head lists none). The view's nodes are its key's subtree in its
//!    audience, as a snapshot holds them (R3 rule 6), so the key must be the zone's root (`stream-start-node`); a node
//!    in motion is refused as `stream-start-moving` (a fork has removed its bodies), and a link whose owning end is
//!    not in the view is left out.
//!    A checkpoint continuation uses [`Writer::resume`]: its exact recorded hand-offs are seeded canonically,
//!    and its real-time observations are mapped through published and pending mapping records. The new-fork
//!    moving-state guard remains unchanged. Transfer checkpoint state is explicitly refused until it has a seed.
//! 9. **A subtree carried in goes with its arrive.** A view that did not hold an arrival's leave writes the subtree as
//!    it was in flight, and where it lands, just before the arrive (T7 rule 4). The writer puts that record in the
//!    part that holds the arrive (`replica::stream` rule 7), and its copy lands it as a reader does. A carried record
//!    that names no destination (views revision 1), or one with no arrive after it (a view of another audience than
//!    the arrival's), is refused as `stream-carried`.
//!
//! 10. **Words beside the public parts** (V1b, #3361). A writer given K16's store ([`Writer::fork_with_text`]) of a
//!     public view writes, before each part, its text file `<number>.text`: the words of the part's references
//!     (`{21: id}`) as `[[reference, words], ...]` in reference order, the words as bytes, each read from the store as
//!     the public audience reads it (`Store::read` with no ids), so a removed reference (the redaction list) and words
//!     of any other audience are never in it. A whisper's entry is not in a public view at all, so its reference is
//!     not either. The file is written whole and renamed (rule 4) before the part, so a reader that finds a part finds
//!     its words. The public writer ([`PublicWriter`]) given the importer's name dictionary also writes the words of
//!     the place names its public nodes reference (import-eden's field 4, a SHA-256 of the words; #3574) as
//!     `[hash, words]` rows: the baseline's for its state, a part's for the nodes its records create, each checked
//!     against its hash (#3571's rule). A public part's text holds only the words a reader of its generation does not
//!     hold yet (#7986): the baseline's text holds its state's, and a part's those of references new to the state (or
//!     back in it, or restored), and of its records; a writer started again writes its first part's whole. A reader
//!     keeps the words of the generation's files it has read. A text file is derived from the store, not exact (W7,
//!     #2826): a removal after it was written takes the removed references' rows out of it ([`purge_text`],
//!     `worldd::removal`), and a text file written again from the recovery chain on a start is written without them,
//!     replacing what the disk holds when it differs ([`PublicWriter`]'s `text_again`), so a restart never brings
//!     removed words back and never refuses a purged file as `stream-immutable`. Parts, baselines and their recovery
//!     objects are never changed.
//! 11. **A still world says so** (V5b, #3460). [`follow`] is handed the world's clock and tells the writer the world's
//!     time now ([`Writer::idle`]) after each frame, and at least every 20 ms without one. Once a stretch's time has
//!     passed, with [`SETTLE_US`] more for its last records to be synced, the open stretch is written, so a burst after a
//!     still while is on the page within the usual lag rather than waiting for the next record. With nothing open, the
//!     pointer says the world is still up to world-now less [`SETTLE_US`] (`quiet(until)`), every [`QUIET_EVERY_US`] of
//!     world time (the public stream's every [`PUBLIC_QUIET_EVERY_US`], and only once its part writer has nothing
//!     left to write, so on a slow disk none waits ahead of a part, #8092); a page plays a still world to there, and no
//!     empty part is ever written (rule 3). A record that reaches the writer later than [`SETTLE_US`] after its world
//!     time is still written, in its own stretch; a page that has drawn past it has missed only its motion, never its
//!     state. The public writer, told how far the world has handed its records ([`PublicWriter::reached`]), waits for
//!     that instead of [`SETTLE_US`]: a stretch is written once the world has handed past its end (#6893).
//! 12. **A hiding place's contents stay out** (#3948). The public writer opened with the world's closed kinds
//!     ([`PublicWriter::open_hiding`]) leaves what a closed container holds out of its state and baselines
//!     ([`crate::closed::Closed::hides`]) and its entries ([`crate::closed::Inside`], the hub's rule), until it is
//!     taken out. A generation's recovery seed says so (field 17); one begun before keeps them until the next.
//! 13. **A sleeping world is still until its next due change** (#2731, 0.133 S4). Before a still world exits to sleep,
//!     [`PublicWriter::sleep`] writes its pointer once more, as `idle` would (field 7 quiet up to world-now less
//!     [`SETTLE_US`]), with field 11: `[]` when nothing is due, or `[t]`, the world time (µs) of its next due change.
//!     Nothing changes in the world before `t`, so a page may play it as still, its time moving on, up to `t`; the
//!     world is woken before then and writes its pointer again, without field 11. A viewer's read wakes nothing.
//!
//! Not here: serving (V2), history (V3), snapshot chunks for a reader that joins late, and drawing the words (W4).

mod backup;
mod early;
mod flush;
mod generations;
mod grounds;
mod records;
#[cfg(test)]
mod tests;
mod writer;

pub use backup::{
    Drain as BackupDrain, Spool as BackupSpool, State as BackupState, beside as backup_beside,
};
pub use writer::*;

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use replica::apply::Replica;
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, NodeState, Part, Refusal,
    Rest, State, TimerRec,
};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::Id;
use replica::pose::{HandOff, Pose};
use replica::stream::{self, HASH_EVERY, POINTER, Pointer, StreamPart};
use replica::time::{Mapping, Micros, TimeEffect};
use replica::views::{Carried, Key};
use replica::world_model::{Audience, End};

use crate::views::{Delivery, Subscriber};
use sim::text::Store;

/// Where the public writer's core goes (#4192): with `STREAM_PROFILE=1`, each stage's wall time on the writer's
/// thread, summed and printed to stderr every 10 s with the thread's own processor time. A measurement only: it never
/// changes a byte written, and off (the default) it reads no clock.
/// Where a part waits on its way out (C8): with `STREAM_TRACE=1`, a line per source record as it reaches the public
/// writer (when, and how far behind its newest effect's world time) and per part written (its span, when its cut
/// began and when it was written), and per step of the part writer's thread (its kind and bytes, when it was handed
/// over, begun and done: #8092). Off (the default), it reads no clock and writes nothing.
mod trace {
    pub fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var("STREAM_TRACE").is_ok_and(|v| v == "1"))
    }
    /// Wall time now, ms.
    pub fn now_ms() -> i64 {
        crate::answers::now().div_euclid(1000)
    }
}

/// What the public stream's thread, and the threads it writes beside it, write and sync (#2803 follow-up): bytes, files
/// synced, the waits for them and parts published, counted always (`stream_io` in `health.json`, the served check of
/// how many syncs a part costs) and the syncs timed with `STREAM_PROFILE=1`. A thread counts once [`io::count_here`]
/// is called on it, and the threads [`beside`] starts from one: the views' writers and other threads are not counted.
pub mod io {
    // The sync time is wall time, off unless the profile asks for it (K7 allows it, as in `measures`).
    #![allow(clippy::disallowed_methods)]
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    // 1 on the stream's thread, 2 on a thread writing beside it, 0 elsewhere.
    thread_local!(static HERE: Cell<u8> = const { Cell::new(0) });
    // On the stream's thread, inside `stage`: its syncs are one wait, counted when it ends.
    thread_local!(static STAGED: Cell<u32> = const { Cell::new(0) });
    /// Bytes written, files synced, sync waits, parts published, and the files synced and waits while writing a part
    /// (from its recovery objects to its pointer, those of the steps written with it included), in that order.
    static COUNTS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
    /// Nanoseconds spent in syncs, summed over the threads that synced (profile only).
    static SYNC_NS: AtomicU64 = AtomicU64::new(0);
    /// Counts what this thread writes and syncs from now on: the stream's own thread, and the part writer's
    /// ([`super::PublicWriter::write_beside`]), whose waits are a part's now.
    pub fn count_here() {
        HERE.set(1);
    }
    /// What a thread started from this one to write beside it is counted as.
    pub(super) fn kind() -> u8 {
        HERE.get().min(1) * 2
    }
    pub(super) fn set_kind(k: u8) {
        HERE.set(k);
    }
    pub(super) fn wrote(n: usize) {
        if HERE.get() > 0 {
            COUNTS[0].fetch_add(n as u64, Relaxed);
        }
    }
    #[cfg(test)]
    thread_local! {
        /// Each sync on this thread waits this long first, ms: a slow disk.
        pub(super) static SLOW_SYNC_MS: Cell<u64> = const { Cell::new(0) };
        /// Staged kill: the `n`th file this thread names, and every one after, is refused (0: none), as if the
        /// process died just before it.
        pub(super) static KILL_AT: Cell<u64> = const { Cell::new(0) };
        /// The machine's wall clock as a test sets it, µs, shared with the part writer's thread; a slow disk moves it
        /// on instead of waiting. None: the machine's own.
        pub(super) static TEST_WALL: std::cell::RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicI64>>> =
            const { std::cell::RefCell::new(None) };
        /// Staged kill, the same for the `n`th file this thread writes in a [`super::Group`], half of it on the disk, and
        /// for the `n`th time it goes to sync groups, all of them written.
        pub(super) static KILL_WRITE_AT: Cell<u64> = const { Cell::new(0) };
        pub(super) static KILL_SYNC_AT: Cell<u64> = const { Cell::new(0) };
        /// A staged kill has come: a dead process removes nothing.
        pub(super) static KILLED: Cell<bool> = const { Cell::new(false) };
        /// While true, a sync on this thread, or on one beside it, waits: a disk that answers when the test says so.
        pub(super) static HELD: std::cell::RefCell<Option<std::sync::Arc<std::sync::atomic::AtomicBool>>> =
            const { std::cell::RefCell::new(None) };
    }
    /// The machine's wall clock now, µs, and how far the world's clock runs ahead of it, ms
    /// ([`crate::measures::CLOCK_AHEAD_MS`]).
    pub(super) fn wall() -> (i64, i64) {
        #[cfg(test)]
        if let Some(at) = TEST_WALL.with_borrow(|w| w.as_ref().map(|w| w.load(Relaxed))) {
            return (at, 0);
        }
        (
            crate::answers::now(),
            crate::measures::CLOCK_AHEAD_MS.load(Relaxed),
        )
    }
    /// A step towards a staged kill (tests only): refused once it has come, and from then on.
    #[cfg(test)]
    fn staged(at: &'static std::thread::LocalKey<Cell<u64>>) -> std::io::Result<()> {
        if at.get() == 1 {
            KILLED.set(true);
        }
        if KILLED.get() {
            return Err(std::io::Error::other("killed (test)"));
        }
        at.set(at.get().saturating_sub(1));
        Ok(())
    }
    /// A file is about to get its final name: refused from a staged kill on (tests only).
    pub(super) fn naming() -> std::io::Result<()> {
        #[cfg(test)]
        staged(&KILL_AT)?;
        Ok(())
    }
    /// Groups are written and about to be synced: refused from a staged kill on (tests only).
    pub(super) fn syncing() -> std::io::Result<()> {
        #[cfg(test)]
        staged(&KILL_SYNC_AT)?;
        Ok(())
    }
    /// A group's temporary file, written; half of it at a staged kill (tests only).
    pub(super) fn write(tmp: &std::path::Path, bytes: &[u8]) -> std::io::Result<std::fs::File> {
        use std::io::Write;
        let mut f = std::fs::File::create(tmp)?;
        #[cfg(test)]
        if let Err(e) = staged(&KILL_WRITE_AT) {
            f.write_all(&bytes[..bytes.len() / 2])?;
            return Err(e);
        }
        f.write_all(bytes)?;
        Ok(f)
    }
    /// A group's temporary file that gets no name, removed; left where a staged kill came (tests only).
    pub(super) fn discard(tmp: &std::path::Path) {
        #[cfg(test)]
        if KILLED.get() {
            return;
        }
        let _ = std::fs::remove_file(tmp);
    }
    /// A file's sync, counted, and a wait of the stream's own unless inside a [`stage`]; timed when the profile is on.
    pub(super) fn sync(f: &std::fs::File) -> std::io::Result<()> {
        counted(f, std::fs::File::sync_all)
    }
    /// The sync of one of many files, counted as [`sync`]: they are all on the disk once [`flush`] has been asked after
    /// the last of them. On a Mac this one hands the file to the drive, which may still hold it in its own memory; each
    /// `sync_all` there makes the drive write out all it holds, whoever's it is. Elsewhere it is `sync_all`.
    pub(super) fn sync_one(f: &std::fs::File) -> std::io::Result<()> {
        #[cfg(target_vendor = "apple")]
        {
            counted(f, |f| rustix::fs::fsync(f).map_err(Into::into))
        }
        #[cfg(not(target_vendor = "apple"))]
        {
            sync(f)
        }
    }
    /// What `files`, each synced by [`sync_one`], left with a drive is on it for good: on a Mac, asked once for each drive
    /// they are on (`fcntl(2)`, `F_FULLFSYNC`: what was synced to the same device before is kept too once it returns).
    pub(super) fn flush(files: &[&std::fs::File]) -> std::io::Result<()> {
        #[cfg(target_vendor = "apple")]
        {
            use std::os::unix::fs::MetadataExt;
            let mut drives = std::collections::BTreeSet::new();
            for f in files {
                if drives.insert(f.metadata()?.dev()) {
                    f.sync_all()?;
                }
            }
        }
        #[cfg(not(target_vendor = "apple"))]
        let _ = files;
        Ok(())
    }
    fn counted(
        f: &std::fs::File,
        sync: impl Fn(&std::fs::File) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        #[cfg(test)]
        if let Some(held) = HELD.with_borrow(Clone::clone) {
            while held.load(std::sync::atomic::Ordering::Acquire) {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        #[cfg(test)]
        if SLOW_SYNC_MS.get() > 0 {
            let ms = SLOW_SYNC_MS.get();
            match TEST_WALL.with_borrow(Clone::clone) {
                Some(w) => _ = w.fetch_add(ms as i64 * 1000, Relaxed),
                None => std::thread::sleep(std::time::Duration::from_millis(ms)),
            }
        }
        let here = HERE.get();
        if here == 0 {
            return sync(f);
        }
        COUNTS[1].fetch_add(1, Relaxed);
        if here == 1 && STAGED.get() == 0 {
            COUNTS[2].fetch_add(1, Relaxed);
        }
        let t = super::prof::on().then(std::time::Instant::now);
        let done = sync(f);
        if let Some(t) = t {
            SYNC_NS.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
        }
        done
    }
    /// `write`, whose syncs (here and on threads beside it, joined in it) the stream's thread waits for as one.
    pub(super) fn stage<T>(write: impl FnOnce() -> T) -> T {
        if HERE.get() != 1 {
            return write();
        }
        let before = COUNTS[1].load(Relaxed);
        STAGED.set(STAGED.get() + 1);
        let done = write();
        STAGED.set(STAGED.get() - 1);
        if STAGED.get() == 0 && COUNTS[1].load(Relaxed) > before {
            COUNTS[2].fetch_add(1, Relaxed);
        }
        done
    }
    /// A part begins to be written: the syncs and waits so far.
    pub(super) fn part_begins() -> [u64; 2] {
        [COUNTS[1].load(Relaxed), COUNTS[2].load(Relaxed)]
    }
    /// The part begun at `at` is written: one part, and its syncs and waits.
    pub(super) fn part_written(at: [u64; 2]) {
        if HERE.get() == 1 {
            // The part last, so a reading never has more parts than their syncs and waits.
            COUNTS[4].fetch_add(COUNTS[1].load(Relaxed).saturating_sub(at[0]), Relaxed);
            COUNTS[5].fetch_add(COUNTS[2].load(Relaxed).saturating_sub(at[1]), Relaxed);
            COUNTS[3].fetch_add(1, Relaxed);
        }
    }
    /// `[bytes, syncs, waits, parts, part syncs, part waits]` so far, and the syncs' time (ns, profile only).
    pub fn totals() -> ([u64; 6], u64) {
        (
            std::array::from_fn(|i| COUNTS[i].load(Relaxed)),
            SYNC_NS.load(Relaxed),
        )
    }
    /// The part writer's thread (`stream_files` in `health.json`): the steps waiting for it and their bytes, the steps
    /// it has done, and the wall time it spent doing them (ns). Always counted: two clock reads a step.
    static FILES: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    /// A step of `bytes` handed to the part writer.
    pub(super) fn files_queued(bytes: u64) {
        FILES[0].fetch_add(1, Relaxed);
        FILES[1].fetch_add(bytes, Relaxed);
    }
    /// A step of `bytes` taken off the part writer's queue (to run, or to drop after a refusal).
    pub(super) fn files_taken(bytes: u64) {
        FILES[0].fetch_sub(1, Relaxed);
        FILES[1].fetch_sub(bytes, Relaxed);
    }
    /// `steps` steps run together on the part writer's thread, timed.
    pub(super) fn files_run<T>(steps: u64, run: impl FnOnce() -> T) -> T {
        let t = std::time::Instant::now();
        let done = run();
        FILES[3].fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
        FILES[2].fetch_add(steps, Relaxed);
        done
    }
    /// `[waiting, waiting bytes, done, busy ns]`.
    pub fn files() -> [u64; 4] {
        std::array::from_fn(|i| FILES[i].load(Relaxed))
    }
}

mod prof {
    // A profile is wall time on the writer's thread, off unless asked for (K7 allows it, as in `measures`).
    #![allow(clippy::disallowed_methods)]
    use std::cell::RefCell;
    use std::time::Instant;
    pub const NAMES: [&str; 13] = [
        "push.apply",
        "flush.state",
        "flush.context",
        "flush.encode",
        "flush.put",
        "flush.words",
        "flush.play",
        "flush.commit",
        "flush.files",
        "flush.prune",
        "flush.pointer",
        "idle.check",
        "idle.pointer",
    ];
    struct P {
        ns: [u128; 13],
        /// Per stage: bytes written, files synced, sync waits and the syncs' time (ns), from [`super::io`].
        io: [[u64; 4]; 13],
        records: u64,
        parts: u64,
        whole: u64,
        since: Instant,
        cpu0: u64,
        causes: std::collections::BTreeMap<&'static str, u64>,
    }
    thread_local!(static P_: RefCell<Option<P>> = const { RefCell::new(None) });
    pub(super) fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var("STREAM_PROFILE").is_ok_and(|v| v == "1"))
    }
    fn cpu() -> u64 {
        std::fs::read_to_string("/proc/thread-self/stat")
            .ok()
            .and_then(|s| {
                let f: Vec<&str> = s[s.rfind(')')? + 2..].split(' ').collect();
                Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
            })
            .unwrap_or(0)
    }
    pub struct Lap(Option<(Instant, [u64; 4])>);
    fn io_now() -> [u64; 4] {
        let ([bytes, syncs, waits, ..], ns) = super::io::totals();
        [bytes, syncs, waits, ns]
    }
    impl Lap {
        pub fn start() -> Lap {
            Lap(on().then(|| (Instant::now(), io_now())))
        }
        pub fn mark(&mut self, stage: usize) {
            let Some((t, io0)) = self.0 else { return };
            let now = Instant::now();
            let d = now.duration_since(t).as_nanos();
            let io1 = io_now();
            self.0 = Some((now, io1));
            P_.with(|p| {
                let mut p = p.borrow_mut();
                let p = p.get_or_insert_with(|| P {
                    ns: [0; 13],
                    io: [[0; 4]; 13],
                    records: 0,
                    parts: 0,
                    whole: 0,
                    since: now,
                    cpu0: cpu(),
                    causes: Default::default(),
                });
                p.ns[stage] += d;
                for (k, v) in p.io[stage].iter_mut().enumerate() {
                    *v += io1[k].saturating_sub(io0[k]);
                }
            });
        }
    }
    /// What made a record's cut whole (`structural`), by change kind.
    pub fn cause(name: &'static str) {
        if !on() {
            return;
        }
        P_.with(|p| {
            if let Some(p) = p.borrow_mut().as_mut() {
                *p.causes.entry(name).or_default() += 1;
            }
        });
    }
    pub fn count(records: u64, parts: u64, whole: u64) {
        if !on() {
            return;
        }
        P_.with(|p| {
            let mut g = p.borrow_mut();
            let Some(p) = g.as_mut() else { return };
            p.records += records; p.parts += parts; p.whole += whole;
            let wall = p.since.elapsed();
            if wall.as_secs() < 10 { return; }
            let c = cpu();
            let ms = |n: u128| n as f64 / 1e6;
            let busy: u128 = p.ns.iter().sum();
            let mut line = format!(
                "public-stream profile: wall {:.1}s cpu {:.2}s staged {:.0}ms records {} parts {} whole-cuts {}",
                wall.as_secs_f64(), (c - p.cpu0) as f64 / 100.0, ms(busy), p.records, p.parts, p.whole
            );
            for (i, n) in NAMES.iter().enumerate() { line += &format!(" {n} {:.0}ms", ms(p.ns[i])); }
            line += &format!(" structural-by {:?}", p.causes);
            // Per stage that wrote: bytes, files synced, waits, and the syncs' summed time (beside threads overlap).
            line += " io";
            for (i, n) in NAMES.iter().enumerate() {
                let [b, s, w, t] = p.io[i];
                if b + s + w > 0 {
                    line += &format!(" {n} {b}B {s}syncs {w}waits {:.0}ms", t as f64 / 1e6);
                }
            }
            eprintln!("{line}");
            *g = None;
        });
    }
}

type R<T> = Result<T, Refusal>;

enum Start {
    Fork,
    Resume(Option<Mapping>),
}

/// How long past a stretch's world time the writer waits for its last records before writing it (rule 11): records
/// reach the writer once K4 has synced them, a little after the world time they carry. A stretch no later record cuts
/// (a quiet spell, a few Souls) reaches the page this much after its end, so it is kept short (0.133 L1: was 250 ms).
pub const SETTLE_US: Micros = 100_000;
/// How often, in world time, a still world's pointer moves its "quiet until" on (rule 11).
pub const QUIET_EVERY_US: Micros = stream::PERIOD_US;
/// The same for the public stream, the pointer every page polls. A record that arrives holds it until its stretch is
/// cut, so this step adds to the longest wait a page sees between two writes: kept to [`SETTLE_US`]. Each write is
/// synced; before this the writer wrote it at each idle (every 20 ms), and on a busy disk that storm of syncs held
/// back the parts after it (the page held, then skipped, after each activity accept).
pub const PUBLIC_QUIET_EVERY_US: Micros = SETTLE_US;

/// How often the public writer counts the world's started joint activities, µs of world time (#6808, 10 s): the world
/// list's `activities`, at most this stale plus the health file's and the directory's own.
pub const ACTIVITIES_EVERY_US: Micros = 10_000_000;

/// Parts in one public generation before the next baseline (#3825): 2 minutes of a busy world at 2 parts a second,
/// so a new viewer fetches the baseline and at most 2 minutes of parts.
pub const GENERATION_PARTS: u64 = 240;
/// A world whose first cut makes this many things or more has it in a baseline, never in a part
/// ([`PublicWriter::begins_large`]). A smaller first part costs a visitor less than a tenth of a second on a slow line,
/// and stays as it was.
const LARGE_FIRST_CUT: usize = 1000;
/// Recovery-store objects of old generations deleted after each published part (#3833): a generation's few hundred
/// objects go in about a minute of a busy world, and no part waits on more than this many deletes.
const DELETES_PER_PART: usize = 16;
/// How long a public generation older than the previous one is kept after its last write (#3825).
pub const PRUNE_GRACE: Duration = Duration::from_secs(600);

/// Whether a generation of the public stream that begins now leaves what a closed container holds out of the fields
/// that name it too (`unnames`, #9226). Off for this release: the release before it recovers a stream only when it
/// works out the same public state, and it knows `hides` (seed field 17 = 1) and not this rule, so a generation begun
/// with it is one that build refuses after a switch back ("baseline differs from canonical prefix"), and its
/// visitors have no stream. A build reads the rule (field 17 = 2) and keeps a generation begun with it by that rule
/// until its next. Turn it on, and write the 2, in the release after: once a switch back leads to a build that reads
/// it. `SOULS_STREAM_UNNAMES=1` turns it on for one served world (the tests of #9226 and #9247 do).
const UNNAMES_NEW: bool = false;

/// [`UNNAMES_NEW`], or what `SOULS_STREAM_UNNAMES` says. In this file's own tests it is on unless a test turns it off.
fn unnames_new() -> bool {
    #[cfg(test)]
    {
        tests::UNNAMES_NEW.get()
    }
    #[cfg(not(test))]
    {
        env_u64("SOULS_STREAM_UNNAMES").map_or(UNNAMES_NEW, |v| v != 0)
    }
}

/// The rule a generation of the public stream begins with for the fields a kind keeps to some (`keeps`, its seed's
/// field 18 = 1): a generation goes by the rule it began with until its next. A stored form follows one release
/// after the build that first reads it, as [`UNNAMES_NEW`] has it, so that a switch back finds what it can read.
/// `SOULS_STREAM_KEEPS` sets it for one served world.
const KEEPS_NEW: bool = false;

/// [`KEEPS_NEW`], or what `SOULS_STREAM_KEEPS` says. In this file's own tests it is on unless a test turns it off.
/// The public's saved history goes by it too: its bundles are a stored form.
pub fn keeps_new() -> bool {
    #[cfg(test)]
    {
        tests::KEEPS_NEW.get()
    }
    #[cfg(not(test))]
    {
        env_u64("SOULS_STREAM_KEEPS").map_or(KEEPS_NEW, |v| v != 0)
    }
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name).ok()?.parse().ok()
}

/// Whether a structural part is taken on a copy of the whole tree, as before 0.136 (a test's reference only).
#[cfg(test)]
fn copy_part() -> bool {
    tests::COPY_PART.get()
}
#[cfg(not(test))]
fn copy_part() -> bool {
    false
}

fn fault(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

fn io(e: std::io::Error) -> Refusal {
    fault("stream-write", e.to_string())
}

/// #9486: the record of a public stream begun anew, `<world>/stream-anew` beside the spool: five lines, `n` (how many
/// times), `state`, `at` (the machine's clock, ms), `hides` ([`crate::closed::Closed::digest`] of the start that began
/// it) and `why` (the refusal of the stream set aside). Text an earlier build never reads, or reads without `hides`;
/// nothing in the stream or its recovery chain says a stream was begun anew.
pub const ANEW: &str = "stream-anew";
/// [`ANEW`]'s states: set aside and no generation yet; its first generation begun; recovered by a later start.
pub const ANEW_PENDING: &str = "pending";
pub const ANEW_BEGUN: &str = "begun";
pub const ANEW_RECOVERED: &str = "recovered";
/// A stream begun anew and not recovered by a start since is not set aside again within this long: what stops a
/// stream that is refused each time it is begun from being begun for ever (a day: one set kept a day at most).
pub const ANEW_AGAIN_MS: i64 = 24 * 3600 * 1000;
/// A world that writes no record this long (its own clock) after a stream begun anew has read its log begins the first
/// generation at the log's end ([`PublicWriter::caught_up`]).
pub const ANEW_STILL_US: Micros = 10_000_000;
/// The sets kept of the streams set aside: the first, and this many of the newest. A world whose stream is recovered
/// by one start and refused by the next makes a set each time; the ones between are removed as a new one is kept.
pub const ANEW_KEPT_NEWEST: usize = 2;

/// [`ANEW`] as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anew {
    pub n: u64,
    pub state: String,
    pub at_ms: i64,
    /// None in a record written before this line was.
    pub hides: Option<String>,
    pub why: String,
}

impl Anew {
    fn path(spool: &Path) -> PathBuf {
        spool.with_file_name(ANEW)
    }
    /// The record beside `spool`; none where no stream was begun anew, or the file is not one.
    pub fn read(spool: &Path) -> Option<Anew> {
        let text = fs::read_to_string(Self::path(spool)).ok()?;
        let of = |name: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))
                .map(str::to_owned)
        };
        Some(Anew {
            n: of("n")?.parse().ok()?,
            state: of("state")?,
            at_ms: of("at")?.parse().ok()?,
            hides: of("hides"),
            why: of("why")?,
        })
    }
    fn write(&self, spool: &Path) -> R<()> {
        let why = self.why.replace(['\n', '\r'], " ");
        let hides = self.hides.as_ref().map(|h| format!("hides {h}\n"));
        let text = format!(
            "n {}\nstate {}\nat {}\n{}why {why}\n",
            self.n,
            self.state,
            self.at_ms,
            hides.unwrap_or_default()
        );
        write_whole(&Self::path(spool), text.as_bytes())
    }
    /// The spool this one's stream was taken out of, kept beside the spool.
    pub fn aside(&self, spool: &Path) -> PathBuf {
        let mut aside = spool.as_os_str().to_owned();
        aside.push(format!(".aside-{}", self.n));
        PathBuf::from(aside)
    }
    /// The sets kept beside `spool`, by their number, in order.
    pub fn kept(spool: &Path) -> Vec<u64> {
        let Some(name) = spool.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return Vec::new();
        };
        let mut kept: Vec<u64> = spool
            .parent()
            .and_then(|p| fs::read_dir(p).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let file = e.file_name().to_string_lossy().into_owned();
                file.strip_prefix(&name)?
                    .strip_prefix(".aside-")?
                    .parse()
                    .ok()
            })
            .collect();
        kept.sort_unstable();
        kept
    }
    /// `health.json`'s `stream_anew`: the record, and which sets are kept beside `spool` (`kept`; the others, of the
    /// `n` there were, are removed: [`ANEW_KEPT_NEWEST`]).
    pub fn json(&self, spool: &Path) -> String {
        let kept: Vec<String> = Self::kept(spool).iter().map(u64::to_string).collect();
        let kept = kept.join(",");
        let why: String = self
            .why
            .chars()
            .map(|c| {
                if c == '"' || c == '\\' || c.is_control() {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        format!(
            "{{\"n\":{},\"state\":\"{}\",\"at_ms\":{},\"why\":\"{why}\",\"kept\":[{kept}]}}",
            self.n, self.state, self.at_ms
        )
    }
}

/// #9486: whether `e`, a start's refusal of the public stream's recovery chain, is one no later try cures: the chain
/// is not what this build writes (a format it does not read, a baseline or a state it works out otherwise), or it is
/// damaged. A store out of reach or a file that cannot be written is not: those are tried again.
pub fn cannot_continue(e: &Refusal) -> bool {
    matches!(
        e.name,
        "stream-recovery"
            | "stream-recovery-hash"
            | "public-stream-record"
            | "public-stream-format"
    )
}

/// #9486: sets aside a public stream this build cannot continue (`why`, its refusal), so the next
/// [`PublicWriter::open_spooled`] begins one anew. Nothing is deleted: the spool, which holds the refused chain, is
/// kept whole as `<spool>.aside-<n>` with the reason (`set-aside.txt`) and the pointer as it stood; the store keeps
/// the chain's objects, and its head is copied to `stream-set-aside/<stream>/<n>/head` before the new chain's first
/// head is put over it. The public pointer and the generations' files stay where they are until the new stream's
/// first generation: a build without this rule started meanwhile finds the store's copy of the chain, or a pointer
/// and no chain, and refuses as it refused before.
///
/// Refused (`stream-anew-again`) for a stream that was itself begun anew less than [`ANEW_AGAIN_MS`] ago and that no
/// start has recovered since: it is left as it is, with what was set aside before it. Not so when it was begun by a start
/// that hid other things than this one does (`hides`): it is refused for that, and the next one need not be. Safe to
/// repeat: a kill after any step leaves a record that says `pending`, which the next call takes up.
pub fn set_aside<S: ObjectStore>(
    spool: &Path,
    pointer: &Path,
    header: &Header,
    store: &S,
    why: &str,
    hides: &str,
    now_ms: i64,
) -> R<Anew> {
    let head = format!("stream-recovery/{}/head", id_of(header));
    let was = Anew::read(spool);
    let anew = match was {
        // Taken up again after a kill. Not where its set is already kept and the spool holds a chain once more: a
        // build without this rule ran between, and what it wrote is the stream refused now, a set of its own.
        Some(a)
            if a.state == ANEW_PENDING
                && !(a.aside(spool).exists() && spool.join(&head).is_file()) =>
        {
            let hides = Some(hides.to_owned());
            Anew { hides, ..a }
        }
        Some(a)
            if a.state == ANEW_BEGUN
                && now_ms.saturating_sub(a.at_ms) < ANEW_AGAIN_MS
                && a.hides.as_ref().is_none_or(|h| h == hides) =>
        {
            return Err(fault(
                "stream-anew-again",
                format!(
                    "the stream begun anew {} s ago (for: {}) is refused in its turn; nothing more is set aside for a day",
                    now_ms.saturating_sub(a.at_ms) / 1000,
                    a.why
                ),
            ));
        }
        // Above the record's number and above every set kept: the record may be gone (removed by hand) while sets
        // of earlier times stand, and a number never names two sets.
        was => Anew {
            n: was
                .map_or(0, |a| a.n)
                .max(Anew::kept(spool).last().copied().unwrap_or(0))
                .saturating_add(1),
            state: ANEW_PENDING.to_owned(),
            at_ms: now_ms,
            hides: Some(hides.to_owned()),
            why: why.to_owned(),
        },
    };
    anew.write(spool)?;
    let aside = anew.aside(spool);
    if spool.exists() && !aside.exists() {
        fs::rename(spool, &aside).map_err(io)?;
    }
    // The first set and the newest ones stay; the ones between go, so a world that is set aside again and again
    // never fills its disk. Best effort: one that cannot be removed now is tried at the next.
    let kept = Anew::kept(spool);
    let newest = kept.len().saturating_sub(ANEW_KEPT_NEWEST);
    // Never the set just made, whatever its number (the record may have been removed by hand and the count begun again).
    for n in kept.iter().take(newest).skip(1).filter(|n| **n != anew.n) {
        let mut old = spool.as_os_str().to_owned();
        old.push(format!(".aside-{n}"));
        let _ = fs::remove_dir_all(PathBuf::from(old));
    }
    if aside.is_dir() {
        // Best effort: what was refused and where the viewers were, beside the chain.
        let _ = fs::write(aside.join("set-aside.txt"), format!("{why}\n"));
        if !aside.join("pointer").exists() {
            let _ = fs::copy(pointer, aside.join("pointer"));
        }
    }
    if let Some(at_store) = store.get(&head)? {
        let kept = format!("stream-set-aside/{}/{}/head", id_of(header), anew.n);
        match store.put(&kept, &at_store.bytes, When::Absent) {
            Ok(_) => {}
            Err(e) if e.name == "precondition-failed" => {}
            Err(e) => return Err(e),
        }
    }
    Ok(anew)
}

// Source diagnostics name the bootstrap stage, never a device path. Required sources must not silently vanish.
fn source_io(stage: &'static str, error: std::io::Error) -> Refusal {
    let name = if error.kind() == std::io::ErrorKind::NotFound {
        "stream-source-missing"
    } else {
        "stream-source-io"
    };
    fault(name, format!("{stage}: {:?}", error.kind()))
}
fn source_invalid(stage: &'static str, error: Refusal) -> Refusal {
    fault("stream-source-invalid", format!("{stage}: {}", error.name))
}
/// Own the selected engine checkpoint bytes before its writer can prune files. CRC, hashes and the complete root
/// must still match the actual selected restore; neither a changed source nor a missing one is a fresh bootstrap.
pub fn capture_checkpoint(path: &Path, expected: &sim::checkpoint::Root) -> R<Vec<u8>> {
    let bytes = fs::read(path).map_err(|e| source_io("selected checkpoint bytes", e))?;
    let captured = sim::checkpoint::read_bytes(&bytes)
        .map_err(|e| source_invalid("selected checkpoint validation", e))?;
    if captured.root != *expected {
        return Err(fault(
            "stream-source-changed",
            "selected checkpoint root differs",
        ));
    }
    Ok(bytes)
}

/// Writes `bytes` to `path` under a temporary name, synced, then renames it (rule 4).
pub fn write_whole(path: &Path, bytes: &[u8]) -> R<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    whole_via(path, &PathBuf::from(tmp), bytes)
}

/// As [`write_whole`], for a text file (rule 10), under a temporary name of this write alone (W7, #2826): a removal's
/// purge and a writer may write one text file at once, each whole, the last rename standing, never one's bytes in
/// the other's file. A write killed midway leaves its own `.tmp` behind, which the origin never serves.
pub fn write_text(path: &Path, bytes: &[u8]) -> R<()> {
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    whole_via(path, &PathBuf::from(tmp), bytes)
}

/// As [`write_whole`], whole for every reader but not synced: only for what the next start writes again whatever a power
/// cut left of it.
pub fn write_unsynced(path: &Path, bytes: &[u8]) -> R<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, bytes).map_err(io)?;
    self::io::wrote(bytes.len());
    fs::rename(&tmp, path).map_err(io)
}

fn whole_via(path: &Path, tmp: &Path, bytes: &[u8]) -> R<()> {
    let mut f = fs::File::create(tmp).map_err(io)?;
    f.write_all(bytes).map_err(io)?;
    self::io::wrote(bytes.len());
    // Synced before the rename (B1-7): after a power cut the name holds the old bytes or the new, never a short file.
    self::io::sync(&f).map_err(io)?;
    drop(f);
    self::io::naming().map_err(io)?;
    fs::rename(tmp, path).map_err(io)
}

/// After a text file was written from `bytes` without the rows `list` names (rule 10, W7 #2826): while the store's
/// list has changed since, the file again with the list now. A removal after the last read finds the file there and
/// purges it itself (`worldd::removal`), so no removal lands between and is missed.
fn settle(store: &Store, path: &Path, bytes: &[u8], mut list: Redactions) -> R<()> {
    loop {
        let now = store.redactions();
        if now == list {
            return Ok(());
        }
        derive(path, purge_text(bytes, &now)?.as_deref().unwrap_or(bytes))?;
        list = now;
    }
}

/// Writes a text file derived from the store (rule 10): whole, unless the disk holds these bytes already.
fn derive(path: &Path, bytes: &[u8]) -> R<()> {
    if fs::read(path).is_ok_and(|on_disk| on_disk == bytes) {
        return Ok(());
    }
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(io)?;
    }
    write_text(path, bytes)
}

/// A text file (rule 10) without the rows of the references `redactions` names (W7, #2826), or `None` when it holds
/// none of them. A place name's row, keyed by its hash, is kept.
pub fn purge_text(bytes: &[u8], redactions: &Redactions) -> R<Option<Vec<u8>>> {
    let Value::Array(rows) = decode(bytes)
        .map_err(|e| fault("stream-words", e.to_string()))?
        .value
    else {
        return Err(fault("stream-words", "a text file is a list"));
    };
    let held = rows.len();
    let removed = |row: &Value| match row {
        Value::Array(p) => p
            .first()
            .and_then(|k| replica::effects::read_id(k).ok())
            .is_some_and(|r| redactions.contains(r)),
        _ => false,
    };
    let kept: Vec<Value> = rows.into_iter().filter(|row| !removed(row)).collect();
    if kept.len() == held {
        return Ok(None);
    }
    wire(Value::Array(kept)).map(Some)
}

// A stream observer has its own durable publication cursor. The canonical source copy validates WHOLE parts
// before any projection is exposed; the public copy never receives the source's private ledger.
use directoryd::directory::store::{Store as ObjectStore, When};
use replica::stream::public::{PublicPlayer, digest, project};
use replica::views::{Redactions, View};

use self::grounds::{Grounds, Rules, Sheets};
use crate::closed::{Closed, Inside};

/// The public projection of `tree` (#3948): with `closed`, what a closed container holds is left out, its links and
/// its timers with it, as a Soul's copy leaves it out (#3915; `closed`), and with its `true` also what names it in a
/// field of a node in the open (#9226: an activity's member, a crew's load). Without, the projection as before.
///
/// With `keeps`, each node is without the fields its kind keeps to some ([`Inside::unkept`]): the public is nobody.
///
/// The tiles of `grounds` are given as sheets (#10197).
fn shown(
    header: &Header,
    closed: Option<(&Closed, bool)>,
    keeps: Option<&Inside>,
    grounds: &std::cell::RefCell<Grounds>,
    tree: &replica::tree::Tree,
) -> R<Value> {
    let rules = Rules {
        closed: closed.map(|(c, _)| c),
        keeps,
    };
    let mut state = tree.to_state_with(&grounds.borrow_mut().given(rules, tree)?);
    if let Some(k) = keeps.filter(|k| !k.keeps_none()) {
        for n in state.nodes.values_mut() {
            k.unkept(n.kind.as_str(), &mut n.fields);
        }
    }
    let hidden = closed.map(|(c, _)| c.hidden(tree)).unwrap_or_default();
    leave_out(&mut state, &hidden);
    if !hidden.is_empty() && closed.is_some_and(|(_, unnames)| unnames) {
        for n in state.nodes.values_mut() {
            unname(&mut n.fields, &|id| hidden.contains(&id));
        }
    }
    // A node the public state cannot hold (a kind it cannot check, a frame or pose it cannot read) is left out and
    // logged by name, never the stream stopped for every viewer (C5). Leaving one out can leave out another (a
    // definition), so until none is left.
    loop {
        let bad = replica::stream::public::unplaceable(header, &state);
        if bad.is_empty() {
            break;
        }
        for (id, e) in &bad {
            left_out(*id, e);
        }
        leave_out(&mut state, &bad.into_iter().map(|(id, _)| id).collect());
    }
    project(header, &state)
}

/// What a generation begun now from `tree` starts with: the grounds it gives as sheets, and the public state.
fn begun_from(
    header: &Header,
    closed: &Closed,
    inside: &Inside,
    tree: &replica::tree::Tree,
) -> R<(std::cell::RefCell<Grounds>, Value)> {
    let keeps = keeps_new().then_some(inside);
    let rules = Rules {
        closed: Some(closed),
        keeps,
    };
    let grounds = Grounds::begin(header, rules, tree);
    let closed = Some((closed, unnames_new()));
    let state = shown(header, closed, keeps, &grounds, tree)?;
    Ok((grounds, state))
}

/// `state` without `ids`, the links with an end in them and their timers.
fn leave_out(state: &mut replica::effects::State, ids: &std::collections::BTreeSet<Id>) {
    if ids.is_empty() {
        return;
    }
    state.nodes.retain(|id, _| !ids.contains(id));
    state
        .links
        .retain(|_, l| !l.ends.iter().any(|e| ids.contains(e)));
    state.timers.retain(|_, t| !ids.contains(&t.node));
}

/// Whether an entry is what a creator's own intent did, or their undo or redo ([`replica::edit::reverses`]: its cause is
/// the edit it takes back), not what followed from it.
fn by_a_creator(e: &Effect) -> bool {
    matches!(
        (e.envelope.cause, e.envelope.actor),
        (
            replica::effects::Cause::Intent(_),
            replica::effects::Actor::Creator(_)
        )
    ) || replica::edit::reverses(e).is_some()
}

/// A node's `fields` without what is `hidden` (#9226, [`replica::unnamed`]); untouched when they name none.
fn unname(fields: &mut BTreeMap<u64, Value>, hidden: &impl Fn(Id) -> bool) {
    if fields.values().any(|v| replica::unnamed::names(v, hidden)) {
        *fields = replica::unnamed::fields(fields, hidden);
    }
}

/// Logs a node the public stream leaves out, once per node a process (C5).
fn left_out(id: Id, e: &Refusal) {
    static LOGGED: std::sync::Mutex<std::collections::BTreeSet<Id>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    if LOGGED.lock().is_ok_and(|mut l| l.insert(id)) {
        eprintln!(
            "worldd: the public stream leaves out {}: {} ({})",
            replica::world_model::show(id),
            e.name,
            e.detail
        );
    }
}

/// The public place names a value's public nodes reference (#3574), under #3571's rule: a node of the public
/// audience whose name reference (its field 4, import-eden's 32-byte hash) is in the importer's dictionary with words
/// of exactly that hash. A node is one in the state layout (kind 1, audience 4, fields 5), as a baseline holds it, or
/// a create in a part's records (change 1, kind 3, audience 5, fields 6). Rows go after the K16 words in a text file
/// as `[hash, words]`, in hash order, each once; a node of any other audience, or a hash the dictionary's words do
/// not match, adds nothing.
fn public_names(
    value: &Value,
    names: &crate::views::names::PublicNames,
) -> BTreeMap<[u8; 32], Vec<u8>> {
    fn walk(
        v: &Value,
        names: &crate::views::names::PublicNames,
        out: &mut BTreeMap<[u8; 32], Vec<u8>>,
    ) {
        match v {
            Value::Map(m) => {
                let public = |k| matches!(m.get(&k), Some(Value::Map(a)) if a.len() == 1 && a.get(&1) == Some(&Value::Uint(1)));
                let node = matches!(m.get(&1), Some(Value::Text(_))) && public(4);
                let create = m.get(&1) == Some(&Value::Uint(1))
                    && matches!(m.get(&3), Some(Value::Text(_)))
                    && public(5);
                let fields = match (node, create) {
                    (true, _) => m.get(&5),
                    (_, true) => m.get(&6),
                    _ => None,
                };
                if let Some(Value::Map(fields)) = fields
                    && let Some(Value::Bytes(r)) = fields.get(&4)
                    && let Ok(key) = <[u8; 32]>::try_from(r.as_slice())
                    && let Some(text) = names
                        .get(&key)
                        .filter(|t| replica::ids::sha256(t.as_bytes()) == key)
                {
                    out.insert(key, text.as_bytes().to_vec());
                }
                m.values().for_each(|x| walk(x, names, out));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, names, out)),
            _ => {}
        }
    }
    let mut out = BTreeMap::new();
    walk(value, names, &mut out);
    out
}

/// Public baseline stream plus exact immutable recovery records in the world's existing Store.
/// The caller owns this off-clock follower; no engine acknowledgement or checkpoint policy changes.
pub struct PublicWriter<S> {
    store: S,
    prefix: String,
    dir: PathBuf,
    root: PathBuf,
    header: Header,
    canonical: Replica,
    player: PublicPlayer,
    /// The current generation's baseline as the writer reads it once written (#6012): its SHA-256, the generation's
    /// id, and its format ([`baseline_identity`]). Its bytes are in its file and the recovery seed, not held here.
    baseline_id: ([u8; 32], Option<u64>),
    /// In tests only, a copy of the baseline's bytes ([`PublicWriter::set_baseline`] writes it), which they compare
    /// with the files.
    #[cfg(test)]
    baseline: Vec<u8>,
    seed: Vec<u8>,
    head: Option<Vec<u8>>,
    etag: Option<String>,
    cursor: u64,
    chunk_start: u64,
    chunks: Vec<Vec<u8>>,
    records: Vec<Value>,
    /// While a restart replays a part already published (#6010): each record's public entries are checked as when it
    /// was made and dropped, as the part's end would clear them.
    replaying: bool,
    duplicates: Vec<(u64, Id)>,
    changes: BTreeMap<Id, u64>,
    view: View,
    window: Option<i64>,
    last_to: Option<i64>,
    text: Option<Arc<Store>>,
    names: Option<Arc<crate::views::names::PublicNames>>,
    clock_seed: Option<Mapping>,
    migration_cut: Option<u64>,
    migration_state: Option<Value>,
    legacy: Option<(u64, u64, Vec<u8>)>,
    /// The generation this one took over from (#3825): `(old generation id, public version, its next part, digest)`.
    handoff: Option<(Vec<u8>, u64, u64, Vec<u8>)>,
    /// The recovery object holding the current generation's `baseline.text` (#3825).
    baseline_text: Vec<u8>,
    /// After how many parts a generation closes and the next starts from a fresh baseline (#3825; 0: never).
    /// Read from `SOULS_STREAM_GENERATION_PARTS` at open; the boundary is a part count, so a restart cuts at the same
    /// place. A rollover is recorded in the recovery chain, so a restart with another setting replays it exactly.
    pub generation_parts: u64,
    /// How long a generation older than the previous one is kept after its last file was written (#3825), so a live
    /// viewer can drain it. `SOULS_STREAM_PRUNE_GRACE_S`, default [`PRUNE_GRACE`].
    pub prune_grace: Duration,
    force_remainder: bool,
    /// Every recovery object the current generation's chain names (#3833): never deleted.
    live: std::collections::BTreeSet<Vec<u8>>,
    /// The records of the generations before this one still in the recovery store, newest first (#3833):
    /// `(record hash, when that generation closed, wall µs)`.
    closed: Vec<(Vec<u8>, i64)>,
    /// Recovery-store keys waiting to be deleted, a few after each part (#3833); none once the store refused one.
    deletes: std::collections::VecDeque<String>,
    deleting: bool,
    /// Off: every cut works out the public state whole (the reference the incremental cut is compared with, #3799).
    pub incremental: bool,
    /// Whether the open cut holds anything but motion and fields set on nodes; else the nodes it set (#3799).
    structural: bool,
    touched: std::collections::BTreeSet<Id>,
    /// The nodes the open cut made (T-late): the only rows a cut by rows may add.
    made: std::collections::BTreeSet<Id>,
    /// The timers the open cut set or cleared (#3799).
    timers: std::collections::BTreeSet<Id>,
    /// The links the open cut made or ended, the transfers it began and the nodes they moved, with what is under
    /// them (#4192): a take or a sit, a leave and its arrive in the same cut, changes only these rows.
    links: std::collections::BTreeSet<Id>,
    left: std::collections::BTreeSet<Id>,
    moved: std::collections::BTreeSet<Id>,
    /// The nodes the open cut's removes took out, each with what was under it, read before each part applied: their
    /// rows go, and the links and timers that went with them are among `links` and `timers` (a gesture's end).
    gone: std::collections::BTreeSet<Id>,
    /// Those of `gone` that were in a closed container: a field that names one is as it was written from then (#9226).
    gone_hidden: std::collections::BTreeSet<Id>,
    /// The nodes the open cut's creators' edits changed, made or took out, and whether the newest record held such an
    /// edit ([`early`]).
    edited: std::collections::BTreeSet<Id>,
    edit_came: bool,
    /// Whether the open cut's edits were told early: what a later one takes back is then told too.
    told_early: bool,
    early: early::Early,
    /// Cuts worked out whole since the writer opened (#4192).
    pub whole_cuts: u64,
    /// The references each node row of the published state holds, and those of the rest of it (#3799).
    /// Kept with the version of the state they are of.
    #[allow(clippy::type_complexity)]
    refs: Option<(
        u64,
        BTreeMap<Id, std::collections::BTreeSet<Id>>,
        std::collections::BTreeSet<Id>,
    )>,
    /// #7986: the references of the published state whose words a reader of this generation already holds, from its
    /// baseline's text or a part's since: a part's text holds the words of the others only. `None` (a writer reopened
    /// mid-generation) until a part writes the whole table again.
    held: Option<std::collections::BTreeSet<Id>>,
    /// #7986: the redaction list's entries ([`Store::list_entries`]) when `held` was worked out. A list changed since,
    /// even by a hide and its restore with no part between, makes `held` unknown: a reader may have lost words a
    /// purge took out of the files, so the next part writes the whole table again.
    held_at: Option<usize>,
    /// The entries the last part's words were worked out at, for `held_at` once the part is written.
    cut_at: Option<usize>,
    /// Where [`PublicWriter::idle`] last found the published state equal to the source's: the source's version and
    /// the published version and part count then (#3603). While all three stand nothing new can be public, so the
    /// whole tree is not projected again: on full Eden one projection is about 170 ms, and idle runs every 20 ms.
    still_at: Option<(u64, u64, u64)>,
    /// What keeps a still world's pointer from moving on, said once it has for [`HELD_SAY_US`] (#9104).
    held_back: HeldBack,
    /// The world time the joint activities were last counted at (#6808, [`PublicWriter::activities`]).
    counted_at: Option<Micros>,
    /// While [`PublicWriter::sleep`] writes its pointer: the next due change's world time, or none (#2731).
    asleep: Option<Option<Micros>>,
    /// The world time a still world's pointer was last brought up to (its quiet time, or the newest part's end), so
    /// [`PublicWriter::idle`] writes it every [`PUBLIC_QUIET_EVERY_US`] (rule 11), not each 20 ms.
    quiet_from: Option<Micros>,
    /// #6893: the world time every record before which the stream has taken ([`PublicWriter::reached`]), when the
    /// world says so. An idle never cuts a stretch or says the world is still past it: on a loaded machine the clock's
    /// records reach the stream later than [`SETTLE_US`], and a stretch cut by the clock alone was followed by a second
    /// part for the same half second, its records in time the pointer had already called still.
    reached: Option<Micros>,
    /// The wall time, ms, at which the newest world time the pointer last published (its newest part's end, or the
    /// quiet time it is still up to) fell, by that pointer's own anchor; `i64::MIN` before the first. How far a viewer
    /// is behind the world is the wall time now less this (`stream_behind_ms` in `health.json`).
    /// Shared with the part writer's thread ([`PublicWriter::write_beside`]), which sets it once the pointer is named.
    shown_wall_ms: Arc<std::sync::atomic::AtomicI64>,
    /// How late each part was named (#8091): the process's count, or a test's own.
    named: Arc<crate::measures::Named>,
    /// Beside ([`PublicWriter::write_beside`]): the part writer's thread, which writes, syncs and names what this one
    /// cuts, in the order cut. None: written here, in turn, as before.
    files: Option<FilesThread>,
    /// A part was played into the published state and its files were not all written (a refused write, #2803
    /// follow-up): the writer's memory is ahead of the disk, so it writes nothing more (`stream-write`).
    broken: bool,
    /// The world's closed kinds (#3948) and the containers and things it follows them by, for the entries.
    closed_kinds: Closed,
    /// The grounds this generation gives as sheets (#10197).
    grounds: std::cell::RefCell<Grounds>,
    inside: Inside,
    /// Whether this generation keeps what closed containers hold out (#3948): its recovery seed's field 17. A stream
    /// begun before keeps it all until its next generation ([`PublicWriter::rollover`]).
    hides: bool,
    /// Whether this generation leaves what one holds out of the fields that name it too (#9226): one begun before keeps
    /// its rule until the next, as for `hides`. In the seed, both are field 17: 1 `hides`, 2 both.
    unnames: bool,
    /// Whether this generation leaves out the fields a kind keeps to some, from its state and its entries: its seed's
    /// field 18, a key of its own so that a build from before, which reads 17 alone, hides what it hid. One begun
    /// before keeps its rule until the next, as for `hides`.
    keeps: bool,
    /// R15: the recovery chain written here first and backed up to the store behind the stream ([`backup`]); none:
    /// written to the store before each part is published, as before.
    spool: Option<backup::Spool>,
    /// R15: after a recovery from the store alone, the next cut is a fresh generation, once the source cursor has
    /// passed `fresh_at`, the cursor recovered ([`PublicWriter::fresh_generation`]).
    fresh: bool,
    fresh_at: u64,
    /// #9486: begun anew and no generation yet ([`set_aside`]). Until the source passes `fresh_at` (the log's end, once
    /// [`PublicWriter::caught_up`] says it is read) nothing is published: no part, no pointer, no head.
    anew: Option<AnewPending>,
    /// A part refused part way through on the writer's own tree (0.136): every later record is refused with it.
    poisoned: Option<Refusal>,
}
/// [`PublicWriter::anew`].
struct AnewPending {
    /// The spool, which [`ANEW`] is beside.
    spool: PathBuf,
    /// Where the source began: a reopen needs the log from here until the first generation holds it.
    from: u64,
    /// The world's clock when the log's end was reached with nothing more to take.
    still_from: Option<Micros>,
    /// The cursor at which a part was found under the address the log's end would give (said once): not worked out
    /// again until the source moves.
    taken_at: Option<u64>,
}

use std::collections::BTreeMap;
/// What the public view reads of the source just before one entry (#3667): the parent chains of the nodes the entry
/// names, removes or sends away, and the one transfer it names, taken from the tree before the entry applies. The
/// writer's view is the full public view of the zone (checked at open), whose step reads nothing else before an entry.
struct Before {
    parents: BTreeMap<Id, Option<Id>>,
    flight: Option<(Id, replica::effects::Flight)>,
}

impl Before {
    fn of(tree: &replica::tree::Tree, entry: &Effect) -> Before {
        use replica::effects::TransferRec;
        use replica::views::Read as _;
        let mut parents = BTreeMap::new();
        let mut chain = |node: Id| {
            let mut at = Some(node);
            for _ in 0..=replica::world_model::DEPTH_LIMIT {
                let Some(n) = at else { break };
                if parents.contains_key(&n) {
                    break;
                }
                let Some(parent) = tree.parent_of(n) else {
                    break;
                };
                parents.insert(n, parent);
                at = parent;
            }
        };
        chain(entry.envelope.node);
        let transfer = match &entry.body {
            Body::Changes(cs) => {
                for c in cs {
                    if let Change::Remove { node } = &c.change {
                        chain(*node);
                    }
                }
                None
            }
            Body::Transfer(TransferRec::Leave { transfer, node, .. }) => {
                chain(*node);
                Some(*transfer)
            }
            Body::Transfer(
                TransferRec::Arrive { transfer, .. }
                | TransferRec::Return { transfer, .. }
                | TransferRec::Settle { transfer },
            ) => Some(*transfer),
            _ => None,
        };
        let flight = transfer.and_then(|t| tree.flight(t).map(|f| (t, f)));
        Before { parents, flight }
    }
}

impl replica::views::Read for Before {
    fn parent_of(&self, node: Id) -> Option<Option<Id>> {
        self.parents.get(&node).copied()
    }

    fn flight(&self, transfer: Id) -> Option<std::borrow::Cow<'_, replica::effects::Flight>> {
        self.flight
            .as_ref()
            .filter(|(t, _)| *t == transfer)
            .map(|(_, f)| std::borrow::Cow::Borrowed(f))
    }

    fn live(&self, _: Audience, _: Id) -> u64 {
        unreachable!("the public writer's full view counts nothing before an entry")
    }
}

fn stream_effect(header: &Header, value: Value) -> R<Effect> {
    let bytes = wire(Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(vec![value])),
    ])))?;
    Part::read(&bytes)?
        .effects
        .pop()
        .ok_or_else(|| fault("stream-frame", "missing effect"))
}
/// A public record's sequence and world time (its envelope's fields 1 and 2), read in place (#5282): [`stream_effect`]
/// encodes the record, reads it back whole and checks its names, a part of the stream's core at 1,000 agents for two
/// numbers. A record whose two fields are not plain integers is read whole, refused as before. Every record is still
/// read whole, names checked, when the writer's player plays its part, before any of its files is named.
fn seq_at(header: &Header, record: &Value) -> R<(u64, i64)> {
    if let Value::Map(m) = record
        && let Some(Value::Uint(seq)) = m.get(&1)
        && let Some(at) = match m.get(&2) {
            Some(Value::Uint(n)) => i64::try_from(*n).ok(),
            Some(Value::Nint(n)) => i64::try_from(*n).ok().map(|n| -1 - n),
            _ => None,
        }
    {
        // A debug build (the tests) still reads it whole and checks the two agree.
        debug_assert!(
            stream_effect(header, record.clone())
                .is_ok_and(|e| (e.envelope.sequence, e.envelope.at) == (*seq, at))
        );
        return Ok((*seq, at));
    }
    let e = stream_effect(header, record.clone())?;
    Ok((e.envelope.sequence, e.envelope.at))
}
/// Adds every reference in `v` to `out`: the set `replica::audience::references` finds, read in place (#5282). That
/// walk rebuilds a copy of the value it reads, and the words of each part read the whole public state's references.
fn refs_into(v: &Value, out: &mut std::collections::BTreeSet<Id>) {
    let mut todo = vec![v];
    while let Some(v) = todo.pop() {
        if let Some(r) = replica::audience::reference(v) {
            out.insert(r);
            continue;
        }
        match v {
            Value::Array(a) => todo.extend(a.iter()),
            Value::Map(m) => todo.extend(m.values()),
            _ => {}
        }
    }
}
fn refs_of(v: &Value) -> std::collections::BTreeSet<Id> {
    let mut out = std::collections::BTreeSet::new();
    refs_into(v, &mut out);
    out
}
fn int(n: i64) -> Value {
    u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
}
/// A baseline's SHA-256, its generation's id, and its format (a viewer crosses between generations only when the
/// two name the same): all the writer reads of it once it is written (#6012).
fn baseline_identity(bytes: &[u8]) -> ([u8; 32], Option<u64>) {
    (
        replica::ids::sha256(bytes),
        replica::stream::public::baseline_format(bytes),
    )
}
/// Whether the published state is the projection `current` but for its version (field 1), as the state with
/// `current`'s version put in compares: read in place, never copied (#6012; a copy was 49 MB on Eden content).
fn same_but_version(published: &Value, current: &Value) -> bool {
    match (published, current) {
        (Value::Map(a), Value::Map(b)) => {
            b.contains_key(&1)
                && a.len() - usize::from(a.contains_key(&1)) + 1 == b.len()
                && a.iter().all(|(k, v)| *k == 1 || b.get(k) == Some(v))
        }
        _ => published == current,
    }
}
/// What a new generation is made of ([`PublicWriter::make`]).
struct Made {
    baseline: Vec<u8>,
    /// The baseline's text, and the references a reader of it holds.
    words: (Vec<u8>, std::collections::BTreeSet<Id>),
    /// The published state's digest, worked out from the state itself.
    digest: Vec<u8>,
    /// The writer's copy as a checkpoint's records: the seed's field 10.
    tree: Value,
}
/// A tree as a checkpoint's records, `{1: [[audience, state hash], ...], 2: [[hash, record], ...]}`: field 10 of a
/// generation's seed.
fn sealed(tree: &replica::tree::Tree) -> R<Value> {
    let sealed = tree.seal_whole()?;
    let audience = |a: Audience| match a {
        Audience::Everyone => Value::Map(BTreeMap::from([(1, Value::Uint(1))])),
        Audience::Of(id) => Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, id.to_value())])),
    };
    Ok(Value::Map(BTreeMap::from([
        (
            1,
            Value::Array(
                sealed
                    .audiences
                    .iter()
                    .map(|(a, h, _)| Value::Array(vec![audience(*a), Value::Bytes(h.to_bytes())]))
                    .collect(),
            ),
        ),
        (
            2,
            Value::Array(
                sealed
                    .audiences
                    .into_iter()
                    .map(|(_, h, b)| (h, b))
                    .chain(sealed.nodes)
                    .map(|(h, b)| Value::Array(vec![Value::Bytes(h.to_bytes()), Value::Bytes(b)]))
                    .collect(),
            ),
        ),
    ])))
}
fn wire(v: Value) -> R<Vec<u8>> {
    encode(&v).map_err(|e| fault("encoding", e.to_string()))
}
fn object_map(bytes: &[u8]) -> R<BTreeMap<u64, Value>> {
    match decode(bytes)
        .map_err(|e| fault("stream-recovery", e.to_string()))?
        .value
    {
        Value::Map(m) => Ok(m),
        _ => Err(fault("stream-recovery", "expected map")),
    }
}
fn obj_bytes(m: &BTreeMap<u64, Value>, k: u64) -> R<Vec<u8>> {
    match m.get(&k) {
        Some(Value::Bytes(b)) => Ok(b.clone()),
        _ => Err(fault("stream-recovery", "missing object bytes")),
    }
}
/// [`obj_bytes`], moved out of `m` (#6010).
fn take_bytes(m: &mut BTreeMap<u64, Value>, k: u64) -> R<Vec<u8>> {
    match m.remove(&k) {
        Some(Value::Bytes(b)) => Ok(b),
        _ => Err(fault("stream-recovery", "missing object bytes")),
    }
}
fn obj_uint(m: &BTreeMap<u64, Value>, k: u64) -> R<u64> {
    match m.get(&k) {
        Some(Value::Uint(n)) => Ok(*n),
        _ => Err(fault("stream-recovery", "missing object integer")),
    }
}
fn id_of(header: &Header) -> String {
    format!(
        "{}/{}-{}/{}",
        replica::encode::to_hex(&header.lineage.0),
        replica::encode::to_hex(&header.zone.scope().0),
        header.zone.counter(),
        header.epoch
    )
}
/// Writes `bytes` under `path` once (rule 4): whole and synced under `<name>.tmp`, then linked to its name, which fails
/// if the name exists. A writer killed mid-write leaves only its `.tmp`, which the next write of that name replaces; a
/// file under a final name is always whole. A name already written must hold the same bytes.
/// A write, or a step of a new generation ([`PublicWriter::make`]), the public writer runs beside its own on a scoped
/// thread, or here, in turn, when the OS makes no thread: a refused thread costs only the overlap, as the writes were
/// before, never the stream (`Scope::spawn` would panic the writer's thread outside its refusals, and its health would
/// still say serving).
enum Beside<'scope, T> {
    Thread(std::thread::ScopedJoinHandle<'scope, R<T>>),
    Here(R<T>),
}

fn beside<'scope, T: Send + 'scope>(
    s: &'scope std::thread::Scope<'scope, '_>,
    write: impl Fn() -> R<T> + Send + Copy + 'scope,
) -> Beside<'scope, T> {
    #[cfg(test)]
    if tests::NO_THREADS.get() {
        return Beside::Here(write());
    }
    #[cfg(test)]
    let panics = tests::PANICS.take();
    let kind = self::io::kind();
    #[cfg(test)]
    let held = self::io::HELD.with_borrow(Clone::clone);
    match std::thread::Builder::new().spawn_scoped(s, move || {
        #[cfg(test)]
        assert!(!panics, "a step a test makes panic");
        #[cfg(test)]
        self::io::HELD.set(held);
        self::io::set_kind(kind);
        write()
    }) {
        Ok(h) => Beside::Thread(h),
        Err(_) => Beside::Here(write()),
    }
}

impl<T> Beside<'_, T> {
    /// The write's outcome; a panic on its thread is a refused write (`stream-write`).
    fn join(self, panicked: &'static str) -> R<T> {
        match self {
            Beside::Thread(h) => h
                .join()
                .unwrap_or_else(|_| Err(fault("stream-write", panicked))),
            Beside::Here(done) => done,
        }
    }
}

fn immutable(path: &Path, bytes: &[u8]) -> R<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(io)?;
    }
    let same = |path: &Path| same_bytes(path, bytes);
    if path.exists() {
        return same(path);
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let written = fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(bytes)?;
        self::io::wrote(bytes.len());
        self::io::sync(&f)
    });
    if let Err(e) = written.and_then(|()| self::io::naming()) {
        let _ = fs::remove_file(&tmp);
        return Err(io(e));
    }
    let linked = fs::hard_link(&tmp, path);
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => same(path),
        Err(e) => Err(io(e)),
    }
}

/// Whether `path` is a plain file holding `bytes`: an immutable file already there (`stream-immutable` if not).
fn same_bytes(path: &Path, bytes: &[u8]) -> R<()> {
    let meta = fs::symlink_metadata(path).map_err(io)?;
    if !meta.is_file() || meta.file_type().is_symlink() || fs::read(path).map_err(io)? != bytes {
        return Err(fault("stream-immutable", "existing bytes differ"));
    }
    Ok(())
}

/// One part's files (#2803 follow-up): each written under its temporary name with no sync, then all synced together,
/// the stream's thread waiting once ([`Group::sync`]), then named in the order they were added ([`Group::name`]), the
/// last ([`Group::last`], the pointer) on its own ([`Group::name_last`]). So every file is still synced before its
/// name (B1-7) and named after the files it names, as [`write_whole`] and [`immutable`] each do one at a time. What is
/// not named when the group is dropped (a refused write) leaves no temporary file.
#[derive(Default)]
struct Group<'a> {
    files: Vec<Pending<'a>>,
    last: Option<Pending<'a>>,
}

struct Pending<'a> {
    tmp: PathBuf,
    path: PathBuf,
    file: Option<fs::File>,
    /// Set once its bytes are on the disk ([`Group::sync`]): without it the file gets no name.
    synced: bool,
    /// An immutable file's bytes: linked to its name, which may only ever hold them ([`immutable`]). None: renamed
    /// over its name ([`write_whole`]).
    immutable: Option<&'a [u8]>,
}

/// The names the groups written together will take ([`Disk::together`]), and how many of them take each: none is on the
/// disk yet, so what a later group would find there is looked up here.
type Taking = std::collections::BTreeMap<PathBuf, u32>;

impl<'a> Group<'a> {
    /// `bytes` under a temporary name of their own: `<name>.tmp`, or `<name>.<n>.tmp` for the `n`th other group written
    /// with this one that goes over the same name (the head, the pointer).
    fn written(
        path: &Path,
        bytes: &[u8],
        immutable: Option<&'a [u8]>,
        taking: &mut Taking,
    ) -> R<Pending<'a>> {
        let n = taking.entry(path.to_owned()).or_default();
        let mut tmp = path.as_os_str().to_owned();
        if *n > 0 {
            tmp.push(format!(".{n}"));
        }
        *n += 1;
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        match self::io::write(&tmp, bytes) {
            Ok(f) => {
                self::io::wrote(bytes.len());
                Ok(Pending {
                    tmp,
                    path: path.to_owned(),
                    file: Some(f),
                    synced: false,
                    immutable,
                })
            }
            Err(e) => {
                self::io::discard(&tmp);
                Err(io(e))
            }
        }
    }
    /// `bytes` to go whole over `path`, as [`write_whole`].
    fn whole(&mut self, path: &Path, bytes: &[u8], taking: &mut Taking) -> R<()> {
        self.files.push(Self::written(path, bytes, None, taking)?);
        Ok(())
    }
    /// The immutable file `path`, as [`immutable`]: one already there must hold `bytes`, and is not written again.
    fn immutable(&mut self, path: &Path, bytes: &'a [u8], taking: &mut Taking) -> R<()> {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).map_err(io)?;
        }
        if path.exists() {
            return same_bytes(path, bytes);
        }
        // One written with this group and not named yet: this one finds it there at its own naming, and compares then.
        self.files
            .push(Self::written(path, bytes, Some(bytes), taking)?);
        Ok(())
    }
    /// `bytes` to go whole over `path` after every other file of the group is named.
    fn last(&mut self, path: &Path, bytes: &[u8], taking: &mut Taking) -> R<()> {
        self.last = Some(Self::written(path, bytes, None, taking)?);
        Ok(())
    }
    /// Every file of `groups` synced, on threads beside this one. A thread a file up to [`SYNC_THREADS`]: one wait; past
    /// it each takes the next when it is done, most often one the disk wrote with the last. On a Mac the drive is then
    /// asked once, for all of them, to write out what it still holds ([`io::flush`]).
    fn sync(groups: &mut [Group<'_>]) -> R<()> {
        let files: Vec<&fs::File> = groups
            .iter()
            .flat_map(|g| g.files.iter().chain(&g.last))
            .filter_map(|p| p.file.as_ref())
            .collect();
        let Some((first, rest)) = files.split_first() else {
            return Ok(());
        };
        self::io::syncing().map_err(io)?;
        let next = std::sync::atomic::AtomicUsize::new(0);
        let next = &next;
        self::io::stage(|| {
            std::thread::scope(|s| {
                let others: Vec<_> = (0..rest.len().min(SYNC_THREADS))
                    .map(|_| {
                        beside(s, move || {
                            while let Some(f) = rest.get(next.fetch_add(1, Ordering::Relaxed)) {
                                self::io::sync_one(f).map_err(io)?;
                            }
                            Ok(())
                        })
                    })
                    .collect();
                let mut done = self::io::sync_one(first).map_err(io);
                for h in others {
                    done = done.and(h.join("a file's sync panicked"));
                }
                done
            })?;
            self::io::flush(&files).map_err(io)
        })?;
        for p in groups
            .iter_mut()
            .flat_map(|g| g.files.iter_mut().chain(&mut g.last))
        {
            p.synced = true;
        }
        Ok(())
    }
    fn name_one(p: Pending<'_>) -> R<()> {
        drop(p.file);
        if !p.synced {
            self::io::discard(&p.tmp);
            return Err(fault(
                "stream-write",
                "a file was to be named before it was synced",
            ));
        }
        if let Err(e) = self::io::naming() {
            self::io::discard(&p.tmp);
            return Err(io(e));
        }
        match p.immutable {
            None => fs::rename(&p.tmp, &p.path).map_err(|e| {
                let _ = fs::remove_file(&p.tmp);
                io(e)
            }),
            Some(bytes) => {
                let linked = fs::hard_link(&p.tmp, &p.path);
                let _ = fs::remove_file(&p.tmp);
                match linked {
                    Ok(()) => Ok(()),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                        same_bytes(&p.path, bytes)
                    }
                    Err(e) => Err(io(e)),
                }
            }
        }
    }
    /// The files named, in the order they were added; the last is kept for [`Group::name_last`].
    fn name(&mut self) -> R<()> {
        while !self.files.is_empty() {
            Self::name_one(self.files.remove(0))?;
        }
        Ok(())
    }
    fn name_last(&mut self) -> R<()> {
        self.last.take().map_or(Ok(()), Self::name_one)
    }
}

impl Drop for Group<'_> {
    fn drop(&mut self) {
        for p in self.files.drain(..).chain(self.last.take()) {
            self::io::discard(&p.tmp);
        }
    }
}

/// The steps the part writer's thread may have waiting at most ([`PublicWriter::write_beside`]): past it, the stream's
/// thread waits to hand it the next, so the writer's memory is bounded (a part is a few hundred KB, a rollover's
/// baseline and seed tens of MB) and a disk slower than the stream holds the stream back as before, never drops a part.
/// What waits is in `health.json` (`stream_files`).
pub const FILES_WINDOW: usize = 64;
/// The most steps the part writer's thread writes together ([`Disk::together`]): eight seconds of parts, as many as waited
/// behind one wait on the build machine at its busiest (#8092). It takes those already waiting and never waits for more
/// to come. The first of them is named once all are synced, so a part waits for the files of up to fifteen steps after
/// it, each no larger than [`LARGE`]. They are counted in [`FILES_WINDOW`], so what the writer holds at most is as before.
const TOGETHER: usize = 16;
/// Bytes past which a step is large: a new generation's seed and baseline (tens of MB in a big world), never a usual
/// part. A part is not written together with a large step after it: it would be named only once that is on the disk.
const LARGE: u64 = 1 << 20;
/// The most threads that sync files beside the part writer's own ([`Group::sync`]): with that one, half the files that
/// [`TOGETHER`] steps write, seven or eight a step. A disk writes in one go what it is asked for at the same time, and
/// only then what it is asked for after: with 31 a full group waited for a slow disk four times over, now twice (#10970).
/// Not more: the worlds of a machine share its disk, so all are behind at the same moment, and they share one limit of
/// threads, so what one world takes, the others don't have. A fixed number, since a world that asked how many are free
/// would be told the same as all the others at that moment. Where a thread cannot be had, the files wait in turn.
const SYNC_THREADS: usize = 63;

/// One step of the public stream's disk writes, in the order the stream's thread made it: done by the part writer's
/// thread ([`PublicWriter::write_beside`]), those that wait together ([`Disk::together`]), or here, at once, when there is
/// none. Either way the disk
/// is written in the same order, so a stop or a crash at any moment leaves on it a prefix of these steps, as a writer
/// killed in its own thread did before.
enum Op {
    /// A part's files ([`PartFiles`]).
    Part(Box<PartFiles>),
    /// A recovery object to the spool, written whole once ([`backup::Spool::object`]): a rollover's.
    Object(String, Vec<u8>),
    /// The chain's head to the spool, then the backup told ([`backup::Spool::head`]): a rollover's.
    Head(String, Vec<u8>),
    /// After a rollover's head: the new chain handed to the clean-up, and the old generations' records it may delete
    /// ([`backup::Spool::live`], [`backup::Spool::prune`]). After the head, so the clean-up never deletes while the
    /// spool's head still names the chain before.
    Chain(
        std::collections::BTreeSet<String>,
        Vec<(String, std::collections::BTreeSet<Vec<u8>>)>,
    ),
    /// An immutable file ([`immutable`]): a new generation's baseline.
    Immutable(PathBuf, Vec<u8>),
    /// A large ground's files (#10197): before the part or the baseline that names them.
    Sheets(Sheets),
    /// A text file written again from the store ([`text_again`]): a new generation's words.
    TextAgain(PathBuf, Vec<u8>),
    /// Old generations' folders, removed on the stream's clean-up thread ([`backup::Spool::prune_folders`]).
    Prune(OldGenerations),
    /// The pointer, whole, and what it shows.
    Pointer(PathBuf, Vec<u8>, Shown),
    /// The records before this are in published parts ([`PublicWriter::durable_cursor`]).
    Durable(u64),
    /// Answered once every step before it is done or refused ([`PublicWriter::wait_written`]).
    Done(std::sync::mpsc::SyncSender<()>),
}

impl Op {
    /// Whether it is done on its own, after every step before it and before every step after it: what it does is not
    /// only naming files, and a step written with it would look at the disk, or at the chain, too early.
    fn alone(&self) -> bool {
        matches!(
            self,
            Op::Chain(..) | Op::Prune(_) | Op::Sheets(_) | Op::TextAgain(..)
        )
    }
    /// Whether it may be written together with `ops`, which wait before it: not a [`LARGE`] one behind a part.
    fn joins(&self, ops: &[Op]) -> bool {
        self.bytes() <= LARGE || !ops.iter().any(|op| matches!(op, Op::Part(_)))
    }
    /// Who waits for it, if it is a wait.
    fn wait(&self) -> Option<std::sync::mpsc::SyncSender<()>> {
        match self {
            Op::Done(answer) => Some(answer.clone()),
            _ => None,
        }
    }
    /// Its kind, for the trace.
    fn kind(&self) -> &'static str {
        match self {
            Op::Part(_) => "part",
            Op::Object(..) => "object",
            Op::Head(..) => "head",
            Op::Chain(..) => "chain",
            Op::Immutable(..) => "immutable",
            Op::Sheets(_) => "sheets",
            Op::TextAgain(..) => "text",
            Op::Prune(_) => "prune",
            Op::Pointer(..) => "pointer",
            Op::Durable(_) => "durable",
            Op::Done(_) => "done",
        }
    }
    /// The bytes it holds, for the gauge.
    fn bytes(&self) -> u64 {
        let n = match self {
            Op::Part(p) => {
                p.objects.iter().map(|o| o.1.len()).sum::<usize>()
                    + p.head.as_ref().map_or(0, |h| h.1.len())
                    + p.files.iter().map(|f| f.1.len()).sum::<usize>()
                    + p.pointer.as_ref().map_or(0, |p| p.1.len())
                    + p.text.as_ref().map_or(0, |t| t.words.len())
            }
            Op::Object(_, b)
            | Op::Head(_, b)
            | Op::Immutable(_, b)
            | Op::TextAgain(_, b)
            | Op::Pointer(_, b, _) => b.len(),
            Op::Sheets(s) => s.bytes(),
            Op::Chain(..) | Op::Prune(_) | Op::Durable(_) | Op::Done(_) => 0,
        };
        n as u64
    }
}

/// What a pointer shows, by its own anchor.
#[derive(Clone, Copy)]
struct Shown {
    /// The wall time, ms, at which the newest world time it names fell; none before the first part or quiet time.
    wall_ms: Option<i64>,
    /// #8091: the pointer names a new part, whose half second ended at this wall time, µs. None: a still world's, or
    /// one written again over parts already named.
    part_ended: Option<i64>,
}

/// A part's files (#2803 follow-up): its recovery objects (spool keys, each once) and the chain's head, the part and
/// its text file, and the pointer, written, synced together in one wait and named in that order ([`Group`]); then the
/// part's text written again without the rows a removal took out while it was cut (W7), and the pointer named last.
#[derive(Default)]
struct PartFiles {
    objects: Vec<(String, Vec<u8>)>,
    head: Option<(String, Vec<u8>)>,
    files: Vec<(PathBuf, Vec<u8>)>,
    pointer: Option<(PathBuf, Vec<u8>, Shown)>,
    text: Option<PartText>,
    /// The records before this are in published parts once it is named.
    durable: u64,
}

/// A part's text file (rule 10): its path, its words as cut, those words purged of the removals known at the cut (then
/// written in place of the cut's), and the removals known then.
struct PartText {
    path: PathBuf,
    words: Vec<u8>,
    derived: Option<Vec<u8>>,
    list: Option<Redactions>,
}

/// Old generations' folders to remove (#3825): the stream's `g/`, the generations always kept (the current one and
/// the one before it, which a live viewer may still drain), and how long another is kept after its last write.
#[derive(Clone)]
pub(super) struct OldGenerations {
    g: PathBuf,
    keep: Vec<String>,
    grace: Duration,
}

/// Removes the generations in `old.g` other than those kept whose last write is older than the grace (#3825). Best
/// effort: a generation that cannot be read or removed now is tried again at the next rollover or start.
pub(super) fn remove_old_generations(old: &OldGenerations) {
    let Ok(entries) = fs::read_dir(&old.g) else {
        return;
    };
    let now = crate::answers::now();
    let grace = i64::try_from(old.grace.as_micros()).unwrap_or(i64::MAX);
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if old.keep.contains(&name) {
            continue;
        }
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|t| i64::try_from(t.as_micros()).ok())
            .is_some_and(|at| now.saturating_sub(at) >= grace);
        if stale {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Writes a text file again (rule 10, W7 #2826): `recovered` without the rows of references removed since it was
/// published, written whole when the disk holds other bytes (a purge, or a hidden reference since restored). With no
/// store the file is exact, as a part is.
fn text_again(store: Option<&Store>, path: &Path, recovered: &[u8]) -> R<()> {
    let Some(store) = store else {
        return immutable(path, recovered);
    };
    let list = store.redactions();
    derive(
        path,
        purge_text(recovered, &list)?
            .as_deref()
            .unwrap_or(recovered),
    )?;
    settle(store, path, recovered, list)
}

/// What a step is done with: the spool, the words' store, and where the pointer's lag and the durable cursor go.
struct Disk<'a> {
    spool: Option<&'a backup::Spool>,
    text: Option<&'a Store>,
    shown: &'a std::sync::atomic::AtomicI64,
    named: &'a crate::measures::Named,
    durable: &'a std::sync::atomic::AtomicU64,
}

impl Disk<'_> {
    fn spool(&self) -> R<&backup::Spool> {
        self.spool
            .ok_or_else(|| fault("stream-write", "a spool step with no spool"))
    }

    /// `op` done at once.
    fn run(&self, op: Op) -> R<()> {
        self.together(vec![op], |_| {})
    }

    /// `ops` done in their order, `done` told of each: every file of them is written under a temporary name and all are
    /// synced in one wait, then each step's are named, step by step, as if it were done alone (#8092: a step alone waits
    /// for a sync of its own, so on a slow disk each part waited for all those before it). So the disk still holds, at
    /// any moment, a prefix of the steps, and no file has its name before it is synced. A step that is refused is the
    /// last: those before it are done, those after it are not. One that must be done alone ([`Op::alone`]) ends `ops`.
    fn together(&self, mut ops: Vec<Op>, mut done: impl FnMut(&Op)) -> R<()> {
        let alone = ops.pop_if(|op| op.alone());
        let mut begun = self::io::part_begins();
        let (mut groups, mut refused) = (Vec::with_capacity(ops.len()), Ok(()));
        let mut taking = Taking::new();
        for op in &ops {
            match self.write(op, &mut taking) {
                Ok(g) => groups.push(g),
                Err(e) => {
                    refused = Err(e);
                    break;
                }
            }
        }
        Group::sync(&mut groups)?;
        for (op, group) in ops.iter().zip(groups) {
            self.name(op, group)?;
            if matches!(op, Op::Part(_)) {
                self::io::part_written(begun);
                begun = self::io::part_begins();
            }
            done(op);
        }
        refused?;
        if let Some(op) = alone {
            self.alone(&op)?;
            done(&op);
        }
        Ok(())
    }

    /// The files of `op`, under temporary names.
    fn write<'a>(&self, op: &'a Op, taking: &mut Taking) -> R<Group<'a>> {
        let mut group = Group::default();
        match op {
            Op::Part(p) => {
                if let Some(spool) = self.spool {
                    for (key, bytes) in &p.objects {
                        spool.object_into(key, bytes, &mut group, taking)?;
                    }
                    if let Some((key, bytes)) = &p.head {
                        spool.head_into(key, bytes, &mut group, taking)?;
                    }
                }
                for (path, bytes) in &p.files {
                    group.immutable(path, bytes, taking)?;
                }
                if let Some((path, bytes, _)) = &p.pointer {
                    group.last(path, bytes, taking)?;
                }
            }
            Op::Object(key, bytes) => self.spool()?.object_into(key, bytes, &mut group, taking)?,
            Op::Head(key, bytes) => self.spool()?.head_into(key, bytes, &mut group, taking)?,
            Op::Immutable(path, bytes) => group.immutable(path, bytes, taking)?,
            Op::Pointer(path, bytes, _) => group.last(path, bytes, taking)?,
            Op::Chain(..)
            | Op::Prune(_)
            | Op::Sheets(_)
            | Op::TextAgain(..)
            | Op::Durable(_)
            | Op::Done(_) => {}
        }
        Ok(group)
    }

    /// The files of `op`, synced, named in their order, and what follows from it.
    fn name(&self, op: &Op, mut group: Group<'_>) -> R<()> {
        use std::sync::atomic::Ordering::Release;
        group.name()?;
        match op {
            Op::Part(p) => {
                if let Some(spool) = self.spool {
                    spool.poke();
                }
                if let Some(t) = &p.text {
                    if let Some(purged) = &t.derived {
                        derive(&t.path, purged)?;
                    }
                    if let (Some(store), Some(list)) = (self.text, &t.list) {
                        settle(store, &t.path, &t.words, list.clone())?;
                    }
                }
                if let Some((_, _, shown)) = &p.pointer {
                    group.name_last()?;
                    self.shown(*shown);
                }
                self.durable.store(p.durable, Release);
            }
            Op::Head(..) => self.spool()?.poke(),
            Op::Pointer(_, _, shown) => {
                group.name_last()?;
                self.shown(*shown);
            }
            Op::Durable(at) => self.durable.store(*at, Release),
            Op::Done(answer) => {
                let _ = answer.send(());
            }
            Op::Object(..) | Op::Immutable(..) => {}
            Op::Chain(..) | Op::Prune(_) | Op::Sheets(_) | Op::TextAgain(..) => {}
        }
        Ok(())
    }

    /// A step done on its own ([`Op::alone`]).
    fn alone(&self, op: &Op) -> R<()> {
        match op {
            Op::Chain(live, records) => {
                let spool = self.spool()?;
                spool.live(live.clone());
                for (record, live) in records {
                    spool.prune(record.clone(), live.clone());
                }
            }
            Op::TextAgain(path, bytes) => text_again(self.text, path, bytes)?,
            Op::Sheets(sheets) => sheets.write()?,
            Op::Prune(old) => match self.spool {
                Some(spool) => spool.prune_folders(old.clone()),
                None => remove_old_generations(old),
            },
            _ => {}
        }
        Ok(())
    }

    /// A pointer showing `shown` is in place, after every file it names: where a viewer stands, and how late the part
    /// it names is (#8091).
    fn shown(&self, shown: Shown) {
        if let Some(ended) = shown.part_ended {
            self.named.part(ended, self::io::wall().0);
        }
        if let Some(at) = shown.wall_ms {
            self.shown.store(at, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// A step handed to the part writer's thread: its bytes, and when, wall ms (read for the trace only, else 0).
type Handed = (Op, u64, i64);

/// The part writer's thread ([`PublicWriter::write_beside`]): its queue, the first step it refused, and the cursor of
/// the records in published parts. Dropped, it is handed nothing more and joined once it has done what it holds.
struct FilesThread {
    tx: Option<std::sync::mpsc::SyncSender<Handed>>,
    /// The steps handed over and not done yet, the one it is at included ([`PublicWriter::quiet_now`]); a wait for it
    /// ([`Op::Done`]) writes nothing and is not counted.
    undone: Arc<std::sync::atomic::AtomicU64>,
    refused: Arc<std::sync::Mutex<Option<Refusal>>>,
    durable: Arc<std::sync::atomic::AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl FilesThread {
    /// The first step the thread refused: once one is, it does nothing more, and this writer ends (`stream-write`).
    fn refused(&self) -> R<()> {
        match &*self
            .refused
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            Some(e) => Err(e.clone()),
            None => Ok(()),
        }
    }

    /// Whether a step handed over is not done yet. Never once the thread has ended: a panic there leaves its step undone
    /// for good, and the stream learns of it from the next step it hands over.
    fn busy(&self) -> bool {
        self.undone.load(Ordering::Acquire) > 0
            && self.thread.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// `op` handed to the thread, waiting while its queue is full ([`FILES_WINDOW`]).
    fn send(&self, op: Op) -> R<()> {
        self.refused()?;
        let bytes = op.bytes();
        self::io::files_queued(bytes);
        let counted = u64::from(!matches!(op, Op::Done(_)));
        self.undone.fetch_add(counted, Ordering::AcqRel);
        let at = if trace::on() { trace::now_ms() } else { 0 };
        let sent = self
            .tx
            .as_ref()
            .is_some_and(|tx| tx.send((op, bytes, at)).is_ok());
        if !sent {
            self.undone.fetch_sub(counted, Ordering::AcqRel);
            self::io::files_taken(bytes);
            return Err(fault("stream-write", "the part writer's thread is gone"));
        }
        Ok(())
    }
}

impl Drop for FilesThread {
    fn drop(&mut self) {
        drop(self.tx.take());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A writer killed during a [`Group`] leaves up to one temporary file a file of the group, and an object's re-cut may
/// never write that name again: the writer removes them as it opens, before it writes. Only the group's own names
/// (`<hex or number>.tmp`, `<number>.text.tmp`, `head.tmp`, the pointer's, and each of them with `.<n>` before `.tmp`), never a text write's
/// (`<name>.<pid>-<n>.tmp`, [`write_text`]), which a removal may be writing at once.
fn sweep_temporaries(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let hex = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit());
    for e in entries.flatten() {
        let name = e.file_name();
        let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".tmp")) else {
            continue;
        };
        // The `n`th of the groups written together over one name ([`Group::written`]).
        let stem = match stem.rsplit_once('.') {
            Some((name, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => name,
            _ => stem,
        };
        let ours = hex(stem)
            || stem == "head"
            || stem == POINTER
            || stem
                .strip_suffix(".text")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if ours && e.file_type().is_ok_and(|t| t.is_file()) {
            let _ = fs::remove_file(e.path());
        }
    }
}
pub struct PublicStart<'a> {
    pub root: &'a Path,
    pub header: &'a Header,
    pub key: Key,
    pub initial: Replica,
    pub record: u64,
    pub checkpoint: Option<Vec<u8>>,
    pub text: Option<Arc<Store>>,
    /// The importer's immutable name dictionary (#3571): its words go beside the public nodes that reference them.
    pub names: Option<Arc<crate::views::names::PublicNames>>,
    pub clock_seed: Option<Mapping>,
    pub history: Option<&'a dyn History>,
}

/// The world's log records from its first kept one on, as a reader recovering from them needs them (#2803): held in
/// memory ([`sim::log::Recovered`], a test's), or read from the disk a batch at a time (`worldd serve`'s), so a
/// restart never holds the whole log.
pub trait History {
    /// The first record held.
    fn first(&self) -> u64;
    /// Hands each record from `from` on to `each`, in order, while it returns `Ok(true)`.
    fn each_from(&self, from: u64, each: &mut dyn FnMut(u64, &[u8]) -> R<bool>) -> R<()>;
}

impl History for sim::log::Recovered {
    fn first(&self) -> u64 {
        self.first
    }
    fn each_from(&self, from: u64, each: &mut dyn FnMut(u64, &[u8]) -> R<bool>) -> R<()> {
        let from = from.max(self.first);
        for (n, raw) in (from..).zip(self.after(from)) {
            if !each(n, raw)? {
                break;
            }
        }
        Ok(())
    }
}
impl PublicStart<'_> {
    /// Only the public legacy transition may choose an older retained source. The engine's newest restore stays
    /// unchanged; each eligible checkpoint is independently CRC/hash/root checked before it can become a base.
    pub fn earlier_legacy_checkpoint(&mut self, checkpoints: &Path) -> R<()> {
        let path = self
            .root
            .join(stream::dir(self.header, &self.key))
            .join(POINTER);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(source_io("legacy pointer", e)),
        };
        if object_map(&bytes)
            .map_err(|e| source_invalid("legacy pointer map", e))?
            .contains_key(&8)
        {
            return Ok(());
        }
        let pointer = Pointer::read(&bytes).map_err(|e| source_invalid("legacy pointer", e))?;
        let header = fs::read(self.root.join(format!(
            "{}/headers/{}",
            id_of(self.header),
            replica::encode::to_hex(&pointer.header)
        )))
        .map_err(|e| source_io("legacy header bytes", e))?;
        let old =
            Header::read(&header).map_err(|e| source_invalid("legacy header validation", e))?;
        if old.lineage != self.header.lineage
            || old.zone != self.header.zone
            || old.epoch != self.header.epoch
        {
            return Err(fault(
                "stream-legacy-identity",
                "source selection header differs",
            ));
        }
        let mut reader = replica::stream::Player::start(&header)
            .map_err(|e| source_invalid("legacy header player", e))?;
        if let Some(last) = pointer.newest {
            for n in 0..=last {
                let bytes = fs::read(path.parent().expect("pointer parent").join(n.to_string()))
                    .map_err(|e| source_io("legacy part bytes", e))?;
                if reader
                    .play(&bytes)
                    .map_err(|e| source_invalid("legacy part validation", e))?
                    .hash
                    == Some(false)
                {
                    return Err(fault("stream-legacy-hash", "legacy part differs"));
                }
            }
        }
        let target = reader.replica().version();
        if self.initial.version() <= target {
            return Ok(());
        }
        let mut selected = None;
        for entry in
            fs::read_dir(checkpoints).map_err(|e| source_io("legacy checkpoint directory", e))?
        {
            let entry = entry.map_err(|e| source_io("legacy checkpoint entry", e))?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some(number) = name
                .strip_prefix("ckpt-")
                .filter(|n| n.len() == 20 && n.bytes().all(|b| b.is_ascii_digit()))
            else {
                continue;
            };
            let Ok(number) = number.parse::<u64>() else {
                continue;
            };
            let meta = fs::symlink_metadata(entry.path())
                .map_err(|e| source_io("legacy checkpoint metadata", e))?;
            if !meta.is_file() || meta.file_type().is_symlink() {
                continue;
            }
            let bytes =
                fs::read(entry.path()).map_err(|e| source_io("legacy checkpoint bytes", e))?;
            let Ok(restored) = sim::checkpoint::read_bytes(&bytes) else {
                continue;
            };
            let v = restored.root.version;
            if restored.root.record != number
                || v.lineage != self.header.lineage
                || v.zone != self.header.zone
                || v.epoch != self.header.epoch
                || v.sequence > target
                || restored.tree.next() != v.sequence
            {
                continue;
            }
            let state = restored.tree.to_state();
            if state
                .nodes
                .values()
                .chain(state.in_flight.values().flat_map(|f| f.nodes.values()))
                .any(|n| !self.header.kinds.contains(&n.kind))
            {
                continue;
            }
            if selected
                .as_ref()
                .is_none_or(|(seq, _, _, _)| v.sequence > *seq)
            {
                selected = Some((v.sequence, number, restored.tree, bytes));
            }
        }
        let Some((sequence, record, tree, bytes)) = selected else {
            return Err(fault(
                "stream-legacy-source-missing",
                "no eligible earlier canonical checkpoint",
            ));
        };
        self.initial = Replica::restored(self.header.clone(), tree, sequence);
        self.record = record;
        self.checkpoint = Some(bytes);
        Ok(())
    }
}
impl<S: ObjectStore> PublicWriter<S> {
    /// Bytes given whole go to the spool as they are, never copied.
    fn put<'b>(&self, bytes: impl Into<std::borrow::Cow<'b, [u8]>>) -> R<Vec<u8>> {
        let bytes = bytes.into();
        let hash = replica::ids::sha256(&bytes).to_vec();
        let key = format!("{}objects/{}", self.prefix, replica::encode::to_hex(&hash));
        if self.spool.is_some() {
            self.send(Op::Object(key, bytes.into_owned()))?;
            return Ok(hash);
        }
        match self.store.put(&key, &bytes, When::Absent) {
            Ok(_) => {}
            Err(e) if e.name == "precondition-failed" => {
                if self.store.get(&key)?.is_none_or(|o| o.bytes != *bytes) {
                    return Err(fault("stream-immutable", "store bytes differ"));
                }
            }
            Err(e) => return Err(e),
        }
        Ok(hash)
    }
    /// [`PublicWriter::put`] of each of `objects` into a part's files (#2803 follow-up): to the spool, each object is
    /// written, if not there yet, to be synced with the part's other files; to a store, put one by one now.
    fn put_all_into(&self, objects: &[&[u8]], part: &mut PartFiles) -> R<()> {
        if self.spool.is_none() {
            for o in objects {
                self.put(*o)?;
            }
            return Ok(());
        }
        // The same bytes twice are one object, written once (two writers would share its temporary name).
        let mut unique: Vec<&[u8]> = objects.to_vec();
        unique.sort_unstable();
        unique.dedup();
        for o in unique {
            let key = format!(
                "{}objects/{}",
                self.prefix,
                replica::encode::to_hex(&replica::ids::sha256(o))
            );
            part.objects.push((key, o.to_vec()));
        }
        Ok(())
    }
    /// [`PublicWriter::commit`] into a part's files: to the spool, the head is written to be synced with the part's
    /// other files and named after its objects; to a store, put now, as before.
    fn commit_into(&mut self, manifest: &[u8], part: &mut PartFiles) -> R<()> {
        if self.spool.is_none() {
            return self.commit(manifest);
        }
        // Its object is in the part's already ([`PublicWriter::put_all_into`]).
        let hash = replica::ids::sha256(manifest).to_vec();
        self.name_live(&hash, &object_map(manifest)?);
        let bytes = wire(Value::Map(BTreeMap::from([(
            1,
            Value::Bytes(hash.clone()),
        )])))?;
        part.head = Some((format!("{}head", self.prefix), bytes));
        self.head = Some(hash);
        Ok(())
    }
    /// `op` done here at once, or handed to the part writer's thread ([`PublicWriter::write_beside`]).
    fn send(&self, op: Op) -> R<()> {
        match &self.files {
            Some(f) => f.send(op),
            None => Disk {
                spool: self.spool.as_ref(),
                text: self.text.as_deref(),
                shown: &self.shown_wall_ms,
                named: &self.named,
                durable: &std::sync::atomic::AtomicU64::new(0),
            }
            .run(op),
        }
    }
    /// From now on, every part's files, and the pointer, a rollover's writes and old generations' deletes, are
    /// written by a thread of their own, `stream-files`, in the order this one cuts them (what waits for it is synced
    /// together and named one step at a time, [`Disk::together`], so the order on the disk is the same as before), while this one cuts the next: before, the stream's thread waited on each
    /// part's syncs, and on a shared disk it fell minutes behind the world (2 Dec, 1,000 agents: busy 98 % of its
    /// time, mostly waiting). What was published as durable ([`PublicWriter::durable_cursor`]) is what that thread has
    /// named; a viewer sees a part only once its pointer is named, after the part. A writer opened with no spool
    /// writes to its store here, as before. Call after [`PublicWriter::back_up`], whose thread it tells.
    pub fn write_beside(&mut self) -> R<()> {
        let Some(spool) = &self.spool else {
            return Ok(());
        };
        if self.files.is_some() {
            return Ok(());
        }
        let (tx, rx) = std::sync::mpsc::sync_channel::<Handed>(FILES_WINDOW - TOGETHER);
        let undone = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let undone_w = Arc::clone(&undone);
        let spool = spool.clone();
        let text = self.text.clone();
        let shown = Arc::clone(&self.shown_wall_ms);
        let named = Arc::clone(&self.named);
        let durable = Arc::new(std::sync::atomic::AtomicU64::new(self.chunk_start));
        // A test's slow disk or staged kill is the part writer's, not this thread's.
        #[cfg(test)]
        let staged = (
            self::io::SLOW_SYNC_MS.replace(0),
            self::io::KILL_AT.replace(0),
            self::io::TEST_WALL.with_borrow(Clone::clone),
            self::io::HELD.take(),
            self::io::KILL_WRITE_AT.replace(0),
            self::io::KILL_SYNC_AT.replace(0),
        );
        let refused: Arc<std::sync::Mutex<Option<Refusal>>> = Arc::default();
        let (durable_w, refused_w) = (Arc::clone(&durable), Arc::clone(&refused));
        let thread = std::thread::Builder::new()
            .name("stream-files".into())
            .spawn(move || {
                self::io::count_here();
                #[cfg(test)]
                {
                    self::io::SLOW_SYNC_MS.set(staged.0);
                    self::io::KILL_AT.set(staged.1);
                    self::io::TEST_WALL.set(staged.2);
                    self::io::HELD.set(staged.3);
                    self::io::KILL_WRITE_AT.set(staged.4);
                    self::io::KILL_SYNC_AT.set(staged.5);
                }
                let disk = Disk {
                    spool: Some(&spool),
                    text: text.as_deref(),
                    shown: &shown,
                    named: &named,
                    durable: &durable_w,
                };
                let mut stopped = false;
                // A step taken and not written with those before it: the first of the next turn.
                let mut left: Option<Handed> = None;
                while let Some(first) = left.take().or_else(|| rx.recv().ok()) {
                    // Every step waiting is taken with the first, up to one that is done alone or does not join them.
                    let (mut ops, mut handed, mut held) = (Vec::new(), Vec::new(), 0);
                    let mut next = Some(first);
                    while let Some((op, bytes, at)) = next {
                        if !op.joins(&ops) {
                            left = Some((op, bytes, at));
                            break;
                        }
                        let last = op.alone() || ops.len() + 1 == TOGETHER;
                        held += u64::from(!matches!(op, Op::Done(_)));
                        handed.push((op.kind(), bytes, at));
                        ops.push(op);
                        self::io::files_taken(bytes);
                        next = if last { None } else { rx.try_recv().ok() };
                    }
                    if stopped {
                        // Nothing after a refused step is written; a wait is still answered.
                        for wait in ops.iter().filter_map(Op::wait) {
                            let _ = wait.try_send(());
                        }
                        continue;
                    }
                    let begun = if trace::on() { trace::now_ms() } else { 0 };
                    let mut told = handed.iter();
                    let waits: Vec<_> = ops.iter().filter_map(Op::wait).collect();
                    let steps = ops.len() as u64;
                    let ran = self::io::files_run(steps, || {
                        disk.together(ops, |op| {
                            let counted = u64::from(!matches!(op, Op::Done(_)));
                            held -= counted;
                            undone_w.fetch_sub(counted, Ordering::AcqRel);
                            if let Some((kind, bytes, at)) = told.next().filter(|_| trace::on()) {
                                eprintln!(
                                    "stream-trace step {kind}, {bytes} bytes: handed at {at} ms, begun {} ms later, done in {} ms",
                                    begun - at,
                                    trace::now_ms() - begun
                                );
                            }
                        })
                    });
                    if let Err(e) = ran {
                        *refused_w
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(e);
                        stopped = true;
                        undone_w.fetch_sub(held, Ordering::AcqRel);
                        // One answered already takes no second answer.
                        for wait in waits {
                            let _ = wait.try_send(());
                        }
                    }
                }
            })
            .map_err(io)?;
        self.files = Some(FilesThread {
            tx: Some(tx),
            undone,
            refused,
            durable,
            thread: Some(thread),
        });
        Ok(())
    }
    /// Waits until the part writer's thread has written everything handed to it; refused (`stream-write`) when it
    /// refused a step. At once with no such thread.
    pub fn wait_written(&self) -> R<()> {
        let Some(f) = &self.files else {
            return Ok(());
        };
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        f.send(Op::Done(tx))?;
        rx.recv()
            .map_err(|_| fault("stream-write", "the part writer's thread is gone"))?;
        f.refused()
    }
    fn get(&self, hash: &[u8]) -> R<Vec<u8>> {
        if hash.len() != 32 {
            return Err(fault("stream-recovery", "invalid object hash"));
        }
        let key = format!("{}objects/{}", self.prefix, replica::encode::to_hex(hash));
        // R15: read from this disk, the spool or its copy of what the store holds; the store only for what it lacks.
        let bytes = match self.spool.as_ref().and_then(|s| s.read(&key)) {
            Some(bytes) => bytes,
            None => {
                let bytes = self
                    .store
                    .get(&key)?
                    .ok_or_else(|| fault("stream-recovery-missing", "required immutable object"))?
                    .bytes;
                // Read from the store once (a chain this machine did not write): kept on this disk, where the next
                // restart reads it, once it is the bytes its name says.
                if let Some(spool) = &self.spool
                    && replica::ids::sha256(&bytes).as_slice() == hash
                {
                    spool.keep(&key, &bytes);
                }
                bytes
            }
        };
        if replica::ids::sha256(&bytes).as_slice() != hash {
            return Err(fault(
                "stream-recovery-hash",
                "object does not match its name",
            ));
        }
        Ok(bytes)
    }
    /// `checkpoint` is the exact selected canonical K5 file, or none only for an ordinary root at record zero.
    /// Existing recovery state wins over a newer supplied checkpoint; its header/identity must match.
    pub fn open(start: PublicStart<'_>, store: S) -> R<Self> {
        Self::open_hiding(start, store, Closed::default())
    }
    /// [`PublicWriter::open`] for a world whose kinds declare `closed` (#3948): what such a container holds is kept
    /// out of the stream, its state and its entries, until it is taken out.
    pub fn open_hiding(start: PublicStart<'_>, store: S, closed: Closed) -> R<Self> {
        Self::open_spooled(start, store, closed, None)
    }
    /// [`PublicWriter::open_hiding`] with its recovery chain in `spool` first (R15, [`backup`]): it recovers from the
    /// spool's head where there is one, and writes no part's recovery objects to the store itself;
    /// [`PublicWriter::back_up`] starts the thread that does.
    pub fn open_spooled(
        start: PublicStart<'_>,
        store: S,
        closed: Closed,
        spool: Option<(PathBuf, String)>,
    ) -> R<Self> {
        let spool = spool.map(|(dir, store)| BackupSpool::new(dir, store));
        Self::open_on(start, store, closed, spool)
    }
    /// [`PublicWriter::open_spooled`] on a spool as it is: a new one, or the one of a writer before this one in the
    /// same process ([`PublicWriter::spool`]), whose backup and clean-up go on for this writer and are not started again:
    /// two backups of one chain would each take the other's head for a stranger's and stop for good.
    pub fn open_on(
        start: PublicStart<'_>,
        store: S,
        closed: Closed,
        spool: Option<BackupSpool>,
    ) -> R<Self> {
        let PublicStart {
            root,
            header,
            key,
            initial,
            record,
            checkpoint,
            text,
            names,
            clock_seed,
            history,
        } = start;
        if key.node != header.zone
            || key.audience != Audience::Everyone
            || key.level != replica::views::Level::Full
        {
            return Err(fault("public-stream-key", "requires the full public root"));
        }
        if initial.header().stored() != header.stored() {
            return Err(fault("header-mismatch", "stream initial header"));
        }
        let mut inside = Inside::new(&closed);
        inside.seed(initial.tree());
        let (grounds, state) = begun_from(header, &closed, &inside, initial.tree())?;
        let baseline = replica::stream::public::baseline_in(
            grounds.borrow().format(),
            header,
            &state,
            record,
        )?;
        drop(state);
        let player = PublicPlayer::start(header.stored(), &baseline)?;
        let prefix = format!("stream-recovery/{}/", id_of(header));
        let dir = root.join(stream::dir(header, &key));
        let early = early::Early::new(&dir);
        let mut w = Self {
            store,
            prefix,
            dir,
            root: root.to_owned(),
            header: header.clone(),
            canonical: initial,
            player,
            baseline_id: baseline_identity(&baseline),
            #[cfg(test)]
            baseline: baseline.clone(),
            seed: Vec::new(),
            head: None,
            etag: None,
            cursor: record,
            chunk_start: record,
            chunks: Vec::new(),
            records: Vec::new(),
            replaying: false,
            duplicates: Vec::new(),
            changes: BTreeMap::new(),
            view: View::new(key, header, &Redactions::default()),
            window: None,
            last_to: None,
            text,
            names,
            clock_seed,
            migration_cut: None,
            migration_state: None,
            legacy: None,
            handoff: None,
            baseline_text: Vec::new(),
            generation_parts: env_u64("SOULS_STREAM_GENERATION_PARTS").unwrap_or(GENERATION_PARTS),
            prune_grace: Duration::from_secs(
                env_u64("SOULS_STREAM_PRUNE_GRACE_S").unwrap_or(PRUNE_GRACE.as_secs()),
            ),
            force_remainder: false,
            live: std::collections::BTreeSet::new(),
            closed: Vec::new(),
            deletes: std::collections::VecDeque::new(),
            deleting: true,
            // SOULS_STREAM_WHOLE set: every cut worked out whole, the reference a recorded log is compared with.
            incremental: std::env::var_os("SOULS_STREAM_WHOLE").is_none(),
            structural: true,
            touched: std::collections::BTreeSet::new(),
            made: std::collections::BTreeSet::new(),
            timers: std::collections::BTreeSet::new(),
            links: std::collections::BTreeSet::new(),
            left: std::collections::BTreeSet::new(),
            moved: std::collections::BTreeSet::new(),
            gone: std::collections::BTreeSet::new(),
            gone_hidden: std::collections::BTreeSet::new(),
            edited: std::collections::BTreeSet::new(),
            edit_came: false,
            told_early: false,
            early,
            whole_cuts: 0,
            refs: None,
            held: None,
            held_at: None,
            cut_at: None,
            still_at: None,
            held_back: HeldBack::default(),
            counted_at: None,
            asleep: None,
            quiet_from: None,
            reached: None,
            shown_wall_ms: Arc::new(std::sync::atomic::AtomicI64::new(i64::MIN)),
            named: Arc::clone(&crate::measures::STREAM_NAMED),
            files: None,
            broken: false,
            closed_kinds: closed,
            grounds,
            inside,
            hides: true,
            unnames: unnames_new(),
            keeps: keeps_new(),
            spool,
            fresh: false,
            fresh_at: 0,
            anew: None,
            poisoned: None,
        };
        // The baseline's bytes, held only until its file is written below (#6012).
        let mut opened = baseline;
        // What a part's group killed midway left (#2803 follow-up): its recovery objects and head in the spool, its
        // pointer and its generations' part files.
        if let Some(spool) = &w.spool {
            let base = spool.dir.join(&w.prefix);
            sweep_temporaries(&base);
            sweep_temporaries(&base.join("objects"));
        }
        sweep_temporaries(&w.dir);
        if let Ok(generations) = fs::read_dir(w.dir.join("g")) {
            for g in generations.flatten() {
                sweep_temporaries(&g.path());
                sweep_temporaries(&g.path().join(grounds::FOLDER));
            }
        }
        let head_key = format!("{}head", w.prefix);
        // #9486: set aside and not yet begun: the spool has no head. The store's, the chain set aside, is not read: it
        // is what the new chain's first head is put over.
        let record_of = w.spool.as_ref().and_then(|s| Anew::read(&s.dir));
        let pending = record_of.as_ref().is_some_and(|a| a.state == ANEW_PENDING)
            && w.spool
                .as_ref()
                .is_some_and(|s| s.read(&head_key).is_none());
        // R15: the spool's head is the newest (written before the store's); its ETag is the backup's to learn.
        let (head, from_store) = match w.spool.as_ref().and_then(|s| s.read(&head_key)) {
            Some(bytes) => (
                Some(directoryd::directory::store::Object {
                    etag: String::new(),
                    bytes,
                }),
                false,
            ),
            None if pending => (None, true),
            None => (w.store.get(&head_key)?, true),
        };
        // R15: a spooled writer that recovered from the store alone (a new machine, or a spool lost) may be behind
        // what an earlier writer published from its own spool: it starts a new generation below, so it never cuts a
        // part at an address of that lost tail (rule: exact bytes before exposure).
        let mut fresh = false;
        if let Some(head) = head {
            let h = object_map(&head.bytes)?;
            let hash = obj_bytes(&h, 1)?;
            opened = w.recover(&hash)?;
            if from_store && let Some(spool) = &w.spool {
                // The store's head as this writer found it: what its backup writes against, and fences on.
                spool.confirm(&head_key, &head.bytes, &head.etag)?;
                fresh = true;
            }
            w.etag = Some(head.etag);
            w.head = Some(hash);
            // #9486: a stream begun anew that a start recovers may be set aside in its turn.
            if let (Some(spool), Some(mut a)) = (&w.spool, record_of)
                && a.state != ANEW_RECOVERED
            {
                a.state = ANEW_RECOVERED.to_owned();
                a.write(&spool.dir)?;
            }
        } else {
            if let Some(spool) = &w.spool {
                match w.store.get(&head_key)? {
                    // #9486: the head of the chain set aside, which the new chain's first head is put over.
                    Some(aside) if pending => {
                        spool.confirm(&head_key, &aside.bytes, &aside.etag)?
                    }
                    // A new chain: the store had no head, and its backup's first head is created, not put over one.
                    _ => spool.confirm(&head_key, &[], "")?,
                }
            }
            // #9486: a stream begun anew commits no seed of this source: its first generation's seed carries the
            // writer's copy, so it may start from the engine's own checkpoint with nothing but its tree.
            if !pending && record != 0 && checkpoint.is_none() {
                return Err(fault(
                    "stream-recovery-checkpoint",
                    "a nonzero source needs a checkpoint",
                ));
            }
            if let Some(bytes) = &checkpoint {
                let restored = sim::checkpoint::read_bytes(bytes)?;
                if restored.root.record != record
                    || restored.root.version.sequence != w.canonical.version()
                    || restored.root.version.lineage != header.lineage
                    || restored.root.version.zone != header.zone
                    || restored.tree.to_state() != w.canonical.tree().to_state()
                {
                    return Err(fault(
                        "stream-recovery-checkpoint",
                        "source checkpoint differs",
                    ));
                }
            }
            let mut bootstrap = Vec::new();
            let mut legacy_files = Vec::new();
            let mut legacy_header = Vec::new();
            // #9486: the pointer of a stream set aside is no legacy stream to carry over.
            if !pending && w.dir.join(POINTER).exists() {
                let pointer = fs::read(w.dir.join(POINTER)).map_err(io)?;
                if object_map(&pointer)?.contains_key(&8) {
                    return Err(fault(
                        "stream-recovery-missing",
                        "public pointer has no recovery head",
                    ));
                }
                let old = Pointer::read(&pointer)?;
                let old_header = fs::read(w.root.join(format!(
                    "{}/headers/{}",
                    id_of(header),
                    replica::encode::to_hex(&old.header)
                )))
                .map_err(io)?;
                let oh = Header::read(&old_header)?;
                if oh.lineage != header.lineage
                    || oh.zone != header.zone
                    || oh.epoch != header.epoch
                    || oh.kinds.iter().collect::<std::collections::BTreeSet<_>>()
                        != header.kinds.iter().collect()
                {
                    return Err(fault("stream-legacy-identity", "legacy header differs"));
                }
                let mut reader = replica::stream::Player::start(&old_header)?;
                if let Some(last) = old.newest {
                    for n in 0..=last {
                        let bytes = fs::read(w.dir.join(n.to_string())).map_err(io)?;
                        let played = reader.play(&bytes)?;
                        legacy_files.push(Value::Array(vec![
                            Value::Text(Name::new(&n.to_string()).expect("part name")),
                            Value::Bytes(w.put(&bytes)?),
                        ]));
                        let file = format!("{n}.text");
                        match fs::read(w.dir.join(&file)) {
                            Ok(bytes) => legacy_files.push(Value::Array(vec![
                                Value::Text(Name::new(&file).expect("text name")),
                                Value::Bytes(w.put(&bytes)?),
                            ])),
                            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                            Err(e) => return Err(io(e)),
                        };
                        if played.hash == Some(false) {
                            return Err(fault("stream-legacy-hash", "legacy part hash differs"));
                        }
                    }
                }
                legacy_header = old_header.clone();
                // A legacy stream holds what closed containers hold (#3948): kept until its next generation.
                w.hides = false;
                w.unnames = false;
                w.keeps = false;
                let target = reader.replica().version();
                let expected = project(header, &reader.replica().tree().to_state())?;
                if w.canonical.version() > target {
                    return Err(fault(
                        "stream-legacy-source-missing",
                        "source checkpoint is newer than precise legacy terminal",
                    ));
                }
                w.migration_cut = Some(target);
                if w.canonical.version() == target {
                    w.migration_state = Some(w.shown(w.canonical.tree())?);
                }
                let history = history.ok_or_else(|| {
                    fault(
                        "stream-legacy-source-missing",
                        "canonical original records required",
                    )
                })?;
                if w.migration_state.is_none() {
                    w.bridge_to(history.first())?;
                }
                history.each_from(w.cursor, &mut |n, raw| {
                    if n < w.cursor {
                        return Ok(true);
                    }
                    if w.migration_state.is_some() {
                        return Ok(false);
                    }
                    w.apply_record(n, raw)?;
                    Ok(true)
                })?;
                let prefix = w.migration_state.take().ok_or_else(|| {
                    fault(
                        "stream-legacy-source-missing",
                        "legacy terminal is not in validated source",
                    )
                })?;
                if prefix != expected {
                    return Err(fault(
                        "stream-legacy-state",
                        "actual legacy public terminal differs from canonical prefix",
                    ));
                }
                // The whole original Part was validated before this prefix was selected. The source-applied cursor
                // is complete; baseline/public cursor may precede its retained genuine remainder.
                let public_record = if w.cursor > record {
                    w.cursor - 1
                } else {
                    record
                };
                opened = replica::stream::public::baseline_from_projection(
                    header,
                    &prefix,
                    public_record,
                )?;
                w.set_baseline(&opened);
                w.player = PublicPlayer::start(header.stored(), &opened)?;
                w.legacy = Some((target, reader.next(), digest(&expected)?));
                w.force_remainder = w.canonical.version() > target;
                bootstrap = std::mem::take(&mut w.chunks);
                w.chunk_start = w.cursor;
            }
            let legacy = w
                .legacy
                .as_ref()
                .map(|(v, n, h)| {
                    Value::Array(vec![
                        Value::Uint(*v),
                        Value::Uint(*n),
                        Value::Bytes(h.clone()),
                    ])
                })
                .unwrap_or(Value::Array(Vec::new()));
            let mut seed = BTreeMap::from([
                (1, Value::Bytes(header.stored().to_vec())),
                (2, Value::Bytes(checkpoint.unwrap_or_default())),
                (3, Value::Uint(record)),
                (4, Value::Bytes(opened.clone())),
                (
                    5,
                    Value::Array(bootstrap.iter().map(|b| Value::Bytes(b.clone())).collect()),
                ),
                (6, legacy),
                (7, Value::Array(legacy_files)),
                (8, Value::Bytes(legacy_header)),
                (9, {
                    let at = w.text.as_ref().map(|s| s.list_entries());
                    let (words, held) = w.words_held(w.player.state())?;
                    w.held = Some(held);
                    w.held_at = at;
                    Value::Bytes(w.put(&words)?)
                }),
            ]);
            if w.hides {
                seed.insert(17, Value::Uint(1 + u64::from(w.unnames)));
            }
            if w.keeps {
                seed.insert(18, Value::Uint(1));
            }
            let seed = wire(Value::Map(seed))?;
            w.baseline_text = obj_bytes(&object_map(&seed)?, 9)?;
            w.seed = w.put(&seed)?;
            let manifest = wire(Value::Map(BTreeMap::from([
                (1, Value::Bytes(w.seed.clone())),
                (2, Value::Bytes(Vec::new())),
                (3, Value::Bytes(Vec::new())),
                (4, Value::Uint(0)),
                (5, Value::Bytes(Vec::new())),
                (6, Value::Bytes(Vec::new())),
                (7, Value::Uint(w.cursor)),
            ])))?;
            if pending {
                // #9486: no head, no baseline's file and no pointer until the first generation, which begins past the
                // log's end ([`PublicWriter::caught_up`]): this baseline may have the address of a generation of the
                // stream set aside, whose parts a cache may keep for ever.
                immutable(&w.root.join(stream::header_path(header)), header.stored())?;
                w.fresh = true;
                w.fresh_at = u64::MAX;
                w.anew = w.spool.as_ref().map(|s| AnewPending {
                    spool: s.dir.clone(),
                    from: record,
                    still_from: None,
                    taken_at: None,
                });
                return Ok(w);
            }
            w.commit(&manifest)?;
        }
        immutable(&w.root.join(stream::header_path(header)), header.stored())?;
        w.sheets(w.generation_dir(), None)?;
        immutable(&w.generation_dir().join("baseline"), &opened)?;
        drop(opened);
        w.text_again(
            &w.generation_dir().join("baseline.text"),
            &w.get(&w.baseline_text)?,
        )?;
        w.closed_generations();
        // A writer stopped between a generation's last part and its rollover rolls over now, at the same place.
        // A fresh writer cuts no part, and rolls over at no cursor the store names: its new generation waits for the
        // source to move on ([`PublicWriter::fresh_generation`]).
        let fresh = fresh && !w.force_remainder && w.migration_cut.is_none();
        w.fresh = fresh;
        w.fresh_at = w.cursor;
        if w.rollover_due() && !fresh {
            w.rollover()?;
        }
        w.prune()?;
        w.prune_store()?;
        w.pointer(None)?;
        Ok(w)
    }
    /// The words file of a cut (#3799): the references of the state after it and of its records, as
    /// `replica::audience::references` finds them in the two whole, each node row's kept from the last cut that set it;
    /// of those, only the ones a reader does not hold yet (#7986), and with them what a reader holds after the cut.
    /// `whole_delta`, with a whole `after`: the rows of `after` that differ from the published state (the context's
    /// delta), so the index of the published state is brought up to date from them rather than rebuilt (#4192).
    fn words_after(
        &mut self,
        after: Option<&Value>,
        delta: Option<&Value>,
        whole_delta: Option<&Value>,
    ) -> R<(Vec<u8>, std::collections::BTreeSet<Id>)> {
        if self.text.is_none() {
            // No text store: no reference words to keep, but a part's own place names are still published (#3574).
            return self.words_read(
                std::collections::BTreeSet::new(),
                &Value::Array(self.records.clone()),
            );
        }
        let row_refs = |row: &Value| -> R<(Id, std::collections::BTreeSet<Id>)> {
            let Value::Array(p) = row else {
                return Err(fault("stream-words", "a row is a pair"));
            };
            let id = replica::effects::read_id(&p[0])?;
            // A node taken out is a row of its id alone: no references.
            Ok((id, p.get(1).map(refs_of).unwrap_or_default()))
        };
        // From a whole state: the one after a whole cut, or the one before the first cut by rows.
        let version = |v: &Value| match v {
            Value::Map(m) => match m.get(&1) {
                Some(Value::Uint(n)) => *n,
                _ => u64::MAX,
            },
            _ => u64::MAX,
        };
        let stale = self
            .refs
            .as_ref()
            .is_none_or(|r| r.0 != self.player.version());
        if let (Some(after), Some(Value::Map(d)), false) = (after, whole_delta, stale) {
            // The node rows from the delta (a removed node is a row of its id alone), the rest of the state's
            // references read field by field, never copying the node rows.
            let Value::Map(a) = after else {
                return Err(fault("stream-words", "a state is a map"));
            };
            let changed: &[Value] = match d.get(&2) {
                Some(Value::Array(c)) => c,
                _ => &[],
            };
            let Some((at, rows, rest)) = &mut self.refs else {
                unreachable!("not stale")
            };
            for row in changed {
                let Value::Array(p) = row else {
                    return Err(fault("stream-words", "a row is a pair"));
                };
                let id = replica::effects::read_id(&p[0])?;
                let r = match p.get(1) {
                    Some(v) => refs_of(v),
                    None => Default::default(),
                };
                if r.is_empty() {
                    rows.remove(&id);
                } else {
                    rows.insert(id, r);
                }
            }
            rest.clear();
            for (_, v) in a.iter().filter(|(k, _)| **k != 2) {
                refs_into(v, rest);
            }
            *at = version(after);
        } else if after.is_some() || stale {
            let whole = after.unwrap_or(self.player.state());
            let at = version(whole);
            let Value::Map(m) = whole else {
                return Err(fault("stream-words", "a state is a map"));
            };
            // Read in place (#5282): the node rows' references by node, the rest's together.
            let (mut rows, mut rest) = (BTreeMap::new(), std::collections::BTreeSet::new());
            for (k, v) in m {
                match (k, v) {
                    (2, Value::Array(nodes)) => {
                        for row in nodes {
                            let (id, r) = row_refs(row)?;
                            if !r.is_empty() {
                                rows.insert(id, r);
                            }
                        }
                    }
                    (2, _) => {}
                    (_, v) => refs_into(v, &mut rest),
                }
            }
            self.refs = Some((at, rows, rest));
        }
        if after.is_none()
            && let (Some((at, rows, rest)), Some(d)) = (&mut self.refs, delta)
        {
            *at = version(d);
            let Value::Map(d) = d else {
                return Err(fault("stream-words", "a delta is a map"));
            };
            // Links or timers changed (#4192): the rest of the state's references, read again from the published
            // state with the delta's rows of them in place. The node rows are not copied.
            if d.contains_key(&3) || d.contains_key(&6) {
                let Value::Map(st) = self.player.state() else {
                    return Err(fault("stream-words", "a state is a map"));
                };
                // Read in place (#5282), never copying the state: each key but the node rows as it is, and the links
                // and timers with the delta's rows in place of theirs (a row with no value is gone).
                rest.clear();
                for (k, v) in st.iter().filter(|(k, _)| **k != 2) {
                    let (Some(Value::Array(rows)), Value::Array(old), 3 | 6) = (d.get(k), v, *k)
                    else {
                        refs_into(v, rest);
                        continue;
                    };
                    // The order of the rows does not matter to a set of references.
                    let mut by: BTreeMap<Id, (&Value, Option<&Value>)> = BTreeMap::new();
                    for r in old.iter().chain(rows) {
                        let Value::Array(p) = r else {
                            return Err(fault("stream-words", "a row is a pair"));
                        };
                        let id = replica::effects::read_id(&p[0])?;
                        match p.get(1) {
                            Some(v) => by.insert(id, (&p[0], Some(v))),
                            None => by.remove(&id),
                        };
                    }
                    for (id, v) in by.values() {
                        refs_into(id, rest);
                        if let Some(v) = v {
                            refs_into(v, rest);
                        }
                    }
                }
            }
            let changed: &[Value] = match d.get(&2) {
                Some(Value::Array(c)) => c,
                _ => &[],
            };
            for row in changed {
                let (id, r) = row_refs(row)?;
                if r.is_empty() {
                    rows.remove(&id);
                } else {
                    rows.insert(id, r);
                }
            }
        }
        let Some((_, rows, rest)) = &self.refs else {
            unreachable!("kept above")
        };
        let mut state = rest.clone();
        state.extend(rows.values().flatten().copied());
        // #7986: only the words a reader of this generation does not hold yet: the state's references that are not
        // held (new to the state, back in it, or restored after a removal), and those of the records. Held are those
        // the baseline's text or a part since wrote and the state still names; unknown, the whole table, as before.
        let at = self.text.as_ref().map(|store| store.list_entries());
        self.cut_at = at;
        let list = self.text.as_ref().map(|store| store.redactions());
        let held = self.held.as_ref().filter(|_| self.held_at == at).map(|h| {
            h.iter()
                .filter(|r| state.contains(r) && !list.as_ref().is_some_and(|l| l.contains(**r)))
                .copied()
                .collect::<std::collections::BTreeSet<Id>>()
        });
        let mut want: std::collections::BTreeSet<Id> = match &held {
            Some(h) => state.difference(h).copied().collect(),
            None => state.clone(),
        };
        let mut said = std::collections::BTreeSet::new();
        for r in &self.records {
            refs_into(r, &mut said);
        }
        want.extend(
            said.into_iter()
                .filter(|r| !held.as_ref().is_some_and(|h| h.contains(r))),
        );
        // A part's names are those its own records create; the baseline's text holds the rest (#3574). The records
        // are lent to the value the names are read from, never copied (#5282).
        let records = Value::Array(std::mem::take(&mut self.records));
        let words = self.words_read(want, &records);
        let Value::Array(records) = records else {
            unreachable!("made above")
        };
        self.records = records;
        let (words, written) = words?;
        let mut held = held.unwrap_or_default();
        held.extend(written.into_iter().filter(|r| state.contains(r)));
        Ok((words, held))
    }
    /// A whole state's words (a baseline's text), and the references among them a reader then holds (#7986).
    fn words_held(&self, value: &Value) -> R<(Vec<u8>, std::collections::BTreeSet<Id>)> {
        self.words_read(refs_of(value), value)
    }
    /// The words of `refs` the public audience can read, then the place names `named` creates; and the references
    /// whose words it holds.
    fn words_read(
        &self,
        refs: std::collections::BTreeSet<Id>,
        named: &Value,
    ) -> R<(Vec<u8>, std::collections::BTreeSet<Id>)> {
        let mut written = std::collections::BTreeSet::new();
        let words = if let Some(store) = &self.text {
            refs.into_iter()
                .filter_map(|r| {
                    // #11111: else the words of the file the world was opened from.
                    let given = || crate::views::names::given_words(self.names.as_ref()?, r);
                    let w = store.read(r, &[]).ok().or_else(given)?;
                    written.insert(r);
                    Some(Value::Array(vec![r.to_value(), Value::Bytes(w)]))
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut words = words;
        if let Some(names) = &self.names {
            words.extend(public_names(named, names).into_iter().map(|(key, text)| {
                Value::Array(vec![Value::Bytes(key.to_vec()), Value::Bytes(text)])
            }));
        }
        Ok((wire(Value::Array(words))?, written))
    }
    fn generation_dir(&self) -> PathBuf {
        self.dir
            .join("g")
            .join(replica::encode::to_hex(&self.baseline_id().0))
    }
    /// The current generation's baseline's SHA-256 and format ([`baseline_identity`]).
    fn baseline_id(&self) -> ([u8; 32], Option<u64>) {
        self.baseline_id
    }
    /// Makes `bytes` the current generation's baseline: the writer keeps what it reads of them, not them (#6012).
    fn set_baseline(&mut self, bytes: &[u8]) {
        self.baseline_id = baseline_identity(bytes);
        #[cfg(test)]
        {
            self.baseline = bytes.to_vec();
        }
    }
    pub fn source_cursor(&self) -> u64 {
        self.cursor
    }
    /// Records `..durable_cursor()` are in published parts: a reopen needs the log from here on (#3837). With the part
    /// writer's thread, parts named by it, never a part still waiting for it.
    pub fn durable_cursor(&self) -> u64 {
        if let Some(a) = &self.anew {
            return a.from;
        }
        match &self.files {
            Some(f) => f.durable.load(std::sync::atomic::Ordering::Acquire),
            None => self.chunk_start,
        }
    }
    /// Whether the current generation is full and nothing is open (#3825).
    fn rollover_due(&self) -> bool {
        self.generation_parts > 0
            && self.player.next() >= self.generation_parts
            && self.chunks.is_empty()
            && !self.force_remainder
    }
    /// Whether the open cut is a new world's first and holds a large world: what it is made of, from its template or
    /// from another world's export. A part holds each thing twice, as the entry that makes it and as its row in the state,
    /// and every visitor of the first generation reads that part (Eden: 3.1 MB on the wire, where its baseline is 1.1).
    /// So such a cut begins the next generation, whose baseline holds it once. Only where the public has nothing yet but
    /// the world's root: later on a generation without a hand-off would make every open page start again.
    fn begins_large(&self) -> bool {
        self.player.next() == 0
            && self.made.len() >= LARGE_FIRST_CUT
            && matches!(self.player.state(), Value::Map(state)
                if matches!(state.get(&2), Some(Value::Array(nodes)) if nodes.len() <= 1))
    }
    /// The sequences of `part`'s entries that put a thing into a closed container or touch one in it, as the view
    /// hub keeps them to their actor (#3915, [`Inside`]): the public is nobody's, so they are left out (#3948). Each
    /// part is followed once, in order, whether or not this generation keeps them out.
    ///
    /// With them, each other entry whose values or events name what one holds, as the public is told it (#9226): the
    /// entry without it, or left out as well when nothing of it is left.
    fn kept_out(
        &mut self,
        part: &Part,
    ) -> (std::collections::BTreeSet<u64>, BTreeMap<u64, Effect>) {
        let (mut out, mut told) = (std::collections::BTreeSet::new(), BTreeMap::new());
        for e in &part.effects {
            let kept = self.inside.apply(e);
            let sequence = e.envelope.sequence;
            if self.hides && kept {
                out.insert(sequence);
                continue;
            }
            // A field its kind keeps to some is nobody's: the entry without it, or left out when nothing is left.
            let mut cut: Option<Effect> = None;
            if self.keeps && self.inside.writes_kept(e) {
                match self.inside.told_kept(e, None) {
                    Some(e) => cut = Some(e),
                    None => {
                        out.insert(sequence);
                        continue;
                    }
                }
            }
            // A ground's tiles that the state gives as sheets are told nowhere else (#10197).
            match self.grounds.borrow().told(cut.as_ref().unwrap_or(e)) {
                Some(Some(e)) => cut = Some(e),
                Some(None) => {
                    out.insert(sequence);
                    continue;
                }
                None => {}
            }
            if self.hides && self.unnames {
                let now = cut.as_ref().unwrap_or(e);
                let named = self.inside.named(now, &[]);
                if !named.is_empty() {
                    match self.inside.told(now, &named, None) {
                        Some(e) => cut = Some(e),
                        None => {
                            out.insert(sequence);
                            continue;
                        }
                    }
                }
            }
            if let Some(e) = cut {
                told.insert(sequence, e);
            }
        }
        (out, told)
    }
    /// The public projection of `tree` by this generation's rule (#3948).
    fn shown(&self, tree: &replica::tree::Tree) -> R<Value> {
        let closed = self.hides.then_some((&self.closed_kinds, self.unnames));
        let keeps = self.keeps.then_some(&self.inside);
        shown(&self.header, closed, keeps, &self.grounds, tree)
    }
    /// This generation's rule for whose tiles everyone may have.
    fn rules(&self) -> Rules<'_> {
        Rules {
            closed: self.hides.then_some(&self.closed_kinds),
            keeps: self.keeps.then_some(&self.inside),
        }
    }
    /// The files the state names that `generation`'s folder does not hold go there, and those it takes `over` from the
    /// generation before: before anything that names them (#10197).
    fn sheets(&self, generation: PathBuf, over: Option<PathBuf>) -> R<()> {
        let mut grounds = self.grounds.borrow_mut();
        let sheets = Sheets {
            generation,
            over: over.map(|from| (from, grounds.go_on())),
            files: grounds.files(),
        };
        if sheets.is_empty() {
            return Ok(());
        }
        drop(grounds);
        self.send(Op::Sheets(sheets))
    }
    /// Whether node `id` of `tree` is kept out of this generation as in a closed container (#3948).
    fn hidden(&self, tree: &replica::tree::Tree, id: Id) -> bool {
        self.hides && self.closed_kinds.hides(tree, id)
    }
    /// The nodes whose fields name a thing the open cut made inside a closed container, or took out of the world from
    /// inside one (#9226): each has another row, though nothing wrote to it. One that goes in or comes out does it by a
    /// leave, whose cut is whole. The tree is read for such a cut alone.
    fn name_one_turned(&self, tree: &replica::tree::Tree) -> Vec<Id> {
        let made = self.made.iter().filter(|id| self.hidden(tree, **id));
        let turned: std::collections::BTreeSet<Id> =
            made.chain(&self.gone_hidden).copied().collect();
        let mut out = Vec::new();
        if turned.is_empty() || !self.unnames {
            return out;
        }
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            todo.extend(tree.children(h).unwrap_or_default());
            if let Some(n) = tree.node(h)
                && n.fields()
                    .values()
                    .any(|v| replica::unnamed::names(v, &|id| turned.contains(&id)))
            {
                out.push(n.id());
            }
        }
        out
    }
    /// The next generation's baseline: the public state now, at the source cursor (#3825).
    fn generation_baseline(&self) -> R<Vec<u8>> {
        replica::stream::public::baseline_in(
            self.grounds.borrow().format(),
            &self.header,
            self.player.state(),
            self.cursor,
        )
    }
    /// What the next generation is made of, `state` being the public state it begins with, in the format `new` (#8092). This thread cuts no
    /// part meanwhile, so every step reads the state, the writer's copy or the words' store in place, copying none, and
    /// half of them run beside the other half: on one thread, never more, as the clock and the answers may have few
    /// processors to share with it. A refusal, or a panic there, is told once both halves are done and before anything
    /// of the new generation is written.
    fn make(&self, state: &Value, new: u64) -> R<Made> {
        let (published, format) = (self.player.state(), self.baseline_id().1);
        let tree = self.canonical.tree();
        #[cfg(test)]
        tests::PANICS.set(tests::MAKE_PANICS.take());
        std::thread::scope(|s| {
            let other = beside(s, move || {
                let digest = replica::stream::public::digest_in(format, published)?;
                Ok((digest, sealed(tree)?))
            });
            let words = self.words_held(state);
            let baseline =
                replica::stream::public::baseline_in(new, &self.header, state, self.cursor);
            let (digest, tree) = other.join("a new generation's seed panicked")?;
            Ok(Made {
                baseline: baseline?,
                words: words?,
                digest,
                tree,
            })
        })
    }
    /// Starts the next generation from `baseline` (#3825), keeping how a live viewer crosses over: the old
    /// generation, the public version and part count it ends at, and its state's digest, which the new baseline's is.
    fn next_generation(
        &mut self,
        baseline: impl AsRef<[u8]>,
        text: Vec<u8>,
        switch: bool,
    ) -> R<()> {
        #[cfg(test)]
        tests::BASELINE_STARTS.set(tests::BASELINE_STARTS.get() + 1);
        let player = PublicPlayer::start(self.header.stored(), baseline.as_ref())?;
        let handoff = self.handoff(self.player.hash()?);
        self.next_generation_with(baseline.as_ref(), Some(player), handoff, text, switch)
    }
    /// [`PublicWriter::next_generation`] with its player already started from `baseline` (#6012); `None`: the writer's
    /// own goes on, `baseline` being made of its state (#8092). `handoff` is [`PublicWriter::handoff`]'s.
    fn next_generation_with(
        &mut self,
        baseline: &[u8],
        player: Option<PublicPlayer>,
        handoff: (Vec<u8>, u64, u64, Vec<u8>),
        text: Vec<u8>,
        switch: bool,
    ) -> R<()> {
        // A generation that begins to keep closed contents out (#3948) holds less than the last: no hand-off, so a
        // viewer starts again from its baseline, as a new viewer does.
        // A baseline in another format has no hand-off either: a viewer re-installs, and a page that cannot read the
        // new format reloads there instead of crossing into parts it cannot read (stream-bytes-t3).
        // The new state in the old generation's digest (#8923: a generation of another format has another digest).
        let digest_same = match &player {
            Some(p) => p.hash_in(self.baseline_id().1)? == handoff.3,
            None => true,
        };
        if !digest_same && !switch {
            return Err(fault("stream-rollover", "baseline digest differs"));
        }
        let same = self.baseline_id().1 == replica::stream::public::baseline_format(baseline);
        self.set_baseline(baseline);
        match player {
            Some(p) => self.player = p,
            None => {
                self.player
                    .go_on(&self.baseline_id.0, &handoff.3, self.cursor)?;
                #[cfg(test)]
                tests::as_started(&self.player, self.header.stored(), baseline);
            }
        }
        // #9486: nor has the first generation of a stream begun anew: there is none before it to cross from.
        let handoff = (self.anew.is_none() && same && digest_same).then_some(handoff);
        self.baseline_text = text;
        self.handoff = handoff;
        self.legacy = None;
        self.migration_cut = None;
        Ok(())
    }
}
