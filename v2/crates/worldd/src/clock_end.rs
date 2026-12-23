//! The clock thread's end by a panic nothing caught: the world has no clock from then on, so nobody
//! is answered. A served process's watchdog reads it here and ends the process at once by a name of its own
//! (`clock-panicked`), where a tick that is only slow keeps its hard limit (`tick-stalled`).
//!
//! The thread's guard ([`ClockEnd::guard`]) tells it, dropped before the world the thread holds: that one's drop joins
//! the checkpoint's and the view tier's threads, which can take as long as a checkpoint. A panic that is caught on the
//! thread (a unit's, a hook's) drops no guard, so it ends nothing.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};

/// The last panic said on a clock thread: its message and where, on one line.
static WORDS: Mutex<String> = Mutex::new(String::new());

thread_local! {
    static KEPT: Cell<bool> = const { Cell::new(false) };
}

/// Whether a world's clock thread has ended by a panic.
#[derive(Clone, Debug, Default)]
pub struct ClockEnd(Arc<AtomicBool>);

impl ClockEnd {
    /// The words of the panic the clock ended with, once it has.
    pub fn panicked(&self) -> Option<String> {
        self.0
            .load(Ordering::Acquire)
            .then(|| WORDS.lock().unwrap_or_else(|p| p.into_inner()).clone())
    }

    /// Held by the clock thread; dropped by a panic's unwinding, it tells of the end. This thread's panics are kept in
    /// words from the first guard on; what a panic prints is unchanged.
    pub fn guard(&self) -> Guard {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let before = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                if KEPT.try_with(Cell::get).unwrap_or(false) {
                    let p = info.payload();
                    let said = (p.downcast_ref::<&str>().copied())
                        .or_else(|| p.downcast_ref::<String>().map(String::as_str))
                        .unwrap_or("a panic with no words");
                    let at = info
                        .location()
                        .map(|l| format!(" at {}:{}", l.file(), l.line()));
                    *WORDS.lock().unwrap_or_else(|p| p.into_inner()) =
                        format!("{said}{}", at.unwrap_or_default()).replace('\n', " ");
                }
                before(info);
            }));
        });
        KEPT.set(true);
        Guard(self.clone())
    }
}

/// See [`ClockEnd::guard`].
pub struct Guard(ClockEnd);

impl Drop for Guard {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.0.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A caught panic and a plain end tell nothing; one nothing caught is told with its words, before what the thread
    /// holds is dropped.
    #[test]
    fn only_a_panic_nothing_caught_is_the_clocks_end_and_it_is_told_first() {
        struct Held(ClockEnd, std::sync::mpsc::Sender<Option<String>>);
        impl Drop for Held {
            fn drop(&mut self) {
                let _ = self.1.send(self.0.panicked());
            }
        }
        let run = |ends: bool| {
            let end = ClockEnd::default();
            let (tx, rx) = std::sync::mpsc::channel();
            let theirs = end.clone();
            let ran = std::thread::spawn(move || {
                let _held = Held(theirs.clone(), tx);
                let _guard = theirs.guard();
                let _ = std::panic::catch_unwind(|| panic!("caught"));
                assert_eq!(theirs.panicked(), None);
                if ends {
                    panic!("the last\nwords");
                }
            })
            .join();
            assert_eq!(ran.is_err(), ends);
            (rx.recv().expect("what it held was dropped"), end.panicked())
        };
        assert_eq!(run(false), (None, None));
        let (first, after) = run(true);
        let said = first.expect("told before what it held was dropped");
        assert!(
            said.starts_with("the last words at ") && said.contains("clock_end.rs:"),
            "{said}"
        );
        assert_eq!(after, Some(said));
    }
}
