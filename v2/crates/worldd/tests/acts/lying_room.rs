//! #10258: who walks by somebody lying goes round the legs and the head, not over them, and still gets everywhere it got
//! before: to its own bunk, bed, tent or mat between sleepers, and to a stand point at a sleeper's feet. Nobody who
//! stands is moved because somebody lies down beside them. The bodies are driven directly, on the open ground, with no
//! frame round the beds: nothing but the sleepers keeps a walker off.

use super::*;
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
    let (town, ground) = town();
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
