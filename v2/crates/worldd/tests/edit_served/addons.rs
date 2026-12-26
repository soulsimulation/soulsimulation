//! #10895: a served world's own rule for its weather, from `worldd addon` to its root and to what its host is told: only a
//! server started with `--addons` runs one. What the weather then is, is `heard_sky`'s own test (`own_rule`).

use super::rule_module::{ANSWERS, LOOPS, module};
use super::*;
use replica::addons::{F_ADDONS, REFUSED};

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
                let rule = replica::addons::read(&BTreeMap::from([(field, to)])).unwrap();
                out.push(rule.map(|(named, _)| named.name.as_str().to_owned()));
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
    assert!(line.starts_with("evening_rain: a world takes it."), "{line}");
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
        to: replica::addons::value(None, 0),
    };
    let bytes = edit_intent(&w, by, 1, 0, set);
    let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
    world.write_all(&length).unwrap();
    world.write_all(&bytes).unwrap();
    let got = socket_answer(&mut world);
    assert_eq!((got.kind, got.reason.as_str()), (2, REFUSED), "{got:?}");
    let line = state(&w.dir, "used since");
    assert!(
        line.starts_with("weather: evening_rain, used since "),
        "{line}"
    );
    let on = Some("evening_rain".to_owned());
    assert_eq!(until_written(&w.dir, 1), std::slice::from_ref(&on));
    drop(s);

    // Its file gone, as after a fork or a copy: the world starts, and its host is told since when and why.
    for f in std::fs::read_dir(w.dir.join("addons")).unwrap() {
        std::fs::remove_file(f.unwrap().path()).unwrap();
    }
    let s = start(&["--addons"]);
    let line = said(&s).expect("it says so");
    assert!(line.contains("skipped since this start"), "{line}");
    let line = state(&w.dir, "skipped since");
    assert!(
        line.contains("this world's rule was not taken along"),
        "{line}"
    );
    drop(s);

    // Brought to a server that runs none, its root says none, once.
    let s = start(&[]);
    assert_eq!(said(&s).as_deref(), Some(NONE));
    let line = state(&w.dir, "weather: the core's own");
    assert!(line.starts_with("weather: the core's own"), "{line}");
    assert_eq!(until_written(&w.dir, 2), [on, None]);
    drop(s);
    let s = start(&[]);
    assert_eq!(said(&s), None);
    drop(s);

    // Cleared by its host before the next start there: nothing is asked for.
    println!("{}", addon(&w.dir, &["--clear"]).unwrap());
    let s = start(&["--addons"]);
    assert_eq!(said(&s), None);
    drop(s);
    assert_eq!(written(&w.dir).len(), 2);
    let _ = std::fs::remove_dir_all(&d);
}
