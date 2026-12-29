//! #11606: what a creator's own kind says of carrying people by itself (an entry's `ride` section): whatever of the library
//! carries people by itself is taken as a creator's own, and each fault is named by its path with what to write there.

use replica::kinds::defined::{read, read_given, read_new};
use replica::rules::json;

/// The library's things that carry people by themselves, but for those that go along a line in the world.
fn library() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (mut dirs, mut out) = (vec![root], Vec::new());
    while let Some(dir) = dirs.pop() {
        for f in std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
            if f.is_dir() {
                dirs.push(f);
            } else if f.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&f).unwrap();
                let entry = json::parse(&text).unwrap();
                let kind = entry.get("kind").and_then(json::Value::str);
                let ride = entry.get("ride").filter(|r| r.get("line").is_none());
                if let (Some(kind), Some(_)) = (kind, ride) {
                    out.push((kind.to_owned(), text));
                }
            }
        }
    }
    out
}

/// Whatever of the library carries people by itself can be a creator's own: the same record under a name of theirs is
/// taken, and what it says of it is kept.
#[test]
fn what_the_library_carries_people_with_a_creator_may_make() {
    let all = library();
    assert!(all.len() >= 4, "only {} read", all.len());
    for (kind, text) in all {
        let own = text.replace(&kind, "yard:own");
        let d = read_new(own.as_bytes(), &|ns| ns == "eden");
        let d = d.unwrap_or_else(|e| panic!("{kind}: {e:?}"));
        let says = json::parse(&text).unwrap();
        assert_eq!(
            d.entry.get("ride").map(|r| r.to_json().len()),
            says.get("ride").map(|r| r.to_json().len()),
            "{kind}"
        );
    }
}

/// A lift with a platform for two: `ride` is its section, `more` stands beside it.
fn lift(ride: &str, more: &str) -> String {
    format!(
        r#"{{"format":"souls-entry/1","kind":"yard:lift","owner":"thing",
          "points":{{"below":{{"role":"stand","at_mm":[0,0,1500]}},"above":{{"role":"stand","at_mm":[0,4000,-1500]}},
            "knob":{{"role":"grip","at_mm":[0,900,0]}}}},
          "slots":{{"left":{{"admits":"body","posture":"stand","most":1,"at_mm":[-400,100,0],"stand":"below"}},
            "right":{{"admits":"body","posture":"stand","most":1,"at_mm":[400,100,0],"stand":"below"}},
            "shelf":{{"admits":"thing","most":1,"at_mm":[0,300,0]}}}},
          "geometry":{{"bounds_mm":[2000,4200,2000]}},
          "forms":{{"go":{{"who":"anyone","starts":"act","needs":[{{"need":"slot_free","slot":"left"}}],
            "steps":[{{"step":"walk_to","point":"left"}}],
            "effects":[{{"change":"reparent","what":"actor","into":"left","event":"got_on"}}]}}}}{ride}{more}}}"#
    )
}

/// Every fault is named by where it stands with what to write there, and a thing that is no such ride is taken.
#[test]
fn each_fault_is_named_by_its_path() {
    let good = r#","ride":{"seats":["left","right"],"stops":["below","above"],"returns":true,"start":"go","speed_mm_s":800,"ground":"level"}"#;
    let taken =
        |ride: &str, more: &str| read_given(lift(ride, more).as_bytes(), &|_| false).map(|_| ());
    let brief = good.replace("800", r#"800,"stands_ms":15000"#);
    for ride in [good, "", &brief] {
        assert!(taken(ride, "").is_ok(), "{ride}: {:?}", taken(ride, ""));
    }
    let v = |from: &str, to: &str| {
        assert!(good.contains(from), "{from}");
        good.replace(from, to)
    };
    for (ride, path) in [
        (r#","ride":7"#.to_owned(), "ride"),
        (v(r#""start""#, r#""line":{},"start""#), "ride.line"),
        (v("800", "0"), "ride.speed_mm_s"),
        (v("800", "30001"), "ride.speed_mm_s"),
        (v("800", r#"800,"stands_ms":4999"#), "ride.stands_ms"),
        (v(r#""level""#, r#""ice""#), "ride.ground"),
        (v("true", "1"), "ride.returns"),
        (v(r#"["left","right"]"#, "[]"), "ride.seats"),
        (v(r#""right"]"#, r#""left"]"#), "ride.seats.1"),
        (v(r#""right"]"#, r#""shelf"]"#), "ride.seats.1"),
        (v(r#","above"]"#, "]"), "ride.stops"),
        (v(r#""above"]"#, r#""below"]"#), "ride.stops"),
        (v(r#""above"]"#, r#""knob"]"#), "ride.stops.1"),
        (v(r#""above"]"#, r#""above","below"]"#), "ride.stops.2"),
        (v("true", "false"), "ride.seats"),
        (v(r#""go""#, r#""stop""#), "ride.start"),
    ] {
        let why = taken(&ride, "").expect_err(path);
        assert_eq!(why.0, "kind.invalid", "{why:?}");
        assert!(why.1.starts_with(&format!("{path}: ")), "{path}: {why:?}");
    }
    // Round a ring each has a place of its own: two in one place would stand still.
    let ring = v("true", "false").replace(r#""right"]"#, r#""right","mid"]"#);
    let with_mid = |x: i64| {
        let mid = format!(
            r#""mid":{{"admits":"body","posture":"stand","most":1,"at_mm":[{x},100,0],"stand":"above"}},"shelf""#
        );
        let text = lift(&ring, "").replace(r#""shelf""#, &mid);
        read_given(text.as_bytes(), &|_| false).map(|_| ())
    };
    assert!(with_mid(0).is_ok(), "{:?}", with_mid(0));
    let why = with_mid(400).expect_err("two in one place");
    assert!(why.1.starts_with("slots.mid.at_mm: "), "{why:?}");
    let driven = r#","vehicle":{"drive":"left","steer":"go","speed_mm_s":800,"ground":"level"}"#;
    let both = lift(good, driven);
    assert!(read_given(both.as_bytes(), &|_| false).is_err());
    // One a world holds already is read past a word this version doesn't know, without the section.
    let newer = read(lift(&v(r#""level""#, r#""ice""#), "").as_bytes(), &|_| {
        false
    });
    assert!(newer.unwrap().entry.get("ride").is_none());
}
