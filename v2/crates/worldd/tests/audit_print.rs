//! The auditor's faults and the clock (K21, #3422): a world whose every pass names standing faults runs on
//! the real clock for ten seconds while nobody else can write to its stderr, as when a loaded log reader stands still,
//! so the printer waits at its first line. The clock never waits on a print: the auditor's phase stays far under that
//! wait, and the lines the printer could not take are dropped, counted (`health.json`'s `audit`) and said on stderr
//! once it goes on. `cargo test -p worldd --release --test audit_print -- --nocapture` prints the numbers.
//!
//! The row holds stderr itself, from before the world starts until its run is over (#11984). A fault that stands is
//! written once (#11380), so a printer held up any later may have written its one line already and never wait. The test
//! runs itself again as a child process: the held stderr is the child's, and this process reads what it wrote.

#![allow(clippy::disallowed_methods)]

use std::process::Command;
use std::time::Duration;

use replica::ids::Scope;
use sim::log::Mem;
use worldd::answers::{self, Config};
use worldd::checkers::toggles;
use worldd::measures::{AUDIT, PHASES};

const LINEAGE: Scope = Scope([0x21; 16]);
const CHILD: &str = "WORLDD_AUDIT_CHILD";
const NAME: &str = "the_clock_never_waits_on_the_auditors_prints";
/// Bodies in the world, each holding two things in each hand.
const BODIES: usize = 40;
/// How long the world runs.
const RUN: Duration = Duration::from_secs(10);
/// The printer's queue in the child: a few passes' lines.
const QUEUE: usize = 8;
/// The most the auditor's phase may take of a tick: well under one blocked write (`RUN`), well over its slice
/// (`answers::AUDIT_TIME`, 2 ms), for a loaded machine.
const AUDIT_MOST_US: u64 = 100_000;

/// The printer's gauge in `health.json` (its `audit` that begins with the passes; the phases have one too).
fn gauge(health: &str) -> Option<String> {
    let (_, g) = health.split_once("\"audit\":{\"passes")?;
    let (g, _) = g.split_once('}')?;
    Some(format!("{{\"passes{g}}}"))
}

/// The world, run in the child: its numbers on one line of stdout.
fn child() {
    let mut w = toggles::World::build(1, BODIES, 0);
    let per_pass = w.overfill_hands();
    let mut cfg = Config::new(LINEAGE, 1);
    // 256 nodes a slice, not 64: about a pass a tick, so the printer's short queue fills at once while it is held up.
    cfg.audit = 256;
    cfg.audit_lines = QUEUE;
    // Held by this thread: whatever another thread writes to stderr waits until it is let go.
    let held = std::io::stderr().lock();
    let world = answers::start(w.replica, toggles::rules(), Mem::with(Vec::new()), cfg)
        .expect("the world starts");
    let until = |what: &str, is: &dyn Fn() -> bool| {
        let mut waits = 0;
        while !is() {
            waits += 1;
            assert!(waits < 2_000, "{what} within 10 s");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    // The first tick, so the ticks run are counted from it.
    until("the world ticks", &|| world.beat.read().0 >= 0);
    let (first, _) = world.beat.read();
    std::thread::sleep(RUN);
    let m = world.measures.clone().expect("measures are on");
    let last = world.beat.read().0;
    let ticks = last - first;
    let dropped = AUDIT.drops();
    drop(held);
    // A clock that had waited on the printer ends that tick now, and its phase tells how long it was.
    until("the clock goes on", &|| world.beat.read().0 > last + 1);
    until("the printer catches up", &|| {
        gauge(&m.health(0)).is_none_or(|g| g.contains("\"queued\":0,"))
    });
    let audit = PHASES
        .iter()
        .position(|p| *p == "audit")
        .expect("the audit phase");
    let gauge = gauge(&m.health(0));
    println!(
        "audit-print: {per_pass} faults a pass; {ticks} ticks in {} s; worst tick {} us (p99 {} us); audit phase \
         worst {} us (p99 {} us); auditor {}",
        RUN.as_secs(),
        m.ticks.quantile(1.0),
        m.ticks.quantile(0.99),
        m.phases[audit].quantile(1.0),
        m.phases[audit].quantile(0.99),
        gauge.as_deref().unwrap_or("none"),
    );
    world.stop();
    assert!(
        m.phases[audit].quantile(1.0) < AUDIT_MOST_US,
        "the clock never waited on a print"
    );
    assert!(gauge.is_some(), "health.json carries the printer's gauge");
    assert!(
        dropped > 0,
        "the printer fell behind, and the clock dropped lines rather than wait"
    );
}

#[test]
fn the_clock_never_waits_on_the_auditors_prints() {
    if std::env::var_os(CHILD).is_some() {
        return child();
    }
    let out = Command::new(std::env::current_exe().expect("this test's binary"))
        .args(["--exact", NAME, "--nocapture", "--test-threads", "1"])
        .env(CHILD, "1")
        .output()
        .expect("the child runs");
    let (said, err) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    // The harness writes the test's name on the same line, before its output.
    let numbers = said.lines().find_map(|l| l.split_once("audit-print: "));
    let faults = err
        .lines()
        .filter(|l| l.starts_with("worldd: audit: Fault"))
        .count();
    let said: Vec<&str> = err
        .lines()
        .filter(|l| l.starts_with("worldd: audit:") && !l.starts_with("worldd: audit: Fault"))
        .collect();
    println!("{}", numbers.map_or("no numbers", |(_, n)| n));
    println!(
        "stderr: {faults} fault lines read; {} other audit lines, the last: {:?}",
        said.len(),
        said.last()
    );
    assert!(out.status.success(), "the child passed: {err}");
    assert!(numbers.is_some(), "the child measured its run");
    assert!(faults > 0, "the faults were printed");
    assert!(
        said.iter().any(|l| l.contains("fault lines dropped")),
        "the printer said it dropped lines"
    );
    // souls#7956: every pass's standing faults on one counted line, the first shown and the next two named.
    let counted = format!("({} slot-over-full this pass; also on ", 2 * BODIES);
    assert!(
        err.lines()
            .filter(|l| l.starts_with("worldd: audit: Fault"))
            .all(|l| l.contains(&counted)),
        "each pass's faults are one counted line"
    );
}
