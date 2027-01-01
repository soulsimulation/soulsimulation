//! #11875: one who stands idle at a doorway makes room for whoever wants through, on either side of it. Before, whoever
//! stood on the far side was looked for on a line drawn between two floors' frames, so nobody was found on it: a Soul
//! at a building's door locked everybody in.

use super::*;
use sim::unstick::Unstick;
use worldd::bodies::{Ask, Asked};

const TICK: i64 = 50_000;
/// How long a walk of 9 m through a doorway with somebody in it may take, µs: the 15 s after which a stuck one ends, and
/// its way.
const LONG: i64 = 40_000_000;

/// A way between two floors: the two, its end on each, and a point straight off each.
pub(super) struct Way {
    pub(super) nodes: [Id; 2],
    pub(super) ends: [Vec3; 2],
    pub(super) off: [Vec3; 2],
}

/// The only way of `kind` between `one` and `other`, with the points off it so many mm away.
pub(super) fn way(
    town: &Town,
    kind: sim::links::Kind,
    [one, other]: [Id; 2],
    off: [i64; 2],
) -> Way {
    let on = |e: &Option<sim::links::End>, n: Id| e.is_some_and(|e| e.floor == n);
    let link = (town.buildings.iter())
        .flat_map(|b| b.links.iter())
        .find(|l| {
            l.kind == kind
                && l.ends.iter().any(|e| on(e, one))
                && l.ends.iter().any(|e| on(e, other))
        })
        .expect("a way");
    let end = |n: Id| {
        let e = link.ends.iter().flatten().find(|e| e.floor == n);
        e.expect("an end").middle()
    };
    let (here, there) = (end(one), end(other));
    let from = |n: Id, p: Vec3, to: Id| town.seen_from(n, p, to).expect("one world");
    // Straight on from `b`, away from `a`, by `mm`.
    let on = |a: Vec3, b: Vec3, mm: i64| {
        let d = flat(a, b) / 1000;
        Vec3::new(b.x + (b.x - a.x) * mm / d, b.y, b.z + (b.z - a.z) * mm / d)
    };
    Way {
        nodes: [one, other],
        ends: [here, there],
        off: [
            on(from(other, there, one), here, off[0]),
            on(from(one, here, other), there, off[1]),
        ],
    }
}

fn flat(p: Vec3, q: Vec3) -> i64 {
    (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt() as i64
}

/// Who stands at the ends of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Who {
    Nobody,
    /// With nothing to do.
    Idle,
    /// By its own order to stay there.
    Stays,
}

/// One walks through the door (or up the stairs), or with `back` the other way, with `at` at its two ends: how the walk
/// ended, after how long, and who closed its way at last, if anybody did.
fn through(stairs: bool, back: bool, at: [Who; 2]) -> (Result<(), String>, i64, Vec<Id>) {
    let (town, nodes) = town_named();
    let [ground, below, above] =
        ["ground", "building/floor-0", "building/floor-1"].map(|n| nodes[n]);
    let d = if stairs {
        let kind = sim::links::Kind::Stairs;
        way(&town, kind, [below, above], [1_500, 1_500])
    } else {
        let kind = sim::links::Kind::Doorway;
        way(&town, kind, [ground, below], [4_000, 2_500])
    };
    let nodes = d.nodes;
    let place = |who: u64, side: usize, at: Vec3| {
        let frame = Frame {
            node: nodes[side],
            slot: None,
        };
        let floor = &town.surfaces[&nodes[side]];
        let (_, at) = floor.nearest(at).expect("ground there");
        floor
            .place(id(who), frame, at, Quat::IDENTITY)
            .expect("it stands")
    };
    let (from, to) = if back { (1, 0) } else { (0, 1) };
    let mut placed = vec![place(100, from, d.off[from])];
    placed.extend(
        [0, 1]
            .into_iter()
            .filter(|&side| at[side] != Who::Nobody)
            .map(|side| place(101 + side as u64, side, d.ends[side])),
    );
    let mut b = Bodies::new(town, TICK).expect("the bodies");
    for p in placed {
        b.add_body(humanoid(), p).expect("a body");
    }
    let stay = [0, 1].into_iter().filter(|&side| at[side] == Who::Stays);
    b.runner
        .staying
        .extend(stay.map(|side| id(101 + side as u64)));
    let begun = b.start(vec![(
        id(1),
        Asked {
            body: id(100),
            actor: Actor::Soul(id(100)),
            ask: Ask::Walk {
                node: nodes[to],
                point: Some(d.off[to]),
                gait: None,
            },
            fallbacks: Vec::new(),
        },
    )]);
    assert!(begun.iter().all(|(_, r)| r.is_ok()), "{begun:?}");
    let stood: BTreeMap<Id, Pose> = [101, 102]
        .into_iter()
        .filter_map(|n| Some((id(n), b.runner.controller.body(id(n))?.pose)))
        .collect();
    let from = b.runner.now;
    let mut by = Vec::new();
    loop {
        if let Some(on) = b.unstuck.ladder.closers(&b.runner, &b.town, id(100)) {
            by = on.into_iter().map(|(who, ..)| who).collect();
        }
        let ended = b.step(b.runner.now + TICK);
        b.start(Vec::new());
        let took = b.runner.now - from;
        if let Some((_, how)) = ended.into_iter().find(|(i, _)| *i == id(1)) {
            for side in [0, 1].into_iter().filter(|&side| at[side] == Who::Stays) {
                let who = id(101 + side as u64);
                let is = b.runner.controller.body(who).expect("it is there").pose;
                assert_eq!(
                    Some(is),
                    stood.get(&who).copied(),
                    "one who stays is not moved"
                );
            }
            return (how, took, by);
        }
        assert!(took < LONG, "the walk ends");
    }
}

#[test]
fn i11875_who_stands_idle_at_a_way_through_makes_room() {
    use Who::{Idle, Nobody};
    for stairs in [false, true] {
        for back in [true, false] {
            for at in [
                [Nobody, Nobody],
                [Idle, Nobody],
                [Nobody, Idle],
                [Idle, Idle],
            ] {
                let (how, took, _) = through(stairs, back, at);
                println!(
                    "#11875 stairs {stairs}, back {back}, {at:?}: {how:?} after {} ms",
                    took / 1000
                );
                assert_eq!(how, Ok(()), "stairs {stairs}, back {back}, {at:?}");
            }
        }
    }
}

/// One who is to stay in the doorway or where the stairs land is not moved: whoever wants through gets past, or is told
/// that there is no way, and who is in it.
#[test]
fn i11875_who_is_to_stay_in_a_doorway_stays() {
    use Who::{Nobody, Stays};
    let mut refused = 0;
    for (stairs, back, at) in [
        (false, true, [Stays, Nobody]),
        (false, false, [Nobody, Stays]),
        (false, true, [Stays, Stays]),
        (false, false, [Stays, Stays]),
        (true, true, [Stays, Nobody]),
        (true, false, [Nobody, Stays]),
    ] {
        let (how, took, by) = through(stairs, back, at);
        println!(
            "#11875 stairs {stairs}, back {back}, {at:?}: {how:?} after {} ms by {by:?}",
            took / 1000
        );
        if how.is_err() {
            refused += 1;
            assert_eq!(how, Err("goal-unreachable".to_owned()), "back {back}");
            // Beyond the door, on the other floor, as it is seen from where the walk ended.
            let stays = if back { id(101) } else { id(102) };
            assert!(by.contains(&stays), "back {back}, {at:?}: {by:?} are named");
        }
    }
    assert!(refused > 0, "one of them closes the way");
}

/// The test world's town with one wall more in its building, 2.4 m high: a box in the building's own frame, its middle's x
/// and z and its half sizes, mm.
fn town_with_a_wall(wall: [i64; 4]) -> (Town, BTreeMap<String, Id>) {
    let mut facts = parse(&testworld::generate(1, 0).expect("the test world").text).expect("facts");
    let [x, z, hx, hz] = wall;
    let solid = parse(&format!("[{x}, {z}, {hx}, {hz}, 0, 0, 2400, 1, 0]")).expect("a box");
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let mut put = 0;
    for (k, v) in top.iter_mut() {
        let ("things", Json::Arr(things)) = (k.as_str(), v) else {
            continue;
        };
        for thing in things {
            let Json::Obj(thing) = thing else { continue };
            let id = Json::Str("building".to_owned());
            if !thing.iter().any(|(k, v)| k == "id" && *v == id) {
                continue;
            }
            for (k, v) in thing.iter_mut() {
                if let ("solids", Json::Arr(solids)) = (k.as_str(), v) {
                    solids.push(solid.clone());
                    put += 1;
                }
            }
        }
    }
    assert_eq!(put, 1, "the building has its wall");
    town_from(&facts.to_json())
}

/// Who stands beside the door inside, in the aisle the walker takes from there on, is not sent a step further down it
/// (#11875, the crowd check's room with benches along the wall): cleared of the way through the door only, it was in the
/// way of the walker let in, which stood before it until its walk ended there. It goes where all of the walk passes it.
/// Others stand outside by the door, so whoever wants in waits for its turn there, as in a crowd.
#[test]
fn i11875_who_stands_in_the_aisle_inside_clears_that_too() {
    let two = 2_000 * replica::kinds::sizes::Size::Standard.radius_mm();
    let kind = sim::links::Kind::Doorway;
    let (plain, nodes) = town_named();
    let [ground, floor] = ["ground", "building/floor-0"].map(|n| nodes[n]);
    let mut seen = 0;
    for side in [1, -1] {
        let d = way(&plain, kind, [ground, floor], [4_000, 2_500]);
        // `along` mm down the wall from an end of the door, and `into` mm on from it, away from the other end.
        let at = |inside: usize, along: i64, into: i64| {
            let (end, straight) = (d.ends[inside], d.off[inside]);
            let long = flat(end, straight) / 1000;
            let (ux, uz) = (straight.x - end.x, straight.z - end.z);
            Vec3::new(
                end.x + (ux * into - uz * along * side) / long,
                end.y,
                end.z + (uz * into + ux * along * side) / long,
            )
        };
        let (_, last) = (plain.surfaces[&floor].nearest(at(1, 2_400, 0))).expect("ground");
        if flat(last, at(1, 2_400, 0)) > 50_000 {
            continue;
        }
        seen += 1;
        // A wall along the aisle, 40 cm off the line down it: no two pass each other there.
        let (a, z) = (at(1, 150, 450), at(1, 2_400, 450));
        let half = |a: i64, z: i64| ((a - z).abs() / 2_000).max(50);
        let wall = [
            i64::midpoint(a.x, z.x) / 1000,
            i64::midpoint(a.z, z.z) / 1000,
            half(a.x, z.x),
            half(a.z, z.z),
        ];
        let (town, _) = town_with_a_wall(wall);
        let (end, goal) = (d.ends[1], at(1, 2_000, 0));
        let place = |who: u64, node: Id, at: Vec3| {
            let there = &town.surfaces[&node];
            let (_, on) = there.nearest(at).expect("ground there");
            assert!(
                flat(on, at) < 50_000,
                "side {side}: {who} stands where it is put"
            );
            let frame = Frame { node, slot: None };
            (there.place(id(who), frame, on, Quat::IDENTITY)).expect("it stands")
        };
        let outside = [(1_000, 300), (-1_000, 300), (1_000, 900)];
        let mut placed = vec![
            place(100, ground, d.off[0]),
            place(102, floor, at(1, 566, 0)),
        ];
        for (who, (along, out)) in (103..).zip(outside) {
            placed.push(place(who, ground, at(0, along, out)));
        }
        let mut b = Bodies::new(town, TICK).expect("the bodies");
        for p in placed {
            b.add_body(humanoid(), p).expect("a body");
        }
        b.runner.staying.extend([103, 104, 105].map(id));
        let begun = b.start(vec![(
            id(1),
            Asked {
                body: id(100),
                actor: Actor::Soul(id(100)),
                ask: Ask::Walk {
                    node: floor,
                    point: Some(goal),
                    gait: None,
                },
                fallbacks: Vec::new(),
            },
        )]);
        assert!(begun.iter().all(|(_, r)| r.is_ok()), "{begun:?}");
        let from = b.runner.now;
        let how = loop {
            let ended = b.step(b.runner.now + TICK);
            b.start(Vec::new());
            if let Some((_, how)) = ended.into_iter().find(|(i, _)| *i == id(1)) {
                break how;
            }
            assert!(b.runner.now - from < LONG, "the walk ends");
        };
        let body = |n| b.runner.controller.body(id(n)).expect("a body").pose;
        let (walker, other) = (body(100), body(102));
        let off = sim::spots::to_segment(other.position, end, goal);
        println!(
            "#11875 side {side}: {how:?} after {} ms, {} mm from the goal, the other stands {} mm off the way on",
            (b.runner.now - from) / 1000,
            flat(walker.position, goal) / 1000,
            off / 1000
        );
        assert_eq!(how, Ok(()), "side {side}");
        assert_eq!(walker.frame.node, floor, "side {side}: it is inside");
        assert!(
            off >= two,
            "side {side}: the other stands {} mm off the way on",
            off / 1000
        );
    }
    assert!(seen > 0, "an aisle beside the door");
}
