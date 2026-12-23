//! #9535: a panel tells no stage. Its entry set one as somebody took a place and nothing took it back, so a panel table
//! everybody had left said "speaking" for good.
use super::field_audience::held;
use super::*;

/// `phase`, the field the stage was.
const PHASE: u64 = 28;
const FILES: [&str; 2] = ["panel_table.json", "panel.json"];
const KINDS: [&str; 2] = ["eden:panel_table", "eden:hall_panel"];

/// Member `key` of `v`.
fn at<'a>(v: &'a mut json::Value, key: &str) -> &'a mut json::Value {
    let json::Value::Obj(o) = v else {
        panic!("a record with {key}")
    };
    &mut o.iter_mut().find(|(k, _)| k == key).expect(key).1
}

/// The entry `text` as it was before: its stage told to everyone, and set as a place is taken.
fn as_it_was(text: &str) -> String {
    let word = |s: &str| json::parse(s).unwrap();
    let mut e = word(text);
    *at(at(at(&mut e, "state"), "phase"), "audience") = word(r#"{"rule": "everyone"}"#);
    let json::Value::Obj(now) = at(at(&mut e, "roles"), "now") else {
        panic!("its now line")
    };
    now.retain(|(k, _)| k != "stage");
    now.push(("stage".into(), word(r#""phase""#)));
    let effects = at(at(at(&mut e, "forms"), "take_a_place"), "effects");
    let json::Value::Arr(effects) = effects else {
        panic!("its effects")
    };
    effects.retain(|e| e.get("field").and_then(json::Value::str) != Some("phase"));
    effects.push(word(
        r#"{"change": "set", "field": "phase", "to": "speaking", "event": "panel_began"}"#,
    ));
    e.to_json()
}

/// In a world on the entries as they were, both Souls speak and leave, and each thing still says "speaking" to anyone.
/// The release's entries are taken by that world, none held. From then on nobody is told a stage, the value that was
/// written stays on the thing unread, and the panels are used as before.
#[tokio::test(flavor = "multi_thread")]
async fn i9535_a_panel_everybody_has_left_tells_no_stage_and_one_that_stands_takes_the_change() {
    let d = scratch("panel-stage");
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (old, release) = (d.join("entries"), d.join("release"));
    for f in [&old, &release] {
        std::fs::create_dir_all(f).unwrap();
        std::fs::copy(content.join("body/humanoid.json"), f.join("humanoid.json")).unwrap();
    }
    for f in FILES {
        let text = std::fs::read_to_string(content.join("hall").join(f)).unwrap();
        std::fs::write(release.join(f), &text).unwrap();
        std::fs::write(old.join(f), as_it_was(&text)).unwrap();
    }
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(&d, &facts, 2, (0, 6), Some(&old));
    let (maker, god) = creator(0xc7);
    static_creator(&w, maker);
    let socket = d.join("s1");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let ops = (1..).zip(KINDS).zip([0, -10]).map(|((name, plain), z)| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Op::Place {
            name,
            kind: Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3(0, 0, z * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }
    });
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let (got, _) = send(&mut ws, edit_batch_intent(&w, god, 1, 0, ops.collect())).await;
    assert_eq!(got.kind, 1, "a panel table and a hall panel: {got:?}");
    let things = [got.names[&1], got.names[&2]];
    let mut hands = [0, 1].map(|n| Hand::new(&socket, &w, w.souls[n]));
    for (h, x) in hands.iter_mut().zip([-1, 1]) {
        h.walk_to(w.ground, v3(x * M, 0, 4 * M));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }
    // Both take a place at each, and leave it one after the other.
    let speak = |hands: &mut [Hand; 2], when: &str| {
        for (thing, kind) in things.into_iter().zip(KINDS) {
            for verb in ["eden:take_a_place", "eden:step_down"] {
                for h in hands.iter_mut() {
                    let got = h.act(verb, thing, BTreeMap::new());
                    assert_eq!(got.kind, 1, "{when}, {kind}: {verb}: {got:?}");
                }
            }
        }
    };
    let speakers = |w: &Seeded, thing: Id| {
        let (now, _) = served_copy(w);
        let links = now.tree().links_at(thing).iter();
        let of = |e: &&replica::tree::Entry| now.tree().ty(e).as_str().ends_with("speaker");
        links.filter(of).count()
    };
    let told = |w: &Seeded, socket: &Path, thing: Id| {
        held(w, socket, Actor::Soul(w.souls[1]), thing, PHASE)
    };
    let speaking = Some(Value::Text(Name::new("eden:speaking").unwrap()));
    speak(&mut hands, "as it was");
    for (thing, kind) in things.into_iter().zip(KINDS) {
        assert_eq!(speakers(&w, thing), 0, "{kind}: all have left");
        let said = told(&w, &socket, thing);
        println!("#9535 {kind}, as it was, everybody gone: {said:?}");
        assert_eq!(said, speaking, "{kind}, as it was");
    }

    let (code, said) = entries_cmd("stage", &w.dir, &release);
    println!("{said}");
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("kept: "), "{said}");
    assert!(said.contains("2 changed and 0 added staged"), "{said}");
    drop((ws, hands, served));
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();

    let socket = d.join("s2");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let quiet = |when: &str| {
        for (thing, kind) in things.into_iter().zip(KINDS) {
            assert_eq!(speakers(&w, thing), 0, "{when}, {kind}: all have left");
            let said = told(&w, &socket, thing);
            println!("#9535 {kind}, {when}: {said:?}");
            assert_eq!(said, None, "{when}, {kind}");
            let state = served_copy(&w).0.tree().to_state();
            let kept = state.nodes[&thing].fields.get(&PHASE).cloned();
            assert_eq!(kept, speaking, "{when}, {kind}: what was written stays");
        }
    };
    quiet("after the change");
    let mut hands = [0, 1].map(|n| Hand::new(&socket, &w, w.souls[n]));
    for h in &mut hands {
        h.sequence = 20;
    }
    speak(&mut hands, "after the change");
    quiet("used again");
    drop((hands, served));
    let _ = std::fs::remove_dir_all(&d);
}
