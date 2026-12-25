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

/// Where the deck begins, mm: the small world's ground is there in squares of 16 m under and beside it, so both its
/// ends lie well inside one.
const AT: i64 = 8_500;

/// A deck on the open ground from x = AT, `wide` mm wide, of the pieces given: how long, how high, mm.
fn deck(of: &[(i64, i64)], wide: i64) -> String {
    let mut a = AT;
    let half = wide / 2;
    let pieces: Vec<String> = of
        .iter()
        .map(|&(l, y)| {
            let b = a + l;
            let p = format!(
                r#"{{"level": 0, "y": {y}, "polygon": [[{a}, {half}], [{b}, {half}], [{b}, -{half}], [{a}, -{half}]], "tag": "bridge", "abs": true}}"#
            );
            a = b;
            p
        })
        .collect();
    let long = a;
    r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "path", "layer": "surface", "door": false, "mesh": false, "slots": 0}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck", "worldShape": true,
     "shape": {"path": [[FROM, 0], [LONG, 0]], "width": WIDE}, "floors": [PIECES]}
  ],
  "doors": [],
  "places": [],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAECAw=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": COUNT, "solids": 0, "slots": 0, "windows": 0, "doorways": 0},
  "byRef": {"core-deck@1": 1}
}"#
    .replace("LONG", &long.to_string())
    .replace("FROM", &AT.to_string())
    .replace("PIECES", &pieces.join(", "))
    .replace("COUNT", &of.len().to_string())
    .replace("WIDE", &wide.to_string())
}

struct Site {
    t: Town,
    ground: Id,
    long: i64,
}

fn site(of: &[(i64, i64)], wide: i64) -> Site {
    let (mut t, nodes) = town_of(
        import_eden::load(&deck(of, wide)).expect("loads"),
        b"souls/rd-10704/1",
    );
    t.prepare_classes([Size::Small, Size::Medium, Size::Large])
        .expect("the sizes' ground");
    Site {
        ground: nodes["ground"],
        long: of.iter().map(|p| p.0).sum::<i64>() * 1000,
        t,
    }
}

/// One walker's way: its size, from where, to where.
type Way = (Size, Vec3, Vec3);

#[allow(dead_code)]
#[derive(Debug, Default)]
struct Out {
    walkers: usize,
    done: usize,
    ended: BTreeMap<String, usize>,
    left: usize,
    ticks: i64,
    refused: Vec<String>,
    /// How many links all their ways have.
    links: usize,
    /// How many were carried over a link at least once.
    crossed: usize,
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
    /// Who did not arrive: which walker, the tick its walk ended, how, and its last 24 s, a point a second (x, z mm,
    /// carried).
    lost: Vec<(usize, i64, String, Vec<(i64, i64, bool)>)>,
}

#[allow(dead_code)]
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
    let (mut refused, mut links) = (Vec::<String>::new(), 0);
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
        let body = match s.t.surfaces_for(*size).expect("its ground")[&s.ground]
            .place_built(me, frame, *from, Quat::IDENTITY, build)
        {
            Ok(b) => b,
            Err(e) => {
                refused.push(format!("{} not placed at {from:?}: {e:?}", size.name()));
                continue;
            }
        };
        let legs = match s.t.plan(&body, s.ground, *to) {
            Ok(l) => l,
            Err(e) => {
                refused.push(format!("{} no way {from:?} to {to:?}: {e:?}", size.name()));
                continue;
            }
        };
        links += legs.iter().filter(|l| l.link.is_some()).count();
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
    let mut over: std::collections::BTreeSet<Id> = Default::default();
    let mut paths: BTreeMap<Id, Vec<(i64, i64, bool)>> = BTreeMap::new();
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
            if carried {
                over.insert(b);
            }
            if out.ticks % 20 == 0 && running.contains(&b) {
                paths.entry(b).or_default().push((p.x / 1000, p.z / 1000, carried));
            }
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
    for (k, &b) in who.iter().enumerate() {
        match r.ended.get(&b) {
            Some((at, Progress::Done)) => {
                out.done += 1;
                out.last = out.last.max(at / TICK);
                sum += at / TICK;
            }
            Some((at, p)) => {
                *out.ended.entry(format!("{p:?}")).or_default() += 1;
                let path = paths.remove(&b).unwrap_or_default();
                let from = path.len().saturating_sub(24);
                out.lost.push((k, at / TICK, format!("{p:?}"), path[from..].to_vec()));
            }
            None => out.left += 1,
        }
    }
    out.mean = sum / (out.done as i64).max(1);
    for rec in &ladder.log {
        *out.rungs.entry(rec.rung.name()).or_default() += 1;
    }
    out.crossed = over.len();
    out.refused = refused;
    out.links = links;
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
    let (row, col) = ((k / 2) as i64, (k % 2) as i64);
    let z = (col - 1) * 1_000_000;
    let at = AT * 1000;
    let x = -(2 * M + row * 1_000_000);
    (Vec3::new(at + x, 0, z), Vec3::new(at + s.long - x, 0, z))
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

/// How long and how high the pieces of Eden's canal bridges are, as its facts have them.
const CANAL: [(i64, i64); 10] = [
    (960, 188), (1320, 332), (1590, 479), (1770, 596), (1860, 662),
    (1860, 662), (1770, 596), (1590, 479), (1320, 332), (960, 188),
];

/// The first shape of the bridge on which four each way are all placed and all have a way over it: as it is, else lower,
/// else its two middle pieces as one, else four or three pieces from each end.
fn canal() -> Vec<(i64, i64)> {
    let mixed = [Size::Medium, Size::Standard, Size::Large, Size::Standard];
    let mut one = CANAL.to_vec();
    one[4].0 *= 2;
    one.remove(5);
    let cut = |keep: usize| -> Vec<(i64, i64)> {
        let mut v = one[..keep].to_vec();
        v.extend_from_slice(&one[one.len() - keep..]);
        v
    };
    let mut shapes = Vec::new();
    for low in [0, 28, 50, 68, 88] {
        for (name, of) in [("whole", CANAL.to_vec()), ("middle as one", one.clone()), ("four each end", cut(4)), ("three each end", cut(3))] {
            let of: Vec<(i64, i64)> = of.iter().map(|p| (p.0, p.1 - low)).collect();
            shapes.push((name, low, of));
        }
    }
    let mut good = None;
    for (name, low, of) in shapes {
        let mut s = site(&of, 3200);
        let ways = both_ways(&s, 4, 4, &mixed);
        let o = go(&mut s, &ways, None, 1, 4_000);
        println!(
            "RD shape {name}, {low} mm lower: placed {} of 8, links in their ways {}, crossed {}, arrived {}, refused {:?}",
            o.walkers, o.links, o.crossed, o.done, o.refused.first()
        );
        if good.is_none() && o.walkers == 8 && o.crossed >= 7 {
            good = Some((name, low, of));
        }
    }
    let (name, low, of) = good.expect("a shape of the bridge that can be walked");
    println!("RD shape taken: {name}, {low} mm lower");
    of
}

/// Many starts of a few each way over Eden's own bridges: how many arrive, how many starts lose somebody.
#[test]
fn eden_bridges() {
    // The gathering's bodies: five standard to five medium to one large.
    let mixed = [
        Size::Medium, Size::Standard, Size::Medium, Size::Standard, Size::Large, Size::Standard,
        Size::Medium, Size::Standard, Size::Medium, Size::Standard, Size::Medium,
    ];
    for (name, of, wide) in [("canal", &canal()[..], 3200)] {
        for spread in [500, 2_000] {
            for each in [2usize, 4, 7, 10] {
                let (mut walkers, mut done, mut starts, mut left, mut mean) = (0, 0, 0, 0, 0);
                let mut ended: BTreeMap<String, usize> = BTreeMap::new();
                let (mut near200, mut crossed, mut stood) = (0, 0, Vec::new());
                let mut per: Vec<String> = Vec::new();
                for seed in 0..150u64 {
                    let mut s = site(of, wide);
                    let mut dice = (seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
                    let mut roll = |most: i64| {
                        dice ^= dice << 13;
                        dice ^= dice >> 7;
                        dice ^= dice << 17;
                        (dice % (most as u64)) as i64
                    };
                    let mut ways = both_ways(&s, each, each, &mixed);
                    for w in &mut ways {
                        let out = roll(spread) * 1000;
                        w.1.x += if w.1.x < AT * 1000 { -out } else { out };
                        w.1.z += (roll(400) - 200) * 1000;
                    }
                    let o = go(&mut s, &ways, None, 1, 4_000);
                    walkers += o.walkers;
                    done += o.done;
                    left += o.left;
                    mean += o.mean;
                    near200 += o.near200;
                    crossed += o.crossed;
                    stood.push(o.stood);
                    let missing = o.walkers - o.done;
                    starts += usize::from(missing > 0);
                    per.push(missing.to_string());
                    for (k, v) in &o.ended {
                        *ended.entry(k.clone()).or_default() += v;
                    }
                }
                assert_eq!(walkers, 300 * each, "everybody is placed and has a way");
                stood.sort_unstable();
                println!(
                    "RD bridge {name} spread {spread} {each} each way: {done} of {walkers} arrive, {crossed} crossed, {starts} of 150 starts lose somebody, still going {left}, {ended:?}; mean arrival {} ticks; stood longest median {} 95th {}; pair-ticks under 200 mm {near200}",
                    mean / 150, stood[75], stood[142],
                );
                println!("RD per {name}-{spread} {each}: {}", per.join(" "));
            }
        }
    }
}
