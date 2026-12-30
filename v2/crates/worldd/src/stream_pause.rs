//! #11186: a public stream that writes nothing though something waits to be written says so itself.
//!
//! Viewers then see the world stand still, while the world goes on and nothing else is wrong with it. A thread of its
//! own looks, since the two that write the stream may be the ones that are held up: when no part has come out for
//! [`SAY_MS`] while one waits, one line says what it waits for, and one more, once it goes on, how long that took. The
//! pause now and the longest so far are `stream_pause` in `health.json`. A still world has nothing waiting: no line.

use crate::measures::{Named, STREAM, STREAM_NAMED, STREAM_QUEUE, steady_us};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How long nothing is written before it is said: the page says as long after its last part that it waits.
pub const SAY_MS: u64 = 5_000;
/// How often it looks.
const LOOK: Duration = Duration::from_millis(250);
/// A look this late was held up itself (a machine that slept or stood): what it missed is no pause of the stream's.
const LATE_MS: u64 = 2_000;

/// The pause now and the longest of this process, ms; under [`SAY_MS`] neither counts.
static NOW_MS: AtomicU64 = AtomicU64::new(0);
static LONGEST_MS: AtomicU64 = AtomicU64::new(0);

/// `,"stream_pause":{"now_ms":n,"longest_ms":n}`.
pub fn json(o: &mut String) {
    let _ = write!(
        o,
        ",\"stream_pause\":{{\"now_ms\":{},\"longest_ms\":{}}}",
        NOW_MS.load(Ordering::Relaxed),
        LONGEST_MS.load(Ordering::Relaxed)
    );
}

/// The stream as one look finds it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    /// It serves: one that recovers, or has stopped, says that itself.
    pub serves: bool,
    /// The parts handed to be written, and those out, since the process started.
    pub parts: (u64, u64),
    /// The records the stream's own thread has not taken yet.
    pub records: u64,
}

impl Seen {
    pub fn of(serves: bool, named: &Named, records: u64) -> Seen {
        Seen {
            serves,
            parts: named.handed_and_out(),
            records,
        }
    }

    fn now() -> Seen {
        let (queued, _, in_log) = STREAM_QUEUE.now();
        Seen::of(
            STREAM.serves(),
            &STREAM_NAMED,
            queued.saturating_add(in_log),
        )
    }
}

/// What a stream that writes nothing waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum For {
    /// Its part writer: this many parts are cut and not out.
    Writer(u64),
    /// Its own thread: this many records are not taken.
    Records(u64),
}

/// The looks so far: since when something has waited with nothing written, and whether that was said.
#[derive(Debug)]
pub struct Watch {
    /// Parts handed and never out: before the watch (a recovery refused half way), or when the stream stopped and was
    /// opened again. Nobody waits for those.
    lost: u64,
    last: Seen,
    looked: u64,
    since: Option<u64>,
    said: Option<For>,
    /// The pause now, and the longest so far, ms.
    pub now: u64,
    pub longest: u64,
}

impl Watch {
    /// Begun at `at` (ms) with the stream as `seen` and no part under way.
    pub fn new(at: u64, seen: Seen) -> Watch {
        Watch {
            lost: seen.parts.0.saturating_sub(seen.parts.1),
            last: seen,
            looked: at,
            since: None,
            said: None,
            now: 0,
            longest: 0,
        }
    }

    /// A look at `at` (ms): the line to say, if any.
    pub fn look(&mut self, at: u64, seen: Seen) -> Option<String> {
        let gap = at.saturating_sub(self.looked);
        self.looked = at;
        let last = std::mem::replace(&mut self.last, seen);
        if gap > LATE_MS {
            self.since = self.since.map(|s| s.saturating_add(gap));
        }
        let (handed, out) = seen.parts;
        let missing = handed.saturating_sub(out);
        // What a stream that does not serve has under way is lost with it. A look may take a part for lost that is only
        // on its way: once it is out, fewer are missing than that.
        self.lost = if seen.serves {
            self.lost.min(missing)
        } else {
            missing
        };
        let waits = match missing.saturating_sub(self.lost) {
            _ if !seen.serves => None,
            0 if seen.records == 0 => None,
            0 => Some(For::Records(seen.records)),
            parts => Some(For::Writer(parts)),
        };
        // A thread that takes records is not held up, though none of them makes a part.
        let took = matches!(waits, Some(For::Records(n)) if n < last.records);
        let Some(waits) = waits.filter(|_| out == last.parts.1 && !took) else {
            let began = std::mem::replace(&mut self.since, waits.map(|_| at));
            self.now = 0;
            let took = began.map_or(0, |b| at.saturating_sub(b));
            if self.said.is_some() {
                self.longest = self.longest.max(took);
            }
            // A stream that has stopped says so itself; it does not go on.
            return self.said.take().filter(|_| seen.serves).map(|f| {
                format!(
                    "worldd: the public stream goes on after {:.1} s; it waited for {}",
                    took as f64 / 1000.0,
                    match f {
                        For::Writer(_) => "its part writer",
                        For::Records(_) => "its own thread",
                    }
                )
            });
        };
        let since = *self.since.get_or_insert(at);
        let pause = at.saturating_sub(since);
        if pause < SAY_MS {
            return None;
        }
        self.now = pause;
        self.longest = self.longest.max(pause);
        if self.said.is_some() {
            return None;
        }
        self.said = Some(waits);
        Some(format!(
            "worldd: the public stream has written nothing for {:.1} s, its viewers see the world stand still: it waits for {}",
            pause as f64 / 1000.0,
            match waits {
                For::Writer(n) =>
                    format!("its part writer ({n} cut and not yet on the disk, `stream_files`)"),
                For::Records(n) =>
                    format!("its own thread ({n} records not taken, `stream_queue`)"),
            }
        ))
    }
}

/// Watches this process's public stream from now on, on a thread of its own. Called once it serves and its part writer
/// has begun, by the thread that cuts its parts: none is under way.
pub fn watch() {
    let mut w = Watch::new(steady_us() / 1000, Seen::now());
    let run = move || loop {
        std::thread::sleep(LOOK);
        let line = w.look(steady_us() / 1000, Seen::now());
        NOW_MS.store(w.now, Ordering::Relaxed);
        LONGEST_MS.store(w.longest, Ordering::Relaxed);
        if let Some(line) = line {
            eprintln!("{line}");
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("stream-pause".into())
        .spawn(run)
    {
        eprintln!("worldd: a pause of the public stream will not be said: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(handed: u64, out: u64, records: u64) -> Seen {
        Seen {
            serves: true,
            parts: (handed, out),
            records,
        }
    }

    /// The lines of a watch that looks every 250 ms at what `at` finds, with when each was said.
    fn lines(until: u64, at: impl Fn(u64) -> Seen) -> (Vec<(u64, String)>, Watch) {
        let mut w = Watch::new(0, at(0));
        let said = (1..=until / 250)
            .filter_map(|n| w.look(n * 250, at(n * 250)).map(|l| (n * 250, l)))
            .collect();
        (said, w)
    }

    #[test]
    fn a_held_part_writer_is_said_once_and_so_is_its_end() {
        // A part each half second, each out within a look; from 10 s to 18 s none comes out.
        let (said, w) = lines(30_000, |ms| {
            let cut = ms / 500;
            let out = if (10_000..18_000).contains(&ms) {
                20
            } else {
                cut
            };
            seen(cut, out, 0)
        });
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(said[0].0, 15_500, "5 s after the first part that waits");
        assert!(said[0].1.contains("nothing for 5.0 s") && said[0].1.contains("part writer (11 "));
        assert_eq!(said[1].0, 18_000);
        assert!(said[1].1.contains("goes on after 7.5 s"), "{}", said[1].1);
        assert_eq!((w.now, w.longest), (0, 7_500));
    }

    #[test]
    fn a_stream_thread_that_takes_nothing_is_said_and_a_busy_one_is_not() {
        let (said, _) = lines(20_000, |ms| {
            seen(0, 0, if ms < 9_000 { ms / 50 } else { 0 })
        });
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].1.contains("its own thread ("), "{}", said[0].1);
        // Records wait at each look, none of them makes a part, and they are taken.
        let (said, _) = lines(20_000, |ms| seen(0, 0, 1 + ms / 250 % 4));
        assert_eq!(said, []);
    }

    #[test]
    fn nothing_is_said_of_a_still_world_nor_of_a_part_lost_before_the_watch() {
        assert_eq!(lines(60_000, |_| seen(7, 7, 0)).0, []);
        assert_eq!(lines(60_000, |_| seen(8, 7, 0)).0, []);
    }

    #[test]
    fn a_part_lost_when_the_stream_stopped_is_waited_for_by_nobody_once_it_is_back() {
        // Part 11 is refused at 5 s; the stream is back at 9 s, still, and from 20 s to 27 s its writer is held.
        let at = |ms: u64| Seen {
            serves: !(5_000..9_000).contains(&ms),
            ..match ms {
                0..5_000 => seen(ms / 500, ms / 500, 0),
                5_000..20_000 => seen(11, 10, 0),
                20_000..27_000 => seen(12, 10, 0),
                _ => seen(12, 11, 0),
            }
        };
        let (said, _) = lines(40_000, at);
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(said[0].0, 25_000);
        assert!(said[0].1.contains("part writer (1 "), "{}", said[0].1);
        assert_eq!(said[1].0, 27_000);
    }

    #[test]
    fn a_stream_that_stops_says_so_itself_and_a_machine_that_stood_is_no_pause() {
        let (said, w) = lines(20_000, |ms| Seen {
            serves: ms < 8_000,
            ..seen(u64::from(ms > 0), 0, 0)
        });
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(w.now, 0);
        let mut w = Watch::new(0, seen(0, 0, 0));
        assert_eq!(w.look(250, seen(1, 0, 0)), None);
        assert_eq!(w.look(60_250, seen(1, 0, 0)), None, "the look came late");
        assert_eq!(w.look(60_500, seen(1, 1, 0)), None);
        assert_eq!(w.longest, 0);
    }
}
