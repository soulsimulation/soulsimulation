//! Trial only: what this thread spent in the asked places since the step began, ns, old way beside new way.
#![allow(clippy::disallowed_methods)]
use std::cell::Cell;
thread_local! {
    static NS: Cell<[u64; 11]> = const { Cell::new([0; 11]) };
}
pub const LEG_OLD: usize = 0;
pub const LEG_NEW: usize = 1;
pub const SPOT_OLD: usize = 2;
pub const SPOT_NEW: usize = 3;
pub const LOAD: usize = 4;
pub const WHOLE: usize = 5;
pub const WHOLE_IN_LOAD: usize = 6;
pub const FIXED: usize = 7;
/// Counts, not times.
pub const LEGS_YES: usize = 8;
pub const LEGS_ONLY_NOW: usize = 9;
pub const DIFFER: usize = 10;
pub fn add(k: usize, n: u64) {
    NS.with(|c| {
        let mut a = c.get();
        a[k] += n;
        c.set(a);
    });
}
pub fn all() -> [u64; 11] {
    NS.with(Cell::get)
}
pub fn take() -> [u64; 11] {
    NS.with(|c| c.replace([0; 11]))
}
pub fn time<T>(k: usize, f: impl FnOnce() -> T) -> T {
    let t = std::time::Instant::now();
    let r = f();
    add(k, t.elapsed().as_nanos() as u64);
    r
}
