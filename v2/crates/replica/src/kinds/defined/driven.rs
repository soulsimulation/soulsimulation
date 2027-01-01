//! What a creator's own kind says of being driven (an entry's `vehicle` section, 13; #11169): the seat it is driven
//! from, the form that steers it, its speed, its tightest bend and the ground it goes over. The world's rules of driving
//! read it from any entry alike (`worldd::engine::driven` over level ground, `worldd::carrier` over water), so a cart or
//! a boat a creator made is driven as one of the library is. `tools/entry/format.mjs` holds the library's entries to
//! the same; here a record is held to it as it is defined, each fault named by its path with what to write there.
//!
//! A record with no such section says nothing here, whatever else it is: a bench, a chair on castors, a swing.

use crate::rules::json::Value as Json;

/// The section's name.
pub const SECTION: &str = "vehicle";
/// The section's keys.
pub const KEYS: [&str; 5] = ["drive", "steer", "speed_mm_s", "turn_mm", "ground"];
/// The ground a creator's thing may be driven over: `level`, open ground without doors, stairs or ladders; `deep_water`.
pub const GROUNDS: [&str; 2] = ["level", "deep_water"];
/// The fastest anything is driven, mm a second: 30 m/s.
pub const FASTEST_MM_S: i128 = 30_000;
/// The longest and the widest a boat is, mm: 80 m. All of it is kept clear of the shore wherever it goes, and that is
/// looked at while the world waits (`sim::courses::punts::LOOKS`): a larger one is steered nowhere.
pub const LONGEST_AFLOAT_MM: i128 = 80_000;
/// The widest a tightest bend is, mm.
pub const WIDEST_TURN_MM: i128 = 1_000_000;

/// The word of a section whose ground a later version named and this one doesn't know ([`super::super::newer`]).
pub fn other_ground(section: &Json) -> Option<String> {
    let ground = section.get("ground").and_then(Json::str)?;
    (!GROUNDS.contains(&ground)).then(|| "vehicle.ground".to_owned())
}

/// The `vehicle` section of `entry`, checked: nothing to say when there is none, else the first fault by its path.
pub fn check(entry: &Json) -> Result<(), String> {
    let Some(v) = entry.get(SECTION) else {
        return Ok(());
    };
    let at = |path: &str, what: String| Err(format!("{path}: {what}"));
    let Some(o) = v.obj() else {
        return at(
            SECTION,
            format!("an object of {}; turn_mm may be left out", KEYS.join(", ")),
        );
    };
    if let Some((k, _)) = o.iter().find(|(k, _)| !KEYS.contains(&k.as_str())) {
        return at(
            &format!("{SECTION}.{k}"),
            format!("unknown key; expected {}", KEYS.join(", ")),
        );
    }
    if entry.get("owner").and_then(Json::str) != Some("thing") {
        return at("owner", "\"thing\", for one that is driven".into());
    }
    // Whoever is in its rooms would go with it.
    if entry.get("building").is_some() {
        return at(
            SECTION,
            "not together with a building section: a building stands where it is placed; leave one of the \
             two out"
                .into(),
        );
    }
    let sized = |v: &Json| matches!(v, Json::Int(n) if *n > 0);
    let bounds = entry.get("geometry").and_then(|g| g.get("bounds_mm"));
    if !matches!(bounds.and_then(Json::arr), Some(b) if b.len() == 3 && b.iter().all(sized)) {
        return at(
            "geometry.bounds_mm",
            "its size [width, height, length] in whole millimetres above zero: what is driven needs one, to be kept clear \
             of what stands about it"
                .into(),
        );
    }
    let within =
        |k: &str, most: i128| matches!(v.get(k), Some(Json::Int(n)) if (1..=most).contains(n));
    if !within("speed_mm_s", FASTEST_MM_S) {
        return at(
            "vehicle.speed_mm_s",
            format!("its speed in whole millimetres a second, 1 to {FASTEST_MM_S}"),
        );
    }
    let ground = v.get("ground").and_then(Json::str);
    let Some(ground) = ground.filter(|g| GROUNDS.contains(g)) else {
        return at(
            "vehicle.ground",
            "level, for one driven over the open ground, or deep_water, for a boat".into(),
        );
    };
    let over = |v: &Json| matches!(v, Json::Int(n) if *n > LONGEST_AFLOAT_MM);
    let sides = bounds.and_then(Json::arr).unwrap_or(&[]);
    if ground == "deep_water" && sides.iter().step_by(2).any(over) {
        return at(
            "geometry.bounds_mm",
            format!(
                "a boat is steered only up to {} m long and {} m wide, as all of it is kept clear of the shore on its way: \
                 make it smaller, or leave its vehicle section out",
                LONGEST_AFLOAT_MM / 1_000,
                LONGEST_AFLOAT_MM / 1_000
            ),
        );
    }
    if v.get("turn_mm").is_some() && ground != "level" {
        return at(
            "vehicle.turn_mm",
            "only for one on level ground: leave it out".into(),
        );
    }
    if v.get("turn_mm").is_some() && !within("turn_mm", WIDEST_TURN_MM) {
        return at(
            "vehicle.turn_mm",
            format!(
                "the radius of its tightest bend in whole millimetres, 1 to {WIDEST_TURN_MM}; left out, it is its length"
            ),
        );
    }
    let named = |k: &str, section: &str| {
        let name = v.get(k).and_then(Json::str)?;
        Some((name, entry.get(section)?.get(name)?))
    };
    let sits = |s: &Json| {
        s.get("admits").and_then(Json::str) == Some("body")
            && s.get("posture").and_then(Json::str) == Some("sit")
            && s.get("most") == Some(&Json::Int(1))
    };
    if !named("drive", "slots").is_some_and(|(_, s)| sits(s)) {
        return at(
            "vehicle.drive",
            "the name of the slot it is driven from: one of its slots with \"admits\": \"body\", \"posture\": \"sit\" and \
             \"most\": 1"
                .into(),
        );
    }
    let Some((name, form)) = named("steer", "forms") else {
        return at(
            "vehicle.steer",
            "the name of its form that steers it: one of its forms with \"who\": \"holder\" and a step \"move\"".into(),
        );
    };
    if form.get("who").and_then(Json::str) != Some("holder") {
        return at(
            &format!("forms.{name}.who"),
            "\"holder\": whoever sits where it is driven from steers it".into(),
        );
    }
    let moves = |s: &Json| s.get("step").and_then(Json::str) == Some("move");
    if !(form.get("steps").and_then(Json::arr)).is_some_and(|s| s.iter().any(moves)) {
        return at(
            &format!("forms.{name}.steps"),
            "needs a step \"move\", the driver's own: the world moves the thing".into(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::kinds::defined::{read_given, read_new};
    use crate::rules::json;

    /// Every kind of the library, by its name with its text.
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
                    if let Some(kind) = entry.get("kind").and_then(json::Value::str) {
                        out.push((kind.to_owned(), text));
                    }
                }
            }
        }
        out
    }

    /// Whatever of the library is driven can be a creator's own: the same record under a name of theirs is taken, and
    /// what it says of being driven is kept.
    #[test]
    fn what_the_library_drives_a_creator_may_make() {
        let mut driven = 0;
        for (kind, text) in library() {
            let entry = json::parse(&text).unwrap();
            let Some(says) = entry.get("vehicle") else {
                continue;
            };
            let own = text.replace(&format!("\"{kind}\""), "\"yard:own\"");
            let d = read_new(own.as_bytes(), &|ns| ns == "eden");
            let d = d.unwrap_or_else(|e| panic!("{kind}: {e:?}"));
            let kept = d.entry.get("vehicle").expect("kept");
            assert_eq!(
                kept.obj().unwrap().len(),
                says.obj().unwrap().len(),
                "{kind}"
            );
            driven += 1;
        }
        assert!(driven >= 7, "only {driven} read");
    }

    /// Each fault is named by its path. What says nothing of being driven, seats and wheels or not, is as it was.
    #[test]
    fn each_fault_is_named_by_its_path() {
        let cart = |owner: &str, size: &str, vehicle: &str, posture: &str, steers: &str| {
            format!(
                r#"{{"format":"souls-entry/1","kind":"yard:cart","owner":"{owner}","geometry":{{{size}}},
                "points":{{"side":{{"role":"stand","at_mm":[-700,0,0]}}}},
                "slots":{{"front":{{"admits":"body","posture":"{posture}","most":1,"at_mm":[0,400,0],"stand":"side"}}}},
                "motion":{{"how":"wheeled"}},{vehicle}"forms":{{"steer":{steers}}}}}"#
            )
        };
        let size = r#""bounds_mm":[900,1000,1600]"#;
        let steers = r#"{"who":"holder","starts":"act","needs":[],"steps":[{"step":"move","move":"steer"}],"effects":[]}"#;
        let says = |ground: &str, more: &str| {
            format!(
                r#""vehicle":{{"drive":"front","steer":"steer","speed_mm_s":3000,"ground":"{ground}"{more}}},"#
            )
        };
        let level = says("level", "");
        // As somebody defines it; one a world holds already is read past a word it doesn't know (`kinds::newer`).
        let taken = |text: String| read_given(text.as_bytes(), &|_| false).map(|_| ());
        for good in [
            &level,
            &says("level", r#","turn_mm":2000"#),
            &says("deep_water", ""),
            "",
        ] {
            let r = taken(cart("thing", size, good, "sit", steers));
            assert!(r.is_ok(), "{good}: {r:?}");
        }
        let largest = r#""bounds_mm":[80000,1000,80000]"#;
        let r = taken(cart(
            "thing",
            largest,
            &says("deep_water", ""),
            "sit",
            steers,
        ));
        assert!(r.is_ok(), "{r:?}");
        let anyones = steers.replace("holder", "anyone");
        let still = steers.replace(
            r#""step":"move","move":"steer""#,
            r#""step":"wait","us":1000000"#,
        );
        let v = |from: &str, to: &str| level.replace(from, to);
        for (text, path) in [
            (
                cart("thing", size, r#""vehicle":true,"#, "sit", steers),
                "vehicle",
            ),
            (
                cart(
                    "thing",
                    size,
                    &says("level", r#","wheels":4"#),
                    "sit",
                    steers,
                ),
                "vehicle.wheels",
            ),
            (
                cart("thing", r#""front":true"#, &level, "sit", steers),
                "geometry.bounds_mm",
            ),
            // A house on wheels: whoever is in its rooms would go with it, and a building stands where it is placed.
            (
                cart(
                    "thing",
                    size,
                    &format!(r#"{level}"building":{{"rooms":[]}},"#),
                    "sit",
                    steers,
                ),
                "vehicle",
            ),
            // Longer than a boat is steered; over land it says nothing of that.
            (
                cart(
                    "thing",
                    r#""bounds_mm":[900,1000,80001]"#,
                    &says("deep_water", ""),
                    "sit",
                    steers,
                ),
                "geometry.bounds_mm",
            ),
            (
                cart("thing", size, &v("3000", "0"), "sit", steers),
                "vehicle.speed_mm_s",
            ),
            (
                cart("thing", size, &v("3000", "30001"), "sit", steers),
                "vehicle.speed_mm_s",
            ),
            (
                cart("thing", size, &says("air", ""), "sit", steers),
                "vehicle.ground",
            ),
            (
                cart(
                    "thing",
                    size,
                    &says("deep_water", r#","turn_mm":2000"#),
                    "sit",
                    steers,
                ),
                "vehicle.turn_mm",
            ),
            (
                cart(
                    "thing",
                    size,
                    &says("level", r#","turn_mm":0"#),
                    "sit",
                    steers,
                ),
                "vehicle.turn_mm",
            ),
            (
                cart("thing", size, &v("front", "back"), "sit", steers),
                "vehicle.drive",
            ),
            (cart("thing", size, &level, "lie", steers), "vehicle.drive"),
            (
                cart(
                    "thing",
                    size,
                    &v(r#""steer":"steer""#, r#""steer":"row""#),
                    "sit",
                    steers,
                ),
                "vehicle.steer",
            ),
            (
                cart("thing", size, &level, "sit", &anyones),
                "forms.steer.who",
            ),
            (
                cart("thing", size, &level, "sit", &still),
                "forms.steer.steps",
            ),
        ] {
            let why = taken(text.clone()).expect_err(path);
            assert_eq!(why.0, "kind.invalid", "{why:?}");
            assert!(why.1.starts_with(&format!("{path}: ")), "{path}: {why:?}");
        }
    }
}
