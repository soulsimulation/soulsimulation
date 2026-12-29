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

/// The doorway from the open ground into the test building: its end on the ground and its end on the floor, and a point
/// 4 m and 2.5 m straight off each.
struct Door {
    ground: Id,
    floor: Id,
    ends: [Vec3; 2],
    off: [Vec3; 2],
}

fn door(town: &Town, ground: Id, floor: Id) -> Door {
    let on = |e: &Option<sim::links::End>, n: Id| e.is_some_and(|e| e.floor == n);
    let link = (town.buildings.iter())
        .flat_map(|b| b.links.iter())
        .find(|l| {
            l.kind == sim::links::Kind::Doorway
                && l.ends.iter().any(|e| on(e, ground))
                && l.ends.iter().any(|e| on(e, floor))
        })
        .expect("a way in");
    let end = |n: Id| {
        let e = link.ends.iter().flatten().find(|e| e.floor == n);
        e.expect("an end").middle()
    };
    let (out, inside) = (end(ground), end(floor));
    let from = |n: Id, p: Vec3, to: Id| town.seen_from(n, p, to).expect("one world");
    // Straight on from `b`, away from `a`, by `mm`.
    let on = |a: Vec3, b: Vec3, mm: i64| {
        let d = flat(a, b) / 1000;
        Vec3::new(b.x + (b.x - a.x) * mm / d, b.y, b.z + (b.z - a.z) * mm / d)
    };
    Door {
        ground,
        floor,
        ends: [out, inside],
        off: [
            on(from(floor, inside, ground), out, 4_000),
            on(from(ground, out, floor), inside, 2_500),
        ],
    }
}

fn flat(p: Vec3, q: Vec3) -> i64 {
    (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt() as i64
}

/// Where who walks starts, on which side of the door, with an idle body at the door's end on each side of `idle`: how
/// the walk to the other side ended, and after how long.
fn through(outward: bool, idle: [bool; 2]) -> (Result<(), String>, i64) {
    let (town, nodes) = town_named();
    let d = door(&town, nodes["ground"], nodes["building/floor-0"]);
    let nodes = [d.ground, d.floor];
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
    let (from, to) = if outward { (1, 0) } else { (0, 1) };
    let mut placed = vec![place(100, from, d.off[from])];
    placed.extend(
        [0, 1]
            .into_iter()
            .filter(|&side| idle[side])
            .map(|side| place(101 + side as u64, side, d.ends[side])),
    );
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
                node: nodes[to],
                point: Some(d.off[to]),
                gait: None,
            },
            fallbacks: Vec::new(),
        },
    )]);
    assert!(begun.iter().all(|(_, r)| r.is_ok()), "{begun:?}");
    let from = b.runner.now;
    loop {
        let ended = b.step(b.runner.now + TICK);
        b.start(Vec::new());
        let took = b.runner.now - from;
        if let Some((_, how)) = ended.into_iter().find(|(i, _)| *i == id(1)) {
            return (how, took);
        }
        assert!(took < LONG, "the walk ends");
    }
}

#[test]
fn i11875_who_stands_idle_at_a_doorway_makes_room() {
    for outward in [true, false] {
        for idle in [[false, false], [true, false], [false, true], [true, true]] {
            let (how, took) = through(outward, idle);
            println!(
                "#11875 {}, somebody outside {}, inside {}: {how:?} after {} ms",
                if outward { "out" } else { "in" },
                idle[0],
                idle[1],
                took / 1000
            );
            assert_eq!(how, Ok(()), "outward {outward}, idle {idle:?}");
        }
    }
}
