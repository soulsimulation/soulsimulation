//! The never-stuck ladder (Engine v2 N10, #2657) on N2's test world: the eight jam scenes.
//!
//! `cargo test -p sim --release --locked --test unstick -- --include-ignored --nocapture` runs Step 0 (the eight
//! scenes on N7 and N8 as they are, no ladder) and A1 (the same scenes with the ladder), printing how and when each
//! walker's order ends. The walkers run N7's walk skill through the host, and the ladder reaches them through it
//! (T9c #3127).

mod common;

use common::{arrived, dist, id, stand, walk};
use replica::host::Progress;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Quat, Vec3};
use sim::ground::exits;
use sim::ground::{
    HUMAN_RADIUS, Patch, Scene as GroundScene, Solid, Turn as GroundTurn, cut_floor,
};
use sim::host::Runner;
use sim::mover::{Body, Surface};
use sim::unstick::{Ladder, Rung};
use sim::walk::town::Town;
use std::collections::BTreeMap;

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs
/// How long a scene runs before it is called stuck, µs.
const LIMIT: i64 = 60_000_000;

fn town() -> (Town, BTreeMap<String, Id>) {
    common::town(b"souls/unstick-test/1")
}

fn v(x: i64, z: i64) -> Vec3 {
    Vec3::new(x, 0, z)
}

/// One scene: the town, its runner, the walkers' ids, and the orders refused before a step (by name).
struct Scene {
    name: &'static str,
    t: Town,
    c: Runner,
    l: Ladder,
    walkers: Vec<Id>,
    refused: Vec<(Id, &'static str)>,
}

impl Scene {
    fn new(name: &'static str) -> (Scene, BTreeMap<String, Id>) {
        let (t, nodes) = town();
        (
            Scene {
                name,
                t,
                c: Runner::new(TICK),
                l: Ladder::new(),
                walkers: Vec::new(),
                refused: Vec::new(),
            },
            nodes,
        )
    }

    /// A walker `n` on `node` at `from`, going to `goal` on `to`.
    fn walker(&mut self, n: u64, node: Id, from: Vec3, to: Id, goal: Vec3) {
        let b = stand(&self.t, id(n), node, from);
        match walk(&mut self.c, &mut self.t, b, SPEED, to, goal) {
            Ok(legs) => {
                self.l.add(id(n), id(10_000 + n), SPEED, to, goal, legs);
                self.walkers.push(id(n));
            }
            Err(e) => self.refused.push((id(n), e.name)),
        }
    }

    /// A still body `n` with no order to stay: one whose walk to where it stands has ended.
    fn still(&mut self, n: u64, node: Id, at: Vec3) {
        let b = stand(&self.t, id(n), node, at);
        let p = b.pose.position;
        let legs = walk(&mut self.c, &mut self.t, b, SPEED, node, p).expect("a still body");
        self.l.add(id(n), id(10_000 + n), SPEED, node, p, legs);
    }
}

/// The eight jam scenes of #2657's design, each sized so that a walk with no jam ends well inside 20 s.
fn scenes() -> Vec<Scene> {
    let mut out = Vec::new();
    // 1. Head-on in the 0.9 m corridor upstairs (building frame: x -1.9 to 4.1 m, z -0.45 to 0.45 m).
    {
        let (mut s, n) = Scene::new("head-on in the 0.9 m corridor");
        let f1 = n["building/floor-1"];
        s.walker(1, f1, v(-1_000_000, 0), f1, v(3_400_000, 0));
        s.walker(2, f1, v(3_400_000, 0), f1, v(-1_000_000, 0));
        out.push(s);
    }
    // 2. A four-way crossing on the square: five from each side through its middle.
    {
        let (mut s, n) = Scene::new("a four-way crossing");
        let g = n["ground"];
        for k in 0..5i64 {
            let a = -1_600_000 + k * 800_000;
            let o = 6_000_000;
            s.walker(100 + k as u64, g, v(-o, a), g, v(o, a));
            s.walker(110 + k as u64, g, v(o, a), g, v(-o, a));
            s.walker(120 + k as u64, g, v(a, -o), g, v(a, o));
            s.walker(130 + k as u64, g, v(a, o), g, v(a, -o));
        }
        out.push(s);
    }
    // 3. A still body in a doorway: at the 0.9 m door's corridor end, with a walker from the landing to the corridor.
    {
        let (mut s, n) = Scene::new("a still body in a doorway");
        let f1 = n["building/floor-1"];
        let door = narrow_door(&s.t);
        let end =
            s.t.buildings
                .iter()
                .find_map(|b| b.link(door))
                .unwrap()
                .ends;
        let corridor = end
            .iter()
            .flatten()
            .max_by_key(|e| e.middle().x)
            .unwrap()
            .middle();
        s.still(200, f1, corridor);
        s.walker(201, f1, v(-3_000_000, 2_500_000), f1, v(1_500_000, 0));
        out.push(s);
    }
    // 4. Two groups swapping rooms through one door: four each way through the 1.2 m door from the stair hall to the
    //    south room (x = -2 m, z = -3 m).
    {
        let (mut s, n) = Scene::new("two groups swap rooms through one door");
        let f0 = n["building/floor-0"];
        for k in 0..4i64 {
            let z = -4_200_000 + (k % 2) * 1_200_000;
            let dx = 1_000_000 + (k / 2) * 900_000;
            s.walker(
                300 + k as u64,
                f0,
                v(-2_000_000 - dx, z - 600_000 * (k / 2)),
                f0,
                v(-2_000_000 + dx, z),
            );
            s.walker(
                310 + k as u64,
                f0,
                v(-2_000_000 + dx, z),
                f0,
                v(-2_000_000 - dx, z - 600_000 * (k / 2)),
            );
        }
        out.push(s);
    }
    // 5. A body ringed by still bodies: eight at 0.6 m round it on the square, its goal 5 m east.
    {
        let (mut s, n) = Scene::new("a body ringed by still bodies");
        let g = n["ground"];
        let (cx, cz) = (10_000_000, 10_000_000);
        let ring = [
            (600, 0),
            (424, 424),
            (0, 600),
            (-424, 424),
            (-600, 0),
            (-424, -424),
            (0, -600),
            (424, -424),
        ];
        for (k, (dx, dz)) in ring.iter().enumerate() {
            s.still(400 + k as u64, g, v(cx + dx * 1000, cz + dz * 1000));
        }
        s.walker(410, g, v(cx, cz), g, v(cx + 5_000_000, cz));
        out.push(s);
    }
    // 6. Thirty to one point: from a ring 5 m out on the square, all to its middle.
    {
        let (mut s, n) = Scene::new("thirty to one point");
        let g = n["ground"];
        let (cx, cz) = (-10_000_000, 10_000_000);
        // Thirty points on a circle of 5 m, by integer cosines and sines of 12 degree steps (thousandths).
        const C: [(i64, i64); 30] = [
            (1000, 0),
            (978, 208),
            (914, 407),
            (809, 588),
            (669, 743),
            (500, 866),
            (309, 951),
            (105, 995),
            (-105, 995),
            (-309, 951),
            (-500, 866),
            (-669, 743),
            (-809, 588),
            (-914, 407),
            (-978, 208),
            (-1000, 0),
            (-978, -208),
            (-914, -407),
            (-809, -588),
            (-669, -743),
            (-500, -866),
            (-309, -951),
            (-105, -995),
            (105, -995),
            (309, -951),
            (500, -866),
            (669, -743),
            (809, -588),
            (914, -407),
            (978, -208),
        ];
        for (k, (c, sn)) in C.iter().enumerate() {
            s.walker(
                500 + k as u64,
                g,
                v(cx + c * 5_000, cz + sn * 5_000),
                g,
                v(cx, cz),
            );
        }
        out.push(s);
    }
    // 7. An unreachable goal: from the square to the middle of the ring's solid core.
    {
        let (mut s, n) = Scene::new("an unreachable goal");
        let g = n["ground"];
        s.walker(600, g, v(20_000_000, 0), g, v(75_000_000, 0));
        out.push(s);
    }
    // 8. The stair opening onto the narrow door: two from the stair hall to the corridor, two from the corridor down.
    {
        let (mut s, n) = Scene::new("a stair opening onto a narrow door");
        let (f0, f1) = (n["building/floor-0"], n["building/floor-1"]);
        s.walker(700, f0, v(-6_000_000, 2_000_000), f1, v(1_000_000, 0));
        s.walker(701, f0, v(-5_000_000, 2_000_000), f1, v(2_000_000, 0));
        s.walker(710, f1, v(1_500_000, 0), f0, v(-5_500_000, -2_000_000));
        s.walker(711, f1, v(2_500_000, 0), f0, v(-4_500_000, -2_000_000));
        out.push(s);
    }
    out
}

/// The 0.9 m door from the landing to the corridor.
fn narrow_door(t: &Town) -> Id {
    t.buildings
        .iter()
        .flat_map(|b| b.links.iter())
        .find(|l| {
            l.width == 900_000
                && l.door.is_some()
                && l.ends
                    .iter()
                    .flatten()
                    .all(|e| e.floor == l.ends[0].unwrap().floor)
        })
        .expect("the narrow door upstairs")
        .id
}

/// How each walker's order ended: arrived (µs), refused at its start (by name), or still walking at the limit.
#[derive(Debug)]
enum End {
    Arrived(i64),
    Named(i64, String),
    Stuck,
}

/// Runs a scene to its end or [`LIMIT`], with the ladder or without (N7 and N8 as they are).
fn run(s: &mut Scene, ladder: bool) -> (Vec<(Id, End)>, i64) {
    while s.c.now < LIMIT && !s.l.done(&s.c) {
        let r = if ladder {
            s.l.step(&mut s.c, &mut s.t)
        } else {
            s.c.tick(&mut s.t)
        };
        r.unwrap_or_else(|e| panic!("{}: refused: {}: {}", s.name, e.name, e.detail));
    }
    let mut ends: Vec<(Id, End)> = s
        .refused
        .iter()
        .map(|&(w, n)| (w, End::Named(0, n.to_owned())))
        .collect();
    for w in &s.walkers {
        let named = s.l.log.iter().find_map(|r| match r.rung {
            Rung::Ended { name, .. } if r.who == *w => Some(End::Named(r.at, name.to_owned())),
            _ => None,
        });
        // A walk that failed by its own name (none is expected).
        let failed = match s.c.ended.get(w) {
            Some((at, Progress::Failed(n))) => Some(End::Named(*at, n.as_str().to_owned())),
            _ => None,
        };
        ends.push((
            *w,
            arrived(&s.c, *w)
                .map(End::Arrived)
                .or(named)
                .or(failed)
                .unwrap_or(End::Stuck),
        ));
    }
    let last = ends
        .iter()
        .map(|(_, e)| match e {
            End::Arrived(t) | End::Named(t, _) => *t,
            End::Stuck => i64::MAX,
        })
        .max()
        .unwrap_or(0);
    (ends, last)
}

fn report(name: &str, ends: &[(Id, End)], last: i64) -> String {
    let arrived = ends
        .iter()
        .filter(|e| matches!(e.1, End::Arrived(_)))
        .count();
    let named: Vec<&str> = ends
        .iter()
        .filter_map(|e| match &e.1 {
            End::Named(_, n) => Some(n.as_str()),
            _ => None,
        })
        .collect();
    let stuck = ends.iter().filter(|e| matches!(e.1, End::Stuck)).count();
    let when = if last == i64::MAX {
        format!("not ended at {} s", LIMIT / 1_000_000)
    } else {
        format!("ended at {}.{:02} s", last / 1_000_000, last / 10_000 % 100)
    };
    format!(
        "{name}: {when}; {arrived} arrived, {} ended by name {named:?}, {stuck} still walking",
        named.len()
    )
}

/// Step 0: the eight scenes on N7 and N8 as they are.
#[test]
#[ignore = "the Step 0 baseline: run with --include-ignored"]
fn step0_the_eight_scenes_without_the_ladder() {
    for mut s in scenes() {
        let (ends, last) = run(&mut s, false);
        println!("{}", report(s.name, &ends, last));
    }
}

/// A1: the eight scenes with the ladder: each ends within 20 s (the swap within 22 s and the stair onto the narrow door within 24 s, #6263), every walker arrived or
/// ended by name.
#[test]
fn a1_the_eight_scenes_end_within_20_s() {
    for mut s in scenes() {
        let (ends, last) = run(&mut s, true);
        println!("{}", report(s.name, &ends, last));
        for r in &s.l.log {
            println!(
                "    {:>6} ms {} {}{}",
                r.at / 1000,
                r.who.counter(),
                r.rung.name(),
                match &r.rung {
                    Rung::MakeWay { to } => format!(" to {}", to.counter()),
                    Rung::Ended { name, detail } => format!(" {name}: {detail}"),
                    _ => String::new(),
                }
            );
        }
        // The swap's last crossing now waits for make-way instead of landing on a standing body (#6263): 21.3 s. On the
        // stair onto the narrow door, the base landed 711 on 710 (0 mm apart, at 3.75 s); its crossings now wait for
        // a free spot (#6263): 23.45 s. Its walkers now see the bodies crossing the stair and give way to them instead of
        // starting up or down toward them unseen (#6719): 25.6 s.
        let bound = match s.name {
            "two groups swap rooms through one door" => 22_000_000,
            "a stair opening onto a narrow door" => 26_000_000,
            _ => 20_000_000,
        };
        assert!(last <= bound, "{}: ended at {last} us", s.name);
        // 0.132 A2-3: where still bodies are the only way, the world steps them aside and every walker arrives. A
        // still body in a doorway has no way aside on legal ground (its spots are through the door's walls), so it is
        // not moved, as worldd's make-way leaves it (#6196): the walker's order ends by name (A4 below).
        if s.name == "a body ringed by still bodies" {
            assert!(
                ends.iter().all(|(_, e)| matches!(e, End::Arrived(_))),
                "{}: every walker arrives: {ends:?}",
                s.name
            );
        }
    }
}

/// A box from `(x0, z0)` to `(x1, z1)` (µm, the floor's frame), 2 m tall from the floor.
fn solid(x0: i64, z0: i64, x1: i64, z1: i64) -> Solid {
    Solid {
        ring: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]],
        y0: 0,
        y1: 2_000_000,
        loose: false,
        lying: false,
    }
}

/// The floor's patch with `boxes` added: a rebuild, not yet applied.
fn rebuilt(t: &Town, floor: Id, boxes: &[Solid]) -> Patch {
    let mut s = GroundScene::of(&t.tree, floor).expect("the floor's scene");
    s.solids.extend(boxes.iter().cloned());
    cut_floor(&s, HUMAN_RADIUS, GroundTurn::NONE).expect("the new patch")
}

fn body_of(s: &Scene, who: Id) -> &Body {
    s.c.controller.body(who).unwrap()
}

/// A2 and A3 (off-ground): a box dropped on a body standing in the south room. The check names the body before the
/// patch is applied; once it is, the body walks to the nearest legal point at walking speed, recorded, with no jump.
#[test]
fn a2_a3_a_body_on_illegal_ground_is_named_and_walks_out() {
    let (mut s, n) = Scene::new("a box dropped on a body");
    let f0 = n["building/floor-0"];
    s.still(800, f0, v(0, -3_000_000));
    s.walker(
        801,
        f0,
        v(-5_000_000, 3_000_000),
        f0,
        v(-5_000_000, -3_000_000),
    );
    s.l.step(&mut s.c, &mut s.t).expect("a tick");
    let bodies: Vec<(Id, Vec3)> =
        s.c.controller
            .bodies()
            .map(|b| (b.id, b.pose.position))
            .collect();
    let patch = rebuilt(
        &s.t,
        f0,
        &[solid(-600_000, -3_600_000, 600_000, -2_400_000)],
    );
    let found = exits::check(&patch, false, &[], &bodies);
    println!("the check, before the change: {found:?}");
    assert_eq!(found.len(), 1, "one body listed");
    assert_eq!((found[0].body, found[0].why), (id(800), "off-ground"));
    // Not applied yet: the body still stands on the old ground.
    let b = *body_of(&s, id(800));
    let on_old = s.t.surfaces[&f0].place(id(800), b.pose.frame, b.pose.position, Quat::IDENTITY);
    assert!(on_old.is_ok());
    // The rebuild applied, then the last rung.
    s.t.surfaces
        .insert(f0, Surface::new(f0, patch.pieces.clone()));
    let before = b.pose.position;
    s.l.walk_out(&mut s.c, &s.t, id(800)).expect("a walk-out");
    let held = |s: &Scene| s.c.controller.carried(id(800));
    let (mut was, mut ticks, mut largest) = (before, 0, 0);
    while !s.l.done(&s.c) && ticks < 400 {
        s.l.step(&mut s.c, &mut s.t).expect("a tick");
        let p = body_of(&s, id(800)).pose.position;
        let step = dist(was, p);
        largest = largest.max(step);
        assert!(
            step <= SPEED * TICK / 1_000_000 + 1,
            "no jump: {step} um in a tick"
        );
        was = p;
        ticks += 1;
    }
    let w = *body_of(&s, id(800));
    assert!(!held(&s), "walked out");
    let on_new = s.t.surfaces[&f0].place(id(800), w.pose.frame, w.pose.position, Quat::IDENTITY);
    assert!(on_new.is_ok(), "on legal ground");
    let outs: Vec<_> = s.l.log.iter().filter(|r| r.who == id(800)).collect();
    for r in &outs {
        println!(
            "    {} ms body {} {:?}",
            r.at / 1000,
            r.who.counter(),
            r.rung
        );
    }
    assert!(matches!(outs[0].rung, Rung::WalkOut { from, .. } if from == before));
    assert!(matches!(outs[1].rung, Rung::WalkedOut { at } if at == w.pose.position));
    println!(
        "walked {} um out in {} ms; largest move in a tick {} um (its speed allows {} um)",
        dist(before, w.pose.position),
        (outs[1].at - outs[0].at) / 1000,
        largest,
        SPEED * TICK / 1_000_000
    );
}

/// A3 (no way out): boxes across both ways into the north room downstairs. The check names the body standing there,
/// and not the one in the stair hall.
#[test]
fn a3_a_body_in_a_piece_with_no_way_out_is_named() {
    let (mut s, n) = Scene::new("the north room shut in");
    let f0 = n["building/floor-0"];
    s.still(900, f0, v(500_000, 3_000_000));
    s.still(901, f0, v(-5_000_000, 3_000_000));
    let bodies: Vec<(Id, Vec3)> =
        s.c.controller
            .bodies()
            .map(|b| (b.id, b.pose.position))
            .collect();
    let before = exits::check(&rebuilt(&s.t, f0, &[]), false, &[], &bodies);
    assert!(before.is_empty(), "nothing listed before: {before:?}");
    let patch = rebuilt(
        &s.t,
        f0,
        &[
            solid(-1_900_000, 2_000_000, -1_000_000, 4_000_000),
            solid(2_000_000, 2_000_000, 2_900_000, 4_000_000),
        ],
    );
    let found = exits::check(&patch, false, &[], &bodies);
    println!("the check, before the change: {found:?}");
    assert_eq!(found.len(), 1, "one body listed");
    assert_eq!((found[0].body, found[0].why), (id(900), "no-way-out"));
}

/// A4 (as Gene decided for 0.132 A2-3: no Soul is left stuck): a still body with no order to stay is sent
/// `make-way`; a body staying by its own order in the same place is sent nothing and never moved. In the doorway the
/// still body has no way aside on legal ground: every spot across the walker's line is through the door's walls, and
/// the corridor beyond is too narrow for one. It is not moved, as worldd's make-way leaves it (#6196; before, the ladder
/// alone carried it through the wall). It stands where the narrow door lands the walker, and the door's end has no other
/// spot APART from it, so the crossing is held, not landed on it (#6263; before, the staying body was landed on), and
/// either way the walker's order ends by name, naming a next step.
#[test]
fn a4_make_way_steps_aside_only_a_still_body_with_no_order_to_stay() {
    for staying in [false, true] {
        let mut s = scenes().remove(2);
        if staying {
            s.c.stay(id(200));
        }
        let at = body_of(&s, id(200)).pose.position;
        let (ends, last) = run(&mut s, true);
        let name = if staying {
            "staying"
        } else {
            "no order to stay"
        };
        println!("{}", report(name, &ends, last));
        let asked: Vec<Id> =
            s.l.log
                .iter()
                .filter_map(|r| match r.rung {
                    Rung::MakeWay { to } => Some(to),
                    _ => None,
                })
                .collect();
        let stepped: Vec<(Id, Vec3, Vec3)> =
            s.l.log
                .iter()
                .filter_map(|r| match r.rung {
                    Rung::StepAside { body, from, to, .. } => Some((body, from, to)),
                    _ => None,
                })
                .collect();
        assert!(
            stepped.is_empty(),
            "{name}: never stepped aside: {stepped:?}"
        );
        assert_eq!(
            body_of(&s, id(200)).pose.position,
            at,
            "{name}: never moved"
        );
        if staying {
            assert!(asked.is_empty(), "sent nothing: {asked:?}");
        } else {
            // Once on the way up to the door, and once more at the shoulder turn, as it stands beyond it (#11875).
            assert_eq!(asked, vec![id(200); 2], "make-way to the still body");
        }
        assert!(
            matches!(&ends[0].1, End::Named(_, n) if n == "goal-unreachable"),
            "the walker's order ends by name: {:?}",
            ends[0].1
        );
    }
    // Thirty to one point: every make-way goes to a still body (one that has arrived), none to a walker.
    let mut s = scenes().remove(5);
    run(&mut s, true);
    let mut sent = 0;
    for r in &s.l.log {
        if let Rung::MakeWay { to } = r.rung {
            assert!(arrived(&s.c, to).is_some_and(|a| a <= r.at) && !s.c.staying.contains(&to));
            sent += 1;
        }
    }
    println!("thirty to one point: {sent} make-way, each to a body that had arrived");
}

/// E16 (#2787): the shoulder turn never squeezes a walker through a carried load. A crew of two, staying by their own
/// orders, holds a board across the 0.9 m corridor upstairs between the walker and its goal (one of them in reach;
/// the goal is further than CROWDED past it, so the walk is not ended as near as the crowd allows). At 9 s the walker turns
/// its shoulder and the crew, standing still near it, is named to it; the board keeps its whole space all the same.
/// The walker never passes it, never comes within two radii and slack of it, and its order ends `goal-unreachable`
/// at 15 s, naming a next step.
#[test]
fn e16_a_walker_never_squeezes_through_a_carried_board() {
    board_across_the_corridor(false);
}

/// #8776: the same board with its outline, as a world's crew holds it, and a third of its carriers standing on the
/// walker's goal: no point left on its way can be stood on. It is answered the same way: it waits, and its order ends
/// `goal-unreachable` by name at 15 s, short of the board.
#[test]
fn e8776_a_walk_with_no_point_left_to_stand_on_ends_by_name() {
    board_across_the_corridor(true);
}

fn board_across_the_corridor(covered: bool) {
    use replica::encode::Value;
    use replica::host::F_SHOULDER;
    let (mut s, n) = Scene::new("a board held across the 0.9 m corridor");
    let f1 = n["building/floor-1"];
    s.walker(1, f1, v(-1_500_000, 0), f1, v(3_400_000, 0));
    for (k, x) in [(3, 400_000), (4, 1_000_000)] {
        s.still(k, f1, v(x, 0));
        s.c.stay(id(k));
    }
    let y = body_of(&s, id(1)).pose.position.y + 500_000;
    let mut carriers = vec![id(3), id(4)];
    if covered {
        s.still(5, f1, v(3_400_000, 0));
        s.c.stay(id(5));
        carriers.push(id(5));
    }
    let mut board = sim::host::Carried::new(
        id(900),
        f1,
        ([0, 600_000], [0, -600_000]),
        100_000,
        y,
        Vec3::ZERO,
        carriers,
    );
    if covered {
        let (x, z) = (100_000, 600_000);
        board.outline = Some(([[x, z], [x, -z], [-x, -z], [-x, z]], [y, y + 100_000]));
    }
    let points = board.points.clone();
    s.c.carrying(vec![board]);
    let (mut closest, mut furthest, mut named) = (i64::MAX, i64::MIN, None);
    while s.c.now < LIMIT && !s.l.done(&s.c) {
        s.l.step(&mut s.c, &mut s.t)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
        let p = body_of(&s, id(1)).pose.position;
        furthest = furthest.max(p.x);
        for q in &points {
            closest = closest.min(dist(v(p.x, p.z), v(q.x, q.z)));
        }
        if named.is_none()
            && let Some(Value::Array(a)) = s.c.fields.get(&id(1)).and_then(|f| f.get(&F_SHOULDER))
        {
            named = Some(a.clone());
        }
    }
    let rungs: Vec<(i64, &str)> =
        s.l.log
            .iter()
            .filter(|r| r.who == id(1))
            .map(|r| (r.at, r.rung.name()))
            .collect();
    let ended = s.l.log.iter().find_map(|r| match &r.rung {
        Rung::Ended { name, detail } if r.who == id(1) => Some((r.at, *name, detail.clone())),
        _ => None,
    });
    println!(
        "E16 board, its end covered {covered}: rungs {rungs:?}; named at the shoulder turn {named:?}; furthest x \
         {furthest} um, closest to the \
         board {closest} um; ended {ended:?}"
    );
    let shoulder = rungs
        .iter()
        .find(|r| r.1 == "shoulder-turn")
        .expect("a shoulder turn");
    assert!(shoulder.0 >= 9_000_000, "at 9 s: {}", shoulder.0);
    let named = named.expect("the shoulder turn names who it may pass");
    assert!(
        named.contains(&id(3).to_value()),
        "the carrier standing still near it is named: {named:?}"
    );
    assert!(!named.contains(&id(900).to_value()), "never the load");
    let (at, name, detail) = ended.expect("its order ended by name");
    assert_eq!(name, "goal-unreachable");
    assert!(at >= 15_000_000, "at 15 s: {at}");
    assert!(detail.contains("next: "), "names a next step: {detail}");
    // In words its Soul understands: seconds and metres, and what it was on its way to.
    assert!(
        detail.starts_with("you came no nearer for 15 seconds, ")
            && detail.contains(" m short of where you were going; "),
        "plain words: {detail}"
    );
    assert!(furthest < 0, "never past the board: {furthest} um");
    let room = 2 * skills::route::ROOM + skills::route::SLACK;
    assert!(
        closest >= room - 5_000,
        "the board keeps its whole space: {closest} um (two radii and slack {room})"
    );
}

/// #8776: a body beside the ring's solid middle, near its corner, with a standing crew's held board across its way
/// round that corner and a carrier in reach of the corner itself. The far side of the board is open, so its walk to
/// the middle's other side goes round the crew and arrives.
#[test]
fn e8776_a_corner_a_carrier_covers_is_gone_round() {
    use testworld::{RING_MIDDLE, RING_X};
    let corner = [(RING_X + RING_MIDDLE / 2) * 1000, -RING_MIDDLE / 2 * 1000];
    let at = |x: i64, z: i64| v(corner[0] + x, corner[1] + z);
    let (mut s, n) = Scene::new("a corner a carrier covers");
    let g = n["ground"];
    let goal = at(-8_000_000, -1_500_000);
    s.walker(1, g, at(410_000, 636_000), g, goal);
    let crew = [(3, at(2_674_000, 163_000)), (4, at(560_000, 0))];
    for (k, p) in crew {
        let b = stand(&s.t, id(k), g, p);
        s.c.add_body(common::humanoid(), b).expect("a carrier");
        s.c.stay(id(k));
    }
    let (front, back) = (
        [corner[0] + 2_228_000, corner[1] + 129_000],
        [corner[0] + 404_000, corner[1] - 11_000],
    );
    let mut board = sim::host::Carried::new(
        id(900),
        g,
        (front, back),
        19_000,
        0,
        Vec3::ZERO,
        crew.map(|c| id(c.0)).to_vec(),
    );
    board.outline = Some((
        [
            [front[0], front[1] + 19_000],
            [front[0], front[1] - 19_000],
            [back[0], back[1] - 19_000],
            [back[0], back[1] + 19_000],
        ],
        [900_000, 990_000],
    ));
    s.c.carrying(vec![board]);
    let mut east = i64::MIN;
    while s.c.now < LIMIT && !s.l.done(&s.c) {
        s.l.step(&mut s.c, &mut s.t)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
        east = east.max(body_of(&s, id(1)).pose.position.x - corner[0]);
        for (k, c) in crew {
            assert_eq!(body_of(&s, id(k)).pose.position, c, "no carrier is moved");
        }
    }
    let left = dist(body_of(&s, id(1)).pose.position, goal);
    let done = arrived(&s.c, id(1));
    println!(
        "#8776 corner: {east} um east of the corner at most, {left} um from its goal; arrived {done:?}"
    );
    assert!(done.is_some(), "it arrives");
    assert!(east > 2_674_000, "round the crew's far end: {east} um");
    assert!(left <= 300_000, "at its goal: {left} um");
}

/// #8774: a board 2 m by 1.2 m held still across the same corridor. A walker already under it walks out to its goal,
/// though the points that stand for the board lie on every side of it; one beside it is held off as before and never
/// comes under it.
#[test]
fn i8774_a_walker_under_a_held_board_walks_out_and_one_beside_it_is_held_off() {
    for (from, to, out) in [(300_000, 3_400_000, true), (2_500_000, -1_500_000, false)] {
        let (mut s, n) = Scene::new("a board held over the 0.9 m corridor");
        let f1 = n["building/floor-1"];
        s.walker(1, f1, v(from, 0), f1, v(to, 0));
        let y = body_of(&s, id(1)).pose.position.y;
        let (long, wide) = (1_000_000, 600_000);
        let mut board = sim::host::Carried::new(
            id(900),
            f1,
            ([long, 0], [-long, 0]),
            wide,
            y,
            Vec3::ZERO,
            vec![id(3), id(4)],
        );
        let ring = [[long, wide], [long, -wide], [-long, -wide], [-long, wide]];
        board.outline = Some((ring, [y + 900_000, y + 940_000]));
        let points = board.points.clone();
        s.c.carrying(vec![board]);
        let mut closest = i64::MAX;
        while s.c.now < LIMIT && !s.l.done(&s.c) {
            s.l.step(&mut s.c, &mut s.t)
                .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
            let p = body_of(&s, id(1)).pose.position;
            for q in &points {
                closest = closest.min(dist(v(p.x, p.z), v(q.x, q.z)));
            }
        }
        let p = body_of(&s, id(1)).pose.position;
        println!("#8774: from {from} um it ends at {p:?}, {closest} um at the closest");
        if out {
            // A walk is there within that much of its goal.
            let there = skills::route::AT_GOAL;
            assert!((p.x - to).abs() <= there, "it walks out: {p:?}");
        } else {
            let room = 2 * skills::route::ROOM + skills::route::SLACK;
            assert!(closest >= room - 5_000, "{closest} um, room {room}");
        }
    }
}

/// #5711's step back on N2's test world: bodies at rest (none walking), each added to a runner with no skill, on the
/// node named `node_name`.
fn step_back_scene(node_name: &str, still: &[(u64, Vec3)]) -> (Scene, Id) {
    let (mut s, n) = Scene::new("a refused walker steps back");
    let node = n[node_name];
    for &(k, at) in still {
        let b = stand(&s.t, id(k), node, at);
        s.c.add_body(common::humanoid(), b).expect("a body at rest");
    }
    (s, node)
}

/// Ticks `s` until no body in `who` is being carried (at most 4 s), and returns where each stands.
fn landed(s: &mut Scene, who: &[Id]) -> Vec<Vec3> {
    for _ in 0..80 {
        if who.iter().all(|&w| !s.c.controller.carried(w)) {
            break;
        }
        s.l.step(&mut s.c, &mut s.t).expect("a tick");
    }
    who.iter().map(|&w| body_of(s, w).pose.position).collect()
}

/// #5711 (the review's first finding): a walker refused in the 0.9 m corridor upstairs, inside two bodies' room on
/// either side along it, its goal across the wall: the nearest points with room lie across the wall, which the way
/// there must not cross. It stays in the corridor, and a straight walk reaches where it is carried to.
#[test]
fn s5711_a_step_back_never_crosses_a_wall() {
    // The corridor runs x -1.9 to 4.1 m, z -0.45 to 0.45 m in the building's frame.
    let (mut s, f1) = step_back_scene(
        "building/floor-1",
        &[
            (300, v(1_000_000, 0)),
            (301, v(1_300_000, 0)),
            (302, v(400_000, 0)),
        ],
    );
    let w = id(300);
    let b = *body_of(&s, w);
    let from = b.pose.position;
    let goal = v(1_000_000, 2_000_000);
    // What the end-point check alone would allow: across the wall, so the case is one the wall decides.
    let taken = [
        (v(1_300_000, 0), Size::Standard),
        (v(400_000, 0), Size::Standard),
    ];
    let loose = sim::unstick::back_out(&s.t, f1, (from, Size::Standard), goal, &taken, |to| {
        s.t.may_walk_to(&b, to)
    });
    println!("s5711 wall: the end-point check alone gives {loose:?}");
    assert!(
        loose.is_some_and(|p| p.z.abs() >= 450_000),
        "the end point alone would cross the wall: {loose:?}"
    );
    let to =
        s.l.step_back(&mut s.c, &s.t, w, id(10_300), SPEED, goal, None);
    let at = landed(&mut s, &[w])[0];
    println!("s5711 wall: stepped to {to:?}, stands at {at:?}");
    assert!(at.z.abs() < 450_000, "in the corridor: {at:?}");
    match to {
        Some(to) => {
            assert!(s.t.walks_straight(&b, to), "a straight walk reaches {to:?}");
            assert!(
                dist(at, to) <= 20_000,
                "it stands where it was carried: {at:?} {to:?}"
            );
        }
        None => assert_eq!(at, from, "it stays where it stands"),
    }
}

/// #9248: one just off the ground where the stair's queue stands (#9251), with another in its room on the far side:
/// straight back is onto that ground, so it steps to its side instead.
#[test]
fn i9248_a_step_back_keeps_off_the_ground_where_a_stairs_queue_stands() {
    use skills::route::QUEUE_GROUND;
    let (mut s, n) = Scene::new("a step back by the stair's head");
    let f1 = n["building/floor-1"];
    // The stair's head is at x -3.259 m, z 0.
    let head = |z| v(-3_259_000, z);
    let z = (0..100)
        .map(|k| k * 50_000)
        .find(|&z| !s.t.view().in_passage_by(f1, head(z), QUEUE_GROUND))
        .expect("the ground ends");
    s.still(300, f1, head(z));
    s.still(301, f1, head(z + 325_000));
    let b = *body_of(&s, id(300));
    let goal = head(z + 2_000_000);
    let taken = [(head(z + 325_000), Size::Standard)];
    let straight =
        sim::unstick::back_out(&s.t, f1, (head(z), Size::Standard), goal, &taken, |to| {
            s.t.may_walk_to(&b, to)
        })
        .expect("a step back");
    let to =
        s.l.step_back(&mut s.c, &s.t, id(300), id(10_300), SPEED, goal, None)
            .expect("a step");
    println!("#9248 the ground ends at z {z} um; straight back {straight:?}, stepped to {to:?}");
    let queue = |p| s.t.in_passage_by(&b, f1, p, QUEUE_GROUND);
    assert!(queue(straight), "SETUP: straight back is on that ground");
    assert!(!queue(to), "it stepped onto that ground: {to:?}");
    assert!(dist(to, head(z + 325_000)) >= 560_000 - 1_000, "{to:?}");
}

/// #12038: one refused at the blind end of a lane, another in its room on the only way out: it has no step back, and the
/// other steps out instead, by the same rule. Not one with an order to stay, nor a crew's member, nor one at a place of
/// the same thing. In a lane whose walkable middle is a hand wide, where the two stand askew, too: no way 30° from
/// another holds to it.
#[test]
fn i12038_who_stands_on_the_only_way_out_steps_out_instead() {
    let (w, other) = (id(300), id(301));
    let thing = id(9_000);
    let order = (w, id(10_300), SPEED);
    let askew = [v(3_740_000, -55_000), v(3_625_000, 54_000)];
    let straight = [v(3_740_000, 0), v(3_440_000, 0)];
    for (case, half, [end, near]) in [
        ("still", 420, straight),
        ("askew", 400, askew),
        ("stays", 420, straight),
        ("crew", 420, straight),
        ("one thing", 420, straight),
    ] {
        // The lane runs from x -1 m to its end at 4.1 m, `half` mm to either side.
        let (t, n) = walled(&[
            [-1_000, half, 4_100, half + 300],
            [-1_000, -half - 300, 4_100, -half],
            [4_100, -half - 300, 4_400, half + 300],
        ]);
        let mut s = Scene {
            name: "shut in at a lane's end",
            t,
            c: Runner::new(TICK),
            l: Ladder::new(),
            walkers: Vec::new(),
            refused: Vec::new(),
        };
        let g = n["ground"];
        for (who, at) in [(w, end), (other, near)] {
            let b = stand(&s.t, who, g, at);
            s.c.add_body(common::humanoid(), b).expect("a body at rest");
        }
        let mut same = None;
        match case {
            "stays" => drop(s.c.staying.insert(other)),
            "crew" => s.c.crews([other].into()),
            "one thing" => {
                let ask = (sim::spots::Target::new(g, near), id(10_301));
                s.c.asks.insert(other, ask);
                s.c.places_of([(id(10_301), thing)]);
                same = Some(thing);
            }
            _ => {}
        }
        let goal = v(6_000_000, 0);
        let own =
            s.l.step_back(&mut s.c, &s.t, w, id(10_300), SPEED, goal, same);
        assert_eq!(own, None, "{case}: no way out for it");
        if case == "askew" {
            let (b, taken) = (*body_of(&s, other), [(end, Size::Standard)]);
            let near = (b.pose.position, Size::Standard);
            let by_30 = sim::unstick::back_out(&s.t, g, near, end, &taken, |to| {
                s.t.walk_spot(&b, g, to).is_some() && s.t.walks_straight(&b, to)
            });
            assert_eq!(by_30, None, "SETUP: no way 30 degrees apart holds");
        }
        s.l.ask_others(&s.c, order, same);
        let moved = s.l.step_for_others(&mut s.c, &s.t);
        let at = landed(&mut s, &[w, other]);
        println!("#12038 {case}: {moved:?}, they stand at {at:?}");
        assert_eq!(at[0], end, "{case}");
        if !["still", "askew"].contains(&case) {
            assert!(moved.is_empty() && at[1] == near, "{case}: {moved:?}");
            continue;
        }
        assert!(matches!(moved[..], [(who, from, _)] if who == other && from == near));
        assert!(
            dist(at[0], at[1]) >= 560_000 - 1_000,
            "{case}: apart: {at:?}"
        );
        assert!(at[1].x < near.x, "{case}: along it");
    }
}

/// #12038: whoever has no other place steps onto the ground where a stair's queue stands, and never blocks that stair.
/// One stands there with nothing to do, right before the mouth of the passage at the stair's head or in it at its edge;
/// one leaves down the stair, or two, or one comes up, or one each way: all arrive, each at most 5 s later than with
/// nobody standing there.
#[test]
fn i12038_who_stands_on_a_stairs_queue_ground_holds_up_nobody_on_the_stair() {
    let (w, second, other) = (id(300), id(302), id(301));
    // The stair's head is at x -3.259 m, z 0; its passage opens into the room at z 0.9 m.
    let two = [
        (300, v(-3_000_000, 3_000_000)),
        (302, v(-3_000_000, 3_700_000)),
    ];
    let leave = [
        (w, v(-6_000_000, 2_000_000)),
        (second, v(-6_000_000, 800_000)),
    ];
    for (case, down, up) in [
        ("one down", 1, false),
        ("two down", 2, false),
        ("one up", 0, true),
        ("one each way", 1, true),
    ] {
        let mut took: Vec<Vec<i64>> = Vec::new();
        for there in [
            None,
            Some(v(-3_000_000, 1_000_000)),
            Some(v(-2_800_000, 800_000)),
        ] {
            let (mut s, f1) = step_back_scene("building/floor-1", &two);
            let f0 = town().1["building/floor-0"];
            if let Some(at) = there {
                let b = stand(&s.t, other, f1, at);
                let at = b.pose.position;
                assert!(s.t.walk_spot(&b, f1, at).is_some(), "SETUP: it may stand");
                let queue = s.t.in_passage_by(&b, f1, at, skills::route::QUEUE_GROUND);
                assert!(queue, "SETUP: {at:?} is where the stair's queue stands");
                s.c.add_body(common::humanoid(), b).expect("a body at rest");
            }
            for &(who, to) in &leave[..down] {
                let b = *body_of(&s, who);
                let legs = walk(&mut s.c, &mut s.t, b, SPEED, f0, to).expect("a way down");
                s.l.add(who, id(10_400), SPEED, f0, to, legs);
                s.walkers.push(who);
            }
            if up {
                let from = v(-6_000_000, 3_000_000);
                s.walker(1, f0, from, f1, v(-5_000_000, 3_000_000));
            }
            assert!(s.refused.is_empty(), "planned: {:?}", s.refused);
            let (ends, _) = run(&mut s, true);
            let now = there.map(|_| body_of(&s, other).pose.position);
            println!("#12038 {case}, one at {there:?}: {ends:?}, it stands at {now:?}");
            took.push(
                (ends.iter())
                    .map(|(who, e)| match e {
                        End::Arrived(t) => *t,
                        e => panic!("{case}, one at {there:?}: {who:?} {e:?}"),
                    })
                    .collect(),
            );
        }
        for with in &took[1..] {
            for (alone, with) in took[0].iter().zip(with) {
                assert!(with - alone <= 5_000_000, "{case}: {with} us, not {alone}");
            }
        }
    }
}

/// #6376: the ladder's step back reads each body's class from the controller. A medium walker refused 325 mm short
/// of a medium body, its goal beyond it, steps straight back to both medium radii from it (780 mm; two standard bodies'
/// 560 mm left it inside), and stands there.
#[test]
fn s6376_a_medium_walker_steps_back_both_medium_radii_from_a_medium_body() {
    use replica::kinds::sizes::Build;
    let (mut s, n) = Scene::new("a medium walker steps back");
    let g = n["ground"];
    s.t.prepare_classes([Size::Medium])
        .expect("the medium class");
    let medium = Build {
        size: Size::Medium,
        ..Build::STANDARD
    };
    let (w, other) = (id(800), id(801));
    let (from, at_other) = (v(0, 1_325_000), v(0, 1_000_000));
    for (who, at) in [(w, from), (other, at_other)] {
        let b = s.t.surfaces_for(Size::Medium).expect("prepared")[&g]
            .place_built(
                who,
                Frame {
                    node: g,
                    slot: None,
                },
                at,
                Quat::IDENTITY,
                medium,
            )
            .expect("a medium body stands");
        s.c.controller
            .add_built(common::humanoid(), b, medium)
            .expect("a body at rest");
    }
    let to =
        s.l.step_back(&mut s.c, &s.t, w, id(10_800), SPEED, v(0, 0), None);
    let at = landed(&mut s, &[w])[0];
    println!("s6376: stepped back to {to:?}, stands at {at:?}");
    assert_eq!(
        to,
        Some(v(0, 1_825_000)),
        "straight back, the least step to 780 mm"
    );
    assert!(dist(at, at_other) >= 780_000, "both medium radii: {at:?}");
}

/// #5711 (the review's second finding): two walkers refused one tick apart in one crowd land at least both radii
/// from each other and from every body at rest: the second keeps its room from where the first lands, not from where
/// the first is on its way. The crowd stands on a 0.5 m grid; the first walker heads a lane down the grid's middle
/// whose only room is 1.3 m along it; the second stands beside the lane.
#[test]
fn s5711_two_refusals_one_tick_apart_land_apart() {
    let room = 2 * HUMAN_RADIUS * 1000;
    let (a, b) = (id(700), id(701));
    let (from_a, from_b) = (v(0, 0), v(-500_000, -500_000));
    let open = [
        (0, 0),
        (0, -500),
        (0, -1000),
        (0, -1500),
        (0, -2000),
        (500, -1500),
        (500, -2000),
        (-500, -1500),
        (-500, -2000),
        (-500, -500),
    ];
    let mut crowd = Vec::new();
    for x in (-1500..=1500).step_by(500) {
        for z in (-3000..=1000).step_by(500) {
            if !open.contains(&(x, z)) {
                crowd.push((600 + crowd.len() as u64, v(x * 1000, z * 1000)));
            }
        }
    }
    let mut bodies = crowd.clone();
    bodies.push((700, from_a));
    bodies.push((701, from_b));
    let (mut s, g) = step_back_scene("ground", &bodies);
    let to_a =
        s.l.step_back(&mut s.c, &s.t, a, id(10_700), SPEED, v(0, 500_000), None);
    s.l.step(&mut s.c, &mut s.t).expect("a tick");
    let goal_b = v(-500_000, 0);
    // What the second would get with the first counted where it stands one tick into its carry (the rule before the
    // review): computed, to show the case is one the first walker's landing decides.
    let bb = *body_of(&s, b);
    let mid = body_of(&s, a).pose.position;
    let mut taken: Vec<(Vec3, Size)> = crowd.iter().map(|&(_, p)| (p, Size::Standard)).collect();
    taken.push((mid, Size::Standard));
    let loose = sim::unstick::back_out(&s.t, g, (from_b, Size::Standard), goal_b, &taken, |to| {
        s.t.may_walk_to(&bb, to) && s.t.walks_straight(&bb, to)
    });
    let to_b =
        s.l.step_back(&mut s.c, &s.t, b, id(10_701), SPEED, goal_b, None);
    let at = landed(&mut s, &[a, b]);
    println!(
        "s5711 two: first {to_a:?} (one tick in at {mid:?}); second {to_b:?}, counted mid-way {loose:?}; land {at:?}"
    );
    let to_a = to_a.expect("the first steps back");
    assert!(dist(from_a, to_a) >= 1_200_000, "a long carry: {to_a:?}");
    assert!(
        loose.is_some_and(|p| dist(p, to_a) < room),
        "counted mid-way, the second would land in the first's room: {loose:?} {to_a:?}"
    );
    assert!(to_b.is_some(), "the second steps back");
    assert!(dist(at[0], at[1]) >= room - 20_000, "apart: {at:?}");
    for &(_, c) in &crowd {
        for p in &at {
            assert!(dist(*p, c) >= room - 20_000, "{p:?} from {c:?}");
        }
    }
}

/// #5711: no room is kept from a crew's member or from a walk to a place of the same thing (#5605's exemptions), and a
/// crew's member is not stepped back; the same walker with neither steps back.
#[test]
fn s5711_crew_and_one_thing_keep_no_room() {
    let bodies = [(500, v(0, 0)), (510, v(0, -325_000))];
    let goal = v(0, 0);
    let (w, other) = (id(510), id(500));
    let thing = id(9_000);
    let back = |s: &mut Scene, thing| {
        s.l.step_back(&mut s.c, &s.t, w, id(10_510), SPEED, goal, thing)
    };
    // Neither: it steps back.
    let (mut s, _) = step_back_scene("ground", &bodies);
    assert!(back(&mut s, None).is_some(), "it steps back");
    // The other walks to a place of the walker's thing: no room is kept from it.
    let (mut s, g) = step_back_scene("ground", &bodies);
    s.c.asks
        .insert(other, (sim::spots::Target::new(g, goal), id(10_500)));
    s.c.places_of([(id(10_500), thing)]);
    assert_eq!(back(&mut s, Some(thing)), None, "one thing");
    // The other is a crew's member: no room is kept from it.
    let (mut s, _) = step_back_scene("ground", &bodies);
    s.c.crews([other].into());
    assert_eq!(back(&mut s, None), None, "the other in a crew");
    // The walker is a crew's member: it is not stepped back.
    let (mut s, _) = step_back_scene("ground", &bodies);
    s.c.crews([w].into());
    assert_eq!(back(&mut s, None), None, "the walker in a crew");
    assert!(s.l.log.is_empty(), "nothing recorded");
}

/// #7557's review: a walk ends after stepping back from the same body at rest ([`skills::route::BACKS`]) at once only
/// near its goal, where the crowd may end it short; farther out only after `BACKS_FAR`, past the ladder's end. A still body (no order to stay) stands in the 0.9 m corridor upstairs; a
/// walker comes along it toward a goal at the far end, more than `CROWDED` past where the two meet. Its walk is not
/// ended short by stepping back: the ladder's make-way gets its turn (the still body is asked to make way). Sent to
/// a point within `CROWDED` of the still body, the same walker ends short there, as near as the crowd allows.
#[test]
fn s7557_stepping_back_ends_a_walk_only_near_its_goal() {
    use replica::host::F_SHORT;
    for (name, goal) in [("far", 3_400_000), ("near", 1_400_000)] {
        let (mut s, n) = Scene::new("a still body in the 0.9 m corridor");
        let f1 = n["building/floor-1"];
        s.still(200, f1, v(600_000, 0));
        s.walker(201, f1, v(-1_000_000, 0), f1, v(goal, 0));
        assert!(s.refused.is_empty(), "{name}: planned: {:?}", s.refused);
        run(&mut s, true);
        let asked: Vec<Id> =
            s.l.log
                .iter()
                .filter_map(|r| match r.rung {
                    Rung::MakeWay { to } => Some(to),
                    _ => None,
                })
                .collect();
        let short =
            s.c.fields
                .get(&id(201))
                .is_some_and(|f| f.contains_key(&F_SHORT));
        let at = body_of(&s, id(201)).pose.position;
        println!(
            "#7557 {name}: ended {:?}, short {short}, make-way to {asked:?}, at ({}, {}) mm",
            s.c.ended.get(&id(201)),
            at.x / 1000,
            at.z / 1000
        );
        if name == "far" {
            assert!(
                !short,
                "{name}: not ended short more than 3 m from its goal by stepping back"
            );
            assert!(asked.contains(&id(200)), "{name}: make-way gets its turn");
        } else {
            assert!(short, "{name}: ended short beside the still body");
        }
    }
}

/// #11875: a door with a doorstep, its floor a hand's height above the ground outside, lies level, as one without does: a
/// body steps over it. The stair does not.
#[test]
fn i11875_a_door_with_a_doorstep_lies_level_and_a_stair_does_not() {
    use sim::unstick::Unstick;
    for step in [0, 100] {
        let hall = common::hall(&[(0, 900)]);
        let floor = r#""floors": [{"level": 0, "y": 0,"#;
        assert!(hall.contains(floor), "the hall's floor");
        let raised = hall.replace(
            floor,
            &floor.replace(r#""y": 0"#, &format!(r#""y": {step}"#)),
        );
        let (t, _) = common::town_of(import_eden::load(&raised).unwrap(), b"souls/unstick-test/1");
        let doors: Vec<_> = t.buildings.iter().flat_map(|b| b.links.iter()).collect();
        assert!(!doors.is_empty(), "{step} mm: the hall's door");
        for l in doors {
            let [Some(a), Some(b)] = l.ends else {
                panic!("{step} mm: both ends known: {:?}", l.ends);
            };
            let seen = t.seen_from(a.floor, a.middle(), b.floor).unwrap();
            assert_eq!((seen.y - b.middle().y).abs(), step * 1000, "{:?}", l.ends);
            assert!(t.level(l.id), "{step} mm: a doorstep is no climb");
        }
    }
    let (t, _) = town();
    assert!(t.level(narrow_door(&t)), "a door upstairs");
    let stairs = t.buildings.iter().flat_map(|b| b.links.iter());
    let stairs: Vec<_> = stairs
        .filter(|l| l.kind == sim::links::Kind::Stairs)
        .collect();
    assert!(!stairs.is_empty(), "the stair");
    for l in stairs {
        assert!(!t.level(l.id), "a flight climbs: {:?}", l.ends);
    }
}

/// #9251: the place beyond the stair is full: one stands at the walker's goal upstairs, by the stair's head, and six
/// round them, all by their own order. The walk never counts as arrived where it shuts the stair, and it does not go on
/// for good either: its order ends, as near as the crowd allows or by a name that says why, and the walker is off the
/// stair. (An order the ladder ends by name ends where its walker stands, which may be in the way: #9193.)
#[test]
fn i9251_a_walk_to_a_full_place_beyond_the_stair_ends() {
    for far in [1_600_000, 1_800_000, 2_000_000, 2_300_000] {
        let (mut s, n) = Scene::new("a full place beyond the stair");
        let (f0, f1) = (n["building/floor-0"], n["building/floor-1"]);
        // The stair's head is at x -3.259 m, z 0.
        let goal = v(-3_259_000, far);
        let round = [
            (0, 0),
            (600, 0),
            (-600, 0),
            (300, 520),
            (-300, 520),
            (300, -520),
            (-300, -520),
        ];
        for (k, (dx, dz)) in round.into_iter().enumerate() {
            let at = Vec3::new(goal.x + dx * 1000, 0, goal.z + dz * 1000);
            s.still(800 + k as u64, f1, at);
            s.c.stay(id(800 + k as u64));
        }
        s.walker(1, f0, v(-6_000_000, 2_000_000), f1, goal);
        assert!(s.refused.is_empty(), "planned: {:?}", s.refused);
        let (ends, last) = run(&mut s, true);
        let b = *body_of(&s, id(1));
        let p = b.pose.position;
        let shuts = s.t.view().in_passage(sim::walk::node_of(&b), p);
        println!(
            "#9251 goal {} mm from the stair: {:?}, at ({}, {}, {}) mm, in the way {shuts}",
            far / 1000,
            ends[0].1,
            p.x / 1000,
            p.y / 1000,
            p.z / 1000
        );
        assert!(!matches!(ends[0].1, End::Stuck), "its order ends");
        assert!(last <= 25_000_000, "it ends at {last} us");
        assert!(p.y > 2_900_000, "off the stair, upstairs: {p:?}");
        if matches!(ends[0].1, End::Arrived(_)) {
            assert!(!shuts, "done where it shuts the stair: {p:?}");
        }
    }
}

/// #9251: eight Souls are sent to one point 1.5 m inside a door, on the ground where a queue for it stands. They are
/// meant to stand there: each order ends as the crowd round the point lets it, as before, none by name, and none in the
/// door's way for having come through it.
#[test]
fn i9251_eight_sent_to_one_point_by_a_door_all_end() {
    // The front door's inner end is at x -5 m, z -5.559 m; an inner door's at x -2.441 m, z 3 m.
    let front = v(-5_000_000, -4_059_000);
    for (what, goal, outside, bound) in [
        ("inside the front door", front, false, 16_000_000),
        ("in through the front door", front, true, 21_000_000),
        (
            "by an inner door",
            v(-3_941_000, 3_000_000),
            false,
            6_000_000,
        ),
    ] {
        let (mut s, n) = Scene::new("eight sent to one point");
        let (g, f0) = (n["ground"], n["building/floor-0"]);
        for k in 0..8 {
            let (col, row) = (k % 4 * 800_000, k / 4 * 800_000);
            let (node, at) = if outside {
                (g, v(-70_000_000 + col, -5_000_000 - row))
            } else {
                (f0, v(-6_000_000 + col, 1_500_000 + row))
            };
            s.walker(1 + k as u64, node, at, f0, goal);
        }
        assert!(s.refused.is_empty(), "planned: {:?}", s.refused);
        let (ends, last) = run(&mut s, true);
        println!("{}", report(what, &ends, last));
        assert!(
            ends.iter().all(|(_, e)| matches!(e, End::Arrived(_))),
            "{what}: {ends:?}"
        );
        assert!(last <= bound, "{what}: the last ends at {last} us");
    }
}

/// #9251: every free point of a landing lies in the stair's way: others stand on all the clear ground by their own
/// order. A walk to a taken place there may not end in the way, and does not go on for good: its order ends by name.
#[test]
fn i9251_with_no_clear_ground_beyond_the_stair_the_order_ends_by_name() {
    let (mut s, n) = Scene::new("no clear ground beyond the stair");
    let (f0, f1) = (n["building/floor-0"], n["building/floor-1"]);
    let goal = v(-3_259_000, 1_600_000);
    let mut stand_there = 0;
    for x in -8..=2 {
        for z in -15..=9 {
            let at = Vec3::new(goal.x + x * 570_000, 0, goal.z + z * 570_000);
            let frame = Frame {
                node: f1,
                slot: None,
            };
            let ground = s.t.surfaces[&f1].place(id(800), frame, at, Quat::IDENTITY);
            if ground.is_ok() && !s.t.view().in_passage(f1, at) {
                s.still(800 + stand_there, f1, at);
                s.c.stay(id(800 + stand_there));
                stand_there += 1;
            }
        }
    }
    s.walker(1, f0, v(-6_000_000, 2_000_000), f1, goal);
    let (ends, last) = run(&mut s, true);
    println!("{stand_there} stand there; {}", report(s.name, &ends, last));
    assert!(
        matches!(&ends[0].1, End::Named(_, name) if name == "goal-unreachable"),
        "its order ends by name: {ends:?}"
    );
    assert!(last <= 25_000_000, "it ends at {last} us");
}

/// #9344: who closes a walk's way is said only of a walk that has stood still for 3 s, and of nobody behind a wall. A
/// body stays in the 0.9 m corridor upstairs before a walker's goal: it is named once the walker has made no progress
/// that long, never before; one with a wall put up before it is not. (One who walks ahead within a metre:
/// `i9344_a_walk_cut_short_while_it_walks_blames_nobody`, in worldd's acts.)
#[test]
fn i9344_a_body_closes_the_way_only_of_a_walk_that_stands_still_before_it() {
    let (mut s, n) = Scene::new("a body stays in the corridor");
    let f1 = n["building/floor-1"];
    s.still(200, f1, v(600_000, 0));
    s.c.stay(id(200));
    s.walker(1, f1, v(-1_000_000, 0), f1, v(3_400_000, 0));
    let stays = body_of(&s, id(200)).pose.position;
    let (mut near, mut named) = (None, None);
    while s.c.now < LIMIT && named.is_none() {
        s.l.step(&mut s.c, &mut s.t).expect("a tick");
        if dist(body_of(&s, id(1)).pose.position, stays) < 1_000_000 {
            near.get_or_insert(s.c.now);
        }
        named = s.l.closers(&s.c, &s.t, id(1)).map(|by| (s.c.now, by));
    }
    println!("#9344 in the corridor: near at {near:?} us, named {named:?}");
    let (at, by) = named.expect("named before its walk ends");
    let near = near.expect("it comes near the body");
    assert_eq!(by.iter().map(|b| b.0).collect::<Vec<_>>(), [id(200)]);
    assert!(at - near >= 2_000_000, "never of a walk that still gains");
    // Another stands there in its place, 0.7 m from the walker, with no wall between the two and then with one.
    let p = body_of(&s, id(1)).pose.position;
    assert!(s.c.controller.remove(id(200)));
    s.still(202, f1, v(p.x + 700_000, 0));
    let by = s.l.closers(&s.c, &s.t, id(1)).expect("it stands still");
    assert_eq!(by.iter().map(|b| b.0).collect::<Vec<_>>(), [id(202)]);
    let mid = p.x + 350_000;
    // From the floor up, which lies a storey high in the building's frame.
    let wall = Solid {
        y0: p.y,
        y1: p.y + 2_000_000,
        ..solid(mid - 10_000, -450_000, mid + 10_000, 450_000)
    };
    let patch = rebuilt(&s.t, f1, &[wall]);
    s.t.surfaces.insert(f1, Surface::new(f1, patch.pieces));
    assert_eq!(
        s.l.closers(&s.c, &s.t, id(1)),
        Some(Vec::new()),
        "nobody behind a wall is blamed"
    );
}

/// Flat open ground from -32 m to 32 m both ways (squares of 16 m) with walls 0.3 m thick on it, 1.8 m high, each from
/// (x, z) to (x, z), mm.
fn walled(walls: &[[i64; 4]]) -> (Town, BTreeMap<String, Id>) {
    let flat = |bytes: usize| format!("{}AA==", "A".repeat(bytes / 3 * 4)); // zeros, one over a multiple of 3
    let (heights, classes) = (flat(17 * 17 * 4), flat(16 * 16));
    let tiles: Vec<String> = (0..16)
        .map(|k| (k % 4 - 2, k / 4 - 2))
        .map(|(x, z)| {
            format!(r#"{{"tx": {x}, "tz": {z}, "heights": "{heights}", "classes": "{classes}"}}"#)
        })
        .collect();
    let solids: Vec<String> = walls
        .iter()
        .map(|&[a, b, c, d]| {
            let (x, z, half, deep) = ((a + c) / 2, (b + d) / 2, (c - a) / 2, (d - b) / 2);
            format!("[{x}, {z}, {half}, {deep}, 0, 0, 1800, 1, 0]")
        })
        .collect();
    let text = format!(
        r#"{{"format": "souls/import-eden/1",
          "kinds": [{{"ref": "core-fence@1", "hash": "ff", "name": "core:fence", "form": "point"}}],
          "things": [{{"id": "e_fence", "def": "core-fence@1", "ref": "core-fence@1", "parent": null, "pose": [0, 0, 0, 0],
            "world": [0, 0, 0, 0], "scale_ppm": 1000000, "solids": [{}]}}],
          "doors": [], "places": [], "bake": {{}}, "byRef": {{}}, "ground": {{"tileM": 16, "tiles": [{}]}}}}"#,
        solids.join(", "),
        tiles.join(", ")
    );
    let im = import_eden::load(&text).expect("the walled ground loads");
    common::town_of(im, b"souls/unstick-walled/1")
}

/// One who stands at the closed end of a winding lane, 36 m long, and is sent to the other side of its end wall walks
/// the whole way, though no corner of the lane is nearer that place than the first: its order used to end
/// `goal-unreachable` after 45 s, at full walking speed.
#[test]
fn a_walk_a_long_way_round_is_walked_to_its_end() {
    let (west, east, end, far) = (-24_000, -20_000, 12_000, -24_000);
    let mut walls = vec![
        [west - 300, end, east + 300, end + 300],
        [west - 300, far, west, end],
        [east, far, east + 300, end],
    ];
    // Across the lane every 3 m, open 1.2 m wide at its one side and its other in turn.
    walls.extend((1..12).map(|k| {
        let (a, b) = [(west + 1_200, east), (west, east - 1_200)][(k % 2) as usize];
        [a, end - k * 3_000, b, end - k * 3_000 + 300]
    }));
    let (t, n) = walled(&walls);
    let mut s = Scene {
        name: "a long way round",
        t,
        c: Runner::new(TICK),
        l: Ladder::new(),
        walkers: Vec::new(),
        refused: Vec::new(),
    };
    let g = n["ground"];
    let to = v(-22_000_000, 13_500_000);
    s.walker(950, g, v(-22_000_000, 10_500_000), g, to);
    assert_eq!(s.refused, Vec::new());
    let (mut walked, mut was) = (0, body_of(&s, id(950)).pose.position);
    while !s.l.done(&s.c) && s.c.now < 120_000_000 {
        s.l.step(&mut s.c, &mut s.t).expect("a tick");
        let p = body_of(&s, id(950)).pose.position;
        (walked, was) = (walked + dist(was, p), p);
    }
    let log = &s.l.log;
    println!(
        "walked {} mm in {} ms: {log:?}",
        walked / 1000,
        s.c.now / 1000
    );
    assert!(arrived(&s.c, id(950)).is_some(), "it arrives");
    assert!(log.is_empty(), "never taken for one who is stuck");
    assert!(walked > 70_000_000, "a long way round: {walked} µm");
}

/// #9142: a walk to the other side of a wall goes along it first, down a lane too narrow to pass anybody in. Who stands
/// there was led out of the straight line to the walk's end, half a metre on down the same lane, and the walk was given up
/// before it. It is led clear of the stretch the walk is on, and the walk goes on.
#[test]
fn i9142_who_stands_on_the_way_round_a_corner_steps_aside() {
    let (t, n) = walled(&[
        [-3_000, -300, 2_600, 0],
        [-3_000, 900, 600, 1_200],
        [1_400, 900, 2_600, 1_200],
        [-3_300, -300, -3_000, 1_200],
    ]);
    let mut s = Scene {
        name: "on the way round a corner",
        t,
        c: Runner::new(TICK),
        l: Ladder::new(),
        walkers: Vec::new(),
        refused: Vec::new(),
    };
    let (g, who, still) = (n["ground"], id(960), id(961));
    s.still(961, g, v(1_000_000, 450_000));
    s.walker(960, g, v(-1_500_000, 450_000), g, v(-1_500_000, -2_000_000));
    assert_eq!(s.refused, Vec::new());
    let (mut stood, mut at) = (None, body_of(&s, who).pose.position);
    while !s.l.done(&s.c) && s.c.now < 60_000_000 {
        s.l.step(&mut s.c, &mut s.t).expect("a tick");
        let here = body_of(&s, who).pose.position;
        if here == at && here.z > 0 {
            stood = Some(here);
        }
        at = here;
    }
    let (ms, log) = (s.c.now / 1000, &s.l.log);
    println!("{ms} ms, stood at {stood:?}, ends at {at:?}: {log:?}");
    let steps = |rung: &Rung| matches!(rung, Rung::StepAside { body, .. } if *body == still);
    assert!(log.iter().any(|r| steps(&r.rung)), "it steps aside");
    assert!(arrived(&s.c, who).is_some(), "the walk arrives");
}

/// #12038: fifty stand crowded, each inside of others, and all their walks end in one tick. Those asked to step for
/// another look two a tick, by their ids, so no tick bears all of it; those at the edge step, and the same crowd steps
/// the same way twice.
#[test]
fn i12038_many_asked_in_one_tick_look_one_after_another() {
    let ran = || {
        let (t, n) = walled(&[]);
        let mut s = Scene {
            name: "fifty crowded",
            t,
            c: Runner::new(TICK),
            l: Ladder::new(),
            walkers: Vec::new(),
            refused: Vec::new(),
        };
        let all: Vec<Id> = (500..549).map(id).collect();
        for (k, &who) in (0i64..).zip(&all) {
            let at = v((k % 7 - 3) * 450_000, (k / 7 - 3) * 450_000);
            let b = stand(&s.t, who, n["ground"], at);
            s.c.add_body(common::humanoid(), b).expect("a body at rest");
        }
        for &who in &all {
            s.l.ask_others(&s.c, (who, id(10_300), SPEED), None);
        }
        // Who began a step, in which tick (a step the guard cuts short is recorded once more).
        let mut stepped: Vec<(u32, Id)> = Vec::new();
        for tick in 0..400 {
            let (was, before) = (s.l.log.len(), stepped.len());
            s.l.step(&mut s.c, &mut s.t).expect("a tick");
            for r in &s.l.log[was..] {
                if let Rung::StepAside { body, .. } = r.rung
                    && stepped.iter().all(|&(_, who)| who != body)
                {
                    stepped.push((tick, body));
                }
            }
            assert!(stepped.len() - before <= 2, "tick {tick}: {stepped:?}");
        }
        let at = landed(&mut s, &all);
        (stepped, at)
    };
    let (stepped, at) = ran();
    let within = |at: &[Vec3]| {
        let near = |i: usize, j: usize| dist(at[i], at[j]) < 540_000;
        (0..at.len())
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .filter(|&(i, j)| near(i, j))
            .count()
    };
    let last = stepped.last().map(|s| s.0);
    println!(
        "#12038 fifty: {} step, the last in tick {last:?}; {} pairs too near after",
        stepped.len(),
        within(&at)
    );
    assert!(
        stepped.len() >= 24,
        "all round the edge have a way: {stepped:?}"
    );
    assert_eq!(ran(), (stepped, at), "the same twice");
}
