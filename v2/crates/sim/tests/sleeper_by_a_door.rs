//! #11528: somebody asleep outside a door, with room beside it, shuts nobody in.

mod common;

use common::{arrived, id, land, town_of, walk};
use replica::bodies::{Class, SkillShape, Want};
use replica::encode::Name;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::controller::{Part, Stance};
use sim::host::Runner;
use sim::links::{End, Kind, Link};
use sim::unstick::lying::off_the_ways;
use sim::unstick::{LIES_NEXT, Ladder, Rung};
use sim::walk::town::Town;

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs

/// `along` µm from the middle of `e` toward its second corner, and `out` µm square to it, to the side of `s`.
fn off(e: &End, s: i64, along: i64, out: i64) -> Vec3 {
    let (m, dx, dz) = (e.middle(), e.b.x - e.a.x, e.b.z - e.a.z);
    let len = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt() as i64;
    let at = |n: i64, d: i64| n * d / len;
    Vec3::new(
        m.x + at(dx, along) - s * at(dz, out),
        m.y,
        m.z + at(dz, along) + s * at(dx, out),
    )
}

/// What has a way out onto the open ground.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Of {
    /// The test world's houses: each has more than one doorway.
    House,
    /// A hall with one doorway so wide, mm, and no other way.
    Hall(i64),
    /// A low deck so wide, mm: over its front edge, a step as a dome's floor has, and over its sides.
    Deck(i64),
}

fn town(of: Of) -> Town {
    let read =
        |text: &str, fixture: &[u8]| town_of(import_eden::load(text).expect("loads"), fixture).0;
    let mut t = match of {
        Of::House => common::town(b"souls/sleeper-test/1").0,
        Of::Hall(wide) => read(&common::hall(&[(0, wide)]), b"souls/sleeper-test/3"),
        Of::Deck(wide) => {
            let half = wide / 2;
            let pieces = [
                (240, 0, 3_000, -half, half),
                (120, 3_000, 8_000, -half, half),
            ];
            read(&land(&pieces, (0, 8_000), wide), b"souls/sleeper-test/2")
        }
    };
    t.prepare_classes([Size::Medium]).unwrap();
    t
}

/// The town's doorways from the open ground, each with its end outside and its end inside.
fn doorways(t: &Town) -> Vec<(Link, End, End)> {
    let of = |l: &Link| {
        let (a, b) = (l.ends[0]?, l.ends[1]?);
        let (out, inn) = if a.floor == t.ground { (a, b) } else { (b, a) };
        (matches!(l.kind, Kind::Doorway | Kind::Step)
            && out.floor == t.ground
            && inn.floor != t.ground)
            .then(|| (l.clone(), out, inn))
    };
    let mut all: Vec<_> = (t.buildings.iter().flat_map(|b| &b.links))
        .filter_map(of)
        .collect();
    all.sort_by_key(|(l, _, _)| std::cmp::Reverse(l.width));
    all
}

fn put(
    (t, c): (&mut Town, &mut Runner),
    (who, b): (Id, Build),
    (node, at, turn): (Id, Vec3, Quat),
) -> Option<()> {
    let body = t.surfaces_for(b.size)?[&node]
        .place_built(who, Frame { node, slot: None }, at, turn, b)
        .ok()?;
    t.set_class(who, b.size);
    c.controller.add_built(common::humanoid(), body, b).ok()
}

/// Lies `who` down where it stands, as a world lays one who sleeps.
fn asleep(c: &mut Runner, who: Id) {
    let shape = SkillShape {
        name: Name::new("souls:asleep").unwrap(),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    };
    let d = c.controller.claim(who, &shape).unwrap();
    c.controller.set(who, d, Part::Stance(Stance::Lie)).unwrap();
}

/// How a walk begun at `since` ended, in a few words, and after how long, µs.
fn outcome(c: &Runner, l: &Ladder, who: Id, since: i64) -> (Result<(), String>, i64) {
    let ended = l.log.iter().find_map(|r| match &r.rung {
        Rung::Ended { name, detail, .. } if r.who == who => Some(format!("{name}: {detail}")),
        _ => None,
    });
    match (arrived(c, who), ended) {
        (Some(at), _) => (Ok(()), at - since),
        (None, ended) => {
            let how = ended.unwrap_or_else(|| format!("{:?}", c.ended.get(&who)));
            (Err(how), c.now - since)
        }
    }
}

const FLOATING: Build = Build {
    size: Size::Medium,
    hover_mm: 600,
    ..Build::STANDARD
};
const LEGS: Build = Build::STANDARD;

/// Where somebody rests before a way out, from the middle of its outer end, µm: along that end, and away from it.
const BEFORE: [(i64, i64); 2] = [(0, 0), (0, 250_000)];
const FARTHER: [(i64, i64); 3] = [(0, 500_000), (0, 1_000_000), (400_000, 700_000)];
/// Those who leave together set out one after another, so many ticks apart: 0.7 s.
const APART: i64 = 14;

/// Who rests before a way out.
#[derive(Clone, Copy, Debug)]
struct Bed {
    build: Build,
    sleeps: bool,
    at: (i64, i64),
    /// Turned by a quarter: along the way out's end, or across it.
    turned: bool,
}

/// `build` asleep at each of `at`, both ways round.
fn beds(build: Build, at: &[(i64, i64)]) -> Vec<Bed> {
    let bed = |(at, turned)| Bed {
        build,
        sleeps: true,
        at,
        turned,
    };
    (at.iter().flat_map(|&at| [(at, false), (at, true)]))
        .map(bed)
        .collect()
}

/// How somebody's walk went.
struct Went {
    of: String,
    how: Result<(), String>,
    /// From when it set out, µs.
    after: i64,
    /// The least distance from whoever rests there, on the way and where it came to stand outside, beyond both radii, µm.
    passed: i64,
    landed: i64,
}

/// Everybody of `group` walks out of what `of` has by its way out `wide` µm across to a point 4 m before it, one
/// after another, from spots of a grid within 2 m of it inside, past each of `beds`. Whoever sleeps lies where it lay.
fn walks_out((of, wide): (Of, i64), beds: &[Bed], group: &[Build]) -> Vec<Went> {
    let mut t = town(of);
    // Of a deck, its front edge.
    let deck = matches!(of, Of::Deck(_));
    let ahead = |e: &End| !deck || e.middle().x > 8_000_000;
    let (l, out, inn) = (doorways(&t).into_iter())
        .find(|(l, out, _)| l.width == wide && ahead(out))
        .expect("such a way out");
    let place = (t.buildings.iter())
        .find(|b| b.link(l.id).is_some())
        .map(|b| b.place)
        .unwrap();
    let ground = t.ground;
    let world = |node: Id, p: Vec3| match node == ground {
        true => p,
        false => place.point(p).unwrap(),
    };
    // Which side of each end is away from the way out. Over a deck both ends are in one frame, its front along x.
    let mut side = |e: &End, far: i64, away: bool| {
        [1, -1].into_iter().find(|&s| {
            let at = off(e, s, 0, far);
            let right = !deck || (at.x > e.middle().x) == away;
            let mut c = Runner::new(TICK);
            let there = (e.floor, at, Quat::IDENTITY);
            right && put((&mut t, &mut c), (id(9), LEGS), there).is_some()
        })
    };
    let so = side(&out, 5_000_000, true).expect("ground before it");
    let si = side(&inn, 600_000, false).expect("ground behind it");
    // Side by side, each its own place.
    let goal = |k: i64| off(&out, so, k * 900_000, 4_000_000);
    let mut spots: Vec<_> = (-2..=2)
        .flat_map(|k| [300_000, 800_000, 1_300_000, 1_900_000].map(|into| (k * 800_000, into)))
        .collect();
    // Those that are on the floor for the widest of the group.
    let widest = *(group.iter())
        .max_by_key(|b| b.size.radius_mm())
        .expect("somebody");
    spots.retain(|&(along, into)| {
        let mut c = Runner::new(TICK);
        let at = (inn.floor, off(&inn, si, along, into), Quat::IDENTITY);
        put((&mut t, &mut c), (id(9), widest), at).is_some()
    });
    let dist = |a: Vec3, b: Vec3| {
        (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
    };
    let mut went = Vec::new();
    let mut runs = 0;
    for bed in beds {
        for first in 0..spots.len() {
            let (mut c, mut ladder) = (Runner::new(TICK), Ladder::new());
            // Bodies and a time of its own for each run: the town keeps whose turn a doorway was, and when.
            runs += 1;
            let other = id(1_000 + 10 * runs);
            let since = runs as i64 * 100_000_000;
            c.now = since;
            let lies = off(&out, so, bed.at.0, bed.at.1);
            let turn = Quat::from_yaw_mdeg(if bed.turned { 90_000 } else { 0 }).unwrap();
            let there = put(
                (&mut t, &mut c),
                (other, bed.build),
                (out.floor, lies, turn),
            );
            let mut whos = Vec::new();
            for (k, &build) in group.iter().enumerate() {
                let (along, into) = spots[(first + 5 * k) % spots.len()];
                let from = (inn.floor, off(&inn, si, along, into), Quat::IDENTITY);
                let who = id(1_001 + 10 * runs + k as u64);
                if put((&mut t, &mut c), (who, build), from).is_some() {
                    whos.push((who, build, (along, into)));
                }
            }
            if there.is_none() || whos.len() < group.len() {
                continue;
            }
            if bed.sleeps {
                asleep(&mut c, other);
            }
            let mut near = vec![(i64::MAX, None); whos.len()];
            let mut ticks = 0;
            while ticks < 1_200 && !(ticks > APART * whos.len() as i64 && ladder.done(&c)) {
                if ticks % APART == 0
                    && let Some(&(who, ..)) = whos.get((ticks / APART) as usize)
                {
                    let b = *c.controller.body(who).unwrap();
                    let goal = goal(ticks / APART);
                    let legs = walk(&mut c, &mut t, b, SPEED, out.floor, goal).expect("a way");
                    let order = id(1_000_000 + 10 * runs + (ticks / APART) as u64);
                    ladder.add(who, order, SPEED, out.floor, goal, legs);
                }
                ladder.step(&mut c, &mut t).unwrap();
                ticks += 1;
                for ((who, build, _), (least, landed)) in whos.iter().zip(&mut near) {
                    let b = c.controller.body(*who).unwrap();
                    let on = b.pose.frame.node;
                    let radii = (build.size.radius_mm() + bed.build.size.radius_mm()) * 1000;
                    let other = c.controller.body(other).unwrap().pose.position;
                    let far = dist(world(on, b.pose.position), other) - radii;
                    *least = far.min(*least);
                    if on == out.floor && !c.controller.carried(*who) {
                        landed.get_or_insert(far);
                    }
                }
            }
            let at = c.controller.body(other).unwrap().pose.position;
            assert!(!bed.sleeps || (at.x, at.z) == (lies.x, lies.z), "moved");
            for (k, ((who, build, from), (passed, landed))) in whos.iter().zip(near).enumerate() {
                let (how, after) = outcome(&c, &ladder, *who, since + k as i64 * APART * TICK);
                went.push(Went {
                    of: format!(
                        "{wide} wide, {:?} at {:?} turned {}, {:?} from {from:?}, {k} of {}",
                        bed.build.size,
                        bed.at,
                        bed.turned,
                        build.size,
                        group.len()
                    ),
                    how,
                    after,
                    passed,
                    landed: landed.unwrap_or(i64::MIN),
                });
            }
        }
    }
    went
}

const STEP: (Of, i64) = (Of::Deck(3_200), 3_200_000);
const DOOR: (Of, i64) = (Of::House, 2_400_000);

/// All of `went` are out within `most` µs, and none came to stand outside where whoever sleeps there is.
fn all_out(went: &[Went], most: i64) {
    let bad: Vec<_> = (went.iter())
        .filter(|w| w.how.is_err() || w.after > most || w.landed < 0)
        .map(|w| {
            format!(
                "{}: {:?} after {}, landed {}",
                w.of, w.how, w.after, w.landed
            )
        })
        .collect();
    assert!(!went.is_empty(), "somebody walks");
    let least = |of: fn(&Went) -> i64| went.iter().map(of).min();
    println!(
        "#11528 out: {} walks, the slowest {:?}, beyond both radii at least {:?} on the way, {:?} landed",
        went.len(),
        went.iter().map(|w| w.after).max(),
        least(|w| w.passed),
        least(|w| w.landed)
    );
    assert!(
        bad.is_empty(),
        "{} of {}:\n{}",
        bad.len(),
        went.len(),
        bad.join("\n")
    );
}

/// A way out with room beside whoever sleeps before it lets everybody out, from wherever they set out, and at once: a
/// step as wide as a dome's, and a wide doorway.
#[test]
fn i11528_one_asleep_before_a_wide_way_out_shuts_nobody_in() {
    let all = [BEFORE.as_slice(), &FARTHER].concat();
    for walker in [FLOATING, LEGS] {
        for sleeper in [FLOATING, LEGS] {
            all_out(&walks_out(STEP, &beds(sleeper, &all), &[walker]), 8_000_000);
        }
        all_out(&walks_out(DOOR, &beds(LEGS, &all), &[walker]), 8_000_000);
    }
}

/// And those who leave one after another: the way out is taken in turns then, and whoever sleeps there keeps nobody
/// waiting for a turn.
#[test]
fn i11528_three_leave_one_after_another_past_one_asleep() {
    let at = [(0, 0), (0, 500_000)];
    for group in [[LEGS; 3], [FLOATING; 3], [LEGS, FLOATING, LEGS]] {
        for way in [STEP, DOOR] {
            all_out(&walks_out(way, &beds(LEGS, &at), &group), 14_000_000);
        }
    }
}

/// Whoever is walked out of a way in their sleep is led where they shut none (#11528): on the same floor, the nearest such
/// place, with their middle, head and feet clear of every end of every way there; never beside one door to lie before
/// the next.
#[test]
fn i11528_whoever_makes_way_lies_where_it_shuts_no_way() {
    let (mut asked, mut none, mut far) = (0, 0, 0);
    for of in [Of::House, Of::Hall(900), Of::Hall(1_200), Of::Deck(3_200)] {
        let mut t = town(of);
        for (l, out, inn) in doorways(&t) {
            for (e, s, at) in [out, inn].into_iter().flat_map(|e| {
                [1, -1].into_iter().flat_map(move |s| {
                    [0, 250_000, 450_000, 900_000].map(move |far| (e, s, off(&e, s, 0, far)))
                })
            }) {
                let (mut c, who) = (Runner::new(TICK), id(7));
                if put((&mut t, &mut c), (who, LEGS), (e.floor, at, Quat::IDENTITY)).is_none() {
                    continue;
                }
                asleep(&mut c, who);
                asked += 1;
                let Some((node, to)) = off_the_ways(&c, &t, who, &[], |_, _| false) else {
                    // Only on the ledge round a deck's higher part, 0.7 m across, is there no such place.
                    assert!(
                        matches!(of, Of::Deck(_)) && at.x < 3_000_000,
                        "{of:?}: {:?}, {at:?}, {s}",
                        l.id
                    );
                    none += 1;
                    continue;
                };
                assert_eq!(node, e.floor);
                let len = |a: Vec3, b: Vec3| {
                    ((i128::from(a.x - b.x)).pow(2) + (i128::from(a.z - b.z)).pow(2)).isqrt() as i64
                };
                far = far.max(len(at, to));
                let (dx, dz) = (to.x - at.x, to.z - at.z);
                let long = len(at, to);
                for k in [0, 570_000, -570_000] {
                    let p = Vec3::new(
                        to.x + dx * (k / 1_000) / (long / 1_000),
                        to.y,
                        to.z + dz * (k / 1_000) / (long / 1_000),
                    );
                    for (l, a, b) in doorways(&t) {
                        for e in [a, b].into_iter().filter(|e| e.floor == node) {
                            let gap = sim::spots::to_segment(p, e.a, e.b);
                            assert!(gap >= 560_000, "{:?}: {gap} from {:?}", l.id, e.middle());
                        }
                    }
                }
            }
        }
    }
    println!("#11528 led off: {asked} asked, {none} have no place, the farthest goes {far}");
    assert!(asked > 100 && none * 4 < asked, "{none} of {asked}");
}

/// Where nobody fits past whoever sleeps there and there is no other way, a walk ends as soon as it has stood still for 3 s,
/// and says who is in the way and what else to do, not to ask them. With another way it goes round by that one. One who only
/// stands there is stepped aside, as before.
#[test]
fn i11528_with_no_room_beside_one_asleep_a_walk_goes_round_or_says_so_at_once() {
    let (mut said, mut round, mut stepped) = (0, 0, 0);
    let (house, deck) = ((Of::House, 900_000), (Of::Deck(1_200), 1_200_000));
    for (way, only) in [
        ((Of::Hall(900), 900_000), true),
        ((Of::Hall(1_200), 1_200_000), true),
        (house, false),
        (deck, false),
    ] {
        let mut beds = beds(LEGS, &BEFORE);
        for w in walks_out(way, &beds, &[LEGS]) {
            match w.how {
                Err(why) if only => {
                    assert!(why.starts_with("goal-unreachable: somebody lies at the "));
                    assert!(why.ends_with(LIES_NEXT), "{why}");
                    assert!(w.after < 7_000_000, "{}: {}", w.of, w.after);
                    said += 1;
                }
                Ok(()) if !only => {
                    assert!(w.after < 45_000_000, "{}: {}", w.of, w.after);
                    round += 1;
                }
                how => panic!("{}: {how:?} after {}", w.of, w.after),
            }
        }
        for b in &mut beds {
            b.sleeps = false;
        }
        for w in walks_out(way, &beds, &[LEGS]) {
            assert_eq!(w.how, Ok(()), "{}, {}", w.of, w.after);
            stepped += 1;
        }
    }
    println!("#11528 no room: {said} say so, {round} go round, {stepped} stepped aside for");
    assert!(said > 60 && round > 60 && stepped > 120);
}

/// Between the two, where a body fits past one who lies to one side but hardly past one in the middle: a walk is out, over
/// another edge if need be, or ends at once with who is in the way. Of two together at least one is told so, and the other may end behind them. None
/// waits before the way out for words that name nobody.
#[test]
fn i11528_at_a_way_out_of_middling_width_a_walk_is_out_or_says_so() {
    let at = [
        (0, 0),
        (0, 300_000),
        (0, 350_000),
        (0, 500_000),
        (300_000, 300_000),
    ];
    let mut bad = Vec::new();
    for wide in [1_400, 1_600, 1_800, 2_000] {
        for group in [vec![LEGS], vec![FLOATING], vec![LEGS, FLOATING]] {
            let went = walks_out((Of::Deck(wide), wide * 1_000), &beds(LEGS, &at), &group);
            let out = went.iter().filter(|w| w.how.is_ok()).count();
            let of = group.len();
            println!(
                "#11528 {wide} wide, {of} of them: {out} out, {} not",
                went.len() - out
            );
            let told = |w: &Went| matches!(&w.how, Err(said) if said.ends_with(LIES_NEXT));
            for run in went.chunks(of) {
                let right = run.iter().all(|w| w.how.is_ok()) || run.iter().any(told);
                let most = if run[0].how.is_ok() {
                    14_000_000
                } else {
                    7_000_000
                };
                if !right || (of == 1 && run[0].after > most) {
                    bad.extend(
                        run.iter()
                            .map(|w| format!("{}: {:?} after {}", w.of, w.how, w.after)),
                    );
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}
