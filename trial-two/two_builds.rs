//! The same worlds, run by whichever build this file is put into: no weather rule, the same seeds. Each world's log goes to
//! $TWO_OUT; with $TWO_FROM, the logs there are gone on with instead. What they hold is printed.

use super::*;
use std::path::PathBuf;

fn at(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

fn ran(of: &str, cfg: impl Fn() -> Config, hours: (i64, i64), ticks_an_hour: i64) {
    let Some(out) = at("TWO_OUT") else { return };
    let (log, end) = match at("TWO_FROM") {
        Some(from) => (std::fs::read(from.join(of)).unwrap(), hours.1),
        None => (Vec::new(), hours.0),
    };
    let store = Mem::with(log);
    let start = |store: Mem| {
        let lamps = toggles::World::build(1, 3, 0).replica;
        answers::start(lamps, toggles::rules(), store, cfg()).expect("the world starts")
    };
    let w = start(store.clone());
    let end = run_to(&w, end * ticks_an_hour);
    w.stop();
    let log = store.0.lock().unwrap().bytes.clone();
    std::fs::write(out.join(of), &log).unwrap();
    let state: String = end.state.iter().map(|b| format!("{b:02x}")).collect();
    let all = events(&log);
    let of_name = |n: &str| -> Vec<(i64, BTreeMap<u64, Value>)> {
        let these = all.iter().filter(|e| e.1 == n);
        these.map(|e| (e.0 / 60_000_000, e.2.clone())).collect()
    };
    let (weather, days, light) = (
        of_name(sky::EV_WEATHER),
        of_name(sky::EV_DAY),
        of_name(sky::EV_LIGHT),
    );
    let said = format!(
        "tick {} state {state} faults {} panicked {}\nlog {} bytes, {} events\nweather {weather:?}\ndays {days:?}\n\
         light {light:?}\n",
        end.tick, end.faults, end.panicked, log.len(), all.len()
    );
    std::fs::write(out.join(format!("{of}.txt")), &said).unwrap();
    println!(
        "{of}: tick {}, {} bytes, {} events, of them weather {}, new day {}, light {}; faults {}, panicked {}; state {}",
        end.tick, log.len(), all.len(), weather.len(), days.len(), light.len(), end.faults, end.panicked, &state[..16]
    );
}

/// The lamps' world of `heard_sky`, a second a tick: three days, then two more.
fn lamps(seed: u64) -> Config {
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.tick = std::time::Duration::from_secs(1);
    cfg.views = true;
    let mut sky = sky();
    sky.seed = seed;
    cfg.sky = Some(sky);
    cfg.measures = false;
    cfg
}

#[test]
fn lamps_3369() {
    ran("lamps-3369", || lamps(3369), (72, 120), 3_600);
}

#[test]
fn lamps_8250() {
    ran("lamps-8250", || lamps(8250), (72, 120), 3_600);
}

/// Three Souls' bodies on the test world's ground, one of whom speaks, at the bodies' own tick of 50 ms: from 20:00 to
/// 02:00, over a midnight, then an hour more.
fn souls_out(seed: u64) -> Config {
    let mut sky = sky();
    sky.seed = seed;
    sky.cal.origin += 20 * HOUR;
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.tick = std::time::Duration::from_millis(50);
    cfg.bodies = Some(Box::new(bodies));
    cfg.sky = Some(sky);
    cfg.measures = false;
    cfg
}

#[test]
fn souls_3369() {
    ran("souls-3369", || souls_out(3369), (6, 7), 72_000);
}

#[test]
fn souls_8250() {
    ran("souls-8250", || souls_out(8250), (6, 7), 72_000);
}

#[test]
fn souls_7() {
    ran("souls-7", || souls_out(7), (6, 7), 72_000);
}
