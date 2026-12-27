//! A kind's reactions: read into its acts, refused where they stand, and no ring among them. The rings are those of the
//! shared cases `packages/form-rules/cases/react/check/refused.json`, which the entry check answers too.
use super::*;

const CASES: &str =
    include_str!("../../../../../packages/form-rules/cases/react/check/refused.json");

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

/// What one reaction `wakes`, `{when, do}`, is refused for.
fn refused(when: &str, does: &str) -> String {
    let mut e = entry(&format!(r#""wakes": {{"when": {when}, "do": [{does}]}}"#));
    let why = read_in(&mut e, None).expect_err(&format!("{when} {does}"));
    // The same in a record a world holds: that one is left out, and nothing else.
    let mut held = entry(&format!(
        r#""wakes": {{"when": {when}, "do": [{does}]}}, "other": {{"when": {NEAR}, "do": [{LIT}]}}"#
    ));
    assert_eq!(take_in(&mut held), ["reactions.wakes"], "{why}");
    let names: Vec<String> = of(&held).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["other"]);
    assert!(held.get("forms").and_then(|f| f.get("other")).is_some());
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
    let form = e.get("forms").and_then(|f| f.get("wakes")).expect("its act");
    let want = r#"{"who":"world","starts":"timer","needs":[{"need":"state","field":"lit","is":false}],"steps":[],"effects":[{"change":"set","field":"lit","to":true,"event":"wakes"},{"change":"add","field":"step","by":1,"event":"counted"},{"change":"timer","form":"cools","after_us":4000000,"event":"wakes"},{"change":"set","field":"heat","rate":3,"event":"wakes"}]}"#;
    assert_eq!(form.to_json(), parse(want).unwrap().to_json());
    let r = of(&e).remove(0);
    assert_eq!((r.on, r.field), (On::Comes(3_000, None), None));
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
    let text = |s: &str| held(Some(&Value::Text(crate::encode::Name::new(s).unwrap())), None);
    assert!(dusk.takes(&text("souls:dusk")) && !dusk.takes(&text("souls:night")));
    let off = on(r#"{"on": "changed", "field": "lit", "not": true}"#);
    assert!(off.takes(&held(Some(&Value::Uint(0)), None)) && !off.takes(&held(Some(&Value::Uint(1)), None)));
    assert!(off.takes(&held(None, Some(&Json::Bool(false)))), "its default");
    let many = on(r#"{"on": "body_entered", "within_mm": 6000, "at_least": 5}"#);
    assert_eq!(many.on, On::Comes(6_000, Some(5)));
    let near = on(r#"{"on": "near_changed", "kind": "yard:bell@12", "field": "rings", "within_mm": 900}"#);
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
    for (when, does, at) in [
        (r#"{"on": "near"}"#, LIT, "when.on: \"near\" begins nothing"),
        (r#"{"on": "rested"}"#, LIT, "when.on: this world does not run"),
        (r#"{"on": "due", "timer": "cools"}"#, LIT, "next: write an act of the timer's name"),
        (r#"{"on": "body_entered"}"#, LIT, "when.within_mm: a whole number from 500 to 20000"),
        (r#"{"on": "body_entered", "within_mm": 30000}"#, LIT, "when.within_mm: "),
        (r#"{"on": "body_entered", "within_mm": 900, "at_least": 1}"#, LIT, "when.at_least: "),
        (r#"{"on": "body_left", "within_mm": 900, "at_least": 2}"#, LIT, "when.at_least: not a word"),
        (r#"{"on": "changed", "field": "flame"}"#, LIT, "when.field: one of lit, step, tune"),
        (r#"{"on": "changed", "field": "tune", "is": "mild"}"#, LIT, "tune is never \"mild\""),
        (r#"{"on": "world", "field": "light", "is": "sunset"}"#, LIT, "one of dawn, day"),
        (r#"{"on": "world", "field": "moon"}"#, LIT, "when.field: one of light, weather, hour"),
        (r#"{"on": "linked_changed", "link": "guest", "field": "a"}"#, LIT, "when.link: "),
        (r#"{"on": "near_changed", "kind": "bell", "field": "a", "within_mm": 900}"#, LIT, "when.kind: "),
        (r#"{"on": "gestured", "within_mm": 900}"#, LIT, "when.gesture: "),
        (NEAR, r#"{"change": "reparent", "what": "actor", "into": "here"}"#, "do.0.change: "),
        (NEAR, r#"{"change": "set", "field": "lit", "to": true, "target": {"link": "bell"}}"#, "do.0.target: "),
        (NEAR, r#"{"change": "set", "field": "lit", "to": 3}"#, "do.0.to: a value"),
        (NEAR, r#"{"change": "set", "field": "step", "to": 9}"#, "do.0.to: a value"),
        (NEAR, r#"{"change": "set", "field": "step", "to": {"arg": "n"}}"#, "do.0.to: a value"),
        (NEAR, r#"{"change": "set", "field": "lit"}"#, "do.0.to: \"set\" needs it"),
        (NEAR, r#"{"change": "add", "field": "lit", "by": 1}"#, "do.0.field: \"add\" is of a field"),
        (NEAR, r#"{"change": "add", "field": "step", "by": 0}"#, "do.0.by: "),
        (NEAR, r#"{"change": "timer", "form": "pour", "after_us": 50000}"#, "do.0.form: names an act"),
        (NEAR, "", "do: a list of one change or more"),
    ] {
        let why = refused(when, does);
        assert!(why.starts_with("reactions.wakes.") && why.contains(at), "{why}, not {at}");
    }
    let mut taken = entry(&format!(r#""pour": {{"when": {NEAR}, "do": [{LIT}]}}"#));
    let why = read_in(&mut taken, None).expect_err("a name twice");
    assert!(why.contains("one of its acts has this name"), "{why}");
    let needs = r#""wakes": {"when": {"on": "body_left", "within_mm": 900}, "needs": [{"need": "hand", "free": true}],
      "do": [{"change": "set", "field": "lit", "to": true}]}"#;
    let why = read_in(&mut entry(needs), None).expect_err("a hand of nobody's");
    assert!(why.starts_with("reactions.wakes.needs.0: "), "{why}");
}

/// The shared cases' rings, each named from any of its reactions on.
#[test]
fn i11548_the_rings_of_the_shared_cases_are_found_and_named() {
    let cases = parse(CASES).expect("the cases");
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
    // Each only ever sets one value: the second time nothing changes.
    let domino = r#""falls": {"when": {"on": "near_changed", "kind": "yard:urn", "field": "lit", "is": true, "within_mm": 900},
      "do": [{"change": "set", "field": "lit", "to": true}]}"#;
    assert_eq!(of(domino), None);
    // A flag that two set each other's way, at once and through a timer of 1 s.
    let flips = |does: &str| {
        format!(
            r#""on": {{"when": {{"on": "changed", "field": "lit", "is": false}}, "do": [{does}]}},
          "off": {{"when": {{"on": "changed", "field": "lit", "is": true}}, "do": [{{"change": "set", "field": "lit", "to": false}}]}}"#
        )
    };
    let ring_of = of(&flips(LIT)).expect("a ring");
    assert_eq!(ring_of.len(), 3, "{ring_of:?}");
    assert_eq!(of(&flips(r#"{"change": "timer", "form": "cools", "after_us": 1000000}"#)), None);
    let e = entry(&flips(LIT));
    let (name, why) = no_ring(&[("yard:urn@12", &e)], "yard:urn@12").expect_err("refused");
    assert_eq!(name, "kind.effects");
    assert!(why.contains("yard:urn's o") && why.contains("; next: "), "{why}");
}
