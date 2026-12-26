//! #10896: every add-on of the official sources, `v2/addons`, is held to this from the day it is handed in: its folder's
//! own test holds, and in two throwaway worlds, one with it and one without, it does nothing while it is off and gives
//! the weather it answers, and changes nothing else, while it is on.

use super::own_rule::{asks, folder, kept, ran_under};
use super::rule_module::{ANSWERS, module};
use super::*;
use std::path::Path;
use std::time::Instant;
use worldd::addons::check;

/// How many days each world runs.
const DAYS: i64 = 3;
const KINDS: [&str; 6] = ["clear", "cloudy", "rain", "wind", "fog", "storm"];

/// Everything that happened in the world of `log` but its weather.
fn others(log: &[u8]) -> Vec<(i64, String, BTreeMap<u64, Value>)> {
    let all = events(log).into_iter();
    all.filter(|e| e.1 != sky::EV_WEATHER).collect()
}

/// The weather of the world of `log` at world time `at`.
fn weather(log: &[u8], at: i64) -> Option<String> {
    let mut all = events(log).into_iter();
    let last = all.rfind(|e| e.0 <= at && e.1 == sky::EV_WEATHER)?;
    match &last.2[&1] {
        Value::Text(kind) => Some(kind.as_str().to_owned()),
        _ => None,
    }
}

#[test]
#[allow(clippy::disallowed_methods)] // What a world costs with an add-on is told in the machine's time.
fn each_add_on_does_nothing_while_off_and_only_its_weather_while_on() {
    let all = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons");
    let mut held = 0;
    for dir in std::fs::read_dir(all).unwrap().map(|e| e.unwrap().path()) {
        if !dir.is_dir() {
            continue;
        }
        let rule = check(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        println!("{}", rule.said());
        let name = rule.named.name.as_str().to_owned();
        let home = folder(&format!("handed-in-{name}"));
        let named = kept(&home, &name, &rule.bytes);
        // From the first day its own test names on which it has an answer, for one may be for the summer alone.
        let seed = sky().seed;
        let answers = |day: &&i64| rule.answer(**day, seed).unwrap().0.is_some();
        let first = *(rule.days.iter().find(answers)).unwrap_or(&rule.days[0]);
        let run = |start| {
            let began = Instant::now();
            let log = ran_under(sky_from(first), Vec::new(), start, DAYS * 86_400);
            (log, began.elapsed())
        };

        // Off, on a server that runs add-ons and with its module in the world's folder: the same world, byte for byte.
        let (without, took_first) = run(None);
        let (off, took_off) = run(asks(&home, None));
        assert!(off == without, "{name}: off");

        let (with, took) = run(asks(&home, Some(Some(&named))));
        let took_off = took_off.min(took_first);
        println!("{DAYS} days in a world with {name}: {took:?}, without it: {took_off:?}");
        assert_eq!(others(&with), others(&without), "{name}: only the weather");
        for day in 0..DAYS {
            let (kinds, _) = rule.answer(first + day, seed).unwrap();
            for (slot, kind) in kinds.iter().flatten().enumerate() {
                let at = (day * 24 + slot as i64 * 2) * HOUR;
                let want = format!("souls:{}", KINDS[usize::from(*kind)]);
                let got = weather(&with, at);
                assert_eq!(got.as_ref(), Some(&want), "{name}: day {day}, slot {slot}");
            }
        }
        let _ = std::fs::remove_dir_all(&home);
        held += 1;
    }
    assert!(held > 0, "no add-on is there");
}

/// What the first step says of a folder that is not right: its module, a day it does not answer as its own test says, and
/// a test that is none.
#[test]
fn a_folder_that_is_not_right_is_told_why() {
    let evening = [0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0];
    let home = folder("check").join("some-rain");
    std::fs::create_dir_all(&home).unwrap();
    let said = |bytes: &[u8], days: &str| {
        std::fs::write(home.join("some_rain.wasm"), bytes).unwrap();
        std::fs::write(home.join("days.json"), days).unwrap();
        check(&home).map(|t| t.said())
    };
    let right = module(evening, ANSWERS);
    let day = |on: &str, slot: i64| format!("{{\"{on}\": [0,0,0,0,0,0,0,0,0,{slot},0,0]}}");
    let good = said(&right, &day("2027-03-04", 2)).unwrap();
    println!("{good}");
    assert!(
        good.starts_with("some_rain: a world takes it.") && good.ends_with("all as it says: 1")
    );

    // One that asks its world for anything, here a function `file` of `env`: `import`, the section before the functions'.
    let mut asks_for_a_file = right.clone();
    asks_for_a_file.splice(16..16, *b"\x02\x0c\x01\x03env\x04file\x00\x00");
    for (bytes, days, why) in [
        (
            &asks_for_a_file,
            day("2027-03-04", 2),
            "hatch-module-imports",
        ),
        (
            &right,
            day("2027-03-04", 5),
            "2027-03-04 is [0,0,0,0,0,0,0,0,0,5,0,0], and the rule answers",
        ),
        (
            &right,
            "{\"2027-03-04\": null}".to_owned(),
            "is null, and the rule answers",
        ),
        (&right, day("2027-02-30", 2), "2027-02-30 is no day"),
        (&right, "{}".to_owned(), "one day at least"),
        (&right, "rain".to_owned(), "days.json"),
    ] {
        let e = said(bytes, &days).unwrap_err();
        println!("{e}");
        assert!(e.contains(why), "{e}");
    }
    let _ = std::fs::remove_dir_all(home.parent().unwrap());
}
