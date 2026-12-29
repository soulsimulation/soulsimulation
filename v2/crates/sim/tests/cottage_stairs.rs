//! #8883: a body of each size is asked to go up each flight of every Eden cottage and come down again, in a town read
//! by its crossings' ends and in one read with the whole-body room check (#8412). For each flight it prints where the
//! body stops and why: the refusal, and for a refused flight each end's distance, along the flight, to the first point a
//! body of that size may stand on, with the solids that cut its ground there (mm, the cottage's frame).
//!
//! Small, standard and medium have a way up and down every flight; a large body, 1,000 mm across, is
//! told each 950 mm flight is too narrow. On `core/cottage@4` no medium body had a way up (#8883).
//! `cargo test -p sim --release --test cottage_stairs -- --ignored --nocapture`, with Eden's exported facts file;
//! `PLAN_AT=<x>,<z>` (a cottage's place, mm) prints where the size stands round that cottage's stair head.

mod common;

use common::{arrived, humanoid, id, walk};
use import_eden::{F_DEF, F_LEVEL, F_SOLIDS, FLOOR};
use replica::effects::read_id;
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use replica::tree::Handle;
use replica::world_model::plain;
use sim::ground::scene::solids_under;
use sim::ground::sizes::needs_mm;
use sim::ground::{BODY_HIGH, BODY_LOW, with_clearance};
use sim::host::Runner;
use sim::links::swept::in_the_way;
use sim::links::{Building, F_STAIRS, Kind};
use sim::routes::Map;
use sim::unstick::Ladder;
use sim::walk::town::Town;
use std::collections::BTreeMap;

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs
/// The sizes asked, and whether each must have a way up and down every flight at least as wide as it is.
const SIZES: [Size; 4] = [Size::Small, Size::Standard, Size::Medium, Size::Large];
/// How far along the flight an end may be carried to the ground of its floor (`links::APRON_MAX`), mm.
const APRON_MAX: i64 = 1_000;

fn frame(node: Id) -> Frame {
    Frame { node, slot: None }
}

fn int(v: &Value) -> i64 {
    match v {
        Value::Uint(u) => *u as i64,
        Value::Nint(n) => -1 - *n as i64,
        _ => panic!("an integer"),
    }
}

fn arr(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        _ => &[],
    }
}

/// One flight: its cottage (where it stands, mm), its two floors and their levels, its width and its line (mm, the
/// cottage's frame).
#[derive(Clone)]
struct Flight {
    link: Id,
    cottage: Id,
    at: [i64; 2],
    floors: [Id; 2],
    levels: [u64; 2],
    width: i64,
    ys: [i64; 2],
    line: Vec<[i64; 2]>,
}

fn flights(t: &Town) -> Vec<Flight> {
    let tree = &t.tree;
    let mut out = Vec::new();
    let mut stack: Vec<Handle> = vec![tree.root()];
    while let Some(h) = stack.pop() {
        let n = tree.node(h).unwrap();
        stack.extend(tree.children(h).unwrap().iter().copied());
        if !matches!(n.fields().get(&F_DEF), Some(Value::Bytes(d)) if d.starts_with(b"core-cottage@"))
        {
            continue;
        }
        let p = n.place().unwrap().position;
        let mut level: BTreeMap<Id, u64> = BTreeMap::new();
        let mut rows = Vec::new();
        for &c in tree.children(h).unwrap() {
            let f = tree.node(c).unwrap();
            if plain(f.kind().as_str()) != FLOOR {
                continue;
            }
            if let Some(Value::Uint(l)) = f.fields().get(&F_LEVEL) {
                level.insert(f.id(), *l);
            }
            for r in f.fields().get(&F_STAIRS).map(arr).unwrap_or(&[]) {
                rows.push(arr(r).to_vec());
            }
        }
        for r in rows {
            let link = read_id(&r[0]).unwrap();
            let (_, nodes, ..) = tree.link(link).unwrap();
            out.push(Flight {
                link,
                cottage: n.id(),
                at: [p.x / 1000, p.z / 1000],
                floors: nodes,
                levels: nodes.map(|f| level[&f]),
                width: int(&r[3]),
                ys: [int(&r[4]), int(&r[5])],
                line: arr(&r[6])
                    .iter()
                    .map(|q| [int(&arr(q)[0]), int(&arr(q)[1])])
                    .collect(),
            });
        }
    }
    out.sort_by_key(|f| (f.at, f.levels));
    out
}

/// Whether a body of `size` may stand at `p` (mm) on the floor `f`.
fn stands(t: &Town, size: Size, f: Id, p: [i64; 2]) -> bool {
    t.surfaces_for(size).unwrap()[&f]
        .place(
            id(1),
            frame(f),
            Vec3::new(p[0] * 1000, 0, p[1] * 1000),
            Quat::IDENTITY,
        )
        .is_ok()
}

/// A place a body of `size` stands on `f`: the one nearest the floor's middle, on a 50 mm lattice.
fn middle(t: &Town, size: Size, f: Id) -> Option<[i64; 2]> {
    (-160..=160i64)
        .flat_map(|i| (-160..=160i64).map(move |j| [i * 50, j * 50]))
        .filter(|p| p[0].abs() + p[1].abs() <= 8_000)
        .filter(|&p| stands(t, size, f, p))
        .min_by_key(|p| p[0] * p[0] + p[1] * p[1])
}

/// The distance from `p` to the quad `ring` (mm; 0 inside).
fn to_ring(p: [i64; 2], ring: &[[i64; 2]; 4]) -> i64 {
    let d = |a: [i64; 2], b: [i64; 2]| -> f64 {
        let (ax, az, bx, bz) = (a[0] as f64, a[1] as f64, b[0] as f64, b[1] as f64);
        let (px, pz) = (p[0] as f64, p[1] as f64);
        let (ux, uz) = (bx - ax, bz - az);
        let l = (ux * ux + uz * uz).max(1.0);
        let s = (((px - ax) * ux + (pz - az) * uz) / l).clamp(0.0, 1.0);
        ((px - ax - s * ux).powi(2) + (pz - az - s * uz).powi(2)).sqrt()
    };
    let cross =
        |a: [i64; 2], b: [i64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let signs: Vec<i64> = (0..4)
        .map(|k| cross(ring[k], ring[(k + 1) % 4]).signum())
        .collect();
    if signs.iter().all(|&s| s >= 0) || signs.iter().all(|&s| s <= 0) {
        return 0;
    }
    (0..4)
        .map(|k| d(ring[k], ring[(k + 1) % 4]))
        .fold(f64::MAX, f64::min) as i64
}

/// Where an end of a flight stops a body of `size`: the first point along the flight (`back` from `from`) it may stand
/// on, and the solids within its reach of the end, by what they are.
fn end_of(t: &Town, size: Size, fl: &Flight, top: bool) -> String {
    let k = fl.line.len();
    let (f, p, q, y) = if top {
        (fl.floors[1], fl.line[k - 1], fl.line[k - 2], fl.ys[1])
    } else {
        (fl.floors[0], fl.line[0], fl.line[1], fl.ys[0])
    };
    let (dx, dz) = ((p[0] - q[0]) as f64, (p[1] - q[1]) as f64);
    let l = (dx * dx + dz * dz).sqrt().max(1.0);
    let along = |d: i64| {
        [
            p[0] + (dx * d as f64 / l).round() as i64,
            p[1] + (dz * d as f64 / l).round() as i64,
        ]
    };
    let first = (0..=300)
        .map(|k| k * 10)
        .find(|&d| stands(t, size, f, along(d)));
    // The solids of the cottage in its frame, those that meet a body standing at this end's height.
    let tree = &t.tree;
    let h = tree.handle(fl.cottage).unwrap();
    let own = own_solids(t, fl.cottage);
    let reach = with_clearance(size.radius_mm());
    let mut near: Vec<(i64, String)> = Vec::new();
    for s in solids_under(tree, h, h).unwrap() {
        let (y0, y1) = (s.y0 / 1000, s.y1 / 1000);
        if y1 <= y + BODY_LOW || y0 >= y + BODY_HIGH {
            continue;
        }
        let ring = s.ring.map(|c| [c[0] / 1000, c[1] / 1000]);
        let dist = to_ring(p, &ring);
        if dist > reach + 100 {
            continue;
        }
        let tag = tag_of(&own, &ring);
        near.push((dist, format!("{tag} {dist} mm (ring {ring:?})")));
    }
    near.sort();
    format!(
        "{} end ({}, {}) on level {}: {}; within {reach} mm: [{}]",
        if top { "top" } else { "foot" },
        p[0],
        p[1],
        fl.levels[usize::from(top)],
        match first {
            Some(d) if d <= APRON_MAX => format!("ground {d} mm on"),
            Some(d) => format!("ground {d} mm on, past the {APRON_MAX} mm an end is carried"),
            None => "no ground within 3000 mm on".to_string(),
        },
        near.into_iter().map(|n| n.1).collect::<Vec<_>>().join("; ")
    )
}

/// The flight's own link, its building read alone for a body of `size`: crossable, or why not, and for a crossing
/// with no room what is in the way.
fn own_link(t: &Town, size: Size, room: bool, fl: &Flight, from: [Vec3; 2]) -> String {
    let radius = size.radius_mm();
    let b = Building::read_checked(&t.tree, fl.cottage, None, radius, room).unwrap();
    let l = b.link(fl.link).expect("the flight's link");
    let ends = l.ends.map(|e| e.is_some());
    // The same link on the routes' map of this size: its portals at each end, and how far each end's middle lies off
    // the nearest piece of its floor (mm).
    let map = Map::build_for(&t.tree, t.ground, size, &|_| 0).unwrap();
    let info = map.links().into_iter().find(|i| i.id == fl.link);
    let (pieces, ..) = map.counts();
    let off: Vec<String> = (l.ends.iter().flatten())
        .map(|e| {
            let m = e.middle();
            let d = (0..pieces as u32)
                .filter(|&q| map.patch_of(q).node == e.floor)
                .map(|q| map.off_piece(q, [m.x / 1000, m.z / 1000]))
                .min();
            format!(
                "end ({}, {}, {}) half {} mm: {d:?} mm off its floor's pieces",
                m.x / 1000,
                m.y / 1000,
                m.z / 1000,
                (e.b.x - e.a.x).abs().max((e.b.z - e.a.z).abs()) / 2000
            )
        })
        .collect();
    // Which part of the map (pieces joined by walking and crossing) holds each end of the flight, where the body set out
    // and where it was sent, and how many pieces of the end's floor its part holds.
    let parts = map.parts(sim::routes::ALL);
    let part = |q: Option<u32>| q.map(|q| parts[q as usize]);
    let start = map.spot(fl.floors[0], from[0]).map(|s| s.piece);
    let goal = map.spot(fl.floors[1], from[1]).map(|s| s.piece);
    let ends_at = info.as_ref().map_or([None, None], |i| i.pieces);
    let floor_pieces = |k: usize| {
        let p = part(ends_at[k]);
        (0..pieces as u32)
            .filter(|&q| map.patch_of(q).node == fl.floors[k] && Some(parts[q as usize]) == p)
            .count()
    };
    let on_map = format!(
        "on the map: {:?}; {}\n      parts: start {:?}, foot {:?} ({} pieces of its floor), top {:?} ({} pieces of its floor), goal {:?}",
        info.map(|i| (i.blocked, i.ends, i.pieces)),
        off.join("; "),
        part(start),
        part(ends_at[0]),
        floor_pieces(0),
        part(ends_at[1]),
        floor_pieces(1),
        part(goal)
    );
    let what = match l.blocked {
        None => format!("crossable, ends {ends:?}"),
        Some(why) if why == "link-no-room" => {
            let by_ends = Building::read_checked(&t.tree, fl.cottage, None, radius, false).unwrap();
            let line = &by_ends.link(fl.link).unwrap().line;
            let h = t.tree.handle(fl.cottage).unwrap();
            let solids = solids_under(&t.tree, h, h).unwrap();
            let own = own_solids(t, fl.cottage);
            let ways: Vec<String> = in_the_way(line, &solids, radius * 1000)
                .iter()
                .map(|m| {
                    let s = &solids[m.solid];
                    let ring = s.ring.map(|c| [c[0] / 1000, c[1] / 1000]);
                    format!(
                        "{} y {}..{} (ring {ring:?}) from stretch {} of the line {:?}",
                        tag_of(&own, &ring),
                        s.y0 / 1000,
                        s.y1 / 1000,
                        m.stretch,
                        line.iter()
                            .map(|p| [p.x / 1000, p.y / 1000, p.z / 1000])
                            .collect::<Vec<_>>()
                    )
                })
                .collect();
            format!("{why}: in the way [{}]", ways.join("; "))
        }
        Some(why) => format!("{why}, ends {ends:?}"),
    };
    format!("{what}\n      {on_map}")
}

fn own_solids(t: &Town, cottage: Id) -> Vec<Vec<i64>> {
    let h = t.tree.handle(cottage).unwrap();
    t.tree
        .node(h)
        .unwrap()
        .fields()
        .get(&F_SOLIDS)
        .map(arr)
        .unwrap_or(&[])
        .iter()
        .map(|r| arr(r).iter().map(int).collect())
        .collect()
}

/// What a solid of the cottage is, by its tag in the cottage's facts (its centre matched).
fn tag_of(own: &[Vec<i64>], ring: &[[i64; 2]; 4]) -> &'static str {
    let c = [
        ring.iter().map(|c| c[0]).sum::<i64>() / 4,
        ring.iter().map(|c| c[1]).sum::<i64>() / 4,
    ];
    own.iter()
        .find(|r| (r[0] - c[0]).abs() <= 2 && (r[1] - c[1]).abs() <= 2)
        .map_or("a thing in it", |r| match r[7] {
            1 => "wall",
            2 => "flight",
            3 => "rail",
            4 => "post",
            _ => "other",
        })
}

/// Each flight, and `Ok` or where and why the body stopped.
type Climbs = Vec<(Flight, Result<(), String>)>;

/// What became of a body of `size` sent up each flight and down again: for each flight, `Ok` or where and why it
/// stopped.
fn climbs(text: &str, room: bool, size: Size) -> Climbs {
    let im = import_eden::load(text).expect("Eden loads");
    let (mut t, _) = common::town_reading(im, b"souls/cottage-stairs/1", room);
    t.prepare_classes([size]).unwrap();
    let all = flights(&t);
    let build = Build {
        size,
        ..Build::STANDARD
    };
    let mut r = Runner::new(TICK);
    let mut ladder = Ladder::new();
    let mut out: Climbs = Vec::new();
    let mut walking: Vec<(usize, Id, [Vec3; 2])> = Vec::new();
    for (k, fl) in all.iter().enumerate() {
        let ends = fl.floors.map(|f| middle(&t, size, f));
        let [Some(lo), Some(hi)] = ends else {
            out.push((
                fl.clone(),
                Err(format!("no place to stand on a floor: {ends:?}")),
            ));
            continue;
        };
        let [lo, hi] = [lo, hi].map(|p| Vec3::new(p[0] * 1000, 0, p[1] * 1000));
        let body = t.surfaces_for(size).unwrap()[&fl.floors[0]]
            .place_built(
                id(100 + k as u64),
                frame(fl.floors[0]),
                lo,
                Quat::IDENTITY,
                build,
            )
            .unwrap();
        t.set_class(body.id, size);
        r.controller.add_built(humanoid(), body, build).unwrap();
        match t.plan_with_metrics(&body, fl.floors[1], hi) {
            Err(e) => {
                // A plan of where this size stands round the head of the flight (each mark 50 mm; # stands), once.
                if std::env::var("PLAN_AT").is_ok_and(|v| v == format!("{},{}", fl.at[0], fl.at[1]))
                {
                    let top = fl.line[fl.line.len() - 1];
                    for j in (-24..=40i64).map(|j| top[1] + j * 50) {
                        let row: String = (-80..=12i64)
                            .map(|i| {
                                if stands(&t, size, fl.floors[1], [top[0] + i * 50, j]) {
                                    '#'
                                } else {
                                    '.'
                                }
                            })
                            .collect();
                        println!("PLAN z {j:6} x {}..: {row}", top[0] - 4000);
                    }
                }
                let ends = [false, true].map(|top| end_of(&t, size, fl, top));
                out.push((
                    fl.clone(),
                    Err(format!(
                        "{}: {}\n      the flight: {}\n      {}\n      {}",
                        e.name,
                        e.detail,
                        own_link(&t, size, room, fl, [lo, hi]),
                        ends[0],
                        ends[1]
                    )),
                ));
            }
            Ok(_) => {
                let who = body.id;
                let legs = walk(&mut r, &mut t, body, SPEED, fl.floors[1], hi).unwrap();
                ladder.add(who, who, SPEED, fl.floors[1], hi, legs);
                walking.push((k, who, [lo, hi]));
                out.push((fl.clone(), Ok(())));
            }
        }
    }
    // Up, then down: each body that arrived upstairs is sent back to where it set out.
    for down in [false, true] {
        if down {
            for &(k, who, [lo, _]) in &walking {
                if out[k].1.is_err() {
                    continue;
                }
                let body = *r.controller.body(who).unwrap();
                match walk(&mut r, &mut t, body, SPEED, all[k].floors[0], lo) {
                    Ok(legs) => ladder.add(who, who, SPEED, all[k].floors[0], lo, legs),
                    Err(e) => out[k].1 = Err(format!("down: {}: {}", e.name, e.detail)),
                }
            }
        }
        let mut ticks = 0;
        while !ladder.done(&r) && ticks < 6_000 {
            ladder
                .step(&mut r, &mut t)
                .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
            ticks += 1;
        }
        for &(k, who, _) in &walking {
            if out[k].1.is_ok() && arrived(&r, who).is_none() {
                out[k].1 = Err(format!(
                    "{} not arrived: {:?}",
                    if down { "down" } else { "up" },
                    r.ended.get(&who)
                ));
            }
        }
    }
    out
}

#[test]
#[ignore = "needs Eden's exported facts file"]
fn i8883_each_size_up_and_down_every_eden_cottage_flight() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(path).expect("export Eden's facts first");
    let jobs: Vec<(bool, Size)> = [false, true]
        .into_iter()
        .flat_map(|room| SIZES.map(|s| (room, s)))
        .collect();
    let results: Vec<((bool, Size), Climbs)> = std::thread::scope(|scope| {
        let hs: Vec<_> = (jobs.iter())
            .map(|&(room, size)| {
                let text = &text;
                scope.spawn(move || ((room, size), climbs(text, room, size)))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut wrong = Vec::new();
    for ((room, size), rows) in &results {
        let ok = rows.iter().filter(|r| r.1.is_ok()).count();
        println!(
            "\n==== {size:?}, the town read {}: {ok} of {} flights up and down ====",
            if *room { "with room" } else { "by ends" },
            rows.len()
        );
        for (fl, res) in rows {
            let what = format!(
                "cottage at ({}, {}) levels {:?}, {} mm wide",
                fl.at[0], fl.at[1], fl.levels, fl.width
            );
            match res {
                Ok(()) => println!("  UP+DOWN {what}"),
                Err(e) => println!("  STOPPED {what}: {e}"),
            }
            // Every size up to medium has a way up and down every flight it fits.
            let fits = needs_mm(Kind::Stairs, size.radius_mm()) <= fl.width;
            if *size <= Size::Medium && fits && res.is_err() {
                wrong.push(format!("{size:?} room={room} {what}"));
            }
            // A size wider than the flight is told so, with both widths.
            if !fits && !matches!(res, Err(e) if e.contains("link-too-narrow")) {
                wrong.push(format!(
                    "{size:?} room={room} {what}: not told it is too narrow"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
