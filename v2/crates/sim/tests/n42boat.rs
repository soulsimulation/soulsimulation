//! TRIAL, never merged: what an independent reader of #10704 asks. Every line it prints begins with RD.
mod common;

use common::{humanoid, id, route, town_of};
use replica::encode::Name;
use replica::host::Progress;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::host::{Runner, waiting};
use sim::unstick::Ladder;
use sim::walk::World;
use sim::walk::town::Town;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

const SPEED: i64 = 1_400_000;
const TICK: i64 = 50_000;
const M: i64 = 1_000_000;

/// A deck on the open ground from x = 0, 3.2 m wide, of `n` (odd) pieces `piece` mm long, a step of 120 mm at each seam.
/// Eden's canal bridge: how long and how high its pieces are.
const CANAL: [(i64, i64); 10] = [
    (960, 188), (1320, 332), (1590, 479), (1770, 596), (1860, 662),
    (1860, 662), (1770, 596), (1590, 479), (1320, 332), (960, 188),
];

fn deck(n: i64, piece: i64, wide: i64) -> String {
    let ends: Vec<i64> = (0..=n).map(|k| if piece == 0 { CANAL[..k as usize].iter().map(|p| p.0).sum() } else { k * piece }).collect();
    let high = |k: i64| match k {
        0 => 1,
        k if k == n - 1 => 1,
        k if k % 2 == 1 => 2,
        _ => 3,
    };
    let pieces: Vec<String> = (0..n)
        .map(|k| {
            let (a, b, y, h) = (ends[k as usize], ends[k as usize + 1], if piece == 0 { CANAL[k as usize].1 } else { 120 * high(k) }, wide / 2);
            format!(
                r#"{{"level": 0, "y": {y}, "polygon": [[{a}, {h}], [{b}, {h}], [{b}, -{h}], [{a}, -{h}]], "tag": "deck", "abs": true}}"#
            )
        })
        .collect();
    let long = ends[n as usize];
    r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "path", "layer": "surface", "door": false, "mesh": false, "slots": 0}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck", "worldShape": true,
     "shape": {"path": [[0, 0], [LONG, 0]], "width": WIDE}, "floors": [PIECES]}
  ],
  "doors": [],
  "places": [],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAECAw=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": COUNT, "solids": 0, "slots": 0, "windows": 0, "doorways": 0},
  "byRef": {"core-deck@1": 1}
}"#
    .replace("LONG", &long.to_string())
    .replace("WIDE", &wide.to_string())
    .replace("PIECES", &pieces.join(", "))
    .replace("COUNT", &n.to_string())
}

struct Site {
    t: Town,
    ground: Id,
    long: i64,
    /// The boat's deck: from x, to x, its floor.
    boat: Option<(i64, i64, Id)>,
}

impl Site {
    fn on(&self, p: &Vec3) -> Id {
        match self.boat { Some((a, b, f)) if p.x > a && p.x < b => f, _ => self.ground }
    }
}

fn site(n: i64, piece: i64, wide: i64) -> Site {
    let (mut t, nodes) = town_of(
        import_eden::load(&deck(n, piece, wide)).expect("loads"),
        b"souls/rd-10704/1",
    );
    t.prepare_classes([Size::Small, Size::Medium, Size::Large])
        .expect("the sizes' ground");
    Site {
        ground: nodes["ground"],
        boat: None,
        long: if piece == 0 { CANAL.iter().map(|p| p.0).sum::<i64>() * 1000 } else { n * piece * 1000 },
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
    /// Who did not arrive: which walker, the tick its walk ended, how, and its last 24 s, a point a second (x, z mm,
    /// carried).
    lost: Vec<(usize, i64, String, Vec<(i64, i64, bool)>)>,
}

/// One second of a jam: every body still about, where, whether carried or held, its leg's link and how far off, its
/// waiting mark; and each link in turns with whom it lets in.
fn picture(r: &Runner, s: &Site, ladder: &Ladder, who: &[Id], ways: &[Way], tick: i64, names: &mut BTreeMap<Id, usize>) {
    let running = r.running_bodies();
    let mut line = format!("TR {tick}");
    let k_of = |b: Id| who.iter().position(|w| *w == b).map_or("?".to_owned(), |k| k.to_string());
    let mut name = |l: Id| { let n = names.len(); *names.entry(l).or_insert(n) };
    for (k, &b) in who.iter().enumerate() {
        let Some(body) = r.controller.body(b) else { continue };
        let p = body.pose.position;
        let east = ways[k].2.x > ways[k].1.x;
        if !running.contains(&b) && matches!(r.ended.get(&b), Some((_, Progress::Done))) { continue }
        line += &format!(" | {k}{}{} {},{}", &ways[k].0.name()[..1], if east { "E" } else { "W" }, p.x / 1000, p.z / 1000);
        if let Some(l) = r.controller.carrying(b) {
            let at = r.controller.lands_at(b).map_or((0, 0), |a| (a.1.x / 1000, a.1.z / 1000));
            line += &format!(" C{}{}>{},{}", name(l), if r.controller.held(b) { "H" } else { "" }, at.0, at.1);
        } else if r.controller.carried(b) { line += " c"; }
        if !running.contains(&b) { line += " ENDED"; continue }
        if let Some((_, leg)) = ladder.leg(b) {
            line += &format!(" to{}@{},{}", leg.link.map_or("-".into(), |l| name(l).to_string()), leg.to.x / 1000, leg.to.z / 1000);
        }
        if let Some((l, g)) = waiting(r.fields.get(&b)) { line += &format!(" w{}:{}", name(l), g / 1000); }
    }
    if let Some(t) = &s.t.turns {
        for (l, st) in t.owners.values().flatten() {
            line += &format!(" || L{} dir{:?} let {} in{}{}", name(*l), st.dir, st.granted.map_or("-".into(), &k_of), st.entered, if s.t.read_link(*l).is_some() { " SEEN" } else { "" });
        }
    }
    println!("{line}");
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

fn go(s: &mut Site, ways: &[Way], what: Option<(i64, usize, Do)>, threads: usize, most: i64, show: Option<(i64, i64)>) -> Out {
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
        let (from_on, to_on) = (s.on(from), s.on(to));
        let frame = Frame {
            node: from_on,
            slot: None,
        };
        let Ok(body) = s.t.surfaces_for(*size).expect("its ground")[&from_on]
            .place_built(me, frame, *from, Quat::IDENTITY, build)
        else {
            println!("BT not placed {k}");
            continue;
        };
        let Ok(legs) = s.t.plan(&body, to_on, *to) else {
            println!("BT no way {k} {from:?} {to:?}");
            continue;
        };
        r.controller.add_built(humanoid(), body, build).expect("added");
        r.start(me, route(&legs, SPEED, TICK)).expect("walks");
        ladder.add(me, me, SPEED, to_on, *to, legs);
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
    let mut paths: BTreeMap<Id, Vec<(i64, i64, bool)>> = BTreeMap::new();
    let mut names: BTreeMap<Id, usize> = BTreeMap::new();
    while !ladder.done(&r) && out.ticks < most {
        if let Some((from, to)) = show && (from..=to).contains(&out.ticks) && (out.ticks - from) % 20 == 0 {
            picture(&r, s, &ladder, &who, ways, out.ticks, &mut names);
        }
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


fn env(name: &str, or: u64) -> u64 { std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or) }

/// The reader's many starts, the same dice.
#[test]
fn many() {
    let mixed = [Size::Medium, Size::Standard, Size::Medium, Size::Large, Size::Standard];
    let (first, seeds, shows) = (env("N42_FROM", 0), env("N42_SEEDS", 60), env("N42_SHOW", 0));
    let sets = std::env::var("N42_SETS").unwrap_or("5x1000x3200x7,9x1000x3200x7,7x1200x3200x7".into());
    let mut all = (0, 0);
    for set in sets.split(',') {
        let v: Vec<i64> = set.split('x').map(|v| v.parse().unwrap()).collect();
        let (n, piece, wide, each) = (v[0], v[1], v[2], v[3] as usize);
        let sizes: &[Size] = if wide < 2_000 { &[Size::Standard] } else { &mixed };
        let (mut walkers, mut done, mut starts, mut left, mut mean) = (0, 0, 0, 0, 0);
        let mut ended: BTreeMap<String, usize> = BTreeMap::new();
        let (mut n200, mut n300, mut stood, mut late) = (0, 0, Vec::new(), 0);
        let (mut per, mut shown) = (Vec::new(), 0);
        for seed in first..first + seeds {
            let mut dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
            let mut roll = |most: i64| { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice % (most as u64)) as i64 };
            let mut s = site(n, piece, wide);
            let mut ways = both_ways(&s, each, each, sizes);
            for w in &mut ways {
                let out = roll(3_000) * 1000;
                w.1.x += if w.1.x < 0 { -out } else { out };
                w.1.z += (roll(400) - 200) * 1000;
            }
            let o = go(&mut s, &ways, None, 1, 4_000, None);
            walkers += o.walkers; done += o.done; left += o.left; mean += o.mean; n200 += o.near200; n300 += o.near300;
            stood.push(o.stood);
            let missing = o.walkers - o.done;
            starts += usize::from(missing > 0);
            per.push(format!("{seed}:{missing}"));
            for (k, v) in &o.ended { *ended.entry(k.clone()).or_default() += v; }
            if let Some(at) = o.lost.iter().map(|l| l.1).min() {
                // Those who gave up more than a second after the first: behind one left standing, or in the same jam.
                late += o.lost.iter().filter(|l| l.1 > at + 20).count();
                if shown < shows {
                    shown += 1;
                    println!("TRSTART {set} seed {seed}: lost {:?}", o.lost.iter().map(|l| (l.0, l.1)).collect::<Vec<_>>());
                    let mut s = site(n, piece, wide);
                    go(&mut s, &ways, None, 1, at + 20, Some((at - 340, at + 20)));
                }
            }
        }
        stood.sort_unstable();
        all = (all.0 + walkers - done, all.1 + walkers);
        println!("N42M {set}: lost {} of {walkers}, in {starts} of {seeds} starts, {late} of them over 1 s after the first; going {left}; {ended:?}; mean arrival {} ticks; stood median {} 95th {}; pair-ticks under 200 {n200} under 300 {n300}",
            walkers - done, mean / seeds as i64, stood[stood.len() / 2], stood[stood.len() * 95 / 100]);
        println!("N42P {set}: {}", per.iter().filter(|p| !p.ends_with(":0")).cloned().collect::<Vec<_>>().join(" "));
    }
    println!("N42M ALL: lost {} of {}", all.0, all.1);
}

/// The reader's still body: its order ends on the way and it stays where it stands or lands. Told by where it stands
/// then, for a meeting that takes another time has it elsewhere at the same tick.
#[test]
fn left_standing() {
    for (n, piece, wide, size) in [(5, 1_000, 3_200, Size::Medium), (5, 1_200, 3_200, Size::Large), (5, 1_000, 3_200, Size::Standard), (3, 3_000, 3_200, Size::Standard), (5, 1_000, 1_100, Size::Standard)] {
        let mut ends: BTreeMap<String, usize> = BTreeMap::new();
        let mut rows = Vec::new();
        for at in (40..200).step_by(5) {
            let mut s = site(n, piece, wide);
            let long = s.long;
            let ways = [
                (size, Vec3::new(-3 * M, 0, 0), Vec3::new(long + 3 * M, 0, 0)),
                (size, Vec3::new(long + 3 * M, 0, 0), Vec3::new(-3 * M, 0, 0)),
            ];
            let o = go(&mut s, &ways, Some((at, 1, Do::Ends)), 1, 4_000, None);
            let end = match (o.done, o.left) { (1, 0) => "arrives", (2, _) => "over before", (_, 0) => "gives up", _ => "going" };
            *ends.entry(end.into()).or_default() += 1;
            let l = o.lost.iter().find(|l| l.0 == 0).map(|l| (l.1, l.3.last().copied()));
            rows.push(format!("{at}:{}{}", &end[..1], l.map_or(String::new(), |l| format!("{l:?}"))));
        }
        println!("N42L {n}x{piece}x{wide} {}: {ends:?} {:?}", size.name(), rows);
    }
    // One of them told whole.
    let mut s = site(5, 1_000, 3_200);
    let long = s.long;
    let ways = [
        (Size::Medium, Vec3::new(-3 * M, 0, 0), Vec3::new(long + 3 * M, 0, 0)),
        (Size::Medium, Vec3::new(long + 3 * M, 0, 0), Vec3::new(-3 * M, 0, 0)),
    ];
    println!("TRSTART left standing at 80");
    go(&mut s, &ways, Some((80, 1, Do::Ends)), 1, 460, Some((60, 460)));
}

/// A doorway of the engine's own test world, people on both sides who all want through: narrow (taken in turns) and wide.
#[test]
fn doorway() {
    use sim::links::turns::narrow;
    let sizes = [Size::Medium, Size::Standard, Size::Medium, Size::Large, Size::Standard];
    let make = || {
        let (mut t, nodes) = common::town(b"souls/n42-door/1");
        t.prepare_classes([Size::Small, Size::Medium, Size::Large]).expect("the sizes' ground");
        (t, nodes)
    };
    let (t0, _) = make();
    let doors: Vec<_> = t0.buildings.iter().flat_map(|b| b.links.iter())
        .filter(|l| l.door.is_some() && l.ends.iter().all(Option::is_some)).cloned().collect();
    for l in &doors {
        println!("N42D door width {} narrow {} ends {:?}", l.width / 1000, narrow(l), l.ends.iter().flatten().map(|e| (e.middle().x / 1000, e.middle().z / 1000, e.floor == t0.ground)).collect::<Vec<_>>());
    }
    let pick = |n: bool| doors.iter().filter(|l| narrow(l) == n).max_by_key(|l| (l.ends.iter().flatten().any(|e| e.floor == t0.ground), l.width)).cloned();
    for (what, l) in [("narrow", pick(true)), ("wide", pick(false))] {
        let Some(l) = l else { println!("N42D no {what} doorway"); continue };
        for each in [2usize, 4, 7] {
            let (mut walkers, mut done, mut starts, mut mean, mut n200, mut n300) = (0, 0, 0, 0, 0, 0);
            let mut ended: BTreeMap<String, usize> = BTreeMap::new();
            for seed in 0..env("N42_SEEDS", 60) {
                let mut dice = (seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
                let mut roll = |most: i64| { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice % (most as u64)) as i64 };
                let (mut t, nodes) = make();
                // Each side's places: points within 6 m of its end, on its floor, 1 m from each other and the end.
                let mut side: Vec<Vec<Vec3>> = Vec::new();
                for e in l.ends.iter().flatten() {
                    let m = e.middle();
                    let mut got: Vec<Vec3> = Vec::new();
                    for _ in 0..4_000 {
                        if got.len() == each { break }
                        let p = Vec3::new(m.x + (roll(12_000) - 6_000) * 1000, m.y, m.z + (roll(12_000) - 6_000) * 1000);
                        let far = |q: Vec3, d: i64| common::dist(Vec3::new(p.x, 0, p.z), Vec3::new(q.x, 0, q.z)) >= d;
                        if !far(m, 1_200_000) || got.iter().any(|q| !far(*q, 1_100_000)) { continue }
                        let frame = Frame { node: e.floor, slot: None };
                        let ok = [Size::Standard, Size::Large].iter().all(|z| t.surfaces_for(*z).and_then(|s| s.get(&e.floor).map(|s| {
                            s.place_built(id(9), frame, p, Quat::IDENTITY, Build { size: *z, ..Build::STANDARD }).is_ok_and(|b| {
                                let q = b.pose.position; common::dist(Vec3::new(q.x, 0, q.z), Vec3::new(p.x, 0, p.z)) < 50_000 })
                        })).unwrap_or(false));
                        if ok { got.push(p); }
                    }
                    side.push(got);
                }
                let e: Vec<_> = l.ends.iter().flatten().collect();
                let mut r = Runner::new(TICK);
                r.threads = 1;
                let mut ladder = Ladder::new();
                let mut who = Vec::new();
                for (k, (from, to)) in (0..2 * each).map(|k| (k, if k < each { (0usize, 1usize) } else { (1, 0) })) {
                    let (Some(&a), Some(&b)) = (side[from].get(k % each), side[to].get(k % each)) else { continue };
                    let me = id(10 + k as u64);
                    let size = sizes[k % sizes.len()];
                    t.set_class(me, size);
                    let build = Build { size, ..Build::STANDARD };
                    let frame = Frame { node: e[from].floor, slot: None };
                    let Ok(body) = t.surfaces_for(size).expect("its ground")[&e[from].floor].place_built(me, frame, a, Quat::IDENTITY, build) else { continue };
                    let Ok(legs) = t.plan(&body, e[to].floor, b) else { continue };
                    r.controller.add_built(humanoid(), body, build).expect("added");
                    r.start(me, route(&legs, SPEED, TICK)).expect("walks");
                    ladder.add(me, me, SPEED, e[to].floor, b, legs);
                    who.push(me);
                }
                let _ = &nodes;
                let mut ticks = 0;
                while !ladder.done(&r) && ticks < 4_000 {
                    ladder.step(&mut r, &mut t).unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
                    ticks += 1;
                    let at: Vec<(Id, Vec3)> = who.iter().filter(|b| r.controller.carrying(**b).is_none()).filter_map(|b| r.controller.body(*b)).map(|b| (sim::walk::node_of(b), b.pose.position)).collect();
                    for (i, a) in at.iter().enumerate() { for b in &at[i + 1..] {
                        if a.0 != b.0 { continue }
                        let d = common::dist(Vec3::new(a.1.x, 0, a.1.z), Vec3::new(b.1.x, 0, b.1.z));
                        n200 += i64::from(d < 200_000); n300 += i64::from(d < 300_000);
                    } }
                }
                walkers += who.len();
                let mut fine = 0;
                for b in &who { match r.ended.get(b) { Some((at, Progress::Done)) => { fine += 1; mean += at / TICK; } Some((_, p)) => *ended.entry(format!("{p:?}")).or_default() += 1, None => *ended.entry("going".into()).or_default() += 1 } }
                done += fine; starts += usize::from(fine < who.len());
            }
            println!("N42D {what} {} mm, {each} each way: lost {} of {walkers}, in {starts} starts; {ended:?}; mean arrival {} ticks; pair-ticks under 200 {n200} under 300 {n300}", l.width / 1000, walkers - done, mean / (done as i64).max(1));
        }
    }
}

/// A row of people standing by their own order all across the deck's second piece: nobody gets by, and every walk ends by
/// name in the end.
#[test]
fn shut_in() {
    for each in [1usize, 2, 4, 7] {
        for (n, piece) in [(5, 1_000), (5, 1_200), (5, 2_000)] {
            let mut s = site(n, piece, 3_200);
            let mixed = [Size::Medium, Size::Standard, Size::Medium, Size::Large, Size::Standard];
            let ways = both_ways(&s, each, each, &mixed);
            let mut r = Runner::new(TICK);
            r.threads = 1;
            let mut ladder = Ladder::new();
            let mut who = Vec::new();
            for (k, (size, from, to)) in ways.iter().enumerate() {
                let me = id(10 + k as u64);
                s.t.set_class(me, *size);
                let build = Build { size: *size, ..Build::STANDARD };
                let frame = Frame { node: s.ground, slot: None };
                let body = s.t.surfaces_for(*size).expect("its ground")[&s.ground].place_built(me, frame, *from, Quat::IDENTITY, build).unwrap_or_else(|e| panic!("{}", e.detail));
                let legs = s.t.plan(&body, s.ground, *to).unwrap_or_else(|e| panic!("{}", e.detail));
                r.controller.add_built(humanoid(), body, build).expect("added");
                r.start(me, route(&legs, SPEED, TICK)).expect("walks");
                ladder.add(me, me, SPEED, s.ground, *to, legs);
                who.push(me);
            }
            // The row: walked onto the piece as the first leg of a walk of its own is not needed: stood on its floor.
            let mid = piece * 1000 * 3 / 2;
            let mut row = 0;
            for k in 0..11i64 {
                let me = id(100 + k as u64);
                let z = -1_500_000 + k * 300_000;
                s.t.set_class(me, Size::Standard);
                let floors: Vec<Id> = s.t.surfaces_for(Size::Standard).expect("ground").keys().copied().collect();
                for f in floors {
                    let frame = Frame { node: f, slot: None };
                    let Ok(b) = s.t.surfaces_for(Size::Standard).expect("ground")[&f].place_built(me, frame, Vec3::new(mid, 240_000, z), Quat::IDENTITY, Build::STANDARD) else { continue };
                    let q = b.pose.position;
                    if (q.y - 240_000).abs() > 50_000 || (q.x - mid).abs() > 100_000 { continue }
                    r.controller.add_built(humanoid(), b, Build::STANDARD).expect("added");
                    r.staying.insert(me);
                    row += 1;
                    break;
                }
            }
            let mut ticks = 0;
            while !ladder.done(&r) && ticks < 6_000 {
                ladder.step(&mut r, &mut s.t).unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
                ticks += 1;
            }
            let mut ends: BTreeMap<String, (usize, i64)> = BTreeMap::new();
            for b in &who {
                let (k, at) = r.ended.get(b).map_or(("GOING".to_owned(), ticks), |(at, p)| (format!("{p:?}"), at / TICK));
                let e = ends.entry(k).or_default();
                e.0 += 1;
                e.1 = e.1.max(at);
            }
            println!("N42B {n}x{piece} {each} each way, a row of {row}: {ends:?}");
        }
    }
}


/// A jetty 200 mm high from x = 0 to 4 m and a boat's deck beside its end, from 4 to 8 m, 480 mm high: `wide` mm wide.
fn moored(wide: i64) -> String {
    let half = wide / 2;
    let p = |a: i64, b: i64, y: i64| format!(r#"{{"level": 0, "y": {y}, "polygon": [[{a}, {half}], [{b}, {half}], [{b}, -{half}], [{a}, -{half}]], "tag": "deck", "abs": true}}"#);
    let one = deck(3, 1_000, wide);
    // The same facts as the decks', with these two pieces.
    let i = one.find("\"floors\": [").unwrap() + "\"floors\": [".len();
    let j = i + one[i..].find("]}\n").unwrap();
    let mut s = one[..i].to_owned();
    s += &format!("{}, {}", p(0, 4_000, HIGH.with(|h| h.get())), p(4_000, 8_000, 2 * HIGH.with(|h| h.get())));
    s += &one[j..];
    s.replace("[3000, 0]", "[8000, 0]").replace("\"floor surfaces\": 3", "\"floor surfaces\": 2")
}
thread_local! { static HIGH: std::cell::Cell<i64> = const { std::cell::Cell::new(200) }; }

#[test]
fn boat() {
    let seeds = env("N42_SEEDS", 100);
    HIGH.with(|h| h.set(env("N42_HIGH", 200) as i64));
    for (wide, each) in [(3_200i64, 3usize), (3_200, 4), (2_100, 3), (2_100, 4), (1_500, 2), (1_500, 3)] {
        let (mut walkers, mut done, mut left, mut mean, mut lastly, mut n300, mut starts) = (0, 0, 0, 0, 0, 0, 0);
        let mut ended: BTreeMap<String, usize> = BTreeMap::new();
        let mut stood = Vec::new();
        for seed in 0..seeds {
            let mut dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
            let mut roll = |most: i64| { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice % (most as u64)) as i64 };
            let (mut t, nodes) = town_of(import_eden::load(&moored(wide)).expect("loads"), b"souls/rd-10704/1");
            t.prepare_classes([Size::Medium, Size::Standard]).expect("the sizes' ground");
            let ground = nodes["ground"];
            let mid = Vec3::new(6 * M, 0, 0);
            let floors: Vec<Id> = t.surfaces_for(Size::Standard).expect("ground").iter().filter(|(n, s)| **n != ground && s.place_built(id(9), Frame { node: **n, slot: None }, mid, Quat::IDENTITY, Build::STANDARD).is_ok()).map(|(n, _)| *n).collect();
            if seed == 0 { println!("BT {wide}: the boat's floors {}", floors.len()); }
            let Some(&floor) = floors.first() else { println!("BT no floor"); return };
            let mut s = Site { t, ground, long: 8 * M, boat: Some((4 * M, 8 * M, floor)) };
            // On the boat two rows (one on a narrow one) along its length; ashore a loose group before the jetty.
            let rows: i64 = if wide >= 2_000 { 2 } else { 1 };
            let berth = |k: usize| { let (c, r) = (k as i64 / rows, k as i64 % rows); Vec3::new(5_000_000 + c * 950_000, 0, if rows == 1 { 0 } else { (2 * r - 1) * 500_000 }) };
            let mut ways: Vec<Way> = Vec::new();
            for k in 0..each {
                let out = Vec3::new(-(2 * M + (k as i64 / 3) * 1_100_000) - roll(2_500) * 1000, 0, (k as i64 % 3 - 1) * 1_100_000 + (roll(300) - 150) * 1000);
                let size = if k % 2 == 0 { Size::Standard } else { Size::Medium };
                ways.push((size, out, berth(k)));
                let away = Vec3::new(-(7 * M + (k as i64 / 3) * 1_100_000), 0, (k as i64 % 3 - 1) * 1_100_000);
                ways.push((size, berth(k), away));
            }
            let o = go(&mut s, &ways, None, 1, 4_000, None);
            walkers += o.walkers; done += o.done; left += o.left; mean += o.mean; lastly += o.last; n300 += o.near300;
            starts += usize::from(o.done < o.walkers);
            stood.push(o.stood);
            for (k, v) in &o.ended { *ended.entry(k.clone()).or_default() += v; }
        }
        stood.sort_unstable();
        println!("BT boat {wide} mm wide, {each} on and {each} off: lost {} of {walkers} in {starts} of {seeds} starts, going {left}, {ended:?}; mean arrival {} ticks, last {} ticks; stood median {} 95th {} longest {}; pair-ticks under 300 mm {n300}",
            walkers - done, mean / seeds as i64, lastly / seeds as i64, stood[stood.len() / 2], stood[stood.len() * 95 / 100], stood[stood.len() - 1]);
    }
}
