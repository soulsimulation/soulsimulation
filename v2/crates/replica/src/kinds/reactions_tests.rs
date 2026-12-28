//! A kind's reactions: read into its acts, refused where they stand, and no ring among them. The rings are those of the
//! shared cases `packages/form-rules/cases/react/check/refused.json`, which the entry check answers too.
use super::*;

/// A shared file of cases under `packages/form-rules/cases`.
fn cases(file: &str) -> Json {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let at = root.join("packages/form-rules/cases").join(file);
    parse(&std::fs::read_to_string(at).expect(file)).expect(file)
}

fn entry(reactions: &str) -> Json {
    let e = format!(
        r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing",
      "state": {{"lit": {{"n": 1, "type": "bool", "default": false}},
        "step": {{"n": 2, "type": "int", "default": 0, "min": 0, "max": 5}},
        "tune": {{"n": 3, "type": "enum", "values": ["slow", "fast"], "default": "slow"}},
        "heat": {{"n": 4, "type": "timed", "default": {{"value": 0}}}}}},
      "links": {{"bell": {{"n": 1, "from": "thing", "most": 3}}, "guest": {{"n": 2, "from": "body", "most": 3}}}},
      "forms": {{"cools": {{"who": "world", "starts": "timer", "steps": [], "effects": []}},
        "pour": {{"who": "anyone", "starts": "act", "steps": [], "effects": []}}}},
      "reactions": {{{reactions}}}}}"#
    );
    parse(&e).expect("an entry")
}

/// `packages/form-rules/cases/words/reactions.json` under `key`: the entry check answers it too.
fn words_of(key: &str) -> Json {
    cases("words/reactions.json").get(key).expect(key).clone()
}

/// The shared entry with these reactions.
fn shared(reactions: Vec<(&str, Json)>) -> Json {
    let rows = reactions.into_iter().map(|(k, r)| (k.to_owned(), r));
    let mut e = words_of("entry");
    if let Json::Obj(sections) = &mut e {
        sections.push((SECTION.to_owned(), Json::Obj(rows.collect())));
    }
    e
}

/// What the shared `near` with `parts` in the place of its own is refused for.
fn refused(parts: Vec<(String, Json)>) -> String {
    let near = words_of("near");
    let mut wakes = near.obj().expect("a reaction").to_vec();
    wakes.retain(|(k, _)| !parts.iter().any(|(p, _)| p == k));
    wakes.extend(parts);
    let wakes = Json::Obj(wakes);
    let why = read_in(&mut shared(vec![("wakes", wakes.clone())]), None);
    let why = why.expect_err(&wakes.to_json());
    // The same in a record a world holds: that one is left out, and nothing else.
    let mut held = shared(vec![("wakes", wakes), ("other", near)]);
    assert_eq!(take_in(&mut held), ["reactions.wakes"], "{why}");
    let names: Vec<String> = of(&held).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["other"]);
    assert!(held.get("forms").and_then(|f| f.get("other")).is_some());
    // A world's library is taken in twice on its way into it: the second time changes nothing.
    let once = held.clone();
    assert_eq!(take_in(&mut held), Vec::<String>::new());
    assert_eq!(held, once);
    why
}

const NEAR: &str = r#"{"on": "body_entered", "within_mm": 3000}"#;
const LIT: &str = r#"{"change": "set", "field": "lit", "to": true}"#;

#[test]
fn i11548_each_reaction_is_an_act_of_the_worlds() {
    let mut e = entry(&format!(
        r#""wakes": {{"when": {NEAR}, "needs": [{{"need": "state", "field": "lit", "is": false}}],
        "do": [{LIT}, {{"change": "add", "field": "step", "by": 1, "event": "counted"}},
          {{"change": "timer", "form": "cools", "after_us": 4000000}}, {{"change": "rate", "field": "heat", "per_s": 3}}]}}"#
    ));
    read_in(&mut e, None).expect("read");
    let form = e
        .get("forms")
        .and_then(|f| f.get("wakes"))
        .expect("its act");
    let want = r#"{"who":"world","starts":"timer","needs":[{"need":"state","field":"lit","is":false}],"steps":[],"effects":[{"change":"set","field":"lit","to":true,"event":"wakes"},{"change":"add","field":"step","by":1,"event":"counted"},{"change":"timer","form":"cools","after_us":4000000,"event":"wakes"},{"change":"set","field":"heat","rate":3,"event":"wakes"}]}"#;
    assert_eq!(form.to_json(), parse(want).unwrap().to_json());
    let r = of(&e).remove(0);
    assert_eq!((r.on, r.field), (On::Comes(3_000, None), None));
}

/// Every happening the world runs is in the shared words, and taken.
#[test]
fn i11548_what_the_entry_check_takes_is_taken() {
    let taken = words_of("taken");
    let rows = taken.obj().expect("reactions");
    let mut e = shared(rows.iter().map(|(k, r)| (k.as_str(), r.clone())).collect());
    read_in(&mut e, None).expect("taken");
    assert_eq!(of(&e).len(), rows.len());
    let on = |r: &Json| text(r.get("when")?, "on").map(str::to_owned);
    let begins: BTreeSet<String> = rows.iter().filter_map(|(_, r)| on(r)).collect();
    let runs = words(list(lists(), "world_runs"))
        .into_iter()
        .map(str::to_owned);
    assert_eq!(begins, runs.collect());
}

#[test]
fn i11548_what_begins_one_and_at_which_value() {
    let on = |when: &str| {
        let e = entry(&format!(r#""wakes": {{"when": {when}, "do": [{LIT}]}}"#));
        let mut r = of(&e);
        assert_eq!(r.len(), 1, "{when}");
        r.remove(0)
    };
    let dusk = on(r#"{"on": "world", "field": "light", "is": "dusk"}"#);
    assert_eq!(dusk.on, On::World);
    let text = |s: &str| {
        held(
            Some(&Value::Text(crate::encode::Name::new(s).unwrap())),
            None,
        )
    };
    assert!(dusk.takes(&text("souls:dusk")) && !dusk.takes(&text("souls:night")));
    let off = on(r#"{"on": "changed", "field": "lit", "not": true}"#);
    assert!(
        off.takes(&held(Some(&Value::Uint(0)), None))
            && !off.takes(&held(Some(&Value::Uint(1)), None))
    );
    assert!(
        off.takes(&held(None, Some(&Json::Bool(false)))),
        "its default"
    );
    let many = on(r#"{"on": "body_entered", "within_mm": 6000, "at_least": 5}"#);
    assert_eq!(many.on, On::Comes(6_000, Some(5)));
    let near =
        on(r#"{"on": "near_changed", "kind": "yard:bell@12", "field": "rings", "within_mm": 900}"#);
    assert_eq!(near.on, On::Near("yard:bell".into(), 900));
    let bow = on(r#"{"on": "gestured", "gesture": "souls:bow", "within_mm": 900}"#);
    assert_eq!(bow.on, On::Gesture("bow".into(), 900));
    let tied = on(r#"{"on": "linked_changed", "link": "bell", "field": "rings"}"#);
    assert_eq!(tied.on, On::Linked("bell".into()));
    let own = ["yard:band@1220ab/swing", "yard:band/swing"].map(gesture);
    assert_eq!(own[0], own[1]);
}

#[test]
fn i11548_a_reaction_is_refused_where_its_word_stands_with_what_is_known_there() {
    let words = words_of("refused");
    for row in words.arr().expect("a list") {
        let said = |k: &str| text(row, k).unwrap_or("");
        let part = |k: &str| row.get(k).map(|v| (k.to_owned(), v.clone()));
        let why = refused(
            ["when", "needs", "do"]
                .into_iter()
                .filter_map(part)
                .collect(),
        );
        let at = format!("reactions.wakes.{}: ", said("at"));
        assert!(
            why.starts_with(&at) && why.contains(said("says")),
            "{why}, not {at}"
        );
    }
    let mut taken = entry(&format!(r#""pour": {{"when": {NEAR}, "do": [{LIT}]}}"#));
    let why = read_in(&mut taken, None).expect_err("a name twice");
    assert!(why.contains("one of its acts has this name"), "{why}");
}

/// An act's name by which the world knows something of a thing is no reaction's: `take` alone makes it one that can be
/// carried, which whoever names what a thing does by itself never said.
#[test]
fn i11548_a_name_the_world_knows_a_thing_by_is_no_reactions() {
    let near = words_of("near");
    let taken = fields(lists(), "names_taken");
    assert!(taken.iter().any(|(name, _)| name == "take"));
    for (name, says) in taken {
        let (name, says) = (name.as_str(), says.str().expect("what it says"));
        let why = read_in(&mut shared(vec![(name, near.clone())]), None);
        let want = format!(
            "reactions.{name}: the name \"{name}\" is taken: {says}; next: give the reaction another"
        );
        assert_eq!(why, Err(want));
        // In a record a world holds it is left out, and the thing is none that can be carried.
        let mut held = shared(vec![(name, near.clone()), ("other", near.clone())]);
        assert_eq!(take_in(&mut held), [format!("reactions.{name}")]);
        assert_eq!(of(&held).len(), 1);
        assert!(!crate::kinds::defined::carried_kind(&held), "{name}");
    }
}

/// The shared cases' rings, each named from any of its reactions on.
#[test]
fn i11548_the_rings_of_the_shared_cases_are_found_and_named() {
    let cases = cases("react/check/refused.json");
    let mut rings = 0;
    for case in list(&cases, "cases") {
        let kinds: Vec<(&str, &Json)> = list(case, "kinds")
            .iter()
            .filter_map(|k| Some((text(k, "kind")?, k)))
            .collect();
        let expect = list(case, "expect").first();
        let want = expect.filter(|e| text(e, "reason") == Some("cycle"));
        let of = |k: &str| ring(&kinds, k);
        let name = text(case, "name").unwrap_or("");
        let Some(want) = want else {
            assert!(kinds.iter().all(|(k, _)| of(k).is_none()), "{name}");
            continue;
        };
        rings += 1;
        let last = text(want, "kind").expect("the kind refused");
        let mut found = of(last).expect(name);
        assert_eq!(found.first(), found.last(), "{name}");
        found.pop();
        let rules = words(list(want, "rules"));
        let turned = (0..rules.len()).any(|n| {
            let mut r = rules.clone();
            r.rotate_left(n);
            r == found
        });
        assert!(turned, "{name}: {found:?}, not {rules:?}");
    }
    assert!(rings >= 3, "the cases have rings");
}

#[test]
fn i11548_what_ends_by_itself_is_no_ring() {
    let of = |reactions: &str| {
        let e = entry(reactions);
        ring(&[("yard:urn", &e)], "yard:urn")
    };
    // A flag that two set each other's way, at once and through a timer of 1 s.
    let flips = |does: &str| {
        format!(
            r#""on": {{"when": {{"on": "changed", "field": "lit", "is": false}}, "do": [{does}]}},
          "off": {{"when": {{"on": "changed", "field": "lit", "is": true}}, "do": [{{"change": "set", "field": "lit", "to": false}}]}}"#
        )
    };
    let ring_of = of(&flips(LIT)).expect("a ring");
    assert_eq!(ring_of.len(), 3, "{ring_of:?}");
    assert_eq!(
        of(&flips(
            r#"{"change": "timer", "form": "cools", "after_us": 1000000}"#
        )),
        None
    );
    let e = entry(&flips(LIT));
    let (name, why) = no_ring(&[("yard:urn@12", &e)], "yard:urn@12").expect_err("refused");
    assert_eq!(name, "kind.effects");
    assert!(
        why.contains("yard:urn's o") && why.contains("; next: "),
        "{why}"
    );
}
