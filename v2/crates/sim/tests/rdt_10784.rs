// Two links whose ends lie close together (a deck of short level pieces, each a step above the last: a body crosses
// every seam by the seam's own step link, and on a piece about as long as a body is wide the ends of the steps on its
// two sides lie nearer each other than two bodies' room). Two who walk over such a deck toward each other are carried
// over two different links to one place: the second waits until the first has landed (`Controller::landing_met`), and
// whoever stands where the other lands steps aside along the edge, for straight back the ground ends
// (`skills::route`, `KEEP`). Before, the second hung over the first for the 2 s a landing waits, 8 to 128 mm off.
// A crowd from both sides gets over such a deck too: a step that has stood still is taken in turns by its walkers, a
// turn not used passes on (`links::turns`, `STEP_HELD`), and those who wait keep out of both mouths and make room for
// whoever has to come out of one. One left standing on it is stepped aside, whichever link the walker goes to
// (`unstick`), and where nobody gets by at all every walk still ends by name.
// `cargo test -p sim --test close_ends -- --nocapture` prints each meeting.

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

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs
const M: i64 = 1_000_000;
/// Two walkers' middles nearer than this are too near, µm (the crowd check's bar 5).
const TOO_NEAR: i64 = 300_000;

/// How many pieces the deck two meet on has.
const PIECES: i64 = 5;

/// A deck on the open ground from x = 0, 3.2 m wide about z = 0: `n` (odd) pieces `piece` mm long, the first and the last
/// 120 mm high, those between 240 and 360 mm by turns: a step up or down at every seam.
fn deck(n: i64, piece: i64) -> String {
    let high = |k: i64| {
        if k % (n - 1) == 0 {
            120
        } else {
            360 - 120 * (k % 2)
        }
    };
    let pieces: Vec<String> = (0..n)
        .map(|k| {
            let (a, b, y) = (k * piece, (k + 1) * piece, high(k));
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

/// Where `who` is, on the plan of the open ground (the deck lies where its origin is: one frame).
fn at(c: &Runner, who: Id) -> Vec3 {
    c.controller.body(who).expect("a walker").pose.position
}

fn apart(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

/// One walker of a crowd: its size, from where and to where, µm.
type Way = (Size, Vec3, Vec3);

/// `each` people from either side to the places of those across, in rows of eleven 1.1 m apart from 2 m before the deck,
/// each up to 3 m farther out and 0.2 m to a side as `seed` throws it.
fn both_ways(long: i64, each: usize, seed: u64) -> Vec<Way> {
    const SIZES: [Size; 5] = [
        Size::Medium,
        Size::Standard,
        Size::Medium,
        Size::Large,
        Size::Standard,
    ];
    let mut dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    let mut roll = |most: u64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        (dice % most) as i64
    };
    (0..2 * each)
        .map(|k| {
            let (k, back) = (k % each, k >= each);
            let x = -(2 * M + (k / 11) as i64 * 1_100_000);
            let z = ((k % 11) as i64 - 5) * 1_100_000;
            let (out, side) = (roll(3_000) * 1000, (roll(400) - 200) * 1000);
            let size = SIZES[(k + usize::from(back)) % SIZES.len()];
            let (near, far) = (Vec3::new(x, 0, z), Vec3::new(long - x, 0, z));
            if back {
                (size, Vec3::new(far.x + out, 0, z + side), near)
            } else {
                (size, Vec3::new(near.x - out, 0, z + side), far)
            }
        })
        .collect()
}


// ---- Trial, never merged: ways to leave a crowd standing.
use sim::unstick::Rung;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// A deck `wide` mm wide; the pieces as in `deck`.
fn deck_of(n: i64, piece: i64, wide: i64) -> String {
    deck(n, piece).replace("1600]", &format!("{}]", wide / 2)).replace("\"width\": 3200", &format!("\"width\": {wide}"))
}

/// A plus of pieces: a middle one `mid` mm square, 360 high, and four arms of two pieces of `piece` mm, 240 and 120.
fn plus(mid: i64, piece: i64) -> String {
    let h = mid / 2;
    let mut polys = vec![(360, [[-h, h], [h, h], [h, -h], [-h, -h]])];
    for k in 0..2 {
        let (a, b, y) = (h + k * piece, h + (k + 1) * piece, 240 - 120 * k);
        polys.push((y, [[a, h], [b, h], [b, -h], [a, -h]]));
        polys.push((y, [[-b, h], [-a, h], [-a, -h], [-b, -h]]));
        polys.push((y, [[-h, b], [h, b], [h, a], [-h, a]]));
        polys.push((y, [[-h, -a], [h, -a], [h, -b], [-h, -b]]));
    }
    let far = h + 2 * piece;
    let all: Vec<String> = polys.iter().map(|(y, p)| format!(r#"{{"level": 0, "y": {y}, "polygon": {p:?}, "tag": "deck", "abs": true}}"#)).collect();
    let was = deck(5, 1000);
    let from = was.find("\"floors\": [").unwrap() + 11;
    let to = was[from..].find("]}\n").unwrap() + from;
    let mut s = was.clone();
    s.replace_range(from..to, &all.join(", "));
    s.replace("[[0, 0], [5000, 0]]", &format!("[[-{far}, 0], [{far}, 0]]")).replace("\"floor surfaces\": 5", "\"floor surfaces\": 9")
        .replace("\"width\": 3200", &format!("\"width\": {}", 2 * far))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort { Still, Holds, Seat, Stays }
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act { Ends, Gone, Stays, TurnsBack, Shoved, Restart, Shut }

#[derive(Default)]
struct Out {
    lost: Vec<(usize, String, i64)>,
    standing: usize,
    last: i64,
    mean: i64,
    digest: u64,
    acted: Option<(usize, i64)>,
    asides: BTreeMap<Id, (usize, i64)>,
    us: Vec<u128>,
    refused: usize,
    notes: Vec<String>,
}

struct Scene<'a> {
    json: String,
    ways: Vec<Way>,
    blocks: Vec<(Sort, i64, i64)>,
    act: Option<(Act, usize)>,
    threads: usize,
    most: i64,
    /// Starts of the walkers, in ticks: none is all at 0.
    starts: Option<&'a dyn Fn(usize) -> i64>,
}

fn scene(json: String, ways: Vec<Way>) -> Scene<'static> {
    Scene { json, ways, blocks: Vec::new(), act: None, threads: 1, most: 6_000, starts: None }
}

fn turn_at_a_step(t: &Town) -> Option<(Id, Id)> {
    let turns = t.turns.as_ref()?;
    t.buildings.iter().flat_map(|b| b.links.iter()).filter(|l| l.kind == sim::links::Kind::Step)
        .find_map(|l| turns.state(l).and_then(|s| s.granted).map(|w| (l.id, w)))
}

fn go(s: &Scene) -> Out {
    let (mut t, nodes) = town_of(import_eden::load(&s.json).expect("loads"), b"souls/rdt-10784");
    t.prepare_classes([Size::Medium, Size::Large]).expect("the sizes' ground");
    let ground = nodes["ground"];
    let mut c = Runner::new(TICK);
    c.threads = s.threads;
    let mut ladder = Ladder::new();
    let who = |k: usize| id(10 + k as u64);
    let stand = |t: &mut Town, c: &mut Runner, who: Id, size: Size, x: i64, z: i64, deck: bool| {
        t.set_class(who, size);
        let build = Build { size, ..Build::STANDARD };
        let floors = t.surfaces_for(size).expect("ground");
        // The highest floor there.
        let mut best: Option<sim::mover::Body> = None;
        for (node, f) in floors.iter() {
            if !deck && *node != ground { continue; }
            for y in [0, 120_000, 240_000, 360_000] {
                if !deck && y > 0 { continue; }
                let at = Vec3::new(x, y, z);
                if let Ok(b) = f.place_built(who, Frame { node: *node, slot: None }, at, Quat::IDENTITY, build)
                    && b.pose.position.x == x && b.pose.position.z == z
                    && best.is_none_or(|o| b.pose.position.y > o.pose.position.y) { best = Some(b); }
            }
        }
        let body = best?;
        c.controller.add_built(humanoid(), body, build).ok()?;
        Some(body)
    };
    for (k, &(size, from, to)) in s.ways.iter().enumerate() {
        let body = stand(&mut t, &mut c, who(k), size, from.x, from.z, false).expect("a start");
        if s.starts.is_none_or(|f| f(k) == 0) {
            let legs = t.plan(&body, ground, to).unwrap_or_else(|e| panic!("no way: {}: {}", e.name, e.detail));
            c.start(who(k), route(&legs, SPEED, TICK)).expect("walks");
            ladder.add(who(k), who(k), SPEED, ground, to, legs);
        }
    }
    let mut holders = std::collections::BTreeSet::new();
    let mut from = BTreeMap::new();
    for (k, &(sort, x, z)) in s.blocks.iter().enumerate() {
        let b = id(500 + k as u64);
        let Some(body) = stand(&mut t, &mut c, b, Size::Standard, x, z, true) else {
            assert!(s.blocks.len() >= 1_000, "no place at {x} {z}");
            continue
        };
        if from.len() >= CAP.load(std::sync::atomic::Ordering::Relaxed) { c.controller.remove(b); continue; }
        from.insert(b, body.pose.position);
        match sort {
            Sort::Still => {}
            Sort::Holds => { holders.insert(b); }
            Sort::Seat => { c.in_place.insert(b); }
            Sort::Stays => { c.staying.insert(b); }
        }
    }
    if s.blocks.len() >= 1_000 { println!("RDT   still bodies placed {}", from.len()); }
    let mut out = Out::default();
    let mut seen = 0;
    let mut was_turn = None;
    let mut due: Option<Id> = None;
    let mut dice = 0xcbf2_9ce4_8422_2325u64;
    let mut later = s.ways.len();
    if s.starts.is_some() { later = 0; }
    let mut hold = 0;
    for tick in 0..s.most {
        if let Some(f) = s.starts {
            for k in 0..s.ways.len() {
                if tick > 0 && f(k) == tick {
                    let body = *c.controller.body(who(k)).unwrap();
                    let to = s.ways[k].2;
                    let legs = t.plan(&body, ground, to).expect("a way");
                    c.start(who(k), route(&legs, SPEED, TICK)).expect("walks");
                    ladder.add(who(k), who(k), SPEED, ground, to, legs);
                }
                later = later.max(f(k) as usize);
            }
        }
        if ladder.done(&c) && (s.starts.is_none() || tick > later as i64) { break; }
        if let Some((act, nth)) = s.act {
            let turn = turn_at_a_step(&t);
            if turn != was_turn && turn.is_some() { seen += 1; }
            was_turn = turn;
            if out.acted.is_none() && seen == nth && let Some((link, w)) = turn && c.controller.carrying(w).is_none() && c.running(w) {
                let k = (0..s.ways.len()).find(|&k| who(k) == w).unwrap();
                out.acted = Some((k, tick));
                let name = || Name::new("test-ended").unwrap();
                match act {
                    Act::Ends => c.end(w, name()),
                    Act::Gone => { c.end(w, name()); c.controller.remove(w); c.forget(w); c.fields.remove(&w); }
                    Act::Stays => { c.end(w, name()); c.staying.insert(w); }
                    Act::TurnsBack => {
                        c.end(w, name());
                        due = Some(w);
                    }
                    Act::Shoved => {
                        let b = *c.controller.body(w).unwrap();
                        let p = b.pose.position;
                        let to = Vec3::new(p.x, p.y, p.z + if p.z > 0 { -400_000 } else { 400_000 });
                        let track = sim::controller::Track { link: None, line: vec![to], speed: SPEED, to: sim::walk::node_of(&b), arrive: None, hold: false };
                        let _ = c.controller.carry(w, track);
                    }
                    Act::Restart => {
                        t.turns = Some(sim::links::turns::Turns::new());
                        hold = 1;
                    }
                    Act::Shut => {
                        for b in &mut t.buildings { for l in &mut b.links { if l.id == link { l.blocked = Some("shut"); } } }
                    }
                }
            }
        }
        // After a restart every walk is begun again from where its body stands (those being carried, once they land).
        if hold > 0 {
            hold += 1;
            if hold == 2 {
                due = None;
                for k in 0..s.ways.len() {
                    if !c.running(who(k)) || c.controller.carrying(who(k)).is_some() { continue; }
                    let body = *c.controller.body(who(k)).unwrap();
                    let to = s.ways[k].2;
                    if let Ok(legs) = t.plan(&body, ground, to) {
                        c.end(who(k), Name::new("test-ended").unwrap());
                        c.start(who(k), route(&legs, SPEED, TICK)).expect("walks");
                        ladder.add(who(k), who(k), SPEED, ground, to, legs);
                    }
                }
            }
        }
        if let Some(w) = due.take() {
            let k = out.acted.unwrap().0;
            let body = *c.controller.body(w).unwrap();
            let to = s.ways[k].1;
            if let Ok(legs) = t.plan(&body, ground, to) {
                c.start(w, route(&legs, SPEED, TICK)).expect("walks back");
                ladder.add(w, w, SPEED, ground, to, legs);
            }
        }
        c.holders(holders.clone());
        if std::env::var("RDT_TRACE").is_ok() && tick % 10 == 0 && (1_500..2_300).contains(&tick) {
            for k in 0..s.ways.len() {
                if !c.running(who(k)) { continue; }
                let b = c.controller.body(who(k)).unwrap();
                println!("LONE {tick} #{k} node {:?} at {:?} v {:?} carrying {:?} leg {:?} corner {:?} goal {:?}", sim::walk::node_of(b).counter(), (b.pose.position.x / 1000, b.pose.position.y / 1000, b.pose.position.z / 1000), (b.linear.x / 1000, b.linear.z / 1000), c.controller.carrying(who(k)).map(|l| l.counter()), ladder.leg(who(k)).map(|l| (l.0, l.1.to.x / 1000, l.1.to.z / 1000, l.1.link.map(|l| l.counter()))), t.next_corner_toward(who(k)).map(|c| (c.1[0] / 1000, c.1[1] / 1000)), (s.ways[k].2.x / 1000, s.ways[k].2.z / 1000));
            }
        }
        let t0 = std::time::Instant::now();
        if ladder.step(&mut c, &mut t).is_err() { out.refused += 1; }
        out.us.push(t0.elapsed().as_micros());
        for b in c.controller.bodies() {
            let p = b.pose.position;
            for v in [p.x, p.y, p.z] { dice = (dice ^ v as u64).wrapping_mul(0x100_0000_01b3); }
        }
        out.last = tick;
    }
    let mut sum = 0;
    let mut n = 0;
    if !c.runs.is_empty() {
        for k in 0..s.ways.len() {
            if !c.running(who(k)) { continue; }
            let b = c.controller.body(who(k)).unwrap();
            let f = c.fields.get(&who(k));
            for q in ladder.log.iter().filter(|q| q.who == who(k)).rev().take(12) { out.notes.push(format!("  rung {} {}", q.at / 1000, q.rung.name())); }
            out.notes.push(format!("{k} {:?} at {:?} goal x {} carried {:?} held {} marks {:?} leg {:?}", s.ways[k].0, (b.pose.position.x / 1000, b.pose.position.y / 1000, b.pose.position.z / 1000), s.ways[k].2.x / 1000,
                c.controller.carrying(who(k)), c.controller.held(who(k)), f.map(|f| f.iter().map(|(k, v)| format!("{k}={v:?}")).collect::<Vec<_>>().join(" ")).unwrap_or_default().chars().take(260).collect::<String>(),
                ladder.leg(who(k)).map(|l| (l.0, l.1.to.x / 1000, l.1.to.z / 1000, l.1.link))));
        }
        if let Some(turns) = t.turns.as_ref() {
            for l in t.buildings.iter().flat_map(|b| b.links.iter()) {
                let Some(st) = turns.state(l) else { continue };
                let (mut g, mut tb) = (0, 0);
                for x in &st.timeline { match x { sim::links::turns::Turn::Grant { .. } => g += 1, sim::links::turns::Turn::TakenBack { .. } => tb += 1, _ => {} } }
                let line: Vec<String> = st.timeline.iter().rev().take(14).map(|x| format!("{x:?}")).collect();
                out.notes.push(format!("link {:?} {:?} width {} ends {:?} dir {:?} granted {:?} grants {g} back {tb} waits {:?} last {}", l.id, l.kind, l.width, l.ends.map(|e| e.map(|e| (e.middle().x / 1000, e.middle().z / 1000))), st.dir, st.granted, st.waits.keys().collect::<Vec<_>>(), line.join("; ")));
            }
        }
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        for r in ladder.log.iter().filter(|r| r.at > c.now - 60_000_000) { *by.entry(format!("{:?} {}", r.who, r.rung.name())).or_default() += 1; }
        out.notes.push(format!("rungs of the last minute {by:?}"));
    }
    for k in 0..s.ways.len() {
        match c.ended.get(&who(k)) {
            Some((at, Progress::Done)) => { sum += at / TICK; n += 1; }
            Some((at, e)) => out.lost.push((k, format!("{e:?}"), at / TICK)),
            None if s.starts.is_some_and(|f| f(k) >= s.most) => {}
            None => out.standing += 1,
        }
    }
    out.mean = if n > 0 { sum / n } else { 0 };
    out.digest = dice;
    for r in &ladder.log {
        if let Rung::StepAside { body, from, to, .. } = r.rung {
            let e = out.asides.entry(body).or_default();
            e.0 += 1;
            e.1 += apart(from, to);
        }
    }
    out
}

/// Runs `n` jobs on all processors and gives their answers in order.
fn all<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let got = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= n { break; }
                let r = f(k);
                got.lock().unwrap().push((k, r));
            });
        }
    });
    let mut v = got.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

fn told(o: &Out) -> String {
    let mut by: BTreeMap<String, usize> = BTreeMap::new();
    for l in &o.lost { *by.entry(l.1.clone()).or_default() += 1; }
    format!("lost {} {:?} standing {} last {} mean {} refused {}", o.lost.len(), by, o.standing, o.last, o.mean, o.refused)
}

/// Sums over the scenes of one group.
fn sum(what: &str, outs: &[Out], walks: usize) {
    let lost: usize = outs.iter().map(|o| o.lost.iter().filter(|l| !l.1.contains("test-ended")).count()).sum();
    let standing: usize = outs.iter().map(|o| o.standing).sum();
    let last = outs.iter().map(|o| o.last).max().unwrap_or(0);
    let worst = outs.iter().map(|o| o.lost.len()).max().unwrap_or(0);
    let mean = outs.iter().map(|o| o.mean).sum::<i64>() / outs.len().max(1) as i64;
    let refused: usize = outs.iter().map(|o| o.refused).sum();
    let acted = outs.iter().filter(|o| o.acted.is_some()).count();
    println!("RDT {what}: scenes {} walks {walks} lost {lost} (worst {worst}) STANDING {standing} last tick {last} mean {mean} refused {refused} acted {acted}", outs.len());
    if let Some((k, o)) = outs.iter().enumerate().find(|(_, o)| o.standing > 0) {
        println!("RDT   SEED {k} {}", told(o));
        for n in &o.notes { println!("RDT     {}", n.chars().take(1_200).collect::<String>()); }
    }
}

/// One body that is not to be moved (or is) on a piece, 0 to 1.2 m off the middle, and seven from either side or all from one.
#[test]
fn rdt_a_one_in_the_way() {
    for (n, piece) in [(5, 1_000), (5, 1_200), (5, 2_000), (3, 3_000)] {
        for sort in [Sort::Still, Sort::Holds, Sort::Seat, Sort::Stays] {
            for z in [0, 300, 600, 900, 1_200] {
                for one in [false, true] {
                    let outs = all(10, |seed| {
                        let mut ways = both_ways(n * piece * 1000, 7, seed as u64);
                        if one { ways.truncate(7); }
                        let mut s = scene(deck(n, piece), ways);
                        // The middle piece, 0.35 m in from its edge: where a step from the side lands.
                        s.blocks = vec![(sort, (n / 2 * piece + 350) * 1000, z * 1000)];
                        go(&s)
                    });
                    sum(&format!("A {n}x{piece} {sort:?} z{z} {}", if one { "oneway" } else { "both" }), &outs, outs.len() * if one { 7 } else { 14 });
                }
            }
        }
    }
}

/// Something happens to the one whose turn it is.
#[test]
fn rdt_b_the_one_let_in() {
    for (n, piece, wide) in [(5, 1_000, 3_200), (7, 1_200, 3_200), (5, 1_200, 1_600)] {
        for act in [Act::Ends, Act::Gone, Act::Stays, Act::TurnsBack, Act::Shoved, Act::Restart, Act::Shut] {
            let outs = all(24, |k| {
                let mut s = scene(deck_of(n, piece, wide), both_ways(n * piece * 1000, 7, (k / 4) as u64));
                s.act = Some((act, [1, 3, 8, 15][k % 4]));
                go(&s)
            });
            sum(&format!("B {n}x{piece} wide {wide} {act:?}"), &outs, outs.len() * 14);
            for (k, o) in outs.iter().enumerate() { if o.standing > 0 { println!("RDT   {k}: {:?} {}", o.acted, told(o)); for n in &o.notes { println!("RDT     {}", n.chars().take(900).collect::<String>()); } } }
        }
    }
}

/// Decks of every sort.
#[test]
fn rdt_c_decks() {
    for wide in [1_300, 1_600, 2_200, 3_200] {
        for (n, piece) in [(3, 800), (5, 800), (5, 1_000), (7, 1_200), (5, 1_500), (3, 2_500)] {
            for each in [3, 7, 12] {
                let outs = all(12, |seed| go(&scene(deck_of(n, piece, wide), both_ways(n * piece * 1000, each, 100 + seed as u64))));
                sum(&format!("C {n}x{piece} wide {wide} each {each}"), &outs, outs.len() * 2 * each);
            }
        }
    }
    let outs = all(24, |seed| go(&scene(deck(7, 1_200), both_ways(7 * 1_200_000, 10, seed as u64))));
    sum("C price 7x1200 each 10", &outs, 24 * 20);
}

/// A row nobody passes, of each sort, and crowds of up to 24 that go on coming.
#[test]
fn rdt_d_shut_in() {
    for (n, piece) in [(5, 1_000), (5, 1_200), (5, 2_000)] {
        for sort in [Sort::Holds, Sort::Stays] {
            for each in [4, 7, 12] {
                for coming in [false, true] {
                    let outs = all(12, |seed| {
                        let mut s = scene(deck(n, piece), both_ways(n * piece * 1000, each, seed as u64));
                        s.blocks = (0..9).map(|k| (sort, piece * 1_500, (k - 4) * 300_000)).collect();
                        let f = |k: usize| (k as i64 % 12) * 100;
                        if coming { s.starts = Some(&f); }
                        go(&s)
                    });
                    sum(&format!("D {n}x{piece} row {sort:?} each {each} {}", if coming { "one every 5 s" } else { "at once" }), &outs, outs.len() * 2 * each);
                }
            }
        }
    }
}

/// Groups from three and four sides over a plus of pieces.
#[test]
fn rdt_e_sides() {
    for (mid, piece) in [(1_300, 1_000), (1_600, 1_000), (2_200, 1_200), (3_200, 1_000)] {
        for sides in [2, 3, 4] {
            for each in [3, 6] {
                let outs = all(12, |seed| {
                    let far = (mid / 2 + 2 * piece) * 1000;
                    // Straight ahead over the plus, in rows of three.
                    let mut ways = Vec::new();
                    let mut dice = 7u64 + seed as u64 * 7919;
                    for side in 0..sides {
                        for k in 0..each {
                            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                            let j = ((dice >> 33) % 600) as i64 * 1000;
                            let along = far + 1_500_000 + (k / 3) as i64 * 900_000 + j;
                            let off = (k as i64 % 3 - 1) * 700_000;
                            let turn = |x: i64, z: i64| match side { 0 => (x, z), 1 => (-x, z), 2 => (z, x), _ => (z, -x) };
                            let (a, b) = (turn(-along, off), turn(along, off));
                            ways.push((if k % 2 == 0 { Size::Medium } else { Size::Standard }, Vec3::new(a.0, 0, a.1), Vec3::new(b.0, 0, b.1)));
                        }
                    }
                    go(&scene(plus(mid, piece), ways))
                });
                sum(&format!("E plus {mid} arms {piece} sides {sides} each {each}"), &outs, outs.len() * sides * each);
            }
        }
    }
}

/// One Soul standing on the deck with nobody's order, and 60 who walk by it one after another: how often and how far it is moved.
#[test]
fn rdt_f_the_still_one() {
    for (n, piece) in [(5, 1_000), (3, 2_000), (5, 1_200)] {
        for (place, x) in [("middle", n / 2 * piece + 350), ("first piece", 350), ("the ground beyond", -350)] {
            let outs = all(6, |seed| {
                let mut ways = Vec::new();
                for r in 0..6 { ways.extend(both_ways(n * piece * 1000, 5, seed as u64 * 10 + r).into_iter().enumerate().map(|(i, w)| {
                    let shift = r as i64 * 600_000 * if i < 5 { -1 } else { 1 };
                    (w.0, Vec3::new(w.1.x + shift, 0, w.1.z), Vec3::new(w.2.x - shift, 0, w.2.z)) })); }
                let f = |k: usize| (k as i64 / 10) * 200;
                let mut s = scene(deck(n, piece), ways);
                s.blocks = vec![(Sort::Still, x * 1000, 0)];
                s.starts = Some(&f);
                go(&s)
            });
            sum(&format!("F {n}x{piece} {place}"), &outs, 360);
            println!("RDT   F moved, how often and mm in all: {:?}", outs.iter().map(|o| o.asides.get(&id(500)).map_or((0, 0), |a| (a.0, a.1 / 1000))).collect::<Vec<_>>());
        }
    }
}

/// The same every time, on one thread and on four.
#[test]
fn rdt_g_the_same() {
    let outs = all(24, |k| {
        let mut s = scene(deck([5, 7, 5][k / 3 % 3], [1_000, 1_200, 2_000][k / 3 % 3]), both_ways([5, 7, 5][k / 3 % 3] * [1_000, 1_200, 2_000][k / 3 % 3] * 1000, 10, (k / 3) as u64));
        s.threads = [1, 1, 4][k % 3];
        go(&s).digest
    });
    let bad = outs.chunks(3).filter(|d| d[0] != d[1] || d[0] != d[2]).count();
    println!("RDT G: 8 crowds, twice on one thread and once on four: {bad} differ; {outs:x?}");
}

static CAP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(usize::MAX);

/// What a tick costs with 200 and 1,000 standing about, some of them near the deck.
#[test]
fn rdt_h_cost() {
    for still in [0usize, 200, 1_000] {
        for each in [11, 22] {
            let mut best = (u128::MAX, u128::MAX, u128::MAX);
            for _ in 0..3 {
                let mut s = scene(deck(7, 1_200), both_ways(7 * 1_200_000, each, 3).into_iter().filter(|w| w.1.z.abs() < 1_500_000).collect());
                let mut spots = Vec::new();
                for r in 0..60i64 { for c in 0..60i64 { for side in [1, -1] { spots.push((-9_000 + c * 450, side * (2_250 + r * 450))); } } }
                CAP.store(still, std::sync::atomic::Ordering::Relaxed);
                s.blocks = spots.into_iter().map(|(x, z)| (Sort::Still, x * 1000, z * 1000)).collect();
                s.most = 500;
                let mut o = go(&s);
                o.us.sort();
                let n = o.us.len();
                best = (best.0.min(o.us.iter().sum::<u128>() / n as u128), best.1.min(o.us[n * 99 / 100]), best.2.min(o.us[n - 1]));
            }
            println!("RDT H still {still} walkers {}: a tick {} us mean, {} p99, {} worst (best of 3)", if each == 11 { 6 } else { 12 }, best.0, best.1, best.2);
        }
    }
}

/// Decks hardly wider than a narrow link, for up to half an hour.
#[test]
fn rdt_i_hardly_wide() {
    for wide in [1_100, 1_210, 1_250, 1_300, 1_400, 1_500, 1_600] {
        for (n, piece) in [(3, 1_200), (7, 1_200), (5, 1_500), (3, 2_500)] {
            for each in [5, 8, 12] {
                let outs = all(16, |seed| {
                    let mut s = scene(deck_of(n, piece, wide), both_ways(n * piece * 1000, each, 100 + seed as u64));
                    s.most = 36_000;
                    go(&s)
                });
                sum(&format!("I {n}x{piece} wide {wide} each {each}"), &outs, outs.len() * 2 * each);
                if let Some((k, o)) = outs.iter().enumerate().find(|(_, o)| o.standing > 0) {
                    println!("RDT   seed {k} {}", told(o));
                    for n in &o.notes { println!("RDT     {}", n.chars().take(1_500).collect::<String>()); }
                }
            }
        }
    }
}

/// The one walker of the reader's plus that never ends: seed 8 of 2,200, two sides, six each.
#[test]
fn n42_lone() {
    let (mid, piece, sides, each, seed) = (2_200i64, 1_200i64, 2, 6, 8u64);
    let far = (mid / 2 + 2 * piece) * 1000;
    let mut ways = Vec::new();
    let mut dice = 7u64 + seed * 7919;
    for side in 0..sides {
        for k in 0..each {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((dice >> 33) % 600) as i64 * 1000;
            let along = far + 1_500_000 + (k / 3) as i64 * 900_000 + j;
            let off = (k as i64 % 3 - 1) * 700_000;
            let turn = |x: i64, z: i64| if side == 0 { (x, z) } else { (-x, z) };
            let (a, b) = (turn(-along, off), turn(along, off));
            ways.push((if k % 2 == 0 { Size::Medium } else { Size::Standard }, Vec3::new(a.0, 0, a.1), Vec3::new(b.0, 0, b.1)));
        }
    }
    println!("LONE goals {:?}", ways.iter().map(|w| (w.2.x / 1000, w.2.z / 1000)).collect::<Vec<_>>());
    let o = go(&scene(plus(mid, piece), ways));
    println!("LONE {}", told(&o));
    for n in &o.notes { println!("LONE {}", n.chars().take(500).collect::<String>()); }
}
