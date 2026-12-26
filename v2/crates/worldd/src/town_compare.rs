//! A look now and then in a running world: whether the ground the edit checker keeps, renewed part by part as edits
//! change it, is the one built whole from the same tree (#10130). It only tells: one line in the log for each look, with
//! how long it took and what differs, where (`worldd: edit-check.town-compared: …`, `edit-check.town-differs: …`), and
//! the counts in the health's `edit_check`. Nothing is stopped or mended by it.
//!
//! At most one an hour, and only when an edit or a load put down has cut ground, floors or buildings again since the
//! last, once none has come for a while; a world where nothing is built is never looked at, and one that sleeps has no
//! process to look with. The checker's thread hands over a copy, which takes it milliseconds; the ground is built whole
//! and compared on a thread of its own, behind every other thread of the world, one body size at a time, in pieces with
//! rests between them ([`rest`]). The worlds of one machine take turns: one looks at a time ([`Turn`]).
//!
//! A look holds one whole ground more than the world does, so none is begun unless [`ROOM`] would be left under the
//! world's memory limit even if the world took as much again as it ever has since its start, and one under way is given
//! up when less than [`FLOOR`] is left: the world comes first. Either is said (`edit-check.town-not-compared: …`) and
//! tried again later.
//!
//! `WORLDD_TOWN_COMPARE_S` sets the seconds between two looks (0: never).
use crate::measures::EDIT_CHECKS;
use crate::memory_room;
use sim::walk::town::{Town, compared::Kept};
use std::cell::Cell;
use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(3600);
/// How soon after the start the first may come.
const FIRST: Duration = Duration::from_secs(600);
/// How long the ground must have stood as it is: edits one after another, for however long, are looked at once, after
/// the last.
const STILL: Duration = Duration::from_secs(20);
/// How soon it asks again while another world of the machine looks, or too little memory is left.
const AGAIN: Duration = Duration::from_secs(60);
/// How much a look works on end, in the time of its core, and how many times as long it then rests: a fifth of a core.
const WORK: Duration = Duration::from_millis(50);
const RESTS: u32 = 4;
/// The file whose lock is the machine's one look, in the folder its worlds share.
const LOCK: &str = "ground-look.lock";
/// The memory that must be left to begin a look, the world at its highest ([`memory_room::left_at_its_highest`]), and
/// to go on with it ([`memory_room::left`]), bytes. The largest one measured took 104 MB.
const ROOM: u64 = 150 << 20;
const FLOOR: u64 = 75 << 20;

pub struct Looks {
    from: Instant,
    when: When,
    /// A look is out, or none can be taken: no other is begun.
    out: Arc<AtomicBool>,
    /// The last look was given up: the ground cut before it is still to be looked at.
    owed: Arc<AtomicBool>,
    /// That too little memory is left was said since the last look was begun.
    short: bool,
    lock: PathBuf,
}

/// When a look is due, in time since the start.
struct When {
    every: Duration,
    next: Duration,
    /// Not asked before this: another world was looking, or too little memory was left.
    again: Duration,
    /// The parts put on the ground as last seen, and since when.
    seen: u64,
    since: Duration,
}

impl When {
    fn new(every: Duration) -> When {
        When {
            every,
            next: FIRST.min(every),
            again: Duration::ZERO,
            seen: 0,
            since: Duration::ZERO,
        }
    }

    /// Whether a look is due at `now`, `parts` put on the ground so far; `cut`: some was cut again since the last look.
    fn due(&mut self, now: Duration, parts: u64, cut: bool) -> bool {
        if parts != self.seen {
            (self.seen, self.since) = (parts, now);
        }
        let still = now - self.since >= STILL.min(self.every);
        cut && !self.every.is_zero() && still && now >= self.next.max(self.again)
    }

    fn begun(&mut self, now: Duration) {
        self.next = now + self.every;
    }

    fn put_off(&mut self, now: Duration) {
        self.again = now + AGAIN.min(self.every);
    }
}

/// The time of a core the looks of this process took, µs.
static WORKED: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The time of a core this thread had taken when it last rested.
    static RESTED: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

/// The time of a core this thread has taken.
fn taken() -> Duration {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    let (s, ns) = (u64::try_from(t.tv_sec), u32::try_from(t.tv_nsec));
    Duration::new(s.unwrap_or(0), ns.unwrap_or(0))
}

/// Before each piece of a look: a rest, [`RESTS`] times as long as the work since the last, once that is [`WORK`];
/// then it goes on only if the world has the memory for it.
fn rest() {
    let now = taken();
    let work = now.saturating_sub(RESTED.get());
    if work >= WORK {
        worked(work);
        RESTED.set(now);
        std::thread::sleep(work * RESTS);
        go_on(memory_room::left());
    }
}

/// What a look is given up with: the memory left, bytes.
struct Short(u64);

/// Gives the look up, from wherever in its work it is, when less than [`FLOOR`] is left. Nothing it holds is locked,
/// and what it built goes with it.
pub(crate) fn go_on(left: Option<u64>) {
    if let Some(left) = left.filter(|l| *l < FLOOR) {
        std::panic::resume_unwind(Box::new(Short(left)));
    }
}

/// How a look ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum End {
    Compared,
    GivenUp,
    Panicked,
}

/// Runs `look`, and gives its line for the log and how it ended.
pub(crate) fn ended(look: impl FnOnce() -> String) -> (String, End) {
    let e = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(look)) {
        Ok(line) => return (line, End::Compared),
        Err(e) => e,
    };
    match e.downcast_ref::<Short>() {
        Some(Short(left)) => {
            let (left, floor) = (left >> 20, FLOOR >> 20);
            let line = format!(
                "worldd: edit-check.town-not-compared: given up, {left} MB left under the world's memory limit and \
                 {floor} needed to go on; tried again later"
            );
            (line, End::GivenUp)
        }
        None => {
            let line = "worldd: comparing the edit checker's ground with one built whole panicked: not compared \
                        again until the next start";
            (line.into(), End::Panicked)
        }
    }
}

fn worked(work: Duration) {
    let us = u64::try_from(work.as_micros()).unwrap_or(u64::MAX);
    WORKED.fetch_add(us, Ordering::Relaxed);
}

/// Whose turn it is among the worlds of this machine.
enum Turn {
    /// This world's, as long as the file is open: the system lets go of its lock with it, also when the world ends.
    Ours(File),
    Another,
}

/// Asks for the machine's one look, by the file at `path`.
fn turn(path: &std::path::Path) -> std::io::Result<Turn> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Turn::Ours(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(Turn::Another),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

/// Puts this thread, and those it starts, behind every other of the world. On Linux alone: elsewhere the call means
/// the whole process.
fn behind_all_others() {
    #[cfg(target_os = "linux")]
    let _ = rustix::process::setpriority_process(None, 19);
}

impl Default for Looks {
    #[allow(clippy::disallowed_methods)] // When to look, in this process's own time: never in the world.
    fn default() -> Looks {
        let set = std::env::var("WORLDD_TOWN_COMPARE_S").ok();
        let every = set.and_then(|s| s.trim().parse().ok());
        Looks {
            from: Instant::now(),
            when: When::new(every.map_or(EVERY, Duration::from_secs)),
            out: Arc::default(),
            owed: Arc::default(),
            short: false,
            lock: std::env::var_os("WORLDS_ROOT")
                .map_or_else(std::env::temp_dir, PathBuf::from)
                .join(LOCK),
        }
    }
}

impl Looks {
    /// The checker's thread, with nothing to do: begins a look at `town`, on which `parts` parts have been put, when
    /// one is due.
    #[allow(clippy::disallowed_methods)] // As in `default`.
    pub fn idle(&mut self, town: &mut Town, parts: u64) {
        let now = self.from.elapsed();
        if self.out.load(Ordering::Acquire) {
            return;
        }
        let cut = town.was_recut() || self.owed.load(Ordering::Relaxed);
        if !self.when.due(now, parts, cut) {
            return;
        }
        if let Err(line) = self.room(memory_room::left_at_its_highest()) {
            if let Some(line) = line {
                eprintln!("{line}");
            }
            return self.when.put_off(now);
        }
        let turn = match turn(&self.lock) {
            Ok(Turn::Ours(file)) => file,
            Ok(Turn::Another) => return self.when.put_off(now),
            Err(e) => {
                self.out.store(true, Ordering::Release);
                eprintln!(
                    "worldd: the edit checker's ground is not compared with one built whole until the next start: \
                     the lock the machine's worlds take turns by: {e}"
                );
                return;
            }
        };
        self.when.begun(now);
        self.short = false;
        self.owed.store(false, Ordering::Relaxed);
        town.take_recut();
        let from = Instant::now();
        let kept = town.kept();
        let handed = from.elapsed();
        let (out, owed) = (Arc::clone(&self.out), Arc::clone(&self.owed));
        out.store(true, Ordering::Release);
        let begun = std::thread::Builder::new()
            .name("town-compare".into())
            .spawn(move || {
                let _turn = turn;
                behind_all_others();
                let (line, end) = ended(|| said(&kept, parts, handed));
                eprintln!("{line}");
                owed.store(end == End::GivenUp, Ordering::Relaxed);
                out.store(end == End::Panicked, Ordering::Release);
            });
        if begun.is_err() {
            self.owed.store(true, Ordering::Relaxed);
            self.out.store(false, Ordering::Release);
        }
    }

    /// Whether the memory `left`, the world at its highest, is enough to begin a look; if not, the line that says so,
    /// the first time.
    fn room(&mut self, left: Option<u64>) -> Result<(), Option<String>> {
        let Some(left) = left.filter(|l| *l < ROOM) else {
            return Ok(());
        };
        let said = std::mem::replace(&mut self.short, true);
        Err((!said).then(|| {
            let (left, room) = (left >> 20, ROOM >> 20);
            format!(
                "worldd: edit-check.town-not-compared: {left} MB left under the world's memory limit when it takes \
                 the most it has since its start, and {room} needed: asked again every minute, said once"
            )
        }))
    }
}

/// Compares, counts it, and gives the line for the log: how long it took, and what differs, where, if anything does.
#[allow(clippy::disallowed_methods)] // A measure of this process, never in the world.
pub(crate) fn said(kept: &Kept, parts: u64, handed: Duration) -> String {
    let from = Instant::now();
    let before = WORKED.load(Ordering::Relaxed);
    RESTED.set(taken());
    let found = sim::pieces::resting(rest, || kept.differences());
    worked(taken().saturating_sub(RESTED.get()));
    let ms = u64::try_from(from.elapsed().as_millis()).unwrap_or(u64::MAX);
    let work = (WORKED.load(Ordering::Relaxed) - before) / 1000;
    let differs = !matches!(&found, Ok(d) if d.is_empty());
    EDIT_CHECKS.compared(ms, differs);
    let handed = handed.as_micros();
    let after = format!(
        "after {parts} parts, handed over in {handed} µs, compared in {ms} ms, {work} of them at work"
    );
    match found {
        Ok(d) => {
            // One that names a place says most.
            let placed = d.iter().find(|x| x.contains(" at x "));
            let Some(first) = placed.or(d.first()) else {
                return format!(
                    "worldd: edit-check.town-compared: as the ground built whole, {after}"
                );
            };
            let first = first.replace('\n', " ");
            format!(
                "worldd: edit-check.town-differs: {} differences from the ground built whole, {after}; the first: \
                 {first:.300}",
                d.len()
            )
        }
        Err(e) => format!(
            "worldd: edit-check.town-differs: the ground could not be built whole, {after}: {e:.300}"
        ),
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)] // The looks' own time, never the world's.
mod tests {
    use super::*;

    #[test]
    fn a_look_waits_for_ground_cut_again_a_still_while_and_the_hour() {
        let s = Duration::from_secs;
        let mut w = When::new(EVERY);
        assert!(!w.due(s(700), 0, false), "nothing was changed");
        assert!(!w.due(s(701), 3, true), "just changed");
        assert!(!w.due(s(715), 4, true), "changed again");
        assert!(!w.due(s(734), 4, true));
        assert!(!w.due(s(735), 4, false), "no ground was cut for it");
        assert!(w.due(s(735), 4, true), "still for 20 s");
        w.put_off(s(735));
        assert!(!w.due(s(794), 4, true), "another world is looking");
        assert!(w.due(s(795), 4, true));
        w.begun(s(795));
        assert!(!w.due(s(4_000), 5, true), "within the hour");
        assert!(!w.due(s(4_395), 5, false), "looked at");
        assert!(w.due(s(4_395), 5, true));
        w.begun(s(4_395));
        for t in 8_000..18_000 {
            let edited = w.due(s(t), t, true);
            assert!(!edited, "edits one after another, at {t}");
        }
        assert!(w.due(s(18_019), 17_999, true), "once, after the last");
        let mut off = When::new(Duration::ZERO);
        assert!(!off.due(s(9_000), 5, true), "switched off");
    }

    #[test]
    fn no_look_is_begun_without_room_for_it_and_that_is_said_once() {
        let mut looks = Looks::default();
        assert_eq!(looks.room(None), Ok(()), "no limit");
        assert_eq!(looks.room(Some(ROOM)), Ok(()));
        let line = looks.room(Some(ROOM - 1)).unwrap_err().unwrap();
        let first = "worldd: edit-check.town-not-compared: 149 MB left ";
        assert!(line.starts_with(first), "{line}");
        assert_eq!(looks.room(Some(0)), Err(None), "said");
        assert_eq!(looks.room(Some(ROOM)), Ok(()), "asked again");
    }

    #[test]
    fn a_look_is_given_up_when_the_memory_runs_low() {
        go_on(None);
        go_on(Some(FLOOR));
        let (line, end) = ended(|| {
            // A look's work is done on threads of its own too.
            std::thread::scope(|s| s.spawn(|| go_on(Some(FLOOR - 1))).join())
                .unwrap_or_else(|e| std::panic::resume_unwind(e));
            "went on".into()
        });
        assert_eq!(end, End::GivenUp, "{line}");
        let first = "worldd: edit-check.town-not-compared: given up, 74 MB left ";
        assert!(line.starts_with(first), "{line}");
        assert_eq!(
            ended(|| "as it was".into()),
            ("as it was".into(), End::Compared)
        );
    }

    #[test]
    fn a_look_rests_four_times_as_long_as_it_works() {
        let (from, before) = (Instant::now(), WORKED.load(Ordering::Relaxed));
        RESTED.set(taken());
        let start = taken();
        while taken() - start < WORK * 4 {
            rest();
        }
        let work = taken() - start;
        let took = from.elapsed();
        assert!(took >= work * 3, "{took:?} for {work:?}");
        assert!(WORKED.load(Ordering::Relaxed) - before >= 150_000);
    }

    #[test]
    fn the_worlds_of_one_machine_look_one_at_a_time() {
        let dir = std::env::temp_dir().join(format!("town-compare-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(LOCK);
        let first = turn(&path).unwrap();
        assert!(matches!(first, Turn::Ours(_)));
        assert!(matches!(turn(&path).unwrap(), Turn::Another));
        drop(first);
        assert!(matches!(turn(&path).unwrap(), Turn::Ours(_)));
        assert!(
            turn(&dir.join("none").join(LOCK)).is_err(),
            "no such folder"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A thread put behind the others leaves them as they were.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_look_runs_behind_the_worlds_other_threads() {
        let of = || rustix::process::getpriority_process(None).unwrap();
        let before = of();
        let there = std::thread::spawn(move || {
            behind_all_others();
            (of(), std::thread::spawn(of).join().unwrap())
        });
        assert_eq!(there.join().unwrap(), (19, 19));
        assert_eq!(of(), before);
    }
}
