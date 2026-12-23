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

/// The kinds that keep a field to some keep silent the acts that touch it, on their own thing or another's; the rest of
/// content's acts are everyone's. Nothing here names a kind the rule does not read for itself.
#[test]
fn content_acts_that_touch_a_kept_field_are_not_everyones() {
    let mut kinds = Vec::new();
    load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds"),
        &mut kinds,
    );
    let all = Value::Obj(kinds.clone());
    let (mut open, mut kept) = (0, Vec::new());
    for (kind, e) in &kinds {
        for (form, _) in e.get("forms").and_then(Value::obj).unwrap_or(&[]) {
            if open_to_all(&all, e, form) {
                open += 1;
            } else {
                kept.push(format!("{kind} {form}"));
            }
        }
    }
    println!("#8122: {open} acts are everyone's; kept: {kept:?}");
    let has = |s: &str| kept.iter().any(|k| k == s);
    assert!(has("eden:card_hand draw") && has("eden:card_hand play"));
    assert!(!kept.iter().any(|k| k.starts_with("eden:card_table ")));
    assert!(!kept.iter().any(|k| k.starts_with("eden:chess_table ")));
    assert!(open > 1_000, "most acts are everyone's: {open}");
}

#[test]
fn a_name_that_would_tell_a_kept_thing_is_not_everyones() {
    let entry = parse(
        r#"{ "kind": "test:ballot",
          "state": { "yes": { "n": 28, "audience": { "rule": "owner" } }, "open": { "n": 29, "audience": { "rule": "everyone" } },
            "count": { "n": 30 } },
          "links": { "voter": { "n": 1, "audience": { "rule": "linked", "link": "voter" } }, "clerk": { "n": 2, "audience": { "rule": "everyone" } } },
          "closed": { "audience": { "rule": "owner" }, "fields": ["count"] },
          "forms": {
            "wave": { "effects": [] },
            "open_it": { "who": { "link": "clerk" }, "effects": [{ "change": "set", "field": "open", "to": true }] },
            "vote_yes": { "effects": [{ "change": "set", "field": "yes", "by": 1 }] },
            "ask_first": { "needs": [{ "need": "state", "field": "yes", "is": 1 }], "effects": [] },
            "sign": { "effects": [{ "change": "link", "link": "voter", "from": "actor" }] },
            "add": { "effects": [{ "change": "set", "field": "count", "by": 1 }] },
            "later": { "effects": [{ "change": "timer", "form": "vote_yes" }] },
            "answered": { "hatch": { "answers": { "fields": ["yes"] } }, "effects": [] },
            "staged": { "stages": [{ "effects": [{ "change": "set", "field": "yes", "by": 1 }] }] },
            "elsewhere": { "effects": [{ "change": "create", "kind": "test:slip@1", "set": [{ "field": "side", "to": 1 }] }] },
            "nowhere": { "effects": [{ "change": "set", "field": "what", "to": 1 }] },
            "round": { "effects": [{ "change": "timer", "form": "round" }] } } }"#,
    )
    .unwrap();
    let slip = parse(
        r#"{ "kind": "test:slip", "state": { "side": { "n": 28, "audience": { "rule": "creator" } } } }"#,
    );
    let kinds = Value::Obj(vec![
        ("test:ballot".to_owned(), entry.clone()),
        ("test:slip".to_owned(), slip.unwrap()),
    ]);
    for (form, want) in [
        ("wave", true),
        ("open_it", true),
        ("round", true),
        ("vote_yes", false),
        ("ask_first", false),
        ("sign", false),
        ("add", false),
        ("later", false),
        ("answered", false),
        ("staged", false),
        ("elsewhere", false),
        ("nowhere", false),
        ("no_such_form", false),
    ] {
        assert_eq!(open_to_all(&kinds, &entry, form), want, "{form}");
    }
}
