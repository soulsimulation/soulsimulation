//! #11000: which of the bodies that took a step are written as standing, and what asking costs with 200 of them.

use super::*;
use replica::world_model::{Draft, Node, parse_kinds, plain};
use std::collections::BTreeMap;

const KINDS: &str = include_str!("../../../../replica/fixtures/world-model/kinds.diag");

const POSTURE: u64 = 28;

/// A tree of `is.len()` bodies in one place, each in the posture given (none written: `None`), and forms that know the
/// body kind's posture field.
fn bodies(is: &[Option<&str>]) -> (Forms, Tree, Vec<Id>) {
    let kinds = parse_kinds(KINDS).expect("kinds");
    let full = |p: &str| {
        kinds
            .keys()
            .find(|k| plain(k) == p)
            .expect("a kind")
            .clone()
    };
    let id = |n: u64| Id::new(replica::ids::Scope([7; 16]), n).expect("an id");
    let root = id(1);
    let who: Vec<Id> = (0..is.len()).map(|k| id(10 + k as u64)).collect();
    let mut nodes = vec![node(root, full("souls:place"), None)];
    for (body, posture) in who.iter().zip(is) {
        let mut n = node(*body, full("souls:body"), Some(root));
        if let Some(p) = posture {
            n.fields
                .insert(POSTURE, Value::Text(Name::new(p).expect("a name")));
        }
        nodes.push(n);
    }
    let draft = Draft {
        kinds: kinds.clone(),
        souls: Default::default(),
        audiences: BTreeMap::new(),
        nodes,
        links: Vec::new(),
    };
    let mut forms = Forms::new();
    forms.postures.insert(full("souls:body"), POSTURE);
    (forms, Tree::load(&draft).expect("loads").0, who)
}

/// A node of the test's tree, everyone's.
fn node(id: Id, kind: String, parent: Option<Id>) -> Node {
    Node {
        id,
        kind,
        parent,
        slot: None,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}

/// What the world writes for them: the body and the word, by the world, with no event.
fn written(out: &[Effect]) -> Vec<(Id, String)> {
    out.iter()
        .map(|e| {
            assert_eq!(
                (e.envelope.cause, e.envelope.actor),
                (Cause::World, Actor::World)
            );
            assert!(e.events.is_none(), "nothing for viewers but the field");
            let [c] = e.changes() else {
                panic!("one change")
            };
            match &c.change {
                Change::Set {
                    node,
                    field: POSTURE,
                    to: Value::Text(t),
                    ..
                } => (*node, t.as_str().to_owned()),
                other => panic!("{other:?}"),
            }
        })
        .collect()
}

#[test]
fn a_step_ends_every_posture_but_standing_and_writes_nothing_else() {
    let is = [
        Some("sit"),
        Some("eden:lie"),
        Some("eden:kneel"),
        Some("lean"),
        Some("stand"),
        Some("eden:stand"),
        None,
    ];
    let (forms, tree, who) = bodies(&is);
    let all = who.iter().copied().collect();
    let out = written(&forms.stood_by_step(&tree, &all, 5));
    let word = |k: usize, w: &str| (who[k], w.to_owned());
    // in the words the kind's acts write it in, or a seat did
    let want = [
        word(0, "stand"),
        word(1, "eden:stand"),
        word(2, "eden:stand"),
        word(3, "stand"),
    ];
    assert_eq!(out, want);
    assert!(
        forms
            .stood_by_step(&tree, &Default::default(), 5)
            .is_empty(),
        "nobody stepped"
    );
    // a kind with no posture has none to end
    assert!(Forms::new().stood_by_step(&tree, &all, 5).is_empty());
}

/// Printed, not judged: a tick in which 200 walk, all standing already. 14 µs in a release build.
#[test]
#[ignore = "a measurement"]
#[allow(clippy::disallowed_methods)] // a measurement of real time
fn what_200_walkers_cost_a_tick() {
    let (forms, tree, who) = bodies(&[Some("eden:stand"); 200]);
    let all: std::collections::BTreeSet<Id> = who.iter().copied().collect();
    let t = std::time::Instant::now();
    for k in 0..1_000 {
        assert!(forms.stood_by_step(&tree, &all, k).is_empty());
    }
    println!(
        "200 walkers: {:.1} µs a tick",
        t.elapsed().as_secs_f64() * 1e3
    );
}
