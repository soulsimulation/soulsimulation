//! #9192: right of way in a passage, at the walk's own step. Two parties meet where neither can go round the other.
//! The one without the right of way walks back along its own way to a place with room beside its line, steps in and
//! stands there; the other passes, never inside the walk's room. A party is a body and those it moves as one with
//! (`Host::party`): a crew that carries a load goes before a walker with free hands, whatever their ids; two hand in
//! hand give way together; and of two crews that meet only one walks back.
//!
//! The host is a fake: a passage with a bay on each side of the meeting place, a mover that slides the part of a step
//! past the ground's edge along it, and followers that keep their place by their leader as a standing order would,
//! never stepping nearer a body of another party than the walk's room.

use std::collections::BTreeMap;

use replica::effects::{Change, Event, Refusal, read_id};
use replica::encode::{Name, Value};
use replica::host::{Answer, Ask, F_GIVES_WAY, Host, Near, Party, Progress, Seen, Skill};
use replica::ids::{Id, Scope};
use replica::pose::{ControllerInput, Vec3};
use replica::time::Micros;
use skills::route::{Leg, ROOM, Route, SLACK};

const TICK: Micros = 50_000;
const SPEED: i64 = 1_400_000;
const STEP: i64 = SPEED * TICK / 1_000_000;
/// What the walk's guard keeps between two bodies, a millimetre off for its rounding.
const KEPT: i64 = 2 * ROOM + SLACK - 1_000;
/// The bays: each side of the meeting place, 1.2 to 3.6 m from it, 1.6 m deep, on both sides of the passage.
const BAYS: [(i64, i64); 2] = [(-3_600_000, -1_200_000), (1_200_000, 3_600_000)];
const DEEP: i64 = 1_600_000;

fn id(n: u64) -> Id {
    Id::new(Scope([9; 16]), n).expect("an id")
}

/// The ground: a passage along x whose centre line a body's centre keeps within `half` of, and the bays.
#[derive(Clone, Copy)]
struct Ground {
    half: i64,
}

impl Ground {
    fn on(&self, p: Vec3) -> bool {
        p.z.abs() <= self.half
            || (p.z.abs() <= self.half + DEEP && BAYS.iter().any(|(a, b)| (*a..=*b).contains(&p.x)))
    }
    /// Where a step from `from` to `to` ends: there, or with the part past the ground's edge taken off (a slide along
    /// the edge), or where it began.
    fn moved(&self, from: Vec3, to: Vec3) -> Vec3 {
        [to, Vec3::new(to.x, 0, from.z), Vec3::new(from.x, 0, to.z)]
            .into_iter()
            .find(|q| self.on(*q))
            .unwrap_or(from)
    }
    /// Whether the straight walk from `a` to `b` stays on the ground, looked at every 25 mm.
    fn straight(&self, a: Vec3, b: Vec3) -> bool {
        let l = apart(a, b);
        let n = (l / 25_000).max(1);
        (0..=n).all(|k| {
            self.on(Vec3::new(
                a.x + (b.x - a.x) * k / n,
                0,
                a.z + (b.z - a.z) * k / n,
            ))
        })
    }
}

/// A body as the others see it: as of the last tick.
#[derive(Clone)]
struct Was {
    at: Vec3,
    velocity: Vec3,
    fields: BTreeMap<u64, Value>,
}

/// One body's view for one tick: itself now, the others as they were, and who moves as one with whom.
struct View<'a> {
    body: Id,
    now: Micros,
    ground: Ground,
    was: &'a BTreeMap<Id, Was>,
    parties: &'a [(Vec<Id>, bool)],
    input: Option<ControllerInput>,
    set: Vec<(u64, Value)>,
}

impl Host for View<'_> {
    fn now(&self) -> Micros {
        self.now
    }
    fn body(&self) -> Id {
        self.body
    }
    fn read(&self, node: Id) -> Option<Seen> {
        let w = self.was.get(&node)?;
        Some(Seen {
            id: node,
            kind: Name::new("souls:body").expect("a name"),
            parent: None,
            position: w.at,
            fields: w.fields.clone(),
        })
    }
    fn ask(&self, q: &Ask) -> Option<Answer> {
        let me = self.was[&self.body].at;
        match q {
            // A point a straight walk reaches is walked to straight. Any other is walked to by the passage's centre
            // line: first out of a bay to the line, then along it to beside the point.
            Ask::Toward { to, .. } => Some(Answer::Point(if self.ground.straight(me, *to) {
                *to
            } else if me.z.abs() > self.ground.half {
                Vec3::new(me.x, 0, 0)
            } else {
                Vec3::new(to.x, 0, me.z)
            })),
            Ask::Near { radius } => Some(Answer::Near(
                self.was
                    .iter()
                    .filter(|(i, w)| {
                        **i != self.body
                            && (w.at.x - me.x).abs() <= *radius
                            && (w.at.z - me.z).abs() <= *radius
                    })
                    .map(|(i, w)| Near {
                        id: *i,
                        position: w.at,
                        velocity: w.velocity,
                    })
                    .collect(),
            )),
            Ask::Distance { .. } => None,
        }
    }
    fn step_position(&self, input: ControllerInput, dt: Micros) -> Option<Vec3> {
        let me = self.was[&self.body].at;
        let to = Vec3::new(
            me.x + input.velocity.x * dt / 1_000_000,
            0,
            me.z + input.velocity.z * dt / 1_000_000,
        );
        Some(self.ground.moved(me, to))
    }
    fn party(&self, node: Id) -> Party {
        self.parties
            .iter()
            .find(|(of, _)| of.contains(&node))
            .map_or_else(Party::default, |(of, load)| Party {
                with: of.iter().copied().filter(|i| *i != node).collect(),
                load: *load,
            })
    }
    fn set_timer(&mut self, _after: Micros, _name: Name) -> Id {
        self.body
    }
    fn clear_timer(&mut self, _timer: Id) {}
    fn draw(&mut self) -> u64 {
        4
    }
    fn control(&mut self, input: ControllerInput) {
        self.input = Some(input);
    }
    fn cross(&mut self, _link: Id, _speed: i64) {}
    fn emit(&mut self, changes: Vec<Change>, _meaning: Option<Event>) -> Result<(), Refusal> {
        for c in changes {
            if let Change::Set { field, to, .. } = c {
                self.set.push((field, to));
            }
        }
        Ok(())
    }
}

fn apart(a: Vec3, b: Vec3) -> i64 {
    let (x, z) = (i128::from(a.x - b.x), i128::from(a.z - b.z));
    (x * x + z * z).isqrt() as i64
}

/// A party of the scene: its leader's walk from `from` to `to`, and each follower with its place from the leader.
struct Cast {
    lead: Id,
    from: Vec3,
    to: Vec3,
    followers: Vec<(Id, [i64; 2])>,
    load: bool,
}

/// What a scene came to.
struct Outcome {
    /// Each leader, in the cast's order: the tick its walk was done at its goal.
    arrived: Vec<Option<i64>>,
    /// The nearest two bodies of different parties came, µm.
    nearest: i64,
    /// Each leader: the ticks its body named one it gives way to.
    named: Vec<i64>,
    /// Each leader: how far back along the passage from its farthest point it ever went, µm.
    back: Vec<i64>,
    /// The farthest a follower ever was from its place by its leader, µm.
    strayed: i64,
}

/// Runs the cast in a passage of `half` for at most `ticks`: every leader by the walk skill, every follower toward its
/// place by its leader as that one stood a tick ago, a step at walking speed at most, where the ground lets it.
fn scene(half: i64, cast: &[Cast], ticks: i64) -> Outcome {
    let ground = Ground { half };
    let parties: Vec<(Vec<Id>, bool)> = cast
        .iter()
        .map(|c| {
            let mut of = vec![c.lead];
            of.extend(c.followers.iter().map(|(i, _)| *i));
            (of, c.load)
        })
        .collect();
    let party_of = |i: Id| parties.iter().position(|(of, _)| of.contains(&i));
    let mut was: BTreeMap<Id, Was> = BTreeMap::new();
    for c in cast {
        let still = |at| Was {
            at,
            velocity: Vec3::ZERO,
            fields: BTreeMap::new(),
        };
        was.insert(c.lead, still(c.from));
        for (f, o) in &c.followers {
            was.insert(*f, still(Vec3::new(c.from.x + o[0], 0, c.from.z + o[1])));
        }
    }
    assert!(
        was.values().all(|w| ground.on(w.at)),
        "all start on the ground"
    );
    let mut runs: Vec<Option<Route>> = cast
        .iter()
        .map(|c| {
            Some(Route::new(
                vec![Leg {
                    to: c.to,
                    link: None,
                }],
                SPEED,
                TICK,
            ))
        })
        .collect();
    let mut out = Outcome {
        arrived: vec![None; cast.len()],
        nearest: i64::MAX,
        named: vec![0; cast.len()],
        back: vec![0; cast.len()],
        strayed: 0,
    };
    // How far along its way each leader got at the most, µm.
    let mut far = vec![0i64; cast.len()];
    let mut now = 0;
    for tick in 0..ticks {
        let mut next = was.clone();
        let step = |me: &mut Was, v: Vec3| {
            let to = Vec3::new(
                me.at.x + v.x * TICK / 1_000_000,
                0,
                me.at.z + v.z * TICK / 1_000_000,
            );
            let at = ground.moved(me.at, to);
            me.velocity = Vec3::new(
                (at.x - me.at.x) * 1_000_000 / TICK,
                0,
                (at.z - me.at.z) * 1_000_000 / TICK,
            );
            me.at = at;
        };
        for (k, c) in cast.iter().enumerate() {
            if let Some(run) = runs[k].as_mut() {
                let mut host = View {
                    body: c.lead,
                    now,
                    ground,
                    was: &was,
                    parties: &parties,
                    input: None,
                    set: Vec::new(),
                };
                let end = run.step(&mut host);
                let me = next.get_mut(&c.lead).expect("a body");
                for (field, to) in host.set {
                    me.fields.insert(field, to);
                }
                step(me, host.input.map_or(Vec3::ZERO, |i| i.velocity));
                if end != Progress::Going {
                    if end == Progress::Done && apart(me.at, c.to) < 300_000 {
                        out.arrived[k] = Some(tick);
                    }
                    me.velocity = Vec3::ZERO;
                    runs[k] = None;
                }
            }
            // Each follower: toward its place by the leader as it stood a tick ago.
            for (f, o) in &c.followers {
                let lead = was[&c.lead].at;
                let place = Vec3::new(lead.x + o[0], 0, lead.z + o[1]);
                let me = next.get_mut(f).expect("a body");
                let d = [place.x - me.at.x, place.z - me.at.z];
                let l = apart(place, me.at);
                out.strayed = out.strayed.max(l);
                let v = if l == 0 {
                    Vec3::ZERO
                } else {
                    let s = SPEED.min(l * 1_000_000 / TICK);
                    Vec3::new(d[0] * s / l, 0, d[1] * s / l)
                };
                // It keeps the walk's room from every body of another party: a step that would end nearer one, and
                // nearer than it is, is not taken.
                let to = Vec3::new(
                    me.at.x + v.x * TICK / 1_000_000,
                    0,
                    me.at.z + v.z * TICK / 1_000_000,
                );
                let at = me.at;
                let held = was.iter().any(|(i, w)| {
                    party_of(*i) != party_of(*f)
                        && apart(to, w.at) < 2 * ROOM + SLACK
                        && apart(to, w.at) < apart(at, w.at)
                });
                step(me, if held { Vec3::ZERO } else { v });
            }
        }
        was = next;
        now += TICK;
        for (k, c) in cast.iter().enumerate() {
            let me = &was[&c.lead];
            let names = me
                .fields
                .get(&F_GIVES_WAY)
                .is_some_and(|v| read_id(v).is_ok());
            out.named[k] += i64::from(names);
            // Along its way: toward its goal's side of the passage.
            let along = (me.at.x - c.from.x) * (c.to.x - c.from.x).signum();
            far[k] = far[k].max(along);
            out.back[k] = out.back[k].max(far[k] - along);
        }
        for (a, wa) in &was {
            for (b, wb) in was.range(*a..).skip(1) {
                if party_of(*a) != party_of(*b) {
                    out.nearest = out.nearest.min(apart(wa.at, wb.at));
                }
            }
        }
        if runs.iter().all(Option::is_none) {
            break;
        }
    }
    println!(
        "#9192 passage: arrived {:?}, nearest {} mm, named {:?} ticks, back {:?} mm, strayed {} mm",
        out.arrived,
        out.nearest / 1000,
        out.named,
        out.back.iter().map(|b| b / 1000).collect::<Vec<_>>(),
        out.strayed / 1000
    );
    out
}

/// A walker with free hands and the lower id meets a crew of two that carries a load along the passage. The walker
/// gives way: it walks back to the bay behind it and stands in; the crew goes on without walking back, and the walker
/// then arrives. Nobody comes inside the walk's room.
#[test]
fn c9192_a_walker_gives_way_to_a_crew_with_a_load() {
    let out = scene(
        109_000,
        &[
            Cast {
                lead: id(1),
                from: Vec3::new(-3_000_000, 0, 0),
                to: Vec3::new(6_000_000, 0, 0),
                followers: Vec::new(),
                load: false,
            },
            Cast {
                lead: id(5),
                from: Vec3::new(3_000_000, 0, 0),
                to: Vec3::new(-6_000_000, 0, 0),
                // The other carrier walks behind, the load between them.
                followers: vec![(id(6), [1_000_000, 0])],
                load: true,
            },
        ],
        1200,
    );
    assert!(
        out.arrived.iter().all(Option::is_some),
        "the crew and the walker both arrive: {:?}",
        out.arrived
    );
    assert!(out.nearest >= KEPT, "nearest {} um", out.nearest);
    assert!(
        out.back[0] >= 500_000,
        "the walker walked back: {} um",
        out.back[0]
    );
    assert!(
        out.named[1] == 0 && out.back[1] < 2 * STEP,
        "the crew never gives way and never walks back: named {} ticks, back {} um",
        out.named[1],
        out.back[1]
    );
}

/// Two hand in hand, one behind the other in a passage one body wide, with the higher ids, meet a walker. They give
/// way together: the one that leads walks back, the one it holds with it, to the bay behind them, where both stand
/// clear of the walker's line, and the one held is never left behind. The walker passes without walking back, and all
/// arrive.
#[test]
fn c9192_two_hand_in_hand_give_way_together() {
    let out = scene(
        109_000,
        &[
            Cast {
                lead: id(1),
                from: Vec3::new(-3_000_000, 0, 0),
                to: Vec3::new(6_000_000, 0, 0),
                followers: Vec::new(),
                load: false,
            },
            Cast {
                lead: id(5),
                from: Vec3::new(3_000_000, 0, 0),
                to: Vec3::new(-6_000_000, 0, 0),
                followers: vec![(id(6), [600_000, 0])],
                load: false,
            },
        ],
        1200,
    );
    assert!(
        out.arrived.iter().all(Option::is_some),
        "the pair and the walker all arrive: {:?}",
        out.arrived
    );
    assert!(out.nearest >= KEPT, "nearest {} um", out.nearest);
    assert!(
        out.back[1] >= 500_000 && out.named[1] > 0,
        "the pair's leader walked back: {} um, named {} ticks",
        out.back[1],
        out.named[1]
    );
    assert!(
        out.named[0] == 0 && out.back[0] < 2 * STEP,
        "the walker never gives way: named {} ticks, back {} um",
        out.named[0],
        out.back[0]
    );
    assert!(
        out.strayed <= 4 * STEP,
        "the one held is never left behind: {} um from its place",
        out.strayed
    );
}

/// Two crews that each carry a load meet. The order is strict: the party with the lowest id goes, the other walks
/// back, and never both.
#[test]
fn c9192_of_two_crews_that_meet_only_one_walks_back() {
    let out = scene(
        109_000,
        &[
            Cast {
                lead: id(2),
                from: Vec3::new(-3_000_000, 0, 0),
                to: Vec3::new(6_000_000, 0, 0),
                followers: vec![(id(1), [-1_000_000, 0])],
                load: true,
            },
            Cast {
                lead: id(3),
                from: Vec3::new(3_000_000, 0, 0),
                to: Vec3::new(-6_000_000, 0, 0),
                followers: vec![(id(4), [1_000_000, 0])],
                load: true,
            },
        ],
        1200,
    );
    assert!(
        out.arrived.iter().all(Option::is_some),
        "both crews arrive: {:?}",
        out.arrived
    );
    assert!(out.nearest >= KEPT, "nearest {} um", out.nearest);
    assert!(
        out.back[0] < 2 * STEP && out.back[1] >= 500_000,
        "only the crew with the higher lowest id walks back: {:?} um",
        out.back
    );
}
