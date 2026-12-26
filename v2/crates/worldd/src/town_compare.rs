//! A look now and then in a running world: whether the ground the edit checker keeps, renewed part by part as edits
//! change it, is the one built whole from the same tree (#10130). It only tells: one line in the log when something
//! differs (`worldd: edit-check.town-differs: …`), and the counts in the health's `edit_check`. Nothing is stopped or
//! mended by it.
//!
//! At most one an hour, only after an edit or a load put down has changed the ground since the last, and once none has
//! come for a while. The checker's thread hands over a copy, which takes it milliseconds; the ground is built whole
//! and compared on a thread of its own, one body size at a time.
//!
//! `WORLDD_TOWN_COMPARE_S` sets the seconds between two looks (0: never).
use crate::measures::EDIT_CHECKS;
use sim::walk::town::{Town, compared::Kept};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(3600);
/// How soon after the start the first may come.
const FIRST: Duration = Duration::from_secs(600);
/// How long the ground must have stood as it is; after twice the time between two looks, none is waited for: where
/// loads are put down all day it never stands still.
const STILL: Duration = Duration::from_secs(20);

pub struct Looks {
    from: Instant,
    when: When,
    /// A look is out, or one panicked: no other is begun.
    out: Arc<AtomicBool>,
}

/// When a look is due, in time since the start.
struct When {
    every: Duration,
    next: Duration,
    /// The parts put on the ground as last seen, since when, and at the last look.
    seen: u64,
    since: Duration,
    looked: u64,
}

impl When {
    fn new(every: Duration) -> When {
        When {
            every,
            next: FIRST.min(every),
            seen: 0,
            since: Duration::ZERO,
            looked: 0,
        }
    }

    /// Whether a look is due at `now`, `parts` put on the ground so far.
    fn due(&mut self, now: Duration, parts: u64) -> bool {
        if parts != self.seen {
            (self.seen, self.since) = (parts, now);
        }
        let still = now - self.since >= STILL.min(self.every);
        if self.every.is_zero()
            || parts == self.looked
            || now < self.next
            || !(still || now >= self.next + self.every)
        {
            return false;
        }
        self.looked = parts;
        self.next = now + self.every;
        true
    }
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
        }
    }
}

impl Looks {
    /// The checker's thread, with nothing to do: begins a look at `town`, on which `parts` parts have been put, when
    /// one is due.
    #[allow(clippy::disallowed_methods)] // As in `default`.
    pub fn idle(&mut self, town: &Town, parts: u64) {
        if self.out.load(Ordering::Acquire) || !self.when.due(self.from.elapsed(), parts) {
            return;
        }
        let kept = town.kept();
        let out = Arc::clone(&self.out);
        out.store(true, Ordering::Release);
        let begun = std::thread::Builder::new()
            .name("town-compare".into())
            .spawn(move || {
                let look = std::panic::AssertUnwindSafe(|| said(&kept, parts));
                match std::panic::catch_unwind(look) {
                    Ok(line) => {
                        line.iter().for_each(|l| eprintln!("{l}"));
                        out.store(false, Ordering::Release);
                    }
                    Err(_) => eprintln!(
                        "worldd: comparing the edit checker's ground with one built whole panicked: not compared \
                         again until the next start"
                    ),
                }
            });
        if begun.is_err() {
            self.out.store(false, Ordering::Release);
        }
    }
}

/// Compares, counts it, and gives the line for the log when something differs or the ground could not be built.
#[allow(clippy::disallowed_methods)] // A measure of this process, never in the world.
pub(crate) fn said(kept: &Kept, parts: u64) -> Option<String> {
    let from = Instant::now();
    let found = kept.differences();
    let ms = u64::try_from(from.elapsed().as_millis()).unwrap_or(u64::MAX);
    let differs = !matches!(&found, Ok(d) if d.is_empty());
    EDIT_CHECKS.compared(ms, differs);
    let after = format!("after {parts} parts, compared in {ms} ms");
    match found {
        Ok(d) => d.first().map(|first| {
            let first = first.replace('\n', " ");
            format!(
                "worldd: edit-check.town-differs: {} differences from the ground built whole, {after}; the first: \
                 {first:.300}",
                d.len()
            )
        }),
        Err(e) => Some(format!(
            "worldd: edit-check.town-differs: the ground could not be built whole, {after}: {e:.300}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_waits_for_a_change_a_still_while_and_the_hour() {
        let s = Duration::from_secs;
        let mut w = When::new(EVERY);
        assert!(!w.due(s(700), 0), "nothing was changed");
        assert!(!w.due(s(701), 3), "just changed");
        assert!(!w.due(s(715), 4), "changed again");
        assert!(!w.due(s(734), 4));
        assert!(w.due(s(735), 4), "still for 20 s");
        assert!(!w.due(s(736), 4), "looked at");
        assert!(!w.due(s(4_000), 5), "within the hour");
        assert!(w.due(s(4_335), 5));
        for t in 4_336..11_535 {
            assert!(!w.due(s(t), t), "loads put down each second, at {t}");
        }
        assert!(
            w.due(s(11_535), 11_535),
            "not waited for longer than two hours"
        );
        assert!(!When::new(Duration::ZERO).due(s(9_000), 5), "switched off");
    }
}
