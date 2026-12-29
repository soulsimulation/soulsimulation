//! What a creator's own kind says of carrying people by itself (an entry's `ride` section, 14): the slots it carries them
//! in, the stops where they get on and off, whether it comes back the way it went, the form that sets it off, its speed
//! and the ground it goes over. Nobody steers it. The world reads it from any entry alike (`sim::courses::rides`): a thing
//! with one stop, over the `air`, flies a loop from there and back; with two, its seats move and it stays where it is,
//! there and back between the stops (a lift, a cable car) or, three or more of them, round a ring (a carousel, a wheel).
//! `tools/entry/format.mjs` holds the library's entries to the same; here a record is held to it as it is defined, each
//! fault named by its path with what to write there.

use std::sync::LazyLock;

use crate::rules::json::{Value as Json, parse};

/// The section's name.
pub const SECTION: &str = "ride";
/// The section's keys, each with what to write there. The first lists the slots it carries people in, the second its stops.
static WORDS: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    let words = parse(include_str!("ride.json")).expect("the section's words are JSON");
    let one = |(k, v): &(String, Json)| Some((k.clone(), v.str()?.to_owned()));
    words.obj().unwrap_or(&[]).iter().filter_map(one).collect()
});
/// How long it may stand at a stop, ms: long enough for one beside it to get on, and ten minutes at most.
const STANDS_MS: std::ops::RangeInclusive<i128> = 5_000..=600_000;
/// The ground a creator's thing may carry people over.
pub const GROUNDS: [&str; 2] = ["level", "air"];
/// The fewest seats that go round a ring.
const RING_LEAST: usize = 3;

/// The section's keys, in the order the format has them.
pub fn keys() -> Vec<&'static str> {
    WORDS.iter().map(|(k, _)| k.as_str()).collect()
}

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
    let keys = keys();
    // What belongs at `key` of the section, and the fault of one that has something else there.
    let belongs = |key: &str| {
        let word = WORDS.iter().find(|(k, _)| k == key);
        word.map_or("", |(_, w)| w.as_str())
    };
    let not = |key: &str| at(&format!("{SECTION}.{key}"), belongs(key));
    let (Some(o), &[riders, halts, ..]) = (r.obj(), &keys[..]) else {
        return at(SECTION, &format!("an object of {}", keys.join(", ")));
    };
    if entry.get(super::driven::SECTION).is_some() {
        return at(
            SECTION,
            "a thing is driven (vehicle) or goes by itself (ride), not both: leave one of the two sections out",
        );
    }
    if let Some((k, _)) = o.iter().find(|(k, _)| !keys.contains(&k.as_str())) {
        return at(
            &format!("{SECTION}.{k}"),
            &format!("unknown key; expected {}", keys.join(", ")),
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
        return not("speed_mm_s");
    }
    let stands = r.get("stands_ms");
    if stands.is_some_and(|v| !matches!(v, Json::Int(n) if STANDS_MS.contains(n))) {
        return not("stands_ms");
    }
    let ground = r.get("ground").and_then(Json::str);
    let Some(ground) = ground.filter(|g| GROUNDS.contains(g)) else {
        return not("ground");
    };
    let Some(Json::Bool(returns)) = r.get("returns") else {
        return not("returns");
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
    let told = |key: &str, (path, name): (String, String)| {
        let what = belongs(key);
        Err(format!("{path}: {what}{name}"))
    };
    let body = |s: &Json| s.get("admits").and_then(Json::str) == Some("body");
    let carries = match named(riders, "slots", true, &body) {
        Ok(slots) => slots,
        Err(e) => return told(riders, e),
    };
    let stands = |p: &Json| p.get("role").and_then(Json::str) == Some("stand");
    let stops = match named(halts, "points", false, &stands) {
        Ok(stops) => stops,
        Err(e) => return told(halts, e),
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
    for name in &carries {
        let slot = entry.get("slots").and_then(|s| s.get(name));
        let stand = slot.and_then(|s| s.get("stand")).and_then(Json::str);
        if !stand.is_some_and(|s| stops.contains(&s)) {
            return at(
                &format!("slots.{name}.stand"),
                "the stop its rider gets on at: one of ride.stops",
            );
        }
    }
    if !one && !returns && carries.len() < RING_LEAST {
        return at(
            &format!("{SECTION}.{riders}"),
            "three or more go round, in the order they follow each other; one that goes to and fro says \"returns\": true",
        );
    }
    // Round a ring each goes to where the next one is: two in one place have no way between them.
    let place = |name: &str| entry.get("slots")?.get(name)?.get("at_mm");
    let mut there = (0..carries.len()).filter(|&i| {
        let at = place(carries[i]);
        at.is_some() && carries[..i].iter().any(|n| place(n) == at)
    });
    if !one
        && !returns
        && let Some(i) = there.next()
    {
        return at(
            &format!("slots.{}.at_mm", carries[i]),
            "a place of its own on the ring: another one lies there already, and the ride would stand still",
        );
    }
    let start = r.get("start").and_then(Json::str);
    let form = start.and_then(|n| entry.get("forms")?.get(n));
    if form.is_none_or(|f| f.get("starts").and_then(Json::str) != Some("act")) {
        return not("start");
    }
    Ok(())
}
