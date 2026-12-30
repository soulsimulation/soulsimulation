//! #10258: who walks by somebody lying goes round the legs and the head, not over them, and still gets everywhere it got
//! before: to its own bunk, bed, tent or mat between sleepers, and to a stand point at a sleeper's feet. Nobody who
//! stands is moved because somebody lies down beside them. The bodies are driven directly, on the open ground, with no
//! frame round the beds: nothing but the sleepers keeps a walker off.

use super::blocked_by_whom::town_walled;
use super::listed::{arrive, run_to};
use super::*;
use replica::bodies::SkillShape;
use replica::effects::Refusal;
use replica::host::{Answer, Ask as Asks, Host, Progress, Seen, Skill};
use replica::kinds::sizes::Build;
use replica::pose::ControllerInput;
use sim::controller::{Part as Of, Stance};
use sim::walk::stall::Watch;
use std::cell::Cell;
use std::rc::Rc;
use worldd::bodies::{Ask, Asked};

/// The points one who lies is kept off by: its middle, and 570 mm toward the feet and the head.
const ENDS: i64 = 570_000;
/// The room a walker keeps from each (two bodies' personal rooms, `skills::route::ROOM`).
const KEPT: i64 = 300_000;
/// A tick, µs, and how long a walk of at most 12 m may take here.
const TICK: i64 = 50_000;
const LONG: i64 = 30_000_000;

/// The middle of the scene, on the open ground.
fn mid() -> Vec3 {
    Vec3::new(-40_000_000, 0, 30_000_000)
}

fn at(x: i64, z: i64) -> Vec3 {
    Vec3::new(mid().x + x * 1000, 0, mid().z + z * 1000)
}

/// A place somebody lies in: its middle (mm from [`mid`]) and the way its feet point, a quarter turn at a time from +z.
#[derive(Clone, Copy, Debug)]
struct Bed {
    x: i64,
    z: i64,
    quarter: i64,
}

impl Bed {
    /// The three points of who lies in it.
    fn points(self) -> [Vec3; 3] {
        let [dx, dz] = [[0, 1], [1, 0], [0, -1], [-1, 0]][self.quarter as usize];
        [0, ENDS / 1000, -ENDS / 1000].map(|k| at(self.x + k * dx, self.z + k * dz))
    }
}

fn bed(x: i64, z: i64, quarter: i64) -> Bed {
    Bed { x, z, quarter }
}

fn thing(k: usize) -> Id {
    id(500 + k as u64)
}

fn who(k: usize) -> Id {
    id(100 + k as u64)
}

fn asked(b: &mut Bodies, body: Id, intent: u64, ask: Ask) {
    let started = b.start(vec![(
        id(intent),
        Asked {
            body,
            actor: Actor::Soul(body),
            ask,
            fallbacks: Vec::new(),
        },
    )]);
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
}

fn send(b: &mut Bodies, body: Id, intent: u64, to: Vec3) {
    asked(
        b,
        body,
        intent,
        Ask::Walk {
            node: ground(),
            point: Some(to),
            gait: None,
        },
    );
}

fn place(b: &Bodies, body: Id) -> Vec3 {
    b.runner
        .controller
        .body(body)
        .expect("a body")
        .pose
        .position
}

fn gap(p: Vec3, q: Vec3) -> i64 {
    (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt() as i64
}

/// One tick: the intents whose moves ended.
fn tick(b: &mut Bodies) -> Vec<(Id, Result<(), String>)> {
    let ended = b.step(b.runner.now + b.runner.tick);
    let started = b.start(Vec::new());
    assert!(started.iter().all(|(_, r)| r.is_ok()), "{started:?}");
    ended
}

/// `standing` where they stand, by [`who`], and one lying in each of `beds`, by [`who`] after them.
fn scene(standing: &[Vec3], beds: &[Bed]) -> Bodies {
    scene_in(town(), standing, beds)
}

/// [`scene`] in `town`.
fn scene_in((town, ground): (Town, Id), standing: &[Vec3], beds: &[Bed]) -> Bodies {
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let all: Vec<Vec3> = standing
        .iter()
        .copied()
        .chain(beds.iter().map(|b| at(b.x, b.z)))
        .collect();
    let placed: Vec<_> = all
        .iter()
        .enumerate()
        .map(|(k, p)| {
            town.surfaces[&ground]
                .place(who(k), frame, *p, Quat::IDENTITY)
                .expect("on the ground")
        })
        .collect();
    let mut b = Bodies::new(town, TICK).expect("the bodies");
    for p in placed {
        b.add_body(humanoid(), p).expect("a body");
    }
    for (k, one) in beds.iter().enumerate() {
        b.add_place(sim::slots::PlaceAt {
            thing: thing(k),
            place: replica::moves::Place {
                slot: 1,
                height: 80_000,
                stand: [0, 0],
            },
            point: Vec3::new(0, 80_000, 0).plus(at(one.x, one.z)).unwrap(),
            facing: Quat::IDENTITY,
            floor: ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: one.quarter * 90_000,
        })
        .expect("a place");
    }
    b
}

/// Everybody of `beds` lies down (`standing` stand before them in [`who`]'s order).
fn lie_down(b: &mut Bodies, standing: usize, beds: &[Bed]) {
    take_places(b, standing, beds, |thing| Ask::Lie { thing });
}

/// Everybody of `beds` takes their place there as `how` asks.
fn take_places(b: &mut Bodies, standing: usize, beds: &[Bed], how: fn(Id) -> Ask) {
    for k in 0..beds.len() {
        asked(b, who(standing + k), 900 + k as u64, how(thing(k)));
    }
    let mut down = 0;
    let until = b.runner.now + 5_000_000;
    while down < beds.len() {
        for (i, r) in tick(b) {
            assert!(r.is_ok(), "{i:?} is in its place: {r:?}");
            down += 1;
        }
        assert!(b.runner.now < until, "{down} of {} are", beds.len());
    }
}

/// Walks `body` to `to` with `intent`: how long it took, µs, and the nearest it came to a point of those lying in `beds`.
fn walked(b: &mut Bodies, body: Id, intent: u64, to: Vec3, beds: &[Bed]) -> (i64, i64) {
    let from = b.runner.now;
    send(b, body, intent, to);
    let mut least = i64::MAX;
    loop {
        let ended = tick(b);
        let p = place(b, body);
        for q in beds.iter().flat_map(|b| b.points()) {
            least = least.min(gap(p, q));
        }
        if let Some((_, r)) = ended.iter().find(|(i, _)| *i == id(intent)) {
            assert!(r.is_ok(), "the walk to {to:?} is done: {r:?}, at {p:?}");
            return (b.runner.now - from, least);
        }
        assert!(
            b.runner.now - from < LONG,
            "the walk to {to:?} ends: at {p:?} after 30 s"
        );
    }
}

/// Who crosses somebody lying, over the head, the middle or the legs, goes round: it never comes within two bodies' rooms
/// of any of the three points, and arrives. On the older engine one crossing 0.4 m or more from the middle went straight
/// over the legs.
#[test]
fn i10258_who_walks_by_goes_round_the_legs_of_one_who_lies() {
    for quarter in 0..4 {
        for off in [-850, -700, -570, -400, -200, 0, 200, 400, 570, 700, 850] {
            // Across the one who lies: along x past one along z, along z past one along x.
            let across = |far: i64| {
                if quarter % 2 == 0 {
                    at(far, off)
                } else {
                    at(off, far)
                }
            };
            let beds = [bed(0, 0, quarter)];
            let mut b = scene(&[across(-3_000)], &beds);
            lie_down(&mut b, 1, &beds);
            let (took, least) = walked(&mut b, who(0), 1, across(3_000), &beds);
            println!(
                "#10258 across at {off} mm, lying {quarter}: {} ms, nearest {} mm",
                took / 1000,
                least / 1000
            );
            assert!(least >= KEPT, "{} mm from one who lies", least / 1000);
            assert!(
                gap(place(&b, who(0)), across(3_000)) <= 60_000,
                "it arrives"
            );
        }
    }
}

/// Whoever goes to its own place among sleepers gets there: each scene's `goal` is the stand point of a free place, as
/// content gives it (a bunk 805 mm from its middle, a double bed 675, a mat 710, a tent's door 1.9 m from its sleepers).
#[test]
fn i10258_a_place_among_sleepers_is_reached() {
    // Six bunks along an aisle, both berths of each slept in but the last one's: its stand point is in the aisle.
    let aisle = 1_610;
    let bunks: Vec<Bed> = (0..3)
        .flat_map(|k| [(0, 2_100 * k), (aisle, 2_100 * k)])
        .filter(|&(x, z)| (x, z) != (aisle, 4_200))
        .flat_map(|(x, z)| [bed(x, z, 0), bed(x, z, 0)])
        .collect();
    // Two double beds side by side, one slept in on both sides, the other on the far one.
    let beds = [bed(-360, 0, 0), bed(360, 0, 0), bed(2_440, 0, 0)];
    // Two tents whose doors face each other, two sleepers in each but one place, their feet to the door.
    let tents = [
        bed(-300, 0, 0),
        bed(300, 0, 0),
        bed(-300, 4_300, 2),
        bed(-2_400, 0, 0),
        bed(-1_800, 0, 0),
    ];
    // Five mats 1.1 m apart, the middle one free: its stand point is 390 mm from the next sleeper's line.
    let mats = [
        bed(-2_200, 0, 0),
        bed(-1_100, 0, 0),
        bed(1_100, 0, 0),
        bed(2_200, 0, 0),
    ];
    // Three mats like that, but each a metre further along: the stand point is at the next one's feet.
    let staggered = [bed(-850, -1_000, 0), bed(850, -700, 0)];
    // Somebody's feet end 100 mm from the stand point of a free place.
    let crosswise = [bed(1_380, 0, 3)];
    for (name, beds, from, goal) in [
        (
            "bunk room",
            &bunks[..],
            at(805, -3_000),
            at(aisle - 805, 4_200),
        ),
        ("double beds", &beds[..], at(-2_500, 2_500), at(1_045, 0)),
        ("tents", &tents[..], at(-4_500, 2_000), at(300, 2_400)),
        ("mats", &mats[..], at(0, -3_000), at(710, 0)),
        ("mats from the side", &mats[..], at(-4_000, 200), at(710, 0)),
        (
            "staggered mats",
            &staggered[..],
            at(-3_000, 1_500),
            at(710, 0),
        ),
        (
            "feet at the stand point",
            &crosswise[..],
            at(-3_000, 0),
            at(710, 0),
        ),
        (
            "feet at the stand point, from behind them",
            &crosswise[..],
            at(3_500, 300),
            at(710, 0),
        ),
    ] {
        let mut b = scene(&[from], beds);
        lie_down(&mut b, 1, beds);
        let (took, least) = walked(&mut b, who(0), 1, goal, beds);
        let short = gap(place(&b, who(0)), goal);
        println!(
            "#10258 {name}: {} ms for {} mm, {} mm short, nearest {} mm",
            took / 1000,
            gap(from, goal) / 1000,
            short / 1000,
            least / 1000
        );
        assert!(
            short <= 60_000,
            "{name}: it stops {} mm short",
            short / 1000
        );
        // And away again.
        let (took, _) = walked(&mut b, who(0), 2, from, beds);
        println!("#10258 {name}, back: {} ms", took / 1000);
        assert!(gap(place(&b, who(0)), from) <= 60_000, "{name}: back");
    }
}

/// Nobody who stands is moved because somebody lies down beside them, even with the feet or the head at theirs; and each
/// of them goes away and comes back past the one who lies.
#[test]
fn i10258_nobody_who_stands_is_moved_by_one_who_lies_down_beside_them() {
    // At the head, at the feet, and beside the legs: 0.1 to 0.4 m from where those will be.
    let standing = [at(100, -570), at(0, 970), at(-400, 300), at(300, 700)];
    let beds = [bed(0, 0, 0)];
    let mut b = scene(&standing, &beds);
    lie_down(&mut b, standing.len(), &beds);
    for _ in 0..600 {
        tick(&mut b);
    }
    for (k, p) in standing.iter().enumerate() {
        assert_eq!(place(&b, who(k)), *p, "body {k} stands where it stood");
    }
    for (k, (x, z)) in [(3_000, -570), (0, -3_000), (3_000, 300), (-3_000, 700)]
        .into_iter()
        .enumerate()
    {
        let (took, least) = walked(&mut b, who(k), 10 + k as u64, at(x, z), &beds);
        println!(
            "#10258 body {k} leaves: {} ms, nearest {} mm",
            took / 1000,
            least / 1000
        );
        assert!(
            gap(place(&b, who(k)), at(x, z)) <= 60_000,
            "body {k} is there"
        );
    }
}

/// `body` lies down where it is on the ground, in no place, the feet the way it faces.
pub(super) fn lies_on_the_ground(b: &mut Bodies, body: Id) {
    let shape = replica::bodies::SkillShape {
        name: name("test:lie"),
        claims: vec![replica::bodies::Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let c = &mut b.runner.controller;
    let legs = c.claim(body, &shape).expect("nothing else holds it");
    c.set(body, legs, Of::Stance(Stance::Lie))
        .expect("it lies down");
}

/// A tick of a walk that asks its way: where it stands, the corner it aims at and its leg's end.
type Way = ([i64; 2], [i64; 2], [i64; 2]);

/// An act's walk that tells where it aims, so that the test watches it as the world does.
struct Told {
    walk: skills::route::Route,
    way: Rc<Cell<Option<Way>>>,
}

impl Skill for Told {
    fn shape(&self) -> SkillShape {
        self.walk.shape()
    }
    fn step(&mut self, host: &mut dyn Host) -> Progress {
        let way = &self.way;
        self.walk.step(&mut Tells { host, way })
    }
}

struct Tells<'a> {
    host: &'a mut dyn Host,
    way: &'a Cell<Option<Way>>,
}

impl Host for Tells<'_> {
    fn now(&self) -> i64 {
        self.host.now()
    }
    fn body(&self) -> Id {
        self.host.body()
    }
    fn read(&self, node: Id) -> Option<Seen> {
        self.host.read(node)
    }
    fn field(&self, node: Id, field: u64) -> Option<Value> {
        self.host.field(node, field)
    }
    fn position(&self, node: Id) -> Option<Vec3> {
        self.host.position(node)
    }
    fn placed(&self, node: Id) -> Option<(Option<Id>, Vec3)> {
        self.host.placed(node)
    }
    fn ask(&self, q: &Asks) -> Option<Answer> {
        let answer = self.host.ask(q);
        if let (Asks::Toward { from, to }, Some(Answer::Point(aim))) = (q, &answer)
            && let Some(p) = self.host.position(*from)
        {
            self.way
                .set(Some(([p.x, p.z], [aim.x, aim.z], [to.x, to.z])));
        }
        answer
    }
    fn stand_near(&self, at: Vec3, reach: i64) -> Option<Vec3> {
        self.host.stand_near(at, reach)
    }
    fn apart(&self, other: Id) -> Option<i64> {
        self.host.apart(other)
    }
    fn in_passage(&self, at: Vec3, more: i64) -> bool {
        self.host.in_passage(at, more)
    }
    fn step_position(&self, input: ControllerInput, dt: i64) -> Option<Vec3> {
        self.host.step_position(input, dt)
    }
    fn step_refused(&self, input: ControllerInput, dt: i64) -> bool {
        self.host.step_refused(input, dt)
    }
    fn set_timer(&mut self, after: i64, name: Name) -> Id {
        self.host.set_timer(after, name)
    }
    fn clear_timer(&mut self, timer: Id) {
        self.host.clear_timer(timer);
    }
    fn draw(&mut self) -> u64 {
        self.host.draw()
    }
    fn control(&mut self, input: ControllerInput) {
        self.host.control(input);
    }
    fn cross(&mut self, link: Id, speed: i64) {
        self.host.cross(link, speed);
    }
    fn emit(
        &mut self,
        changes: Vec<Change>,
        meaning: Option<replica::effects::Event>,
    ) -> Result<(), Refusal> {
        self.host.emit(changes, meaning)
    }
}

/// How a walk is asked for: by an order, or as an act's own walk to where its next step is done (a sit), which the
/// world's stall watch ends `walk.blocked`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Order,
    Act,
}

/// Walks `body` to `to`: how long it took, ms, or why it failed; and how far it is from `to` then and the nearest it
/// came to a point of those lying in `beds`, mm.
fn goes(
    b: &mut Bodies,
    walker: (Id, By),
    intent: u64,
    to: Vec3,
    beds: &[Bed],
) -> (Result<i64, String>, i64, i64) {
    let points: Vec<Vec3> = beds.iter().flat_map(|b| b.points()).collect();
    goes_while(b, walker, intent, to, &points, |_, _| {})
}

/// [`goes`] past `points`, with `then` done before each tick (its number).
fn goes_while(
    b: &mut Bodies,
    (body, by): (Id, By),
    intent: u64,
    to: Vec3,
    points: &[Vec3],
    mut then: impl FnMut(&mut Bodies, i64),
) -> (Result<i64, String>, i64, i64) {
    let from = b.runner.now;
    let way = Rc::new(Cell::new(None));
    match by {
        By::Order => send(b, body, intent, to),
        By::Act => {
            let legs = vec![skills::route::Leg { to, link: None }];
            let mut walk = skills::route::Route::new(legs, worldd::bodies::WALK, TICK);
            walk.short_within = skills::route::AT_GOAL;
            let way = Rc::clone(&way);
            let told = Told { walk, way };
            b.runner.start(body, Box::new(told)).expect("it sets out");
        }
    }
    let (mut watch, mut made_way) = (Watch::new(), false);
    let mut least = i64::MAX;
    for k in 0.. {
        then(b, k);
        let ended = tick(b);
        let p = place(b, body);
        for q in points {
            least = least.min(gap(p, *q));
        }
        let mut how = match by {
            By::Order => ended
                .into_iter()
                .find(|(i, _)| *i == id(intent))
                .map(|(_, r)| r),
            By::Act => b.runner.ended.get(&body).map(|(_, how)| match how {
                Progress::Done => Ok(()),
                other => Err(format!("{other:?}")),
            }),
        };
        // As the world's acts do each tick: a walk that stalls has those who stand in its way stepped aside, once.
        let now = b.runner.now;
        let told: Option<Way> = way.take();
        watch.keep(&told.iter().map(|_| body).collect(), now);
        if let Some((here, aim, end)) = told
            && how.is_none()
            && watch.seen(body, here, aim, end, now)
        {
            if !made_way && !b.make_way(body).is_empty() {
                watch.forget(body);
            } else {
                how = Some(Err("walk.blocked".to_owned()));
            }
            made_way = true;
        }
        let took = now - from;
        let how = how.or_else(|| (took >= LONG).then(|| Err("no end in 30 s".to_owned())));
        if let Some(how) = how {
            return (how.map(|()| took / 1000), gap(p, to) / 1000, least / 1000);
        }
    }
    unreachable!("it ends within {LONG} us")
}

/// Walls either side of a passage `wide` mm wide along z, from 4 m before the middle to 8 m past it.
fn passage(wide: i64) -> Vec<[i64; 4]> {
    let x = wide / 2 + 50;
    vec![[-x, 2_000, 50, 6_000], [x, 2_000, 50, 6_000]]
}

/// #10258: somebody lying across a passage does not shut it. With no room round the head or the feet a walk passes as it
/// did before those counted, and without standing in front of the sleeper first; a goal 2 m behind is reached as one 6 m
/// behind is, by an order and by an act's walk. Where one side has room, it goes round that one.
#[test]
fn i10258_one_lying_across_a_passage_does_not_shut_it() {
    // A niche by the feet, with a place to stand in it and no way on.
    let niche = vec![
        [-850, 2_000, 50, 6_000],
        [850, -2_450, 50, 1_550],
        [1_250, -950, 450, 50],
        [1_650, -200, 50, 750],
        [1_250, 550, 450, 50],
        [850, 4_250, 50, 3_750],
    ];
    let mut wrong = Vec::new();
    for (scene, walls, x, round) in [
        ("1.2 m", passage(1_200), 0, false),
        ("1.6 m", passage(1_600), 0, false),
        ("2.2 m", passage(2_200), 0, false),
        ("1.6 m and a niche", niche, 0, false),
        ("3.0 m, by one wall", passage(3_000), -400, true),
        ("3.0 m", passage(3_000), 0, true),
    ] {
        for on_a_mat in [false, true] {
            for far in [2_000, 6_000] {
                for by in [By::Order, By::Act] {
                    let beds = [bed(x, 0, 1)];
                    let there = town_walled(mid(), &walls);
                    let mut b = scene_in(there, &[at(0, -3_000)], &beds);
                    if on_a_mat {
                        lie_down(&mut b, 1, &beds);
                    } else {
                        lies_on_the_ground(&mut b, who(1));
                    }
                    let (how, short, least) = goes(&mut b, (who(0), by), 1, at(0, far), &beds);
                    let line = format!(
                        "#10258 across a passage of {scene}, on a mat {on_a_mat}, {far} mm behind, {by:?}: {how:?} ms, \
                         {short} mm short, nearest {least} mm"
                    );
                    println!("{line}");
                    let within = if by == By::Order { 60 } else { 300 };
                    // At a walk, with two seconds or three to go round or to squeeze by.
                    let most = (3_000 + far) * 1_000 / 1_300 + 3_000;
                    let arrives = how.is_ok_and(|ms| ms <= most) && short <= within;
                    if !arrives || round && least < KEPT / 1000 {
                        wrong.push(line);
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// #10258: a goal by the head or the feet of somebody lying on the ground is reached, from either side. #11992: one nearer
/// to them than two bodies stand to each other is somewhere in them: the walk to it ends beside.
#[test]
fn i10258_a_goal_by_the_head_or_the_feet_of_one_on_the_ground_is_reached() {
    let beds = [bed(0, 0, 1)];
    let mut wrong = Vec::new();
    for by in [By::Order, By::Act] {
        for from in [at(300, -3_000), at(-3_000, 200)] {
            let mut b = scene(&[from], &beds);
            lies_on_the_ground(&mut b, who(1));
            let mut intent = 0;
            for end in [570, -570] {
                for off in [330, 380, 420, 460, 500, 540, 580, 640] {
                    for (dx, dz) in [
                        (1_000, 0),
                        (707, 707),
                        (0, 1_000),
                        (-707, 707),
                        (-1_000, 0),
                        (-707, -707),
                        (0, -1_000),
                        (707, -707),
                    ] {
                        let (x, z) = (end + off * dx / 1_000, off * dz / 1_000);
                        // Outside the room its middle keeps at rest.
                        if x * x + z * z < 600 * 600 {
                            continue;
                        }
                        intent += 2;
                        let to = at(x, z);
                        let (how, short, _) = goes(&mut b, (who(0), by), intent, to, &beds);
                        let line = format!(
                            "#10258 to {off} mm from the end at {end}, ({x}, {z}), {by:?}: {how:?} ms, {short} mm short"
                        );
                        println!("{line}");
                        let on = x.clamp(-570, 570);
                        let gap = ((x - on).pow(2) + z * z).isqrt();
                        let within = match by {
                            By::Act => 300,
                            By::Order
                                if gap < 2 * replica::kinds::sizes::Size::Standard.radius_mm() =>
                            {
                                700
                            }
                            By::Order => 60,
                        };
                        if !(how.is_ok_and(|ms| ms <= 8_000) && short <= within) {
                            wrong.push(line);
                        }
                        let (back, short, _) =
                            goes(&mut b, (who(0), By::Order), intent + 1, from, &beds);
                        if !(back.is_ok() && short <= 60) {
                            wrong.push(format!("back from ({x}, {z}): {back:?}, {short} mm short"));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} fail: {wrong:#?}", wrong.len());
}

/// The first Soul before the sofa, somebody lying on the ground `BACK` mm before the sofa's stand point, between walls
/// `WIDE` mm apart.
fn sofa_hall<const WIDE: i64, const BACK: i64>() -> Result<Bodies, replica::effects::Refusal> {
    let stand = Vec3::new(sofa_at().x - 500_000, 0, sofa_at().z + 740_000);
    let sleeper = Vec3::new(stand.x, 0, stand.z + BACK * 1000);
    let x = WIDE / 2 + 50;
    // From 0.6 m before the stand point to 5 m behind the sleeper.
    let walls = [-x, x].map(|x| [x, (5_600 - BACK) / 2, 50, (BACK + 4_400) / 2]);
    let (town, ground) = town_walled(sleeper, &walls);
    let first = Vec3::new(sleeper.x, 0, sleeper.z + 3_000_000);
    let mut b = bodies_on(town, ground, [(ground, first), (ground, sleeper)])?;
    lies_on_the_ground(&mut b, w2());
    Ok(b)
}

/// #10258: a sit past somebody lying across a passage is done, not refused `walk.blocked`: in a served world, whose watch
/// ends an act's walk that stands still for 3 s.
#[test]
fn i10258_a_sit_past_one_lying_across_a_passage_is_done() {
    type Hall = fn() -> Result<Bodies, replica::effects::Refusal>;
    let halls: [(&str, Hall); 6] = [
        ("1.2 m, 2 m behind", sofa_hall::<1_200, 2_000>),
        ("1.2 m, 6 m behind", sofa_hall::<1_200, 6_000>),
        ("1.6 m, 2 m behind", sofa_hall::<1_600, 2_000>),
        ("1.6 m, 6 m behind", sofa_hall::<1_600, 6_000>),
        ("2.2 m, 2 m behind", sofa_hall::<2_200, 2_000>),
        ("2.2 m, 6 m behind", sofa_hall::<2_200, 6_000>),
    ];
    let mut wrong = Vec::new();
    for (hall, make) in halls {
        let stands = make().expect("they are there");
        let mut changes = built();
        for (_, change) in &mut changes {
            if let Change::Create { node, pose, .. } = change
                && (*node == w1() || *node == w2())
            {
                pose.position = place(&stands, *node);
            }
        }
        let run = lockstep_on(world_of(zone_place(), changes), make);
        let sit = intent_bytes(w1(), 1, "test:sit_first", Some(sofa()), BTreeMap::new());
        let rx = arrive(&run, 1, sit);
        let (mut at, mut last) = (1, None);
        while at < 800 && last.is_none() {
            at += 10;
            run_to(&run, at);
            last = rx.try_iter().find(|f| answers::progress_of(f).is_none());
        }
        run.stop();
        let how = last.map(|f| answer_in(&f).1.map(|_| ()));
        let line = format!(
            "#10258 a sit past one across {hall}: {how:?} after {} ms",
            at * 50
        );
        println!("{line}");
        if how != Some(Ok(())) {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// #10258: who closes a walk's way is said of somebody lying there too, in a place (by [`sim::walk::stall::placed_closers`],
/// #10423) or on the ground, by the head and the feet as by the middle; never of one the line passes a walker's room from.
#[test]
fn i10258_one_who_lies_in_the_way_is_named() {
    use sim::walk::stall::{closers, placed_closers};
    let named = |b: &Bodies, off: i64, in_place: bool| {
        let (here, aim) = (at(off, -400), at(off, 3_000));
        let c = &b.runner.controller;
        let list = if in_place { placed_closers } else { closers };
        let by = list(c, who(0), ground(), [here.x, here.z], [aim.x, aim.z]);
        by.into_iter().map(|(who, ..)| who).collect::<Vec<_>>()
    };
    let beds = [bed(0, 0, 1)];
    for on_a_mat in [false, true] {
        let mut b = scene(&[at(0, -3_000)], &beds);
        if on_a_mat {
            lie_down(&mut b, 1, &beds);
        } else {
            lies_on_the_ground(&mut b, who(1));
        }
        for off in [0, 300, 570, 850, -850] {
            assert_eq!(
                named(&b, off, on_a_mat),
                [who(1)],
                "on a mat {on_a_mat}, {off} mm off"
            );
        }
        for off in [900, -900] {
            assert!(
                named(&b, off, on_a_mat).is_empty(),
                "on a mat {on_a_mat}, {off} mm off"
            );
        }
    }
}

/// #10258 beside #10423: whoever is in a walk's way is in one of the two lists it is said from, never in both and never in
/// neither: whoever stands there or lies on the ground in the one, whoever sits or lies in a place in the other.
#[test]
fn i10258_whoever_is_in_the_way_is_in_one_list_alone() {
    use sim::walk::stall::{closers, placed_closers};
    type Does = fn(&mut Bodies, &[Bed]);
    let beds = [bed(0, 0, 1)];
    let ways: [(&str, Does, bool); 4] = [
        ("stands", |_, _| (), false),
        (
            "sits in a place",
            |b, beds| take_places(b, 1, beds, |thing| Ask::Sit { thing }),
            true,
        ),
        ("lies in a place", |b, beds| lie_down(b, 1, beds), true),
        (
            "lies on the ground",
            |b, _| lies_on_the_ground(b, who(1)),
            false,
        ),
    ];
    for (how, does, in_place) in ways {
        let mut b = scene(&[at(0, -3_000)], &beds);
        does(&mut b, &beds);
        let c = &b.runner.controller;
        let held = c.body(who(1)).expect("a body").pose.support == replica::pose::Support::Slot;
        assert_eq!(held, in_place, "{how}");
        let (here, aim) = (at(0, -400), at(0, 3_000));
        let named = [closers, placed_closers].map(|list| {
            let by = list(c, who(0), ground(), [here.x, here.z], [aim.x, aim.z]);
            by.into_iter().map(|(id, ..)| id).collect::<Vec<_>>()
        });
        println!("#10258 one who {how}: {named:?}");
        let (one, none) = (vec![who(1)], Vec::new());
        let expected = if in_place { [none, one] } else { [one, none] };
        assert_eq!(named, expected, "one who {how}");
    }
}

/// #10423: who sits in a place 0.8 m beside a walk's line, nearer to the walker than a metre, is not in its way: the one
/// who sits on the line is named alone.
#[test]
fn i10423_who_sits_beside_the_way_is_not_in_it() {
    use sim::walk::stall::{closers, placed_closers};
    let beds = [bed(0, 0, 1), bed(800, 0, 1), bed(-800, 0, 1)];
    let mut b = scene(&[at(0, -3_000)], &beds);
    take_places(&mut b, 1, &beds, |thing| Ask::Sit { thing });
    let (here, aim) = (at(0, -500), at(0, 3_000));
    let c = &b.runner.controller;
    let named = [closers, placed_closers].map(|list| {
        let by = list(c, who(0), ground(), [here.x, here.z], [aim.x, aim.z]);
        by.into_iter().map(|(id, ..)| id).collect::<Vec<_>>()
    });
    assert_eq!(named, [Vec::new(), vec![who(1)]]);
}

/// A number from `lo` to `hi`, the `k`th of case `n`.
fn some(n: u64, k: u64, lo: i64, hi: i64) -> i64 {
    let mut x = ((n << 8) | k).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let of = u64::try_from(hi - lo + 1).expect("lo to hi");
    lo + i64::try_from((x ^ (x >> 31)) % of).expect("below it")
}

/// People strewn about: who lies where (x and z, mm, and how far turned, degrees), between `walls`, who goes from where
/// to where, and what somebody does meanwhile.
#[derive(Debug)]
struct Strewn {
    walls: Vec<[i64; 4]>,
    lie: Vec<(i64, i64, i64)>,
    from: (i64, i64),
    to: (i64, i64),
    /// The first of them lies down only at this tick, or gets up at it.
    does: Option<(i64, Stance)>,
}

/// The walls of a passage `w` mm wide that comes up along z and turns toward +x at [`mid`].
fn bend(w: i64) -> Vec<[i64; 4]> {
    let h = w / 2;
    vec![
        [-h - 50, (h - 5_900) / 2, 50, (h + 6_100) / 2],
        [h + 50, (-h - 6_000) / 2, 50, (6_000 - h) / 2],
        [(5_900 - h) / 2, h + 50, (6_100 + h) / 2, 50],
        [(6_000 + h) / 2, -h - 50, (6_000 - h) / 2, 50],
    ]
}

/// Case `n` of a kind of ground: open, with one, two, or a camp; a straight passage; one with a niche; one round a corner;
/// and somebody who lies down or gets up on the walker's way.
fn strewn(kind: &str, n: u64) -> Strewn {
    let r = |k: u64, lo: i64, hi: i64| some(n, k, lo, hi);
    let turn = |k: u64| r(k, 0, 23) * 15;
    // Anywhere across a way `w` mm wide where a body lies between its walls.
    let across = |k: u64, w: i64| r(k, 360 - w / 2, w / 2 - 360);
    let open = |lie: Vec<(i64, i64, i64)>| Strewn {
        walls: Vec::new(),
        lie,
        from: (r(1, -1_200, 1_200), -3_500),
        to: (r(2, -1_200, 1_200), 3_500),
        does: None,
    };
    let second = || {
        let (far, way) = (r(10, 500, 2_200), r(11, 0, 7));
        let (x, z) = [
            (1_000, 0),
            (707, 707),
            (0, 1_000),
            (-707, 707),
            (-1_000, 0),
            (-707, -707),
            (0, -1_000),
            (707, -707),
        ][usize::try_from(way).expect("one of eight")];
        (far * x / 1_000, far * z / 1_000, turn(12))
    };
    match kind {
        "one" => open(vec![(0, 0, turn(3))]),
        "two" => open(vec![(0, 0, turn(3)), second()]),
        "camp" => open(
            (0..3 + n % 3)
                .map(|k| {
                    (
                        r(20 + k, -1_500, 1_500),
                        r(30 + k, -2_000, 2_000),
                        turn(40 + k),
                    )
                })
                .collect(),
        ),
        "does" => Strewn {
            does: Some((
                r(5, 5, 60),
                if r(6, 0, 1) == 0 {
                    Stance::Lie
                } else {
                    Stance::Stand
                },
            )),
            ..open(vec![(r(7, -400, 400), r(8, -500, 500), turn(3))])
        },
        "straight" => {
            let w = r(3, 10, 26) * 100;
            let mut lie = vec![(across(4, w), 0, turn(5))];
            if r(6, 0, 2) == 0 {
                lie.push((across(7, w), r(8, 600, 2_500), turn(9)));
            }
            Strewn {
                walls: passage(w),
                lie,
                from: (0, -3_000),
                to: (0, r(10, 1_200, 6_000)),
                does: None,
            }
        }
        "niche" => {
            let w = r(3, 10, 20) * 100;
            let (deep, half) = (r(4, 300, 1_300), r(5, 400, 1_400));
            let (z, x) = (r(6, -900, 900), w / 2 + 50);
            let (below, above) = (z - half, z + half);
            Strewn {
                walls: vec![
                    [-x, 2_000, 50, 6_000],
                    [x, (below - 4_000) / 2, 50, (below + 4_000) / 2],
                    [x, (above + 8_000) / 2, 50, (8_000 - above) / 2],
                    [x + deep, z, 50, half + 100],
                    [x + deep / 2, below - 50, deep / 2, 50],
                    [x + deep / 2, above + 50, deep / 2, 50],
                ],
                lie: vec![(across(7, w), r(8, -400, 400), turn(9))],
                from: (0, -3_000),
                to: (0, r(10, 1_500, 5_000)),
                does: None,
            }
        }
        "bend" => {
            let w = r(3, 12, 26) * 100;
            let along = r(4, -1_800, 1_800);
            let (x, z) = match along {
                ..0 => (across(5, w), along),
                _ => (along, across(5, w)),
            };
            Strewn {
                walls: bend(w),
                lie: vec![(x, z, turn(6))],
                from: (0, -4_000),
                to: (r(10, 2_500, 5_000), 0),
                does: None,
            }
        }
        other => panic!("no {other}"),
    }
}

/// Who lies as long as a body, or no longer than wide: then others keep off their middle alone, as before #10258.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Counts {
    Ends,
    Middle,
}

/// How a walk past a [`Strewn`] ends, started `aside` mm beside where that says: how long it took, ms, or why it failed;
/// how short of its goal and how near a head or feet it came, mm.
fn strewn_walk(s: &Strewn, by: By, lie: Counts, aside: i64) -> (Result<i64, String>, i64, i64) {
    let (town, ground) = if s.walls.is_empty() {
        town()
    } else {
        town_walled(mid(), &s.walls)
    };
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let lying: Vec<(Vec3, Quat)> = s
        .lie
        .iter()
        .map(|(x, z, turn)| {
            (
                at(*x, *z),
                Quat::from_yaw_mdeg(turn * 1_000).expect("a turn"),
            )
        })
        .collect();
    let on = |k: usize, p: Vec3, turned: Quat| {
        let surface = &town.surfaces[&ground];
        surface
            .place(who(k), frame, p, turned)
            .expect("on the ground")
    };
    let walker = on(0, at(s.from.0 + aside, s.from.1), Quat::IDENTITY);
    let there: Vec<_> = (lying.iter().enumerate())
        .map(|(k, (p, turned))| on(k + 1, *p, *turned))
        .collect();
    let mut b = Bodies::new(town, TICK).expect("the bodies");
    b.add_body(humanoid(), walker).expect("a body");
    let build = Build {
        height_mm: if lie == Counts::Ends { 1_750 } else { 500 },
        ..Build::STANDARD
    };
    for one in there {
        b.add_body_built(humanoid(), one, build).expect("a body");
    }
    let shape = SkillShape {
        name: name("test:lie"),
        claims: vec![replica::bodies::Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let mut legs = Vec::new();
    for k in 1..=lying.len() {
        let c = &mut b.runner.controller;
        let held = c.claim(who(k), &shape).expect("nothing else holds it");
        if k > 1 || !matches!(s.does, Some((_, Stance::Lie))) {
            c.set(who(k), held, Of::Stance(Stance::Lie))
                .expect("it lies down");
        }
        legs.push(held);
    }
    let ends: Vec<Vec3> = lying
        .iter()
        .flat_map(|(p, turned)| {
            let u = turned.rotate(Vec3::new(ENDS, 0, 0)).expect("a way");
            [1, -1].map(|k| Vec3::new(p.x + k * u.x, 0, p.z + k * u.z))
        })
        .collect();
    let to = at(s.to.0, s.to.1);
    goes_while(&mut b, (who(0), by), 7, to, &ends, |b, k| {
        if let Some((_, stance)) = s.does.filter(|(at, _)| *at == k) {
            let c = &mut b.runner.controller;
            c.set(who(1), legs[0], Of::Stance(stance)).expect("it does");
        }
    })
}

/// Whether a walk by `by` got there: its time, ms.
fn got_there(by: By, (how, short, _): &(Result<i64, String>, i64, i64)) -> Option<i64> {
    let within = if by == By::Order { 60 } else { 300 };
    how.as_ref().ok().filter(|_| *short <= within).copied()
}

/// #10258: however people lie, the heads and feet lose no more walks than chance does. On open ground past one, two or a
/// camp of them, past one who lies down or gets up as somebody comes, along passages, by niches and round bends, by an
/// order and as an act's walk under the stall watch, each walk goes four times: past the middles alone, as before those
/// counted; the same started 20 and 50 mm aside; and past the heads and feet too. Of those that got there the first time,
/// no more than one more on each kind of ground fails, or takes over 2 s longer, past the heads and feet than from the
/// worse of the two starts aside. `LYING_CASES` walks more than these few, `LYING_KIND` one kind of ground alone.
#[test]
fn i10258_heads_and_feet_lose_no_more_walks_than_chance_however_they_lie() {
    let each: u64 = std::env::var("LYING_CASES").map_or(12, |n| n.parse().expect("a number"));
    let only = std::env::var("LYING_KIND").ok();
    let kinds = ["one", "two", "camp", "does", "straight", "niche", "bend"];
    let mut wrong = Vec::new();
    for kind in kinds
        .into_iter()
        .filter(|k| only.as_deref().is_none_or(|o| o == *k))
    {
        // Of the starts 20 and 50 mm aside, and of the walks past the heads and feet: lost, over 2 s longer, all the time
        // longer; and nearer than 250 mm to a head or feet.
        let (mut walks, mut sums, mut lost) = (0, [[0_i64; 4]; 3], Vec::new());
        for n in 0..each {
            let s = strewn(kind, n);
            for by in [By::Order, By::Act] {
                let walk = |lie, aside| strewn_walk(&s, by, lie, aside);
                let first = walk(Counts::Middle, 0);
                let others = [
                    walk(Counts::Middle, 20),
                    walk(Counts::Middle, 50),
                    walk(Counts::Ends, 0),
                ];
                println!("SWEEP {kind} {n} {by:?} {first:?} {others:?}");
                let Some(before) = got_there(by, &first) else {
                    continue;
                };
                walks += 1;
                for (sum, other) in sums.iter_mut().zip(&others) {
                    let longer = got_there(by, other).map(|ms| ms - before);
                    sum[0] += i64::from(longer.is_none());
                    sum[1] += i64::from(longer.is_some_and(|ms| ms > 2_000));
                    sum[2] += longer.unwrap_or(0);
                    sum[3] += i64::from(other.2 < 250);
                }
                if got_there(by, &others[2]).is_none() {
                    lost.push(format!("{n} {by:?} {first:?}, now {:?}: {s:?}", others[2]));
                }
            }
        }
        println!(
            "#10258 {kind}: {walks} walks; aside {:?} {:?}, now {:?}",
            sums[0], sums[1], sums[2]
        );
        let worse = |k: usize| sums[0][k].max(sums[1][k]) + 1;
        if sums[2][0] > worse(0) || sums[2][1] > worse(1) {
            lost.truncate(20);
            wrong.push(format!("{kind}: of {walks} walks {sums:?}: {lost:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// #10258: layouts in which a walk went to and fro before the heads and feet until it was refused: two who lie near each
/// other, one along the way and one across it; one across a passage before its bend, and one who lies toward the inner
/// corner of a bend.
#[test]
fn i10258_no_walk_goes_to_and_fro_before_heads_and_feet() {
    let open = Strewn {
        walls: Vec::new(),
        lie: vec![(0, 0, 90), (1_400, 0, 0)],
        from: (0, -3_500),
        to: (0, 3_500),
        does: None,
    };
    let before_bend = |w: i64, one| Strewn {
        walls: bend(w),
        lie: vec![one],
        from: (0, -4_000),
        to: (4_000, 0),
        does: None,
    };
    let mut wrong = Vec::new();
    for s in [
        open,
        before_bend(2_400, (200, -1_200, 0)),
        before_bend(2_000, (100, -1_500, 45)),
        before_bend(2_000, (100, -1_500, -45)),
    ] {
        for by in [By::Order, By::Act] {
            let first = strewn_walk(&s, by, Counts::Middle, 0);
            let now = strewn_walk(&s, by, Counts::Ends, 0);
            println!(
                "#10258 {:?} {:?} {by:?}: {first:?}, now {now:?}",
                s.lie, s.to
            );
            let (Some(before), Some(ms)) = (got_there(by, &first), got_there(by, &now)) else {
                wrong.push(format!("{by:?} {first:?}, now {now:?}: {s:?}"));
                continue;
            };
            if ms > before + 2_000 {
                wrong.push(format!("{by:?} {first:?}, now {now:?}: {s:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
