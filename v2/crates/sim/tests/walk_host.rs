//! Engine v2 T9b (#3120): N7's walk through the host. The walk skill (`skills::route`) touches the world only through
//! `Host`; the world answers through K13a's host (`sim::host`, run by its `Runner`, T9c #3127), and the controller is
//! the body's one mover: it steps the walk's inputs and carries the body across each link. On N2's test world, the
//! walker of N7's A3 walks from the south room of the ground floor to the north-east room upstairs, through three shut
//! doors (one narrow, taken in turns) and the stair; and two walkers head-on on the open ground pass apart, kept apart
//! by `Ask::Near`.

mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;

use replica::effects::{Actor, Cause, Change, Refusal};
use replica::encode::{Name, Value};
use replica::host::{Answer, Ask, F_WAITING};
use replica::ids::{Id, Minter, Scope};
use replica::pose::{Frame, Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::{parse_kinds, parse_world, show};
use sim::host::{Geometry, Run, Runner, step};
use sim::links::DOOR_OPENED;
use sim::mover::Body;
use sim::walk::town::Town;
use sim::walk::{World, node_of};
use skills::route::Leg;

const SPEED: i64 = 1_400_000;
const TICK: Micros = 50_000;

fn id(n: u64) -> Id {
    common::id(n)
}

fn name(t: &str) -> Name {
    Name::new(t).unwrap()
}

fn town() -> (Town, BTreeMap<String, Id>) {
    common::town(b"souls/walk-host-test/1")
}

/// An empty tree, for a skill stepped with no world.
fn empty() -> Tree {
    let kinds = parse_kinds(include_str!(
        "../../replica/fixtures/world-model/kinds.diag"
    ))
    .unwrap();
    let draft = parse_world(
        &kinds,
        "{1: [], 2: {}, 3: [{1: 1, 2: \"souls:place\"}], 4: []}",
    )
    .unwrap();
    Tree::load(&draft).unwrap().0
}

/// A world of walkers run a tick at a time through the host.
struct Walk {
    town: Town,
    runner: Runner,
    /// The fewest µm between two walkers on one node, over the run.
    nearest: i64,
    /// Every waiting mark a walker set on its own body: who, and the value.
    marked: Vec<(Id, Value)>,
}

impl Walk {
    fn new(town: Town) -> Walk {
        Walk {
            town,
            runner: Runner::new(TICK),
            nearest: i64::MAX,
            marked: Vec::new(),
        }
    }

    /// A walker standing at `at` on `node`, walking to `goal` on `to`: its legs planned by the world for the intent.
    fn add(&mut self, who: Id, node: Id, at: Vec3, to: Id, goal: Vec3) -> Vec<Leg> {
        let body: Body = self.town.surfaces[&node]
            .place(who, Frame { node, slot: None }, at, Quat::IDENTITY)
            .unwrap();
        common::walk(&mut self.runner, &mut self.town, body, SPEED, to, goal)
            .unwrap()
            .into_iter()
            .map(|l| Leg {
                to: l.to,
                link: l.link,
            })
            .collect()
    }

    /// A tick of a world with its ladder.
    fn step_in(&mut self, ladder: &mut sim::unstick::Ladder) {
        ladder
            .step(&mut self.runner, &mut self.town)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
        self.measure();
    }

    fn tick(&mut self) {
        let was: BTreeMap<Id, Option<Value>> = self
            .runner
            .fields
            .iter()
            .map(|(k, f)| (*k, f.get(&F_WAITING).cloned()))
            .collect();
        self.runner
            .tick(&mut self.town)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
        // Each waiting mark a walker's own entry set.
        for (who, f) in &self.runner.fields {
            if let Some(now) = f.get(&F_WAITING)
                && was.get(who).and_then(|v| v.as_ref()) != Some(now)
            {
                self.marked.push((*who, now.clone()));
            }
        }
        self.measure();
    }

    /// How near two walkers on one node are now.
    fn measure(&mut self) {
        let bodies: Vec<&Body> = self.runner.controller.bodies().collect();
        for (i, a) in bodies.iter().enumerate() {
            for b in &bodies[i + 1..] {
                if node_of(a) == node_of(b) {
                    let (p, q) = (a.pose.position, b.pose.position);
                    let d = (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt()
                        as i64;
                    self.nearest = self.nearest.min(d);
                }
            }
        }
    }

    fn run(&mut self, ticks: u64) {
        for _ in 0..ticks {
            if self.runner.runs.is_empty() {
                break;
            }
            self.tick();
        }
    }

    /// When each walker's run ended, and how.
    fn ended(&self) -> BTreeMap<Id, (Micros, String)> {
        self.runner
            .ended
            .iter()
            .map(|(k, (at, p))| (*k, (*at, format!("{p:?}"))))
            .collect()
    }
}

/// A2: N7's A3 walk through the host. The walker arrives upstairs; each shut door on its way is opened by the world,
/// once, the walker as the acting Soul; the controller carried it across every link.
#[test]
fn a2_the_walk_skill_through_the_host_crosses_three_shut_doors_and_the_stair() {
    let (t, nodes) = town();
    let (f0, f1) = (nodes["building/floor-0"], nodes["building/floor-1"]);
    let goal = {
        let h = t.tree.handle(nodes["building/r1d"]).unwrap();
        t.tree.node(h).unwrap().place().unwrap().position
    };
    let mut w = Walk::new(t);
    let me = id(1);
    let legs = w.add(me, f0, Vec3::new(0, 0, -3_000_000), f1, goal);
    println!("legs:");
    for l in &legs {
        println!(
            "  to ({}, {}, {}) mm{}",
            l.to.x / 1000,
            l.to.y / 1000,
            l.to.z / 1000,
            l.link
                .map(|k| format!(", then cross {}", show(k)))
                .unwrap_or_default()
        );
    }
    w.run(4_000);
    let (at, how) = w.ended().get(&me).cloned().expect("the walk ends");
    let b = *w.runner.controller.body(me).unwrap();
    let p = b.pose.position;
    println!(
        "ended {how} at {} ms ({} ticks), at ({}, {}, {}) mm on {}",
        at / 1000,
        at / TICK,
        p.x / 1000,
        p.y / 1000,
        p.z / 1000,
        show(node_of(&b))
    );
    assert_eq!(how, "Done");
    assert_eq!(node_of(&b), f1, "upstairs");
    let t = &w.town;
    let mut opened = Vec::new();
    for e in &t.doors.stream {
        let ev = &e.events.as_ref().unwrap()[0];
        let link = replica::effects::read_id(&ev.fields[&1]).unwrap();
        println!(
            "  #{} at {} us: {} on door {} of link {}, cause {:?}, actor {:?}",
            e.envelope.sequence,
            e.envelope.at,
            ev.name.as_str(),
            show(e.envelope.node),
            show(link),
            e.envelope.cause,
            e.envelope.actor
        );
        assert_eq!(ev.name.as_str(), DOOR_OPENED);
        assert_eq!(e.envelope.cause, Cause::World, "the world opens it");
        assert_eq!(e.envelope.actor, Actor::Soul(me), "for the walker");
        opened.push(link);
    }
    let doors: Vec<Id> = legs
        .iter()
        .filter_map(|l| l.link)
        .filter(|k| {
            t.buildings
                .iter()
                .any(|b| b.link(*k).is_some_and(|l| l.door.is_some()))
        })
        .collect();
    assert_eq!(
        opened, doors,
        "one opening per shut door, in the order crossed"
    );
    assert_eq!(opened.len(), 3);
    // A3: the narrow door is taken in turns through fields. The walker marked itself waiting on its own body, and the
    // link's owner let it in by the link's field, read through the host.
    let narrow: Vec<Id> = legs
        .iter()
        .filter_map(|l| l.link)
        .filter(|k| t.read_link(*k).is_some())
        .collect();
    println!(
        "narrow links {:?}; marks set {}, first {:?}",
        narrow.iter().map(|k| show(*k)).collect::<Vec<_>>(),
        w.marked.len(),
        w.marked.first()
    );
    assert_eq!(
        narrow.len(),
        2,
        "the stair and the narrow door are taken in turns"
    );
    assert!(
        w.marked
            .iter()
            .any(|(who, v)| *who == me && matches!(v, Value::Array(a) if a.len() == 2))
    );
    assert!(
        w.marked
            .last()
            .is_some_and(|(_, v)| *v == Value::Array(Vec::new())),
        "the mark is cleared when it crosses"
    );
    for k in &narrow {
        let l = t.buildings.iter().find_map(|b| b.link(*k)).unwrap();
        let timeline = &t.turns.as_ref().unwrap().state(l).unwrap().timeline;
        println!("{}'s timeline: {timeline:?}", show(*k));
        assert!(
            timeline
                .iter()
                .any(|e| matches!(e, sim::links::turns::Turn::Grant { who, .. } if *who == me)),
            "its owner let the walker in"
        );
    }
}

/// A1 (keeping apart): two walkers head-on along one line on the open ground pass apart; each sees the other only
/// through `Ask::Near`.
#[test]
fn a1_two_walkers_head_on_pass_apart_through_ask_near() {
    let (t, nodes) = town();
    let ground = nodes["ground"];
    let mut w = Walk::new(t);
    let (a, b) = (id(1), id(2));
    let (west, east) = (
        Vec3::new(-40_000_000, 0, 30_000_000),
        Vec3::new(-30_000_000, 0, 30_000_000),
    );
    w.add(a, ground, west, ground, east);
    w.add(b, ground, east, ground, west);
    w.run(400);
    let ended = w.ended();
    println!("ended: {ended:?}; nearest {} mm", w.nearest / 1000);
    assert_eq!(ended.len(), 2, "both arrive");
    assert!(ended.values().all(|(_, h)| h == "Done"));
    assert!(
        w.nearest >= 420_000,
        "they pass apart: nearest {} µm",
        w.nearest
    );
}

/// A skill cannot move its own body into another frame by an entry: `reparent-outside-controller`, beside
/// `motion-outside-controller` (B1's known limit), and nothing is staged.
#[test]
fn a_reparent_of_its_own_body_is_refused() {
    use replica::host::{Host, Progress, Skill};
    use replica::pose::{Pose, Support};
    use std::rc::Rc;
    type Said = Rc<RefCell<Option<Result<(), &'static str>>>>;
    struct Hop(Said);
    impl Skill for Hop {
        fn shape(&self) -> replica::bodies::SkillShape {
            replica::bodies::SkillShape {
                name: name("test:hop"),
                claims: Vec::new(),
                blocks: Vec::new(),
                cancelled_by: Vec::new(),
            }
        }
        fn step(&mut self, host: &mut dyn Host) -> Progress {
            let me = host.body();
            let frame = |n| Frame {
                node: id(n),
                slot: None,
            };
            let pose = Pose {
                frame: frame(3),
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            };
            let r = host.emit(
                vec![Change::Reparent {
                    node: me,
                    from: frame(2),
                    pose,
                }],
                None,
            );
            *self.0.borrow_mut() = Some(r.map_err(|e: Refusal| e.name));
            Progress::Done
        }
    }
    let said: Said = Rc::default();
    let mut runs = vec![Run {
        body: id(9),
        driver: 1,
        skill: Box::new(Hop(said.clone())),
    }];
    struct Nowhere;
    impl Geometry for Nowhere {
        fn ask(&self, _: Id, _: &Ask) -> Option<Answer> {
            None
        }
    }
    let staged = step(
        &empty(),
        &Nowhere,
        0,
        1,
        &mut Minter::new(Scope([1; 16])),
        &mut runs,
    );
    println!("reparent own body: {:?}", said.borrow());
    assert_eq!(*said.borrow(), Some(Err("reparent-outside-controller")));
    assert!(staged.emits.is_empty());
}

/// #3168: a new walk never takes the route the world gave a walk before it (`F_ROUTE` goes when a run starts), and a
/// crossing asked far from the link's near end is refused, the body unmoved, instead of carried there in a straight
/// line.
#[test]
fn a_new_walk_drops_the_old_route_and_a_crossing_is_not_asked_from_afar() {
    use sim::host::Links;
    use sim::walk::World;
    let (t, nodes) = town();
    let (ground, f0) = (nodes["ground"], nodes["building/floor-0"]);
    let mut w = Walk::new(t);
    let me = id(1);
    let (west, east) = (
        Vec3::new(-40_000_000, 0, 30_000_000),
        Vec3::new(-30_000_000, 0, 30_000_000),
    );
    w.add(me, ground, west, ground, west);
    w.run(10);
    // The world gave that walk a route into the building: through a doorway from the open ground.
    let body = *w.runner.controller.body(me).unwrap();
    let inside = w.town.plan(&body, f0, Vec3::new(0, 0, -3_000_000)).unwrap();
    let link = inside
        .iter()
        .find_map(|l| l.link)
        .expect("a doorway on the way in");
    w.runner.route(me, &inside);
    // A new walk east on the open ground: the old route goes, and it walks its own legs.
    common::walk(&mut w.runner, &mut w.town, body, SPEED, ground, east).unwrap();
    assert!(
        !w.runner.fields[&me].contains_key(&replica::host::F_ROUTE),
        "the old route is gone"
    );
    w.run(400);
    let b = *w.runner.controller.body(me).unwrap();
    assert_eq!(w.ended()[&me].1, "Done");
    assert!(
        common::dist(b.pose.position, east) < 500_000,
        "it walked east"
    );
    // A crossing of the doorway asked from 10 m east of the walk's start: refused, and nothing carries the body.
    let r = w.town.track(&b, link, SPEED, w.runner.now + TICK);
    assert_eq!(r.map(|_| ()).unwrap_err().name, "link-not-here");
}

/// #4215 (keeping apart, the hard rule): a walker whose line runs through a body standing still never steps into
/// its space (0.3 m between them, two personal radii); it goes around and arrives. The push alone lets it creep
/// through at a tenth of its speed.
#[test]
fn a_walker_never_steps_into_a_standing_body() {
    let (t, nodes) = town();
    let ground = nodes["ground"];
    let mut w = Walk::new(t);
    let (a, b) = (id(1), id(2));
    let (west, mid, east) = (
        Vec3::new(-40_000_000, 0, 30_000_000),
        Vec3::new(-35_000_000, 0, 30_000_000),
        Vec3::new(-30_000_000, 0, 30_000_000),
    );
    let standing: Body = w.town.surfaces[&ground]
        .place(
            b,
            Frame {
                node: ground,
                slot: None,
            },
            mid,
            Quat::IDENTITY,
        )
        .unwrap();
    w.runner.add_body(common::humanoid(), standing).unwrap();
    w.add(a, ground, west, ground, east);
    w.run(600);
    let ended = w.ended();
    println!("ended: {ended:?}; nearest {} mm", w.nearest / 1000);
    assert!(
        w.nearest >= 300_000,
        "it never steps into the standing body's space: nearest {} µm",
        w.nearest
    );
    assert_eq!(
        ended.get(&a).map(|(_, h)| h.as_str()),
        Some("Done"),
        "it goes around and arrives"
    );
}

impl Walk {
    /// A body standing at `at` on `node`, with no walk.
    fn stand(&mut self, who: Id, node: Id, at: Vec3) {
        let body: Body = self.town.surfaces[&node]
            .place(who, Frame { node, slot: None }, at, Quat::IDENTITY)
            .unwrap();
        self.runner.add_body(common::humanoid(), body).unwrap();
    }
}

/// A2-2: five bodies standing in a row across a walker's line on the open square, 0.35 m apart, so no body fits
/// between them: the walker finds a way round the row, never steps into a body's space, and arrives.
#[test]
fn a_walker_goes_round_a_row_of_standing_bodies() {
    let (t, nodes) = town();
    let ground = nodes["ground"];
    let mut w = Walk::new(t);
    let (west, mid, east) = (
        Vec3::new(-40_000_000, 0, 30_000_000),
        Vec3::new(-35_000_000, 0, 30_000_000),
        Vec3::new(-30_000_000, 0, 30_000_000),
    );
    for k in -2..=2i64 {
        w.stand(
            id((12 + k) as u64),
            ground,
            Vec3::new(mid.x, 0, mid.z + k * 350_000),
        );
    }
    w.add(id(1), ground, west, ground, east);
    w.run(600);
    let ended = w.ended();
    println!("ended: {ended:?}; nearest {} mm", w.nearest / 1000);
    assert!(
        w.nearest >= 300_000,
        "never into a body's space: nearest {} µm",
        w.nearest
    );
    let (at, how) = ended.get(&id(1)).cloned().expect("the walk ends");
    assert_eq!(how, "Done", "it goes round the row and arrives");
    assert!(
        at <= 12_000_000,
        "within 12 s (10 m at 1.4 m/s is 7 s): {at} µs"
    );
}

/// #7456: a walker boxed in between two rows of standing bodies, the crowded doorway's arrived walkers as #7384's
/// spacing left them: two ahead of it 559 mm apart (less than two spaces), so it cannot pass between them, and a row
/// behind. No straight way round clears them; it goes in two legs, sideways and through the 798 mm opening beside it,
/// never into a body's space, and arrives.
#[test]
fn a_walker_boxed_in_between_two_rows_goes_out_through_an_opening() {
    let (t, nodes) = town();
    let ground = nodes["ground"];
    let mut w = Walk::new(t);
    let at = |x: i64, z: i64| Vec3::new(-35_000_000 + x * 1000, 0, 30_000_000 + z * 1000);
    // Behind it: three; ahead: three, the two nearest 559 mm apart and the opening beside them 798 mm. Offsets in mm
    // from the walker, its goal 5 m on.
    for (k, (x, z)) in [
        (429, 519),
        (-190, 562),
        (-908, 558),
        (307, -147),
        (-250, -195),
        (-1048, -168),
    ]
    .into_iter()
    .enumerate()
    {
        w.stand(id(20 + k as u64), ground, at(x, z));
    }
    w.add(id(1), ground, at(0, 0), ground, at(-834, -4930));
    w.run(600);
    let ended = w.ended();
    println!("ended: {ended:?}; nearest {} mm", w.nearest / 1000);
    assert!(
        w.nearest >= 315_000,
        "never into a body's space (two radii and slack): nearest {} µm",
        w.nearest
    );
    let (at, how) = ended.get(&id(1)).cloned().expect("the walk ends");
    assert_eq!(how, "Done", "it goes out through the opening and arrives");
    assert!(at <= 15_000_000, "within 15 s: {at} µs");
}

/// A2-2: bodies standing in a row beside a doorway's mouth, across the line a walker takes to it from the open ground:
/// the walker goes round them, crosses, never steps into their space, and arrives in the room.
#[test]
fn a_walker_goes_round_a_body_standing_beside_a_doorway() {
    let (t, nodes) = town();
    let (ground, f0) = (nodes["ground"], nodes["building/floor-0"]);
    let h = t.tree.handle(nodes["door-building-front"]).unwrap();
    let door = replica::effects::read_id(
        t.tree
            .node(h)
            .unwrap()
            .fields()
            .get(&import_eden::F_DOORWAY)
            .unwrap(),
    )
    .unwrap();
    let b = t.buildings.iter().find(|b| b.link(door).is_some()).unwrap();
    let l = b.link(door).unwrap();
    let (out, inn, lo, li) = match (l.ends[0], l.ends[1]) {
        (Some(e0), Some(e1)) if e0.floor == t.ground => (e0, e1, l.line[0], l.line[1]),
        (Some(e0), Some(e1)) => (e1, e0, l.line[1], l.line[0]),
        _ => panic!("two ends"),
    };
    // Outwards on the ground, and inwards on the floor, along the doorway's line.
    let (wo, wi) = (b.place.point(lo).unwrap(), b.place.point(li).unwrap());
    let unit = |a: Vec3, b: Vec3| {
        let l = common::dist(Vec3::new(a.x, 0, a.z), Vec3::new(b.x, 0, b.z));
        [(b.x - a.x) * 1000 / l, (b.z - a.z) * 1000 / l]
    };
    let o = unit(wi, wo);
    let mouth = out.middle();
    let from = Vec3::new(mouth.x + o[0] * 4_000, mouth.y, mouth.z + o[1] * 4_000);
    let i = unit(lo, li);
    let inside = inn.middle();
    let goal = Vec3::new(inside.x + i[0] * 3_000, inside.y, inside.z + i[1] * 3_000);
    // Three standing in a row across the walker's line, 0.6 m out from the mouth, 0.35 m apart, the middle one
    // 0.15 m to one side of the line.
    let mut w = Walk::new(t);
    for k in -1..=1i64 {
        let side = 150 + k * 350;
        let at = Vec3::new(
            mouth.x + o[0] * 600 - o[1] * side,
            mouth.y,
            mouth.z + o[1] * 600 + o[0] * side,
        );
        w.stand(id((21 + k) as u64), ground, at);
    }
    let legs = w.add(id(1), ground, from, f0, goal);
    assert_eq!(
        legs[0].link,
        Some(door),
        "its first leg crosses the front doorway"
    );
    w.run(800);
    let ended = w.ended();
    let me = *w.runner.controller.body(id(1)).unwrap();
    println!(
        "ended: {ended:?}; nearest {} mm; on {}",
        w.nearest / 1000,
        show(node_of(&me))
    );
    assert!(
        w.nearest >= 300_000,
        "never into a body's space: nearest {} µm",
        w.nearest
    );
    let (at, how) = ended.get(&id(1)).cloned().expect("the walk ends");
    assert_eq!(how, "Done", "it goes round them, crosses and arrives");
    assert_eq!(node_of(&me), f0, "in the building");
    assert!(at <= 15_000_000, "within 15 s: {at} µs");
}

/// 0.133 A2-4: a crowded wide doorway is taken in turns. Six walkers go in through the front doorway (2.4 m, not
/// narrow) while six come out: its mouth crowds, so each walker marks itself waiting for it and its owner lets them
/// through a direction at a time. All twelve arrive, none ever in another's space.
#[test]
fn a_crowded_wide_doorway_is_taken_in_turns() {
    let (t, nodes) = town();
    let (ground, f0) = (nodes["ground"], nodes["building/floor-0"]);
    let h = t.tree.handle(nodes["door-building-front"]).unwrap();
    let door = replica::effects::read_id(
        t.tree
            .node(h)
            .unwrap()
            .fields()
            .get(&import_eden::F_DOORWAY)
            .unwrap(),
    )
    .unwrap();
    let b = t.buildings.iter().find(|b| b.link(door).is_some()).unwrap();
    let l = b.link(door).unwrap().clone();
    assert!(!sim::links::turns::narrow(&l), "a wide doorway");
    let (out, inn, lo, li) = match (l.ends[0], l.ends[1]) {
        (Some(e0), Some(e1)) if e0.floor == t.ground => (e0, e1, l.line[0], l.line[1]),
        (Some(e0), Some(e1)) => (e1, e0, l.line[1], l.line[0]),
        _ => panic!("two ends"),
    };
    let (wo, wi) = (b.place.point(lo).unwrap(), b.place.point(li).unwrap());
    let unit = |a: Vec3, b: Vec3| {
        let l = common::dist(Vec3::new(a.x, 0, a.z), Vec3::new(b.x, 0, b.z));
        [(b.x - a.x) * 1000 / l, (b.z - a.z) * 1000 / l]
    };
    let (o, i) = (unit(wi, wo), unit(lo, li));
    // Two rows of three, 0.7 m apart, 1.5 m and 2.2 m out from each mouth.
    let spot = |m: Vec3, d: [i64; 2], k: i64| {
        let (along, across) = (1_500 + (k / 3) * 700, (k % 3 - 1) * 700);
        Vec3::new(
            m.x + d[0] * along - d[1] * across,
            m.y,
            m.z + d[1] * along + d[0] * across,
        )
    };
    let (mo, mi) = (out.middle(), inn.middle());
    let mut w = Walk::new(t);
    for k in 0..6i64 {
        w.add(
            id(30 + k as u64),
            ground,
            spot(mo, o, k),
            f0,
            spot(mi, i, (k + 3) % 6),
        );
        w.add(
            id(40 + k as u64),
            f0,
            spot(mi, i, k),
            ground,
            spot(mo, o, (k + 3) % 6),
        );
    }
    // Each tick: the grants its owner made while it was taken in turns, and the walkers carried through it, each with
    // whether its crossing began while the doorway was taken in turns.
    let into = |who: Id| u8::from(who >= id(40));
    let mut grants = std::collections::BTreeSet::new();
    let mut began: BTreeMap<Id, bool> = BTreeMap::new();
    let mut both = 0;
    for _ in 0..1_200 {
        if w.runner.runs.is_empty() {
            break;
        }
        w.tick();
        let st = w.town.turns.as_ref().and_then(|x| x.state(&l)).cloned();
        if let Some(st) = &st {
            for e in &st.timeline {
                if let sim::links::turns::Turn::Grant { at, who, end } = *e {
                    grants.insert((at, who, end));
                }
            }
        }
        let crossing: Vec<Id> = w
            .runner
            .controller
            .bodies()
            .filter(|b| w.runner.controller.carrying(b.id) == Some(door))
            .map(|b| b.id)
            .collect();
        began.retain(|k, _| crossing.contains(k));
        for &k in &crossing {
            began.entry(k).or_insert(st.is_some());
        }
        // One direction at a time: never two let in on its turns going opposite ways inside it together.
        let dirs: std::collections::BTreeSet<u8> = began
            .iter()
            .filter(|(_, turns)| **turns)
            .map(|(k, _)| into(*k))
            .collect();
        if dirs.len() > 1 {
            both += 1;
        }
    }
    let ended = w.ended();
    let done = ended.values().filter(|(_, h)| h == "Done").count();
    let ends: std::collections::BTreeSet<u8> = grants.iter().map(|g| g.2).collect();
    println!(
        "A2-4 doorway: {} grants, from ends {ends:?}; ticks with both directions inside on its turns {both}",
        grants.len()
    );
    assert!(grants.len() >= 2, "turns were granted: {grants:?}");
    assert_eq!(ends.len(), 2, "each way had its turn");
    assert_eq!(both, 0, "one direction held at a time");
    let marked = w.marked.iter().any(|(_, v)| match v {
        Value::Array(a) => a.first().and_then(|x| replica::effects::read_id(x).ok()) == Some(door),
        _ => false,
    });
    let last = ended.values().map(|(at, _)| *at).max().unwrap_or(0);
    println!(
        "A2-4 doorway: {done} of 12 done by {} ms; marked waiting for it {marked}; nearest {} mm",
        last / 1000,
        w.nearest / 1000
    );
    assert!(
        marked,
        "a walker marked itself waiting for the crowded wide doorway"
    );
    assert_eq!(done, 12, "all twelve arrive");
    assert!(
        w.nearest >= 300_000,
        "never into a body's space: nearest {} µm",
        w.nearest
    );
}

/// A walker among bodies that stand still, by the walk an order takes or by the one that takes a place in a shape
/// (`Route::spot_within`), which keeps both bodies' room at rest from everybody on its way.
fn walk_as(w: &mut Walk, place: bool, node: Id, from: Vec3, to: Vec3) {
    if !place {
        w.add(id(1), node, from, node, to);
        return;
    }
    let body: Body = w.town.surfaces[&node]
        .place(id(1), Frame { node, slot: None }, from, Quat::IDENTITY)
        .unwrap();
    let legs = w.town.plan(&body, node, to).unwrap();
    let mut route = skills::route::Route::sent(SPEED, TICK);
    route.spot_within = skills::route::ON_SPOT;
    route.legs = (legs.iter())
        .map(|l| Leg {
            to: l.to,
            link: l.link,
        })
        .collect();
    w.runner
        .add(common::humanoid(), body, Box::new(route))
        .unwrap();
}

/// The points of the test world's house in its own axes, on the ground: its corner is 8 m along and 6 m out.
fn by_the_house(t: &Town, nodes: &BTreeMap<String, Id>) -> impl Fn(i64, i64) -> Vec3 + use<> {
    let h = t.tree.handle(nodes["building"]).unwrap();
    let place = t.tree.node(h).unwrap().place().unwrap();
    move |x, z| {
        let p = place.orientation.rotate(Vec3::new(x, 0, z)).unwrap();
        Vec3::new(place.position.x + p.x, 0, place.position.z + p.z)
    }
}

/// One walk past the corner of the test world's house, both ways: how long from coming near the first of the bodies
/// that stand there to being past them all, ticks; how it ended; and the nearest it came to one, µm.
struct Past {
    back: bool,
    took: Option<u64>,
    how: Option<String>,
    nearest: i64,
}

/// Walks past the corner, one way and the other. Bodies stand still where a line from the corner leads on past the
/// nearest point to it of a walker's way, `offs` mm beyond that point. `leaves`: the first of them walks off, across
/// the way round it, once the walker has been near it for so many ticks.
fn past_the_corner(place: bool, offs: &[i64], leaves: Option<u64>) -> [Past; 2] {
    const M: i64 = 1_000_000;
    let (t, nodes) = town();
    let ground = nodes["ground"];
    let at = by_the_house(&t, &nodes);
    let (one, other, corner) = (at(11 * M, 0), at(2 * M, 9 * M), at(8 * M, 6 * M));
    // Alone, it passes the corner as near as the ground lets it.
    let mut alone = Walk::new(t);
    walk_as(&mut alone, place, ground, one, other);
    let mut near = one;
    while !alone.runner.runs.is_empty() {
        alone.tick();
        let p = alone.runner.controller.body(id(1)).unwrap().pose.position;
        if common::dist(p, corner) < common::dist(near, corner) {
            near = p;
        }
    }
    let l = common::dist(near, corner).max(1);
    let out = |mm: i64| {
        Vec3::new(
            near.x + (near.x - corner.x) * mm * 1000 / l,
            0,
            near.z + (near.z - corner.z) * mm * 1000 / l,
        )
    };
    let room = if place { 560_000 } else { 300_000 };
    [(one, other), (other, one)].map(|(from, to)| {
        let mut w = Walk::new(town().0);
        for (k, off) in offs.iter().enumerate() {
            println!("BODY {} {} {}", k + 2, out(*off).x / 1000, out(*off).z / 1000);
            w.stand(id(2 + k as u64), ground, out(*off));
        }
        walk_as(&mut w, place, ground, from, to);
        // Near: within a step or two of a body's room. Past: nearer the goal than each body is, and clear of it.
        let (mut met, mut past, mut n) = (None, None, 0u64);
        while w.runner.running(id(1)) && n < 700 {
            w.tick();
            n += 1;
            let p = w.runner.controller.body(id(1)).unwrap().pose.position;
            let stood = || offs.iter().map(|off| out(*off));
            if stood().any(|h| common::dist(p, h) <= room + 160_000) {
                met = met.or(Some(n));
            }
            if met.is_some()
                && stood().all(|h| {
                    common::dist(p, to) + room < common::dist(h, to) && common::dist(p, h) > room
                })
            {
                past = past.or(Some(n));
            }
            if leaves.is_some_and(|k| met == Some(n.saturating_sub(k))) {
                let body = *w.runner.controller.body(id(2)).unwrap();
                common::walk(&mut w.runner, &mut w.town, body, SPEED, ground, out(4_000)).unwrap();
            }
        }
        let p = Past {
            back: from == other,
            took: met.zip(past).map(|(a, b)| b.saturating_sub(a)),
            how: w.ended().get(&id(1)).map(|(_, h)| h.clone()),
            nearest: w.nearest,
        };
        println!(
            "I9252 place {place} offs {offs:?} leaves {leaves:?} back {}: took {:?} ticks, ended {:?} at {n}, nearest {} mm",
            p.back,
            p.took,
            p.how,
            p.nearest / 1000
        );
        p
    })
}

/// #9252: a body stands still off the corner of a house, so near it that a walker keeping to the wall cannot pass
/// between them, and nobody moves it. Every shortest way round the corner leads through that gap, from wherever it is
/// asked for, while the ground beyond the body is open. The walker goes round the body, in both directions, by either
/// walk, and is past it within 4 s of coming near it.
#[test]
fn i9252_a_walker_goes_round_a_body_that_closes_the_way_at_a_corner() {
    let mut late = Vec::new();
    for (place, off) in [(false, 100), (false, 250), (true, 250), (true, 450)] {
        let room = if place { 560_000 } else { 300_000 };
        for p in past_the_corner(place, &[off], None) {
            if p.nearest < room || p.how.as_deref() != Some("Done") || p.took.is_none_or(|t| t > 80)
            {
                late.push((place, off, p.back, p.took, p.how, p.nearest));
            }
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// #9252: two bodies and three stand side by side there, no walker fitting between them: it goes round them all.
#[test]
fn i9252_a_walker_goes_round_bodies_side_by_side() {
    let mut late = Vec::new();
    for place in [false, true] {
        for offs in [&[250, 650][..], &[250, 650, 1050]] {
            for p in past_the_corner(place, offs, None) {
                if p.how.as_deref() != Some("Done") {
                    late.push((place, offs, p.back, p.took, p.how, p.nearest));
                }
            }
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// #9252: the body walks off across the way round it while the walker goes round: neither comes inside the other's
/// room for walkers, and the walk ends at its goal.
#[test]
fn i9252_the_body_it_goes_round_walks_off() {
    let mut late = Vec::new();
    for place in [false, true] {
        for leaves in [2, 8, 14, 20, 26, 32, 38] {
            for p in past_the_corner(place, &[250], Some(leaves)) {
                if p.nearest < 300_000 || p.how.as_deref() != Some("Done") {
                    late.push((place, leaves, p.back, p.took, p.how, p.nearest));
                }
            }
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// #9252: a walker along a wall, and a body at rest beside that wall, no room between them: round it on the open side.
#[test]
fn i9252_a_walker_along_a_wall_goes_round_a_body_beside_it() {
    const MM: i64 = 1_000;
    let mut late = Vec::new();
    for place in [false, true] {
        for line in [6_260, 6_350] {
            for off in [0, 50, 100, 200, 300, 400] {
                let (t, nodes) = town();
                let ground = nodes["ground"];
                let at = by_the_house(&t, &nodes);
                let (one, other) = (at(-5_000 * MM, line * MM), at(5_000 * MM, line * MM));
                let holder = at(300 * MM, (line + off) * MM);
                for (from, to) in [(one, other), (other, one)] {
                    let mut w = Walk::new(town().0);
                    w.stand(id(2), ground, holder);
                    walk_as(&mut w, place, ground, from, to);
                    let (mut met, mut past, mut n) = (None, None, 0u64);
                    while w.runner.running(id(1)) && n < 700 {
                        w.tick();
                        n += 1;
                        let p = w.runner.controller.body(id(1)).unwrap().pose.position;
                        if common::dist(p, holder) < 740 * MM {
                            met = met.or(Some(n));
                        }
                        if common::dist(p, to) + 300 * MM < common::dist(holder, to) {
                            past = past.or(Some(n));
                        }
                    }
                    let took = met.zip(past).map(|(a, b)| b - a);
                    let how = w.ended().get(&id(1)).map(|(_, h)| h.clone());
                    println!(
                        "A9252 place {place} line {line} off {off} back {}: took {took:?} ended {how:?} at {n} nearest {}",
                        from == other,
                        w.nearest / 1000
                    );
                    if how.as_deref() != Some("Done") || took.is_none_or(|t| t > 80) {
                        late.push((place, line, off, from == other, took, how));
                    }
                }
            }
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// #9252: somebody told to stay at the foot of a stair, in the 0.7 m between it and the wall behind it: a walker along
/// that wall, both ways, and one up the stair and one down it, in a world with its ladder. How each walk ends, and when.
#[test]
fn i9252_somebody_told_to_stay_at_a_stairs_foot_by_a_wall() {
    const MM: i64 = 1_000;
    let mut late = Vec::new();
    for (x, z) in [
        (-7_550, 0),
        (-7_700, 0),
        (-7_400, 0),
        (-7_550, 450),
        (-7_550, 700),
        (-7_550, -700),
        (-7_200, 800),
        (-7_200, -800),
        (-6_900, 900),
        (-6_900, -900),
    ] {
        for walk in ["along", "back", "up", "down"] {
            let (t, nodes) = town();
            let (f0, f1) = (nodes["building/floor-0"], nodes["building/floor-1"]);
            let (a, b) = (
                Vec3::new(-7_550 * MM, 0, -3_000 * MM),
                Vec3::new(-7_550 * MM, 0, 3_000 * MM),
            );
            let above = Vec3::new(-2_800 * MM, 0, -2_000 * MM);
            let (n0, from, n1, to) = match walk {
                "along" => (f0, a, f0, b),
                "back" => (f0, b, f0, a),
                "up" => (f0, a, f1, above),
                _ => (f1, above, f0, b),
            };
            if let Err(e) = t.surfaces[&f0].place(
                id(2),
                Frame {
                    node: f0,
                    slot: None,
                },
                Vec3::new(x * MM, 0, z * MM),
                Quat::IDENTITY,
            ) {
                println!("F9252 {x} {z} REFUSED {}: {}", e.name, e.detail);
                continue;
            }
            let mut w = Walk::new(t);
            w.stand(id(2), f0, Vec3::new(x * MM, 0, z * MM));
            w.runner.stay(id(2));
            let legs = w.add(id(1), n0, from, n1, to);
            let legs = (legs.iter())
                .map(|l| sim::walk::Leg {
                    to: l.to,
                    link: l.link,
                })
                .collect();
            let mut ladder = sim::unstick::Ladder::new();
            ladder.add(id(1), id(1), SPEED, n1, to, legs);
            let mut n = 0;
            while !ladder.done(&w.runner) && n < 900 {
                w.step_in(&mut ladder);
                n += 1;
            }
            let how = w.ended().get(&id(1)).map(|(_, h)| h.clone());
            let rungs: Vec<_> = (ladder.log.iter())
                .map(|r| {
                    let name = format!("{:?}", r.rung);
                    (r.at / TICK, name.chars().take(14).collect::<String>())
                })
                .collect();
            println!(
                "F9252 {x} {z} {walk} {n} {how:?} nearest {} {rungs:?}",
                w.nearest / 1000
            );
            if how.as_deref() != Some("Done") {
                late.push((x, z, walk, how));
            }
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

/// TRIAL ONLY, never merged: many walks among bodies that stand still, the same with either form: how each ends.
/// L2SEED: the seed (0: the reader's 750 of 21 Dec). L2PLACE: 1 for the walk that takes a place in a shape. L2ONE:
/// `case:n` prints that walk's path.
#[test]
fn trial_walks_among_still_bodies() {
    const M: i64 = 1_000_000;
    let env = |k: &str| std::env::var(k).ok();
    let extra: u64 = env("L2SEED").and_then(|v| v.parse().ok()).unwrap_or(0);
    let place = env("L2PLACE").as_deref() == Some("1");
    let one = env("L2ONE");
    let mut seed = 0x9e37_79b9_7f4a_7c15u64 ^ extra.wrapping_mul(0x2545_f491_4f6c_dd1d);
    let mut any = |lo: i64, hi: i64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        lo + (seed % ((hi - lo) as u64)) as i64
    };
    for case in ["corner", "goal", "strip"] {
        for n in 0..250 {
            let (t, nodes) = town();
            let ground = nodes["ground"];
            let at = by_the_house(&t, &nodes);
            let open = |x: i64, z: i64| Vec3::new(-35 * M + x, 0, 30 * M + z);
            let (from, to, count) = match case {
                "corner" => {
                    let (a, b) = (at(11 * M, 0), at(2 * M, 9 * M));
                    let k = any(1, 7);
                    if n % 2 == 0 { (a, b, k) } else { (b, a, k) }
                }
                "goal" => (open(-5 * M, 0), open(0, 0), any(3, 13)),
                _ => (open(-5 * M, 0), open(5 * M, 0), any(4, 15)),
            };
            let mut still: Vec<Vec3> = Vec::new();
            let mut tries = 0;
            while (still.len() as i64) < count && tries < 400 {
                tries += 1;
                let p = match case {
                    "corner" => {
                        let (x, z) = (any(7 * M, 10 * M), any(5 * M, 8 * M));
                        if x < 8_300_000 && z < 6_300_000 {
                            continue;
                        }
                        at(x, z)
                    }
                    "goal" => open(any(-1_600_000, 1_600_000), any(-1_600_000, 1_600_000)),
                    _ => open(any(-1_500_000, 1_500_000), any(-1_800_000, 1_800_000)),
                };
                if still.iter().all(|q| common::dist(*q, p) >= 560_000)
                    && t.surfaces[&ground]
                        .place(
                            id(90),
                            Frame {
                                node: ground,
                                slot: None,
                            },
                            p,
                            Quat::IDENTITY,
                        )
                        .is_ok()
                {
                    still.push(p);
                }
            }
            if one.as_ref().is_some_and(|o| *o != format!("{case}:{n}")) {
                continue;
            }
            let mut w = Walk::new(t);
            for (k, p) in still.iter().enumerate() {
                w.stand(id(2 + k as u64), ground, *p);
                if one.is_some() {
                    println!("BODY {} {} {}", k + 2, p.x / 1000, p.z / 1000);
                }
            }
            walk_as(&mut w, place, ground, from, to);
            // L2LAD: the world's ladder too, the bodies staying by their orders.
            let mut ladder = env("L2LAD").map(|_| {
                let mut l = sim::unstick::Ladder::new();
                let body = *w.runner.controller.body(id(1)).unwrap();
                let legs = w.town.plan(&body, ground, to).unwrap();
                l.add(id(1), id(1), SPEED, ground, to, legs);
                for k in 0..still.len() {
                    w.runner.stay(id(2 + k as u64));
                }
                l
            });
            let mut ticks = 0;
            while !w.runner.runs.is_empty() && ticks < 700 {
                match ladder.as_mut() {
                    Some(l) => w.step_in(l),
                    None => w.tick(),
                }
                ticks += 1;
                if one.is_some() {
                    let p = w.runner.controller.body(id(1)).unwrap().pose.position;
                    println!("AT {ticks} {} {}", p.x / 1000, p.z / 1000);
                }
            }
            let p = w.runner.controller.body(id(1)).unwrap().pose.position;
            let how = w
                .ended()
                .get(&id(1))
                .map_or("going".to_owned(), |e| e.1.replace(' ', ""));
            let short = (w.runner.fields.get(&id(1)))
                .is_some_and(|f| f.contains_key(&replica::host::F_SHORT));
            println!(
                "W {} {case} {n} {how} {short} {ticks} {} {}",
                still.len(),
                common::dist(p, to) / 1000,
                w.nearest / 1000
            );
        }
    }
}
