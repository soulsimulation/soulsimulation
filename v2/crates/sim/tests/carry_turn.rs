//! #9423: a load held by two carriers, read against each carrier's own body at every tick and between ticks while
//! the crew walks: the front by its own walk, the other keeping its place from it by its follow (moving-group rule 3).
//! The real controller, mover, walk and follow; the load's pose is the carry's own ([`Carry::pose_at`]) and its depth
//! in a body the carry's own reading ([`clear::depth`]). The crew is stepped as a carry's is: its bodies together or
//! not at all, admitted by the carry's own check of the load against its holders ([`clear::step_meets`]), and the
//! carrier that keeps its place moving with its leader's step of the same tick.
mod common;

use replica::ids::Id;
use replica::pose::Vec3;
use replica::time::Micros;
use sim::activity::carry::clear::{self, Stands};
use sim::activity::carry::{Carry, GRIP_REACH, Load};
use sim::controller::{Controller, Joint};
use sim::host::Runner;
use sim::mover::Body;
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

/// A short crate (700 x 400 x 500 mm): its carriers stand near each other, so a turn swings through a wide angle in
/// each tick.
fn crate_load() -> Load {
    load(700, 400, 500, 300)
}

/// How a crew is stepped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    /// The carrier that keeps its place moves with its leader's step of the same tick, and no step may take the
    /// load deeper into a holder: the rule.
    Together,
    /// The same without the check: what the common step does by itself.
    Unchecked,
    /// The check alone: each carrier steps on what it knew at the tick before.
    CheckOnly,
}

/// The crew as the controller's joint: its two bodies step together or not at all.
struct Hands {
    load: Load,
    ends: [Id; 2],
    check: bool,
    began: Vec<(Id, i64)>,
    /// Ticks the crew was stood by the check.
    held: u32,
    /// How many times this tick's step was tried again.
    tries: u8,
}

impl Joint for Hands {
    fn again(&mut self, _: Id, some: bool) -> bool {
        // A step refused is counted as the crew's standing only when the crew is not then tried another way.
        self.tries += 1;
        let again = some && self.tries <= 2;
        self.held -= u32::from(again && self.check);
        again
    }

    fn crews(&mut self, _: Micros) -> Vec<(Id, Vec<Id>)> {
        self.tries = 0;
        vec![(common::id(94_230), self.ends.to_vec())]
    }

    fn admit(
        &mut self,
        _: Id,
        _: Micros,
        c: &Controller,
        path: &dyn Fn(Id) -> Option<[Body; 2]>,
    ) -> bool {
        if !self.check {
            return true;
        }
        let [f, k] = self.ends.map(|b| path(b).expect("a carrier"));
        let node = [0, 1].map(|i| {
            Carry::pose_at(f[i].pose.position, k[i].pose.position, self.load.carried).unwrap()
        });
        let holders = [(self.ends[0], f), (self.ends[1], k)].map(|(body, step)| {
            let build = c.build(body).unwrap();
            step.map(|m| Stands {
                body,
                feet: m.pose.position,
                radius: build.size.radius_mm() * 1000,
                height: build.height_mm * 1000,
            })
        });
        let met = clear::step_meets(&self.load, node, &holders, &mut self.began).unwrap();
        self.held += u32::from(met.is_some());
        met.is_none()
    }
}

struct Crew {
    town: Town,
    runner: Runner,
    ground: Id,
    /// The front and the back.
    ends: [Id; 2],
    load: Load,
    rule: Rule,
    hands: Hands,
    /// Which end leads the walk under way.
    lead: usize,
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
    /// Ticks the whole crew was stood by the check.
    held: u32,
    /// Whether the leader's walk ended, and as done.
    ended: Option<bool>,
}

fn at(x: i64, z: i64) -> Vec3 {
    Vec3::new(HERE[0] + x, 0, HERE[1] + z)
}

impl Crew {
    /// A crew of two standing `front` and `back` (µm from [`HERE`]) with `load` between them.
    fn new(name: &[u8], load: Load, rule: Rule, front: [i64; 2], back: [i64; 2]) -> Crew {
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
            rule,
            hands: Hands {
                load,
                ends,
                check: rule != Rule::Unchecked,
                began: Vec::new(),
                held: 0,
                tries: 0,
            },
            lead: 0,
        }
    }

    fn feet(&self, k: usize) -> Vec3 {
        self.runner
            .controller
            .body(self.ends[k])
            .unwrap()
            .pose
            .position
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
        let deep =
            [0, 1].map(|k| clear::depth(&self.load, node, &self.stands(k, feet[k])).unwrap());
        let reach = [0, 1]
            .map(|k| {
                // The back's grip, then the front's ([`Load::grips`]), along the carry's own +x.
                let g = node
                    .1
                    .rotate(Vec3::new(self.load.grips[1 - k], 0, 0))
                    .unwrap();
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
        self.lead = lead;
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
        common::walk(
            &mut self.runner,
            &mut self.town,
            body,
            SPEED,
            self.ground,
            goal,
        )
        .unwrap();
    }

    /// One tick, read at its end and [`READS`] times on its way: each foot in a straight line, the load where the
    /// feet have it.
    fn tick(&mut self, n: u32, seen: &mut Seen) {
        let was = [self.feet(0), self.feet(1)];
        // As the world says it each tick: the carrier whose follow is open keeps its place from the leader.
        let (l, f) = (self.ends[self.lead], self.ends[1 - self.lead]);
        let keeps = self.rule != Rule::CheckOnly && self.runner.running(f);
        self.runner
            .controller
            .set_place_keepers(keeps.then_some((f, (l, true))).into_iter().collect());
        self.runner
            .tick_jointly(&mut self.town, &mut self.hands)
            .unwrap();
        let now = [self.feet(0), self.feet(1)];
        for k in 1..=READS {
            let part = |a: i64, b: i64| a + (b - a) * k / READS;
            let feet = [0, 1]
                .map(|e| Vec3::new(part(was[e].x, now[e].x), was[e].y, part(was[e].z, now[e].z)));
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
            if seen.arrived.is_none() && common::arrived(&self.runner, self.ends[lead]).is_some() {
                seen.arrived = Some(n);
            }
        }
        self.close(lead, goal, &mut seen);
        seen
    }

    fn close(&self, lead: usize, goal: Vec3, seen: &mut Seen) {
        seen.short = common::dist(self.feet(lead), goal);
        seen.held = self.hands.held;
        seen.ended = (self.runner.ended.get(&self.ends[lead]))
            .map(|(_, p)| matches!(p, replica::host::Progress::Done));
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
fn begun(
    name: &[u8],
    load: Load,
    rule: Rule,
    lead: usize,
    goal: [i64; 2],
    turn: Option<[i64; 2]>,
) -> Crew {
    let half = load.half_length + BEYOND;
    let mut crew = Crew::new(name, load, rule, [-half, 0], [half, 0]);
    let offset = if lead == 0 {
        [2 * half, 0]
    } else {
        [-2 * half, 0]
    };
    crew.walk(lead, goal, turn.map(|t| turned(offset, t)));
    crew
}

fn run(
    name: &[u8],
    load: Load,
    rule: Rule,
    lead: usize,
    goal: [i64; 2],
    turn: Option<[i64; 2]>,
) -> Seen {
    begun(name, load, rule, lead, goal, turn).watch(lead, goal, 160)
}

fn mm(v: i64) -> String {
    format!("{}.{:03}", v / 1000, v % 1000)
}

fn say(what: &str, s: &Seen) {
    let grew = [0, 1].map(|k| s.deepest[k] - s.began[k]);
    let at_ticks = [0, 1].map(|k| s.at_ticks[k] - s.began[k]);
    println!(
        "TURN {what}: began {} {} | deeper by {} {} (tick {}) | at ticks {} {} | span {}..{} | reach {} | arrived {:?} short {} | stood {} ended {:?}",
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
        s.held,
        s.ended,
    );
}

/// The walks read: the issue's (the front goes 1 m toward the back and 0.2 m across, the crew turning to (-2000,
/// 800)), its mirror, the same with the sheet, the back leading the same turn, a pivot on a short walk, and two
/// straight walks, the leader going away from the other and toward it.
fn walks() -> Vec<(&'static str, Load, usize, [i64; 2], Option<[i64; 2]>)> {
    let p = plank().half_length + BEYOND;
    let s = sheet().half_length + BEYOND;
    let c = crate_load().half_length + BEYOND;
    vec![
        (
            "plank, front inward, turn left",
            plank(),
            0,
            [-p + 1_000_000, 200_000],
            Some([2_000_000, -800_000]),
        ),
        (
            "plank, front inward, turn right",
            plank(),
            0,
            [-p + 1_000_000, -200_000],
            Some([2_000_000, 800_000]),
        ),
        (
            "sheet, front inward, turn left",
            sheet(),
            0,
            [-s + 1_000_000, 200_000],
            Some([2_000_000, -800_000]),
        ),
        (
            "sheet, front inward, turn right",
            sheet(),
            0,
            [-s + 1_000_000, -200_000],
            Some([2_000_000, 800_000]),
        ),
        (
            "plank, back inward, turn left",
            plank(),
            1,
            [p - 1_000_000, 200_000],
            Some([-2_000_000, -800_000]),
        ),
        (
            "plank, pivot on a short walk",
            plank(),
            0,
            [-p + 400_000, 0],
            Some([0, -2_000_000]),
        ),
        (
            "plank, straight, leader away",
            plank(),
            0,
            [-p - 3_000_000, 0],
            None,
        ),
        (
            "plank, straight, leader toward",
            plank(),
            0,
            [-p + 2_000_000, 0],
            None,
        ),
        (
            "sheet, straight, leader toward",
            sheet(),
            0,
            [-s + 2_000_000, 0],
            None,
        ),
        (
            "plank, quarter turn on a 2 m walk",
            plank(),
            0,
            [-p - 1_500_000, 1_300_000],
            Some([0, -2_000_000]),
        ),
        (
            "plank, half turn on a short walk",
            plank(),
            0,
            [-p - 400_000, 0],
            Some([-2_000_000, -10_000]),
        ),
        (
            "crate, quarter turn on a short walk",
            crate_load(),
            0,
            [-c - 400_000, 0],
            Some([0, 2_000_000]),
        ),
        (
            "crate, front inward, turn left",
            crate_load(),
            0,
            [-c + 600_000, 300_000],
            Some([2_000_000, -1_500_000]),
        ),
    ]
}

/// How much deeper a load may read and still be no deeper (`clear`'s own allowance for rounded turns), µm.
const READ: i64 = 1_000;

fn no_deeper(what: &str, s: &Seen) {
    for k in 0..2 {
        assert!(
            s.deepest[k] <= s.began[k] + READ,
            "{what}: the load went {} µm deeper into carrier {k} (tick {})",
            s.deepest[k] - s.began[k],
            s.at
        );
    }
    assert!(
        s.reach <= GRIP_REACH,
        "{what}: a grip out of reach, {}",
        s.reach
    );
}

/// The rule: on every walk the load is never deeper in either carrier than as the walk began, at a tick or between
/// two, the walk ends done, the crew is never stood, and each grip stays in its carrier's reach. The same walks with
/// the common step unchecked and with the check alone are said beside it.
#[test]
fn a_crew_that_steps_together_never_takes_its_load_deeper_into_a_carrier() {
    for (k, (what, load, lead, goal, turn)) in walks().into_iter().enumerate() {
        let name = format!("carry-turn-{k}");
        let seen = run(name.as_bytes(), load, Rule::Together, lead, goal, turn);
        say(what, &seen);
        no_deeper(what, &seen);
        assert_eq!(seen.ended, Some(true), "{what}: the walk did not end done");
        assert_eq!(seen.held, 0, "{what}: the crew was stood");
        let unchecked = run(name.as_bytes(), load, Rule::Unchecked, lead, goal, turn);
        say(&format!("{what} [unchecked]"), &unchecked);
        let alone = run(name.as_bytes(), load, Rule::CheckOnly, lead, goal, turn);
        say(&format!("{what} [check alone]"), &alone);
        // The check alone never lets the load deeper either: what it costs is said above.
        no_deeper(&format!("{what} [check alone]"), &alone);
    }
}

/// The carrier that should keep its place has no order (it never began, or stalled): the leader's walk toward it is
/// stood by the check, tick after tick, and the load is never deeper. The leader walking away is not stood: the
/// load only comes away from both.
#[test]
fn a_carrier_that_does_not_follow_is_never_walked_into() {
    for (what, goal, stood) in [("toward", 1_000_000, true), ("away", -1_000_000, false)] {
        let (load, half) = (plank(), plank().half_length + BEYOND);
        let mut crew = Crew::new(
            b"carry-turn-stalled",
            load,
            Rule::Together,
            [-half, 0],
            [half, 0],
        );
        let goal = [-half + goal, 0];
        let body = *crew.runner.controller.body(crew.ends[0]).unwrap();
        let to = at(goal[0], goal[1]);
        common::walk(
            &mut crew.runner,
            &mut crew.town,
            body,
            SPEED,
            crew.ground,
            to,
        )
        .unwrap();
        let seen = crew.watch(0, goal, 40);
        say(&format!("no follow, leader {what}"), &seen);
        no_deeper(what, &seen);
        assert_eq!(seen.held > 0, stood, "{what}: stood {}", seen.held);
        let back = crew.feet(1);
        assert_eq!(
            [back.x, back.z],
            [HERE[0] + half, HERE[1]],
            "{what}: the other never moved"
        );
    }
}

/// A stop in mid-turn (the leader's walk ended by the world) and a leave in mid-turn (the other's follow ended while
/// the leader walks on toward it): the load is never deeper.
#[test]
fn a_stop_and_a_leave_in_mid_turn_never_take_the_load_deeper() {
    let name = |n: &str| replica::encode::Name::new(n).unwrap();
    for (what, who) in [("stop", 0), ("leave", 1)] {
        let (load, half) = (plank(), plank().half_length + BEYOND);
        let goal = [-half + 1_000_000, 200_000];
        let mut crew = begun(
            format!("carry-turn-{what}").as_bytes(),
            load,
            Rule::Together,
            0,
            goal,
            Some([2_000_000, -800_000]),
        );
        let feet = [crew.feet(0), crew.feet(1)];
        let (began, reach) = crew.read(feet);
        let mut seen = Seen {
            began,
            deepest: began,
            at_ticks: began,
            reach,
            span: [common::dist(feet[0], feet[1]); 2],
            ..Seen::default()
        };
        for n in 1..=80 {
            if n == 7 {
                crew.runner.end(crew.ends[who], name("souls:test-ended"));
            }
            crew.tick(n, &mut seen);
        }
        crew.close(0, at(goal[0], goal[1]), &mut seen);
        say(&format!("{what} in mid-turn"), &seen);
        no_deeper(what, &seen);
    }
}

/// What the rule costs a tick, said for the record (`--nocapture`, in a release build): a crew's walk stepped with no
/// joint, the same stepped together with the check, and the check by itself.
#[test]
fn what_a_step_together_costs() {
    let timed = |rule: Option<Rule>| {
        let (load, half) = (plank(), plank().half_length + BEYOND);
        let mut crew = Crew::new(
            b"carry-turn-cost",
            load,
            rule.unwrap_or(Rule::Together),
            [-half, 0],
            [half, 0],
        );
        crew.walk(0, [-half - 3_000_000, 0], None);
        let began = std::time::Instant::now();
        for _ in 0..40 {
            match rule {
                Some(_) => {
                    let keeper = (crew.ends[1], (crew.ends[0], true));
                    crew.runner
                        .controller
                        .set_place_keepers([keeper].into_iter().collect());
                    crew.runner
                        .tick_jointly(&mut crew.town, &mut crew.hands)
                        .unwrap();
                }
                None => crew.runner.tick(&mut crew.town).unwrap(),
            }
        }
        began.elapsed().as_micros() / 40
    };
    let (mut alone, mut together) = (u128::MAX, u128::MAX);
    for _ in 0..5 {
        alone = alone.min(timed(None));
        together = together.min(timed(Some(Rule::Together)));
    }
    let (load, half) = (plank(), plank().half_length + BEYOND);
    let stands = |p: Vec3| Stands {
        body: common::id(1),
        feet: p,
        radius: 280_000,
        height: 1_750_000,
    };
    // One step of the check: the crew standing, walking straight, and turning as it walks.
    let step = |front: [i64; 2], back: [i64; 2]| {
        let feet = [
            [
                Vec3::new(-half, 0, 0),
                Vec3::new(-half + front[0], 0, front[1]),
            ],
            [Vec3::new(half, 0, 0), Vec3::new(half + back[0], 0, back[1])],
        ];
        let node = [0, 1].map(|k| Carry::pose_at(feet[0][k], feet[1][k], load.carried).unwrap());
        let holders = feet.map(|f| f.map(stands));
        let mut kept = Vec::new();
        clear::step_meets(&load, node, &holders, &mut kept).unwrap();
        let began = std::time::Instant::now();
        for _ in 0..10_000 {
            let met = clear::step_meets(&load, node, &holders, &mut kept).unwrap();
            assert_eq!(std::hint::black_box(met), None);
        }
        began.elapsed().as_nanos() / 10_000
    };
    println!(
        "COST a tick of the walk: no joint {alone} us, together with the check {together} us; the check, a step: standing {} ns, straight {} ns, turning {} ns",
        step([0, 0], [0, 0]),
        step([70_000, 0], [70_000, 0]),
        step([68_000, 16_000], [69_000, -87_000]),
    );
}
