//! Only to measure: where a tick's time goes, by stamps on its thread.
#![allow(clippy::disallowed_methods)]
use std::cell::RefCell;
use std::time::Instant;
thread_local! { static LAPS: RefCell<Vec<(&'static str, Instant)>> = const { RefCell::new(Vec::new()) }; }
pub fn start() { LAPS.with(|l| { let mut l = l.borrow_mut(); l.clear(); l.push(("start", Instant::now())); }); }
pub fn lap(name: &'static str) { LAPS.with(|l| { let mut l = l.borrow_mut(); if !l.is_empty() { l.push((name, Instant::now())); } }); }
pub fn done(what: &str) {
    LAPS.with(|l| {
        let mut l = l.borrow_mut();
        if l.len() > 1 && l[0].1.elapsed().as_millis() >= 10 {
            let parts: Vec<String> = l.windows(2).map(|w| (w[1].0, (w[1].1 - w[0].1).as_secs_f64() * 1e3)).filter(|(_, ms)| *ms >= 0.3).map(|(n, ms)| format!("{n} {ms:.1}")).collect();
            eprintln!("{what}: {:.1} ms: {}", l[0].1.elapsed().as_secs_f64() * 1e3, parts.join(", "));
        }
        l.clear();
    });
}
