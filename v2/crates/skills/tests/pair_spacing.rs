//! #8383. Drive the ordinary sent walk from the previous tick's positions. Only the host
//! knows the two sizes. The ground is open or a strip too narrow to pass a standing body.

use std::collections::BTreeMap;

use replica::effects::{Change, Event, Refusal};
use replica::encode::{Name, Value};
use replica::host::{Answer, Ask, F_SHORT, F_SHOULDER, Host, Near, Progress, Seen, Skill};
use replica::ids::{Id, Scope};
use replica::kinds::sizes::Size;
use replica::pose::{ControllerInput, Vec3};
use replica::time::Micros;
use skills::route::{AT_SPOT, DETOUR_AFTER, Leg, ON_SPOT, ROOM, Route, SLACK, STANDING};

const TICK: Micros = 50_000;
const SPEED: i64 = 1_400_000;

fn id(n: u64) -> Id {
    Id::new(Scope([9; 16]), n).unwrap()
}

fn gap(a: Vec3, b: Vec3) -> i64 {
    let x = i128::from(a.x - b.x);
    let z = i128::from(a.z - b.z);
    (x * x + z * z).isqrt() as i64
}

struct Ground {
    me: Id,
    at: Vec3,
    other: Near,
    second: Option<Near>,
    apart: Option<i64>,
    width: i64,
    fields: BTreeMap<u64, Value>,
    now: Micros,
    /// The world gives no preview of a step.
    blind: bool,
}

impl Ground {
    fn new(me: u64, at: Vec3, other: Vec3, apart: Option<i64>) -> Self {
        Self {
            me: id(me),
            at,
            second: None,
            other: Near {
                id: id(3 - me),
                position: other,
                velocity: Vec3::ZERO,
            },
            apart,
            width: i64::MAX,
            fields: BTreeMap::new(),
            now: 0,
            blind: false,
        }
    }

    /// Where the mover takes a step: as asked, cut at the edge.
    fn taken(&self, input: ControllerInput, dt: Micros) -> Vec3 {
        let v = input.velocity;
        Vec3::new(
            self.at.x + v.x * dt / 1_000_000,
            0,
            (self.at.z + v.z * dt / 1_000_000).clamp(-self.width, self.width),
        )
    }
}

impl Host for Ground {
    fn now(&self) -> Micros {
        self.now
    }
    fn body(&self) -> Id {
        self.me
    }
    fn read(&self, node: Id) -> Option<Seen> {
        (node == self.me).then(|| Seen {
            id: node,
            kind: Name::new("souls:body").unwrap(),
            parent: None,
            position: self.at,
            fields: self.fields.clone(),
        })
    }
    fn ask(&self, q: &Ask) -> Option<Answer> {
        match q {
            Ask::Toward { to, .. } => Some(Answer::Point(Vec3::new(
                to.x,
                0,
                to.z.clamp(-self.width, self.width),
            ))),
            Ask::Near { radius } => Some(Answer::Near(
                std::iter::once(self.other)
                    .chain(self.second)
                    .filter(|n| gap(self.at, n.position) <= *radius)
                    .collect(),
            )),
            Ask::Distance { .. } => None,
        }
    }
    fn apart(&self, other: Id) -> Option<i64> {
        assert!(other == self.other.id || self.second.is_some_and(|n| n.id == other));
        self.apart
    }
    fn set_timer(&mut self, _: Micros, _: Name) -> Id {
        unreachable!()
    }
    fn clear_timer(&mut self, _: Id) {}
    fn draw(&mut self) -> u64 {
        unreachable!()
    }
    fn step_position(&self, input: ControllerInput, dt: Micros) -> Option<Vec3> {
        (!self.blind).then(|| self.taken(input, dt))
    }
    fn control(&mut self, input: ControllerInput) {
        self.at = self.taken(input, TICK);
    }
    fn cross(&mut self, _: Id, _: i64) {
        unreachable!()
    }
    fn emit(&mut self, changes: Vec<Change>, _: Option<Event>) -> Result<(), Refusal> {
        for c in changes {
            if let Change::Set { field, to, .. } = c {
                self.fields.insert(field, to);
            }
        }
        Ok(())
    }
}

fn sent(to: Vec3) -> Route {
    let mut route = Route::sent(SPEED, TICK);
    route.spot_within = ON_SPOT;
    route.legs.push(Leg { to, link: None });
    route
}

fn step(mut ground: Ground, dx: i64, dz: i64) -> Vec3 {
    let p = ground.at;
    let mut route = sent(Vec3::new(p.x + dx, 0, p.z + dz));
    let _ = route.step(&mut ground);
    ground.at
}

#[test]
fn two_measured_approaches_keep_clear() {
    let min = Size::Medium.apart_mm(Size::Medium) * 1000;
    // Replay the unguarded 50 ms displacements as the last steps of walks to granted points.
    for (p, q, a, b) in [
        (
            Vec3::new(67_375_872, 0, -25_519_716),
            Vec3::new(67_732_000, 0, -26_250_000),
            [64_451, -12_990],
            [0, 0],
        ),
        (
            Vec3::new(68_282_627, 0, -25_837_501),
            Vec3::new(68_497_801, 0, -25_083_552),
            [54_325, -28_653],
            [56_381, -41_488],
        ),
    ] {
        assert!(gap(p, q) >= min);
        for me in [1, 2] {
            let moved = |distance| {
                let x = step(Ground::new(me, p, q, distance), a[0], a[1]);
                let y = step(Ground::new(3 - me, q, p, distance), b[0], b[1]);
                gap(x, y)
            };
            assert!(moved(None) < min);
            assert!(moved(Some(min)) >= min);
        }
    }
}

#[test]
fn the_first_step_along_either_edge_keeps_its_half_of_the_gap() {
    let min = Size::Medium.apart_mm(Size::Medium) * 1000;
    for side in [-1, 1] {
        let p = Vec3::new(0, 0, side * 330_000);
        let q = Vec3::new(450_000, 0, -p.z);
        let mut g = Ground::new(1, p, q, Some(min));
        g.width = 330_000;
        let end = step(g, 1_000_000, 0);
        assert!(end.x > p.x && end.z == p.z);
        assert!(2 * gap(end, q) >= gap(p, q) + min, "{p:?} -> {end:?}");
    }
}

fn x(at: i64) -> Vec3 {
    Vec3::new(at, 0, 0)
}

#[test]
fn each_pair_can_approach_and_leave_a_crowd() {
    for a in Size::ALL {
        for b in Size::ALL {
            let min = a.apart_mm(b) * 1000;
            let q = x(min + 60_000);
            let p = step(Ground::new(1, x(0), q, Some(min)), 500_000, 0);
            let r = step(Ground::new(2, q, x(0), Some(min)), -500_000, 0);
            assert!(p.x > 0 && r.x < q.x && r.x - p.x >= min, "{a:?} {b:?}");
            let crowded = || Ground::new(1, x(0), x(min - 5_000), Some(min));
            assert!(step(crowded(), 500_000, 0).x <= 0);
            assert_eq!(step(crowded(), -500_000, 0), x(-70_000));
        }
    }
}

#[test]
fn an_open_detour_arrives_and_a_narrow_strip_ends_short() {
    let min = Size::Large.apart_mm(Size::Medium) * 1000;
    for narrow in [false, true] {
        let goal = x(2_800_000);
        let mut route = sent(goal);
        let mut g = Ground::new(1, x(0), x(1_100_000), Some(min));
        if narrow {
            g.width = 50_000;
        }
        let mut end = Progress::Going;
        for _ in 0..240 {
            end = route.step(&mut g);
            assert!(gap(g.at, g.other.position) >= min, "{:?}", g.at);
            if end != Progress::Going {
                break;
            }
            g.now += TICK;
        }
        assert_eq!(end, Progress::Done, "narrow={narrow}, {:?}", g.at);
        assert_eq!(g.fields.contains_key(&F_SHORT), narrow);
        if narrow {
            assert!(g.at.x < g.other.position.x);
        } else {
            assert!(gap(g.at, goal) <= AT_SPOT);
        }
    }
}

#[test]
fn a_seat_without_class_spacing_and_a_named_shoulder_keep_their_own_rules() {
    let min = Size::Medium.apart_mm(Size::Medium) * 1000;
    let at = x(0);
    let other = x(440_000);
    let beside = step(Ground::new(1, at, other, None), 500_000, 0);
    assert!(beside.x > 0 && beside.x < SPEED * TICK / 1_000_000);
    assert!(gap(beside, other) >= 2 * ROOM + SLACK);
    let mut g = Ground::new(1, at, other, Some(min));
    g.fields
        .insert(F_SHOULDER, Value::Array(vec![g.other.id.to_value()]));
    let mut route = sent(x(5_000_000));
    assert_eq!(route.step(&mut g), Progress::Going);
    assert_eq!(g.at, x(70_000));
    assert!(gap(g.at, other) >= ROOM + SLACK);
    g.at = at;
    g.other.velocity = x(1);
    let mut route = sent(x(5_000_000));
    assert_eq!(route.step(&mut g), Progress::Going);
    assert!(g.at.x <= 0, "a moving body cannot be squeezed past");
}

#[test]
fn a_body_just_beyond_the_goal_can_keep_it_until_it_leaves() {
    // The other body stands 600 mm past the goal, closer than the 890 mm this pair
    // needs. From the guard's boundary the goal itself is nearer than that body.
    let min = Size::Medium.apart_mm(Size::Large) * 1000;
    let goal = x(500_000);
    let mut g = Ground::new(1, x(0), x(1_100_000), Some(min));
    let mut route = sent(goal);
    for _ in 0..(STANDING + DETOUR_AFTER) {
        if route.step(&mut g) == Progress::Done {
            break;
        }
        assert!(gap(g.at, g.other.position) >= min);
        g.now += TICK;
    }
    assert_eq!(g.fields.get(&F_SHORT), Some(&Value::Uint(1)));
    assert!(g.at.x < goal.x);

    g.fields.clear();
    g.other.position = x(5_000_000);
    let mut retry = sent(goal);
    for _ in 0..10 {
        if retry.step(&mut g) == Progress::Done {
            break;
        }
        g.now += TICK;
    }
    assert!(gap(g.at, goal) <= ON_SPOT);
    assert!(!g.fields.contains_key(&F_SHORT));
}

#[test]
fn a_clear_approach_finishes_the_last_fraction_of_a_stride() {
    let goal = x(SPEED * TICK / 1_000_000 + ON_SPOT / 2);
    let mut g = Ground::new(1, x(0), x(3_000_000), None);
    let mut route = sent(goal);
    for _ in 0..2 {
        assert_eq!(route.step(&mut g), Progress::Going);
        g.now += TICK;
    }
    assert_eq!(g.at, goal);
    assert_eq!(route.step(&mut g), Progress::Done);
}

#[test]
fn a_place_beyond_a_narrow_gap_is_approached_from_the_open_side() {
    let room = Size::Standard.apart_mm(Size::Standard) * 1000;
    // Two standing neighbours are 849 mm apart. Both leave the destination
    // free but there is no space for a third body to pass between them.
    for sign in [-1_i64, 1] {
        let point = |x: i64, z: i64| Vec3::new(sign * x, 0, z);
        let people = [point(0, -600_000), point(-600_000, 0)];
        let goal = point(0, 600_000);
        let mut g = Ground::new(1, point(-1_300_000, -1_500_000), people[0], Some(room));
        g.second = Some(Near {
            id: id(3),
            position: people[1],
            velocity: Vec3::ZERO,
        });
        let mut route = sent(goal);
        for _ in 0..4_000_000 / TICK {
            let before = g.at;
            let status = route.step(&mut g);
            assert!(gap(before, g.at) <= SPEED * TICK / 1_000_000 + 1);
            for other in people {
                assert!(gap(g.at, other) >= room);
            }
            if status == Progress::Done {
                break;
            }
            g.now += TICK;
        }
        assert!(gap(g.at, goal) <= ON_SPOT, "{:?}", g.at);
        assert!(!g.fields.contains_key(&F_SHORT));
    }
}

/// #8875: a walker along a wall, a body standing ahead of it and off the wall. The walk's push away from that body
/// points partly into the wall, which the guard counts as moving away; the mover takes that part off at the wall, and
/// what is left carries the walker toward the body. The guard reads the step the mover would take before it walks, so
/// no tick of an ordinary walk ends nearer the body than both radii and slack (two moving bodies each keep half).
#[test]
fn a_walk_along_a_wall_keeps_its_room_from_a_body_ahead_when_the_wall_turns_its_step() {
    const WALL: i64 = 600_000;
    let room = 2 * ROOM + SLACK;
    let mut closest = i64::MAX;
    for (dx, dz) in [
        (150_000, 280_000),
        (200_000, 250_000),
        (250_000, 200_000),
        (100_000, 310_000),
        (280_000, 150_000),
        (300_000, 100_000),
        (310_000, 60_000),
    ] {
        let start = Vec3::new(0, 0, WALL);
        let other = Vec3::new(dx, 0, WALL - dz);
        assert!(gap(start, other) >= room, "starts with its room");
        let mut g = Ground::new(1, start, other, None);
        g.width = WALL;
        let mut route = Route::new(
            vec![Leg {
                to: Vec3::new(3_000_000, 0, WALL),
                link: None,
            }],
            SPEED,
            TICK,
        );
        for _ in 0..40 {
            let _ = route.step(&mut g);
            g.now += TICK;
            closest = closest.min(gap(g.at, other));
            assert!(
                gap(g.at, other) >= room,
                "from ({dx}, {dz}) off the wall: {} µm at {:?}",
                gap(g.at, other),
                g.at
            );
        }
    }
    println!("#8875 along the wall: nearest {closest} µm");
}

/// #8875: two walkers, one along the wall and one coming the other way just off it, each guarding against where the
/// other stood at the tick's start: neither tick ends with the two nearer than both radii and slack, wherever the
/// wall turns a step.
#[test]
fn two_walkers_meeting_along_a_wall_keep_their_room() {
    const WALL: i64 = 600_000;
    let room = 2 * ROOM + SLACK;
    let mut closest = i64::MAX;
    for (dx, dz) in [(400_000, 60_000), (500_000, 150_000), (450_000, 250_000)] {
        let mut at = [Vec3::new(0, 0, WALL), Vec3::new(dx, 0, WALL - dz)];
        let mut moved = [Vec3::ZERO; 2];
        let mut routes = [
            Route::new(
                vec![Leg {
                    to: Vec3::new(3_000_000, 0, WALL),
                    link: None,
                }],
                SPEED,
                TICK,
            ),
            Route::new(
                vec![Leg {
                    to: Vec3::new(-3_000_000, 0, WALL - dz),
                    link: None,
                }],
                SPEED,
                TICK,
            ),
        ];
        let mut now = 0;
        for _ in 0..40 {
            let was = at;
            for k in 0..2 {
                let mut g = Ground::new(k as u64 + 1, was[k], was[1 - k], None);
                g.other.velocity = moved[1 - k];
                g.width = WALL;
                g.now = now;
                let _ = routes[k].step(&mut g);
                at[k] = g.at;
            }
            for k in 0..2 {
                moved[k] = Vec3::new(
                    (at[k].x - was[k].x) * 1_000_000 / TICK,
                    0,
                    (at[k].z - was[k].z) * 1_000_000 / TICK,
                );
            }
            now += TICK;
            closest = closest.min(gap(at[0], at[1]));
            assert!(
                gap(at[0], at[1]) >= room,
                "from ({dx}, {dz}): {} µm at {:?}",
                gap(at[0], at[1]),
                at
            );
        }
    }
    println!("#8875 two along the wall: nearest {closest} µm");
}

/// #8875: on open ground the mover takes every step as asked, so reading its preview changes no walk: a walker with a
/// body at every place round it, at the guard's last half-gap or already inside its room, steps as it does in a world
/// with no preview. (Judged again as taken, a step along the very edge of a room was refused over the mover's last µm.)
#[test]
fn on_open_ground_the_preview_changes_no_step() {
    let mut stopped = 0;
    for far in (290_000..=420_000i64).step_by(1_300) {
        for k in 0..72i64 {
            let turn = k as f64 * std::f64::consts::TAU / 72.0 + 0.013;
            let other = Vec3::new(
                (far as f64 * turn.cos()) as i64,
                0,
                (far as f64 * turn.sin()) as i64,
            );
            let end = |blind| {
                let mut g = Ground::new(1, Vec3::ZERO, other, None);
                g.blind = blind;
                let to = Vec3::new(3_000_000, 0, 700_000);
                let mut route = Route::new(vec![Leg { to, link: None }], SPEED, TICK);
                let _ = route.step(&mut g);
                g.at
            };
            let (seen, blind) = (end(false), end(true));
            assert_eq!(seen, blind, "a body at {other:?}");
            stopped += usize::from(seen == Vec3::ZERO);
        }
    }
    println!("#8875 open ground: {stopped} first steps are a wait either way");
}
