//! #10258: who walks by somebody lying goes round the legs and the head, not over them, and still gets everywhere it got
//! before: to its own bunk, bed, tent or mat between sleepers, and to a stand point at a sleeper's feet. Nobody who
//! stands is moved because somebody lies down beside them. The bodies are driven directly, on the open ground, with no
//! frame round the beds: nothing but the sleepers keeps a walker off.

use super::blocked_by_whom::town_walled;
use super::listed::{arrive, run_to};
use super::*;
use replica::host::Progress;
use sim::controller::{Part as Of, Stance};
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
    for k in 0..beds.len() {
        asked(
            b,
            who(standing + k),
            900 + k as u64,
            Ask::Lie { thing: thing(k) },
        );
    }
    let mut down = 0;
    let until = b.runner.now + 5_000_000;
    while down < beds.len() {
        for (i, r) in tick(b) {
            assert!(r.is_ok(), "{i:?} lies down: {r:?}");
            down += 1;
        }
        assert!(b.runner.now < until, "{down} of {} lie", beds.len());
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
fn lies_on_the_ground(b: &mut Bodies, body: Id) {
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

/// How a walk is asked for: by an order, or as an act's own walk to where its next step is done (a sit).
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Order,
    Act,
}

/// Walks `body` to `to`: how long it took, ms, or why it failed; and how far it is from `to` then and the nearest it
/// came to a point of those lying in `beds`, mm.
fn goes(
    b: &mut Bodies,
    (body, by): (Id, By),
    intent: u64,
    to: Vec3,
    beds: &[Bed],
) -> (Result<i64, String>, i64, i64) {
    let from = b.runner.now;
    match by {
        By::Order => send(b, body, intent, to),
        By::Act => {
            let legs = vec![skills::route::Leg { to, link: None }];
            let mut walk = skills::route::Route::new(legs, worldd::bodies::WALK, TICK);
            walk.short_within = skills::route::AT_GOAL;
            b.runner.start(body, Box::new(walk)).expect("it sets out");
        }
    }
    let mut least = i64::MAX;
    loop {
        let ended = tick(b);
        let p = place(b, body);
        for q in beds.iter().flat_map(|b| b.points()) {
            least = least.min(gap(p, q));
        }
        let how = match by {
            By::Order => ended
                .into_iter()
                .find(|(i, _)| *i == id(intent))
                .map(|(_, r)| r),
            By::Act => b.runner.ended.get(&body).map(|(_, how)| match how {
                Progress::Done => Ok(()),
                other => Err(format!("{other:?}")),
            }),
        };
        let took = b.runner.now - from;
        let how = how.or_else(|| (took >= LONG).then(|| Err("no end in 30 s".to_owned())));
        if let Some(how) = how {
            return (how.map(|()| took / 1000), gap(p, to) / 1000, least / 1000);
        }
    }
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

/// #10258: a goal by the head or the feet of somebody lying on the ground is reached as before, from either side: only
/// the middle keeps a body's whole room at rest.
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
                        let within = if by == By::Order { 60 } else { 300 };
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

/// #10258: who closes a walk's way is said of somebody lying there too, in a place or on the ground, by the head and the
/// feet as by the middle; never of one the line passes a walker's room from.
#[test]
fn i10258_one_who_lies_in_the_way_is_named() {
    let named = |b: &Bodies, off: i64| {
        let (here, aim) = (at(off, -400), at(off, 3_000));
        let c = &b.runner.controller;
        let by = sim::walk::stall::closers(c, who(0), ground(), [here.x, here.z], [aim.x, aim.z]);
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
                named(&b, off),
                [who(1)],
                "on a mat {on_a_mat}, {off} mm off"
            );
        }
        for off in [900, -900] {
            assert!(
                named(&b, off).is_empty(),
                "on a mat {on_a_mat}, {off} mm off"
            );
        }
    }
}
