//! The world: tree, clock, controllers, movers, log. Native only (Engine v2, #2635). Empty so far (K1, #2638).
#![forbid(unsafe_code)]

pub mod activity;
pub mod assembly;
pub mod audit;
pub mod checkpoint;
pub mod clock;
pub mod commit;
pub mod controller;
pub mod courses;
pub mod daylight;
pub mod edit;
pub mod expiry;
pub mod forms;
pub mod frozen;
pub mod gaits;
pub mod gesture;
pub mod ground;
pub mod host;
pub mod index;
pub mod life;
pub mod links;
pub mod log;
pub mod mover;
pub mod moves;
pub mod orders;
pub mod par;
pub mod planner;
pub mod random;
pub mod reach;
pub mod recorder;
pub mod refresh;
pub mod routes;
pub mod setdown;
pub mod slots;
pub mod speech;
pub mod spots;
pub mod structure;
pub mod text;
pub mod timed;
pub mod timers;
pub mod tracks;
pub mod unit;
pub mod unstick;
pub mod walk;

#[cfg(test)]
mod tests {
    #[test]
    fn builds_as_sim() {
        assert_eq!(env!("CARGO_PKG_NAME"), "sim");
    }
}

/// MEASURE ONLY (#9440): per thread, how often and how long: 0 a ground's reading, 1 the parts seated, 2 boxes added.
pub fn m9440(k: usize, t: std::time::Duration) {
    M9440.with(|m| {
        let mut m = m.borrow_mut();
        m[k].0 += 1;
        m[k].1 += t.as_micros() as u64;
        m[k].2 = m[k].2.max(t.as_micros() as u64);
    });
}
thread_local! {
    pub static M9440: std::cell::RefCell<[(u64, u64, u64); 3]> = const { std::cell::RefCell::new([(0, 0, 0); 3]) };
}
