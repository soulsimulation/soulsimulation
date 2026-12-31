//! #10895: a served world's own rule for its weather, from `worldd addon` to its root and to what its host is told: only a
//! server started with `--addons` runs one. What the weather then is, is `heard_sky`'s own test (`own_rule`).

use super::rule_module::{ANSWERS, LOOPS, module};
use super::*;
use replica::addons::{F_ADDONS, Held, Question, REFUSED};

/// Rain from 18:00 to 20:00, clear otherwise.
const EVENING: [i64; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0];
const USED: &str = "worldd: add-on: the weather goes by the rule evening_rain";
const NONE: &str =
    "worldd: add-on: this server runs none; the weather's rule evening_rain is set back to none";

/// `worldd addon` on the world of `dir`: its line, or why it refused.
fn addon(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_worldd"));
    let o = command
        .args(["addon", "--dir"])
        .arg(dir)
        .args(args)
        .output();
    let o = o.expect("worldd runs");
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_owned();
    if o.status.success() {
        Ok(text(&o.stdout))
    } else {
        Err(text(&o.stderr))
    }
}

/// The rule's name the log of `dir` sets on its root, or none, in order.
fn written(dir: &Path) -> Vec<Option<String>> {
    let log = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
    let parts = (log.records.iter())
        .filter(|r| !sim::recorder::is_input(r))
        .filter_map(|r| replica::effects::Part::read(r).ok());
    let mut out = Vec::new();
    for e in parts.flat_map(|p| p.effects) {
        let replica::effects::Body::Changes(changes) = e.body else {
            continue;
        };
        for c in changes {
            if let replica::effects::Change::Set { field, to, .. } = c.change
                && field == F_ADDONS
            {
                let held = replica::addons::read(&BTreeMap::from([(field, to)])).unwrap();
                let rule = held.named(Question::Weather);
                out.push(rule.map(|named| named.name.as_str().to_owned()));
            }
        }
    }
    out
}

/// [`written`], once it is `n` long.
fn until_written(dir: &Path, n: usize) -> Vec<Option<String>> {
    let end = Instant::now() + Duration::from_secs(60);
    while written(dir).len() < n && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    written(dir)
}

/// The last line of an add-on `s` prints until two seconds after it serves.
fn said(s: &Served) -> Option<String> {
    let mut found = None;
    let mut end = Instant::now() + Duration::from_secs(300);
    while let Some(left) = end.checked_duration_since(Instant::now())
        && let Ok(line) = s.lines.recv_timeout(left)
    {
        if line.starts_with("listening ") {
            end = Instant::now() + Duration::from_secs(2);
        }
        if line.starts_with("worldd: add-on:") {
            found = Some(line);
        }
    }
    found
}

/// What `--state` says of the world of `dir`, once it is no word of an earlier start: it holds `what`.
fn state(dir: &Path, what: &str) -> String {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let line = addon(dir, &["--state"]).unwrap();
        if line.contains(what) || Instant::now() > end {
            println!("{line}");
            return line;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn a_worlds_own_rule_runs_where_the_server_is_started_for_it_and_nowhere_else() {
    let d = scratch("addons10895");
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        content.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let text = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(&d, &text, 0, (-40, 30), Some(&entries));
    let (c, by) = creator(0xab);
    static_creator(&w, c);
    let meta = w.dir.join("world.json");
    let plain = std::fs::read_to_string(&meta).unwrap();
    let file = |name: &str, bytes: &[u8]| {
        let path = d.join(name);
        std::fs::write(&path, bytes).unwrap();
        path.display().to_string()
    };

    // A rule that cannot run is not taken, by name; the world's file is left as it was.
    let mut nine = EVENING;
    nine[3] = 9;
    for (name, bytes, why) in [
        ("loops.wasm", module(EVENING, LOOPS), "hatch-over-budget"),
        (
            "nine.wasm",
            module(nine, ANSWERS),
            "9 is no kind of weather",
        ),
        ("text.wasm", b"no module".to_vec(), "hatch-module"),
        ("large.wasm", vec![0; (1 << 20) + 1], "addon-too-large"),
        ("Rain.wasm", module(EVENING, ANSWERS), "small letters"),
        ("7rain.wasm", module(EVENING, ANSWERS), "a small letter"),
    ] {
        let e = addon(&w.dir, &["--weather", &file(name, &bytes)]).unwrap_err();
        println!("{e}");
        assert!(e.contains(why), "{e}");
    }
    let e = addon(
        &w.dir,
        &["--weather", &d.join("no.wasm").display().to_string()],
    )
    .unwrap_err();
    assert!(e.contains("no such file"), "{e}");
    addon(&w.dir, &[]).expect_err("one of the three");
    // An add-on's folder as it is handed in needs no world.
    let handed = d.join("some-rain");
    std::fs::create_dir_all(&handed).unwrap();
    std::fs::write(handed.join("some_rain.wasm"), module(EVENING, ANSWERS)).unwrap();
    let days = "{\"2027-03-04\": [0,0,0,0,0,0,0,0,0,2,0,0]}";
    std::fs::write(handed.join("days.json"), days).unwrap();
    let line = addon(&w.dir, &["--check", &handed.display().to_string()]).unwrap();
    println!("{line}");
    assert!(line.starts_with("some_rain: a world takes it."), "{line}");
    // Nor do the days ahead of a module (#11578), each asked anew behind the world's own limits.
    let ahead = |body: &[u8], days: &str| {
        let rule = file("ahead.wasm", &module(EVENING, body));
        let args = ["--ahead", &rule, "--from", "2026-12-31", "--days", days];
        addon(&w.dir, &args)
    };
    let two_days = |by_chance: bool, first: &str, second: &str| {
        Ok(format!(
            r#"{{"by_chance":{by_chance},"days":{{"2026-12-31":{first},"2027-01-01":{second}}}}}"#
        ))
    };
    let rain = "[0,0,0,0,0,0,0,0,0,2,0,0]";
    assert_eq!(ahead(ANSWERS, "2"), two_days(false, rain, rain));
    assert_eq!(
        ahead(&[0x42, 0], "2"),
        two_days(false, "null", "null"),
        "left to the core"
    );
    // The seed's last bit: `i64.load` of the input's last word, `i64.and 1`.
    let by_seed = [0x41, 0, 0x29, 3, 48, 0x42, 1, 0x83];
    assert_eq!(ahead(&by_seed, "2"), two_days(true, rain, rain));
    // Rain only while a word at 1024 is 0, which it then sets: it is 0 again the next day.
    let keeps = [
        0x41, 0, 0x29, 3, 0x80, 8, 0x41, 0, 0x42, 1, 0x37, 3, 0x80, 8, 0x50, 0xad,
    ];
    assert_eq!(ahead(&keeps, "2"), two_days(false, rain, rain));
    // Rain only when it does not get 16 pages of memory more.
    let grows = [0x41, 16, 0x40, 0, 0x41, 0x7f, 0x46, 0xad];
    assert_eq!(ahead(&grows, "2"), two_days(false, rain, rain));
    // It fails in 2026, which no check of 2027 sees: that day says why.
    let late = [
        0x41, 0, 0x29, 3, 24, 0x42, 0xea, 0x0f, 0x51, 0x04, 0x40, 0, 0x0b, 0x42, 1,
    ];
    let line = ahead(&late, "2").unwrap();
    println!("{line}");
    assert!(line.contains(r#""2026-12-31":"hatch-trapped"#), "{line}");
    assert!(line.contains(&format!(r#""2027-01-01":{rain}"#)), "{line}");
    for (body, days, why) in [
        (LOOPS, "2", "hatch-"),
        (ANSWERS, "401", "--days: 1 to 400"),
        (ANSWERS, "0", "--days: 1 to 400"),
        (ANSWERS, "some", "usage: "),
    ] {
        let e = ahead(body, days).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    assert_eq!(std::fs::read_to_string(&meta).unwrap(), plain);
    assert!(!w.dir.join("addons").exists());

    let socket = d.join("s");
    let start = |more: &[&str]| {
        let mut args = vec!["--checkpoint-every", "1"];
        args.extend_from_slice(more);
        serve_args(&w, &socket, None, &args, &[])
    };
    let rain = file("evening_rain.wasm", &module(EVENING, ANSWERS));
    println!("{}", addon(&w.dir, &["--weather", &rain]).unwrap());
    // One for paces beside it (#11543), `i64.const 150`; what no pace is, is not taken.
    let e = file("slow.wasm", &module(EVENING, &[0x42, 49]));
    let e = addon(&w.dir, &["--pace", &e]).unwrap_err();
    assert!(e.contains("a pace is 0, or 50 to 200"), "{e}");
    let quick = file("quick.wasm", &module(EVENING, &[0x42, 0x96, 0x01]));
    let line = addon(&w.dir, &["--pace", &quick]).unwrap();
    assert_eq!(line, "pace: quick, from the next start");
    // And one for acts (#11558), against each in twelve letters; one whose words are no text is not taken.
    let e = file("mute.wasm", &module([-1; 12], ANSWERS));
    let e = addon(&w.dir, &["--act", &e]).unwrap_err();
    assert!(e.contains("an act is 0, or 1 and the words"), "{e}");
    let never = file("never.wasm", &module([i64::from(b'n'); 12], ANSWERS));
    let line = addon(&w.dir, &["--act", &never]).unwrap();
    assert_eq!(line, "act: never, from the next start");

    // The servers of other people's worlds are not started for rules: the folder's wish and its file do nothing.
    let s = start(&[]);
    assert_eq!(said(&s), None);
    assert!(written(&w.dir).is_empty());
    drop(s);

    // One started for them runs it, says so, and no edit sets it.
    let s = start(&["--addons"]);
    assert_eq!(said(&s).as_deref(), Some(USED));
    let mut world = connect_socket(&socket);
    let set = Op::Set {
        node: Ref::Node(w.root),
        field: F_ADDONS,
        to: replica::addons::value(&Held::default()),
    };
    let bytes = edit_intent(&w, by, 1, 0, set);
    let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
    world.write_all(&length).unwrap();
    world.write_all(&bytes).unwrap();
    let got = socket_answer(&mut world);
    assert_eq!((got.kind, got.reason.as_str()), (2, REFUSED), "{got:?}");
    let line = state(&w.dir, "used since");
    assert!(
        line.starts_with("weather: evening_rain, used since ")
            && line.contains("\npace: quick, used since ")
            && line.contains("\nact: never, used since "),
        "{line}"
    );
    let on = Some("evening_rain".to_owned());
    assert_eq!(until_written(&w.dir, 1), std::slice::from_ref(&on));
    drop(s);

    // A word that is no question clears nothing.
    let wished = std::fs::read_to_string(&meta).unwrap();
    let e = addon(&w.dir, &["--clear", "paces"]).unwrap_err();
    assert!(e.contains("--clear paces: no rule is called so"), "{e}");
    assert_eq!(std::fs::read_to_string(&meta).unwrap(), wished);
    // The one for paces cleared by itself: the weather's stays.
    let line = addon(&w.dir, &["--clear", "pace"]).unwrap();
    assert_eq!(line, "pace: the core's own, from the next start");
    let line = addon(&w.dir, &["--clear", "act"]).unwrap();
    assert_eq!(line, "act: the core's own, from the next start");
    std::fs::remove_file(w.dir.join("health.json")).unwrap();
    let s = start(&["--addons"]);
    let line = state(&w.dir, "used since");
    assert!(
        line.starts_with("weather: evening_rain, ") && !line.contains('\n'),
        "{line}"
    );
    // The root says it anew: the weather's rule, and none for the pace.
    assert_eq!(until_written(&w.dir, 2), [on.clone(), on.clone()]);
    drop(s);

    // Its file gone: the world starts, and its host is told since when and why.
    for f in std::fs::read_dir(w.dir.join("addons")).unwrap() {
        std::fs::remove_file(f.unwrap().path()).unwrap();
    }
    let s = start(&["--addons"]);
    let line = said(&s).expect("it says so");
    assert!(line.contains("skipped since this start"), "{line}");
    let line = state(&w.dir, "skipped since");
    assert!(
        line.contains("the rule's file is not in this world's folder"),
        "{line}"
    );
    drop(s);

    // Brought to a server that runs none, its root says none, once.
    let s = start(&[]);
    assert_eq!(said(&s).as_deref(), Some(NONE));
    let line = state(&w.dir, "weather: the core's own");
    assert!(line.starts_with("weather: the core's own"), "{line}");
    assert_eq!(until_written(&w.dir, 3), [on.clone(), on, None]);
    drop(s);
    let s = start(&[]);
    assert_eq!(said(&s), None);
    drop(s);

    // Cleared by its host before the next start there: nothing is asked for.
    println!("{}", addon(&w.dir, &["--clear"]).unwrap());
    let s = start(&["--addons"]);
    assert_eq!(said(&s), None);
    drop(s);
    assert_eq!(written(&w.dir).len(), 3);
    let _ = std::fs::remove_dir_all(&d);
}

/// #11040: somebody else's code never starts by itself. A fork of a world with a rule leaves it off, also with the rule's
/// file in its folder, says so and how to add it, and goes by it once its own host has.
#[test]
fn a_fork_leaves_the_rule_off_until_its_own_host_sets_it() {
    let d = scratch("addons11040");
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        content.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    // With no Soul, as a world others are made from is: only such a one has a `boot`.
    let text = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(&d, &text, 0, (-40, 30), Some(&entries));
    let (c, _) = creator(0xab);
    static_creator(&w, c);
    let rain = d.join("evening_rain.wasm");
    std::fs::write(&rain, module(EVENING, ANSWERS)).unwrap();
    let rain = rain.display().to_string();
    addon(&w.dir, &["--weather", &rain]).unwrap();
    let socket = d.join("s");
    let start = |w: &Seeded, store: Option<&str>| {
        serve_args(
            w,
            &socket,
            store,
            &["--checkpoint-every", "1", "--addons"],
            &[],
        )
    };
    let s = start(&w, None);
    assert_eq!(said(&s).as_deref(), Some(USED));
    let end = Instant::now() + Duration::from_secs(60);
    let named = |dir: &Path| -> Option<replica::addons::Named> {
        let kept = sim::checkpoint::restore(&dir.join("checkpoints")).unwrap()?;
        let root = kept.tree.node(kept.tree.root())?;
        (replica::addons::read(root.fields()).unwrap())
            .named(Question::Weather)
            .cloned()
    };
    while named(&w.dir).is_none() {
        assert!(Instant::now() < end, "no checkpoint holds the rule");
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(s);

    let (parent, dir) = (d.join("p"), d.join("f"));
    std::fs::rename(&w.dir, &parent).unwrap();
    std::fs::rename(parent.join("checkpoints"), parent.join("ckpt")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["fork", "--from"])
        .arg(parent.join("ckpt"))
        .arg("--template")
        .arg(&parent)
        .arg("--to")
        .arg(&dir)
        .args(["--through", &format!("{}:1", "ab".repeat(16))])
        .args(["--scope", &"cd".repeat(16)])
        .output()
        .expect("worldd runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let w = Seeded {
        dir,
        root: Id::new(Scope([0xcd; 16]), 0).unwrap(),
        ..w
    };
    // Its file put there by hand, which nobody has asked this world to run.
    std::fs::create_dir_all(w.dir.join("addons")).unwrap();
    for f in std::fs::read_dir(parent.join("addons")).unwrap() {
        let f = f.unwrap();
        std::fs::copy(f.path(), w.dir.join("addons").join(f.file_name())).unwrap();
    }
    let bucket = d.join("store");
    record(&bucket, &w, c);
    let store = format!("folder:{}", bucket.display());

    let s = start(&w, Some(&store));
    let line = said(&s).expect("it says so");
    println!("{line}");
    assert!(
        line.contains("evening_rain of the world this one was copied from is left off")
            && line.contains("--weather evening_rain.wasm"),
        "{line}"
    );
    assert_eq!(until_written(&w.dir, 1), [None], "its root names none");
    let line = state(&w.dir, "left off");
    assert!(line.starts_with("weather: the core's own; "), "{line}");
    println!("{}", addon(&w.dir, &["--weather", &rain]).unwrap());
    let line = state(&w.dir, "asked for");
    assert!(
        line.ends_with("; asked for from the next start: evening_rain"),
        "{line}"
    );
    drop(s);
    let s = start(&w, Some(&store));
    assert_eq!(said(&s).as_deref(), Some(USED));
    let on = Some("evening_rain".to_owned());
    assert_eq!(until_written(&w.dir, 2), [None, on]);
    drop(s);
    let _ = std::fs::remove_dir_all(&d);
}

/// Never ends for an act whose name begins with a b, and is against no other: `if act[0] == 'b' { loop {} } 0`, the
/// sixteenth word of its input.
const LOOPS_ON_B: &[u8] = &[
    0x41, 0, 0x29, 3, 0x80, 1, 0x42, 0xe2, 0, 0x51, 0x04, 0x40, 0x03, 0x40, 0x0c, 0, 0x0b, 0x0b,
    0x42, 0,
];

/// #11558: a rule for acts that never ends for one of them is found out as a Soul does it: the act is done, and the host is
/// told since when and why.
#[test]
fn i11558_the_host_is_told_of_a_rule_for_acts_that_failed() {
    let d = scratch("addons11558");
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        content.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let text = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(&d, &text, 1, (-40, 30), Some(&entries));
    let rule = d.join("stuck.wasm");
    std::fs::write(&rule, module(EVENING, LOOPS_ON_B)).unwrap();
    let line = addon(&w.dir, &["--act", &rule.display().to_string()]).unwrap();
    assert_eq!(line, "act: stuck, from the next start");

    let socket = d.join("s");
    let s = serve_args(&w, &socket, None, &["--addons"], &[]);
    s.line("listening ", 60);
    let mut soul = Hand::new(&socket, &w, w.souls[0]);
    soul.walk_to(w.ground, Vec3::new(-37_000_000, 0, 30_000_000));
    assert_eq!(socket_end(&mut soul.s).kind, 1, "its walk births it");
    let line = state(&w.dir, "act: stuck, used since ");
    assert!(line.contains("act: stuck, used since "), "{line}");
    let body = body_of(&w, w.souls[0]);
    let bowed = soul.act("eden:bow", body, BTreeMap::new());
    assert_eq!(bowed.kind, 1, "{bowed:?}");
    let line = state(&w.dir, "act: stuck, fails since ");
    assert!(
        line.contains("act: stuck, fails since ")
            && line.contains("because hatch-over-budget")
            && line.contains("it is then against nothing"),
        "{line}"
    );
    drop(s);
    let _ = std::fs::remove_dir_all(&d);
}
