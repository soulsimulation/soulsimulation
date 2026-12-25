//! Served: a release adds a kind, and an act of a kind the world has had from its beginning makes things of it: into the
//! hand, into a place of its own, and where the body stands. The world was made before, so its header does not pin the
//! kind; the first start after the release defines it, and each form's `create` names it by that revision, at that start
//! and at every later one, also after a further release changed the added kind.
use super::mended_fork::as_made_from_a_template;
use super::named_things::{At, Room, room_of};
use super::*;

/// A made-up stand with a place on it, and `forms`.
fn stand(forms: &str) -> String {
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:stand", "owner": "thing",
  "motion": {{ "how": "fixed" }}, "loose": {{ "ever": true }},
  "slots": {{ "top": {{ "admits": "thing", "most": 1, "at_mm": [0, 900, 0], "stand": "front" }} }},
  "points": {{ "front": {{ "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 }} }},
  "geometry": {{ "bounds_mm": [1000, 900, 600] }}, "forms": {{ {forms} }} }}"#
    )
}

/// The stand before the release: nothing to do at it.
const BEFORE: &str =
    r#""look_over": { "who": "anyone", "starts": "act", "steps": [], "effects": [] }"#;
/// The release's: it gives a cup, sets one on its top, sets one out where one stands, and takes the held one back.
const AFTER: &str = r#"
  "draw": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }], "steps": [],
    "effects": [{ "change": "create", "kind": "test:cup", "into": "actor_hand", "event": "drawn" }] },
  "lay": { "who": "anyone", "starts": "act", "needs": [{ "need": "slot_free", "slot": "top" }],
    "steps": [{ "step": "walk_to", "point": "front" }],
    "effects": [{ "change": "create", "kind": "test:cup", "into": "top", "event": "laid" }] },
  "set_out": { "who": "anyone", "starts": "act", "steps": [],
    "effects": [{ "change": "create", "kind": "test:cup", "into": "here", "event": "set_out" }] },
  "give_back": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "holds": "test:cup" }], "steps": [],
    "effects": [{ "change": "remove", "what": { "held": "test:cup" }, "event": "given_back" }] }"#;

/// The kind the release adds, its grip `grip` mm up (a part of what its revision names).
fn cup(grip: i64) -> String {
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:cup", "owner": "thing",
  "motion": {{ "how": "one_hand" }}, "loose": {{ "ever": true }},
  "points": {{ "grip": {{ "role": "grip", "at_mm": [0, {grip}, 0] }} }}, "geometry": {{ "bounds_mm": [80, 100, 80] }} }}"#
    )
}

/// The release's move of the world at `dir`: `kinds` staged and swapped in, as many changed and added as `told` says.
fn released(dir: &Path, kinds: &[(&str, String)], told: &str) {
    let release = dir.with_file_name("release");
    std::fs::create_dir_all(&release).unwrap();
    for (name, entry) in kinds {
        std::fs::write(release.join(format!("{name}.json")), entry).unwrap();
    }
    let (code, said) = entries_cmd("stage", dir, &release);
    println!("{said}");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(told), "{said}");
    supervisor::deploy::swap_entries(dir, true).unwrap();
}

/// Each cup of the world: its full kind, what it is in and its place there.
fn cups(r: &Room) -> Vec<(String, Option<Id>, Option<u64>)> {
    let copy = served_copy(&r.w).0;
    let tree = copy.tree();
    let nodes = tree.to_state().nodes;
    let of = |n: &replica::effects::NodeState| n.kind.as_str().starts_with("test:cup@");
    nodes
        .iter()
        .filter(|(_, n)| of(n))
        .map(|(id, n)| {
            let at = tree.node(tree.handle(*id).unwrap()).unwrap();
            (n.kind.as_str().to_owned(), n.parent, at.slot())
        })
        .collect()
}

/// The one revision of the added kind that the world defines.
fn defined(r: &Room) -> String {
    let copy = served_copy(&r.w).0;
    let all = replica::kinds::defined::nodes(copy.tree());
    let of: Vec<_> = (all.into_iter())
        .filter(|(_, full, _)| full.starts_with("test:cup@"))
        .collect();
    assert_eq!(of.len(), 1, "defined once: {of:?}");
    of[0].1.clone()
}

async fn made_before_and_after(tag: &str, from_a_template: bool) {
    let before = stand(BEFORE);
    let mut r = room_of(
        tag,
        &[("stand", before.as_str())],
        &[("stand", "test:stand", At::Ground(-30, 27))],
    )
    .await;
    if from_a_template {
        r.again(as_made_from_a_template);
    }
    r.again(|dir| {
        let kinds = [("stand", stand(AFTER)), ("cup", cup(50))];
        released(dir, &kinds, "1 changed and 1 added staged");
    });

    // The first start after the release.
    r.walk(1, -29, 28);
    r.done(0, "test:draw", "stand", &[]);
    r.done(0, "test:lay", "stand", &[]);
    r.done(1, "test:set_out", "stand", &[]);
    let pin = defined(&r);
    let me = |r: &Room, who: usize| Some(body_of(&r.w, r.w.souls[who]));
    let stood = Some(r.made["stand"]);
    let (all, first) = (cups(&r), me(&r, 0));
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(
        all.iter().all(|c| c.0 == pin),
        "by the world's own: {all:?}"
    );
    let held =
        |all: &[(String, Option<Id>, Option<u64>)], by| all.iter().filter(|c| c.1 == by).count();
    assert_eq!(held(&all, first), 1, "in the hand");
    assert_eq!(held(&all, stood), 1, "on the stand");
    assert_eq!(held(&all, Some(r.w.ground)), 1, "where the body stood");

    // A second start defines nothing again: what is held is given back, and one more is made.
    r.again(|_| {});
    r.done(0, "test:give_back", "stand", &[]);
    r.done(1, "test:draw", "stand", &[]);
    let all = cups(&r);
    assert_eq!(
        (held(&all, first), held(&all, me(&r, 1))),
        (0, 1),
        "{all:?}"
    );
    assert!(all.iter().all(|c| c.0 == pin), "{all:?}");
    assert_eq!(defined(&r), pin);

    // A further release changes the added kind: the world goes on by the revision it defined.
    r.again(|dir| released(dir, &[("cup", cup(60))], "1 changed and 0 added staged"));
    r.done(0, "test:draw", "stand", &[]);
    let all = cups(&r);
    assert_eq!(held(&all, first), 1, "{all:?}");
    assert!(all.iter().all(|c| c.0 == pin), "{all:?}");
    assert_eq!(defined(&r), pin);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_act_makes_a_kind_a_release_added_in_a_world_made_before_it() {
    made_before_and_after("added-kind", false).await;
}

/// The same in a world made from a template, whose start takes no entry its `boot` does not name but an added kind's.
#[tokio::test(flavor = "multi_thread")]
async fn an_act_makes_a_kind_a_release_added_in_a_world_made_from_a_template() {
    made_before_and_after("added-kind-fk", true).await;
}
