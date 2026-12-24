//! #10249: a world that stops while a Soul steps off a seat starts again with the Soul going on along the line it was
//! on, to where it was going, so it leaves the thing on the side it was leaving it by. A start took the nearest ground
//! before, which can lie behind the seat's back. Each case sits or lies a body down, has it rise, and starts the world
//! again from what a checkpoint keeps ([`Bodies::placed`]) at every tick of its step off. Where the thing was moved or
//! taken away meanwhile, or somebody stands in the way, the start does as it did before.

use std::collections::BTreeMap;

use import_eden::Import;
use replica::bodies::{Class, Family, Resource};
use replica::effects::{Actor, Header, schema_hash};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::moves::Place;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use sim::controller::Stance;
use sim::links::Doors;
use sim::slots::PlaceAt;
use sim::walk::town::Town;
use worldd::bodies::{Ask, Asked, Bodies, Placed};

const TICK: i64 = 50_000;
/// What two standard bodies at rest keep apart, µm.
const APART: i64 = 560_000;

fn id(n: u64) -> Id {
    Id::new(Scope([0x4f; 16]), n).unwrap()
}

/// Who steps off, and two others: one who stands and one who sits elsewhere.
fn riser() -> Id {
    id(1)
}
fn stander() -> Id {
    id(2)
}
fn sitter() -> Id {
    id(3)
}

fn humanoid() -> Family {
    let r = |n: &str| Resource {
        name: Name::new(n).unwrap(),
        class: Class::Locomotion,
        slot: None,
    };
    Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: vec![r("souls:leg-left"), r("souls:leg-right")],
    }
}

/// A thing with one row of places on an open ground, its boxes mm in its own frame, and a chair 5 m west of it.
#[derive(Clone)]
struct Yard {
    /// Where the thing stands, x and z in mm, and how far it is turned; `None` once it is taken away.
    thing: Option<([i64; 2], i64)>,
    boxes: &'static str,
    /// Another thing's boxes, as those of the thing (a wall).
    beside: &'static str,
    height: i64,
    stand: [i64; 2],
    more: &'static [i64],
    stance: Stance,
    /// Which of its places the body has.
    spot: u32,
}

/// A deep seat: the ground behind its back is nearer to it than the ground it steps off to.
const DEEP: Yard = Yard {
    thing: Some(([0, 0], 0)),
    boxes: "[0,300,1000,600,0,0,400,0,0]",
    beside: "",
    height: 450_000,
    stand: [0, 1_500_000],
    more: &[],
    stance: Stance::Sit,
    spot: 0,
};

/// A bench of three places, the body on the one at its end: the ground past the end is nearer than the ground before it.
const BENCH: Yard = Yard {
    boxes: "[0,0,900,500,0,0,400,0,0]",
    stand: [0, 1_100_000],
    more: &[-600_000, 600_000],
    spot: 2,
    ..DEEP
};

/// A bench with its back to a wall, open ground behind the wall.
const AT_A_WALL: Yard = Yard {
    boxes: "[0,0,900,220,0,0,400,0,0]",
    beside: "[0,-330,2000,100,0,0,2500,0,0]",
    stand: [0, 700_000],
    ..DEEP
};

/// A place to lie on, got off on its right: the ground on its left is nearer.
const BED: Yard = Yard {
    boxes: "[200,0,500,1000,0,0,400,0,0]",
    stand: [1_300_000, 0],
    stance: Stance::Lie,
    ..DEEP
};

impl Yard {
    fn town(&self) -> (Town, BTreeMap<String, Id>) {
        let kind = |k: &str, n: u64| {
            format!(r#"{{"ref":"core-{k}@1","hash":"{n:x}","name":"core:{k}","form":"point"}}"#)
        };
        let mut things = Vec::new();
        let mut put = |name: &str, [x, z]: [i64; 2], yaw: i64, boxes: &str| {
            things.push(format!(
                r#"{{"id":"{name}","def":"core-box@1","ref":"core-box@1","parent":null,"pose":[{x},0,{z},{yaw}],"world":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{name}","solids":[{boxes}]}}"#
            ));
        };
        // The thing last, so that the others are the same nodes without it.
        put("chair", [-5_000, 0], 0, "[0,0,200,200,0,0,400,0,0]");
        if !self.beside.is_empty() {
            put("beside", [0, 0], 0, self.beside);
        }
        if let Some((at, yaw)) = self.thing {
            put("thing", at, yaw, self.boxes);
        }
        let text = format!(
            r#"{{"format":"souls/import-eden/1","kinds":[{}],"things":[{}],"doors":[],"places":[{{"id":"square.area","of":"area","kind":"square","name":"the square","polygon":[[-10000,-10000],[10000,-10000],[10000,10000],[-10000,10000]]}}],"bake":{{"things":{n}}},"byRef":{{"core-box@1":{n}}}}}"#,
            kind("box", 0xad),
            things.join(","),
            n = things.len(),
        );
        let Import {
            tree, rules, nodes, ..
        } = import_eden::load(&text).expect("the facts load");
        let root = nodes["world"];
        let v = Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"souls/step-off/1").to_bytes()),
            ),
            (2, Value::Bytes(schema_hash().to_bytes())),
            (3, Value::Bytes(root.scope().0.to_vec())),
            (4, root.to_value()),
            (5, Value::Uint(0)),
            (6, Value::Array(Vec::new())),
            (7, Value::Array(Vec::new())),
        ]));
        let header = Header::read(&encode(&v).unwrap()).unwrap();
        let next = tree.to_state().next;
        let ground = nodes["ground"];
        let town = Town::new(tree, ground, Doors::new(header, rules, next)).expect("the town");
        (town, nodes)
    }

    /// A world as a start builds it: its places, then each body where `placed` has it, seated again where it sat.
    fn start(&self, placed: &Placed) -> World {
        let (town, nodes) = self.town();
        let ground = nodes["ground"];
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let clear = Vec3::new(4_000_000, 0, 6_000_000);
        let first: Vec<_> = placed
            .keys()
            .map(|b| {
                town.surfaces[&ground]
                    .place(*b, frame, clear, Quat::IDENTITY)
                    .expect("clear ground")
            })
            .collect();
        let mut b = Bodies::new(town, TICK).expect("the bodies");
        let mut seat = |name: &str, [x, z]: [i64; 2], yaw: i64, y: &Yard| {
            let thing = nodes[name];
            b.add_place(PlaceAt {
                thing,
                place: Place {
                    slot: 1,
                    height: y.height,
                    stand: y.stand,
                },
                point: Vec3::new(x * 1_000, y.height, z * 1_000),
                facing: Quat::from_yaw_mdeg(yaw).unwrap(),
                floor: ground,
                more: y.more.iter().map(|x| Vec3::new(*x, 0, 0)).collect(),
                turns: Vec::new(),
                yaw,
            })
            .expect("its places");
            let own = worldd::places::footprint(&b.town.tree, thing, ground);
            assert!(!own.is_empty(), "its own boxes");
            b.slots.footprint(thing, own);
        };
        if let Some((at, yaw)) = self.thing {
            seat("thing", at, yaw, self);
        }
        let chair = Yard {
            stand: [0, 700_000],
            more: &[],
            ..DEEP
        };
        seat("chair", [-5_000, 0], 0, &chair);
        for first in first {
            b.add_body_at(humanoid(), first, placed)
                .expect("a body starts");
        }
        let refused = b.seat_placed(placed, &Default::default(), 0);
        assert!(refused.is_empty(), "seated again: {refused:?}");
        b.begin(0);
        let thing = nodes.get("thing").copied();
        World {
            b,
            ground,
            thing,
            chair: nodes["chair"],
            now: 0,
        }
    }

    /// Who sits in it, who stands 3 m before it and who sits in the chair, as a checkpoint has them.
    fn before(&self) -> Placed {
        let (_, nodes) = self.town();
        let held = |thing: &str, x: i64, stance| {
            let pose = Pose {
                frame: Frame {
                    node: nodes[thing],
                    slot: Some(1),
                },
                position: Vec3::new(x, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            };
            (pose, Some(stance))
        };
        let spot = self.spot as usize;
        let x = spot.checked_sub(1).map_or(0, |k| self.more[k]);
        Placed::from([
            (riser(), held("thing", x, self.stance)),
            (stander(), stands(nodes["ground"], [0, 4_500_000])),
            (sitter(), held("chair", 0, Stance::Sit)),
        ])
    }

    /// The body rises: what a checkpoint has at each tick of its step off, and where it stands in the end.
    fn steps_off(&self) -> (Vec<Placed>, Vec3) {
        let mut w = self.start(&self.before());
        w.step();
        let asked = Asked {
            body: riser(),
            actor: Actor::Soul(riser()),
            ask: Ask::Rise,
            fallbacks: Vec::new(),
        };
        let mut got = w.b.start(vec![(id(100), asked)]);
        while got.is_empty() {
            assert!(w.now < 100 * TICK, "the rise is answered");
            w.step();
            got = w.b.start(Vec::new());
        }
        got.remove(0).1.expect("the rise starts");
        let mut kept = Vec::new();
        for _ in 0..200 {
            w.step();
            if w.pose(riser()).support == Support::Slot {
                continue;
            }
            if !w.b.runner.controller.carried(riser()) {
                break;
            }
            kept.push(w.b.placed());
        }
        let lands = w.pose(riser()).position;
        assert!(w.stands_on_ground(riser()), "it stands: {lands:?}");
        (kept, lands)
    }
}

/// Somebody who stands at (x, z), µm.
fn stands(ground: Id, [x, z]: [i64; 2]) -> (Pose, Option<Stance>) {
    let pose = Pose {
        frame: Frame {
            node: ground,
            slot: None,
        },
        position: Vec3::new(x, 0, z),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: ground,
            height: 0,
        },
    };
    (pose, None)
}

/// How far apart `a` and `b` are across the ground, µm.
fn far(a: Vec3, b: Vec3) -> i64 {
    ((a.x - b.x).pow(2) + (a.z - b.z).pow(2)).isqrt()
}

struct World {
    b: Bodies,
    ground: Id,
    thing: Option<Id>,
    chair: Id,
    now: i64,
}

impl World {
    fn step(&mut self) {
        self.now += TICK;
        self.b.step(self.now);
    }

    fn pose(&self, body: Id) -> Pose {
        self.b.runner.controller.body(body).expect("the body").pose
    }

    fn may_stand(&self, p: Vec3) -> bool {
        let frame = Frame {
            node: self.ground,
            slot: None,
        };
        self.b.town.surfaces[&self.ground]
            .place(id(99), frame, p, Quat::IDENTITY)
            .is_ok()
    }

    fn stands_on_ground(&self, body: Id) -> bool {
        let p = self.pose(body);
        matches!(p.support, Support::Surface { .. }) && self.may_stand(p.position)
    }

    /// Runs it until the riser is carried no more: where it was at each tick. It is never moved faster than a walk, and
    /// nobody else is moved at all.
    fn settles(&mut self) -> Vec<Vec3> {
        let others = [stander(), sitter()].map(|b| (b, self.pose(b)));
        let mut path = vec![self.pose(riser()).position];
        while self.b.runner.controller.carried(riser()) {
            assert!(self.now < 200 * TICK, "it stands within 10 s: {path:?}");
            self.step();
            let (was, is) = (path[path.len() - 1], self.pose(riser()).position);
            let most = sim::gaits::WALK.speed * TICK / 1_000_000 + 1;
            assert!(far(was, is) <= most, "{} µm in a tick", far(was, is));
            path.push(is);
        }
        self.step();
        for (b, was) in others {
            assert_eq!(self.pose(b), was, "who sits or stands is where they were");
            let said = self.b.resumed.iter().find(|(who, _)| *who == b);
            assert_eq!(said, None, "and nothing is said of them");
        }
        path
    }

    /// The riser walks 1 m along the ground, away from where it stands.
    fn walks(&mut self, by: [i64; 2]) {
        let from = self.pose(riser()).position;
        let ask = Asked {
            body: riser(),
            actor: Actor::Soul(riser()),
            ask: Ask::Walk {
                node: self.ground,
                point: Some(Vec3::new(from.x + by[0], 0, from.z + by[1])),
                gait: None,
            },
            fallbacks: Vec::new(),
        };
        let started = self.b.start(vec![(id(200), ask)]);
        assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
        for _ in 0..400 {
            self.now += TICK;
            let ended = self.b.step(self.now);
            if let Some((_, r)) = ended.into_iter().find(|(i, _)| *i == id(200)) {
                r.expect("the walk is done");
                assert!(
                    far(from, self.pose(riser()).position) > 500_000,
                    "it walked"
                );
                return;
            }
        }
        panic!("the walk ends");
    }
}

/// The ground nearest to `at`: where a start took a body before.
fn nearest(w: &World, at: Vec3) -> Vec3 {
    let floor = &w.b.town.surfaces[&w.ground];
    let (_, to) = sim::ground::exits::nearest(floor.pieces(), at).expect("some ground");
    to
}

/// From every checkpoint of a step off the start goes on with it: to where it was going, or, once the body is over
/// ground it may stand on, it stands where it was. `turns`: a start took it to another side before.
fn goes_on(what: &str, y: &Yard, turns: bool) {
    let (kept, lands) = y.steps_off();
    let (mut on, mut elsewhere) = (0, 0);
    for placed in &kept {
        let mut w = y.start(placed);
        let at = placed[&riser()].0.position;
        let off = !w.may_stand(at);
        // The nearest ground lies on another side: more than 60 degrees from the way it was going.
        let way = |p: Vec3| [p.x - at.x, p.z - at.z].map(i128::from);
        let ([ox, oz], [lx, lz]) = (way(nearest(&w, at)), way(lands));
        let along = ox * lx + oz * lz;
        let other = along <= 0 || 4 * along * along < (ox * ox + oz * oz) * (lx * lx + lz * lz);
        elsewhere += usize::from(off && other);
        let path = w.settles();
        let to = w.pose(riser()).position;
        assert!(w.stands_on_ground(riser()), "{what}: {at:?} to {to:?}");
        if off {
            on += 1;
            assert_eq!([to.x, to.z], [lands.x, lands.z], "{what}: from {at:?}");
        } else {
            assert_eq!([to.x, to.z], [at.x, at.z], "{what}: it may stand there");
        }
        let back = path
            .windows(2)
            .any(|p| far(p[1], lands) > far(p[0], lands) + 2);
        assert!(!back, "{what}: it goes nowhere but there: {path:?}");
        assert_eq!(w.b.slots.held_by(riser()), None);
        w.walks([500_000, 900_000]);
    }
    println!(
        "#10249 {what}: {} checkpoints, {on} between the place and the ground, for {elsewhere} of them the nearest \
         ground was on another side; it lands at {lands:?}",
        kept.len()
    );
    assert!(on >= 3, "{what}: {on} of {} in the middle", kept.len());
    assert_eq!(elsewhere > 0, turns, "{what}: where a start took it before");
}

#[test]
fn i10249_a_start_goes_on_with_a_step_off_a_deep_seat() {
    goes_on("a deep seat", &DEEP, true);
}

#[test]
fn i10249_a_start_goes_on_with_a_step_off_the_end_of_a_bench() {
    goes_on("a bench's end", &BENCH, true);
}

#[test]
fn i10249_a_start_goes_on_with_a_step_off_a_bench_at_a_wall() {
    goes_on("a bench at a wall", &AT_A_WALL, false);
}

#[test]
fn i10249_a_start_goes_on_with_getting_up_from_a_bed() {
    goes_on("a bed", &BED, true);
}

/// Somebody stands where it was going, or right before the seat, early in its step off: it comes to stand clear of them,
/// on ground, and is never carried through them. With no free ground on the side it was getting off on, it takes the
/// nearest as before, which asks after nobody.
#[test]
fn i10249_a_start_carries_nobody_into_one_who_stands_in_the_way() {
    let (kept, lands) = DEEP.steps_off();
    let early = |p: &&Placed| p[&riser()].0.position.z < 250_000;
    for (what, at) in [
        ("where it was going", [lands.x, lands.z]),
        ("right before the seat", DEEP.stand),
    ] {
        let mut tried = 0;
        for placed in kept.iter().filter(early) {
            let mut placed = placed.clone();
            let ground = placed[&riser()].0.frame.node;
            placed.insert(stander(), stands(ground, at));
            let from = placed[&riser()].0.position;
            let mut w = DEEP.start(&placed);
            let path = w.settles();
            let to = w.pose(riser()).position;
            let who = Vec3::new(at[0], 0, at[1]);
            let near = path.iter().map(|p| far(*p, who)).min().unwrap();
            println!("#10249 {what}: from {from:?} to {to:?}, {near} µm from them at the nearest");
            assert!(near >= APART, "{what}: {near} µm from them");
            assert!(w.stands_on_ground(riser()), "{what}: {to:?}");
            tried += 1;
        }
        assert!(tried > 0, "{what}: some checkpoint early in the step");
    }
}

/// The thing was moved, turned round or taken away while the world was down. Where the body may stand now it stands
/// where it was; still inside the thing's boxes, on no way out of it, it takes the nearest ground as before.
#[test]
fn i10249_a_thing_moved_or_taken_away_leaves_the_body_where_a_start_put_it_before() {
    let (kept, _) = DEEP.steps_off();
    let early = kept
        .iter()
        .find(|p| p[&riser()].0.position.z > 250_000)
        .expect("a checkpoint in the middle");
    let at = early[&riser()].0.position;
    for (what, thing) in [
        ("moved", Some(([4_000, -4_000], 0))),
        ("taken away", None),
        ("turned round", Some(([0, 0], 180_000))),
    ] {
        let y = Yard { thing, ..DEEP };
        let mut w = y.start(early);
        let stood = w.may_stand(at);
        assert_eq!(stood, what != "turned round", "{what}");
        let want = if stood { at } else { nearest(&w, at) };
        w.settles();
        let to = w.pose(riser()).position;
        println!("#10249 {what}: from {at:?} to {to:?}");
        // The nearest landing is looked for on a grid of 100 mm.
        assert!(far(to, want) < 110_000, "{what}: {to:?}, not {want:?}");
        assert!(w.stands_on_ground(riser()), "{what}");
        assert_eq!(w.b.slots.held_by(riser()), None);
        w.walks([600_000, 900_000]);
    }
}

/// Nobody is in the middle of anything: everybody is where they were, seated in the same places, and nothing is said.
#[test]
fn i10249_a_start_moves_nobody_who_sits_lies_or_stands() {
    for y in [&DEEP, &BENCH, &AT_A_WALL, &BED] {
        let mut w = y.start(&y.before());
        let was = [riser(), stander(), sitter()].map(|b| w.pose(b));
        for _ in 0..40 {
            w.step();
        }
        assert_eq!([riser(), stander(), sitter()].map(|b| w.pose(b)), was);
        assert_eq!(w.b.slots.held_by(riser()), w.thing);
        assert_eq!(w.b.slots.held_by(sitter()), Some(w.chair));
        assert_eq!(w.b.resumed, Vec::new());
    }
}
