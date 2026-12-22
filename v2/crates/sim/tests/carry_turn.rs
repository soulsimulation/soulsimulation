//! #9423: a load held by two carriers, read against each carrier's own body at every tick and between ticks while
//! the crew walks: the front by its own walk, the other keeping its place from it by its follow (moving-group rule 3).
//! The real controller, mover, walk and follow; the load's pose is the carry's own ([`Carry::pose_at`]) and its depth
//! in a body the carry's own reading ([`clear::depth`]).
mod common;

use replica::ids::Id;
use replica::pose::Vec3;
use replica::time::Micros;
use sim::activity::carry::clear::{self, Stands};
use sim::activity::carry::{Carry, GRIP_REACH, Load};
use sim::host::Runner;
use sim::walk::town::Town;
use std::collections::{BTreeMap, BTreeSet};

const TICK: Micros = 50_000;
const SPEED: i64 = 1_400_000;
/// How many times a tick's way is read between its ends.
const READS: i64 = 8;
/// An open, level part of the test world's ground.
const HERE: [i64; 2] = [-36_000_000, 30_000_000];

/// A load lying along the carry, `long` by `tall` by `wide` mm, gripped `grip` mm either side of its middle.
fn load(long: i64, tall: i64, wide: i64, grip: i64) -> Load {
    let entry = replica::rules::json::parse(&format!(
        r#"{{"geometry":{{"bounds_mm":[{long},{tall},{wide}]}},"points":{{
            "back":{{"role":"grip","at_mm":[-{grip},0,0]}},"front":{{"role":"grip","at_mm":[{grip},0,0]}}}}}}"#
    ));
    Load::of(&entry.expect("an entry")).expect("a load")
}

/// The loose plank of the issue (1829 x 38 x 89 mm) and a sheet (2440 x 18 x 1220 mm).
fn plank() -> Load {
    load(1_829, 38, 89, 800)
}

fn sheet() -> Load {
    load(2_440, 18, 1_220, 1_100)
}

struct Crew {
    town: Town,
    runner: Runner,
    ground: Id,
    /// The front and the back.
    ends: [Id; 2],
    load: Load,
}

/// What a walk did to the load and its carriers, µm.
#[derive(Debug, Default, Clone, Copy)]
struct Seen {
    /// How deep the load was in each body as the walk began (front, back).
    began: [i64; 2],
    /// The deepest it was in each, at a tick or between two.
    deepest: [i64; 2],
    /// The tick at whose end, or on whose way, it was deepest in either.
    at: u32,
    /// The deepest it was in each at a tick's end alone.
    at_ticks: [i64; 2],
    /// The farthest a grip was from its carrier's feet on the plan.
    reach: i64,
    /// The carriers' least and greatest distance apart.
    span: [i64; 2],
    /// The first tick the front stood where its walk goes, if it did.
    arrived: Option<u32>,
    /// How far the front was from its goal when the reading ended.
    short: i64,
}

fn at(x: i64, z: i64) -> Vec3 {
    Vec3::new(HERE[0] + x, 0, HERE[1] + z)
}

impl Crew {
    /// A crew of two standing `front` and `back` (µm from [`HERE`]) with `load` between them.
    fn new(name: &[u8], load: Load, front: [i64; 2], back: [i64; 2]) -> Crew {
        let (town, nodes) = common::town(name);
        let ground = nodes["ground"];
        let ends = [common::id(94_231), common::id(94_232)];
        let mut runner = Runner::new(TICK);
        for (id, p) in ends.into_iter().zip([front, back]) {
            let body = common::stand(&town, id, ground, at(p[0], p[1]));
            runner.add_body(common::humanoid(), body).unwrap();
        }
        let crew = common::id(94_230);
        runner.activity_memberships(BTreeMap::from([
            (ends[0], BTreeSet::from([crew])),
            (ends[1], BTreeSet::from([crew])),
        ]));
        Crew {
            town,
            runner,
            ground,
            ends,
            load,
        }
    }

    fn feet(&self, k: usize) -> Vec3 {
        self.runner.controller.body(self.ends[k]).unwrap().pose.position
    }

    fn stands(&self, k: usize, feet: Vec3) -> Stands {
        let build = self.runner.controller.build(self.ends[k]).unwrap();
        Stands {
            body: self.ends[k],
            feet,
            radius: build.size.radius_mm() * 1000,
            height: build.height_mm * 1000,
        }
    }

    /// How deep the load is in each body with its carriers at `feet`, and how far each grip is from its carrier.
    fn read(&self, feet: [Vec3; 2]) -> ([i64; 2], i64) {
        let node = Carry::pose_at(feet[0], feet[1], self.load.carried).unwrap();
        let deep = [0, 1].map(|k| clear::depth(&self.load, node, &self.stands(k, feet[k])).unwrap());
        let reach = [0, 1]
            .map(|k| {
                // The back's grip, then the front's ([`Load::grips`]), along the carry's own +x.
                let g = node.1.rotate(Vec3::new(self.load.grips[1 - k], 0, 0)).unwrap();
                common::dist(
                    Vec3::new(node.0.x + g.x, 0, node.0.z + g.z),
                    Vec3::new(feet[k].x, 0, feet[k].z),
                )
            })
            .into_iter()
            .max()
            .unwrap();
        (deep, reach)
    }

    /// `lead` (0 the front, 1 the back) walks to `goal`; the other keeps its place from it, turning to `end` (the
    /// offset from the leader at the goal) when one is given.
    fn walk(&mut self, lead: usize, goal: [i64; 2], end: Option<[i64; 2]>) {
        let (l, f) = (self.ends[lead], self.ends[1 - lead]);
        let (lp, fp) = (self.feet(lead), self.feet(1 - lead));
        let offset = [fp.x - lp.x, fp.z - lp.z];
        let goal = at(goal[0], goal[1]);
        let follow = skills::orders::follow(
            l,
            (0, 0),
            None,
            Some(offset),
            end.map(|e| ([goal.x, goal.z], e)),
            600_000_000,
        );
        self.runner.start(f, Box::new(follow)).unwrap();
        let body = *self.runner.controller.body(l).unwrap();
        common::walk(&mut self.runner, &mut self.town, body, SPEED, self.ground, goal).unwrap();
    }

    /// One tick, read at its end and [`READS`] times on its way: each foot in a straight line, the load where the
    /// feet have it.
    fn tick(&mut self, n: u32, seen: &mut Seen) {
        let was = [self.feet(0), self.feet(1)];
        self.runner.tick(&mut self.town).unwrap();
        let now = [self.feet(0), self.feet(1)];
        for k in 1..=READS {
            let part = |a: i64, b: i64| a + (b - a) * k / READS;
            let feet = [0, 1].map(|e| {
                Vec3::new(part(was[e].x, now[e].x), was[e].y, part(was[e].z, now[e].z))
            });
            let (deep, reach) = self.read(feet);
            for e in 0..2 {
                if deep[e] > seen.deepest[e] {
                    seen.deepest[e] = deep[e];
                    seen.at = n;
                }
                if k == READS {
                    seen.at_ticks[e] = seen.at_ticks[e].max(deep[e]);
                }
            }
            seen.reach = seen.reach.max(reach);
            let span = common::dist(feet[0], feet[1]);
            seen.span = [seen.span[0].min(span), seen.span[1].max(span)];
        }
    }

    /// Reads `ticks` ticks of the walk under way, `lead` going to `goal`.
    fn watch(&mut self, lead: usize, goal: [i64; 2], ticks: u32) -> Seen {
        let feet = [self.feet(0), self.feet(1)];
        let (began, reach) = self.read(feet);
        let span = common::dist(feet[0], feet[1]);
        let mut seen = Seen {
            began,
            deepest: began,
            at_ticks: began,
            reach,
            span: [span, span],
            ..Seen::default()
        };
        let goal = at(goal[0], goal[1]);
        for n in 1..=ticks {
            self.tick(n, &mut seen);
            if seen.arrived.is_none() && common::dist(self.feet(lead), goal) <= 10_000 {
                seen.arrived = Some(n);
            }
        }
        seen.short = common::dist(self.feet(lead), goal);
        seen
    }
}

/// The offset `from` turned so that it points along `to`, its length kept.
fn turned(from: [i64; 2], to: [i64; 2]) -> [i64; 2] {
    let len = |v: [i64; 2]| (i128::from(v[0]).pow(2) + i128::from(v[1]).pow(2)).isqrt();
    let (l, t) = (len(from), len(to).max(1));
    [
        (i128::from(to[0]) * l / t) as i64,
        (i128::from(to[1]) * l / t) as i64,
    ]
}

/// The carriers stand this far beyond the load's ends, µm: as the issue's two stood at its plank (1082 mm from its
/// middle), the load 112 mm inside each body's radius before anyone moves.
const BEYOND: i64 = 167_500;

/// One walk of a crew that begins along x, the front at -x: who leads, where to, and the turn (the leader's offset to
/// the other at the goal, as a direction).
fn run(name: &[u8], load: Load, lead: usize, goal: [i64; 2], turn: Option<[i64; 2]>) -> Seen {
    let half = load.half_length + BEYOND;
    let mut crew = Crew::new(name, load, [-half, 0], [half, 0]);
    let offset = if lead == 0 { [2 * half, 0] } else { [-2 * half, 0] };
    crew.walk(lead, goal, turn.map(|t| turned(offset, t)));
    crew.watch(lead, goal, 120)
}

fn mm(v: i64) -> String {
    format!("{}.{:03}", v / 1000, v % 1000)
}

fn say(what: &str, s: &Seen) {
    let grew = [0, 1].map(|k| s.deepest[k] - s.began[k]);
    let at_ticks = [0, 1].map(|k| s.at_ticks[k] - s.began[k]);
    println!(
        "TURN {what}: began {} {} | deeper by {} {} (tick {}) | at ticks {} {} | span {}..{} | reach {} | arrived {:?} short {}",
        mm(s.began[0]),
        mm(s.began[1]),
        mm(grew[0]),
        mm(grew[1]),
        s.at,
        mm(at_ticks[0]),
        mm(at_ticks[1]),
        mm(s.span[0]),
        mm(s.span[1]),
        mm(s.reach),
        s.arrived,
        mm(s.short),
    );
}

/// The walks read: the issue's (the front goes 1 m toward the back and 0.2 m across, the crew turning to (-2000,
/// 800)), its mirror, the same with the sheet, the back leading the same turn, a pivot on a short walk, and two
/// straight walks, the leader going away from the other and toward it.
fn walks() -> Vec<(&'static str, Load, usize, [i64; 2], Option<[i64; 2]>)> {
    let p = plank().half_length + BEYOND;
    let s = sheet().half_length + BEYOND;
    vec![
        ("plank, front inward, turn left", plank(), 0, [-p + 1_000_000, 200_000], Some([2_000_000, -800_000])),
        ("plank, front inward, turn right", plank(), 0, [-p + 1_000_000, -200_000], Some([2_000_000, 800_000])),
        ("sheet, front inward, turn left", sheet(), 0, [-s + 1_000_000, 200_000], Some([2_000_000, -800_000])),
        ("sheet, front inward, turn right", sheet(), 0, [-s + 1_000_000, -200_000], Some([2_000_000, 800_000])),
        ("plank, back inward, turn left", plank(), 1, [p - 1_000_000, 200_000], Some([-2_000_000, -800_000])),
        ("plank, pivot on a short walk", plank(), 0, [-p + 100_000, 0], Some([0, -2_000_000])),
        ("plank, straight, leader away", plank(), 0, [-p - 3_000_000, 0], None),
        ("plank, straight, leader toward", plank(), 0, [-p + 2_000_000, 0], None),
        ("sheet, straight, leader toward", sheet(), 0, [-s + 2_000_000, 0], None),
    ]
}

/// What each walk does to the load, said for the record (`--nocapture`).
#[test]
fn a_carried_turn_is_read_against_both_carriers() {
    for (k, (what, load, lead, goal, turn)) in walks().into_iter().enumerate() {
        let seen = run(format!("carry-turn-{k}").as_bytes(), load, lead, goal, turn);
        say(what, &seen);
        assert!(seen.reach <= GRIP_REACH, "{what}: a grip out of reach, {}", seen.reach);
    }
}
