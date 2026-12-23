//! A whole body's room on a crossing between two small surfaces (#8412): a thing with a lower floor and an upper one
//! 400 mm higher, 2 m apart, joined by a flight. With nothing in the way the flight is crossed, read either way, and
//! a body walks up it and back. A soffit over its middle, a post beside its middle and a table across its middle
//! each leave both ends standing clear; the flight is refused `link-no-room`, and so is its return, which is the
//! same link. Where a second flight joins the two floors no route takes the refused one. Where there is no other it is
//! the upper floor's last way, and is walked, so nobody is cut off up there (#9126, `last_way.rs`).
//!
//! Before #8412 a crossing was judged by its two ends alone, so every refusal here was a flight offered and walked
//! through the thing in its way. While worlds are still read that way (`links::WHOLE_BODY` is off), this file asks
//! for the room check by name: the building read strictly, and a town whose every reading is with room
//! (`Town::new_reading`). Read by ends, the three tests of a refused flight fail, as they did before the change.

mod common;

use common::{arrived, id, stand, walk};
use import_eden::{F_LEVEL, F_SOLIDS, FLOOR};
use replica::effects::{
    Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest,
};
use replica::encode::{Value, encode};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::world_model::{Audience, plain};
use sim::ground::HUMAN_RADIUS;
use sim::ground::exits::piece_of;
use sim::host::Runner;
use sim::links::{Building, Kind};
use sim::walk::node_of;

/// The pair of floors and their flight, with `solids` rows (`[x, z, half x, half z, yaw, y0, y1]`, mm).
fn pair(solids: &str) -> String {
    facts(solids, false)
}

/// [`pair`], and with `second` its floors 3 m wider on one side and a second flight there, 3 m beside the first.
fn facts(solids: &str, second: bool) -> String {
    let (wide, more) = if second {
        (
            4500,
            r#", {"id": "second", "kind": "stairs", "from": 0, "to": 1, "path": [[0, 3000], [2000, 3000]], "width": 1100, "y0": 1000, "y1": 1400}"#,
        )
    } else {
        (1500, "")
    };
    format!(
        r#"{{
  "format": "souls/import-eden/1",
  "kinds": [{{"ref": "core-pair@1", "hash": "aa", "name": "core:pair", "form": "point"}}],
  "things": [
    {{"id": "e_pair", "def": "core-pair@1", "ref": "core-pair@1", "parent": null, "pose": [20000, 0, 0, 0],
     "world": [20000, 0, 0, 0], "scale_ppm": 1000000, "name": "test-pair",
     "floors": [{{"level": 0, "y": 1000, "polygon": [[-3000, -1500], [0, -1500], [0, {wide}], [-3000, {wide}]]}},
                {{"level": 1, "y": 1400, "polygon": [[2000, -1500], [5000, -1500], [5000, {wide}], [2000, {wide}]]}}],
     "stairs": [{{"id": "flight", "kind": "stairs", "from": 0, "to": 1, "path": [[0, 0], [2000, 0]], "width": 1100, "y0": 1000, "y1": 1400}}{more}],
     "solids": [{solids}]}}
  ],
  "doors": [],
  "places": [],
  "ground": {{"tileM": 2, "tiles": [{{"tx": 0, "tz": 0, "heights": "AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA", "classes": "AAECAw=="}}]}},
  "bake": {{"things": 1, "doors": 0, "rooms": 0, "floors": 2, "floor surfaces": 2, "solids": 0, "slots": 0, "windows": 0, "doorways": 0, "stairs:stairs": 1}},
  "byRef": {{"core-pair@1": 1}}
}}"#
    )
}

/// The flight's `blocked` and line length, read with the room check, strictly.
fn flight(solids: &str) -> (Option<&'static str>, usize) {
    let im = import_eden::load(&pair(solids)).expect("loads");
    let thing = im.nodes["e_pair"];
    let b = Building::read_strictly(&im.tree, thing, None, HUMAN_RADIUS).expect("reads");
    let l = b
        .links
        .iter()
        .find(|l| l.kind == Kind::Stairs)
        .expect("the flight")
        .clone();
    if l.blocked.is_none() {
        assert!(
            l.ends.iter().all(Option::is_some),
            "a flight that is crossed has both its ends"
        );
        // Level along each floor's edge band, rising 400 mm over the 2 m between the floors.
        let at = |k: usize| [l.line[k].x / 1000, l.line[k].y / 1000, l.line[k].z / 1000];
        assert_eq!(
            (l.line.len(), at(1), at(2)),
            (4, [0, 1000, 0], [2000, 1400, 0]),
            "the flight's line: {:?}",
            l.line
        );
    }
    (l.blocked, l.line.len())
}

/// What stands clear of the flight: nothing; then each refused case moved just out of the body's way.
const CLEAR: [&str; 6] = [
    "",
    // The soffit where the head only reaches it as the body leaves it (3108 mm).
    "[1000, 0, 200, 600, 0, 3108, 3200]",
    // The post's face 342 mm from the line.
    "[1000, 392, 50, 50, 0, 1000, 3500]",
    // A kerb across the line whose top is 220 mm over the feet where the body first reaches it (1348 mm).
    "[1000, 0, 20, 600, 0, 1000, 1348]",
    // A kerb the body walks out over the top of is stepped onto, as a flight's own body is climbed: where the
    // centre leaves it the feet are 204 mm up, a step below its top, 424 mm over the lower floor.
    "[1000, 0, 20, 600, 0, 1000, 1424]",
    "[1000, 0, 200, 600, 0, 3108, 3200], [1000, 392, 50, 50, 0, 1000, 3500], \
     [1000, -392, 50, 50, 0, 1000, 3500], [1000, 0, 20, 600, 0, 1000, 1348]",
];

/// What leaves a whole body no room on the flight, though both its ends stand clear.
const NO_ROOM: [(&str, &str); 5] = [
    // 1900 mm over the lower floor, over the flight's middle: the head, 2000 up there, meets it.
    ("a low soffit", "[1000, 0, 200, 600, 0, 2900, 3000]"),
    // The same 8 mm under where the head clears it.
    (
        "a soffit just too low",
        "[1000, 0, 200, 600, 0, 3100, 3200]",
    ),
    // Its near face 338 mm from the line: inside a standard body's 340.
    ("a post beside it", "[1000, 388, 50, 50, 0, 1000, 3500]"),
    // 750 mm high across the line.
    ("a table across it", "[1000, 0, 100, 600, 0, 1000, 1950]"),
    // A kerb 4 mm higher: its top stands more than a step over the feet all the way over it. The feet come within
    // a step of it 20 mm further on, inside the body's reach, but the line climbs 8 mm over the kerb and leaves
    // 224 undone (#8893; until then a kerb up to 490 mm over the lower floor was walked through).
    ("a kerb too high", "[1000, 0, 20, 600, 0, 1000, 1428]"),
];

#[test]
fn an_open_flight_between_two_small_surfaces_is_crossed_either_way() {
    for solids in CLEAR {
        assert_eq!(flight(solids), (None, 4), "crossed, on its whole line");
    }
}

#[test]
fn a_soffit_a_post_and_a_table_over_the_middle_refuse_the_flight_though_its_ends_are_clear() {
    for (what, solids) in NO_ROOM {
        assert_eq!(
            flight(solids),
            (Some("link-no-room"), 0),
            "{what}: no room for a whole body"
        );
    }
}

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs

/// The pair as a town: the town, its lower and upper floors.
fn town(solids: &str) -> (sim::walk::town::Town, Id, Id) {
    let (t, _, lower, upper) = town_and_thing(solids, false);
    (t, lower, upper)
}

/// The pair as a town: the town, the pair, its lower and upper floors.
fn town_and_thing(solids: &str, second: bool) -> (sim::walk::town::Town, Id, Id, Id) {
    let im = import_eden::load(&facts(solids, second)).expect("loads");
    let thing = im.nodes["e_pair"];
    let t = &im.tree;
    let mut floors: Vec<(u64, Id)> = t
        .children(t.handle(thing).unwrap())
        .unwrap()
        .iter()
        .filter_map(|&c| {
            let n = t.node(c).unwrap();
            match n.fields().get(&F_LEVEL) {
                Some(Value::Uint(l)) if plain(n.kind().as_str()) == FLOOR => Some((*l, n.id())),
                _ => None,
            }
        })
        .collect();
    floors.sort();
    let (lower, upper) = (floors[0].1, floors[1].1);
    let (t, _) = common::town_reading(im, b"souls/crossing-room/1", true);
    (t, thing, lower, upper)
}

/// A point of each floor to stand on, away from the flight (the thing's frame, µm).
const BELOW: Vec3 = Vec3 {
    x: -1_500_000,
    y: 1_000_000,
    z: 0,
};
const ABOVE: Vec3 = Vec3 {
    x: 3_500_000,
    y: 1_400_000,
    z: 0,
};

/// Walks `who` to `goal` on `node` until its walk ends: Ok when it arrived.
fn go(
    r: &mut Runner,
    t: &mut sim::walk::town::Town,
    who: Id,
    node: Id,
    goal: Vec3,
) -> Result<(), String> {
    let body = *r.controller.body(who).expect("the body");
    walk(r, t, body, SPEED, node, goal).map_err(|e| format!("{}: {}", e.name, e.detail))?;
    for _ in 0..4_000 {
        if r.runs.is_empty() {
            break;
        }
        r.tick(t).map_err(|e| format!("{}: {}", e.name, e.detail))?;
    }
    arrived(r, who)
        .map(|_| ())
        .ok_or_else(|| "the walk did not arrive".to_string())
}

#[test]
fn a_body_walks_an_open_flight_up_and_back() {
    for solids in CLEAR {
        let (mut t, lower, upper) = town(solids);
        let mut r = Runner::new(TICK);
        let who = id(11);
        let on = stand(&t, who, lower, BELOW);
        r.add_body(common::humanoid(), on).expect("the body joins");
        go(&mut r, &mut t, who, upper, ABOVE).expect("up the open flight");
        assert_eq!(node_of(r.controller.body(who).unwrap()), upper);
        go(&mut r, &mut t, who, lower, BELOW).expect("and back down it");
        assert_eq!(node_of(r.controller.body(who).unwrap()), lower);
    }
}

/// Walks `who` to `goal` on `node`; whether it was ever over the first flight, between the two floors.
fn over_the_first(
    r: &mut Runner,
    t: &mut sim::walk::town::Town,
    who: Id,
    node: Id,
    goal: Vec3,
) -> bool {
    let body = *r.controller.body(who).expect("the body");
    walk(r, t, body, SPEED, node, goal).unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
    let mut over = false;
    for _ in 0..4_000 {
        if r.runs.is_empty() {
            break;
        }
        r.tick(t)
            .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
        let p = r.controller.body(who).unwrap().pose.position;
        over |= (200_000..1_800_000).contains(&p.x) && p.z.abs() < 1_500_000;
    }
    assert!(arrived(r, who).is_some(), "the walk arrives");
    over
}

#[test]
fn a_body_goes_round_by_the_second_flight_and_never_over_the_one_with_no_room() {
    for (what, solids) in std::iter::once(("nothing", "")).chain(NO_ROOM) {
        let (mut t, _, lower, upper) = town_and_thing(solids, true);
        let mut r = Runner::new(TICK);
        let who = id(12);
        let on = stand(&t, who, lower, BELOW);
        r.add_body(common::humanoid(), on).expect("the body joins");
        // The control: with nothing in the way the first flight, the nearer, is the one walked.
        let open = solids.is_empty();
        for (floor, goal) in [(upper, ABOVE), (lower, BELOW)] {
            let over = over_the_first(&mut r, &mut t, who, floor, goal);
            assert_eq!(over, open, "{what}: over the first flight");
            assert_eq!(node_of(r.controller.body(who).unwrap()), floor);
        }
    }
}

#[test]
fn a_body_is_not_cut_off_by_a_flight_with_no_room_that_is_the_only_one() {
    for (what, solids) in NO_ROOM {
        for (from, at, to, goal) in [(0, BELOW, 1, ABOVE), (1, ABOVE, 0, BELOW)] {
            let (mut t, lower, upper) = town(solids);
            let floors = [lower, upper];
            let mut r = Runner::new(TICK);
            let who = id(12);
            let on = stand(&t, who, floors[from], at);
            r.add_body(common::humanoid(), on).expect("the body joins");
            go(&mut r, &mut t, who, floors[to], goal)
                .unwrap_or_else(|e| panic!("{what}: from floor {from} to floor {to}: {e}"));
            assert_eq!(node_of(r.controller.body(who).unwrap()), floors[to]);
        }
    }
}

/// A god's edit as it commits: one effect setting `node`'s solids to the one box `row`.
fn set_solids(
    t: &sim::walk::town::Town,
    node: Id,
    row: [u64; 9],
    at: replica::time::Micros,
) -> Part {
    let e = Effect {
        envelope: Envelope {
            sequence: t.doors.next,
            at,
            cause: Cause::Intent(id(9_000)),
            actor: Actor::Creator(id(9_001)),
            audience: Audience::Everyone,
            node,
        },
        body: EffectBody::Changes(vec![ChangeRec {
            change: Change::Set {
                node,
                field: F_SOLIDS,
                to: Value::Array(vec![Value::Array(
                    row.iter().map(|&v| Value::Uint(v)).collect(),
                )]),
                by: None,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let bytes = encode(&Value::Map(std::collections::BTreeMap::from([
        (1, Value::Bytes(t.doors.header.hash().to_bytes())),
        (2, Value::Array(vec![e.to_value()])),
    ])))
    .unwrap();
    Part::read(&bytes).unwrap()
}

/// A god sets a table across the first flight's middle while the world runs.
fn set_a_table(t: &mut sim::walk::town::Town, thing: Id, now: replica::time::Micros) {
    let part = set_solids(t, thing, [1000, 0, 100, 600, 0, 1000, 1950, 5, 0], now);
    let (base, header, versions, basis) = (
        t.tree.frozen(),
        t.doors.header.clone(),
        t.versions.clone(),
        t.basis(),
    );
    let ground = t.ground;
    let rebuilt = sim::walk::town::Town::rebuild(base, &header, ground, &versions, &basis, &part)
        .expect("the rebuild");
    t.install(rebuilt, &part)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
}

#[test]
fn a_table_set_across_the_flight_after_the_walk_was_planned_stops_it_before_the_flight() {
    // The body sets out for the upper floor over the open flight, two and a half metres from its foot. Two ticks
    // on a table is set across the flight's middle. The walk is not carried through it: the body never leaves the
    // lower floor, stands on it where a body may stand, and walks about it afterwards. Sent up again, it goes round by
    // the second flight.
    let (mut t, thing, lower, upper) = town_and_thing("", true);
    let mut r = Runner::new(TICK);
    let who = id(13);
    let start = Vec3::new(-2_500_000, 1_000_000, 0);
    let on = stand(&t, who, lower, start);
    walk(&mut r, &mut t, on, SPEED, upper, ABOVE).expect("planned over the open flight");
    for _ in 0..2 {
        r.tick(&mut t).expect("the first steps");
    }
    set_a_table(&mut t, thing, r.now);
    let mut ended = None;
    for _ in 0..4_000 {
        if r.runs.is_empty() {
            break;
        }
        if let Err(e) = r.tick(&mut t) {
            ended = Some(format!("{}: {}", e.name, e.detail));
            break;
        }
        let b = r.controller.body(who).unwrap();
        assert_eq!(node_of(b), lower, "never on the flight or beyond it");
        assert!(
            piece_of(t.surfaces[&lower].pieces(), b.pose.position).is_some(),
            "every tick on the lower floor's own ground: {:?}",
            b.pose.position
        );
    }
    let b = *r.controller.body(who).unwrap();
    assert!(
        arrived(&r, who).is_none() && node_of(&b) == lower,
        "the walk did not reach the upper floor (ended {ended:?}, at {:?})",
        b.pose.position
    );
    assert!(piece_of(t.surfaces[&lower].pieces(), b.pose.position).is_some());
    go(&mut r, &mut t, who, lower, BELOW).expect("its own floor is still its to walk");
    assert!(
        !over_the_first(&mut r, &mut t, who, upper, ABOVE),
        "sent up again, round by the second flight"
    );
}

/// With no second flight the one with the table on it is the upper floor's last way: it stays offered, and a body sent up
/// goes over it.
#[test]
fn a_table_set_across_the_only_flight_cuts_nobody_off() {
    let (mut t, thing, lower, upper) = town_and_thing("", false);
    let mut r = Runner::new(TICK);
    let who = id(13);
    let on = stand(&t, who, lower, BELOW);
    r.add_body(common::humanoid(), on).expect("the body joins");
    set_a_table(&mut t, thing, r.now);
    for (floor, goal) in [(upper, ABOVE), (lower, BELOW)] {
        assert!(over_the_first(&mut r, &mut t, who, floor, goal));
        assert_eq!(node_of(r.controller.body(who).unwrap()), floor);
    }
}
