//! Trial only, never merged: where a long tick's time goes.
#![allow(clippy::disallowed_methods, missing_docs)]
use std::cell::RefCell;
use std::time::Instant;
type Laps = (Option<Instant>, Option<Instant>, Vec<(&'static str, u64)>);
thread_local! { static N: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
/// The nth tree written this tick: `which` of its parts.
pub fn tree(which: usize) {
    const E: [[&str; 5]; 2] = [
        ["entries, 1st tree", "entries, 2nd tree", "entries, 3rd tree", "entries, 4th tree", "entries, later trees"],
        ["balanced, 1st tree", "balanced, 2nd tree", "balanced, 3rd tree", "balanced, 4th tree", "balanced, later trees"],
    ];
    let n = N.get();
    lap(E[which][n.min(4)]);
    if which == 1 {
        N.set(n + 1);
    }
}
thread_local! { static L: RefCell<Laps> = const { RefCell::new((None, None, Vec::new())) }; }
pub fn start() {
    N.set(0);
    L.with(|l| {
        let mut l = l.borrow_mut();
        let now = Instant::now();
        l.0 = Some(now);
        l.1 = Some(now);
        l.2.clear();
    });
}
pub fn lap(name: &'static str) {
    L.with(|l| {
        let mut l = l.borrow_mut();
        let Some(last) = l.1 else { return };
        let now = Instant::now();
        l.1 = Some(now);
        let us = u64::try_from((now - last).as_micros()).unwrap_or(0);
        match l.2.iter_mut().find(|x| x.0 == name) {
            Some(x) => x.1 += us,
            None => l.2.push((name, us)),
        }
    });
}
pub fn done(tick: i64) {
    L.with(|l| {
        let l = l.borrow();
        let Some(from) = l.0 else { return };
        let total = u64::try_from(from.elapsed().as_micros()).unwrap_or(0);
        if total >= 20_000 {
            let mut s = format!("LAPS tick {tick} total {total}");
            for (n, us) in l.2.iter().filter(|x| x.1 >= 200) {
                s += &format!(" | {n} {us}");
            }
            eprintln!("{s}");
        }
    });
}
