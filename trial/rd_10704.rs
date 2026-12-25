//! TRIAL, never merged: what an independent reader of #10704 asks. Every line it prints begins with RD.
mod common;

use common::{humanoid, id, route, town_of};
use replica::encode::Name;
use replica::host::Progress;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::host::Runner;
use sim::unstick::Ladder;
use sim::walk::World;
use sim::walk::town::Town;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

const SPEED: i64 = 1_400_000;
const TICK: i64 = 50_000;
const M: i64 = 1_000_000;

/// A deck on the open ground from x = 0, 3.2 m wide, of `n` (odd) pieces `piece` mm long, a step of 120 mm at each seam.
fn deck(n: i64, piece: i64) -> String {
    let high = |k: i64| match k {
        0 => 1,
        k if k == n - 1 => 1,
        k if k % 2 == 1 => 2,
        _ => 3,
    };
    let pieces: Vec<String> = (0..n)
        .map(|k| {
            let (a, b, y) = (k * piece, (k + 1) * piece, 120 * high(k));
            format!(
                r#"{{"level": 0, "y": {y}, "polygon": [[{a}, 1600], [{b}, 1600], [{b}, -1600], [{a}, -1600]], "tag": "deck", "abs": true}}"#
            )
        })
        .collect();
    let long = n * piece;
    r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "path", "layer": "surface", "door": false, "mesh": false, "slots": 0}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck", "worldShape": true,
     "shape": {"path": [[0, 0], [LONG, 0]], "width": 3200}, "floors": [PIECES]}
  ],
  "doors": [],
  "places": [],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAECAw=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": COUNT, "solids": 0, "slots": 0, "windows": 0, "doorways": 0},
  "byRef": {"core-deck@1": 1}
}"#
    .replace("LONG", &long.to_string())
    .replace("PIECES", &pieces.join(", "))
    .replace("COUNT", &n.to_string())
}

struct Site {
    t: Town,
    ground: Id,
    long: i64,
}

fn site(n: i64, piece: i64) -> Site {
    let (mut t, nodes) = town_of(
        import_eden::load(&deck(n, piece)).expect("loads"),
        b"souls/rd-10704/1",
    );
    t.prepare_classes([Size::Small, Size::Medium, Size::Large])
        .expect("the sizes' ground");
    Site {
        ground: nodes["ground"],
        long: n * piece * 1000,
        t,
    }
}

/// One walker's way: its size, from where, to where.
type Way = (Size, Vec3, Vec3);

#[derive(Debug, Default)]
struct Out {
    walkers: usize,
    done: usize,
    ended: BTreeMap<String, usize>,
    left: usize,
    ticks: i64,
    /// The longest any walker stood still at one stretch with its walk running and not carried, ticks.
    stood: i64,
    /// The same while carried (held at a landing).
    hung: i64,
    /// The last walk's end, and the mean of all, ticks.
    last: i64,
    mean: i64,
    /// Pair-ticks in which two not carried stood or walked nearer than 200 mm and 300 mm.
    near200: i64,
    near300: i64,
    rungs: BTreeMap<&'static str, usize>,
    digest: u64,
    /// Wall time of a tick, µs: mean, and the 99th of a hundred.
    wall: (u128, u128),
}

/// Something done to a body as the walk goes on: at which tick, to whom, what.
#[derive(Clone, Copy, Debug)]
enum Do {
    /// Its order ends (its owner is gone, or asks for something else).
    Ends,
    /// Its order ends and it stays where it lands by its own order.
    Stays,
    /// It is taken out of the world.
    Gone,
}

fn go(s: &mut Site, ways: &[Way], what: Option<(i64, usize, Do)>, threads: usize, most: i64) -> Out {
    let mut r = Runner::new(TICK);
    r.threads = threads;
    let mut ladder = Ladder::new();
    let mut who: Vec<Id> = Vec::new();
    for (k, (size, from, to)) in ways.iter().enumerate() {
        let me = id(10 + k as u64);
        s.t.set_class(me, *size);
        let build = Build {
            size: *size,
            ..Build::STANDARD
        };
        let frame = Frame {
            node: s.ground,
            slot: None,
        };
        let Ok(body) = s.t.surfaces_for(*size).expect("its ground")[&s.ground]
            .place_built(me, frame, *from, Quat::IDENTITY, build)
        else {
            continue;
        };
        let Ok(legs) = s.t.plan(&body, s.ground, *to) else {
            continue;
        };
        r.controller.add_built(humanoid(), body, build).expect("added");
        r.start(me, route(&legs, SPEED, TICK)).expect("walks");
        ladder.add(me, me, SPEED, s.ground, *to, legs);
        who.push(me);
    }
    let mut out = Out {
        walkers: who.len(),
        ..Out::default()
    };
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    let mut was: BTreeMap<Id, Vec3> = BTreeMap::new();
    let mut still: BTreeMap<Id, (i64, i64)> = BTreeMap::new();
    let mut wall: Vec<u128> = Vec::new();
    while !ladder.done(&r) && out.ticks < most {
        if let Some((at, k, act)) = what
            && out.ticks == at
            && let Some(&b) = who.get(k)
        {
            match act {
                Do::Ends => r.end(b, Name::new("test-ended").unwrap()),
                Do::Stays => {
                    r.end(b, Name::new("test-ended").unwrap());
                    r.staying.insert(b);
                }
                Do::Gone => {
                    r.end(b, Name::new("test-ended").unwrap());
                    r.controller.remove(b);
                }
            }
        }
        let began = std::time::Instant::now();
        ladder
            .step(&mut r, &mut s.t)
            .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
        wall.push(began.elapsed().as_micros());
        out.ticks += 1;
        let running = r.running_bodies();
        let mut stand: Vec<Vec3> = Vec::new();
        for &b in &who {
            let Some(body) = r.controller.body(b) else {
                continue;
            };
            let p = body.pose.position;
            (p.x, p.y, p.z).hash(&mut hash);
            let carried = r.controller.carrying(b).is_some();
            let e = still.entry(b).or_default();
            if running.contains(&b) && was.get(&b) == Some(&p) {
                if carried {
                    e.1 += 1;
                } else {
                    e.0 += 1;
                }
            } else {
                *e = (0, 0);
            }
            out.stood = out.stood.max(e.0);
            out.hung = out.hung.max(e.1);
            if !carried {
                stand.push(p);
            }
            was.insert(b, p);
        }
        for (i, a) in stand.iter().enumerate() {
            for b in &stand[i + 1..] {
                let d = (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt();
                out.near200 += i64::from(d < 200_000);
                out.near300 += i64::from(d < 300_000);
            }
        }
    }
    let mut sum = 0;
    for &b in &who {
        match r.ended.get(&b) {
            Some((at, Progress::Done)) => {
                out.done += 1;
                out.last = out.last.max(at / TICK);
                sum += at / TICK;
            }
            Some((_, p)) => *out.ended.entry(format!("{p:?}")).or_default() += 1,
            None => out.left += 1,
        }
    }
    out.mean = sum / (out.done as i64).max(1);
    for rec in &ladder.log {
        *out.rungs.entry(rec.rung.name()).or_default() += 1;
    }
    out.digest = hash.finish();
    wall.sort_unstable();
    out.wall = (
        wall.iter().sum::<u128>() / wall.len().max(1) as u128,
        wall.get(wall.len() * 99 / 100).copied().unwrap_or(0),
    );
    out
}

/// The places people start from before the deck (x from -2 m back) and their mirrors beyond it.
fn grid(s: &Site, k: usize) -> (Vec3, Vec3) {
    let (row, col) = ((k / 11) as i64, (k % 11) as i64);
    let z = (col - 5) * 1_100_000;
    let x = -(2 * M + row * 1_100_000);
    (Vec3::new(x, 0, z), Vec3::new(s.long - x, 0, z))
}

fn both_ways(s: &Site, west: usize, east: usize, sizes: &[Size]) -> Vec<Way> {
    let one = |k: usize, back: bool| {
        let (a, b) = grid(s, k);
        // Everybody goes to the place across from another's: no two to one place.
        let size = sizes[(k + usize::from(back)) % sizes.len()];
        if back { (size, b, a) } else { (size, a, b) }
    };
    (0..west)
        .map(|k| one(k, false))
        .chain((0..east).map(|k| one(k, true)))
        .collect()
}

/// Two, three, four and more who meet in every order of coming: all arrive, how long the longest stood.
#[test]
fn few_meet() {
    let mut worst = (0, String::new());
    let (mut runs, mut bad) = (0, 0);
    let mut stood: Vec<i64> = Vec::new();
    for (piece, sizes) in [
        (1_000, &[Size::Medium][..]),
        (1_200, &[Size::Large][..]),
        (1_000, &[Size::Standard][..]),
        (1_000, &[Size::Small][..]),
        (1_100, &[Size::Medium, Size::Large, Size::Standard, Size::Small][..]),
    ] {
        for (west, east) in [(1, 1), (2, 1), (1, 2), (2, 2), (3, 1), (3, 3), (4, 0), (5, 2)] {
            for lead in [0i64, 300, 600, 900, 1_300, 1_700] {
                let mut s = site(5, piece);
                let mut ways = both_ways(&s, west, east, sizes);
                // One line each way, one behind another: the deck's middle, `lead` between the two sides.
                for (k, w) in ways.iter_mut().enumerate() {
                    let back = k >= west;
                    let n = if back { k - west } else { k } as i64;
                    let far = 2 * M + n * 900_000 + if back { lead * 1000 } else { 0 };
                    let (a, b) = (-far, s.long + far);
                    w.1 = Vec3::new(if back { b } else { a }, 0, 0);
                    w.2.z = (n - 2) * 1_200_000;
                }
                let o = go(&mut s, &ways, None, 1, 4_000);
                runs += 1;
                stood.push(o.stood);
                if o.done != ways.len() {
                    bad += 1;
                    if bad <= 12 {
                        println!("RD few NOT ALL {piece} {sizes:?} {west}+{east} lead {lead}: {o:?}");
                    }
                }
                if o.stood > worst.0 {
                    worst = (o.stood, format!("{piece} {sizes:?} {west}+{east} lead {lead}: {o:?}"));
                }
            }
        }
    }
    stood.sort_unstable();
    println!(
        "RD few {runs} meetings, {bad} in which not all arrive; stood longest, ticks: median {}, 95th {}, most {}",
        stood[stood.len() / 2],
        stood[stood.len() * 95 / 100],
        stood[stood.len() - 1]
    );
    println!("RD few worst {}", worst.1);
}

/// The one landing never goes on: its order ends, or it stays, or it is gone, at every fifth tick of the meeting.
#[test]
fn the_one_awaited_is_gone() {
    for (piece, size) in [(1_000, Size::Medium), (1_200, Size::Large)] {
        for act in [Do::Ends, Do::Stays, Do::Gone] {
            let (mut worst, mut ends) = ((0, 0, 0), BTreeMap::<String, usize>::new());
            for at in (40..200).step_by(5) {
                let mut s = site(5, piece);
                let long = s.long;
                let ways = [
                    (size, Vec3::new(-3 * M, 0, 0), Vec3::new(long + 3 * M, 0, 0)),
                    (size, Vec3::new(long + 3 * M, 0, 0), Vec3::new(-3 * M, 0, 0)),
                ];
                let o = go(&mut s, &ways, Some((at, 1, act)), 1, 4_000);
                let end = match (o.done, o.left) {
                    (1, _) => "the other arrives".to_owned(),
                    (_, 0) => format!("{:?}", o.ended),
                    _ => format!("LEFT GOING {o:?}"),
                };
                *ends.entry(end).or_default() += 1;
                worst = worst.max((o.stood, at, o.last));
            }
            println!(
                "RD gone {piece} {} {act:?}: {ends:?}; the longest anybody stood {} ticks (told at tick {}, last arrival {})",
                size.name(), worst.0, worst.1, worst.2
            );
        }
    }
}

/// A line of people all going one way, somebody standing on the last piece by its own order: is the line slower?
#[test]
fn one_way() {
    for size in [Size::Small, Size::Standard, Size::Medium] {
        for stander in [false, true] {
            let mut s = site(5, 1_000);
            let mut ways = both_ways(&s, 8, 0, &[size]);
            for (k, w) in ways.iter_mut().enumerate() {
                w.1 = Vec3::new(-(2 * M + k as i64 * 700_000), 0, 0);
            }
            if stander {
                let long = s.long;
                // In the middle of the last piece, to where it stands.
                let there = Vec3::new(long - 500_000, 0, 0);
                ways.push((size, there, there));
            }
            let last = ways.len() - 1;
            let o = go(&mut s, &ways, stander.then_some((20, last, Do::Stays)), 1, 6_000);
            println!("RD one-way {} stander {stander}: {o:?}", size.name());
        }
    }
}

/// Fifty from each side over one deck, and the same again on more threads.
#[test]
fn a_hundred() {
    let mixed = [Size::Medium, Size::Standard, Size::Medium, Size::Large, Size::Standard];
    for (n, piece) in [(5, 1_000), (9, 1_000), (7, 1_200)] {
        for each in [10, 25, 50] {
            let mut s = site(n, piece);
            let ways = both_ways(&s, each, each, &mixed);
            let o = go(&mut s, &ways, None, 1, 12_000);
            println!("RD hundred {n} x {piece}, {each} each way: {o:?}");
            if each == 25 {
                let mut s = site(n, piece);
                let p = go(&mut s, &ways, None, 4, 12_000);
                println!("RD hundred {n} x {piece} again on 4 threads: same {}", p.digest == o.digest);
                assert_eq!(p.digest, o.digest);
            }
        }
    }
}
