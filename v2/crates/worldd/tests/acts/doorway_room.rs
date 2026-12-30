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
struct Way {
    nodes: [Id; 2],
    ends: [Vec3; 2],
    off: [Vec3; 2],
}

/// The only way of `kind` between `one` and `other`, with the points off it so many mm away.
fn way(town: &Town, kind: sim::links::Kind, [one, other]: [Id; 2], off: [i64; 2]) -> Way {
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

/// Who stands beside the door inside, on the way the walker takes from there on along the wall, is not sent a step further
/// down that way (#11875): it was cleared of the way through the door only, and the walker, let in, stood before it until
/// its walk ended there, inside its room. It goes where all of the walk passes it.
#[test]
fn i11875_who_stands_on_the_way_on_inside_clears_that_too() {
    let two = 2_000 * replica::kinds::sizes::Size::Standard.radius_mm();
    for side in [1, -1] {
        let (town, nodes) = town_named();
        let [ground, floor] = ["ground", "building/floor-0"].map(|n| nodes[n]);
        let kind = sim::links::Kind::Doorway;
        let d = way(&town, kind, [ground, floor], [4_000, 2_500]);
        let (end, straight) = (d.ends[1], d.off[1]);
        // `along` mm down the wall from the door's end inside, and `into` mm further in.
        let long = flat(end, straight) / 1000;
        let (ux, uz) = (straight.x - end.x, straight.z - end.z);
        let at = |along: i64, into: i64| {
            Vec3::new(
                end.x + (ux * into - uz * along * side) / long,
                end.y,
                end.z + (uz * into + ux * along * side) / long,
            )
        };
        let (idle, goal) = (at(566, 0), at(2_000, 0));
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
        let placed = [place(100, ground, d.off[0]), place(102, floor, idle)];
        let mut b = Bodies::new(town, TICK).expect("the bodies");
        for p in placed {
            b.add_body(humanoid(), p).expect("a body");
        }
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
        let (from, mut least) = (b.runner.now, i64::MAX);
        let how = loop {
            let ended = b.step(b.runner.now + TICK);
            b.start(Vec::new());
            let body = |n| b.runner.controller.body(id(n)).expect("a body").pose;
            let (walker, other) = (body(100), body(102));
            if walker.frame.node == other.frame.node {
                least = least.min(flat(walker.position, other.position));
            }
            if let Some((_, how)) = ended.into_iter().find(|(i, _)| *i == id(1)) {
                break how;
            }
            assert!(b.runner.now - from < LONG, "the walk ends");
        };
        let other = b.runner.controller.body(id(102)).expect("a body").pose;
        let took = (b.runner.now - from) / 1000;
        println!(
            "#11875 side {side}: {how:?} after {took} ms, the other stands {} mm off the door, never nearer than {} mm",
            flat(other.position, end) / 1000,
            least / 1000
        );
        assert_eq!(how, Ok(()), "side {side}");
        // In passing they keep what every walk keeps from one who stands still ([`sim::unstick::APART`], the walk's own room);
        // two bodies' whole room is for where they come to rest, below.
        assert!(
            least >= sim::unstick::APART,
            "side {side}: they came to {} mm",
            least / 1000
        );
        let off = sim::spots::to_segment(other.position, end, goal);
        assert!(
            off >= two,
            "side {side}: it stands {} mm off the way on",
            off / 1000
        );
    }
}
