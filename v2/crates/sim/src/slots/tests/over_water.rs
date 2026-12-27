//! #11181: nobody walks through the air into a boat or out of it. The way goes over the deck to its rim, down just inside
//! the boat's side and level from there to the seat, and back the same way; what lies farther from the deck than a step is
//! refused with the distance and what to do.

use super::*;
use crate::slots::STEP_ACROSS;

/// How far below the deck the boat's bottom lies, and how high its bench is over that, µm.
const BELOW: i64 = 700_000;
const BENCH: i64 = 300_000;
/// How far the boat reaches from the seat toward the deck, µm.
const SIDE: i64 = 1_500_000;

/// How far past its last standing point a deck reaches, µm: a standard body's clearance.
fn clearance() -> i64 {
    (STANDARD_BUILD.size.radius_mm() + crate::ground::MARGIN) * 1000
}

/// A seat in a boat whose side lies `gap` µm from the edge of a deck, and body 0 at that edge.
fn moored(gap: i64) -> World {
    let front = SIDE + gap + clearance();
    let place = Place {
        height: BENCH,
        stand: [0, front],
        ..chair()
    };
    let mm = i32::try_from(front / 1000).expect("mm");
    let mut w = world_with(place, Vec3::new(0, BENCH - BELOW, 0), mm, front + 200_000);
    let (x, z) = (600_000, 1_000_000);
    w.slots
        .footprint(w.chair, vec![[[-x, -z], [x, -z], [x, SIDE], [-x, SIDE]]]);
    w.water = vec![[-FLOOR, -FLOOR, FLOOR, front]];
    w
}

fn ask(w: &mut World) -> R<u64> {
    let m = mv("souls:sit");
    let req = Request {
        body: w.bodies[0],
        thing: w.chair,
        slot: None,
        mv: &m,
        stance: Stance::Sit,
    };
    let floors = Wet {
        floors: &w.floors,
        water: &w.water,
        sealed: &w.sealed,
        every_class: w.every_class,
    };
    let s = &mut w.slots;
    s.commit(
        &mut w.c,
        &mut w.due,
        &mut w.mint,
        &mut w.moves,
        &Near,
        &floors,
        &[req],
        0,
    )
    .remove(0)
    .1
}

/// Where body 0's feet are after each tick from `t` until `until`, while it is not seated.
fn feet(w: &mut World, t: &mut i64, until: i64) -> Vec<Vec3> {
    let b = w.bodies[0];
    let mut path = Vec::new();
    while *t < until {
        while let Some(due) = w.due.fire(*t + 1) {
            let floors = Wet {
                floors: &w.floors,
                water: &w.water,
                sealed: &w.sealed,
                every_class: w.every_class,
            };
            w.slots
                .fire(
                    &mut w.c,
                    &mut w.due,
                    &mut w.mint,
                    &mut w.moves,
                    &Near,
                    &floors,
                    &due,
                )
                .expect("a move's timer");
        }
        assert!(w.c.step(&w.floors, 50_000, *t + 50_000).refused.is_empty());
        let p = w.c.body(b).expect("a body").pose;
        if p.support != Support::Slot {
            path.push(p.position);
        }
        *t += 50_000;
    }
    path
}

/// Level over the deck, level inside the boat, and up or down only between the two.
fn on_things(what: &str, path: &[Vec3], gap: i64) {
    within_a_walk(what, path);
    let (deck, inside) = (SIDE + gap, SIDE - clearance());
    for (i, q) in path.iter().enumerate() {
        assert!(q.z < deck || q.y == 0, "{what}, tick {i}: {q:?} in the deck");
        assert!(
            q.z > inside || q.y == -BELOW,
            "{what}, tick {i}: {q:?} over the boat's bottom"
        );
    }
    let level = |f: &dyn Fn(&Vec3) -> bool| path.iter().filter(|q| f(q)).count();
    assert!(level(&|q| q.z < inside - 100_000) > 3, "{what}: through the boat");
}

#[test]
fn i11181_the_way_into_a_boat_goes_down_at_its_side_and_level_inside_it_and_back_the_same() {
    for gap in [0, 400_000, STEP_ACROSS - 100_000] {
        let mut w = moored(gap);
        let n = ask(&mut w).expect("getting in");
        let contact = w.moves.record(n).expect("in progress").contact_at();
        let mut t = 0;
        let path = feet(&mut w, &mut t, contact + 1_000_000);
        on_things("in", &path, gap);
        let b = w.bodies[0];
        assert_eq!(w.c.body(b).expect("a body").pose.support, Support::Slot);
        let up = mv("souls:rise");
        let up = w.slots.rise(
            &mut w.c,
            &mut w.due,
            &mut w.mint,
            &mut w.moves,
            &Near,
            b,
            &up,
            t,
        );
        let up = w.moves.record(up.expect("rising")).expect("in progress");
        let until = up.contact_at() + 12_000_000;
        let path = feet(&mut w, &mut t, until);
        on_things("out", &path, gap);
        let p = w.c.body(b).expect("a body").pose;
        assert!(matches!(p.support, Support::Surface { .. }), "on the deck");
        assert_eq!(p.position.y, 0);
    }
}

#[test]
fn i11181_a_boat_farther_off_than_a_step_is_refused_with_the_distance() {
    let mut w = moored(2_700_000);
    let start = w.c.body(w.bodies[0]).expect("a body").pose;
    let e = ask(&mut w).expect_err("nobody crosses 2.7 m of nothing");
    assert_eq!(e.name, "place-too-far-across");
    assert!(e.detail.contains(" 1000 mm; next: "), "{e}");
    let mm: i64 = e
        .detail
        .split(" mm of open space")
        .next()
        .and_then(|s| s.rsplit(' ').next())
        .and_then(|s| s.parse().ok())
        .expect("the distance");
    assert!((2_600..=2_800).contains(&mm), "{e}");
    let mut t = 0;
    feet(&mut w, &mut t, 1_000_000);
    assert_eq!(w.c.body(w.bodies[0]).expect("a body").pose, start);
    assert_eq!(w.slots.holder(w.chair), None);
}

/// Cut on its way through the boat, it goes back by the boat's side and the rim.
#[test]
fn i11181_a_way_in_cut_inside_the_boat_goes_back_by_its_side() {
    let mut w = moored(400_000);
    let start = w.c.body(w.bodies[0]).expect("a body").pose.position;
    let n = ask(&mut w).expect("getting in");
    let mut t = 0;
    let mut path = vec![start];
    while path.last().is_none_or(|q| q.z > SIDE - clearance() - 300_000) {
        let next = t + 50_000;
        path.extend(feet(&mut w, &mut t, next));
        assert!(t < 60_000_000, "it gets into the boat");
    }
    let b = w.bodies[0];
    let floors = Wet {
        floors: &w.floors,
        water: &w.water,
        sealed: &w.sealed,
        every_class: false,
    };
    w.slots
        .cancel(
            &mut w.c,
            &mut w.due,
            &mut w.moves,
            &floors,
            b,
            n,
            t,
            Name::new("test:left").expect("a name"),
        )
        .expect("left");
    let until = t + 15_000_000;
    path.extend(feet(&mut w, &mut t, until));
    on_things("cut", &path, 400_000);
    assert_eq!(w.c.body(b).expect("a body").pose.position, start);
}
