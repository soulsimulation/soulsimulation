//! #10896: every add-on of the official sources, `v2/addons`, is held to this from the day it is handed in: its folder's
//! own test holds, its module is what its source builds, byte for byte, and in two throwaway worlds, one with it and one
//! without, it does nothing while it is off and gives the weather it answers, and changes nothing else, while it is on.

use super::own_rule::{asks, folder, kept, ran_under};
use super::rule_module::{ANSWERS, module};
use super::*;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Instant;
use worldd::addons::{SEED_TRIED, check};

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

/// `v2/addons/build.sh`, or a copy of it, for the add-on `of` beside it, to the file `to`.
fn build(script: &Path, of: &str, to: &Path) -> Output {
    let mut bash = Command::new("bash");
    bash.arg(script).arg(of).arg(to).output().unwrap()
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
        // Whoever handed it in, and with whatever else: a reader reads the source, and a world runs the module.
        let (of, built) = (
            dir.file_name().unwrap().to_str().unwrap(),
            home.join("built"),
        );
        let said = build(&dir.join("../build.sh"), of, &built);
        assert!(said.status.success(), "{name}: {said:?}");
        assert!(
            std::fs::read(&built).unwrap() == rule.bytes,
            "{name}: its module is not what its rule.rs builds: v2/addons/build.sh {of}"
        );
        // From the first day its own test names on which it has an answer, for one may be for the summer alone.
        let answers = |day: &&i64| rule.answer(**day, SEED_TRIED).unwrap().0.is_some();
        let first = *rule.days.iter().find(answers).expect("check saw one");
        let run = |start| {
            let began = Instant::now();
            let mut sky = sky_from(first);
            sky.seed = SEED_TRIED;
            let log = ran_under(sky, Vec::new(), start, DAYS * 86_400);
            (log, began.elapsed())
        };

        // Off, on a server that runs add-ons and with its module in the world's folder: the same world, byte for byte.
        let (without, took_first) = run(None);
        let (off, took_off) = run(asks(&home, None));
        assert!(off == without, "{name}: off");

        let (with, took) = run(asks(&home, Some(Some(&named))));
        let took_off = took_off.min(took_first);
        assert_eq!(others(&with), others(&without), "{name}: only the weather");
        let mut slots = 0;
        for day in 0..DAYS {
            let (kinds, _) = rule.answer(first + day, SEED_TRIED).unwrap();
            for (slot, kind) in kinds.iter().flatten().enumerate() {
                let at = (day * 24 + slot as i64 * 2) * HOUR;
                let want = format!("souls:{}", KINDS[usize::from(*kind)]);
                let got = weather(&with, at);
                assert_eq!(got.as_ref(), Some(&want), "{name}: day {day}, slot {slot}");
                slots += 1;
            }
        }
        assert!(slots > 0, "{name}: no weather of its own in {DAYS} days");
        println!(
            "{DAYS} days in a world with {name}: {took:?}, without it: {took_off:?}; in {slots} slots of two hours the \
             weather is what it answers"
        );
        let _ = std::fs::remove_dir_all(&home);
        held += 1;
    }
    assert!(held > 0, "no add-on is there");
}

/// An add-on is its `rule.rs` alone, for that is what its reader reads: one that takes in another file or the builder's
/// environment is not built.
#[test]
fn a_rule_that_takes_in_more_than_itself_is_not_built() {
    let all = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons");
    let rule = std::fs::read_to_string(all.join("evening-rain/rule.rs")).unwrap();
    let home = folder("build");
    let (script, built) = (home.join("build.sh"), home.join("built"));
    std::fs::copy(all.join("build.sh"), &script).unwrap();
    std::fs::create_dir(home.join("some-rain")).unwrap();
    std::fs::write(home.join("some-rain/days.json"), "{}").unwrap();
    std::fs::write(home.join("some-rain/other.rs"), "").unwrap();
    for (more, built_so) in [
        ("", true),
        ("const _: &str = include_str!(\"days.json\");", false),
        ("include!(\"other.rs\");", false),
        ("#[path = \"other.rs\"] mod other;", false),
        ("const _: Option<&str> = option_env!(\"PATH\");", false),
    ] {
        std::fs::write(home.join("some-rain/rule.rs"), format!("{rule}\n{more}\n")).unwrap();
        let said = build(&script, "some-rain", &built);
        assert_eq!(said.status.success(), built_so, "{more}: {said:?}");
        assert_eq!(built.is_file(), built_so, "{more}: a module is there");
        let why = String::from_utf8_lossy(&said.stderr);
        assert!(
            built_so || why.contains("more than itself"),
            "{more}: {why}"
        );
        let _ = std::fs::remove_file(&built);
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// What the first step says of a folder that is not right: its module, a day it does not answer as its own test says, and
/// a test that is none. Always on one line, whatever a stranger's names hold.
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
    // The same for a function whose name begins a line, and so could be read as a word to the runner.
    let mut asks_aloud = right.clone();
    asks_aloud.splice(16..16, *b"\x02\x10\x01\x03env\x08\n::stop:\x00\x00");
    // `i64.const 0`: each day is the core's.
    let leaves_all = module([0; 12], &[0x42, 0]);
    let long = format!("{{\"2027-03-04\": null{}}}", " ".repeat(64 << 10));
    for (bytes, days, why) in [
        (
            &asks_for_a_file,
            day("2027-03-04", 2),
            "hatch-module-imports",
        ),
        (&asks_aloud, day("2027-03-04", 2), "hatch-module-imports"),
        (
            &right,
            day("4 March\\n::error::no\\u202e", 2),
            "\"4 March\\u{a}::error::no\\u{202e}\" is no day",
        ),
        (
            &leaves_all,
            "{\"2027-03-04\": null}".to_owned(),
            "one day at least shows the weather",
        ),
        (&right, long, "days.json: more than 65536 bytes"),
        (&right, day(&"9".repeat(2_000), 2), "9…"),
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
        (&right, day("2027-02-30", 2), "\"2027-02-30\" is no day"),
        (&right, "{}".to_owned(), "one day at least"),
        (&right, "rain".to_owned(), "days.json"),
    ] {
        let e = said(bytes, &days).unwrap_err();
        println!("{e}");
        assert!(e.contains(why) && !e.contains(char::is_control), "{e:?}");
    }
    let _ = std::fs::remove_dir_all(home.parent().unwrap());
}
