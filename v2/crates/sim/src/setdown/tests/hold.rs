//! What trails behind the hand that carries it (a jar held by its handle, a pan by its) is put down with its hold to
//! that hand's own side of the body, not away from the body. On N2's small built world, with made-up things and tops.
use super::beside::standing_on;
use super::sized::{lying, spot, world};
use super::*;
use replica::bodies::{Class, F_DEFAULT_FAMILY, Family, Resource, default_family};
use replica::tree::Sizes;

/// Things as their entries state them: how they are carried, width, height and depth, and where their holds are along
/// their own +x, mm.
const HELD: [(&str, &str, [i64; 3], &[i64]); 6] = [
    ("jar", "one_hand", [90, 90, 84], &[62]),
    ("pan", "one_hand", [290, 60, 180], &[130]),
    // Its hold is on the other side: its spout is ahead.
    ("jug", "one_hand", [290, 260, 200], &[-135]),
    ("board", "one_hand", [420, 40, 300], &[210]),
    ("basin", "two_hands", [290, 200, 290], &[140]),
    ("tray", "one_hand", [290, 40, 200], &[140, -140]),
];

/// The world of `sized.rs` with [`HELD`], its root saying which slot of a body is which hand where `hands` is.
fn holding(hands: bool) -> Eden {
    let mut e = world();
    for (name, how, size, holds) in HELD {
        let points: Vec<String> = (holds.iter().enumerate())
            .map(|(n, x)| format!(r#""hold_{n}": {{"role": "grip", "at_mm": [{x}, 50, 0]}}"#))
            .collect();
        let text = format!(
            r#"{{"motion": {{"how": "{how}"}}, "geometry": {{"bounds_mm": {size:?}}}, "points": {{{}}}}}"#,
            points.join(", ")
        );
        let entry = Sizes::of(&parse(&text).unwrap());
        let sizes = &mut e.town.doors.rules.sizes;
        sizes.insert(format!("test:{name}"), entry);
    }
    if hands {
        let hand = |name: &str, slot| Resource {
            name: Name::new(name).unwrap(),
            class: Class::Manipulator,
            slot: Some(slot),
        };
        let family = Family {
            name: Name::new("test:people").unwrap(),
            resources: vec![hand("souls:hand-left", 1), hand("souls:hand-right", 2)],
        };
        let root = e.nodes["world"];
        let p = e.world_part(vec![(
            root,
            Audience::Everyone,
            replica::effects::Body::Changes(vec![replica::effects::ChangeRec {
                change: replica::effects::Change::Set {
                    node: root,
                    field: F_DEFAULT_FAMILY,
                    to: default_family(&e.holder, &family),
                    by: None,
                },
                rest: replica::effects::Rest::new(),
            }]),
        )]);
        e.commit(p);
    }
    e
}

/// A Soul's body at `at` that faces `turn` (millidegrees about the vertical; 0: along +x).
fn facing(e: &mut Eden, at: Vec3, turn: i64) -> Id {
    let (kind, g, soul) = (e.holder.clone(), e.ground, e.spare.remove(0));
    let turned = Quat::from_yaw_mdeg(turn).unwrap();
    let at = Vec3::new(at.x, 0, at.z);
    let body = e.create_turned(kind, g, (at, turned), g, BTreeMap::new());
    e.souls.insert(body, soul);
    body
}

/// Which way the hold of `thing` (its own +x) points from its middle on the plan, seen by `body`: degrees from the way
/// the body faces, 0 ahead, 90 to its left, 270 to its right.
fn hold_seen(e: &Eden, thing: Id, body: Id) -> i64 {
    let way = |id| {
        let x = Vec3::new(1_000_000, 0, 0);
        let v = root_of(&e.town.tree, id).unwrap().rot.rotate(x).unwrap();
        (-v.z as f64).atan2(v.x as f64).to_degrees()
    };
    ((way(thing) - way(body)).round() as i64).rem_euclid(360)
}

/// Body `body` puts a new `name` down out of its left or its right hand: the thing.
fn put(
    e: &mut Eden,
    body: Id,
    (name, right): (&str, bool),
    (word, on, faces): (Word, Option<Id>, Facing),
) -> Result<Id, Refusal> {
    let at = e.pos(body);
    let at = Vec3::new(at.x, 0, at.z);
    if right && crate::slots::in_slot(&e.town.tree, body, 1).is_none() {
        let other = lying(e, "mug", at);
        e.take(body, other);
    }
    let thing = lying(e, name, at);
    e.take(body, thing);
    e.set_down(body, What::Held(thing), word, on, faces)?;
    Ok(thing)
}

const LEFT: i64 = 90;
const RIGHT: i64 = 270;

/// On the ground a jar and a pan stand with the hold exactly to the side of the hand that had them, whichever way the
/// body faces; what does not trail behind its hand stands as it was in it: its +x ahead.
#[test]
fn the_hold_is_to_the_side_of_the_hand_that_put_it_down() {
    let mut e = holding(true);
    for (n, turn) in [0, 90_000, 217_000].into_iter().enumerate() {
        for (k, (right, side)) in [(false, LEFT), (true, RIGHT)].into_iter().enumerate() {
            let far = Vec3::new(5_000_000 * k as i64, 0, 5_000_000 * n as i64);
            let body = facing(&mut e, spot().plus(far).unwrap(), turn);
            for (name, ..) in HELD {
                let here = (Word::Here, None, Facing::AsItWas);
                let thing = put(&mut e, body, (name, right), here).unwrap();
                let want = if matches!(name, "jar" | "pan") {
                    side
                } else {
                    0
                };
                let got = hold_seen(&e, thing, body);
                assert_eq!(got, want, "{name}, right hand {right}, facing {turn}");
            }
        }
    }
}

/// On a table it is the quarter turn of the table nearest to that: at most 45 degrees off, never ahead.
#[test]
fn on_a_table_the_hold_is_as_near_to_that_side_as_the_table_lets_it() {
    for turn in [0, 40_000, 90_000, 200_000] {
        for (right, side) in [(false, LEFT), (true, RIGHT)] {
            let mut e = holding(true);
            let (_, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
            let body = facing(
                &mut e,
                spot().plus(Vec3::new(1_500_000, 0, 0)).unwrap(),
                turn,
            );
            for name in ["jar", "pan"] {
                let on = (Word::On, Some(table), Facing::AsItWas);
                let thing = put(&mut e, body, (name, right), on).unwrap();
                assert_eq!(e.pos(thing).y, 760_000, "{name} on the top");
                let off = (hold_seen(&e, thing, body) - side).rem_euclid(360);
                let off = off.min(360 - off);
                assert!(
                    off <= 45,
                    "{name}, right hand {right}, facing {turn}: {off} off"
                );
            }
        }
    }
}

/// A facing that is asked stays what it was: toward a thing behind the body its front (+z) is to that thing, so its hold
/// is to the right, though the left hand had it.
#[test]
fn a_facing_that_is_asked_is_kept() {
    let at = Vec3::new(-4_000_000, 0, 0);
    let seen = [false, true].map(|hands| {
        let mut e = holding(hands);
        let body = facing(&mut e, spot(), 0);
        let mark = lying(&mut e, "mug", spot().plus(at).unwrap());
        let toward = (Word::Here, None, Facing::Toward(mark));
        let thing = put(&mut e, body, ("jar", false), toward).unwrap();
        hold_seen(&e, thing, body)
    });
    assert_eq!(seen[0], seen[1]);
    assert_ne!(seen[1], LEFT);
}

/// A top with room for a pan only as it is in the hand takes it so: it is not refused for the turn.
#[test]
fn where_only_the_way_it_is_held_fits_it_is_put_down_so() {
    let mut e = holding(true);
    let narrow = [0, 0, 160, 100, 0, 0, 760];
    let (body, shelf) = tiered(&mut e, spot(), &[narrow], 760);
    let on = (Word::On, Some(shelf), Facing::AsItWas);
    let pan = put(&mut e, body, ("pan", false), on).unwrap();
    assert_eq!(e.pos(pan).y, 760_000);
    assert_eq!(hold_seen(&e, pan, body), 0, "as it was in the hand");
    // A jar has room either way.
    let mut e = holding(true);
    let (body, shelf) = tiered(&mut e, spot(), &[narrow], 760);
    let on = (Word::On, Some(shelf), Facing::AsItWas);
    let jar = put(&mut e, body, ("jar", false), on).unwrap();
    assert_eq!(hold_seen(&e, jar, body), LEFT);
}

/// Beside a mug on such a top it goes on that top as it is in the hand, not on the ground for the turn.
#[test]
fn beside_a_thing_on_a_narrow_top_it_stays_on_that_top() {
    let mut e = holding(true);
    let (body, shelf) = tiered(&mut e, spot(), &[[0, 0, 400, 100, 0, 0, 760]], 760);
    let mug = standing_on(&mut e, "mug", shelf, Vec3::new(0, 760_000, 0));
    let by = (Word::NextTo, Some(mug), Facing::AsItWas);
    let pan = put(&mut e, body, ("pan", false), by).unwrap();
    assert_eq!(e.pos(pan).y, 760_000);
    assert_eq!(hold_seen(&e, pan, body), 0, "as it was in the hand");
}

/// Where the world does not say which hand is which, nothing is turned.
#[test]
fn with_no_word_on_the_hands_it_stays_as_it_was() {
    let mut e = holding(false);
    let body = facing(&mut e, spot(), 0);
    let here = (Word::Here, None, Facing::AsItWas);
    let jar = put(&mut e, body, ("jar", false), here).unwrap();
    assert_eq!(hold_seen(&e, jar, body), 0);
}
