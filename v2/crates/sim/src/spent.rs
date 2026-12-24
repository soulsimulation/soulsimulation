//! Trial only: what this thread spent in the asked places since the step began, ns.
#![allow(clippy::disallowed_methods)]
use std::cell::Cell;
thread_local! {
    static NS: Cell<[u64; 28]> = const { Cell::new([0; 28]) };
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
pub const LEGS_OLD: usize = 18;
pub const WAYS: usize = 19;
/// Ways not found near the line.
pub const FAR: usize = 20;
pub const BARE_NEW: usize = 21;
pub const BARE_OLD: usize = 22;
pub const PATCH_NEW: usize = 23;
pub const PATCH_OLD: usize = 24;
pub const LOADS: usize = 25;
pub const NONE: usize = 26;
pub const EXTRA: usize = 27;
thread_local! {
    static ALL: Cell<u64> = const { Cell::new(0) };
}
/// One way in eight is also taken as if its ground were not level.
pub fn eighth() -> bool {
    ALL.set(ALL.get() + 1);
    ALL.get() % 8 == 0
}
thread_local! {
    static ANEW: Cell<bool> = const { Cell::new(false) };
}
/// Whether a leg's crossings are worked out anew for each cell, as before.
pub fn anew() -> bool {
    ANEW.get()
}
/// One way more, and whether the new search goes first this time.
pub fn turn() -> bool {
    add(WAYS, 1);
    NS.with(|c| c.get()[WAYS]) % 2 == 0
}
pub fn add(k: usize, n: u64) {
    NS.with(|c| {
        let mut a = c.get();
        a[k] += n;
        c.set(a);
    });
}
pub fn take() -> [u64; 28] {
    NS.with(|c| c.replace([0; 28]))
}
pub fn time<T>(k: usize, f: impl FnOnce() -> T) -> T {
    let t = std::time::Instant::now();
    let r = f();
    add(k, t.elapsed().as_nanos() as u64);
    r
}
