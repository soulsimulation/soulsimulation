//! #9464: a world that ended itself on the load it was setting down comes up at its next start.
//!
//! The clock names each load it begins to set down ([`Work`]). When the watchdog ends the process it writes that name
//! beside the log ([`FILE`]), and the next start reads it: the same build leaves that load held, which it writes on
//! the crew's node ([`Left`]), so from then on the log alone says it. A note of another build, of a load that is no
//! longer held, or one that does not read changes nothing: it is said once and removed. No other end writes one.
//!
//! A load whose crew's ask ended the world again is never worked out on the clock unseen: once its last holder asks to
//! leave, the same work is done on a copy beside the clock ([`Trial`]), and the clock does it only if that was quick.

use crate::measures::steady_us;
use replica::encode::{Name, Value, from_hex, to_hex};
use replica::ids::{Id, Scope};
use replica::rules::json;
use replica::tree::Tree;
use replica::world_model::show;
use sim::activity::carry::{Carry, Fixed};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, OnceLock};

/// The note's file, in the world's folder.
pub const FILE: &str = "tick-stalled.json";
const FORMAT: &str = "souls/tick-stalled/1";

/// Why a load is left held, and the refusal of a set-down asked of it once it is held for good.
pub const TOO_LONG: &str = "carry.set-down-too-long";
/// The same on the crew's node, where a name is a qualified one.
const TOO_LONG_NAME: &str = "souls:set-down-too-long";

/// A tick that hung for less than this on every load it set down hung on something else: no note, µs.
const WORTH_NAMING: u64 = 1_000_000;

/// One set-down under way or over: the crew, the load, and when it began and ended, µs of the steady clock.
type Spell = (Id, Id, u64, Option<u64>);

/// The loads the clock has begun to set down in the tick under way.
#[derive(Debug, Default)]
pub struct Work(Mutex<Vec<Spell>>);

/// A set-down under way, until it is dropped.
pub struct On(Arc<Work>, usize);

impl Drop for On {
    fn drop(&mut self) {
        if let Some(s) = self.0.spells().get_mut(self.1) {
            s.3 = Some(steady_us());
        }
    }
}

impl Work {
    fn spells(&self) -> std::sync::MutexGuard<'_, Vec<Spell>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A tick begins: nothing is under way.
    pub fn tick(&self) {
        self.spells().clear();
    }

    /// The clock begins to work out where `crew`'s `load` can be set down.
    pub fn on(self: &Arc<Self>, crew: Id, load: Id) -> On {
        let mut w = self.spells();
        w.push((crew, load, steady_us(), None));
        let on = On(self.clone(), w.len() - 1);
        drop(w);
        #[cfg(debug_assertions)]
        test_slow(load);
        on
    }

    /// The crew and load the tick under way has spent longest on, at `now`, µs.
    fn longest(&self, now: u64) -> Option<(Id, Id)> {
        self.spells()
            .iter()
            .map(|(c, l, from, to)| (to.unwrap_or(now).saturating_sub(*from), (*c, *l)))
            .filter(|(took, _)| *took >= WORTH_NAMING)
            .max_by_key(|(took, _)| *took)
            .map(|(_, on)| on)
    }
}

/// A debug build's slow set-down: `WORLDD_TEST_SET_DOWN_MS` is `<ms>`, or `<ms>@<load>` for one load only.
#[cfg(debug_assertions)]
fn test_slow(load: Id) {
    let Ok(v) = std::env::var("WORLDD_TEST_SET_DOWN_MS") else {
        return;
    };
    let (ms, only) = v.split_once('@').map_or((&*v, None), |(m, l)| (m, Some(l)));
    if only.is_none_or(|l| l == show(load))
        && let Ok(ms) = ms.parse()
    {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// What the watchdog wrote as it ended a world on a load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub build: String,
    pub crew: Id,
    pub load: Id,
    /// When, unix ms: the note's own name, so one is never taken twice.
    pub at: u64,
}

fn id_json(id: Id) -> json::Value {
    json::Value::s(&format!("{}-{}", to_hex(&id.scope().0), id.counter()))
}

fn id_of(v: Option<&json::Value>) -> Option<Id> {
    let (scope, counter) = v?.str()?.split_once('-')?;
    Id::new(
        Scope(from_hex(scope).ok()?.try_into().ok()?),
        counter.parse().ok()?,
    )
}

impl Note {
    fn to_json(&self) -> String {
        json::Value::object([
            ("format", json::Value::s(FORMAT)),
            ("build", json::Value::s(&self.build)),
            ("crew", id_json(self.crew)),
            ("load", id_json(self.load)),
            ("at_unix_ms", json::Value::Int(i128::from(self.at))),
        ])
        .to_json()
    }

    fn parse(text: &str) -> Option<Note> {
        let v = json::parse(text).ok()?;
        if v.get("format")?.str()? != FORMAT {
            return None;
        }
        let json::Value::Int(at) = v.get("at_unix_ms")? else {
            return None;
        };
        Some(Note {
            build: v.get("build")?.str()?.to_owned(),
            crew: id_of(v.get("crew"))?,
            load: id_of(v.get("load"))?,
            at: u64::try_from(*at).ok()?,
        })
    }
}

/// The watchdog's last act: notes in `dir` the load the tick under way spent longest on, if it was on one. Waits for
/// the disk at most `within`: a stalled one never keeps the process from its end.
pub fn note(dir: &Path, build: &str, work: &Work, at: u64, within: std::time::Duration) {
    let Some((crew, load)) = work.longest(steady_us()) else {
        return;
    };
    let note = Note {
        build: build.to_owned(),
        crew,
        load,
        at,
    };
    let (path, tmp) = (dir.join(FILE), dir.join(format!("{FILE}.tmp")));
    let (done, wrote) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().spawn(move || {
        let r = std::fs::write(&tmp, note.to_json()).and_then(|()| std::fs::rename(&tmp, &path));
        let _ = done.send(r.is_ok());
    });
    let _ = wrote.recv_timeout(within);
}

/// The note a start finds in `dir`, said once; one that does not read is said and removed, and stops nothing.
pub fn read(dir: &Path) -> Option<Note> {
    let path = dir.join(FILE);
    let text = match std::fs::read(&path) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            eprintln!("worldd: {FILE} was not read, and is ignored: {e}");
            return None;
        }
    };
    let Some(note) = Note::parse(&text) else {
        eprintln!("worldd: {FILE} is damaged, and is ignored");
        remove(dir);
        return None;
    };
    eprintln!(
        "worldd: the run before ended itself: a tick passed the watchdog's limit while {} was being set down for {}",
        show(note.load),
        show(note.crew)
    );
    let _ = BEFORE.set(format!(
        "{{\"at_unix_ms\":{},\"crew\":\"{}\",\"load\":\"{}\"}}",
        note.at,
        show(note.crew),
        show(note.load)
    ));
    Some(note)
}

/// Removes the note in `dir`: it says nothing any more.
pub fn remove(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(FILE));
}

/// What the note this start found said, for `health.json`.
static BEFORE: OnceLock<String> = OnceLock::new();
/// How many loads this world leaves held, and how many of them whatever their crews ask ([`Tried::for_good`]).
pub static LEFT: AtomicU64 = AtomicU64::new(0);
pub static FOR_GOOD: AtomicU64 = AtomicU64::new(0);

/// `,"left_held":{"loads":n,"for_good":n,"ended_before":{...}}`; nothing where there is neither.
pub(crate) fn json(o: &mut String) {
    let (n, before) = (LEFT.load(Ordering::Relaxed), BEFORE.get());
    if n > 0 || before.is_some() {
        let good = FOR_GOOD.load(Ordering::Relaxed);
        o.push_str(&format!(
            ",\"left_held\":{{\"loads\":{n},\"for_good\":{good}"
        ));
        if let Some(b) = before {
            o.push_str(&format!(",\"ended_before\":{b}"));
        }
        o.push('}');
    }
}

/// How far this build has got with a load it left held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tried {
    /// Left out by a start: its crew's ask or leave has it tried once more.
    No,
    /// A run ended itself so again as the crew asked or left: tried beside the clock only.
    Asked,
    /// Seen to be quick beside the clock ([`Trial`]): the clock sets it down.
    Fits,
    /// A run ended itself even so: tried by another build only.
    Ended,
}

impl Tried {
    /// At the next start of the same build, `told` by a new note that the run before ended itself on this load.
    pub fn at_start(self, told: bool) -> Tried {
        match (self, told) {
            (Tried::No, true) | (Tried::Fits, false) => Tried::Asked,
            (Tried::Fits, true) => Tried::Ended,
            (t, _) => t,
        }
    }

    /// How often this build has ended itself on the load: once before it was first left out, then at most once for its
    /// crew's ask or leave and once after it was seen to be quick. [`MOST_ENDS`] is the most there can be.
    pub fn ends(self) -> u32 {
        match self {
            Tried::No => 1,
            Tried::Asked | Tried::Fits => 2,
            Tried::Ended => MOST_ENDS,
        }
    }

    /// Held whatever its crew asks.
    pub fn for_good(self) -> bool {
        matches!(self, Tried::Asked | Tried::Ended)
    }

    fn of(n: u64) -> Option<Tried> {
        [Tried::No, Tried::Asked, Tried::Fits, Tried::Ended]
            .into_iter()
            .find(|t| *t as u64 == n)
    }
}

/// The most often one load can end the world under one build.
pub const MOST_ENDS: u32 = 3;

/// The longest a set-down may take beside the clock for the clock to take it on, µs: a fifteenth of the watchdog's
/// limit, as the clock works some of it out more than once.
pub const QUICK: u64 = 1_000_000;
/// How long after one trial of a load the next begins, µs of world time.
pub const TRIAL_EVERY: i64 = 60_000_000;

/// A set-down worked out on a copy of the world, on a thread of its own: how long it takes, and nothing else. The
/// landing itself is judged as every one is, once the clock takes it on.
pub struct Trial {
    /// None once it is back.
    back: Option<Mutex<Receiver<u64>>>,
    /// When the next may begin.
    pub again: i64,
}

/// Scratch measurement, not for main: a restart's first load, tried again and again with the allocator's bytes read.
pub(crate) type Probe = (Carry, Option<super::engine::Here>, i64, u32);
thread_local! {
    pub(crate) static PROBE: std::cell::RefCell<Option<Probe>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn probe(tree: &Tree, now: i64, transfer: impl FnOnce() -> Option<Id>) {
    PROBE.with_borrow_mut(|p| {
        let Some((carry, here, next, n)) = p.as_mut() else {
            return;
        };
        if now < *next || *n >= 6 {
            return;
        }
        *next = now + 15_000_000;
        *n += 1;
        let n = *n;
        let Some(transfer) = transfer() else { return };
        let mb = || {
            let (used, held) = crate::measures::MEMORY.get().and_then(|m| m()).unwrap_or((0, 0));
            (used >> 20, held >> 20)
        };
        let before = mb();
        let from = steady_us();
        let copy = tree.frozen();
        let copied = steady_us() - from;
        let mut t = Trial::begin(carry.planning_copy(), copy, *here, now, transfer);
        let began = steady_us();
        std::thread::spawn(move || {
            let mut peak = before;
            let mut quick = None;
            while quick.is_none() {
                quick = t.answer();
                let m = mb();
                peak = (peak.0.max(m.0), peak.1.max(m.1));
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let took = (steady_us() - began) / 1000;
            std::thread::sleep(std::time::Duration::from_secs(1));
            let after = mb();
            std::thread::sleep(std::time::Duration::from_secs(11));
            let later = mb();
            eprintln!(
                "worldd: carry trial {n}: quick {quick:?}, copy on the clock {copied} us, whole {took} ms; MB (in use, held): before {before:?} peak {peak:?} after 1 s {after:?} after 12 s {later:?}"
            );
        });
    });
}

impl Trial {
    /// Begins one of `carry`'s break-off at `now`, `here` where its crew's node was found.
    pub fn begin(
        mut carry: Carry,
        mut tree: Tree,
        here: Option<super::engine::Here>,
        now: i64,
        transfer: Id,
    ) -> Trial {
        let (tx, rx) = channel();
        let on = std::thread::Builder::new()
            .name("set-down-trial".into())
            .spawn(move || {
                // The clock keeps the ground's boxes between readings, so the first here is not counted.
                let _ = Fixed::of(&tree, carry.ground);
                let from = steady_us();
                #[cfg(debug_assertions)]
                test_slow(carry.board);
                if let Ok(fixed) = Fixed::of(&tree, carry.ground) {
                    let _ = carry.release_borne(&fixed, here);
                    // Every place beside, none taken: the most that search can cost.
                    let nobody = |_: &_| std::collections::BTreeSet::new();
                    let _ = carry.clear_asides(here, &fixed, nobody, |_, _| false, 1);
                }
                let ground = carry.ground;
                if let Ok(Some((_, end))) =
                    carry.release(&tree, now, ground, here, "souls:world-restarted")
                {
                    let _ = carry.lower(&mut tree, end, || Ok(transfer));
                }
                let _ = tx.send(steady_us().saturating_sub(from));
            });
        Trial {
            back: on.is_ok().then(|| Mutex::new(rx)),
            again: now.saturating_add(TRIAL_EVERY),
        }
    }

    /// Whether it is still at work.
    pub fn out(&self) -> bool {
        self.back.is_some()
    }

    /// Whether the set-down was quick, once, when it is back.
    pub fn answer(&mut self) -> Option<bool> {
        let got = self
            .back
            .as_ref()?
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .try_recv();
        let quick = match got {
            Ok(took) => took <= QUICK,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => false,
        };
        self.back = None;
        Some(quick)
    }
}

/// What a crew's node says of a load a start left held ([`sim::activity::carry::F_LEFT_HELD`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// The load; none once it is out of the crew's slot.
    pub load: Option<Id>,
    pub build: String,
    pub tried: Tried,
    /// The note that said so.
    pub at: u64,
}

impl Left {
    pub fn to_value(&self) -> Value {
        let at = Value::Uint(self.at);
        Value::Array(match self.load {
            Some(load) => vec![
                load.to_value(),
                Value::Text(Name::new(TOO_LONG_NAME).expect("a name")),
                Value::Bytes(self.build.as_bytes().to_vec()),
                Value::Uint(self.tried as u64),
                at,
            ],
            None => vec![at],
        })
    }

    /// The same, its load out of the crew's slot.
    pub fn over(self) -> Left {
        Left { load: None, ..self }
    }

    /// What `crew`'s node says, if it says so.
    pub fn of(tree: &Tree, crew: Id) -> Option<Left> {
        let n = tree.handle(crew).and_then(|h| tree.node(h))?;
        Left::read(n.fields().get(&sim::activity::carry::F_LEFT_HELD)?)
    }

    /// [`Left::to_value`] read back.
    pub fn read(v: &Value) -> Option<Left> {
        let Value::Array(v) = v else {
            return None;
        };
        match v.as_slice() {
            [Value::Uint(at)] => Some(Left {
                load: None,
                build: String::new(),
                tried: Tried::No,
                at: *at,
            }),
            [
                load,
                Value::Text(_),
                Value::Bytes(build),
                Value::Uint(tried),
                Value::Uint(at),
            ] => Some(Left {
                load: Some(replica::effects::read_id(load).ok()?),
                build: String::from_utf8(build.clone()).ok()?,
                tried: Tried::of(*tried)?,
                at: *at,
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).unwrap()
    }

    #[test]
    fn i9464_what_was_tried_reads_back_and_a_quick_one_that_ends_a_run_is_the_last() {
        use Tried::*;
        for tried in [No, Asked, Fits, Ended] {
            let left = Left {
                load: Some(id(2)),
                build: "b".into(),
                tried,
                at: 5,
            };
            assert_eq!(Left::read(&left.to_value()), Some(left));
        }
        let told = [No, Asked, Fits, Ended].map(|t| t.at_start(true));
        assert_eq!(told, [Asked, Asked, Ended, Ended]);
        let untold = [No, Asked, Fits, Ended].map(|t| t.at_start(false));
        assert_eq!(untold, [No, Asked, Asked, Ended]);
    }

    /// However starts, asks, leaves and trials follow one another, one load ends the world at most three times: the
    /// clock works out only a load that is not held for good, and each end is one more.
    #[test]
    fn i9464_one_load_ends_the_world_at_most_three_times() {
        // Where a load can be: its state and how often it has ended the world. The first end leaves it out.
        let mut seen = vec![(Tried::No, 1)];
        let mut at = 0;
        while let Some(&(t, ends)) = seen.get(at) {
            at += 1;
            assert_eq!(t.ends(), ends, "{t:?}");
            let mut next = vec![(t.at_start(false), ends)];
            if !t.for_good() {
                next.push((t.at_start(true), ends + 1));
            }
            if t == Tried::Asked {
                next.push((Tried::Fits, ends));
            }
            for n in next {
                if !seen.contains(&n) {
                    seen.push(n);
                }
            }
        }
        assert_eq!(seen.iter().map(|s| s.1).max(), Some(MOST_ENDS));
        assert_eq!(MOST_ENDS, 3);
    }

    #[test]
    fn i9464_a_note_reads_back_and_a_damaged_one_is_ignored_and_removed() {
        let d = std::env::temp_dir().join(format!("i9464-note-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(read(&d), None, "none there");
        let w = Arc::new(Work::default());
        let second = std::time::Duration::from_secs(10);
        note(&d, "b1", &w, 5, second);
        assert_eq!(read(&d), None, "the tick was on no load");
        w.spells().push((id(1), id(2), 0, None));
        note(&d, "b1", &w, 5, second);
        let n = read(&d).expect("the note");
        assert_eq!((n.crew, n.load, n.at, &*n.build), (id(1), id(2), 5, "b1"));
        w.tick();
        assert_eq!(w.longest(steady_us()), None);
        let whole = std::fs::read(d.join(FILE)).unwrap();
        for bad in [
            &b""[..],
            b"{",
            b"{}",
            b"\xff\xfe",
            &whole[..whole.len() / 2],
        ] {
            std::fs::write(d.join(FILE), bad).unwrap();
            assert_eq!(read(&d), None, "{bad:?}");
            assert!(!d.join(FILE).exists(), "removed, so said once");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A disk that takes nothing at that moment, here a pipe nobody reads in the file's place, holds the end of the
    /// process up no longer than it is given; a write that fails, as on a full disk, not at all. Neither leaves a note.
    // Real time: how long the end of a process is held up.
    #[allow(clippy::disallowed_methods)]
    #[test]
    fn i9464_a_stuck_or_failing_disk_never_holds_up_the_end() {
        use std::time::{Duration, Instant};
        let d = std::env::temp_dir().join(format!("i9464-stuck-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let w = Work(Mutex::new(vec![(id(1), id(2), 0, None)]));
        let tmp = d.join(format!("{FILE}.tmp"));
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&tmp)
                .status()
                .unwrap()
                .success()
        );
        let took = |within: Duration| {
            let at = Instant::now();
            note(&d, "b1", &w, 5, within);
            at.elapsed()
        };
        let stuck = took(Duration::from_millis(200));
        assert!(
            stuck >= Duration::from_millis(200),
            "it was stuck: {stuck:?}"
        );
        assert!(stuck < Duration::from_secs(5), "and given up: {stuck:?}");
        assert!(!d.join(FILE).exists());
        std::fs::remove_file(&tmp).unwrap();
        std::fs::create_dir(&tmp).unwrap();
        let failed = took(Duration::from_secs(20));
        assert!(
            failed < Duration::from_secs(10),
            "failed at once: {failed:?}"
        );
        assert_eq!(read(&d), None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn i9464_the_note_names_the_load_the_tick_spent_longest_on() {
        let w = Work(Mutex::new(vec![
            (id(1), id(2), 0, Some(10)),
            (id(3), id(4), 10, Some(1_500_010)),
            (id(5), id(6), 1_600_000, None),
        ]));
        assert_eq!(w.longest(1_700_000), Some((id(3), id(4))));
        assert_eq!(w.longest(9_000_000), Some((id(5), id(6))));
        w.tick();
        w.spells().push((id(1), id(2), 0, Some(10)));
        assert_eq!(
            w.longest(9_000_000),
            None,
            "the tick hung on something else"
        );
    }
}
