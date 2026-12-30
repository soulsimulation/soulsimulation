//! #8853, rule 1: a body that gets up from a place ends, where it can, clear of the place it leaves: a walk's room
//! from the place's stand point and off the line from it to the place, by a step that passes no body and no other
//! thing. So the next body can stand at the stand point and take the place at once, with nobody asked to move.
//! Before: the body rose onto the stand point and stood there, and the next sit was refused `place-way-taken` for
//! as long as it stood.
//!
//! The real Town, planner and controller on N2's test world, with the dining table and its six chairs of
//! `fixtures/queue-chairs.json` (their own boxes given to the places as the served world gives them), and bare
//! places on open floor. `cargo test -p worldd --test rise_clear -- --nocapture` prints each path.
use std::collections::BTreeMap;

use import_eden::json::{self, Json};
use replica::bodies::{Class, Family, Resource};
use replica::effects::{Actor, Header, schema_hash};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::moves::Place;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use sim::controller::{LANDING_ROOM, Stance};
use sim::links::Doors;
use sim::slots::PlaceAt;
use sim::walk::town::Town;
use worldd::bodies::{Ask, Asked, Bodies, Placed};

const TICK: i64 = 50_000;
/// A walk's room between two standard bodies (`Size::room_mm`), µm.
const ROOM: i64 = 560_000;
/// How near its end a walk to a point ends, µm.
const NEAR: i64 = 60_000;

type P = (i64, i64);

fn id(n: u64) -> Id {
    Id::new(Scope([0x53; 16]), n).unwrap()
}

/// The body that gets up, the one that comes next, and one that stands by.
fn leaver() -> Id {
    id(1)
}
fn next() -> Id {
    id(2)
}
fn third() -> Id {
    id(3)
}

fn family() -> Family {
    Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: ["souls:leg-left", "souls:leg-right"]
            .into_iter()
            .map(|s| Resource {
                name: Name::new(s).unwrap(),
                class: Class::Locomotion,
                slot: None,
            })
            .collect(),
    }
}

/// N2's test world with the dining table and its chairs: the town, its ground, and the front row's three chairs,
/// west to east (1.1 m apart, facing the table).
fn town() -> (Town, Id, [Id; 3]) {
    let generated = testworld::generate(1, 0).unwrap();
    let mut facts = json::parse(&generated.text).unwrap();
    let row = json::parse(include_str!("fixtures/queue-chairs.json")).unwrap();
    let Json::Obj(fields) = &mut facts else {
        panic!("facts object")
    };
    for key in ["kinds", "things"] {
        let Json::Arr(values) = &mut fields.iter_mut().find(|(k, _)| k == key).unwrap().1 else {
            panic!("facts array")
        };
        values.extend_from_slice(row.get(key).unwrap().arr());
    }
    let mut text = String::new();
    testworld::write(&facts, &mut text);
    let im = import_eden::load(&text).unwrap();
    let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
    let chairs = ["e_3403bec8", "e_f6f21a8c", "e_647232f2"].map(|n| im.nodes[n]);
    let header = Header::read(
        &encode(&Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"souls/rise-clear/1").to_bytes()),
            ),
            (2, Value::Bytes(schema_hash().to_bytes())),
            (3, Value::Bytes(root.scope().0.to_vec())),
            (4, root.to_value()),
            (5, Value::Uint(0)),
            (6, Value::Array(vec![])),
            (7, Value::Array(vec![])),
        ])))
        .unwrap(),
    )
    .unwrap();
    let next = im.tree.to_state().next;
    (
        Town::new(im.tree, ground, Doors::new(header, im.rules, next)).unwrap(),
        ground,
        chairs,
    )
}

/// The front row's chair `k` as a place, by its entry: its seat 470 mm up, its stand point 489 mm in front, toward
/// the table.
fn chair_place(chair: Id, k: usize, ground: Id) -> PlaceAt {
    PlaceAt {
        thing: chair,
        place: Place {
            slot: 1,
            height: 470_000,
            stand: [0, 489_000],
        },
        point: Vec3::new(21_900_000 + 1_100_000 * k as i64, 470_000, 4_620_000),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    }
}

/// A place of a thing with no boxes on open floor, `height` µm up, its stand point 300 mm in front.
fn bare_place(thing: Id, height: i64, ground: Id) -> PlaceAt {
    PlaceAt {
        thing,
        place: Place {
            slot: 1,
            height,
            stand: [0, 300_000],
        },
        point: Vec3::new(-38_000_000, height, 30_000_000),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    }
}

/// A place's point and its stand point, x and z.
fn ends(at: &PlaceAt) -> (P, P) {
    let s = at.stand().unwrap();
    ((at.point.x, at.point.z), (s.x, s.z))
}

/// A world with `places`, the leaver held in the first of them in `stance` (as a restart hands a body back), and
/// `others` standing on the ground where each is given.
fn world(
    town: Town,
    ground: Id,
    places: &[PlaceAt],
    stance: Stance,
    others: &[(Id, Vec3)],
) -> Bodies {
    world_seated(town, ground, places, stance, others, &[])
}

/// [`world`] with each body of `sat` seated in the place of that index, first put on the floor where it is given.
fn world_seated(
    town: Town,
    ground: Id,
    places: &[PlaceAt],
    stance: Stance,
    others: &[(Id, Vec3)],
    sat: &[(Id, usize, Vec3)],
) -> Bodies {
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let stand = |who: Id, p: Vec3| {
        town.surfaces[&ground]
            .place(who, frame, p, Quat::IDENTITY)
            .unwrap()
    };
    // The leaver's first place on the floor, before it is handed into its place: beside the row's open end.
    let first = stand(leaver(), Vec3::new(25_100_000, 0, 8_000_000));
    let more: Vec<_> = others.iter().map(|&(who, p)| stand(who, p)).collect();
    let sitters: Vec<_> = sat.iter().map(|&(who, _, p)| stand(who, p)).collect();
    let owns: Vec<_> = places
        .iter()
        .map(|p| {
            (
                p.thing,
                worldd::places::footprint(&town.tree, p.thing, ground),
            )
        })
        .collect();
    let in_place = |k: usize, stance: Stance| {
        (
            Pose {
                frame: Frame {
                    node: places[k].thing,
                    slot: None,
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            },
            Some(stance),
        )
    };
    let mut placed = Placed::from([(leaver(), in_place(0, stance))]);
    for &(who, k, _) in sat {
        placed.insert(who, in_place(k, Stance::Sit));
    }
    let mut b = Bodies::new(town, TICK).unwrap();
    b.add_body_at(family(), first, &placed).unwrap();
    for m in more {
        b.add_body_at(family(), m, &Placed::new()).unwrap();
    }
    for m in sitters {
        b.add_body_at(family(), m, &placed).unwrap();
    }
    for p in places {
        b.add_place(p.clone()).unwrap();
    }
    for (thing, own) in owns {
        b.slots.footprint(thing, own);
    }
    let refused = b.seat_placed(&placed, &Default::default(), 0);
    assert!(refused.is_empty(), "held in its place: {refused:?}");
    b.begin(0);
    b.step(4 * TICK);
    assert_eq!(b.slots.held_by(leaver()), Some(places[0].thing));
    for &(who, k, _) in sat {
        assert_eq!(b.slots.held_by(who), Some(places[k].thing));
    }
    b
}

fn at(b: &Bodies, who: Id) -> P {
    let p = b.runner.controller.body(who).expect("the body").pose;
    (p.position.x, p.position.z)
}

fn held(b: &Bodies, who: Id) -> bool {
    b.runner
        .controller
        .body(who)
        .expect("the body")
        .pose
        .support
        == Support::Slot
}

fn dist(a: P, b: P) -> i64 {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    (d(a.0, b.0) + d(a.1, b.1)).isqrt() as i64
}

/// The distance, x and z, from `q` to the segment from `a` to `b`.
fn to_line(q: P, a: P, b: P) -> i64 {
    let (ux, uz) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
    let (wx, wz) = (i128::from(q.0 - a.0), i128::from(q.1 - a.1));
    let len2 = ux * ux + uz * uz;
    let t = (wx * ux + wz * uz).clamp(0, len2);
    let (ex, ez) = (wx - ux * t / len2, wz - uz * t / len2);
    (ex * ex + ez * ez).isqrt() as i64
}

/// Asks `ask` of `who` as intent `n`, stepping the world until it is answered (a sit or a rise waits for its reach).
fn ask(b: &mut Bodies, who: Id, n: u64, ask: Ask, now: &mut i64) -> Result<(), String> {
    let asked = Asked {
        body: who,
        actor: Actor::Soul(who),
        ask,
        fallbacks: Vec::new(),
    };
    let mut got = b.start(vec![(id(100 + n), asked)]);
    for _ in 0..100 {
        if !got.is_empty() {
            break;
        }
        *now += TICK;
        b.step(*now);
        got = b.start(Vec::new());
    }
    got.remove(0)
        .1
        .map_err(|r| format!("{}: {}", r.name, r.detail))
}

/// Steps the world until intent `n` ends (at most 60 s): how it ended.
fn until_ended(b: &mut Bodies, n: u64, now: &mut i64) -> Result<(), String> {
    for _ in 0..1200 {
        *now += TICK;
        if let Some((_, r)) = b.step(*now).into_iter().find(|(i, _)| *i == id(100 + n)) {
            return r;
        }
    }
    panic!("intent {n} never ended")
}

/// The leaver gets up and then stands still: where it was each tick from its place to a second after it landed.
fn gets_up(b: &mut Bodies, from: &PlaceAt, now: &mut i64) -> Vec<P> {
    ask(b, leaver(), 1, Ask::Rise, now).expect("the rise starts");
    let mut path = vec![ends(from).0];
    let mut still = 0;
    while still < 20 {
        *now += TICK;
        b.step(*now);
        assert!(*now < 60_000_000, "never on its feet: {path:?}");
        if held(b, leaver()) {
            continue;
        }
        path.push(at(b, leaver()));
        if b.runner.controller.carried(leaver()) {
            still = 0;
        } else {
            still += 1;
        }
    }
    path
}

/// The next body walks to the place's stand point, stands on it, and sits; the leaver is never asked to move.
fn next_sits(b: &mut Bodies, place: &PlaceAt, ground: Id, now: &mut i64) {
    let (_, stand) = ends(place);
    next_sits_from(b, place, ground, now, stand, NEAR);
}

/// [`next_sits`] where the walk to the stand point ends at `end` with nobody near (a stand point off the floor), and
/// the next one stands within `near` µm of that.
fn next_sits_from(b: &mut Bodies, place: &PlaceAt, ground: Id, now: &mut i64, end: P, near: i64) {
    let (_, stand) = ends(place);
    let rested = at(b, leaver());
    let walk = Ask::Walk {
        node: ground,
        point: Some(Vec3::new(stand.0, 0, stand.1)),
        gait: None,
    };
    ask(b, next(), 2, walk, now).expect("the walk to the stand point starts");
    assert_eq!(until_ended(b, 2, now), Ok(()), "walked to the stand point");
    let stood = at(b, next());
    println!(
        "the next one stands at {stood:?}, {} µm from the stand point {stand:?}, {} µm from where that walk ends \
         with nobody near, {end:?}",
        dist(stood, stand),
        dist(stood, end)
    );
    assert!(
        dist(stood, end) <= near,
        "the next one stood on the stand point before its sit: {stood:?}"
    );
    let sit = Ask::Sit { thing: place.thing };
    assert_eq!(ask(b, next(), 3, sit, now), Ok(()), "the sit is accepted");
    assert_eq!(until_ended(b, 3, now), Ok(()), "seated");
    assert_eq!(b.slots.holder(place.thing), Some(next()));
    assert!(held(b, next()), "in the place");
    assert_eq!(at(b, leaver()), rested, "the one who left never moved");
}

/// What every rise clear of its place shows: it landed a walk's room from the stand point, off the line from it to
/// the place, and by a straight step.
fn landed_clear(path: &[P], place: &PlaceAt) -> P {
    let (seat, stand) = ends(place);
    let to = *path.last().unwrap();
    println!(
        "landed at {to:?}: {} µm from the stand point, {} µm off its line to the place; path {path:?}",
        dist(to, stand),
        to_line(to, stand, seat)
    );
    assert!(
        dist(to, stand) >= ROOM - 1_000,
        "a walk's room from the stand point: {} µm",
        dist(to, stand)
    );
    assert!(
        to_line(to, stand, seat) >= LANDING_ROOM,
        "off the line from the stand point to the place"
    );
    for p in path {
        assert!(to_line(*p, seat, to) <= 1_000, "{p:?} off the step's line");
    }
    to
}

/// A table with seats, one freed, on the dining row's real entries (each chair's stand point lies 10 mm inside the
/// chair's own cut, the table's cut 206 mm past it): the leaver ends clear of its seat and of the way into the free
/// seat beside it, its step never over the table's top; the next one stands by the stand point and sits, nobody
/// asked to move. The step lines the rise tried are printed: the rule's cost here.
#[test]
fn a_body_risen_from_a_seat_at_a_table_leaves_it_free_for_the_next() {
    let (town, ground, chairs) = town();
    let places: Vec<_> = (0..3).map(|k| chair_place(chairs[k], k, ground)).collect();
    let others = [(next(), Vec3::new(18_500_000, 0, 7_000_000))];
    let mut b = world(town, ground, &places, Stance::Sit, &others);
    let mut now = 4 * TICK;
    let path = gets_up(&mut b, &places[0], &mut now);
    let lines = b.slots.rise_lines();
    println!("the table's west seat: {lines} step lines tried");
    let to = landed_clear(&path, &places[0]);
    assert!((1..=8).contains(&lines), "{lines} step lines tried");
    let (beside, beside_stand) = ends(&places[1]);
    assert!(
        to_line(to, beside_stand, beside) >= LANDING_ROOM,
        "not in the way into the free seat beside it"
    );
    for p in &path {
        // The table's top: 2.45 m by 0.67 m about (23.0, 6.0) m.
        let over =
            (21_775_000..=24_225_000).contains(&p.0) && (5_665_000..=6_335_000).contains(&p.1);
        assert!(!over, "{p:?} over the table's top");
    }
    // The chair's stand point is off the floor (10 mm inside the chair's cut): where a walk to it ends with nobody
    // near is measured in a world with the leaver seated two chairs away, and the next one stands there.
    let alone = {
        let (town, ground, chairs) = self::town();
        let far: Vec<_> = [2, 0]
            .into_iter()
            .map(|k| chair_place(chairs[k], k, ground))
            .collect();
        let mut b = world(town, ground, &far, Stance::Sit, &others);
        let mut now = 4 * TICK;
        let (_, stand) = ends(&far[1]);
        let walk = Ask::Walk {
            node: ground,
            point: Some(Vec3::new(stand.0, 0, stand.1)),
            gait: None,
        };
        ask(&mut b, next(), 2, walk, &mut now).expect("the walk starts");
        assert_eq!(until_ended(&mut b, 2, &mut now), Ok(()), "walked there");
        at(&b, next())
    };
    println!("a walk to that stand point with nobody near ends at {alone:?}");
    // Measured: with nobody near that walk ends 110 mm from the stand point, and with the leaver standing a walk's
    // room east of it, 89 mm farther west (200 mm from the stand point). So here the next one is held to standing
    // nearer the place than the leaver and no more than 100 mm from where it stands alone, and its sit
    // is accepted from there.
    let (seat, _) = ends(&places[0]);
    next_sits_from(&mut b, &places[0], ground, &mut now, alone, 100_000);
    assert!(dist(alone, seat) < dist(to, seat));
}

/// A seat that is not at a table, on open floor: the leaver ends a walk's room past the stand point along the seat's
/// exit, and the next one sits at once.
#[test]
fn a_body_risen_from_a_seat_on_open_floor_leaves_it_free_for_the_next() {
    let (town, ground, _) = town();
    let place = bare_place(id(10), 450_000, ground);
    let others = [(next(), Vec3::new(-40_000_000, 0, 30_000_000))];
    let mut b = world(
        town,
        ground,
        std::slice::from_ref(&place),
        Stance::Sit,
        &others,
    );
    let mut now = 4 * TICK;
    let path = gets_up(&mut b, &place, &mut now);
    let to = landed_clear(&path, &place);
    let (_, stand) = ends(&place);
    assert_eq!(
        to,
        (stand.0, stand.1 + ROOM),
        "past the stand point on the exit"
    );
    next_sits(&mut b, &place, ground, &mut now);
}

/// A place to stand (100 mm up, as a lectern's): the body that stood there steps off to a walk's room past the stand
/// point, and the next one walks onto the stand point.
#[test]
fn a_body_stepping_off_a_place_to_stand_ends_clear_of_it() {
    let (town, ground, _) = town();
    let place = bare_place(id(11), 100_000, ground);
    let others = [(next(), Vec3::new(-40_000_000, 0, 30_000_000))];
    let mut b = world(
        town,
        ground,
        std::slice::from_ref(&place),
        Stance::Stand,
        &others,
    );
    let mut now = 4 * TICK;
    let path = gets_up(&mut b, &place, &mut now);
    let to = landed_clear(&path, &place);
    let (_, stand) = ends(&place);
    assert_eq!(
        to,
        (stand.0, stand.1 + ROOM),
        "past the stand point on the exit"
    );
    let walk = Ask::Walk {
        node: ground,
        point: Some(Vec3::new(stand.0, 0, stand.1)),
        gait: None,
    };
    ask(&mut b, next(), 2, walk, &mut now).expect("the walk to the stand point starts");
    assert_eq!(until_ended(&mut b, 2, &mut now), Ok(()), "walked there");
    assert!(dist(at(&b, next()), stand) <= NEAR, "on the stand point");
    assert_eq!(at(&b, leaver()), to, "the one who left never moved");
}

/// The control: with a body standing on the stand point the leaver is not moved through it. Its rise is the one
/// before this rule, to the same point (pinned from main), by a straight line that keeps its distance.
#[test]
fn with_a_body_on_the_stand_point_the_rise_is_as_before() {
    let (town, ground, _) = town();
    let place = bare_place(id(10), 450_000, ground);
    let (seat, stand) = ends(&place);
    let others = [(third(), Vec3::new(stand.0, 0, stand.1))];
    let mut b = world(
        town,
        ground,
        std::slice::from_ref(&place),
        Stance::Sit,
        &others,
    );
    let mut now = 4 * TICK;
    let by = at(&b, third());
    let path = gets_up(&mut b, &place, &mut now);
    let to = *path.last().unwrap();
    println!(
        "a body on the stand point at {by:?}: landed at {to:?}, {} µm from it; path {path:?}",
        dist(to, by)
    );
    assert_eq!(
        at(&b, third()),
        by,
        "the body on the stand point never moved"
    );
    for p in &path[1..] {
        assert!(
            dist(*p, by) >= dist(seat, by),
            "{p:?} nearer the body than the seat is"
        );
    }
    assert_eq!(to, AS_BEFORE, "the rise of before this rule");
}

/// Where main's rise lands with a body on the stand point (`with_a_body_on_the_stand_point_the_rise_is_as_before`).
const AS_BEFORE: P = (-38_000_000, 29_700_000);

/// A row of seats: the leaver in the middle one ends in neither neighbour's way, and its step is never over the
/// table's top.
#[test]
fn a_body_risen_in_a_row_of_seats_stands_in_no_neighbours_way() {
    let (town, ground, chairs) = town();
    let places: Vec<_> = [1, 0, 2]
        .into_iter()
        .map(|k| chair_place(chairs[k], k, ground))
        .collect();
    let mut b = world(town, ground, &places, Stance::Sit, &[]);
    let mut now = 4 * TICK;
    let path = gets_up(&mut b, &places[0], &mut now);
    let to = *path.last().unwrap();
    let (seat, stand) = ends(&places[0]);
    println!(
        "the middle of the row: landed at {to:?}, {} µm from its stand point; path {path:?}",
        dist(to, stand)
    );
    for beside in &places[1..] {
        let (s, st) = ends(beside);
        assert!(to_line(to, st, s) >= LANDING_ROOM, "in a neighbour's way");
    }
    for p in &path {
        let over =
            (21_775_000..=24_225_000).contains(&p.0) && (5_665_000..=6_335_000).contains(&p.1);
        assert!(!over, "{p:?} over the table's top");
        assert!(to_line(*p, seat, to) <= 1_000, "{p:?} off the step's line");
    }
}

/// The row fully seated: the leaver in the middle chair, a body seated on each side (the real dining chairs, 1.1 m
/// apart). It never lands in a seated body's way (within the landing room of the line from that body's stand point to
/// its place), nor nearer one than the landing room, and its step is never over the table's top.
#[test]
fn a_body_risen_between_two_seated_bodies_lands_in_neither_ones_way() {
    let (town, ground, chairs) = town();
    let places: Vec<_> = [1, 0, 2]
        .into_iter()
        .map(|k| chair_place(chairs[k], k, ground))
        .collect();
    let sat = [
        (third(), 1, Vec3::new(22_900_000, 0, 8_000_000)),
        (id(4), 2, Vec3::new(24_000_000, 0, 8_000_000)),
    ];
    let mut b = world_seated(town, ground, &places, Stance::Sit, &[], &sat);
    let mut now = 4 * TICK;
    let path = gets_up(&mut b, &places[0], &mut now);
    let to = *path.last().unwrap();
    let (seat, stand) = ends(&places[0]);
    println!(
        "between two seated bodies: {} step lines tried, landed at {to:?}, {} µm from its stand point; path {path:?}",
        b.slots.rise_lines(),
        dist(to, stand)
    );
    for beside in &places[1..] {
        let (s, st) = ends(beside);
        println!(
            "a seated neighbour at {s:?}: {} µm from its way, {} µm from it",
            to_line(to, st, s),
            dist(to, s)
        );
        assert!(to_line(to, st, s) >= LANDING_ROOM, "in a seated body's way");
        assert!(dist(to, s) >= LANDING_ROOM, "on a seated body");
    }
    for p in &path {
        let over =
            (21_775_000..=24_225_000).contains(&p.0) && (5_665_000..=6_335_000).contains(&p.1);
        assert!(!over, "{p:?} over the table's top");
        assert!(to_line(*p, seat, to) <= 1_000, "{p:?} off the step's line");
    }
    for &(who, k, _) in &sat {
        assert_eq!(b.slots.held_by(who), Some(places[k].thing), "still seated");
    }
}

/// Sends the next body to `node` (a Soul or a thing) and lets that walk end: where it then stands.
fn walks_to(b: &mut Bodies, node: Id, now: &mut i64) -> P {
    let walk = Ask::Walk {
        node,
        point: None,
        gait: None,
    };
    ask(b, next(), 2, walk, now).expect("the walk starts");
    assert_eq!(until_ended(b, 2, now), Ok(()), "never refused");
    at(b, next())
}

/// `who` stands two bodies' room from each of `from` and no farther than `most` from the first.
fn beside(who: P, from: &[P], most: i64) {
    let gaps: Vec<i64> = from.iter().map(|p| dist(who, *p)).collect();
    println!("stands at {who:?}, {gaps:?} µm from {from:?}");
    assert!(gaps.iter().all(|g| *g >= ROOM), "clear of each: {gaps:?}");
    assert!(gaps[0] <= most, "beside it: {gaps:?}");
}

/// #11914: a place as the drum kit's stool, its stand point 0.3 m before it. Who walks to the Soul that sits in it, or
/// to the thing itself, ends beside the sitter; it ended on that stand point, inside it. The one who then sits down
/// there, once it is free, still goes by the stand point.
#[test]
fn i11914_a_walk_to_a_soul_that_sits_ends_beside_it() {
    for to_the_thing in [false, true] {
        let (town, ground, _) = town();
        let place = bare_place(id(10), 450_000, ground);
        let others = [(next(), Vec3::new(-40_000_000, 0, 34_000_000))];
        let mut b = world(
            town,
            ground,
            std::slice::from_ref(&place),
            Stance::Sit,
            &others,
        );
        let mut now = 4 * TICK;
        let to = if to_the_thing { place.thing } else { leaver() };
        let stood = walks_to(&mut b, to, &mut now);
        beside(stood, &[ends(&place).0], 1_000_000);
    }
}

/// #11914: three chairs of one side of a table, each with somebody in it. Who walks to the middle one ends clear of
/// all three.
#[test]
fn i11914_a_walk_to_a_full_table_ends_clear_of_everybody_at_it() {
    let (town, ground, chairs) = town();
    let places: Vec<_> = (0..3).map(|k| chair_place(chairs[k], k, ground)).collect();
    let others = [(next(), Vec3::new(18_500_000, 0, 7_000_000))];
    let sat = [
        (third(), 0, Vec3::new(26_500_000, 0, 8_000_000)),
        (id(4), 2, Vec3::new(28_000_000, 0, 8_000_000)),
    ];
    // The leaver is in the first place given: the middle chair.
    let order = [places[1].clone(), places[0].clone(), places[2].clone()];
    let sat = [(sat[0].0, 1, sat[0].2), (sat[1].0, 2, sat[1].2)];
    let mut b = world_seated(town, ground, &order, Stance::Sit, &others, &sat);
    let mut now = 4 * TICK;
    let stood = walks_to(&mut b, places[1].thing, &mut now);
    let seats: Vec<P> = order.iter().map(|p| ends(p).0).collect();
    beside(stood, &seats, 1_500_000);
}

/// #11914: somebody sits down in the place while another is on the way to the thing: that walk ends beside it too.
#[test]
fn i11914_a_walk_to_a_place_taken_meanwhile_ends_beside_who_took_it() {
    let (town, ground, _) = town();
    let place = bare_place(id(10), 450_000, ground);
    // The leaver sits elsewhere, so the place is free as the walk starts.
    let mut away = bare_place(id(11), 450_000, ground);
    away.point.x += 6_000_000;
    let (_, stand) = ends(&place);
    let others = [
        (next(), Vec3::new(-40_000_000, 0, 38_000_000)),
        (third(), Vec3::new(stand.0, 0, stand.1 + 600_000)),
    ];
    let mut b = world(town, ground, &[away, place.clone()], Stance::Sit, &others);
    let mut now = 4 * TICK;
    let walk = Ask::Walk {
        node: place.thing,
        point: None,
        gait: None,
    };
    ask(&mut b, next(), 2, walk, &mut now).expect("the walk starts");
    let sit = Ask::Sit { thing: place.thing };
    assert_eq!(ask(&mut b, third(), 3, sit, &mut now), Ok(()));
    assert_eq!(until_ended(&mut b, 2, &mut now), Ok(()));
    assert_eq!(b.slots.holder(place.thing), Some(third()), "it sat first");
    beside(at(&b, next()), &[ends(&place).0], 1_500_000);
}

/// #11914: the one who sits gets up while the other is on the way: the walk ends, and the two stand apart.
#[test]
fn i11914_a_walk_to_a_soul_that_gets_up_meanwhile_ends_apart_from_it() {
    let (town, ground, _) = town();
    let place = bare_place(id(10), 450_000, ground);
    let others = [(next(), Vec3::new(-39_000_000, 0, 32_500_000))];
    let mut b = world(
        town,
        ground,
        std::slice::from_ref(&place),
        Stance::Sit,
        &others,
    );
    let mut now = 4 * TICK;
    let walk = Ask::Walk {
        node: leaver(),
        point: None,
        gait: None,
    };
    ask(&mut b, next(), 2, walk, &mut now).expect("the walk starts");
    ask(&mut b, leaver(), 1, Ask::Rise, &mut now).expect("the rise starts");
    assert_eq!(until_ended(&mut b, 2, &mut now), Ok(()));
    for _ in 0..60 {
        now += TICK;
        b.step(now);
    }
    assert!(!held(&b, leaver()), "it is up");
    beside(at(&b, next()), &[at(&b, leaver())], 2_000_000);
}

/// #11914: with others standing all round the one who sits, there is no point beside it: the walk is not refused, and
/// ends clear of everybody, as near as they allow.
#[test]
fn i11914_a_walk_to_a_soul_with_a_crowd_round_it_ends_as_near_as_they_allow() {
    let (town, ground, _) = town();
    let place = bare_place(id(10), 450_000, ground);
    let (seat, stand) = ends(&place);
    let mut others = vec![(next(), Vec3::new(-40_000_000, 0, 38_000_000))];
    for i in -3..=3 {
        for j in -3..=3 {
            let p = (stand.0 + i * 600_000, stand.1 + j * 600_000);
            if dist(p, seat) >= ROOM {
                others.push((id(20 + others.len() as u64), Vec3::new(p.0, 0, p.1)));
            }
        }
    }
    let mut b = world(
        town,
        ground,
        std::slice::from_ref(&place),
        Stance::Sit,
        &others,
    );
    let mut now = 4 * TICK;
    let stood = walks_to(&mut b, leaver(), &mut now);
    let mut all = vec![seat];
    all.extend(others[1..].iter().map(|(who, _)| at(&b, *who)));
    beside(stood, &all, 4_000_000);
}
