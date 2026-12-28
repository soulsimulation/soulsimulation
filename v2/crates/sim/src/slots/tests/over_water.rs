//! #11181: nobody walks through the air into a boat or out of it. The way goes over the deck to its rim, down just inside
//! the boat's side and level from there to the seat, and back the same way. A boat farther from the deck than a step is
//! boarded as before.

use super::*;
use crate::slots::{CLIMB_SAMPLE, Climb, Footing, STEP_ACROSS, rise_bound};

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

fn ask(w: &mut World) -> Result<u64, replica::effects::Refusal> {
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
    // The boat's side is found to a sample, so the way is level at the latest that much farther in.
    let (deck, inside) = (SIDE + gap, SIDE - clearance() - CLIMB_SAMPLE);
    for (i, q) in path.iter().enumerate() {
        assert!(
            q.z < deck || q.y == 0,
            "{what}, tick {i}: {q:?} in the deck"
        );
        assert!(
            q.z > inside || q.y == -BELOW,
            "{what}, tick {i}: {q:?} over the boat's bottom"
        );
    }
    let level = |f: &dyn Fn(&Vec3) -> bool| path.iter().filter(|q| f(q)).count();
    assert!(
        level(&|q| q.z < inside - 100_000) > 3,
        "{what}: through the boat"
    );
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

/// At a bank too steep to stand on, a strip between the water and the ground, a body walks out over it as it walked in:
/// it is never set on the bank at once. The strip lies farther off than the boat's side and a body's clearance.
#[test]
fn i11181_a_body_walks_out_over_a_steep_bank_as_it_walked_in() {
    let mut w = moored(400_000);
    w.water[0][3] -= 200_000;
    let n = ask(&mut w).expect("getting in");
    let contact = w.moves.record(n).expect("in progress").contact_at();
    let mut t = 0;
    let path = feet(&mut w, &mut t, contact + 1_000_000);
    within_a_walk("in", &path);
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
    within_a_walk("out", &path);
    assert!(path[0].z < SIDE, "it sets off in the boat: {:?}", path[0]);
    let p = w.c.body(b).expect("a body").pose;
    assert!(matches!(p.support, Support::Surface { .. }), "on the bank");
    assert_eq!(p.position.y, 0);
}

/// Body 0 gets into a boat moored 400 mm off, and somebody then stands `off` µm along the deck from the one stand point
/// its seats lead to; then it gets out. That stand point, where the other stands, and the way it took.
fn out_past(off: i64) -> (World, Vec3, Vec3, Vec<Vec3>) {
    let mut w = moored(400_000);
    let n = ask(&mut w).expect("getting in");
    let contact = w.moves.record(n).expect("in progress").contact_at();
    let mut t = 0;
    feet(&mut w, &mut t, contact + 1_000_000);
    let b = w.bodies[0];
    let stand = w.slots.place(w.chair).expect("a place").stand();
    let stand = stand.expect("a stand point");
    let stand = Vec3::new(stand.x, 0, stand.z);
    let first = w.mint.mint().expect("id");
    let frame = Frame {
        node: fixture(1),
        slot: None,
    };
    let at = Vec3::new(stand.x + off, 0, stand.z);
    let placed = w.floors[&fixture(1)].place(first, frame, at, Quat::IDENTITY);
    w.c.add(family(), placed.expect("on the deck"))
        .expect("added");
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
    let p = w.c.body(b).expect("a body").pose;
    assert!(matches!(p.support, Support::Surface { .. }), "on the deck");
    assert_eq!(p.position.y, 0);
    assert_eq!(w.slots.holder(w.chair), None, "let go");
    (w, stand, at, path)
}

fn far(p: Vec3, q: Vec3) -> i64 {
    let (dx, dz) = (i128::from(p.x - q.x), i128::from(p.z - q.z));
    (dx * dx + dz * dz).isqrt() as i64
}

/// #11169: two out of one boat. Its seats have one stand point between them, and the first to get out stands on it; the
/// deck is higher than a step, so nobody climbs onto it elsewhere. The other steps off beside the first, as it would
/// have onto the stand point, and passes nobody over the deck. Before: refused `off-surface` while the first stood
/// there, on a deck 10 m long.
#[test]
fn i11169_whoever_gets_out_second_steps_off_beside_the_first() {
    let (w, stand, at, path) = out_past(0);
    within_a_walk("out", &path);
    assert!(path[0].z < SIDE, "it sets off in the boat: {:?}", path[0]);
    for q in path.iter().filter(|q| q.z >= SIDE + 400_000) {
        let near = far(*q, at);
        assert!(
            near >= crate::controller::LANDING_ROOM,
            "{near} um by {q:?}"
        );
    }
    let end = w.c.body(w.bodies[0]).expect("a body").pose.position;
    let apart = Size::Standard.apart_mm(Size::Standard) * 1000;
    let most = Size::Standard.room_mm(Size::Standard) * 1000 + rise_bound(STANDARD_BUILD);
    let to = far(end, stand);
    println!("#11169 the second one ends {to} um from the first, at {end:?}");
    assert!((apart..=most).contains(&to), "{to} um from the first");
}

/// With somebody near the stand point and not on it, a rise ends where it always did: by the stand point, as far from
/// them as a landing keeps at the least. The step beside is for one that is else refused.
#[test]
fn i11169_with_somebody_near_the_stand_point_it_ends_where_it_did() {
    let (w, stand, at, _) = out_past(200_000);
    let end = w.c.body(w.bodies[0]).expect("a body").pose.position;
    let (by, near) = (far(end, stand), far(end, at));
    println!("#11169 it ends {by} um from the stand point, {near} um from them");
    assert!(by <= rise_bound(STANDARD_BUILD), "{by} um from it");
    assert!(near >= crate::controller::LANDING_ROOM, "{near} um off");
}

/// A boat moored farther off than a step is got into as before, never refused: down in one line from the rim.
#[test]
fn i11181_a_boat_farther_off_than_a_step_is_boarded_as_before() {
    let gap = 2_700_000;
    let mut w = moored(gap);
    let n = ask(&mut w).expect("getting in");
    let contact = w.moves.record(n).expect("in progress").contact_at();
    let mut t = 0;
    let path = feet(&mut w, &mut t, contact + 1_000_000);
    within_a_walk("far off", &path);
    let b = w.bodies[0];
    assert_eq!(w.c.body(b).expect("a body").pose.support, Support::Slot);
    let there = path.iter().find(|q| q.z < SIDE).expect("over the boat");
    assert!(there.y > -BELOW, "it is still on its way down: {there:?}");
}

/// Cut on its way through the boat, it goes back by the boat's side and the rim.
#[test]
fn i11181_a_way_in_cut_inside_the_boat_goes_back_by_its_side() {
    let mut w = moored(400_000);
    let start = w.c.body(w.bodies[0]).expect("a body").pose.position;
    let n = ask(&mut w).expect("getting in");
    let mut t = 0;
    let mut path = vec![start];
    while path
        .last()
        .is_none_or(|q| q.z > SIDE - clearance() - 300_000)
    {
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

/// A quay from `edge` on (z), with water before it up to `shore`; both as a running world is asked for them: the floor by
/// the micrometre, the water by the whole millimetre.
struct Quay {
    shore: i64,
    edge: i64,
}

impl Footing for Quay {
    fn stand(&self, p: Vec3) -> Option<Vec3> {
        (p.z >= self.edge).then_some(p)
    }
    fn wet(&self, p: Vec3) -> bool {
        (p.z + 500) / 1000 * 1000 < self.shore
    }
    fn sealed(&self, _: Vec3) -> bool {
        false
    }
}

/// A sample of the way that falls less than half a millimetre before the quay's edge is no wall: the water ends there by
/// the millimetre and the floor begins by the micrometre. A film showed it in Eden: from one place on a pier the Soul went
/// step by step, from another 4 cm beside it it stood and then sat in the boat.
///
/// Nor is a strip narrower than a body's clearance: the bank of a canal, too steep to stand on, from which a canoe is
/// boarded. A wider one leaves no way, as a wall does, and nobody who gets out is sent over one.
#[test]
fn i11181_a_way_whose_sample_falls_on_the_quays_edge_is_a_way() {
    let to = Vec3::new(0, 0, 2_000_000);
    let n = to.z / CLIMB_SAMPLE + 1;
    let sample = (0..=n)
        .map(|k| to.z * k / n)
        .find(|z| z % 1000 >= 500 && *z > 200_000)
        .expect("a sample past the half millimetre");
    let edge = (sample + 500) / 1000 * 1000;
    let way = |shore: i64, sits: bool| {
        let ground = Quay { shore, edge };
        let climb = Climb {
            ground: &ground,
            own: &[],
            taken: &|_| false,
            from: Vec3::new(0, 0, 0),
            base: 0,
            build: STANDARD_BUILD,
        };
        match sits {
            true => climb.way_in(to),
            false => climb.way_out(to),
        }
    };
    let quay = Quay { shore: edge, edge };
    let at = Vec3::new(0, 0, sample);
    assert!(!quay.holds(at) && !quay.wet(at), "neither at {sample}");
    assert!(way(edge, false), "the way over the edge");
    assert!(way(edge, true), "the same way in");
    assert!(way(edge - 200_000, true), "in over 0.2 m of steep bank");
    assert!(!way(edge - 200_000, false), "nobody is put out on one");
    let wall = 2 * clearance();
    assert!(!way(edge - wall, true), "the least a wall takes, {wall} um");
    let half = edge - clearance() - 2 * CLIMB_SAMPLE;
    assert!(!way(half, true), "nor half of it");
    assert!(!way(-1_000_000, true), "and no water before it: no way");
}
