//! #9119: every floor of every kind has a way up and a way down. A floor is anything a body stands on that is not the
//! open ground (a building's storey, a deck, a sheet); a link is the only way between two floors (a doorway, stairs, a
//! ramp, a ladder, a step).
//!
//! For every library kind that declares floors (`content/kinds`: its `building.floors` or its `geometry.floors`), each
//! standing alone on open ground, and for Eden and the Mars campus as exported, a small, a standard and a medium body
//! are each asked for a route from the open ground to every floor and back ([`sim::walk::town::Town::plan`], the
//! walk's own planner). Each world is read twice: by its crossings' ends, as worlds are read while
//! `links::WHOLE_BODY` is off, and with the whole-body room check asked for by name (`Town::new_reading`, #8412). The
//! sweep reads floors and links alone, never a kind's name, so a kind that declares a floor is swept the day it is
//! added.
//!
//! It prints, by world and kind, the floors, those reached and those cut off, for each size and reading. A floor cut
//! off fails it unless [`ALLOWED`] holds it with its reason and the exact number of such floors for that size and
//! reading: one more fails it, and so does one fewer, so a gap that closes in part is taken off the list.
//!
//! **A floor counts as reached when a body reaches one part of it.** Walls and things divide a floor into parts, and a
//! part no body reaches does not fail the sweep. Each floor reached in part is printed, with how many of its parts each
//! size does not reach and the largest of them.
//!
//! In CI the two-world test, which only the daily run has the facts for, adds the floors with parts a standard body does
//! not reach, by world, kind and level, to the run's summary.
//!
//! `cargo test -p sim --release --test access -- --ignored --nocapture`, with Eden's and the Mars campus's exported
//! facts (as `chiba_crossings.rs` reads them). The library's kinds alone, and the sweep's own test, need no facts.

mod common;

use common::id;
use import_eden::json::{Json, parse};
use import_eden::{F_DEF, F_LEVEL, FLOOR, Import};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use replica::tree::Handle;
use replica::world_model::plain;
use sim::ground::scene::{Scene, solids_under};
use sim::ground::{MARGIN, Piece, with_clearance};
use sim::links::last_way::{KEPT, kept_ways};
use sim::links::swept::met;
use sim::links::{Building, Kind};
use sim::routes::ALL;
use sim::walk::World;
use sim::walk::town::Town;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The sizes a floor is reached by. A large and a giant body's room is a question of its own.
const SIZES: [Size; 3] = [Size::Small, Size::Standard, Size::Medium];

/// How a floor is cut off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cut {
    /// It has no place where a body of the size stands.
    NoPlace,
    /// No crossing of its thing names it.
    NoWay,
    /// It has a crossing, and none a body of the size can take from the open ground.
    Shut,
}

/// Floors nobody of some size reaches, and why that is so today.
struct Allowed {
    /// "the library", "Eden" or "the Mars campus".
    world: &'static str,
    /// The kind of the thing that holds the floor: its definition without its version.
    kind: &'static str,
    /// The floors' levels in it.
    levels: &'static [i64],
    cut: Cut,
    /// How many such floors each of its sizes and readings counts, no more and no fewer.
    count: usize,
    sizes: &'static [Size],
    /// The readings it is cut off in: by the crossings' ends, with the room check.
    readings: &'static [Reading],
    why: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reading {
    Ends,
    Room,
}

const READINGS: [Reading; 2] = [Reading::Ends, Reading::Room];

/// A flat roof, which nobody is meant to reach.
const ROOF: &str = "a flat roof: it holds no room, and no flight leads to it";
const LANDING: &str = "a flight's landing 500 mm deep, less than a body and its clearance: its top lands on the floor it meets";

/// The floors cut off today. Take an entry off when its floors are reached; never add one without its reason.
#[rustfmt::skip]
const ALLOWED: &[Allowed] = &[
    allowed("the library", "mars-stair_flight", &[1], Cut::NoPlace, 1, &SIZES, &READINGS, LANDING),
    allowed("Eden", "core-cottage", &[1, 2, 3], Cut::NoWay, 29, &SIZES, &READINGS, ROOF),
    allowed("Eden", "core-hall", &[1, 2, 3], Cut::NoWay, 19, &SIZES, &READINGS, ROOF),
    allowed("Eden", "core-shop", &[1, 2], Cut::NoWay, 3, &SIZES, &READINGS, ROOF),
    allowed("Eden", "core-townhouse", &[3, 4], Cut::NoWay, 6, &SIZES, &READINGS, ROOF),
    allowed("Eden", "core-stair-flight", &[1], Cut::NoPlace, 5, &SIZES, &READINGS, LANDING),
    allowed("Eden", "core-mars-tool-library-stair", &[1], Cut::NoPlace, 2, &SIZES, &READINGS, LANDING),
    allowed("the Mars campus", "core-mars-tool-library-stair", &[1], Cut::NoPlace, 1, &SIZES, &READINGS, LANDING),
    allowed("the Mars campus", "core-mars-tool-camp", &[2], Cut::NoWay, 1, &[Size::Medium], &READINGS, "the tool library's loft and terrace: the open ground between the foot of its flight and the workshop deck's entrance tread is room for a standard body, 680 mm, and not for a medium one, 786 mm (#9188)"),
    allowed("the Mars campus", "mars-fidelity-chiba", &[1, 2, 3, 4, 5, 6, 7, 8], Cut::Shut, 8, &[Size::Medium], &READINGS, "flights 680 mm wide: a medium body needs 786 mm (#9188)"),
];

#[allow(clippy::too_many_arguments)]
const fn allowed(
    world: &'static str,
    kind: &'static str,
    levels: &'static [i64],
    cut: Cut,
    count: usize,
    sizes: &'static [Size],
    readings: &'static [Reading],
    why: &'static str,
) -> Allowed {
    Allowed {
        world,
        kind,
        levels,
        cut,
        count,
        sizes,
        readings,
        why,
    }
}

/// One floor, asked for by one size in one reading.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Asked {
    kind: String,
    level: i64,
    /// Which thing it is on and which of its floors: where the thing stands (mm) and the floor's place among them.
    at: String,
    size: Size,
    reading: Reading,
    /// None when a body goes there from the open ground and back; else how it is cut off and why.
    cut_off: Option<(Cut, String)>,
    /// The parts of the floor walls and things divide it into, and those of them a body reaches.
    parts: [usize; 2],
    /// The largest part a body does not reach: the ground its middle may stand on, in tenths of a square metre.
    largest: i64,
}

/// The ground of a piece, in tenths of a square metre.
fn area(p: &Piece) -> i64 {
    let twice = |t: &[u32; 3]| {
        let v = t.map(|k| p.vertices[k as usize].map(i64::from));
        ((v[1][0] - v[0][0]) * (v[2][2] - v[0][2]) - (v[1][2] - v[0][2]) * (v[2][0] - v[0][0]))
            .abs()
    };
    p.triangles.iter().map(twice).sum::<i64>() / 200_000
}

/// The middle of a piece's largest triangle: a place a body of its size stands, µm.
fn middle(p: &Piece) -> Option<(i64, Vec3)> {
    p.triangles
        .iter()
        .map(|t| {
            let v = t.map(|k| p.vertices[k as usize].map(i64::from));
            let twice = (v[1][0] - v[0][0]) * (v[2][2] - v[0][2])
                - (v[1][2] - v[0][2]) * (v[2][0] - v[0][0]);
            let m = |c: usize| (v[0][c] + v[1][c] + v[2][c]) * 1_000 / 3;
            (twice.abs(), Vec3::new(m(0), m(1), m(2)))
        })
        .max_by_key(|t| t.0)
}

/// Where the walks start and end: on the widest stretch of the open ground's largest part, where every size stands.
fn outside(t: &Town) -> Vec3 {
    let parts = t.map.parts(ALL);
    let of_ground: Vec<u32> = (0..parts.len() as u32)
        .filter(|&q| t.map.patch_of(q).node == t.ground)
        .collect();
    let mut size: BTreeMap<u32, usize> = BTreeMap::new();
    for &q in &of_ground {
        *size.entry(parts[q as usize]).or_default() += 1;
    }
    let main = *size.iter().max_by_key(|(_, n)| **n).expect("open ground").0;
    let mut at: Vec<(i64, Vec3)> = of_ground
        .iter()
        .filter(|&&q| parts[q as usize] == main)
        .filter_map(|&q| middle(t.map.piece(q)))
        .collect();
    at.sort_by_key(|(twice, p)| (-twice, p.x, p.z));
    at.into_iter()
        .map(|(_, p)| p)
        .find(|p| SIZES.iter().all(|&s| stand(t, s, t.ground, *p).is_some()))
        .expect("a place every size stands outside")
}

/// A body of `size` stood at `at` on `node`, if it may stand there.
fn stand(t: &Town, size: Size, node: Id, at: Vec3) -> Option<sim::mover::Body> {
    let build = Build {
        size,
        ..Build::STANDARD
    };
    t.surfaces_for(size)?
        .get(&node)?
        .place_built(id(1), Frame { node, slot: None }, at, Quat::IDENTITY, build)
        .ok()
}

/// The floors of `t`'s tree that are walked as floors, each with its thing's kind and place and its level. Not one is
/// a level no surface makes (the ground's, which a flight's foot names), nor ground cover (a path, a sheet lying on the
/// ground), which has no crossing: it is walked as the open ground.
fn floors(t: &Town) -> Vec<(Id, Id, String, String, i64)> {
    let tree = &t.tree;
    let mut out = Vec::new();
    let mut next: Vec<Handle> = vec![tree.handle(t.ground).unwrap()];
    while let Some(h) = next.pop() {
        let thing = tree.node(h).unwrap();
        let kids = tree.children(h).unwrap_or(&[]);
        next.extend(kids.iter().copied());
        let mut nth = 0;
        for &c in kids {
            let n = tree.node(c).unwrap();
            if plain(n.kind().as_str()) != FLOOR {
                continue;
            }
            match Scene::of(tree, n.id()) {
                Err(why)
                    if why == "a floor with no surfaces" || why.starts_with("ground-cover") =>
                {
                    continue;
                }
                _ => {}
            }
            let def = match thing.fields().get(&F_DEF) {
                Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
                _ => plain(thing.kind().as_str()).to_owned(),
            };
            let kind = def.split('@').next().unwrap_or_default().to_owned();
            let level = match n.fields().get(&F_LEVEL) {
                Some(Value::Uint(l)) => *l as i64,
                _ => 0,
            };
            let p = thing.place().map_or(Vec3::ZERO, |p| p.position);
            let at = format!("({}, {}) floor {nth}", p.x / 1_000, p.z / 1_000);
            nth += 1;
            out.push((n.id(), thing.id(), kind, at, level));
        }
    }
    out
}

/// Every floor of `im` asked for by each size, in one reading of it. Prints the crossings kept as a floor's last way
/// though a body has no room on them (#9126), by size and kind of thing.
fn asked(world: &str, im: Import, reading: Reading) -> Vec<Asked> {
    let (mut t, _) = common::town_reading(im, b"souls/access/1", reading == Reading::Room);
    t.prepare_classes(SIZES).unwrap();
    for size in SIZES {
        let mut by: BTreeMap<String, usize> = BTreeMap::new();
        let kept = kept_ways(t.view_for_size(size).unwrap().buildings());
        for w in &kept {
            let n = t.tree.node(t.tree.handle(w.thing).unwrap()).unwrap();
            let def = match n.fields().get(&F_DEF) {
                Some(Value::Bytes(d)) => String::from_utf8_lossy(d).into_owned(),
                _ => plain(n.kind().as_str()).to_owned(),
            };
            *by.entry(def).or_default() += 1;
        }
        if !kept.is_empty() {
            println!(
                "{world}, {reading:?}, {size:?}: {} {KEPT}: {by:?}",
                kept.len()
            );
        }
    }
    let start = outside(&t);
    t.set_entry(start);
    let mut out = Vec::new();
    for (floor, thing, kind, at, level) in floors(&t) {
        for size in SIZES {
            let spots: Vec<(Vec3, i64)> = (t.surfaces_for(size).unwrap().get(&floor).iter())
                .flat_map(|s| s.pieces())
                .filter_map(|p| Some((middle(p)?.1, area(p))))
                .filter(|(p, _)| stand(&t, size, floor, *p).is_some())
                .collect();
            let mut why = None;
            let (mut reached, mut largest) = (0, 0);
            for &(p, wide) in &spots {
                match there_and_back(&mut t, size, start, floor, p) {
                    Ok(()) => reached += 1,
                    Err(e) => {
                        why = why.or(Some(e));
                        largest = largest.max(wide);
                    }
                }
            }
            let cut_off = if spots.is_empty() {
                Some((Cut::NoPlace, "no place on it".to_owned()))
            } else if reached > 0 {
                None
            } else {
                let ways = ways(&t, thing, floor, size, reading);
                let why = why.unwrap_or_default();
                Some(if ways.is_empty() {
                    (Cut::NoWay, format!("{why}; no way of its thing's names it"))
                } else {
                    (Cut::Shut, format!("{why}; its ways: {ways}"))
                })
            };
            out.push(Asked {
                kind: kind.clone(),
                level,
                at: at.clone(),
                size,
                reading,
                cut_off,
                parts: [spots.len(), reached],
                largest,
            });
        }
    }
    out
}

/// A route for a body of `size` from `start` on the open ground to `at` on `floor`, and one back.
fn there_and_back(
    t: &mut Town,
    size: Size,
    start: Vec3,
    floor: Id,
    at: Vec3,
) -> Result<(), String> {
    // A part of the floor shut off from the open ground has no route: told by one lookup, not a search of the world.
    if t.view_for_size(size).unwrap().sealed(floor, at) {
        return Err("no crossing leads there from the open ground".into());
    }
    t.set_class(id(1), size);
    let ground = t.ground;
    let out = stand(t, size, ground, start).ok_or("nobody stands at the start")?;
    let there = stand(t, size, floor, at).ok_or("nobody stands there")?;
    t.plan(&out, floor, at)
        .map_err(|e| format!("up: {}: {}", e.name, e.detail))?;
    t.plan(&there, ground, start)
        .map_err(|e| format!("down: {}: {}", e.name, e.detail))?;
    Ok(())
}

/// The ways that name `floor`, as a body of `size` reads them, each with its width and why it is not crossed; empty
/// when none does.
fn ways(t: &Town, thing: Id, floor: Id, size: Size, reading: Reading) -> String {
    let room = reading == Reading::Room;
    let Ok(b) = Building::read_checked(&t.tree, thing, None, size.radius_mm(), room) else {
        return "its thing cannot be read".into();
    };
    // What the routes ask of a way that is walked: the body and its clearance.
    let needs = 2 * with_clearance(size.radius_mm());
    let ways: BTreeSet<String> = (b.links.iter())
        .filter(|l| l.nodes.contains(&floor) || l.ends.iter().flatten().any(|e| e.floor == floor))
        .map(|l| {
            let wide = l.width / 1_000;
            let why = match l.blocked {
                _ if l.kind != Kind::Ladder && wide < needs => "link-too-narrow",
                why => why.unwrap_or("open"),
            };
            format!("{:?} {wide} mm {why}", l.kind)
        })
        .collect();
    ways.into_iter().collect::<Vec<_>>().join(", ")
}

/// Prints a line for each kind of `world`, and one for each floor cut off; returns the floors cut off that `allowed`
/// does not hold, and the entries of `allowed` for `world` that no floor needed.
fn judged(world: &str, rows: &[Asked], allowed: &[Allowed]) -> Vec<String> {
    let mut by: BTreeMap<&str, BTreeMap<(Reading, Size), [usize; 4]>> = BTreeMap::new();
    // How many floors each entry of the list held, by size and reading.
    let mut held: BTreeMap<(usize, Size, Reading), usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    let mut told: BTreeMap<String, BTreeMap<(Reading, Size), usize>> = BTreeMap::new();
    for r in rows {
        let n = by.entry(&r.kind).or_default();
        let n = n.entry((r.reading, r.size)).or_default();
        n[0] += 1;
        n[2] += r.parts[0];
        n[3] += r.parts[1];
        let Some((cut, why)) = &r.cut_off else {
            n[1] += 1;
            continue;
        };
        let what = format!("{} level {}, {cut:?}: {why}", r.kind, r.level);
        let n = told.entry(what.clone()).or_default();
        *n.entry((r.reading, r.size)).or_default() += 1;
        let entry = allowed.iter().position(|a| {
            a.world == world
                && a.kind == r.kind
                && a.levels.contains(&r.level)
                && a.cut == *cut
                && a.sizes.contains(&r.size)
                && a.readings.contains(&r.reading)
        });
        let of = format!(
            "{world}: {what}, {:?}, {:?}, at {}",
            r.size, r.reading, r.at
        );
        match entry {
            Some(k) => *held.entry((k, r.size, r.reading)).or_default() += 1,
            None => wrong.push(format!("cut off: {of}")),
        }
    }
    println!("\n{world}: floors reached and left again, of all; parts of them reached, of all");
    let head: Vec<String> = READINGS
        .iter()
        .flat_map(|r| SIZES.map(|s| format!("{r:?} {s:?}")))
        .collect();
    println!("  {:<28} {}", "kind", head.join(" | "));
    let mut all: BTreeMap<(Reading, Size), [usize; 4]> = BTreeMap::new();
    let line = |name: &str, of: &BTreeMap<(Reading, Size), [usize; 4]>| {
        let cells: Vec<String> = READINGS
            .iter()
            .flat_map(|&r| SIZES.map(|s| (r, s)))
            .zip(&head)
            .map(|(k, h)| {
                let [floors, reached, parts, there] = of.get(&k).copied().unwrap_or_default();
                let cell = format!("{reached}/{floors} {there}/{parts}");
                format!("{cell:<w$}", w = h.len())
            })
            .collect();
        println!("  {name:<28} {}", cells.join(" | "));
    };
    for (kind, of) in &by {
        line(kind, of);
        for (k, n) in of {
            let a = all.entry(*k).or_default();
            (0..4).for_each(|i| a[i] += n[i]);
        }
    }
    line("all", &all);
    for (what, n) in told {
        let n: Vec<String> = (n.iter())
            .map(|((r, s), n)| format!("{r:?} {s:?} {n}"))
            .collect();
        println!("  cut off ({}): {what}", n.join(", "));
    }
    for (k, a) in allowed.iter().enumerate().filter(|(_, a)| a.world == world) {
        println!(
            "  allowed: {} levels {:?}, {:?}, {} each for {:?}, {:?}: {}",
            a.kind, a.levels, a.cut, a.count, a.sizes, a.readings, a.why
        );
        for &s in a.sizes {
            for &r in a.readings {
                let n = held.get(&(k, s, r)).copied().unwrap_or_default();
                if n != a.count {
                    let next = match n {
                        0 => "all are reached now: take it off the list",
                        _ if n < a.count => "some are reached now: take them off the list",
                        _ => "more are cut off than the list holds",
                    };
                    wrong.push(format!(
                        "{world}: {} levels {:?}, {:?}, {s:?}, {r:?}: {n} cut off, the list holds {}; {next}",
                        a.kind, a.levels, a.cut, a.count
                    ));
                }
            }
        }
    }
    // The room check cuts nobody off: a crossing it refuses that is a floor's last way is kept (#9126).
    let places = |reading: Reading| -> BTreeMap<_, _> {
        (rows.iter().filter(|r| r.reading == reading))
            .map(|r| ((&r.kind, r.level, &r.at, r.size), r.parts))
            .collect()
    };
    let (ends, room) = (places(Reading::Ends), places(Reading::Room));
    for (of, parts) in &ends {
        let now = room.get(of);
        if now != Some(parts) {
            wrong.push(format!(
                "{world}: {of:?}: parts and those reached {parts:?} by the crossings' ends, {now:?} with the room check"
            ));
        }
    }
    wrong
}

/// One floor as each size asked for it in each reading.
type BySize<'a> = BTreeMap<(Reading, Size), &'a Asked>;

/// Prints each floor of `world` some size reaches a part of and not all (one cut off is [`judged`]'s): how many of its parts, for each reading and size,
/// and the largest of them. Returns, for the run's summary, those a standard body does not reach as the world runs
/// today, by kind and level.
fn unreached(world: &str, rows: &[Asked]) -> Vec<String> {
    let mut by: BTreeMap<(&str, i64, &str), BySize<'_>> = BTreeMap::new();
    for r in (rows.iter()).filter(|r| r.cut_off.is_none() && r.parts[1] < r.parts[0]) {
        let of = by.entry((&r.kind, r.level, &r.at)).or_default();
        of.insert((r.reading, r.size), r);
    }
    println!(
        "\n{world}: floors with a part not reached (parts not reached/parts, the largest such part's ground)"
    );
    let mut sums: BTreeMap<(&str, i64), [i64; 3]> = BTreeMap::new();
    for ((kind, level, at), of) in &by {
        let each: Vec<String> = (of.iter())
            .map(|((r, s), a)| {
                let [all, reached] = a.parts;
                let m2 = (a.largest / 10, a.largest % 10);
                format!("{r:?} {s:?} {}/{all} {}.{} m2", all - reached, m2.0, m2.1)
            })
            .collect();
        println!("  {kind} level {level} at {at}: {}", each.join(", "));
        if let Some(a) = of.get(&(Reading::Ends, Size::Standard)) {
            let n = sums.entry((kind, *level)).or_default();
            n[0] += 1;
            n[1] += (a.parts[0] - a.parts[1]) as i64;
            n[2] = n[2].max(a.largest);
        }
    }
    (sums.into_iter())
        .map(|((kind, level), [floors, parts, m])| {
            format!(
                "| {world} | {kind} | {level} | {floors} | {parts} | {}.{} |",
                m / 10,
                m % 10
            )
        })
        .collect()
}

/// Adds `rows`, the lines of [`unreached`], to the run's summary where CI has one.
fn summary(rows: &[String]) {
    let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY") else {
        return;
    };
    let mut out = String::from(
        "### Floors a standard body reaches in part (#9119; they do not fail the sweep)\n\n\
         | World | Kind | Level | Floors | Parts not reached | Largest, m2 |\n|---|---|---|---|---|---|\n",
    );
    for r in rows {
        out += r;
        out.push('\n');
    }
    let file = std::fs::OpenOptions::new().append(true).open(path);
    std::io::Write::write_all(&mut file.expect("the run's summary"), out.as_bytes()).unwrap();
}

/// `world`, read both ways side by side: what is wrong with it, and its parts not reached ([`unreached`]).
fn swept(
    world: &str,
    load: &(dyn Fn() -> Import + Sync),
    allowed: &[Allowed],
) -> (Vec<String>, Vec<String>) {
    let rows: Vec<Asked> = std::thread::scope(|s| {
        let jobs = READINGS.map(|r| s.spawn(move || asked(world, load(), r)));
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    (judged(world, &rows, allowed), unreached(world, &rows))
}

fn ints(v: &[i64]) -> Json {
    Json::Arr(v.iter().map(|&n| Json::Int(n)).collect())
}

fn text(t: &str) -> Json {
    Json::Str(t.to_owned())
}

fn obj(kv: Vec<(&str, Json)>) -> Json {
    Json::Obj(kv.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// The definition's name of the thing [`alone`] makes of the entry `e`.
fn def_of(e: &Json) -> String {
    let kind = e.get("kind").and_then(Json::str).expect("a kind");
    plain(kind).replace(':', "-")
}

/// A thing of the kind the entry `e` describes, alone on 80 m of open ground: with its `building` section's rows and
/// doors as a building placed live gets them, and what its `geometry` declares as the importer gives it.
fn alone(e: &Json) -> Import {
    let kind = e.get("kind").and_then(Json::str).expect("a kind");
    let def = format!("{}@1", def_of(e));
    let thing = |id: &str, def: &str, parent: Json, pose: Json, more: Vec<(String, Json)>| {
        let Json::Obj(mut o) = obj(vec![
            ("id", text(id)),
            ("def", text(def)),
            ("ref", text(def)),
            ("parent", parent),
            ("pose", pose),
            ("scale_ppm", Json::Int(1_000_000)),
            ("name", text(id)),
        ]) else {
            unreachable!()
        };
        o.extend(more);
        Json::Obj(o)
    };
    let half = 40_000;
    let square = Json::Arr(vec![
        ints(&[-half, -half]),
        ints(&[half, -half]),
        ints(&[half, half]),
        ints(&[-half, half]),
    ]);
    let of = |v: &Json, keys: &[&str]| -> Vec<(String, Json)> {
        (keys.iter())
            .filter_map(|k| Some(((*k).to_owned(), v.get(k)?.clone())))
            .collect()
    };
    let building = e.get("building").cloned().unwrap_or(Json::Obj(Vec::new()));
    let rows = of(
        &building,
        &["solids", "floors", "rooms", "openings", "stairs"],
    );
    let mut things = vec![
        thing(
            "square",
            "access-square@1",
            Json::Null,
            ints(&[0; 4]),
            vec![("shape".into(), obj(vec![("area", square.clone())]))],
        ),
        thing("it", &def, Json::Null, ints(&[0; 4]), rows),
    ];
    let mut pairs = Vec::new();
    for (k, d) in (building.get("doors").map(Json::arr).unwrap_or(&[]).iter()).enumerate() {
        let name = format!("door-{k}");
        let mut more = of(d, &["solids"]);
        let open = d.get("open").cloned().unwrap_or(Json::Bool(true));
        more.push(("door".into(), obj(vec![("open", open.clone())])));
        let pose = d.get("pose").expect("a door's pose").clone();
        things.push(thing(&name, "access-door@1", text("it"), pose, more));
        pairs.push(obj(vec![
            ("door", text(&name)),
            ("thing", text("it")),
            ("opening", d.get("opening").expect("its opening").clone()),
            ("open", open),
        ]));
    }
    let row = |r: &str, n: &str, form: &str| {
        obj(vec![
            ("ref", text(r)),
            ("hash", text(&"ab".repeat(32))),
            ("name", text(n)),
            ("form", text(form)),
        ])
    };
    let facts = obj(vec![
        ("format", text("souls/import-eden/1")),
        ("world", text("access")),
        (
            "kinds",
            Json::Arr(vec![
                row("access-square@1", "test:square", "area"),
                row("access-door@1", "eden:door", "point"),
                row(&def, kind, "point"),
            ]),
        ),
        ("things", Json::Arr(things)),
        ("doors", Json::Arr(pairs)),
        (
            "places",
            Json::Arr(vec![obj(vec![
                ("id", text("square.area")),
                ("of", text("area")),
                ("kind", text("square")),
                ("name", text("the square")),
                ("polygon", square),
            ])]),
        ),
        ("bake", Json::Obj(Vec::new())),
        ("byRef", Json::Obj(Vec::new())),
    ]);
    let (mut out, mut entry) = (String::new(), String::new());
    testworld::write(&facts, &mut out);
    testworld::write(e, &mut entry);
    import_eden::load_with(&out, &[("it".into(), entry)])
        .unwrap_or_else(|why| panic!("{kind} loads: {why}"))
}

/// The library's entries that declare floors, by file.
fn with_floors() -> Vec<(String, Json)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut out = Vec::new();
    let mut next = vec![root.clone()];
    while let Some(d) = next.pop() {
        for f in std::fs::read_dir(d).unwrap() {
            let f = f.unwrap().path();
            if f.is_dir() {
                next.push(f);
                continue;
            }
            if f.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Ok(e) = parse(&std::fs::read_to_string(&f).unwrap()) else {
                panic!("{} is not JSON", f.display())
            };
            let declares = ["building", "geometry"].iter().any(|k| {
                let rows = e.get(k).and_then(|g| g.get("floors"));
                rows.is_some_and(|r| !r.arr().is_empty())
            });
            if declares && e.get("kind").is_some() {
                out.push((f.strip_prefix(&root).unwrap().display().to_string(), e));
            }
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// What is wrong with the library's kinds, each alone on open ground, and its parts not reached ([`unreached`]). Each
/// kind's floors swept are on the levels its entry declares: a storey that comes out empty fails.
fn library() -> (Vec<String>, Vec<String>) {
    let kinds = with_floors();
    assert!(
        kinds.len() >= 17,
        "the kinds that declare floors: {}",
        kinds.len()
    );
    let rows: Vec<Asked> = (kinds.iter())
        .flat_map(|(_, e)| READINGS.map(|r| asked("the library", alone(e), r)))
        .flatten()
        .collect();
    let mut wrong = judged("the library", &rows, ALLOWED);
    for (file, e) in &kinds {
        let def = def_of(e);
        let swept: BTreeSet<i64> = (rows.iter().filter(|r| r.kind == def))
            .map(|r| r.level)
            .collect();
        let declared = levels(e);
        if swept.is_empty() && GROUND_COVER.contains(&file.as_str()) {
            println!("{file}: alone on the ground it is ground cover, walked as the open ground");
        } else if swept != declared {
            wrong.push(format!(
                "{file} declares floors on levels {declared:?}, and {swept:?} were swept"
            ));
        }
    }
    (wrong, unreached("the library", &rows))
}

/// The kinds whose floor is ground cover where one stands alone: walked as the open ground, with no crossing.
const GROUND_COVER: [&str; 1] = ["construction/plywood_sheet.json"];

/// The levels the entry `e` declares floors on: its building's, and one for each floor of its geometry, from 1 up.
fn levels(e: &Json) -> BTreeSet<i64> {
    let rows = |k: &str| -> Vec<Json> {
        let of = e.get(k).and_then(|g| g.get("floors"));
        of.map_or(Vec::new(), |r| r.arr().to_vec())
    };
    let own = rows("building").into_iter().map(|f| {
        let level = f.get("level").and_then(Json::int);
        level.expect("a building's floor has a level")
    });
    own.chain(1..=rows("geometry").len() as i64).collect()
}

fn exported(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local/import-eden")
        .join(file);
    std::fs::read_to_string(path).expect("export the world's facts first")
}

#[test]
fn every_floor_of_every_library_kind_is_reached_and_left() {
    let (wrong, _) = library();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "needs Eden's and the Mars campus's exported facts files"]
fn every_floor_of_every_kind_and_world_is_reached_and_left() {
    let (mut wrong, mut parts) = library();
    for (world, file) in [
        ("Eden", "eden-2026.facts.json"),
        ("the Mars campus", "mars-two.facts.json"),
    ] {
        let facts = exported(file);
        let load = || import_eden::load(&facts).expect("the world loads");
        let (more, rows) = swept(world, &load, ALLOWED);
        wrong.extend(more);
        parts.extend(rows);
    }
    summary(&parts);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A loft 3 m up, 3 m square, with a ladder up its front, and what else stands there (`solids` rows).
fn loft(solids: &str) -> Json {
    parse(&format!(
        r#"{{"format": "souls-entry/1", "kind": "test:loft", "owner": "thing",
            "geometry": {{"bounds_mm": [3000, 3000, 3000],
                          "floors": [{{"top_mm": 3000, "size_mm": [3000, 3000]}}],
                          "ladders": [{{"face": "front", "bottom_mm": 0, "top_mm": 3000}}]}},
            "building": {{"solids": [{solids}]}}}}"#
    ))
    .unwrap()
}

/// The sweep finds a floor made unreachable on purpose: a loft whose ladder's foot stands in a wall is cut off for
/// every size in both readings, and fails unless the list holds it with its reason; without the wall every size goes
/// up and down, and the same list entry fails as one no floor needs.
#[test]
fn a_loft_whose_ladder_stands_in_a_wall_is_found() {
    let sweep =
        |solids: &str, allowed: &[Allowed]| swept("a yard", &|| alone(&loft(solids)), allowed).0;
    // 5 m wide and 5 m deep, over the ladder's foot 600 mm out from the loft's front. A foot in less than about a metre
    // of wall is carried out to the ground beyond it, as a flight's foot is out of its own box.
    let wall = "[0, 4000, 2500, 2500, 0, 0, 2800, 1, 0]";
    let allowed = [Allowed {
        world: "a yard",
        kind: "test-loft",
        levels: &[1],
        cut: Cut::Shut,
        count: 1,
        sizes: &SIZES,
        readings: &READINGS,
        why: "its ladder's foot stands in a wall",
    }];
    assert_eq!(sweep("", &[]), Vec::<String>::new(), "the loft is reached");
    let cut = sweep(wall, &[]);
    assert_eq!(cut.len(), 6, "every size, both readings: {cut:#?}");
    assert!(cut.iter().all(|c| c.starts_with("cut off: ")), "{cut:#?}");
    assert_eq!(sweep(wall, &allowed), Vec::<String>::new(), "allowed");
    let stale = sweep("", &allowed);
    assert_eq!(stale.len(), 6, "{stale:#?}");
    assert!(
        stale.iter().all(|c| c.contains("take it off")),
        "{stale:#?}"
    );
}

/// Whether `p` (µm) lies on `q`, by its triangles.
fn holds(q: &Piece, p: Vec3) -> bool {
    let at = [p.x / 1_000, p.z / 1_000];
    q.triangles.iter().any(|t| {
        let v = t.map(|k| q.vertices[k as usize].map(i64::from));
        let side = |a: [i64; 3], b: [i64; 3]| {
            (b[0] - a[0]) * (at[1] - a[2]) - (b[2] - a[2]) * (at[0] - a[0])
        };
        let s = [side(v[0], v[1]), side(v[1], v[2]), side(v[2], v[0])];
        s.iter().all(|&c| c >= 0) || s.iter().all(|&c| c <= 0)
    })
}

/// Eden as its worlds read it, and the parts of its floors a body of each size stands on and walks to.
fn eden() -> Town {
    let im = import_eden::load(&exported("eden-2026.facts.json")).expect("Eden loads");
    let (mut t, _) = common::town_reading(im, b"souls/access/3", false);
    t.prepare_classes(SIZES).unwrap();
    let start = outside(&t);
    t.set_entry(start);
    t
}

/// #11952: of the parts of Eden's floors a standard body walks to from the open ground, those a medium one walks to. Before,
/// 697 of 991; the four left are in cottages, where the ground before their doorway is too shallow for it.
#[test]
#[ignore = "needs Eden's exported facts file"]
fn i11952_a_medium_body_gets_into_the_rooms_of_eden() {
    let mut t = eden();
    let (std, med) = (Size::Standard, Size::Medium);
    let pieces = |t: &Town, s: Size, f: Id| -> Vec<Piece> {
        let on = t.surfaces_for(s).unwrap().get(&f);
        on.iter().flat_map(|s| s.pieces()).cloned().collect()
    };
    let (mut rooms, mut shut) = (0, Vec::new());
    for (floor, _, kind, at, level) in floors(&t) {
        let theirs: Vec<Vec3> = pieces(&t, med, floor)
            .iter()
            .filter_map(|p| Some(middle(p)?.1))
            .filter(|p| stand(&t, med, floor, *p).is_some())
            .collect();
        for part in pieces(&t, std, floor) {
            let Some((_, p)) = middle(&part) else {
                continue;
            };
            if stand(&t, std, floor, p).is_none() || t.view_for_size(std).unwrap().sealed(floor, p)
            {
                continue;
            }
            rooms += 1;
            let v = t.view_for_size(med).unwrap();
            if !(theirs.iter()).any(|q| holds(&part, *q) && !v.sealed(floor, *q)) {
                shut.push(format!("{kind} {at}, level {level}"));
            }
        }
    }
    println!(
        "i11952 | a standard body walks to {rooms} parts of Eden's floors, a medium one to {}; shut to it: {shut:?}",
        rooms - shut.len()
    );
    assert!(rooms >= 991, "a standard body walked to 991: {rooms} now");
    assert!(shut.len() <= 4, "a medium body had no way to 4: {shut:#?}");
}

/// #11952: a medium body walks Eden's narrow ways, there and back: for each kind of building, way and width, the first few
/// ways of it that a standard body has. It ends where it was sent, and keeps [`MARGIN`] clear of walls on the floors except
/// where the way leaves it less.
#[test]
#[ignore = "needs Eden's exported facts file"]
fn i11952_a_medium_body_walks_the_narrow_ways_of_eden() {
    let each: usize = std::env::var("WAYS").map_or(2, |n| n.parse().unwrap());
    let mut t = eden();
    let size = match std::env::var("AS").as_deref() {
        Ok("standard") => Size::Standard,
        _ => Size::Medium,
    };
    let kinds: BTreeMap<Id, String> = (floors(&t).into_iter())
        .map(|(_, thing, kind, ..)| (thing, kind))
        .collect();
    let ground = t.ground;
    let mut ways = Vec::new();
    let mut nth: BTreeMap<(String, String, i64), usize> = BTreeMap::new();
    for b in t.view_for_size(size).unwrap().buildings() {
        for l in &b.links {
            let (Some(kind), [Some(a), Some(z)]) = (kinds.get(&b.thing), l.ends) else {
                continue;
            };
            if l.blocked.is_some() || l.kind == Kind::Ladder || l.width > 1_250_000 {
                continue;
            }
            let k = (kind.clone(), format!("{:?}", l.kind), l.width / 1_000);
            let n = nth.entry(k.clone()).or_default();
            *n += 1;
            if *n <= each {
                ways.push((k, b.thing, [a, z]));
            }
        }
    }
    let (mut wrong, mut walks, mut on_floors, mut brushed) = (Vec::new(), 0, 0, 0);
    for ((kind, way, wide), thing, ends) in ways {
        // From the middle of the room on one side to that on the other; on the open ground, at the way's own end.
        let spot = |t: &Town, k: usize| {
            let (f, at) = (ends[k].floor, ends[k].middle());
            let own = || {
                let on = t.surfaces_for(size)?.get(&f)?;
                let near = on.pieces().iter().find(|p| holds(p, at))?;
                let p = middle(near)?.1;
                stand(t, size, f, p).map(|_| p)
            };
            (f, own().filter(|_| f != ground).unwrap_or(at))
        };
        let (a, z) = (spot(&t, 0), spot(&t, 1));
        // A way nobody stands at the ends of (a lighthouse's door over its rocks) says nothing about a body's size.
        if [a, z]
            .iter()
            .any(|(f, p)| stand(&t, Size::Standard, *f, *p).is_none())
        {
            println!("i11952 | left out, nobody stands at its ends: {kind}, {way} {wide} mm");
            continue;
        }
        let house = t.tree.handle(thing).unwrap();
        let solids = solids_under(&t.tree, house, house).expect("its solids");
        for (what, from, to) in [("there", a, z), ("back", z, a)] {
            let what = format!("{kind}, {way} {wide} mm, {what}, from {:?}", from.1);
            let mut goes = |size: Size| {
                t.set_class(id(1), size);
                let body = stand(&t, size, from.0, from.1);
                let body = body.ok_or("it does not stand at its start".to_owned())?;
                common::walked(&mut t, body, size, to.0, to.1)
            };
            let (ticks, line) = match goes(size) {
                Ok(w) => w,
                Err(why) => {
                    match goes(Size::Standard) {
                        Err(too) => println!(
                            "i11952 | left out, no standard body goes either: {what}: {why}; {too}"
                        ),
                        Ok(_) => wrong.push(format!("{what}: {why}")),
                    }
                    continue;
                }
            };
            // How near it came to what stands in the house, on its floors: a stair's own treads are not walls.
            let floor: Vec<Vec3> = (line.iter())
                .filter(|(f, p)| {
                    *f != ground && [from, to].iter().any(|e| e.0 == *f && e.1.y == p.y)
                })
                .map(|(_, p)| *p)
                .collect();
            let clear = |p: Vec3, keep: i64| {
                met(&[p], &solids, (size.radius_mm() + keep) * 1_000).is_empty()
            };
            let keeps = MARGIN - 5;
            let least = (0..=MARGIN)
                .rev()
                .find(|&k| floor.iter().all(|p| clear(*p, k)));
            let close: Vec<Vec3> = (floor.iter().copied())
                .filter(|p| !clear(*p, keeps))
                .collect();
            // Within a hand's breadth of there it could have kept its distance: the way is not what brings it so near.
            let beside = |p: &&Vec3| {
                (0..64).any(|k| {
                    let (d, turn) = (25_000.0 * f64::from(k / 16 + 1), f64::from(k % 16) / 8.0);
                    let (dz, dx) = (turn * std::f64::consts::PI).sin_cos();
                    clear(
                        Vec3::new(p.x + (dx * d) as i64, p.y, p.z + (dz * d) as i64),
                        keeps,
                    )
                })
            };
            let with_room = close.iter().filter(beside).count();
            (walks, on_floors, brushed) = (walks + 1, on_floors + floor.len(), brushed + with_room);
            println!(
                "i11952 | {} {what} | {ticks} ticks | least clear {} mm | nearer than {keeps} mm for {} of {} ticks on the floors, with room beside for {}",
                size.name(),
                least.map_or("none".into(), |k| k.to_string()),
                close.len(),
                floor.len(),
                with_room,
            );
            if least.is_none() {
                wrong.push(format!("{what}: it went into something"));
            }
        }
    }
    println!(
        "i11952 | {} | {walks} walks | {brushed} of {on_floors} ticks on the floors near a wall with room beside",
        size.name()
    );
    assert!(wrong.is_empty(), "{wrong:#?}");
}
