//! #10896: every add-on of the official sources, `v2/addons`, is held to this from the day it is handed in: its folder's
//! own test holds, its module is what its source builds, byte for byte, and in two throwaway worlds, one with it and one
//! without, it does nothing while it is off and gives the weather it answers, and changes nothing else, while it is on. One
//! for paces (#11543) or for acts (#11558) changes nothing there, where nobody is: how a Soul goes at the pace a rule
//! answers, and what it hears of one that is against its act, are worldd's own tests (`rule_tests`, `acts/own_rule`).

use super::own_rule::{asks, folder, given, kept, ran_under};
use super::rule_module::{ANSWERS, module};
use super::*;
use replica::addons::Question;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Instant;
use worldd::addons::{SEED_TRIED, check};

/// How many days each world runs.
const DAYS: i64 = 3;
const KINDS: [&str; 7] = ["clear", "cloudy", "rain", "wind", "fog", "storm", "snow"];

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
        let first = match rule.question {
            Question::Weather => *rule.days.iter().find(answers).expect("check saw one"),
            Question::Pace | Question::Act => days_from_civil(2027, 3, 4),
        };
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

        let (with, took) = run(given(&home, rule.question, Some(&named)));
        let took_off = took_off.min(took_first);
        assert_eq!(others(&with), others(&without), "{name}: only the weather");
        if rule.question != Question::Weather {
            assert_eq!(events(&with), events(&without), "{name}: nobody is there");
            println!(
                "{DAYS} days in a world with {name}: {took:?}, without it: {took_off:?}; nobody walks or acts there"
            );
            let _ = std::fs::remove_dir_all(&home);
            held += 1;
            continue;
        }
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

/// The same for one that says how fast a Soul goes on a walk: `paces.json` names walks, and what each gets.
#[test]
fn a_folder_for_paces_that_is_not_right_is_told_why() {
    let home = folder("check-paces").join("some-pace");
    std::fs::create_dir_all(&home).unwrap();
    let said = |bytes: &[u8], paces: &str| {
        std::fs::write(home.join("some_pace.wasm"), bytes).unwrap();
        std::fs::write(home.join("paces.json"), paces).unwrap();
        check(&home).map(|t| t.said())
    };
    // `i64.const 150`, 0 and 201, whatever the walk.
    let right = module([0; 12], &[0x42, 0x96, 0x01]);
    let none = module([0; 12], &[0x42, 0]);
    let over = module([0; 12], &[0x42, 0xc9, 0x01]);
    let walk = "[{\"gait\": \"run\", \"day\": \"2027-03-04\", \"time\": \"18:30\", \"weather\": \"storm\", \"x\": -3, \"y\": 0, \"z\": 4, \"hands\": 1, \"body\": 7, \"pace\": 150}, {\"pace\": 150}]";
    let good = said(&right, walk).unwrap();
    println!("{good}");
    assert!(
        good.starts_with("some_pace: a world takes it.") && good.ends_with("all as it says: 2")
    );
    for (bytes, paces, why) in [
        (&over, walk, "a pace is 0, or 50 to 200 per cent"),
        (
            &right,
            "[{\"pace\": 130}]",
            "walk 1 has the pace 130, and the rule answers 150",
        ),
        (
            &right,
            "[{\"pace\": null}]",
            "has the pace null, and the rule answers 150",
        ),
        (
            &none,
            "[{\"pace\": null}]",
            "one walk at least shows the pace",
        ),
        (
            &right,
            "[{\"weather\": \"hail\", \"pace\": 150}]",
            "\"weather\" is one of clear, cloudy, rain",
        ),
        (
            &right,
            "[{\"gait\": \"stroll\", \"pace\": 150}]",
            "\"gait\" is one of",
        ),
        (
            &right,
            "[{\"time\": \"24:00\", \"pace\": 150}]",
            "\"time\" is written 18:30",
        ),
        (
            &right,
            "[{\"day\": \"2027-02-30\", \"pace\": 150}]",
            "\"day\" is written 2027-03-04",
        ),
        (
            &right,
            "[{\"x\": 0.5, \"pace\": 150}]",
            "\"x\" is a whole number",
        ),
        (
            &right,
            "[{\"mood\": 1, \"pace\": 150}]",
            "a walk has no \"mood\"",
        ),
        (
            &right,
            "[{\"weather\": \"rain\"}]",
            "a walk says the \"pace\" it expects",
        ),
        (&right, "[]", "one at least"),
        (&right, "{\"pace\": 150}", "a list of walks"),
    ] {
        let e = said(bytes, paces).unwrap_err();
        println!("{e}");
        assert!(e.contains(why) && !e.contains(char::is_control), "{e:?}");
    }
    let long = format!("[{{\"pace\": 150}}{}]", " ".repeat(64 << 10));
    let e = said(&right, &long).unwrap_err();
    assert!(e.contains("paces.json: more than 65536 bytes"), "{e:?}");
    // The weather's test beside it: a folder that would answer two questions, also when a change adds only the second.
    std::fs::write(home.join("days.json"), "{\"2027-03-04\": null}").unwrap();
    let e = said(&right, walk).unwrap_err();
    assert!(e.contains("an add-on answers one question"), "{e:?}");
    let _ = std::fs::remove_dir_all(home.parent().unwrap());
}

/// And for one that says no to an act (#11558): `acts.json` names acts, and the words each is refused with.
#[test]
fn a_folder_for_acts_that_is_not_right_is_told_why() {
    let home = folder("check-acts").join("some-no");
    std::fs::create_dir_all(&home).unwrap();
    let said = |bytes: &[u8], acts: &str| {
        std::fs::write(home.join("some_no.wasm"), bytes).unwrap();
        std::fs::write(home.join("acts.json"), acts).unwrap();
        check(&home).map(|t| t.said())
    };
    let words = |text: &[u8; 12]| text.map(i64::from);
    let (no, none) = (words(b"not on a day"), &[0x42, 0]);
    let right = module(no, ANSWERS);
    let act = "[{\"act\": \"take\", \"kind\": \"eden:apple\", \"thing\": \"a-1\", \"on\": \"a-2\", \"comes\": 1, \"hands\": 1, \"day\": \"2027-03-04\", \"time\": \"22:30\", \"weather\": \"rain\", \"x\": 1, \"y\": 0, \"z\": -4, \"body\": 3, \"says\": \"not on a day\"}, {\"says\": \"not on a day\"}]";
    let good = said(&right, act).unwrap();
    println!("{good}");
    assert!(good.starts_with("some_no: a world takes it.") && good.ends_with("all as it says: 2"));
    let long = format!("[{{\"says\": \"{}no\"}}]", "no ".repeat(40));
    for (bytes, acts, why) in [
        (
            &module([-1; 12], ANSWERS),
            act,
            "an act is 0, or 1 and the words",
        ),
        (
            &module([32; 12], ANSWERS),
            act,
            "an act is 0, or 1 and the words",
        ),
        (
            &module(no, &[0x42, 2]),
            act,
            "an act is 0, or 1 and the words",
        ),
        (
            &right,
            "[{\"says\": \"not at night\"}]",
            "act 1 says \"not at night\", and the rule answers \"not on a day\"",
        ),
        (
            &right,
            "[{\"says\": null}]",
            "act 1 says null, and the rule answers",
        ),
        (
            &module(no, none),
            "[{\"says\": null}]",
            "one act at least shows the words",
        ),
        (
            &right,
            "[{\"act\": 4, \"says\": null}]",
            "\"act\" is a text",
        ),
        (
            &right,
            "[{\"gait\": \"run\", \"says\": null}]",
            "an act has no \"gait\"",
        ),
        (
            &right,
            "[{\"act\": \"take\"}]",
            "an act says what it \"says\"",
        ),
        // Words a Soul would hear otherwise: too long, or with a step of their own.
        (&right, &long, "words are 120 bytes at most"),
        (
            &right,
            "[{\"says\": \"no; next: go home\"}]",
            "a Soul would hear \"no, next go home\"",
        ),
        (&right, "[]", "one at least"),
    ] {
        let e = said(bytes, acts).unwrap_err();
        println!("{e}");
        assert!(e.contains(why) && !e.contains(char::is_control), "{e:?}");
    }
    std::fs::write(home.join("paces.json"), "[{\"pace\": 150}]").unwrap();
    let e = said(&right, act).unwrap_err();
    assert!(
        e.starts_with("paces.json and acts.json: an add-on answers one question"),
        "{e:?}"
    );
    let _ = std::fs::remove_dir_all(home.parent().unwrap());
}
