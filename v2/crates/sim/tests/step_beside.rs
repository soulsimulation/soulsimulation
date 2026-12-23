//! A step within a floor is crossed beside what stands on it (#9127), as a step to the open ground is (#7543): a floor
//! of two heights 120 mm apart, 2.4 m wide, with a pot 0.4 m wide on its step or up to 0.3 m off it on either side. The
//! pot leaves each side of the step in two parts, and both ends of the crossing keep to the same part, the widest.
//! Before, each side took its own first part, so the line could run from one side of the pot to the other, through it.

mod common;

use common::yard::{Thing, anew, crossings, edit, moved, read, standing, told, yard};
use common::{arrived, id, stand, walk};
use replica::kinds::sizes::Size;
use replica::pose::Vec3;
use sim::host::Runner;
use sim::links::{Kind, Link};

const TICK: i64 = 50_000;
const SPEED: i64 = 1_400_000;

/// The floor, its two heights meeting at x = 2 m, with a pot at each of `pots` (x, z).
fn dais(pots: &[[i64; 2]]) -> Thing {
    let pot = |&[x, z]: &[i64; 2]| -> &'static str {
        let y = if x > 2_000 { 3_120 } else { 3_000 };
        format!("[{x}, {z}, 200, 200, 0, {y}, {}]", y + 900).leak()
    };
    let wide = [-1_200, 1_200];
    Thing {
        name: "dais",
        floors: vec![
            (1, 3_000, [0, 2_000], wide),
            (1, 3_120, [2_000, 4_000], wide),
        ],
        solids: pots.iter().map(pot).collect(),
        ..Thing::default()
    }
}

/// The crossing of the step, read with the whole-body room check, and how far to the side (mm) each of its ends lies.
fn step(pots: &[[i64; 2]]) -> (Link, [i64; 2]) {
    let (_, bs) = read(&yard(&[dais(pots)]), Size::Standard, true);
    let mut steps = (bs.iter().flat_map(|b| &b.links))
        .filter(|l| l.kind == Kind::Step && l.nodes[0] == l.nodes[1]);
    let l = steps.next().expect("the step").clone();
    assert!(steps.next().is_none(), "one step");
    let side = [l.line.first(), l.line.last()].map(|p| p.map_or(i64::MAX, |p| p.z / 1_000));
    (l, side)
}

#[test]
fn a_step_within_a_floor_is_crossed_straight_and_beside_a_pot() {
    let (l, side) = step(&[]);
    assert_eq!((told(&l), side), ("open", [0, 0]), "nothing on it");
    for off in [-500, -350, -210, 0, 210, 350, 500] {
        // (where the pots are, where the crossing runs): the middle of the widest part left, never the narrow one.
        for (pots, lane) in [
            (vec![[2_000 + off, 0]], None),
            (vec![[2_000 + off, 300]], Some(-720)),
            (vec![[2_000 + off, -300]], Some(720)),
            (vec![[2_000 + off, 300], [2_000 + off, -700]], Some(1_020)),
        ] {
            let (l, [a, b]) = step(&pots);
            assert_eq!(told(&l), "open", "{pots:?}: {:?}", l.line);
            assert!((a - b).abs() <= 2, "{pots:?}: aslant, {a} to {b}");
            // Two parts as wide as each other: either, both ends in the same.
            let lane = lane.unwrap_or(870 * a.signum());
            assert!((a - lane).abs() <= 20, "{pots:?}: at {a}, not {lane}");
        }
    }
}

/// A pot put down past the step of a running world: a Soul some way off, one waiting at the step's middle and one half
/// way over it all get to the other side, none through the pot; and a restart reads the same crossing.
#[test]
fn a_pot_put_on_a_running_worlds_step_moves_its_crossing_and_cuts_nobody_off() {
    let pot = Thing {
        name: "pot",
        at: [20_000, 0],
        solids: vec!["[0, 0, 200, 200, 0, 0, 900]"],
        ..Thing::default()
    };
    for (what, from, until) in [
        ("some way off", 600, 0),
        ("at the step", 1_660, 0),
        ("half way over", 600, 1_850),
    ] {
        let im = yard(&[dais(&[]), pot.clone()]);
        let (mut t, ids) = common::town_reading(im, b"souls/step-beside/1", true);
        let b = t.buildings.iter().find(|b| b.thing == ids["dais"]);
        let floor = *b.expect("read").floors.keys().next().expect("a floor");
        let (who, mut r) = (id(21), Runner::new(TICK));
        let goal = Vec3::new(3_500_000, 3_120_000, 0);
        let on = stand(&t, who, floor, Vec3::new(from * 1_000, 3_000_000, 0));
        walk(&mut r, &mut t, on, SPEED, floor, goal).expect("planned over the open step");
        let at = |r: &Runner| r.controller.body(who).expect("the body").pose.position;
        while at(&r).x < until * 1_000 {
            r.tick(&mut t).expect("a step of the walk");
        }

        let before = crossings(&t);
        let part = moved(&t, ids["pot"], standing(floor, [2_510, 3_120, 0]));
        edit(&mut t, &part);
        assert_ne!(crossings(&t), before, "{what}: the crossing moves");
        assert_eq!(crossings(&t), crossings(&anew(&t)), "{what}: a restart");

        // The walk under way may end where its way has changed; the next one arrives.
        for again in [false, true] {
            if again && arrived(&r, who).is_none() {
                let body = *r.controller.body(who).expect("the body");
                walk(&mut r, &mut t, body, SPEED, floor, goal)
                    .unwrap_or_else(|e| panic!("{what}: {}: {}", e.name, e.detail));
            }
            for _ in 0..1_000 {
                if r.runs.is_empty() || r.tick(&mut t).is_err() {
                    break;
                }
                let p = at(&r);
                let past = |v: i64, middle: i64| ((v / 1_000 - middle).abs() - 200).max(0);
                let (x, z) = (past(p.x, 2_510), past(p.z, 0));
                assert!(x * x + z * z >= 275 * 275, "{what}: in the pot at {p:?}");
            }
        }
        assert!(
            arrived(&r, who).is_some(),
            "{what}: cut off at {:?}",
            at(&r)
        );
    }
}
