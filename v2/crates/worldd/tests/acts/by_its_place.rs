//! #12142: "Go to the cable car": whoever goes to a large thing with places ends by the place nearest to them, not at the edge of
//! its box, which for a cable car lies over a hundred metres from where one gets on. A small thing, and one without places,
//! is walked to as before.
//! `cargo test -p worldd --test acts by_its_place -- --nocapture`.
use super::cabin_comes::{WHEEL, places, ride, ride_at, ropeway, seats};
use super::listed::{arrive, ended, run_to};
use super::*;

/// The library's entry in `file`.
fn shipped(file: &str) -> Json {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/");
    parse(&std::fs::read_to_string(format!("{dir}{file}")).unwrap()).unwrap()
}

/// A Soul's own `go_to` and `lean_on`, as Eden's humanoid has them.
fn walker() -> Json {
    parse(&format!(
        r#"{{ "format": "souls-entry/1", "kind": "{WALKER}", "owner": "thing",
      "state": {{ "posture": {{ "n": 28, "type": "enum", "values": ["stand", "lean"], "default": "stand",
        "audience": {{ "rule": "everyone" }} }} }},
      "forms": {{ "go_to": {{ "who": "anyone",
      "starts": "act", "takes": {{ "place": {{ "type": "thing" }} }}, "needs": [],
      "steps": [{{ "step": "walk_to", "point": {{ "arg": "place" }} }}],
      "effects": [{{ "change": "set", "field": "posture", "to": "stand", "event": "arrived" }}] }},
      "lean_on": {{ "who": "anyone",
      "starts": "act", "takes": {{ "place": {{ "type": "thing" }} }}, "needs": [],
      "steps": [{{ "step": "walk_to", "point": {{ "arg": "place" }} }}],
      "effects": [{{ "change": "set", "field": "posture", "to": "lean", "event": "leaned" }}] }} }} }}"#
    ))
    .unwrap()
}

/// Where a Soul `from` the middle of a thing of `entry` (mm) ends when it goes to it, mm from that middle; the thing with
/// its places, or as one without.
fn goes(entry: &Json, from: [i64; 2], with: bool) -> [i64; 2] {
    acts(entry, from, with, "test:go_to", &[])
}

/// [`goes`] by the act `form`, with walls about the thing ([`super::blocked_by_whom::town_walled`]).
fn acts(entry: &Json, from: [i64; 2], with: bool, form: &str, walls: &[[i64; 4]]) -> [i64; 2] {
    let (g, at, soul) = (ground(), ride_at(), id(300));
    let stands = Vec3::new(at.x + from[0] * 1000, 0, at.z + from[1] * 1000);
    let built = || {
        world_of(
            zone_place(),
            vec![
                create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
                borrowing(create(ride(), "test:borrower", g, at), WHEEL, &[]),
                create(soul, WALKER, g, stands),
            ],
        )
    };
    let (its, walls) = (entry.clone(), walls.to_vec());
    let make = move || {
        let (town, ground) = super::blocked_by_whom::town_walled(at, &walls);
        let mut b = super::blocked_by_whom::standing((town, ground), &[(soul, stands)], &[])?;
        if with && its.get("ride").is_some() {
            for (p, r) in seats(&its, ground) {
                b.add_place(p)?;
                b.slots.trip_ends(ride(), r.ends.clone());
                b.slots.run(ride(), r.slot, &r.course, r.stops)?;
            }
        } else if with {
            for (_, p) in places(&its, ground) {
                b.add_place(p)?;
            }
        }
        Ok(b)
    };
    let kinds = Json::Obj(vec![
        (WHEEL.into(), entry.clone()),
        (WALKER.into(), walker()),
    ]);
    let run = lockstep_kinds(built(), make, Mem::with(Vec::new()), kinds);
    let arg = Value::Array(vec![Value::Bytes(b"place".to_vec()), ride().to_value()]);
    let args = BTreeMap::from([(1, Value::Array(vec![arg]))]);
    let rx = arrive(&run, 1, intent_bytes(soul, 1, form, Some(soul), args));
    run_to(&run, 80 * 20);
    let (_, how, words) = ended(&rx);
    let r = run.replay_on(built());
    let t = r.tree();
    let p = t.node(t.handle(soul).unwrap()).unwrap().place().unwrap();
    run.stop();
    let to = [p.position.x - at.x, p.position.z - at.z].map(|v| v / 1000);
    println!("by its place: {form} from {from:?}, places {with}: {how:?} {words}, ends at {to:?}");
    assert!(how.is_ok(), "{how:?} {words}");
    assert_ne!(to, from, "it walked (a Soul off the ground has no body)");
    to
}

/// How far `a` is from `b`, mm.
fn off(a: [i64; 2], b: [i64; 2]) -> i64 {
    ((a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2)).isqrt()
}

/// Within this of where one gets on is by it, mm.
const BY: i64 = 1_500;

#[test]
fn i12142_one_who_goes_to_a_large_thing_ends_by_the_nearest_of_its_places() {
    // A ride of two stops, 1.8 m and -28.2 m along: from below, and from the top.
    let rope = ropeway();
    let (low, high) = ([0, 1_800], [0, -28_200]);
    assert!(off(goes(&rope, [2_000, 35_000], true), low) < BY);
    assert!(
        off(goes(&rope, [2_000, 35_000], false), low) > 20_000,
        "else at the edge of its box"
    );
    assert!(off(goes(&rope, [9_000, -26_000], true), high) < BY);
    // The big wheel from its side, outside its box and 22 m from its platform.
    let wheel = shipped("rides/big_wheel.json");
    let end = goes(&wheel, [20_000, 0], true);
    assert!(off(end, [-2_000, 2_400]) < BY, "{end:?}");
    assert!(off(goes(&wheel, [20_000, 0], false), [-2_000, 2_400]) > 10_000);
    // A long boat from its bow: aboard is by the towpath at its stern.
    let boat = shipped("vehicles/narrowboat.json");
    let end = goes(&boat, [-3_000, 12_000], true);
    assert!(off(end, [-1_900, -5_800]) < BY, "{end:?}");
}

#[test]
fn i12142_one_who_goes_to_a_small_thing_or_one_without_places_ends_as_before() {
    let chair = shipped("seating/chair.json");
    for from in [[0, 6_000], [6_000, 0], [0, -6_000], [-6_000, 1_000]] {
        assert_eq!(goes(&chair, from, true), goes(&chair, from, false));
    }
    let house = shipped("places/cottage.json");
    let end = goes(&house, [0, 12_000], true);
    assert!((3_000..=4_500).contains(&end[1]), "by its wall: {end:?}");
}

/// With a wall all round the nearest station, no way leads there: the walk ends by the other one. With both walled in, by the
/// outline of the whole, as for a thing without places.
#[test]
fn i12142_with_no_way_to_the_nearest_place_one_goes_to_the_next() {
    let rope = ropeway();
    let round = |z: i64| {
        [
            [0, z - 4_000, 4_100, 100],
            [0, z + 4_000, 4_100, 100],
            [-4_000, z, 100, 4_100],
            [4_000, z, 100, 4_100],
        ]
    };
    let (low, high) = (round(1_800), round(-28_200));
    let from = [9_000, -26_000];
    let end = acts(&rope, from, true, "test:go_to", &high);
    assert!(off(end, [0, 1_800]) < BY, "{end:?}");
    let both = [low, high].concat();
    let end = acts(&rope, from, true, "test:go_to", &both);
    assert_eq!(end, acts(&rope, from, false, "test:go_to", &both));
}

/// Who leans on a large thing leans on its side, not in the air by its place.
#[test]
fn i12142_one_who_leans_on_a_large_thing_does_it_at_its_side() {
    let boat = shipped("vehicles/narrowboat.json");
    let lean = |with| acts(&boat, [-3_000, 12_000], with, "test:lean_on", &[]);
    let end = lean(true);
    assert_eq!(end, lean(false));
    assert!(off(end, [-1_900, -5_800]) > 5_000, "{end:?}");
}
