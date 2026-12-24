//! TRIAL, never merged (#10182): what a line's parts take, said and begun anew whenever the test asks.
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

static ALL: Mutex<BTreeMap<&'static str, Vec<u64>>> = Mutex::new(BTreeMap::new());

pub fn took(what: &'static str, began: Instant) {
    let ns = began.elapsed().as_nanos() as u64;
    ALL.lock().unwrap().entry(what).or_default().push(ns);
}

static SEEN: Mutex<[usize; 3]> = Mutex::new([0; 3]);

pub fn seen(n: [usize; 3]) {
    *SEEN.lock().unwrap() = n;
}

pub fn marked() {
    let Some(path) = std::env::var_os("WORLDD_TRIAL_MARK") else { return };
    let Ok(name) = std::fs::read_to_string(&path) else { return };
    let [moving, resting, upon] = *SEEN.lock().unwrap();
    eprintln!("TRIAL cost, {name}: the engine counts {moving} bodies about and {resting} at rest, {upon} of them on things");
    let mut all = ALL.lock().unwrap();
    for (what, v) in all.iter_mut() {
        v.sort_unstable();
        let (n, sum) = (v.len(), v.iter().sum::<u64>());
        let at = |k: usize| v[(n * k / 1000).min(n - 1)];
        eprintln!(
            "TRIAL cost, {name}: {what}: {n} times, mean {} ns, half under {}, 99 of 100 under {}, most {}, all of it {} us",
            sum / n as u64, at(500), at(990), v[n - 1], sum / 1000
        );
    }
    all.clear();
    let _ = std::fs::remove_file(&path);
}
