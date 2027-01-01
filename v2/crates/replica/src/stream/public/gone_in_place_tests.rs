use super::*;
use crate::effects::{FIXTURE_HEADER, TimerState, fixture_bytes};
use crate::ids::Scope;
use crate::pose::{Frame, Quat, Support, Vec3};
use std::sync::Arc;

fn id(n: u64) -> Id {
    Id::new(Scope([95; 16]), n).unwrap()
}

/// A public body `n` standing on `parent`.
fn body(header: &Header, n: u64, parent: Id) -> NodeState {
    let Value::Map(mut local) = (Pose {
        frame: Frame {
            node: parent,
            slot: None,
        },
        position: Vec3::new(0, 0, 0),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: parent,
            height: 0,
        },
    })
    .to_value() else {
        unreachable!()
    };
    local.remove(&1);
    NodeState {
        kind: header.kinds[0].clone(),
        parent: Some(parent),
        slot: None,
        audience: Audience::Everyone,
        fields: BTreeMap::from([(30, Value::Uint(n))]).into(),
        place: Some(Value::Map(local)),
        motion: None,
    }
}

/// The zone with public bodies 1 and 2 beside each other, 3 inside 2, and link 6 owned by 1 (to 2).
fn world(header: &Header) -> State {
    let mut state = State::start(header.zone, header.kinds[0].clone());
    state.next = 40;
    for (n, parent) in [(1, header.zone), (2, header.zone), (3, id(2))] {
        state.nodes.insert(id(n), body(header, n, parent));
    }
    state.links.insert(
        id(6),
        LinkState {
            ty: header.kinds[0].clone(),
            ends: [id(1), id(2)],
            owner: End::First,
            audience: Audience::Everyone,
        },
    );
    state
}

fn delta_of(header: &Header, before: &State, after: &State) -> BTreeMap<u64, Value> {
    let d = observation_delta(
        header,
        &project(header, before).unwrap(),
        &project(header, after).unwrap(),
    )
    .unwrap();
    map(&d).unwrap().clone()
}

/// A part that takes a body and its link out plays in place: the same state and digest as the whole path, and
/// swapped back it is the state before.
#[test]
fn a_node_gone_is_played_in_place_with_the_whole_paths_state_and_digest() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let before = world(&header);
    let mut after = before.clone();
    after.next += 1;
    after.nodes.remove(&id(1));
    after.links.remove(&id(6));
    let delta = delta_of(&header, &before, &after);
    let (old, new) = (
        project(&header, &before).unwrap(),
        project(&header, &after).unwrap(),
    );
    let frames = std::cell::RefCell::new(None);
    let mut plan = in_place(&header, &old, &delta, &frames)
        .unwrap()
        .expect("played in place");
    assert_eq!(plan.removed.len(), 1);
    let enc: Vec<Vec<u8>> = arr(field(map(&old).unwrap(), 2).unwrap())
        .unwrap()
        .iter()
        .map(|r| encoded(r).unwrap())
        .collect();
    assert_eq!(
        streamed_digest(&old, &enc, Some(&plan)).unwrap(),
        digest(&new).unwrap(),
        "the whole path's digest"
    );
    let mut s = old.clone();
    plan.swap(&mut s);
    assert_eq!(s, new, "the whole path's state");
    plan.swap(&mut s);
    assert_eq!(s, old, "swapped back, the state before");
}

/// #4954: a node made of a kind a definition in the state pins, not the header (a group gesture a release added),
/// plays in place to the whole path's state; on a state with no such definition it is left to the whole path.
#[test]
fn a_node_of_a_kind_the_state_defines_is_played_in_place() {
    use crate::kinds::defined::{ENTRY, NAME, kind};
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let pin = Name::new(&format!("eden:wave@1220{}", "ab".repeat(32))).unwrap();
    let mut before = world(&header);
    let mut definition = before.nodes[&id(1)].clone();
    definition.kind = Name::new(&kind().0).unwrap();
    definition.fields = BTreeMap::from([
        (NAME, Value::Text(pin.clone())),
        (ENTRY, Value::Bytes(Vec::new())),
    ])
    .into();
    before.nodes.insert(id(8), definition);
    let mut after = before.clone();
    after.next += 1;
    let mut made = before.nodes[&id(1)].clone();
    made.kind = pin;
    after.nodes.insert(id(7), made);
    let delta = delta_of(&header, &before, &after);
    let (old, new) = (
        project(&header, &before).unwrap(),
        project(&header, &after).unwrap(),
    );
    let mut plan = in_place(&header, &old, &delta, &std::cell::RefCell::new(None))
        .unwrap()
        .expect("played in place");
    let mut s = old.clone();
    plan.swap(&mut s);
    assert_eq!(s, new, "the whole path's state");
    before.nodes.remove(&id(8));
    let bare = project(&header, &before).unwrap();
    assert!(
        in_place(&header, &bare, &delta, &std::cell::RefCell::new(None))
            .unwrap()
            .is_none(),
        "no definition: the whole path"
    );
}

/// Two nodes gone: in id order they play in place to the whole path's state; with their rows reversed they are
/// left to the whole path, which makes the same state.
#[test]
fn nodes_gone_out_of_id_order_are_left_to_the_whole_path() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let mut before = world(&header);
    let four = before.nodes[&id(1)].clone();
    before.nodes.insert(id(4), four);
    let mut after = before.clone();
    after.next += 1;
    after.nodes.remove(&id(1));
    after.nodes.remove(&id(4));
    after.links.remove(&id(6));
    let delta = delta_of(&header, &before, &after);
    let (old, new) = (
        project(&header, &before).unwrap(),
        project(&header, &after).unwrap(),
    );
    let frames = || std::cell::RefCell::new(None);
    let mut plan = in_place(&header, &old, &delta, &frames())
        .unwrap()
        .expect("in id order, played in place");
    assert_eq!(plan.removed.len(), 2);
    let mut s = old.clone();
    plan.swap(&mut s);
    assert_eq!(
        s,
        apply_observation(&header, &old, &Value::Map(delta.clone())).unwrap()
    );
    assert_eq!(s, new);
    let mut reversed = delta.clone();
    let Some(Value::Array(rows)) = reversed.get_mut(&2) else {
        unreachable!()
    };
    rows.reverse();
    assert!(
        in_place(&header, &old, &reversed, &frames())
            .unwrap()
            .is_none(),
        "out of id order: the whole path"
    );
    assert_eq!(
        apply_observation(&header, &old, &Value::Map(reversed)).unwrap(),
        new,
        "the whole path's state"
    );
}

/// A node gone that something still needs is left to the whole path: one with a node inside it, one owning a link
/// left and one owning a timer left.
#[test]
fn a_node_gone_that_is_still_needed_is_left_to_the_whole_path() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let before = world(&header);
    let old = project(&header, &before).unwrap();
    let frames = || std::cell::RefCell::new(None);
    let gone = |delta: &mut BTreeMap<u64, Value>, n: u64| {
        let Some(Value::Array(rows)) = delta.get_mut(&2) else {
            unreachable!()
        };
        rows.push(Value::Array(vec![id(n).to_value()]));
        rows.sort_by_key(|r| read_id(&arr(r).unwrap()[0]).unwrap());
    };
    let touched = |s: &State| {
        let mut after = s.clone();
        after.next += 1;
        let three = after.nodes.get_mut(&id(3)).unwrap();
        Arc::make_mut(&mut three.fields).insert(30, Value::Uint(99));
        delta_of(&header, s, &after)
    };
    let mut d = touched(&before);
    gone(&mut d, 2);
    assert!(
        in_place(&header, &old, &d, &frames()).unwrap().is_none(),
        "a node with a node inside it"
    );
    let mut d = touched(&before);
    gone(&mut d, 1);
    assert!(
        in_place(&header, &old, &d, &frames()).unwrap().is_none(),
        "a node owning a link left"
    );
    let mut with_timer = before.clone();
    with_timer.links.clear();
    with_timer.timers.insert(
        id(8),
        TimerState {
            node: id(1),
            due: 5,
            name: header.kinds[0].clone(),
        },
    );
    let mut d = touched(&with_timer);
    gone(&mut d, 1);
    assert!(
        in_place(
            &header,
            &project(&header, &with_timer).unwrap(),
            &d,
            &frames()
        )
        .unwrap()
        .is_none(),
        "a node owning a timer left"
    );
}

/// The stream producer's cut of removes beside nodes made (a crowd's gestures ending and starting in one cut): a
/// node gone with the node inside it, the link to it and its timer, and nodes made before, between and after the
/// rows gone, in one delta. It plays in place to the whole path's state, digest and row encodings, and swapped
/// back it is the state before. A node made inside one gone is left to the whole path.
#[test]
fn nodes_gone_with_what_is_under_them_beside_nodes_made_play_in_place() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let mut before = world(&header);
    for (n, parent) in [(10, header.zone), (11, id(10)), (20, header.zone)] {
        before.nodes.insert(id(n), body(&header, n, parent));
    }
    before.links.insert(
        id(12),
        LinkState {
            ty: header.kinds[0].clone(),
            ends: [id(1), id(11)],
            owner: End::First,
            audience: Audience::Everyone,
        },
    );
    before.timers.insert(
        id(13),
        TimerState {
            node: id(11),
            due: 5,
            name: header.kinds[0].clone(),
        },
    );
    let mut after = before.clone();
    after.next += 1;
    for n in [10, 11] {
        after.nodes.remove(&id(n));
    }
    after.links.remove(&id(12));
    after.timers.remove(&id(13));
    for n in [4, 15, 30] {
        after.nodes.insert(id(n), body(&header, n, header.zone));
    }
    let three = after.nodes.get_mut(&id(3)).unwrap();
    Arc::make_mut(&mut three.fields).insert(30, Value::Uint(99));
    let delta = delta_of(&header, &before, &after);
    let (old, new) = (
        project(&header, &before).unwrap(),
        project(&header, &after).unwrap(),
    );
    let encodings = |s: &Value| -> Vec<Vec<u8>> {
        arr(field(map(s).unwrap(), 2).unwrap())
            .unwrap()
            .iter()
            .map(|r| encoded(r).unwrap())
            .collect()
    };
    let frames = std::cell::RefCell::new(None);
    let mut plan = in_place(&header, &old, &delta, &frames)
        .unwrap()
        .expect("played in place");
    assert_eq!((plan.removed.len(), plan.added.len()), (2, 3));
    let mut enc = encodings(&old);
    assert_eq!(
        streamed_digest(&old, &enc, Some(&plan)).unwrap(),
        digest(&new).unwrap(),
        "the whole path's digest"
    );
    let mut s = old.clone();
    plan.swap(&mut s);
    assert_eq!(s, new, "the whole path's state");
    assert_eq!(
        s,
        apply_observation(&header, &old, &Value::Map(delta.clone())).unwrap()
    );
    plan.encodings_after(&mut enc, &s).unwrap();
    assert_eq!(enc, encodings(&new), "the rows' encodings after");
    plan.swap(&mut s);
    assert_eq!(s, old, "swapped back, the state before");
    // A node made inside a node gone.
    let mut inside = delta.clone();
    let Some(Value::Array(rows)) = inside.get_mut(&2) else {
        unreachable!()
    };
    let row = Value::Array(vec![
        id(14).to_value(),
        body(&header, 14, id(10)).to_value(),
    ]);
    rows.push(row);
    rows.sort_by_key(|r| read_id(&arr(r).unwrap()[0]).unwrap());
    assert!(
        in_place(&header, &old, &inside, &std::cell::RefCell::new(None))
            .unwrap()
            .is_none(),
        "a node made inside one gone"
    );
}
