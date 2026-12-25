//! Trial only: how long named stretches took, summed over all threads.
#![allow(clippy::disallowed_methods)]
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;
static ALL: Mutex<BTreeMap<String, (u128, u64)>> = Mutex::new(BTreeMap::new());
thread_local! { static WHO: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }
pub fn who(s: String) { WHO.with(|w| *w.borrow_mut() = s); }
pub struct On(&'static str, Instant);
pub fn on(name: &'static str) -> On { On(name, Instant::now()) }
impl Drop for On {
    fn drop(&mut self) {
        let d = self.1.elapsed().as_micros();
        let k = WHO.with(|w| format!("{:9} {}", w.borrow(), self.0));
        let mut a = ALL.lock().unwrap();
        let e = a.entry(k).or_default();
        e.0 += d; e.1 += 1;
    }
}
pub fn n(name: &'static str, n: usize) {
    let k = WHO.with(|w| format!("{:9} # {}", w.borrow(), name));
    ALL.lock().unwrap().entry(k).or_default().1 += n as u64;
}
pub fn say() {
    for (k, (us, n)) in std::mem::take(&mut *ALL.lock().unwrap()) {
        println!("    lap {k}: {:.1} ms, {n}", us as f64 / 1e3);
    }
}
pub fn quiet() { ALL.lock().unwrap().clear(); }
