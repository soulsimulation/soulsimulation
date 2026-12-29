//! A floor made by a seating while the world runs (racks T9). A sheet is a thing that holds a floor of its own (its
//! top, 18 mm up, in its own frame), a flight one that holds a stair's row and a landing too small to stand on, as
//! Eden's roof stairs do. Both lie loose on the open ground. The sheet is taken up (carried), seated in a site's slot
//! 2 m up, and the flight set in the slot beside it, each by the transfer a seating writes, the town's ground rebuilt
//! and installed with each commit (G3). A body then walks from the open ground up the flight onto the sheet and
//! across it. `cargo test -p sim --test deck_floor -- --nocapture` prints each step.

mod common;

use common::{arrived, dist, id, stand, walk};
use replica::effects::{
    Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest, TransferRec,
};
use replica::encode::{Name, Value, encode};
use replica::ids::Id;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::time::Micros;
use replica::world_model::{Audience, End, show};
use sim::host::Runner;
use sim::links::Kind;
use sim::walk::World;
use sim::walk::town::Town;
use std::collections::{BTreeMap, BTreeSet};

const SPEED: i64 = 1_400_000; // µm a second
const TICK: Micros = 50_000; // µs: 20 ticks a second
const M: i64 = 1_000_000;

/// A site at (20, 0, 0) m with a slot 2 m up at its middle (the sheet's) and one on the ground 3 m south (the
/// flight's). A sheet 3 m by 2 m lying 8 m east, its floor its top. A flight lying beside it: 5 m of run rising
/// 2.018 m, its landing 1.1 m by 0.5 m beyond its top. Set in their slots, the flight's top is at the sheet's south
/// edge, at the sheet's height. Another site of the same kind has a slot 9, so the kind admits a thing in a slot 9
/// that the first site gives no point for: a thing put there is carried, as on a crew's carry.
const YARD: &str = r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-site@1", "hash": "aa", "name": "core:site", "form": "point"},
            {"ref": "core-sheet@1", "hash": "bb", "name": "core:sheet", "form": "point"},
            {"ref": "core-flight@1", "hash": "cc", "name": "core:flight", "form": "point"}],
  "things": [
    {"id": "e_site", "def": "core-site@1", "ref": "core-site@1", "parent": null, "pose": [20000, 0, 0, 0],
     "world": [20000, 0, 0, 0], "scale_ppm": 1000000, "name": "test-site",
     "slots": [{"n": 1, "at": [0, 2000, 0], "yaw": 0, "capacity": 1},
               {"n": 2, "at": [0, 0, 3000], "yaw": 0, "capacity": 1}]},
    {"id": "e_other", "def": "core-site@1", "ref": "core-site@1", "parent": null, "pose": [12000, 0, -8000, 0],
     "world": [12000, 0, -8000, 0], "scale_ppm": 1000000, "name": "test-other-site",
     "slots": [{"n": 9, "at": [0, 0, 0], "yaw": 0, "capacity": 1}]},
    {"id": "e_sheet", "def": "core-sheet@1", "ref": "core-sheet@1", "parent": null, "pose": [28000, 0, 0, 0],
     "world": [28000, 0, 0, 0], "scale_ppm": 1000000, "name": "test-sheet",
     "floors": [{"level": 1, "y": 18, "polygon": [[-1500, -1000], [1500, -1000], [1500, 1000], [-1500, 1000]]}]},
    {"id": "e_flight", "def": "core-flight@1", "ref": "core-flight@1", "parent": null, "pose": [28000, 0, 8000, 0],
     "world": [28000, 0, 8000, 0], "scale_ppm": 1000000, "name": "test-flight",
     "floors": [{"level": 1, "y": 2018, "polygon": [[-550, -2500], [550, -2500], [550, -2000], [-550, -2000]]}],
     "stairs": [{"id": "flight", "kind": "stairs", "from": 0, "to": 1, "path": [[0, 3000], [0, -2000]], "width": 1100, "y0": 0, "y1": 2018}]}
  ],
  "doors": [],
  "places": [{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[8000, -12000], [36000, -12000], [36000, 16000], [8000, 16000]]}],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA", "classes": "AAECAw=="}]},
  "bake": {"things": 4, "doors": 0, "rooms": 0, "floors": 3, "floor surfaces": 2, "solids": 0, "slots": 3, "windows": 0, "doorways": 0, "stairs:stairs": 1},
  "byRef": {"core-site@1": 2, "core-sheet@1": 1, "core-flight@1": 1}
}"#;

/// `bodies`' effects, each on its node, as one part numbered from the zone's next sequence.
fn part_of(t: &Town, bodies: Vec<(Id, EffectBody)>) -> Part {
    let effect = |(k, (node, body)): (usize, (Id, EffectBody))| Effect {
        envelope: Envelope {
            sequence: t.tree.next() + k as u64,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body,
        events: None,
        rest: Rest::new(),
    };
    let effects = bodies.into_iter().enumerate().map(effect);
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(t.doors.header.hash().to_bytes())),
        (2, Value::Array(effects.map(|e| e.to_value()).collect())),
    ])))
    .unwrap();
    Part::read(&bytes).unwrap()
}

/// `node` moved to `to` at `at`, as a seating writes it: one transfer, its leave by the node and its arrive by where
/// it goes.
fn moved(t: &Town, node: Id, to: Frame, at: Vec3, transfer: Id) -> Part {
    let h = &t.doors.header;
    let pose = Pose {
        frame: to,
        position: at,
        orientation: Quat::IDENTITY,
        support: match to.slot {
            Some(_) => Support::Slot,
            None => Support::Surface {
                surface: to.node,
                height: 0,
            },
        },
    };
    let leave = TransferRec::Leave {
        transfer,
        node,
        lineage: h.lineage,
        zone: h.zone,
        pose,
    };
    let arrive = TransferRec::Arrive {
        transfer,
        carried: Vec::new(),
    };
    let bodies = vec![
        (node, EffectBody::Transfer(leave)),
        (to.node, EffectBody::Transfer(arrive)),
    ];
    part_of(t, bodies)
}

/// One change to `node`.
fn change(t: &Town, node: Id, change: Change) -> Part {
    let rec = ChangeRec {
        change,
        rest: Rest::new(),
    };
    part_of(t, vec![(node, EffectBody::Changes(vec![rec]))])
}

/// The part committed with its ground: rebuilt from the tree as the part leaves it, installed in the same call (G3).
/// Returns the nodes whose ground it touched.
fn commit(t: &mut Town, part: &Part, what: &str) -> BTreeSet<Id> {
    let (base, header, versions, basis) = (
        t.tree.frozen(),
        t.doors.header.clone(),
        t.versions.clone(),
        t.basis(),
    );
    let ground = t.ground;
    let r = Town::rebuild(base, &header, ground, &versions, &basis, part)
        .unwrap_or_else(|e| panic!("{what}: the rebuild: {e}"));
    let touched = r.touched.clone();
    // #9242: cut about the part alone, and as the ground built whole.
    assert!(
        !r.whole(),
        "{what}: the whole ground was built: {:?}",
        r.why
    );
    t.install(r, part)
        .unwrap_or_else(|e| panic!("{what}: install refused: {}: {}", e.name, e.detail));
    let differs = t.kept().differences().expect("the whole ground");
    assert!(
        differs.is_empty(),
        "{what}: not as built whole: {differs:#?}"
    );
    t.doors.next = t.tree.next();
    let names: Vec<String> = touched.iter().map(|n| show(*n)).collect();
    println!("{what}: committed; ground touched {names:?}");
    touched
}

/// The flight's stair as the town holds it: whether it is blocked, and the floor its top lands on.
fn stair(t: &Town, flight: Id) -> Option<(Option<&'static str>, Option<Id>)> {
    let b = t.buildings.iter().find(|b| b.thing == flight)?;
    let l = b.links.iter().find(|l| l.kind == Kind::Stairs)?;
    Some((l.blocked, l.ends[1].map(|e| e.floor)))
}

/// One walk of `who` to `goal` on `node`, ticked to its end: every sample's frame and place, in order.
fn walked(
    r: &mut Runner,
    t: &mut Town,
    who: Id,
    node: Id,
    goal: Vec3,
    what: &str,
) -> Vec<(Id, Vec3)> {
    let body = match r.controller.body(who) {
        Some(b) => *b,
        None => panic!("{what}: no such body"),
    };
    let legs = walk(r, t, body, SPEED, node, goal)
        .unwrap_or_else(|e| panic!("{what}: no plan: {}: {}", e.name, e.detail));
    println!("{what}: {} legs", legs.len());
    let mut samples = Vec::new();
    let mut tick = 0;
    while !r.runs.is_empty() {
        tick += 1;
        assert!(
            tick < 1_200,
            "{what}: ends within 60 s; ended {:?}",
            r.ended.get(&who)
        );
        t.doors.next = t.tree.next();
        r.tick(t)
            .unwrap_or_else(|e| panic!("{what}: tick {tick}: {}: {}", e.name, e.detail));
        let b = r.controller.body(who).expect("the walker");
        samples.push((b.pose.frame.node, b.pose.position));
    }
    assert!(
        arrived(r, who).is_some(),
        "{what}: arrived; ended {:?}",
        r.ended.get(&who)
    );
    samples
}

#[test]
fn a_sheet_seated_while_the_world_runs_is_a_floor_and_a_flight_set_beside_it_the_way_up() {
    the_deck_is_built_and_walked(false);
}

/// The same with the whole-body room check asked for (#8498): nothing about the flight is in a body's way.
#[test]
fn a_sheet_and_a_flight_seated_are_a_way_up_with_the_room_check_too() {
    the_deck_is_built_and_walked(true);
}

fn the_deck_is_built_and_walked(room: bool) {
    let im = import_eden::load(YARD).expect("loads");
    let (site, sheet, flight) = (
        im.nodes["e_site"],
        im.nodes["e_sheet"],
        im.nodes["e_flight"],
    );
    let deck = im.nodes["e_sheet/floor-1"];
    let (mut t, _) = common::town_reading(im, b"souls/deck-floor/1", room);
    let ground = t.ground;
    let who = id(1);
    let start = Vec3::new(20 * M, 0, 9 * M);
    let on_deck = Vec3::new(-800_000, 18_000, -300_000);
    let mut r = Runner::new(TICK);
    r.add_body(common::humanoid(), stand(&t, who, ground, start))
        .expect("a body");
    let plan = |t: &mut Town, r: &Runner| {
        let b = r.controller.body(who).expect("the walker");
        t.plan(b, deck, on_deck)
            .map(|l| l.len())
            .map_err(|e| e.name)
    };

    // 1. Lying on the ground the sheet is ground cover: walked as the open ground, no floor of its own.
    let lying = plan(&mut t, &r);
    println!("1. the sheet lying: a walk onto its floor: {lying:?}");
    assert!(lying.is_err(), "no floor of its own while it lies");
    let loose = stair(&t, flight);
    println!("1. the flight lying loose: its stair {loose:?}");
    assert!(
        loose.is_none_or(|s| s.0.is_some()),
        "a flight that lands on nothing is no way up"
    );

    // 2. Taken up by a crew (a slot its parent gives no point for): carried, so no floor anywhere, and the ground is
    //    still built.
    let part = moved(
        &t,
        sheet,
        Frame {
            node: site,
            slot: Some(9),
        },
        Vec3::ZERO,
        id(100),
    );
    let touched = commit(&mut t, &part, "2. the sheet taken up");
    assert!(touched.contains(&ground) && touched.contains(&deck));
    assert!(
        !t.surfaces.contains_key(&deck),
        "a carried sheet is no floor"
    );
    assert!(plan(&mut t, &r).is_err());

    // 3. Seated 2 m up: a floor there, with no way up yet; the open ground under it stays open.
    let part = moved(
        &t,
        sheet,
        Frame {
            node: site,
            slot: Some(1),
        },
        Vec3::ZERO,
        id(101),
    );
    let touched = commit(&mut t, &part, "3. the sheet seated");
    assert!(touched.contains(&ground) && touched.contains(&deck));
    assert!(
        t.surfaces.contains_key(&deck),
        "the seated sheet is a floor"
    );
    let no_way = plan(&mut t, &r);
    println!("3. a walk onto the deck with no way up: {no_way:?}");
    assert!(no_way.is_err(), "no way up before the flight is set");
    let onto = |t: &Town| t.ways_onto(t.size_of(who), deck);
    assert_eq!(onto(&t), (vec![deck], vec![]), "no way leads onto it");
    let f = |node| Frame { node, slot: None };
    assert!(
        t.surfaces[&ground]
            .place(id(2), f(ground), Vec3::new(20 * M, 0, 0), Quat::IDENTITY)
            .is_ok(),
        "a body stands on the open ground under the deck"
    );
    // Its edges are edges: a centre stands in the middle, not at the rim.
    let stands = |p: Vec3| {
        t.surfaces[&deck]
            .place(id(3), f(deck), p, Quat::IDENTITY)
            .is_ok()
    };
    assert!(stands(Vec3::new(0, 18_000, 0)), "the deck's middle");
    assert!(
        !stands(Vec3::new(1_450_000, 18_000, 0)),
        "50 mm from its edge"
    );
    assert!(!stands(Vec3::new(1_600_000, 18_000, 0)), "past its edge");

    // 4. The flight set beside it: its top lands on the sheet's floor.
    let part = moved(
        &t,
        flight,
        Frame {
            node: site,
            slot: Some(2),
        },
        Vec3::ZERO,
        id(102),
    );
    commit(&mut t, &part, "4. the flight set");
    assert_eq!(
        stair(&t, flight),
        Some((None, Some(deck))),
        "the flight lands on the deck"
    );
    // #9142: the one way onto the deck is the flight's upper end, on the deck itself.
    let (floors, ways) = onto(&t);
    println!("4. the ways onto the deck: {ways:?}");
    assert_eq!(floors, [deck]);
    let [(floor, _)] = ways[..] else {
        panic!("one way: {ways:?}")
    };
    assert_eq!(floor, deck, "its end there, not the one on the ground");

    // 5. The body walks up the flight onto the deck, then across it. No sample jumps: each step is at most the
    //    speed times the tick, and where the body's frame becomes the deck's it is the same place.
    let up = walked(&mut r, &mut t, who, deck, on_deck, "5. up onto the deck");
    let in_ground = |(node, p): (Id, Vec3)| {
        if node == deck {
            Vec3::new(p.x + 20 * M, p.y + 2 * M, p.z)
        } else {
            p
        }
    };
    let step = SPEED * TICK / M;
    let mut last = start;
    let mut high = 0;
    for (k, s) in up.iter().enumerate() {
        let p = in_ground(*s);
        let d = dist(last, p);
        assert!(
            d <= step * 3 / 2 + 300_000 * i64::from(s.0 == deck && up[k.max(1) - 1].0 != deck),
            "sample {k}: {d} µm from the last, a step is {step}: {last:?} to {p:?}"
        );
        if s.0 == ground {
            high = high.max(p.y);
        }
        last = p;
    }
    let (end_node, end) = *up.last().expect("samples");
    println!(
        "5. {} samples; highest on the flight {} mm; ends on {} at {:?}",
        up.len(),
        high / 1000,
        show(end_node),
        end
    );
    assert_eq!(end_node, deck, "the walk ends on the deck's floor");
    assert_eq!(end.y, 18_000, "at the sheet's top");
    assert!(dist(end, on_deck) < 300_000, "at its goal: {end:?}");
    assert!(high > 1_800_000, "it climbed the flight: {high}");
    let across = Vec3::new(900_000, 18_000, 400_000);
    let over = walked(&mut r, &mut t, who, deck, across, "6. across the deck");
    assert!(over.iter().all(|s| s.0 == deck && s.1.y == 18_000));
    assert!(dist(over.last().unwrap().1, across) < 300_000);

    // 7. The flight taken away: the deck is a floor still, the body on it, and nothing leads up or down.
    let part = moved(&t, flight, f(ground), Vec3::new(28 * M, 0, 8 * M), id(103));
    commit(&mut t, &part, "7. the flight taken away");
    assert!(t.surfaces.contains_key(&deck));
    let b = r.controller.body(who).expect("the walker");
    assert_eq!(b.pose.frame.node, deck);
    let down = t
        .plan(b, ground, start)
        .map(|l| l.len())
        .map_err(|e| e.name);
    println!("7. a walk down with the flight gone: {down:?}");
    assert!(down.is_err());
    assert_eq!(onto(&t), (vec![deck], vec![]), "and no way onto it");
}

/// #9242: a part that holds a floor and a way up from the open ground is written without the walkers' ground, whose own
/// tree never learns of it. The next change brings it in, links and all, and those after it cut the same ground again.
#[test]
fn a_flight_written_without_the_walkers_ground_comes_in_with_the_next_change() {
    let im = import_eden::load(YARD).expect("loads");
    let (site, sheet, flight) = (
        im.nodes["e_site"],
        im.nodes["e_sheet"],
        im.nodes["e_flight"],
    );
    let deck = im.nodes["e_sheet/floor-1"];
    let (mut t, _) = common::town_of(im, b"souls/deck-floor/4");
    let ground = t.ground;
    let slot = |slot| Frame {
        node: site,
        slot: Some(slot),
    };
    let lies = Frame {
        node: ground,
        slot: None,
    };
    let part = moved(&t, flight, slot(9), Vec3::ZERO, id(100));
    commit(&mut t, &part, "the flight taken up");
    // The world, which has every part; and the walkers, who miss one.
    let mut world = t.duplicate();
    let part = moved(&world, flight, slot(2), Vec3::ZERO, id(101));
    commit(&mut world, &part, "the flight set");
    t.left_behind(&part);
    assert_eq!(stair(&t, flight), None, "the walkers have no flight yet");
    let beside = Vec3::new(22_200_000, 0, 6 * M);
    let steps = [
        (slot(1), Vec3::ZERO, "the sheet seated"),
        (lies, beside, "the sheet laid at the flight's foot"),
        (slot(1), Vec3::ZERO, "the sheet seated again"),
    ];
    for (k, (to, at, what)) in steps.into_iter().enumerate() {
        let part = moved(&world, sheet, to, at, id(102 + k as u64));
        let (base, header) = (world.tree.frozen(), t.doors.header.clone());
        let r = Town::rebuild(base, &header, ground, &t.versions, &t.basis(), &part)
            .unwrap_or_else(|e| panic!("{what}: the rebuild: {e}"));
        assert!(!r.whole(), "{what}: the whole ground: {:?}", r.why);
        t.install(r, &part)
            .unwrap_or_else(|e| panic!("{what}: refused: {}: {}", e.name, e.detail));
        t.doors.next = t.tree.next();
        commit(&mut world, &part, what);
        let kept = t.kept().of_world(world.tree.frozen());
        let differs = kept.differences().expect("the whole ground");
        assert!(
            differs.is_empty(),
            "{what}: not as built whole: {differs:#?}"
        );
    }
    assert_eq!(stair(&t, flight), Some((None, Some(deck))));
}

/// #9142: one who stands on a floor set in a slot is seen from another floor where they stand, not at the foot of what
/// holds the slot: a walker on the open ground goes straight under them.
#[test]
fn one_on_a_seated_floor_is_seen_where_they_stand_and_a_walker_goes_under_them() {
    let im = import_eden::load(YARD).expect("loads");
    let (site, sheet) = (im.nodes["e_site"], im.nodes["e_sheet"]);
    let deck = im.nodes["e_sheet/floor-1"];
    let (mut t, _) = common::town_of(im, b"souls/deck-floor/2");
    let ground = t.ground;
    let slot = Frame {
        node: site,
        slot: Some(1),
    };
    let part = moved(&t, sheet, slot, Vec3::ZERO, id(100));
    commit(&mut t, &part, "the sheet seated 2 m up");
    let mut r = Runner::new(TICK);
    let (above, below) = (id(1), id(2));
    let up = stand(&t, above, deck, Vec3::new(300_000, 18_000, 0));
    r.add_body(common::humanoid(), up).expect("one on the deck");
    let from = Vec3::new(17 * M, 0, 0);
    r.add_body(common::humanoid(), stand(&t, below, ground, from))
        .expect("one on the ground");
    let seen = r.near(below, 10 * M, &t);
    let seen = seen.iter().find(|n| n.id == above).expect("seen").position;
    println!("the one on the deck is seen at {seen:?}");
    assert_eq!((seen.x, seen.z), (20_300_000, 0));
    assert!(
        (seen.y - 2_018_000).abs() <= 1_000,
        "at the deck's height: {seen:?}"
    );
    let to = Vec3::new(23 * M, 0, 0);
    let way = walked(&mut r, &mut t, below, ground, to, "a walk under the deck");
    let off = way.iter().map(|(_, p)| p.z.abs()).max().unwrap_or(0);
    println!(
        "the walk under the deck: {off} um off its line, {} ticks",
        way.len()
    );
    assert!(off <= 10_000, "straight under them, {off} um off its line");
}

/// #9142: so it is when what holds the slot is turned and the slot is off its middle, and from the deck down as from the
/// ground up: each sees the other where the tree has them.
#[test]
fn a_seated_floor_and_the_ground_see_each_other_where_the_holder_is_turned() {
    for yaw in [0, 90_000, 30_000] {
        let site = "[20000, 0, 0, 0]";
        assert_eq!(YARD.matches(site).count(), 2);
        let yard = (YARD.replace(site, &format!("[20000, 0, 0, {yaw}]")))
            .replace(r#""at": [0, 2000, 0]"#, r#""at": [1500, 2000, 700]"#);
        let im = import_eden::load(&yard).expect("loads");
        let (site, sheet) = (im.nodes["e_site"], im.nodes["e_sheet"]);
        let deck = im.nodes["e_sheet/floor-1"];
        let (mut t, _) = common::town_of(im, b"souls/deck-floor/3");
        let ground = t.ground;
        let slot = Frame {
            node: site,
            slot: Some(1),
        };
        let part = moved(&t, sheet, slot, Vec3::ZERO, id(100));
        commit(&mut t, &part, "the sheet seated off the middle");
        let (up, down) = (
            Vec3::new(300_000, 18_000, -200_000),
            Vec3::new(18 * M, 0, 2 * M),
        );
        let mut r = Runner::new(TICK);
        for (who, node, at) in [(id(1), deck, up), (id(2), ground, down)] {
            r.add_body(common::humanoid(), stand(&t, who, node, at))
                .expect("a body");
        }
        let handle = |n| t.tree.handle(n).expect("a node");
        let to_ground = sim::ground::scene::xform_to(&t.tree, handle(deck), handle(ground))
            .expect("the deck's frame");
        let seen = |by, of| {
            let near = r.near(by, 10 * M, &t);
            near.iter().find(|n| n.id == of).expect("seen").position
        };
        let close = |a: Vec3, b: Vec3| {
            let d = [a.x - b.x, a.y - b.y, a.z - b.z];
            d.iter().all(|d| d.abs() <= 1_000)
        };
        // Up: where the tree has the one on the deck. Down: the point of the deck's frame that is the ground's there.
        let (above, below) = (seen(id(2), id(1)), seen(id(1), id(2)));
        println!("turned {yaw}: the deck's seen at {above:?}, the ground's at {below:?}");
        let want = to_ground.point(up).expect("on the deck");
        assert!(close(above, want), "turned {yaw}: {above:?}, not {want:?}");
        let there = to_ground.point(below).expect("below the deck");
        assert!(close(there, down), "turned {yaw}: {there:?}, not {down:?}");
    }
}

/// How each of the flights is read, by thing, and that every crossing reads as in a town started anew (a restart).
fn read_anew(t: &Town, flights: [Id; 2]) -> [&'static str; 2] {
    let restarted = common::yard::anew(t);
    let read = common::yard::crossings;
    assert_eq!(read(t), read(&restarted), "as a restart reads it");
    flights.map(|thing| {
        let b = t.buildings.iter().find(|b| b.thing == thing);
        let l = b.and_then(|b| b.links.iter().find(|l| l.kind == Kind::Stairs));
        common::yard::told(l.expect("the flight's stair"))
    })
}

/// #8498: a joist seated in the same assembly across a flight onto a seated deck. With the room check asked for, the
/// flight is `link-no-room` while another leads there, kept while it is the last way (#9126), and open again once the
/// joist is moved to another slot, taken up by a crew, or gone.
#[test]
fn a_joist_seated_across_a_flight_is_in_its_way_until_it_is_moved() {
    // Beside the deck's flight a second, up its north side; and a joist 2 m long and 100 mm thick. Slot 3 holds it
    // across the first flight, 1 m over its middle; slot 4 the same height, 3 m to the side.
    let slots = r#"{"n": 3, "at": [0, 2000, 3500], "yaw": 0, "capacity": 1},
               {"n": 4, "at": [3000, 2000, 3500], "yaw": 0, "capacity": 1},
               {"n": 5, "at": [0, 0, -3000], "yaw": 0, "capacity": 1},
               {"n": 1,"#;
    let more = r#"{"id": "e_north", "def": "core-flight@1", "ref": "core-flight@1", "parent": null, "pose": [32000, 0, 8000, 0],
     "world": [32000, 0, 8000, 0], "scale_ppm": 1000000, "name": "test-north",
     "floors": [{"level": 1, "y": 2018, "polygon": [[-550, 2000], [550, 2000], [550, 2500], [-550, 2500]]}],
     "stairs": [{"id": "north", "kind": "stairs", "from": 0, "to": 1, "path": [[0, -3000], [0, 2000]], "width": 1100, "y0": 0, "y1": 2018}]},
    {"id": "e_joist", "def": "core-joist@1", "ref": "core-joist@1", "parent": null, "pose": [14000, 0, 8000, 0],
     "world": [14000, 0, 8000, 0], "scale_ppm": 1000000, "name": "test-joist",
     "solids": [[0, 0, 1000, 50, 0, 0, 100]]},
    {"id": "e_sheet","#;
    let kind = r#""kinds": [{"ref": "core-joist@1", "hash": "dd", "name": "core:joist", "form": "point"},
            {"#;
    let yard = (YARD.replacen(r#"{"n": 1,"#, slots, 1))
        .replacen(r#"{"id": "e_sheet","#, more, 1)
        .replacen(r#""kinds": [{"#, kind, 1);
    let im = import_eden::load(&yard).expect("loads");
    let node = |n: &str| im.nodes[n];
    let (site, sheet, joist) = (node("e_site"), node("e_sheet"), node("e_joist"));
    let flights = [node("e_flight"), node("e_north")];
    let (mut t, _) = common::town_reading(im, b"souls/deck-floor/3", true);
    let ground = t.ground;
    let mut n = 200;
    let mut seat = |t: &mut Town, node: Id, slot: u64, what: &str| {
        n += 1;
        let to = Frame {
            node: site,
            slot: Some(slot),
        };
        let part = moved(t, node, to, Vec3::ZERO, id(n));
        commit(t, &part, what);
    };
    seat(&mut t, sheet, 1, "the sheet seated");
    seat(&mut t, flights[0], 2, "the flight set");
    seat(&mut t, flights[1], 5, "the north flight set");
    assert_eq!(read_anew(&t, flights), ["open", "open"]);
    seat(&mut t, joist, 3, "the joist seated across the flight");
    assert_eq!(read_anew(&t, flights), ["link-no-room", "open"]);
    seat(&mut t, joist, 4, "the joist moved to the side");
    assert_eq!(read_anew(&t, flights), ["open", "open"]);
    seat(&mut t, joist, 3, "and back");
    assert_eq!(read_anew(&t, flights), ["link-no-room", "open"]);
    seat(&mut t, joist, 9, "the joist taken up");
    assert_eq!(read_anew(&t, flights), ["open", "open"]);
    seat(&mut t, joist, 3, "the joist set down across it again");
    // The other flight taken away: the deck keeps its last way, though the joist is in it.
    let away = Frame {
        node: ground,
        slot: None,
    };
    let part = moved(&t, flights[1], away, Vec3::new(32 * M, 0, 8 * M), id(300));
    commit(&mut t, &part, "the north flight taken away");
    let one = [flights[0]; 2];
    assert_eq!(read_anew(&t, one), ["kept", "kept"]);
    let part = change(&t, joist, Change::Remove { node: joist });
    commit(&mut t, &part, "the joist gone");
    assert_eq!(read_anew(&t, one), ["open", "open"]);
}

/// A post, a plank and a sheet at a yard's site, not a rack. The post holds a standing place 2 m up on each of its two
/// sides, z 0.1 to 1.0 m out. The site's slots: 1 the post's; 3 a plank under the middle of the +z place, its top at
/// the place's height; 4 the same 51 mm lower; 7 the same 60 mm higher; 5 a plank at the right height under the
/// place's edge; 6 a sheet over it.
const POSTS: &str = r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-site@1", "hash": "aa", "name": "core:site", "form": "point"},
            {"ref": "core-post@1", "hash": "bb", "name": "core:post", "form": "point"},
            {"ref": "core-plank@1", "hash": "cc", "name": "core:plank", "form": "point"},
            {"ref": "core-sheet@1", "hash": "dd", "name": "core:sheet", "form": "point"}],
  "things": [
    {"id": "e_site", "def": "core-site@1", "ref": "core-site@1", "parent": null, "pose": [20000, 0, 0, 0],
     "world": [20000, 0, 0, 0], "scale_ppm": 1000000, "name": "test-site",
     "slots": [{"n": 1, "at": [0, 0, 0], "yaw": 0, "capacity": 1},
               {"n": 3, "at": [0, 1900, 550], "yaw": 0, "capacity": 1},
               {"n": 4, "at": [0, 1849, 550], "yaw": 0, "capacity": 1},
               {"n": 5, "at": [0, 1900, 950], "yaw": 0, "capacity": 1},
               {"n": 6, "at": [0, 2000, 550], "yaw": 0, "capacity": 1},
               {"n": 7, "at": [0, 1960, 550], "yaw": 0, "capacity": 1}]},
    {"id": "e_other", "def": "core-site@1", "ref": "core-site@1", "parent": null, "pose": [12000, 0, -8000, 0],
     "world": [12000, 0, -8000, 0], "scale_ppm": 1000000, "name": "test-other-site",
     "slots": [{"n": 9, "at": [0, 0, 0], "yaw": 0, "capacity": 1}]},
    {"id": "e_post", "def": "core-post@1", "ref": "core-post@1", "parent": null, "pose": [28000, 0, 0, 0],
     "world": [28000, 0, 0, 0], "scale_ppm": 1000000, "name": "test-post",
     "floors": [{"level": 1, "y": 2000, "polygon": [[-500, 100], [500, 100], [500, 1000], [-500, 1000]], "while_joined": true},
                {"level": 2, "y": 2000, "polygon": [[-500, -1000], [500, -1000], [500, -100], [-500, -100]], "while_joined": true}],
     "solids": [[0, 0, 50, 50, 0, 0, 3000]]},
    {"id": "e_plank", "def": "core-plank@1", "ref": "core-plank@1", "parent": null, "pose": [28000, 0, 6000, 0],
     "world": [28000, 0, 6000, 0], "scale_ppm": 1000000, "name": "test-plank",
     "solids": [[0, 0, 1000, 50, 0, 0, 100]]},
    {"id": "e_sheet", "def": "core-sheet@1", "ref": "core-sheet@1", "parent": null, "pose": [28000, 0, 9000, 0],
     "world": [28000, 0, 9000, 0], "scale_ppm": 1000000, "name": "test-sheet",
     "floors": [{"level": 1, "y": 18, "polygon": [[-1000, -600], [1000, -600], [1000, 600], [-1000, 600]]}]}
  ],
  "doors": [],
  "places": [{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[8000, -12000], [36000, -12000], [36000, 16000], [8000, 16000]]}],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA", "classes": "AAECAw=="}]},
  "bake": {"things": 5, "doors": 0, "rooms": 0, "floors": 3, "floor surfaces": 3, "solids": 2, "slots": 7, "windows": 0, "doorways": 0},
  "byRef": {"core-site@1": 2, "core-post@1": 1, "core-plank@1": 1, "core-sheet@1": 1}
}"#;

/// #9140: a standing place (`while_joined`) is ground only while a part seated in the same
/// assembly lies under its middle, that part's top at the place's height. The plank is joined to the post throughout.
/// Each step seats one part as a Soul's put does and reads both of the post's places, the +z one the plank is seated
/// under and the -z one that never has anything under it.
#[test]
fn a_standing_place_is_ground_only_with_a_part_under_it() {
    let im = import_eden::load(POSTS).expect("loads");
    let (site, post, plank, sheet) = (
        im.nodes["e_site"],
        im.nodes["e_post"],
        im.nodes["e_plank"],
        im.nodes["e_sheet"],
    );
    let places = [im.nodes["e_post/floor-1"], im.nodes["e_post/floor-2"]];
    let top = im.nodes["e_sheet/floor-1"];
    let (mut t, _) = common::town_of(im, b"souls/standing-place/1");
    let joint = Change::Link {
        link: id(300),
        ty: Name::new("test:joint").unwrap(),
        ends: [plank, post],
        owner: End::First,
        audience: Audience::Everyone,
    };
    let part = change(&t, plank, joint);
    commit(&mut t, &part, "the plank joined to the post");
    let read = |t: &Town| places.map(|f| t.surfaces.contains_key(&f));
    // The world is known to hold a standing place, so the parts beside one are looked for; one with none skips that.
    let marked = sim::ground::scene::F_WHILE_JOINED;
    assert!(t.tree.ever_held(marked) && t.tree.frozen().ever_held(marked));
    let (none, _) = common::town_of(import_eden::load(YARD).expect("loads"), b"souls/yard/1");
    assert!(!none.tree.ever_held(marked));
    let mut wrong = Vec::new();
    let steps = [
        (post, 1, [false; 2], "the post alone"),
        (
            plank,
            3,
            [true, false],
            "the plank under the +z place, its top at the place",
        ),
        (plank, 4, [false; 2], "the plank 51 mm lower: feet over it"),
        (plank, 7, [false; 2], "the plank 60 mm higher: feet in it"),
        (plank, 5, [false; 2], "the plank under the place's edge"),
        (plank, 3, [true, false], "the plank back under it"),
        (sheet, 6, [false; 2], "a sheet over it"),
        (sheet, 9, [true, false], "the sheet taken up again"),
    ];
    for (k, (part, slot, want, what)) in steps.into_iter().enumerate() {
        let to = Frame {
            node: site,
            slot: Some(slot),
        };
        let part = moved(&t, part, to, Vec3::ZERO, id(200 + k as u64));
        commit(&mut t, &part, what);
        let got = read(&t);
        println!(
            "{what}: ground on the +z side {}, on the -z side {}",
            got[0], got[1]
        );
        if got != want {
            wrong.push((what, got));
        }
        if slot == 6 {
            assert!(t.surfaces.contains_key(&top), "a body stands on the sheet");
        }
    }
    assert!(
        wrong.is_empty(),
        "ground where it is not, or none where it is: {wrong:?}"
    );
    // A body stands over the plank, not at the place's edge.
    let on = Frame {
        node: places[0],
        slot: None,
    };
    let stands = |z: i64| {
        let at = Vec3::new(0, 2 * M, z);
        t.surfaces[&places[0]]
            .place(id(3), on, at, Quat::IDENTITY)
            .is_ok()
    };
    assert!(stands(550_000) && !stands(900_000));
    // A creator removes the plank: the place beside it is read again though the post itself is not changed.
    let part = change(&t, plank, Change::Remove { node: plank });
    commit(&mut t, &part, "the plank removed");
    assert_eq!(read(&t), [false; 2], "the plank removed");
}
