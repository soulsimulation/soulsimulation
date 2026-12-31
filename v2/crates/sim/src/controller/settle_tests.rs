use super::*;
use crate::ground::Piece;
use replica::bodies::{Resource, Want};
use replica::ids::Scope;

const TICK: Micros = 50_000;
/// A walking pace, µm/s.
const PACE: i64 = 1_400_000;

struct World {
    c: Controller,
    body: Id,
    floors: BTreeMap<Id, Surface>,
    now: Micros,
    /// The body's facings as the log has them, each input that changed it.
    turns: Vec<Quat>,
}

fn legs(name: &str) -> SkillShape {
    SkillShape {
        name: Name::new(name).unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: Vec::new(),
        cancelled_by: vec![Class::Locomotion],
    }
}

impl World {
    /// One body in the middle of a wide floor, facing east.
    fn new() -> World {
        let body = Id::new(Scope([0x65; 16]), 1).unwrap();
        let corners = [
            [-20_000, 0, -20_000],
            [20_000, 0, -20_000],
            [20_000, 0, 20_000],
            [-20_000, 0, 20_000],
        ];
        let floor = Surface::new(
            body,
            vec![Piece {
                outline: vec![corners.to_vec()],
                vertices: corners.to_vec(),
                triangles: vec![[0, 1, 2], [0, 2, 3]],
                ground: Ground::Dry,
            }],
        );
        let family = Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![Resource {
                name: Name::new("souls:legs").unwrap(),
                class: Class::Locomotion,
                slot: None,
            }],
        };
        let frame = Frame {
            node: body,
            slot: None,
        };
        let placed = floor
            .place(body, frame, Vec3::ZERO, Quat::IDENTITY)
            .unwrap();
        let mut c = Controller::new();
        c.add(family, placed).unwrap();
        World {
            c,
            body,
            floors: BTreeMap::from([(body, floor)]),
            now: 0,
            turns: vec![Quat::IDENTITY],
        }
    }

    fn step(&mut self) {
        self.now += TICK;
        let out = self.c.step(&self.floors, TICK, self.now);
        assert!(out.refused.is_empty(), "{:?}", out.refused);
        let facing = self.facing();
        if self.turns.last() != Some(&facing) {
            assert_eq!(self.c.input(self.body).unwrap().facing, facing);
            self.turns.push(facing);
        }
    }

    fn stand(&mut self, ticks: usize) {
        (0..ticks).for_each(|_| self.step());
    }

    /// Walks `mm` toward `way` (x, z of a unit step in thousandths) under a driver of its own, let go at its end.
    fn walk(&mut self, way: [i64; 2], mm: i64) {
        let d = self.c.claim(self.body, &legs("souls:walk")).unwrap();
        let ticks = mm * 1_000_000 / (PACE / 1_000 * TICK);
        for k in 0..=ticks {
            let left = (mm * 1_000 - k * PACE / 1_000 * TICK / 1_000).max(0);
            let v = PACE.min(left * 1_000_000 / TICK);
            let v = Vec3::new(way[0] * v / 1_000, 0, way[1] * v / 1_000);
            self.c
                .set(self.body, d, Part::Velocity(v, Mode::Surface))
                .unwrap();
            self.step();
        }
        self.c.release(self.body, d).unwrap();
    }

    /// A driver turns it.
    fn turn(&mut self, to: Quat) {
        let d = self.c.claim(self.body, &legs("souls:face")).unwrap();
        self.c.set(self.body, d, Part::Facing(to)).unwrap();
        self.c.release(self.body, d).unwrap();
    }

    fn facing(&self) -> Quat {
        self.c.body(self.body).unwrap().pose.orientation
    }
}

/// The facing that looks toward `way`, x and z.
fn toward(way: [i64; 2]) -> Quat {
    facing_toward(Vec3::ZERO, Vec3::new(way[0] * 1_000, 0, way[1] * 1_000)).unwrap()
}

/// Within a degree of each other, on the level.
fn alike(a: Quat, b: Quat) -> bool {
    let f = |q: Quat| q.rotate(Vec3::new(1_000_000, 0, 0)).unwrap();
    let (a, b) = (f(a), f(b));
    (a.x - b.x).abs() < 17_000 && (a.z - b.z).abs() < 17_000
}

#[test]
fn a_body_that_walked_stops_facing_the_way_it_went() {
    for way in [
        [-1_000, 0],
        [0, 1_000],
        [0, -1_000],
        [600, 800],
        [-800, 600],
    ] {
        let mut w = World::new();
        w.walk(way, 3_000);
        assert_eq!(w.facing(), Quat::IDENTITY, "{way:?}: not while it walks");
        w.stand(1);
        assert!(alike(w.facing(), toward(way)), "{way:?}: {:?}", w.facing());
        w.stand(200);
        assert_eq!(w.turns.len(), 2, "{way:?}: one turn, written once");
    }
}

#[test]
fn stopped_in_the_middle_of_a_leg_it_faces_that_leg_and_round_a_corner_the_last_one() {
    let mut w = World::new();
    w.walk([0, 1_000], 2_000);
    w.walk([-1_000, 0], 700);
    w.stand(3);
    assert!(alike(w.facing(), toward([-1_000, 0])), "{:?}", w.facing());
    assert_eq!(w.turns.len(), 2, "no turn at the corner");
}

#[test]
fn a_turn_made_since_its_last_step_wins() {
    let mut w = World::new();
    w.walk([-1_000, 0], 3_000);
    // turned in the step it stops in
    w.turn(toward([0, 1_000]));
    w.stand(20);
    assert_eq!(w.turns, [Quat::IDENTITY, toward([0, 1_000])]);
    // as a walk's end at a thing turns it, once the walk is found to have ended: from the way it came, for good
    let mut w = World::new();
    w.walk([-1_000, 0], 3_000);
    w.stand(1);
    let came = w.facing();
    w.turn(toward([0, 1_000]));
    w.stand(20);
    assert_eq!(w.turns, [Quat::IDENTITY, came, toward([0, 1_000])]);
    // the way the world turns who holds something with others, to the facing it has already
    let mut w = World::new();
    w.walk([-1_000, 0], 3_000);
    w.c.face(w.body, Quat::IDENTITY).unwrap();
    w.stand(20);
    assert_eq!(w.turns, [Quat::IDENTITY]);
}

#[test]
fn a_step_aside_of_ten_centimetres_is_a_way_and_the_same_way_again_is_no_turn() {
    let mut w = World::new();
    w.walk([-1_000, 0], 3_000);
    w.walk([0, 1_000], 100);
    w.stand(3);
    assert!(alike(w.facing(), toward([0, 1_000])), "{:?}", w.facing());
    assert_eq!(w.turns.len(), 2, "one turn, to its last step's way");
    for _ in 0..20 {
        w.walk([0, 1_000], 100);
        w.stand(3);
    }
    assert_eq!(w.turns.len(), 2, "on the same way, wait by wait");
}

#[test]
fn a_glide_and_a_place_are_no_way() {
    let mut w = World::new();
    w.walk([-1_000, 0], 3_000);
    let at = w.c.body(w.body).unwrap().pose.position;
    let to = Vec3::new(at.x, at.y, at.z + 900_000);
    let g = Glide {
        to,
        land: Some(w.body),
        from_at: w.now,
        by: w.now + 500_000,
    };
    w.c.glide(w.body, g).unwrap();
    w.stand(30);
    assert_eq!(w.c.body(w.body).unwrap().pose.position.z, to.z, "it glided");
    assert_eq!(w.turns, [Quat::IDENTITY]);
    // into a place in the tick its walk ended, and out again: the walk before it is not remembered
    let mut w = World::new();
    w.walk([-1_000, 0], 3_000);
    let placed = *w.c.body(w.body).unwrap();
    let d = w.c.claim(w.body, &legs("souls:sit")).unwrap();
    let place = Frame {
        node: w.body,
        slot: Some(1),
    };
    w.c.slot_in(w.body, d, place, w.now).unwrap();
    w.stand(4);
    w.c.stand(w.body, d, placed, w.now).unwrap();
    w.c.release(w.body, d).unwrap();
    w.stand(20);
    assert_eq!(w.facing(), Quat::IDENTITY);
}
