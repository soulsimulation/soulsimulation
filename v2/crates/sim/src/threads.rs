//! Threads that may not be had: the world goes on without them.
//!
//! `std::thread::spawn` and a scope's `spawn` panic when the machine gives no thread, and with them ends what called:
//! a tick, a listener, the world. A world's own code asks for a thread in one of three ways, by what is to be done
//! without it:
//!
//! - [`at_start`], for what a world cannot serve without: asked for again for [`START_WITHIN`], then an error that
//!   names the thread and the machine's answer. Never on the clock's thread once the world serves.
//! - [`for_one`], for one connection: it is closed and said, and the others are served. Its peer connects again, and at
//!   once if it can, so whoever takes connections waits a moment before the next.
//! - [`helper`] and [`part`], within a tick or an edit's check: the work is done by the threads there are, the caller's
//!   at least. The outcome never depends on how many there were.
//!
//! A thread whose absence its caller already answers for itself is asked for with `std::thread::Builder`.

use std::io::{Error, Result};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{Builder, JoinHandle, Scope, ScopedJoinHandle};
use std::time::Duration;

/// How long a start asks again for a thread it cannot serve without: shorter than a world may load without a tick (15 s,
/// its watchdog) and without a word (30 s, its unit), so that its end has this reason and not theirs.
pub const START_WITHIN: Duration = Duration::from_secs(10);
/// How long it waits between two asks, and how long a listener that got none waits before its next connection.
const AGAIN_AFTER: Duration = Duration::from_millis(250);

/// Threads the machine did not give since this world's start (each ask that was refused).
pub static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Connections closed because there was no thread for them, since the last that was at work ([`served`]).
static CLOSED: AtomicU64 = AtomicU64::new(0);
/// A test's machine that gives no thread to what asks here. Read in a debug build only.
pub static NONE: AtomicBool = AtomicBool::new(false);

/// What a thread is to do, held here until the thread takes it: std drops it with a thread that was refused.
struct Held<F>(Arc<Mutex<Option<F>>>);

impl<F> Held<F> {
    fn new(f: F) -> Self {
        Self(Arc::new(Mutex::new(Some(f))))
    }

    fn also(&self) -> Self {
        Self(Arc::clone(&self.0))
    }

    /// Done by the one that takes it: the thread, or whoever does its work when it was refused.
    fn run<T>(&self) -> T
    where
        F: FnOnce() -> T,
    {
        let f = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        f.expect("a thread that was refused took nothing")()
    }
}

/// The machine's answer, counted; a test's switch answers in its place.
fn asked<H>(ask: impl FnOnce() -> Result<H>) -> Result<H> {
    let got = if cfg!(debug_assertions) && NONE.load(Relaxed) {
        Err(Error::from(std::io::ErrorKind::WouldBlock))
    } else {
        ask()
    };
    if got.is_err() {
        REFUSED.fetch_add(1, Relaxed);
    }
    got
}

/// A thread a world cannot serve without. Refused, it is asked for again for [`START_WITHIN`]; then the error says
/// which thread it was and what the machine answered, for whoever runs the world.
pub fn at_start<T: Send + 'static>(
    name: &str,
    f: impl FnOnce() -> T + Send + 'static,
) -> std::result::Result<JoinHandle<T>, String> {
    within(name, START_WITHIN, f)
}

fn within<T: Send + 'static>(
    name: &str,
    most: Duration,
    f: impl FnOnce() -> T + Send + 'static,
) -> std::result::Result<JoinHandle<T>, String> {
    let held = Held::new(f);
    let mut waited = Duration::ZERO;
    loop {
        let theirs = held.also();
        let builder = Builder::new().name(name.into());
        match asked(|| builder.spawn(move || theirs.run())) {
            Ok(h) => return Ok(h),
            Err(e) if waited >= most => {
                return Err(format!(
                    "threads.none: the machine gave no thread for `{name}` in {} s: {e}; look at its limits",
                    most.as_secs()
                ));
            }
            Err(e) => {
                if waited.is_zero() {
                    eprintln!(
                        "worldd: threads.none: no thread for `{name}` ({e}); asked for again"
                    );
                }
                std::thread::sleep(AGAIN_AFTER);
                waited += AGAIN_AFTER;
            }
        }
    }
}

/// Serves one connection on a thread of its own. Without one, `f` is dropped and the connection in it closed, the first
/// of a run of them is said, and the caller waits [`AGAIN_AFTER`]: a gateway whose connection is taken and closed makes
/// the next one without a pause of its own. Whether it is served. Only for a listener or a connection's own thread.
pub fn for_one(name: &str, f: impl FnOnce() + Send + 'static) -> bool {
    match asked(|| Builder::new().name(name.into()).spawn(f)) {
        Ok(_) => true,
        Err(e) => {
            if CLOSED.fetch_add(1, Relaxed) == 0 {
                eprintln!(
                    "worldd: threads.none: no thread for a connection (`{name}`: {e}); it is closed, the others go on"
                );
            }
            std::thread::sleep(AGAIN_AFTER);
            false
        }
    }
}

/// A connection has all its threads and is at work: after some that were closed, that is said once, with their number.
pub fn served() {
    // Asked at every frame: the swap only when there is something to say, and by the one that gets the number.
    if CLOSED.load(Relaxed) > 0 {
        let closed = CLOSED.swap(0, Relaxed);
        if closed > 0 {
            eprintln!("worldd: threads: connections are served again; {closed} were closed");
        }
    }
}

/// One more thread for work that several take from one queue; none when the machine gives none, and the caller, which
/// takes from the queue too, does all that is left.
pub fn helper<'s, T: Send + 's>(
    s: &'s Scope<'s, '_>,
    f: impl FnOnce() -> T + Send + 's,
) -> Option<ScopedJoinHandle<'s, T>> {
    asked(|| Builder::new().spawn_scoped(s, f)).ok()
}

/// One share of work that is cut before it is given out: [`Part::join`] gives what it came to.
pub struct Part<'s, T, F>(Option<ScopedJoinHandle<'s, T>>, Held<F>);

/// Gives one share to a thread of its own; the caller does it, when it joins it, if the machine gives none.
pub fn part<'s, T: Send + 's, F: FnOnce() -> T + Send + 's>(
    s: &'s Scope<'s, '_>,
    f: F,
) -> Part<'s, T, F> {
    let held = Held::new(f);
    let theirs = held.also();
    let on = asked(|| Builder::new().spawn_scoped(s, move || theirs.run())).ok();
    Part(on, held)
}

impl<T, F: FnOnce() -> T> Part<'_, T, F> {
    /// What the share came to. A panic in it goes on as the caller's, as it would on one thread.
    pub fn join(self) -> T {
        match self.0 {
            Some(h) => h.join().unwrap_or_else(|p| std::panic::resume_unwind(p)),
            None => self.1.run(),
        }
    }
}

// The switch that gives no thread is a debug build's.
#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;

    /// The switch is the process's: one test holds it at a time.
    static ONE: Mutex<()> = Mutex::new(());
    fn without<T>(f: impl FnOnce() -> T) -> T {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        NONE.store(true, Relaxed);
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        NONE.store(false, Relaxed);
        got.unwrap_or_else(|p| std::panic::resume_unwind(p))
    }

    #[test]
    fn a_start_names_the_thread_it_did_not_get_and_gets_it_as_soon_as_there_is_one() {
        let said = without(|| within("clock", Duration::from_millis(500), || 7).err());
        let said = said.expect("no thread was to be had");
        assert!(
            said.starts_with("threads.none: ") && said.contains("`clock`"),
            "{said}"
        );

        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        NONE.store(true, Relaxed);
        let asks = REFUSED.load(Relaxed);
        std::thread::scope(|s| {
            let got = own(s, || within("clock", Duration::from_secs(20), || 7));
            while REFUSED.load(Relaxed) < asks + 2 {
                std::thread::sleep(Duration::from_millis(5));
            }
            NONE.store(false, Relaxed);
            let h = got
                .join()
                .expect("it went on")
                .expect("a thread, the third time");
            assert_eq!(h.join().expect("it ran"), 7);
        });
    }

    /// A thread of the test's own, asked of std and not of the switch.
    fn own<'s, T: Send + 's>(
        s: &'s Scope<'s, '_>,
        f: impl FnOnce() -> T + Send + 's,
    ) -> ScopedJoinHandle<'s, T> {
        Builder::new().spawn_scoped(s, f).expect("a thread")
    }

    // The wait is real time: a listener's, never the world's.
    #[allow(clippy::disallowed_methods)]
    #[test]
    fn a_connection_without_a_thread_is_closed_and_the_next_one_served() {
        use std::io::{Read as _, Write as _};
        use std::os::unix::net::UnixStream;
        let serve =
            |mut there: UnixStream| for_one("connection", move || _ = there.write_all(b"served"));
        let read = |mut here: UnixStream| {
            let mut got = String::new();
            here.read_to_string(&mut got).expect("the end of it");
            got
        };
        // Two that are closed, each with a wait after it: whoever connects again at once is not let turn in a circle.
        let begun = std::time::Instant::now();
        let closed = without(|| {
            for _ in 0..2 {
                let (here, there) = UnixStream::pair().expect("a pair");
                assert!(!serve(there));
                assert_eq!(read(here), "", "closed, with nothing said on it");
            }
            CLOSED.load(Relaxed)
        });
        assert!(begun.elapsed() >= 2 * AGAIN_AFTER);
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let (here, there) = UnixStream::pair().expect("a pair");
        assert!(serve(there));
        assert_eq!(read(here), "served");
        // Said once it is at work, not when it has the first of its threads.
        assert_eq!((closed, CLOSED.load(Relaxed)), (2, 2));
        served();
        assert_eq!(CLOSED.load(Relaxed), 0);
    }

    #[test]
    fn shared_work_comes_to_the_same_with_no_thread_to_share_it_with() {
        let items: Vec<u64> = (0..1_000).collect();
        let mapped = || crate::par::map(&items, 8, 16, |n| n * n);
        let changed = || {
            let mut own = items.clone();
            let gave = crate::par::map_mut(&mut own, 8, 16, |n| {
                *n += 1;
                *n * 2
            });
            (own, gave)
        };
        let shares = || {
            std::thread::scope(|s| {
                let parts: Vec<_> = items
                    .chunks(100)
                    .map(|c| part(s, move || c.iter().sum::<u64>()))
                    .collect();
                parts.into_iter().map(Part::join).collect::<Vec<_>>()
            })
        };
        assert_eq!(without(mapped), mapped());
        assert_eq!(without(changed), changed());
        assert_eq!(without(shares), shares());
        assert_eq!(shares().iter().sum::<u64>(), 499_500);
    }
}
