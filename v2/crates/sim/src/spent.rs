//! Trial only: what this thread spent in the asked places since the step began, ns.
#![allow(clippy::disallowed_methods)]
use std::cell::Cell;
thread_local! {
    static NS: Cell<[u64; 4]> = const { Cell::new([0; 4]) };
}
pub const LOAD: usize = 0;
pub const WHOLE: usize = 1;
pub const FIXED: usize = 2;
/// How often the ground's fixed things were read, not a time.
pub const READS: usize = 3;
pub fn add(k: usize, n: u64) {
    NS.with(|c| {
        let mut a = c.get();
        a[k] += n;
        c.set(a);
    });
}
pub fn take() -> [u64; 4] {
    NS.with(|c| c.replace([0; 4]))
}
pub fn time<T>(k: usize, f: impl FnOnce() -> T) -> T {
    let t = std::time::Instant::now();
    let r = f();
    add(k, t.elapsed().as_nanos() as u64);
    r
}
