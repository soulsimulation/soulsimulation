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
use skills::route::{
    AT_SPOT, DETOUR_AFTER, Leg, ON_SPOT, QUEUE_GROUND, ROOM, Route, SLACK, STANDING,
};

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
    /// Where the ground ends behind the walk.
    wall: i64,
    /// Where a link ends on this ground, if one does (#9251).
    link: Option<Vec3>,
    /// How many times the walk has asked whether a point is in the way of it.
    asked: std::cell::Cell<usize>,
    fields: BTreeMap<u64, Value>,
    now: Micros,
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
            wall: i64::MIN,
            link: None,
            asked: std::cell::Cell::new(0),
            fields: BTreeMap::new(),
            now: 0,
        }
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
                to.x.max(self.wall),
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
    fn in_passage(&self, at: Vec3, more: i64) -> bool {
        self.asked.set(self.asked.get() + 1);
        self.link.is_some_and(|l| gap(at, l) < 700_000 + more)
    }
    fn set_timer(&mut self, _: Micros, _: Name) -> Id {
        unreachable!()
    }
    fn clear_timer(&mut self, _: Id) {}
    fn draw(&mut self) -> u64 {
        unreachable!()
    }
    fn step_position(&self, input: ControllerInput, dt: Micros) -> Option<Vec3> {
        let v = input.velocity;
        Some(Vec3::new(
            (self.at.x + v.x * dt / 1_000_000).max(self.wall),
            0,
            (self.at.z + v.z * dt / 1_000_000).clamp(-self.width, self.width),
        ))
    }
    fn control(&mut self, input: ControllerInput) {
        self.at = self.step_position(input, TICK).unwrap();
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

/// #9251: a body at rest shuts the only way, 1.7 m short of the goal. Away from any link the walk ends there, as near as
/// the crowd allows. On the ground where those stand who wait for a link it does not: it would shut in whoever is let in
/// next.
#[test]
fn i9251_the_crowd_ends_no_walk_short_where_a_links_queue_stands() {
    let min = Size::Standard.apart_mm(Size::Standard) * 1000;
    for (link, short) in [
        (None, true),
        (Some(x(-1_000_000)), false),
        (Some(x(-6_000_000)), true),
    ] {
        let mut route = sent(x(2_800_000));
        let mut g = Ground::new(1, x(0), x(1_100_000), Some(min));
        (g.width, g.link) = (50_000, link);
        let mut end = Progress::Going;
        for _ in 0..240 {
            end = route.step(&mut g);
            if end != Progress::Going {
                break;
            }
            g.now += TICK;
        }
        let ended = end == Progress::Done && g.fields.contains_key(&F_SHORT);
        assert_eq!(ended, short, "{link:?}: {end:?} at {:?}", g.at);
    }
}

/// #9251: its goal taken by a body at rest, on it or 300 mm short of it on the walk's side, a walk ends beside that body
/// where a link's queue stands too, outside its room, however large the two are.
#[test]
fn i9251_a_walk_whose_goal_is_taken_ends_beside_it_at_a_link_too() {
    for size in [Size::Standard, Size::Medium, Size::Large] {
        let min = size.apart_mm(size) * 1000;
        let goal = x(2_600_000);
        for (off, spot_within) in [
            (0, ON_SPOT),
            (0, AT_SPOT),
            (300_000, AT_SPOT),
            (300_000, ON_SPOT),
        ] {
            let mut route = sent(goal);
            route.spot_within = spot_within;
            let mut g = Ground::new(1, x(-1_000_000), x(goal.x - off), Some(min));
            // The goal lies just beyond the queue's ground, the walk's end on it.
            (g.width, g.link) = (50_000, Some(x(0)));
            let mut end = Progress::Going;
            for _ in 0..400 {
                end = route.step(&mut g);
                if end != Progress::Going {
                    break;
                }
                g.now += TICK;
            }
            let what = format!("{size:?}, {off} um off, {spot_within}: at {:?}", g.at);
            assert_eq!(end, Progress::Done, "{what}");
            assert!(g.fields.contains_key(&F_SHORT), "{what}");
            assert!(gap(g.at, g.other.position) >= min - 20_000, "{what}");
            assert!(g.in_passage(g.at, QUEUE_GROUND), "{what}");
        }
    }
}

/// #9251: held in the way of a link by a body at rest it cannot pass, with nowhere clear to go, its goal clear of it: a
/// walk never ends there, stepping back or not, for the 25 s the world's ladder has to end its order by name. It looks
/// for room now and then, not at every tick.
#[test]
fn i9251_a_walk_held_in_a_links_way_never_ends_there_stepping_back() {
    let min = Size::Standard.apart_mm(Size::Standard) * 1000;
    let mut wrong = Vec::new();
    // Where it stands, and its goal: on the queue's ground, beyond it within 3 m, and farther.
    for at in [200_000, 500_000] {
        for (goal, spot) in [2_100_000, 2_800_000, 5_000_000]
            .into_iter()
            .flat_map(|g| [(g, false), (g, true)])
        {
            let mut route = sent(x(goal));
            route.spot_within = AT_SPOT;
            if !spot {
                route = Route::new(std::mem::take(&mut route.legs), SPEED, TICK);
            }
            let mut g = Ground::new(1, x(at), x(950_000), Some(min));
            (g.width, g.link) = (0, Some(x(0)));
            g.wall = 100_000;
            let what = format!("from {at} to {goal}, its own spot {spot}");
            let mut ticks = 0;
            while ticks < 500 {
                ticks += 1;
                let end = route.step(&mut g);
                if end != Progress::Going {
                    if g.in_passage(g.at, 0) {
                        wrong.push(format!(
                            "{what}: {end:?} in the way, {:?}, tick {ticks}",
                            g.at
                        ));
                    }
                    break;
                }
                g.now += TICK;
            }
            let asked = g.asked.get() / ticks;
            if asked > 45 {
                wrong.push(format!("{what}: {asked} asks a tick"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// #9192: a walker on a strip of ground too narrow to pass by somebody who stands on it. The walk forgets an edge some
/// steps after it last slid along it; its next step then points partly over the edge, the ground turns it along, and it
/// goes further toward the one who stands than it asked. No step the ground takes ends nearer them than the least room a
/// walk ever leaves, one radius and slack, with a shoulder turn asked or without.
#[test]
fn i9192_no_step_along_an_edge_ends_nearer_than_the_least_room() {
    let least = ROOM + SLACK;
    let mut nearest = Vec::new();
    for shoulder in [false, true] {
        for width in (60_000..=320_000).step_by(20_000) {
            for off in (-width..=width).step_by(40_000) {
                for side in [-1, 0, 1] {
                    let other = Vec3::new(1_000_000, 0, off);
                    let mut g = Ground::new(1, Vec3::new(0, 0, side * width), other, None);
                    g.width = width;
                    if shoulder {
                        g.fields
                            .insert(F_SHOULDER, Value::Array(vec![g.other.id.to_value()]));
                    }
                    let to = Vec3::new(8_000_000, 0, 0);
                    let mut route = Route::new(vec![Leg { to, link: None }], SPEED, TICK);
                    let mut least_seen = i64::MAX;
                    for _ in 0..600 {
                        let _ = route.step(&mut g);
                        g.now += TICK;
                        least_seen = least_seen.min(gap(g.at, other));
                    }
                    nearest.push((least_seen, shoulder, width, off, side, g.at.x));
                }
            }
        }
    }
    nearest.sort_unstable();
    for shoulder in [false, true] {
        let of: Vec<_> = nearest.iter().filter(|n| n.1 == shoulder).collect();
        println!(
            "shoulder turn {shoulder}: {} strips, {} nearer than the least room, {} than two rooms, {} past; nearest um, \
             half width, off the middle, side, where it is after 30 s: {:?}",
            of.len(),
            of.iter().filter(|n| n.0 < least).count(),
            of.iter().filter(|n| n.0 < 2 * ROOM).count(),
            of.iter().filter(|n| n.5 > 1_500_000).count(),
            &of[..8]
        );
    }
    assert!(nearest[0].0 >= least, "{:?}", nearest[0]);
}
