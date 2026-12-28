//! What a creator's own kind says of carrying people by itself (an entry's `ride` section, 14): the slots it carries them
//! in, the stops where they get on and off, whether it comes back the way it went, the form that sets it off, its speed
//! and the ground it goes over. Nobody steers it. The world reads it from any entry alike (`sim::courses::rides`): a thing
//! with one stop, over the `air`, flies a loop from there and back; with two, its seats move and it stays where it is,
//! there and back between the stops (a lift, a cable car) or, three or more of them, round a ring (a carousel, a wheel).
//! `tools/entry/format.mjs` holds the library's entries to the same; here a record is held to it as it is defined, each
//! fault named by its path with what to write there.

use crate::rules::json::Value as Json;

/// The section's name.
pub const SECTION: &str = "ride";
/// The section's keys.
pub const KEYS: [&str; 7] = [
    "seats",
    "stops",
    "returns",
    "start",
    "speed_mm_s",
    "stands_ms",
    "ground",
];
/// How long it may stand at a stop, ms: long enough for one beside it to get on, and ten minutes at most.
const STANDS_MS: std::ops::RangeInclusive<i128> = 5_000..=600_000;
/// The ground a creator's thing may carry people over.
pub const GROUNDS: [&str; 2] = ["level", "air"];
/// The fewest seats that go round a ring.
const RING_LEAST: usize = 3;

/// The word of a section whose ground a later version named and this one doesn't know (`kinds::newer`).
pub fn other_ground(section: &Json) -> Option<String> {
    let ground = section.get("ground").and_then(Json::str)?;
    (!GROUNDS.contains(&ground)).then(|| "ride.ground".to_owned())
}

/// The `ride` section of `entry`, checked: nothing to say when there is none, else the first fault by its path.
pub fn check(entry: &Json) -> Result<(), String> {
    let Some(r) = entry.get(SECTION) else {
        return Ok(());
    };
    let at = |path: &str, what: &str| Err(format!("{path}: {what}"));
    let Some(o) = r.obj() else {
        return at(SECTION, &format!("an object of {}", KEYS.join(", ")));
    };
    if entry.get(super::driven::SECTION).is_some() {
        return at(
            SECTION,
            "a thing is driven (vehicle) or goes by itself (ride), not both: leave one of the two sections out",
        );
    }
    if let Some((k, _)) = o.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
        return at(
            &format!("{SECTION}.{k}"),
            &format!("unknown key; expected {}", KEYS.join(", ")),
        );
    }
    if entry.get("owner").and_then(Json::str) != Some("thing") {
        return at("owner", "\"thing\", for one that carries people");
    }
    let sized = |v: &Json| matches!(v, Json::Int(n) if *n > 0);
    let bounds = entry.get("geometry").and_then(|g| g.get("bounds_mm"));
    if !matches!(bounds.and_then(Json::arr), Some(b) if b.len() == 3 && b.iter().all(sized)) {
        return at(
            "geometry.bounds_mm",
            "its size [width, height, length] in whole millimetres above zero",
        );
    }
    let fastest = super::driven::FASTEST_MM_S;
    if !matches!(r.get("speed_mm_s"), Some(Json::Int(n)) if (1..=fastest).contains(n)) {
        return at(
            "ride.speed_mm_s",
            &format!("its speed in whole millimetres a second, 1 to {fastest}"),
        );
    }
    let stands = r.get("stands_ms");
    if stands.is_some_and(|v| !matches!(v, Json::Int(n) if STANDS_MS.contains(n))) {
        return at(
            "ride.stands_ms",
            "how long it stands at each stop, whole milliseconds, 5000 to 600000; leave it out and it stands a minute or \
             three, a level round 30 seconds",
        );
    }
    let ground = r.get("ground").and_then(Json::str);
    let Some(ground) = ground.filter(|g| GROUNDS.contains(g)) else {
        return at(
            "ride.ground",
            "level, for one whose riders stay near the floor, or air, for one that lifts them",
        );
    };
    let Some(Json::Bool(returns)) = r.get("returns") else {
        return at(
            "ride.returns",
            "true if it goes back the way it came (a lift, a cable car), false if it goes round (a carousel, a wheel)",
        );
    };
    // The names a list of the section holds, each of them once and found in `section` of the entry, right as `is` has it.
    type Named<'a> = Result<Vec<&'a str>, (String, String)>;
    let named = |k: &str, section: &str, once: bool, is: &dyn Fn(&Json) -> bool| -> Named<'_> {
        let all = r.get(k).and_then(Json::arr).filter(|a| !a.is_empty());
        let all = all.ok_or_else(|| (format!("{SECTION}.{k}"), String::new()))?;
        let mut names: Vec<&str> = Vec::new();
        for (i, v) in all.iter().enumerate() {
            let one = v.str().filter(|n| !once || !names.contains(n));
            let found = one.filter(|n| entry.get(section).and_then(|s| s.get(n)).is_some_and(is));
            names.push(found.ok_or_else(|| {
                let name = v.str().map_or(String::new(), |n| format!(" (\"{n}\")"));
                (format!("{SECTION}.{k}.{i}"), name)
            })?);
        }
        Ok(names)
    };
    let told = |(path, name): (String, String), what: &str| Err(format!("{path}: {what}{name}"));
    let body = |s: &Json| s.get("admits").and_then(Json::str) == Some("body");
    let seats = match named("seats", "slots", true, &body) {
        Ok(seats) => seats,
        Err(e) => return told(e, "the names of its slots with \"admits\": \"body\", each once"),
    };
    let stands = |p: &Json| p.get("role").and_then(Json::str) == Some("stand");
    let stops = match named("stops", "points", false, &stands) {
        Ok(stops) => stops,
        Err(e) => return told(e, "the names of its points with \"role\": \"stand\", in the order of the trip"),
    };
    if stops.len() < 2 {
        return at(
            "ride.stops",
            "two or more points, in the order of the trip; one that comes back to its only stop names it twice",
        );
    }
    let one = stops.iter().all(|s| *s == stops[0]);
    if one && (*returns || ground != "air") {
        return at(
            "ride.stops",
            "a thing with one stop flies a loop from there and back: \"returns\": false and \"ground\": \"air\"; one that \
             goes between two places names both",
        );
    }
    let mut twice = (0..stops.len()).filter(|&i| stops[..i].contains(&stops[i]));
    if !one && let Some(i) = twice.next() {
        return at(&format!("ride.stops.{i}"), "each stop once");
    }
    for name in &seats {
        let slot = entry.get("slots").and_then(|s| s.get(name));
        let stand = slot.and_then(|s| s.get("stand")).and_then(Json::str);
        if !stand.is_some_and(|s| stops.contains(&s)) {
            return at(
                &format!("slots.{name}.stand"),
                "the stop its rider gets on at: one of ride.stops",
            );
        }
    }
    if !one && !returns && seats.len() < RING_LEAST {
        return at(
            "ride.seats",
            "three or more go round, in the order they follow each other; one that goes to and fro says \"returns\": true",
        );
    }
    let start = r.get("start").and_then(Json::str);
    let form = start.and_then(|n| entry.get("forms")?.get(n));
    if !form.is_some_and(|f| f.get("starts").and_then(Json::str) == Some("act")) {
        return at(
            "ride.start",
            "the name of its form that whoever gets on sets it off with: one of its forms with \"starts\": \"act\"",
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::kinds::defined::{read, read_given, read_new};
    use crate::rules::json;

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
        let taken = |ride: &str, more: &str| {
            read_given(lift(ride, more).as_bytes(), &|_| false).map(|_| ())
        };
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
        let driven = r#","vehicle":{"drive":"left","steer":"go","speed_mm_s":800,"ground":"level"}"#;
        let both = lift(good, driven);
        assert!(read_given(both.as_bytes(), &|_| false).is_err());
        // One a world holds already is read past a word this version doesn't know, without the section.
        let newer = read(lift(&v(r#""level""#, r#""ice""#), "").as_bytes(), &|_| false);
        assert!(newer.unwrap().entry.get("ride").is_none());
    }
}
