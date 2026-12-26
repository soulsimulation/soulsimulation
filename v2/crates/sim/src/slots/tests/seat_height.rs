//! #11089: a body never crosses the air at its old height on the way onto a seat or off it. It goes up or down along the
//! way, no faster than a walk's climb, and is where its feet are on the seat when it is handed in: for a boat's seat below
//! its jetty and for a seat high above its floor alike. On a seat level with its floor nothing changes.

use super::*;
use crate::slots::{LEGS_HANG, climb_glide};

/// A seat `height` µm over what it stands on, that `base` µm over the floor: a rowing boat's bench 2.15 m below the deck
/// of its jetty, and a seat 1.8 m up, where a sitter's feet hang 0.6 m over the floor.
const BOAT: (i64, i64) = (-2_150_000, 300_000);
const HIGH: (i64, i64) = (0, 1_800_000);

/// The chair as that seat, with body 0 at its stand point.
fn world_at((base, height): (i64, i64)) -> World {
    let point = Vec3::new(0, base + height, 0);
    world_with(Place { height, ..chair() }, point, -5_000, 300_000)
}

/// Where the deck's floor ends for a body, z, µm: what it stands on reaches a clearance farther.
const DECK: i64 = 528_000;

/// The boat by a deck that ends between its seat and body 0, who stands half a metre in on it.
fn world_by_a_deck() -> World {
    let (base, height) = BOAT;
    let place = Place {
        height,
        stand: [0, 489_000],
        ..chair()
    };
    let point = Vec3::new(0, base + height, 20_000);
    let mut w = world_with(place, point, 528, 1_028_000);
    let hull = [
        [-250_000, -250_000],
        [250_000, -250_000],
        [250_000, 228_000],
        [-250_000, 228_000],
    ];
    w.slots.footprint(w.chair, vec![hull]);
    w
}

/// Over the deck a body is on it, never in it.
fn never_in_the_deck(path: &[Vec3]) {
    for (i, q) in path.iter().enumerate() {
        assert!(q.z < DECK || q.y == 0, "tick {i}: {q:?}, in the deck");
    }
}

/// Where the feet are of who sits there, over the floor.
fn feet((base, height): (i64, i64)) -> i64 {
    base + (height - LEGS_HANG).max(0)
}

/// Asks for the seat for body 0 at 0, in `stance`: the move.
fn get_in(w: &mut World, stance: Stance) -> u64 {
    let m = mv("souls:sit");
    let req = Request {
        body: w.bodies[0],
        thing: w.chair,
        slot: None,
        mv: &m,
        stance,
    };
    let floors = &w.floors;
    let s = &mut w.slots;
    s.commit(
        &mut w.c,
        &mut w.due,
        &mut w.mint,
        &mut w.moves,
        &Near,
        floors,
        &[req],
        0,
    )
    .remove(0)
    .1
    .expect("sitting down")
}

/// Runs `w` from `t` until `until`: where body 0's feet are after each tick, with those of who sits at `sits`.
fn feet_until(w: &mut World, t: &mut i64, until: i64, sits: i64) -> Vec<Vec3> {
    let mut path = Vec::new();
    let b = w.bodies[0];
    while *t < until {
        let (q, seated) = tick_on(w, b, *t);
        path.push(Vec3::new(q.x, if seated { sits } else { q.y }, q.z));
        *t += 50_000;
    }
    path
}

/// Body 0 gets in, sits a while and gets up again: where its feet are after each tick, and the sit's contact.
fn in_and_out(at: (i64, i64), stance: Stance, sits: i64) -> (Vec<Vec3>, i64) {
    in_and_out_of(world_at(at), stance, sits)
}

fn in_and_out_of(mut w: World, stance: Stance, sits: i64) -> (Vec<Vec3>, i64) {
    let b = w.bodies[0];
    let mut path = vec![w.c.body(b).expect("a body").pose.position];
    let n = get_in(&mut w, stance);
    let contact = w.moves.record(n).expect("in progress").contact_at();
    let mut t = 0;
    path.extend(feet_until(&mut w, &mut t, contact, sits));
    assert_eq!(
        path.last().expect("a tick").y,
        sits,
        "at its height by contact"
    );
    path.extend(feet_until(&mut w, &mut t, contact + 1_000_000, sits));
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
    let up = up.contact_at();
    path.extend(feet_until(&mut w, &mut t, up + 8_000_000, sits));
    let p = w.c.body(b).expect("a body").pose;
    assert!(matches!(p.support, Support::Surface { .. }), "on its floor");
    assert_eq!((p.position.y, w.slots.holder(w.chair)), (0, None));
    (path, contact)
}

#[test]
fn i11089_a_body_goes_down_into_a_boat_and_up_out_of_it_along_the_way() {
    let sits = feet(BOAT);
    assert_eq!(sits, -2_150_000);
    let (path, contact) = in_and_out(BOAT, Stance::Sit, sits);
    within_a_walk("a boat below its jetty", &path);
    assert_eq!(contact, climb_glide(2_150_000), "it takes a climb's time");
}

/// The way to a boat lies over the deck's last piece: level to its rim and then down, and back up to the rim first.
#[test]
fn i11089_a_body_goes_over_the_decks_rim_and_never_sinks_into_it() {
    let (path, contact) = in_and_out_of(world_by_a_deck(), Stance::Sit, feet(BOAT));
    within_a_walk("a boat by a deck", &path);
    never_in_the_deck(&path);
    let over = |q: &&Vec3| q.z < DECK && q.y == 0;
    assert!(
        path.iter().filter(over).count() > 2,
        "past its floor, level"
    );
    let straight = climb_glide(2_150_000);
    assert!(
        (straight..straight + 2_000_000).contains(&contact),
        "{contact} µs"
    );
}

#[test]
fn i11089_a_body_goes_up_onto_a_high_seat_and_down_from_it_along_the_way() {
    let sits = feet(HIGH);
    assert_eq!(sits, 600_000);
    let (path, contact) = in_and_out(HIGH, Stance::Sit, sits);
    within_a_walk("a place 1.8 m up", &path);
    assert_eq!(contact, climb_glide(600_000), "it takes a climb's time");
}

#[test]
fn i11089_a_body_lies_down_on_a_lower_bed_along_the_way() {
    let (path, _) = in_and_out((-500_000, 450_000), Stance::Lie, -500_000);
    within_a_walk("a bed half a metre down", &path);
}

/// A chair, and a stool a sitter's legs reach down from: the start-up and every height as before.
#[test]
fn i11089_a_seat_on_its_floor_is_got_onto_as_before() {
    for height in [450_000, 900_000, LEGS_HANG] {
        let (path, contact) = in_and_out((0, height), Stance::Sit, 0);
        assert!(path.iter().all(|q| q.y == 0), "{height} µm: level");
        let own = mv("souls:sit").phases[0].length;
        assert_eq!(contact, own, "{height} µm: the sit's own start-up");
    }
}

/// Cut half way, it comes back the way it went, down or up, and stands where it began.
#[test]
fn i11089_a_sit_cut_half_way_comes_back_the_same_way() {
    for (what, at, mut w) in [
        ("a boat", BOAT, world_at(BOAT)),
        ("a boat by a deck", BOAT, world_by_a_deck()),
        ("a high place", HIGH, world_at(HIGH)),
    ] {
        let deck = what.ends_with("deck");
        let b = w.bodies[0];
        let start = w.c.body(b).expect("a body").pose.position;
        let n = get_in(&mut w, Stance::Sit);
        let half = w.moves.record(n).expect("in progress").contact_at() / 100_000 * 50_000;
        let (mut path, mut t) = (vec![start], 0);
        path.extend(feet_until(&mut w, &mut t, half, 0));
        let on = path.last().expect("a tick").y;
        assert!(on.abs() > feet(at).abs() / 3, "{what}: {on} µm on the way");
        let left = w.slots.cancel(
            &mut w.c,
            &mut w.due,
            &mut w.moves,
            &w.floors,
            b,
            n,
            t,
            Name::new("test:left").expect("a name"),
        );
        assert_eq!(left, Some(false), "{what}: its place is given back");
        path.extend(feet_until(&mut w, &mut t, half + 6_000_000, 0));
        within_a_walk(what, &path);
        if deck {
            never_in_the_deck(&path);
        }
        let p = w.c.body(b).expect("a body").pose;
        assert_eq!(p.position, start, "{what}: back where it began");
        assert!(matches!(p.support, Support::Surface { .. }));
        assert_eq!(w.slots.holder(w.chair), None);
    }
}
