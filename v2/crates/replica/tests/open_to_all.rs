//! #8122: which acts are everyone's to know of (`replica::rules::open_to_all`), on content's kinds as written and on
//! invented ones. `cargo test -p replica --test open_to_all -- --nocapture`.
use replica::rules::json::{Value, parse};
use replica::rules::open_to_all;
use std::path::Path;

fn load(dir: &Path, into: &mut Vec<(String, Value)>) {
    for e in std::fs::read_dir(dir).expect("a folder") {
        let p = e.expect("an entry").path();
        if p.is_dir() {
            load(&p, into);
        } else if p.extension().is_some_and(|e| e == "json") {
            let v = parse(&std::fs::read_to_string(&p).expect("read")).expect("JSON");
            if let Some(kind) = v.get("kind").and_then(Value::str) {
                into.push((kind.to_owned(), v.clone()));
            }
        }
    }
}

/// A kind that keeps a field to some, or whose acts touch one another kind keeps, has no act named; the acts of the
/// rest of content's kinds are everyone's. Nothing here names a kind the rule does not read for itself.
#[test]
fn a_content_kind_that_touches_a_kept_field_is_silent_as_a_whole() {
    let mut kinds = Vec::new();
    load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds"),
        &mut kinds,
    );
    let all = Value::Obj(kinds.clone());
    let acts = |e: &Value| e.get("forms").and_then(Value::obj).unwrap_or(&[]).len();
    let (open, silent): (Vec<_>, Vec<_>) = kinds
        .iter()
        .filter(|(_, e)| acts(e) > 0)
        .partition(|(_, e)| open_to_all(&all, e));
    let count = |of: &[&(String, Value)]| of.iter().map(|(_, e)| acts(e)).sum::<usize>();
    let names: Vec<_> = silent.iter().map(|(k, _)| k.as_str()).collect();
    println!(
        "#8122: {} acts of {} kinds are named; {} acts of {names:?} are not",
        count(&open),
        open.len(),
        count(&silent)
    );
    assert!(names.contains(&"eden:card_hand"));
    assert!(!names.contains(&"eden:card_table") && !names.contains(&"eden:chess_table"));
    assert!(count(&open) > 1_000, "most acts are everyone's");
}

/// An invented ballot, given one act at a time beside the one act that is everyone's.
#[test]
fn one_act_that_would_tell_a_kept_thing_silences_its_kind() {
    let slip = r#"{ "kind": "test:slip", "state": { "side": { "n": 28, "audience": { "rule": "creator" } },
          "open": { "n": 29, "audience": { "rule": "owner" } } } }"#;
    let kinds = Value::Obj(vec![("test:slip".to_owned(), parse(slip).unwrap())]);
    for (what, form, want) in [
        ("nothing else", r#"{ "effects": [] }"#, true),
        (
            "an open field",
            r#"{ "who": { "link": "clerk" }, "effects": [{ "change": "set", "field": "open", "to": true }] }"#,
            true,
        ),
        (
            "a form that sets itself off",
            r#"{ "effects": [{ "change": "timer", "form": "x" }] }"#,
            true,
        ),
        (
            "words that are no kind",
            r#"{ "effects": [{ "change": "set", "field": "open", "event": "test:told" }] }"#,
            true,
        ),
        (
            "its own kind",
            r#"{ "effects": [{ "change": "create", "kind": "test:ballot@1", "into": "actor_hand" }] }"#,
            true,
        ),
        (
            "a vote",
            r#"{ "effects": [{ "change": "set", "field": "yes", "by": 1 }] }"#,
            false,
        ),
        (
            "a need",
            r#"{ "needs": [{ "need": "state", "field": "yes", "is": 1 }], "effects": [] }"#,
            false,
        ),
        (
            "a kept link",
            r#"{ "effects": [{ "change": "link", "link": "voter", "from": "actor" }] }"#,
            false,
        ),
        (
            "a closed field",
            r#"{ "effects": [{ "change": "set", "field": "count", "by": 1 }] }"#,
            false,
        ),
        (
            "a hatch's answer",
            r#"{ "hatch": { "answers": { "fields": ["yes"] } }, "effects": [] }"#,
            false,
        ),
        (
            "a stage",
            r#"{ "stages": [{ "effects": [{ "change": "set", "field": "yes", "by": 1 }] }] }"#,
            false,
        ),
        (
            "a field kept elsewhere",
            r#"{ "effects": [{ "change": "create", "kind": "test:slip@1", "set": [{ "field": "side", "to": 1 }] }] }"#,
            false,
        ),
        (
            "a field kept only elsewhere",
            r#"{ "effects": [{ "change": "create", "kind": "test:slip", "set": [{ "field": "open", "to": 1 }] }] }"#,
            false,
        ),
        (
            "a kind not found",
            r#"{ "effects": [{ "change": "create", "kind": "test:gone@1", "set": [{ "field": "open", "to": 1 }] }] }"#,
            false,
        ),
        (
            "a kind not found, of several",
            r#"{ "takes": { "a": { "type": "thing", "kind": ["test:slip", "test:gone"] } }, "effects": [] }"#,
            false,
        ),
        (
            "a kind held and not found",
            r#"{ "needs": [{ "need": "hand", "holds": "test:gone" }], "effects": [] }"#,
            false,
        ),
        (
            "a field found nowhere",
            r#"{ "effects": [{ "change": "set", "field": "what", "to": 1 }] }"#,
            false,
        ),
        (
            "a form found nowhere",
            r#"{ "effects": [{ "change": "timer", "form": "gone" }] }"#,
            false,
        ),
    ] {
        let entry = parse(&format!(
            r#"{{ "kind": "test:ballot",
              "state": {{ "yes": {{ "n": 28, "audience": {{ "rule": "owner" }} }}, "open": {{ "n": 29, "audience": {{ "rule": "everyone" }} }},
                "count": {{ "n": 30 }} }},
              "links": {{ "voter": {{ "n": 1, "audience": {{ "rule": "linked", "link": "voter" }} }}, "clerk": {{ "n": 2, "audience": {{ "rule": "everyone" }} }} }},
              "closed": {{ "audience": {{ "rule": "owner" }}, "fields": ["count"] }},
              "forms": {{ "read_it": {{ "needs": [{{ "need": "state", "field": "open", "is": true }}], "effects": [] }}, "x": {form} }} }}"#
        ))
        .unwrap();
        assert_eq!(open_to_all(&kinds, &entry), want, "{what}");
    }
}
