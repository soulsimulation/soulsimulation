//! Trial only: what this thread spent in the asked places since the step began, ns.
#![allow(clippy::disallowed_methods)]
use std::cell::Cell;
thread_local! {
    static NS: Cell<[u64; 18]> = const { Cell::new([0; 18]) };
}
pub const LOAD: usize = 0;
pub const WHOLE: usize = 1;
pub const FIXED: usize = 2;
/// How often the ground's fixed things were read, not a time.
pub const READS: usize = 3;
pub const LEG_NEW: usize = 4;
pub const LEG_OLD: usize = 5;
pub const LEGS: usize = 6;
pub const CORNER: usize = 7;
pub const MISS: usize = 8;
pub const MISS_ASKS: usize = 9;
pub const STAND: usize = 10;
pub const STAND_ASKS: usize = 11;
pub const UNDER: usize = 12;
pub const WALK: usize = 13;
pub const DOORS: usize = 14;
pub const FLOORS: usize = 15;
pub const BUILD: usize = 16;
/// Readings that found something changed.
pub const CHANGED: usize = 17;
thread_local! {
    static ANEW: Cell<bool> = const { Cell::new(false) };
}
/// Whether a leg's crossings are worked out anew for each cell, as before.
pub fn anew() -> bool {
    ANEW.get()
}
/// Both ways, each timed, in turns first; the answers must be the same.
pub fn both(ask: impl Fn() -> bool) -> bool {
    let n = NS.with(|c| c.get()[LEGS]);
    add(LEGS, 1);
    let old = |ask: &dyn Fn() -> bool| {
        ANEW.set(true);
        let r = time(LEG_OLD, ask);
        ANEW.set(false);
        r
    };
    let (was, now) = if n % 2 == 0 {
        let was = old(&ask);
        (was, time(LEG_NEW, &ask))
    } else {
        let now = time(LEG_NEW, &ask);
        (old(&ask), now)
    };
    if was != now {
        eprintln!("long-step: LEG DIFFERS");
    }
    now
}
pub fn add(k: usize, n: u64) {
    NS.with(|c| {
        let mut a = c.get();
        a[k] += n;
        c.set(a);
    });
}
pub fn take() -> [u64; 18] {
    NS.with(|c| c.replace([0; 18]))
}
pub fn time<T>(k: usize, f: impl FnOnce() -> T) -> T {
    let t = std::time::Instant::now();
    let r = f();
    add(k, t.elapsed().as_nanos() as u64);
    r
}
