//! #11089: a body never crosses the air at its old height on the way onto a seat or off it. It goes up or down along the
//! way, no faster than a walk's climb, and is where its feet are on the seat when it is handed in: for a boat's seat below
//! its jetty and for a seat high above its floor alike. On a seat level with its floor nothing changes.

use super::*;
use crate::slots::{LEGS_HANG, climb_glide};
use replica::kinds::defined::BOARD_MOST_MM;
use replica::rules::json::{Value as Json, parse};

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

/// A Soul on the last µm of a quay's far side, 6 m over the sea floor, gets down into a boat 0.7 m below: its way is
/// that long and no longer. It was read as standing on the sea floor, and climbed 5.3 m in 11.4 s.
#[test]
fn i11089_from_the_very_edge_of_a_quay_the_way_into_a_boat_is_as_long_as_it_is() {
    const QUAY: i64 = 6_000_000;
    let edge = Vec3::new(4_000_000, QUAY, 4_000_000);
    let (base, height) = (QUAY - 700_000, 300_000);
    let place = Place {
        height,
        stand: [-900_000, 0],
        ..chair()
    };
    let at = Vec3::new(edge.x + 900_000, base + height, edge.z);
    let mut w = world_with(place, at, 0, 1_000_000);
    let text = r#"{"format": "souls/import-eden/1", "kinds": [], "things": [], "doors": [], "places": [], "bake": {},
      "byRef": {}, "ground": {"tileM": 16, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAA==",
      "classes": "AA=="}]}}"#;
    let im = import_eden::load(text).expect("loads");
    let sea = crate::ground::Terrain::of(&im.tree, im.nodes["ground"]).unwrap();
    let quay = crate::ground::scene::Surface {
        y: QUAY,
        ring: vec![[0, 0], [edge.x, 0], [edge.x, 8_000_000], [0, 8_000_000]],
    };
    let sea = sea.expect("a terrain").with_tops(&[quay]);
    let corners = vec![
        [0, 6_000, 0],
        [4_000, 6_000, 0],
        [4_000, 6_000, 8_000],
        [0, 6_000, 8_000],
    ];
    let floor = fixture(1);
    let piece = Piece {
        outline: vec![corners.clone()],
        vertices: corners,
        triangles: vec![[0, 2, 1], [0, 3, 2]],
        ground: crate::gaits::Ground::Dry,
    };
    let on = Surface::new(floor, vec![piece]).on_terrain(sea, vec![vec![true; 2]]);
    let frame = Frame {
        node: floor,
        slot: None,
    };
    let body = w.bodies[0];
    let stands = on.place(body, frame, edge, Quat::IDENTITY).expect("placed");
    assert_eq!(stands.pose.position, edge, "on the quay");
    for b in &w.bodies {
        assert!(w.c.remove(*b));
    }
    w.c.add(family(), stands).expect("added");
    w.floors.insert(floor, on);
    // The boat lies by the quay, 0.15 m of water between them.
    let hull = [
        [-750_000, -1_500_000],
        [750_000, -1_500_000],
        [750_000, 1_500_000],
        [-750_000, 1_500_000],
    ];
    let hull = hull.map(|[x, z]| [at.x + x, at.z + z]);
    w.slots.footprint(w.chair, vec![hull]);
    let n = get_in(&mut w, Stance::Sit);
    let contact = w.moves.record(n).expect("in progress").ends[0];
    println!("#11089: from the edge of a quay into a boat in {contact} µs");
    assert!(contact <= 2_500_000, "{contact}");
    // #11287: the way itself, tick by tick: never faster than a walk and a walk's climb, never over the quay or under
    // the boat's floor, and there by contact.
    let sits = feet((base, height));
    let mut path = vec![edge];
    path.extend(feet_until(&mut w, &mut 0, contact, sits));
    within_a_walk("from the edge of a quay", &path);
    assert!(
        path.iter().all(|p| (sits..=QUAY).contains(&p.y)),
        "{path:?}"
    );
    assert_eq!(path.last().expect("a tick").y, sits, "in it: {path:?}");
}

/// The longest way there is into any boat of the library: boarded from as far off as a place may be, from a quay 1.2 m
/// above its bottom, the floor reaching so near the seat that all the way down is steep. Every seat is taken well inside
/// the time a form gives its sit ([`skills::form_runner::Limits::step_move`]), at a walk over the floor and a walk's climb
/// down. The whole way went at the pace of its steep end before, and a rowing boat by a quay was never got into (10 s).
#[test]
fn i11089_the_longest_way_into_every_boat_is_over_well_inside_its_time() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/vehicles");
    let (mut tried, mut longest) = (0, 0);
    for f in std::fs::read_dir(dir).expect("the library's vehicles") {
        let f = f.expect("a file").path();
        let e = parse(&std::fs::read_to_string(&f).expect("read")).expect("an entry");
        let ground = e.get("vehicle").and_then(|v| v.get("ground"));
        if ground.and_then(Json::str) != Some("deep_water") {
            continue;
        }
        for (name, slot) in e.get("slots").and_then(Json::obj).expect("its places") {
            let Some([_, Json::Int(up), _]) = slot.get("at_mm").and_then(Json::arr) else {
                continue;
            };
            if slot.get("admits").and_then(Json::str) != Some("body") {
                continue;
            }
            let what = format!("{} {name}", f.display());
            let (base, height) = (-1_200_000, i64::try_from(*up).expect("small") * 1000);
            let far = BOARD_MOST_MM * 1000;
            let place = Place {
                height,
                stand: [0, far],
                ..chair()
            };
            let mut w = world_with(place, Vec3::new(0, base + height, 0), 200, far);
            let hull = [
                [-250_000, -250_000],
                [250_000, -250_000],
                [250_000, 250_000],
                [-250_000, 250_000],
            ];
            w.slots.footprint(w.chair, vec![hull]);
            let n = get_in(&mut w, Stance::Sit);
            let ends = w.moves.record(n).expect("in progress").ends.clone();
            let (contact, end) = (ends[0], *ends.last().expect("its end"));
            let sits = feet((base, height));
            let mut path = vec![w.c.body(w.bodies[0]).expect("a body").pose.position];
            path.extend(feet_until(&mut w, &mut 0, contact, sits));
            within_a_walk(&what, &path);
            let long = |p: &[Vec3]| i128::from(p[1].z - p[0].z).abs();
            assert!(
                path.windows(2).any(|p| long(p) > 60_000),
                "{what}: at a walk"
            );
            assert_eq!(path.last().expect("a tick").y, sits, "{what}: in it");
            (tried, longest) = (tried + 1, longest.max(end));
        }
    }
    println!("{tried} places in boats, the longest way {longest} µs");
    assert!(tried >= 10, "{tried} places in boats");
    let most = skills::form_runner::Limits::default().step_move * 3 / 4;
    assert!(longest <= most, "{longest} µs of {most}");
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
        assert!(on.abs() > feet(at).abs() / 4, "{what}: {on} µm on the way");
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
