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
        assert!(
            [self.me, self.other.id].contains(&other) || self.second.is_some_and(|n| n.id == other)
        );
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
        let v = input.velocity;
        Some(Vec3::new(
            self.at.x + v.x * dt / 1_000_000,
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
    // Open ground beside it: it goes wide of the body, at the passing distance.
    assert!(
        g.at.z != 0 && gap(g.at, other) >= gap(at, other),
        "{:?}",
        g.at
    );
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

/// An ordinary walk along `route` to its end or for `most` ticks: how near it came to the other body, and how it stood.
fn walked(g: &mut Ground, route: &mut Route, most: i64) -> (i64, Progress) {
    let mut near = gap(g.at, g.other.position);
    for _ in 0..most {
        let before = g.at;
        let end = route.step(g);
        assert!(gap(before, g.at) <= SPEED * TICK / 1_000_000 + 1);
        near = near.min(gap(g.at, g.other.position));
        g.now += TICK;
        if end != Progress::Going {
            return (near, end);
        }
    }
    (near, Progress::Going)
}

fn ordinary(to: Vec3) -> Route {
    Route::new(vec![Leg { to, link: None }], SPEED, TICK)
}

/// #8483, #9191: the two approaches of the rehearsals, which passed a body at rest on open ground at 328.6 mm and at
/// 379.4 and 380.7 mm. Lines 100 and 220 mm beside it pass so under the one distance for every size (what is kept when
/// no size is known): 329 and 381 mm. By their sizes the walk keeps three quarters of the two bodies' room, both ways
/// past it and on either side, and arrives.
#[test]
fn i9191_a_walk_passes_a_standing_body_at_three_quarters_of_their_room() {
    for (a, b, keeps) in [
        (Size::Standard, Size::Standard, 420_000),
        (Size::Standard, Size::Medium, 502_500),
        (Size::Medium, Size::Medium, 585_000),
    ] {
        for (beside, was) in [
            (100_000, 329),
            (220_000, 381),
            (-100_000, 329),
            (-220_000, 381),
        ] {
            for way in [1, -1] {
                for me in [1, 2] {
                    let past = |apart: Option<i64>| {
                        let still = Vec3::new(0, 0, beside);
                        let mut g = Ground::new(me, x(-3_000_000 * way), still, apart);
                        let goal = x(5_000_000 * way);
                        let (near, end) = walked(&mut g, &mut ordinary(goal), 400);
                        assert_eq!(
                            end,
                            Progress::Done,
                            "{a:?} {b:?} {beside} {way}: {:?}",
                            g.at
                        );
                        assert!(!g.fields.contains_key(&F_SHORT));
                        near
                    };
                    let near = past(Some(a.apart_mm(b) * 1000));
                    assert!(near >= keeps, "{a:?} {b:?} {beside} {way}: {near} µm");
                    assert_eq!(past(None) / 1000, was);
                }
            }
        }
    }
}

/// #9191: a walk whose only way another body stands in does its waiting outside their whole room: not a tick at rest
/// inside it, and it goes on once that body has gone.
#[test]
fn i9191_a_held_walk_waits_outside_the_other_bodys_room() {
    for size in [Size::Standard, Size::Medium] {
        let apart = size.apart_mm(size) * 1000;
        let mut g = Ground::new(1, x(0), x(2_000_000), Some(apart));
        g.width = 50_000;
        let mut route = ordinary(x(9_000_000));
        let (mut at_rest, mut moved, mut last) = (0, 0, g.at);
        for t in 0..400 {
            assert_eq!(route.step(&mut g), Progress::Going, "{size:?} tick {t}");
            g.now += TICK;
            at_rest = if g.at == last { at_rest + 1 } else { 0 };
            moved += i64::from(t >= 200 && g.at != last);
            last = g.at;
            let near = gap(g.at, g.other.position);
            assert!(near >= skills::passing::passing(Some(apart)), "{near}");
            assert!(
                at_rest < 20 || near >= apart,
                "{size:?} tick {t}: at rest at {near} µm"
            );
        }
        assert!(
            moved < 20,
            "{size:?}: it stands, never up to it and back again: {moved} ticks"
        );
        g.other.position = x(60_000_000);
        assert_eq!(
            walked(&mut g, &mut route, 400).1,
            Progress::Done,
            "{size:?}: {:?}",
            g.at
        );
    }
}

/// #9191: a squeeze past the body the world named keeps as wide of it as the ground leaves: at least half their room,
/// or three tenths where half does not fit, and no wider than the place (#9192: all the place leaves, not only the
/// try that fits), dead ahead or not; and it comes out beyond.
#[test]
fn i9191_a_squeeze_is_as_shallow_as_the_place_allows() {
    for (size, width, least) in [
        (Size::Standard, 320_000, 280_000),
        (Size::Standard, 200_000, 168_000),
        (Size::Medium, 420_000, 390_000),
        (Size::Medium, 260_000, 234_000),
    ] {
        for off in [0, 60_000, -60_000] {
            let apart = size.apart_mm(size) * 1000;
            let mut g = Ground::new(1, Vec3::new(0, 0, off), x(2_000_000), Some(apart));
            g.width = width;
            g.fields
                .insert(F_SHOULDER, Value::Array(vec![g.other.id.to_value()]));
            let (near, end) = walked(&mut g, &mut ordinary(x(9_000_000)), 400);
            assert_eq!(end, Progress::Done, "{size:?} {width} {off}: {:?}", g.at);
            // #9192: between that try and the wider one it takes what the ground leaves, up to the place's width.
            let most = width.max(least + SLACK + 5_000);
            assert!(
                (least..=most).contains(&near),
                "{size:?} {width} {off}: {near} µm"
            );
        }
    }
}
