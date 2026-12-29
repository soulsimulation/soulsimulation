//! #10895: a world whose weather goes by a rule of its own, in the running tick: it rains there every evening, a world
//! without one writes the same whether or not its server runs them, and a rule that goes wrong is a day of the core's own weather.

use super::rule_module::{ANSWERS, LOOPS, module};
use super::*;
use replica::addons::{F_ADDONS, Named, Question};
use replica::effects::{Body as EffectBody, Change};
use replica::ids::sha256;
use std::path::{Path, PathBuf};
use std::slice::from_ref;
use worldd::addons::{FOLDER, Start, Wishes};

/// Rain from 18:00 to 20:00, clear otherwise.
const EVENING: [i64; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0];
/// An hour of one-second ticks.
const HOURS: i64 = 3_600;

/// An empty world folder of the test `of`.
pub(super) fn folder(of: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("own-rule-{of}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(FOLDER)).unwrap();
    dir
}

/// `bytes` kept in the world folder `dir` as `worldd addon` keeps a rule called `called`.
pub(super) fn kept(dir: &Path, called: &str, bytes: &[u8]) -> Named {
    let mut module = vec![0x12, 32];
    module.extend(sha256(bytes));
    let file = format!("{}.wasm", replica::encode::to_hex(&module));
    std::fs::write(dir.join(FOLDER).join(file), bytes).unwrap();
    Named {
        name: name(called),
        module,
    }
}

/// [`sky_world`] without its views, on a server that runs rules when `start` is given.
fn world(store: Mem, start: Option<Start>, sky: daylight::Config) -> World {
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.tick = std::time::Duration::from_secs(1);
    cfg.sky = Some(sky);
    cfg.measures = false;
    cfg.addons = start;
    let lamps = toggles::World::build(1, 3, 0).replica;
    answers::start(lamps, toggles::rules(), store, cfg).expect("the world starts")
}

/// The log of a world gone on from `log` to the tick `end`.
fn ran(log: Vec<u8>, start: Option<Start>, end: i64) -> Vec<u8> {
    ran_under(sky(), log, start, end)
}

/// [`ran`] for a world whose settings of the sky are `sky`.
pub(super) fn ran_under(
    sky: daylight::Config,
    log: Vec<u8>,
    start: Option<Start>,
    end: i64,
) -> Vec<u8> {
    let store = Mem::with(log);
    let w = world(store.clone(), start, sky);
    run_to(&w, end);
    w.stop();
    store.0.lock().unwrap().bytes.clone()
}

/// A start for the rules of the world folder `dir` whose `world.json` wishes nothing, or this for its weather.
pub(super) fn asks(dir: &Path, asked: Option<Option<&Named>>) -> Option<Start> {
    match asked {
        Some(asked) => given(dir, Question::Weather, asked),
        None => Some(Start {
            dir: dir.to_owned(),
            asked: Wishes::new(),
        }),
    }
}

/// A start for the rules of the world folder `dir` whose `world.json` wishes `rule` for `question`.
pub(super) fn given(dir: &Path, question: Question, rule: Option<&Named>) -> Option<Start> {
    Some(Start {
        dir: dir.to_owned(),
        asked: Wishes::from([(question, rule.cloned())]),
    })
}

/// Each change of weather after world time 0: its time in hours, and its kind.
fn weathers(log: &[u8]) -> Vec<(i64, String)> {
    (events(log).into_iter())
        .filter(|e| e.0 > 0 && e.1 == sky::EV_WEATHER)
        .map(|e| match &e.2[&1] {
            Value::Text(kind) => (e.0 / HOUR, kind.as_str().to_owned()),
            other => panic!("a kind: {other:?}"),
        })
        .collect()
}

/// What the log sets on the root as the world's rule, in order: its name, or none, and since when.
fn written(log: &[u8]) -> Vec<(Option<String>, i64)> {
    let mut out = Vec::new();
    for e in entries(log) {
        let EffectBody::Changes(changes) = e.body else {
            continue;
        };
        for c in changes {
            if let Change::Set { field, to, .. } = c.change
                && field == F_ADDONS
            {
                let said = replica::addons::read(&BTreeMap::from([(field, to)])).unwrap();
                let named = said.named(Question::Weather);
                out.push((named.map(|n| n.name.as_str().to_owned()), e.envelope.at));
            }
        }
    }
    out
}

/// Rain at 18:00 and clear again at 20:00, on each of `days`.
fn evenings(days: std::ops::Range<i64>) -> Vec<(i64, String)> {
    let at = |h: i64, kind: &str| (h, format!("souls:{kind}"));
    days.flat_map(|d| [at(d * 24 + 18, "rain"), at(d * 24 + 20, "clear")])
        .collect()
}

#[test]
fn a_world_with_a_rule_of_its_own_has_rain_every_evening_and_the_one_without_its_own_sky() {
    let dir = folder("evening");
    let rule = kept(&dir, "evening_rain", &module(EVENING, ANSWERS));
    let set = || asks(&dir, Some(Some(&rule)));

    let log = ran(Vec::new(), set(), 72 * HOURS);
    assert_eq!(weathers(&log), evenings(0..3), "three evenings");
    let on = (Some("evening_rain".to_owned()), 0);
    assert_eq!(written(&log), from_ref(&on), "said once, on the root");

    // Stopped after its first tick and gone on from there, and stopped again: the same, and nothing new is said.
    let first = ran(Vec::new(), set(), 0);
    assert_eq!(ran(first.clone(), set(), 72 * HOURS), log);
    let on_it_goes = ran(log.clone(), set(), 96 * HOURS);
    assert_eq!(weathers(&on_it_goes), evenings(0..4));
    assert_eq!(written(&on_it_goes), from_ref(&on));

    // One given no rule writes the same, byte for byte, whether or not its server runs rules.
    let plain = ran(Vec::new(), None, 72 * HOURS);
    assert!(ran(Vec::new(), asks(&dir, None), 72 * HOURS) == plain);
    assert!(ran(Vec::new(), asks(&dir, Some(None)), 72 * HOURS) == plain);
    assert!(written(&plain).is_empty());

    // Cleared at the end of the third day, or gone on with as a copy whose own `world.json` asks for none (#11040): the
    // core's own weather from then on, though the rule's file is there, and the root says so.
    let own = ran(Vec::new(), None, 120 * HOURS);
    let late = |log: &[u8]| -> Vec<(i64, String)> {
        let all = weathers(log).into_iter();
        all.filter(|w| w.0 > 74).collect()
    };
    for asked in [Some(None), None] {
        let off = ran(log.clone(), asks(&dir, asked), 120 * HOURS);
        let said = written(&off);
        assert_eq!(said.len(), 2);
        assert_eq!((&said[0], &said[1].0), (&on, &None));
        assert_eq!(late(&off), late(&own));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Set while the world is stopped, a rule counts from the first tick after: what was before is the core's. A start goes on
/// from the last the world wrote: here its second dawn, at 05:30.
#[test]
fn a_rule_set_later_leaves_the_weather_before_it_as_it_was() {
    let dir = folder("later");
    let rule = kept(&dir, "evening_rain", &module(EVENING, ANSWERS));
    let plain = ran(Vec::new(), None, 96 * HOURS);
    let day = ran(Vec::new(), None, 30 * HOURS);
    let log = ran(day, asks(&dir, Some(Some(&rule))), 96 * HOURS);
    let said = written(&log);
    let [(Some(_), since)] = &said[..] else {
        panic!("said once: {said:?}")
    };
    let since = since / HOUR;
    assert_eq!(since, 29, "from the start that was asked");
    let (all, own) = (weathers(&log), weathers(&plain));
    let before = |w: &&(i64, String)| w.0 < since;
    let (had, was): (Vec<_>, Vec<_>) = (
        all.iter().filter(before).collect(),
        own.iter().filter(before).collect(),
    );
    assert_eq!(had, was);
    assert_eq!(all[all.len() - 2..], evenings(3..4));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10895: whatever goes wrong with a rule, its world runs on, and the days it fails for have the core's own weather.
#[test]
fn a_rule_that_fails_is_a_day_of_the_cores_own_weather() {
    let dir = folder("fails");
    let own = weathers(&ran(Vec::new(), None, 48 * HOURS));
    let run = |rule: &Named| weathers(&ran(Vec::new(), asks(&dir, Some(Some(rule))), 48 * HOURS));

    // From 19 Nov 2026 on it crashes: `if day >= 20776 { unreachable }`, its day read at 8.
    assert_eq!(days_from_civil(2026, 11, 19), 20_776);
    let crashes: [&[u8]; 2] = [
        &[
            0x41, 8, 0x29, 3, 0, 0x42, 0xa8, 0xa2, 0x01, 0x59, 0x04, 0x40, 0, 0x0b,
        ],
        ANSWERS,
    ];
    let got = run(&kept(&dir, "crashes", &module(EVENING, &crashes.concat())));
    assert_eq!(got[..2], evenings(0..1), "its first evening");
    let second = |all: &[(i64, String)]| -> Vec<(i64, String)> {
        // Past its midnight, where the kind before may be another.
        all.iter().filter(|w| w.0 > 24).cloned().collect()
    };
    assert_eq!(second(&got), second(&own), "its second day");

    // One that never ends, one that names no kind, one with a table past the limit, no module, too large a file, no file.
    let mut nine = EVENING;
    nine[3] = 9;
    let mut table = module(EVENING, ANSWERS);
    table.splice(20..20, [4, 5, 1, 0x70, 0, 0x91, 0x4e]);
    let gone = kept(&dir, "gone", b"gone");
    let file = format!("{}.wasm", replica::encode::to_hex(&gone.module));
    std::fs::remove_file(dir.join(FOLDER).join(file)).unwrap();
    for rule in [
        kept(&dir, "loops", &module(EVENING, LOOPS)),
        kept(&dir, "nine", &module(nine, ANSWERS)),
        kept(&dir, "table", &table),
        kept(&dir, "text", b"no module"),
        kept(&dir, "large", &vec![0; (1 << 20) + 1]),
        gone,
    ] {
        assert_eq!(run(&rule), own, "{}", rule.name.as_str());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #10895: on a server not started for rules, as those of other people's worlds are, a world never goes by one: neither
/// what its root names nor a file that lies in its folder.
#[test]
fn a_server_that_runs_no_rules_runs_none_a_world_brings_along() {
    let dir = folder("elsewhere");
    let rule = kept(&dir, "evening_rain", &module(EVENING, ANSWERS));
    let home = ran(Vec::new(), asks(&dir, Some(Some(&rule))), 1);
    assert_eq!(written(&home).len(), 1);
    let there = ran(home, None, 72 * HOURS);
    let own = ran(Vec::new(), None, 72 * HOURS);
    let past = |log: &[u8]| -> Vec<(i64, String)> {
        let all = weathers(log).into_iter();
        all.filter(|w| w.0 > 2).collect()
    };
    assert_eq!(past(&there), past(&own));
    let said = written(&there);
    assert_eq!((said.len(), &said[1].0), (2, &None), "its root says none");
    let again = ran(there.clone(), None, 73 * HOURS);
    assert_eq!(written(&again), said, "and that once");
    let _ = std::fs::remove_dir_all(&dir);
}
