//! #11169: a boat put down where there is no water, or too far out for anybody to board it, is put there as asked, and
//! whoever asked is told at once: that it is of no use there, and the nearest spot where it is. Moved to that spot it is
//! boarded and nothing is said any more. A check says it before anything is written; a water taken away under it says it
//! too.
use super::undo_places::{Seats, pond};
use super::*;
use replica::world_model::show;

/// The spot and how far it is, in `said`, µm.
fn spot_in(said: &str) -> ([i64; 2], i64) {
    let after = |from: &str, until: &str| {
        let at = said
            .find(from)
            .unwrap_or_else(|| panic!("{from:?} in {said:?}"))
            + from.len();
        let number = &said[at..at + said[at..].find(until).unwrap()];
        let (whole, part) = number.split_once('.').expect(number);
        let least = whole.trim_start_matches('-').parse::<i64>().unwrap() * M;
        let v = least + part.parse::<i64>().unwrap() * 10_000;
        if whole.starts_with('-') { -v } else { v }
    };
    let x = after("nearest spot for it: x ", ",");
    let z = after(", z ", ",");
    let far = &said[said.find(", z ").unwrap() + 4..];
    let far = &far[far.find(", ").unwrap() + 2..];
    let far = far[..far.find(" m from there").unwrap()]
        .split_once('.')
        .unwrap();
    let far = far.0.parse::<i64>().unwrap() * M + far.1.parse::<i64>().unwrap() * 10_000;
    ([x, z], far)
}

#[test]
fn i11169_a_boat_with_no_water_or_too_far_out_is_told_the_nearest_spot() {
    let s = Seats::of("i11169-dry", &pond(), "moored", (0, 0));
    let _served = s.serve();
    let (mut ada, a) = s.soul(0);
    let to = |node: Id, [x, z]: [i64; 2]| {
        let mut at = s.spot([0, 0]);
        (at.position.x, at.position.z) = (x, z);
        Op::Move {
            node: Ref::Node(node),
            at,
        }
    };
    // Its course is written once more as it comes to rest: an edit planned before that is asked again, as it says itself.
    let puts = |op: Op| {
        (0..5)
            .map(|_| socket_end(&mut s.sends(vec![op.clone()])))
            .find(|got| got.reason != "edit.stale")
            .unwrap()
    };

    // On dry ground 18 m from the shore, which lies at x 8 m.
    let (said, made) = s.says("a canoe on dry land", &[s.chair([-10, 5])]);
    let boat = made[&1];
    for part in [
        "of use only on water at least 120 mm deep".to_owned(),
        format!("the canoe {}, nearest spot for it: ", show(boat)),
        "; next: ".to_owned(),
    ] {
        assert!(said.contains(&part), "{part:?} in {said:?}");
    }
    let (spot, far) = spot_in(&said);
    assert!((8 * M + 300_000..10 * M).contains(&spot[0]), "{said}");
    assert!((spot[1] - 5 * M).abs() < 3 * M, "straight there: {said}");
    assert!((18 * M..21 * M).contains(&far), "{said}");
    let got = ada.act("eden:ride", boat, BTreeMap::new());
    println!("#11169 aboard on dry land: {} {}", got.reason, got.detail);
    if got.kind == 1 {
        ada.act("eden:rise", boat, BTreeMap::new());
    }
    let (said, _) = s.says("moved to that spot", &[to(boat, spot)]);
    assert_eq!(said, "", "it is right there");
    s.boards("at the spot it was told", (&mut ada, a), boat);

    // In the middle of the pond nobody boards it: the nearest spot is one that somebody does.
    let got = puts(to(boat, [17 * M, 5 * M]));
    println!("#11169 far out: {}", got.detail);
    assert_eq!(got.kind, 1, "{got:?}");
    assert!(got.detail.contains("nobody can board"), "{got:?}");
    assert!(!got.detail.contains("of use only on"), "{got:?}");
    let (spot, far) = spot_in(&got.detail);
    assert!((10 * M..14 * M).contains(&spot[0]), "{got:?}");
    assert!((3 * M..8 * M).contains(&far), "{got:?}");
    let got = puts(to(boat, spot));
    assert!(got.kind == 1 && !got.detail.contains("nobody"), "{got:?}");
    s.boards("at the spot it was told, out there", (&mut ada, a), boat);

    // The pond taken away: both boats lie dry, and there is no other water.
    let (copy, _) = served_copy(&s.w);
    for id in [boat, s.im.nodes["moored"]] {
        let n = copy.tree().node(copy.tree().handle(id).unwrap()).unwrap();
        let home = worldd::carrier::home_of(n.fields());
        println!("#11169 {}, its course from {home:?}", show(id));
        assert!(home.is_some(), "it is on a course until then");
    }
    // By what it is: a seed lays a punt on the pond, so its things' ids are not all those of the facts.
    let on = copy.tree().handle(s.w.ground).unwrap();
    let on = copy.tree().children(on).unwrap().iter();
    let water = on
        .filter_map(|&h| copy.tree().node(h))
        .find(|n| sim::courses::punts::is_water(n.fields()))
        .expect("the pond");
    let node = Ref::Node(water.id());
    let (said, _) = s.says("the pond taken away", &[Op::Remove { node }]);
    for id in [boat, s.im.nodes["moored"]] {
        let part = format!("the canoe {}, no spot for it within 300 m", show(id));
        assert!(said.contains(&part), "{part:?} in {said:?}");
    }
    let back = s.asks(&Asked::Undo);
    assert_eq!(back.kind, 1, "{back:?}");
    assert!(!back.detail.contains("of use only on"), "{back:?}");
    s.boards("its water back", (&mut ada, a), boat);
}
