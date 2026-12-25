//! MEASURE ONLY (#4932), never merged: whole drives through a real town, leg by leg as a client gives them, with its roads
//! marked and without: how much of the way is on a road, on which side, how long it takes and how long it is searched.
//! `FACTS=<facts.json> ROWS=<rows> cargo test --release -p standing-sweep --test way_there -- --ignored --nocapture`
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use replica::encode::Value;
use sim::courses::driven::{self as way, Found, Ground, Make, Pose, Road, Search};
use sim::ground::scene::Solid;

fn car() -> Make {
    let mm = |v: [i64; 2]| v.map(|v| v * 1_000);
    let stands = [[1_200, 150], [-1_200, 150], [1_200, -750], [-1_200, -750]].map(mm).to_vec();
    let (x, z) = (850_000, 1_850_000);
    let body = Solid { ring: [[-x, -z], [x, -z], [x, z], [-x, z]], y0: 0, y1: 1_400_000, loose: false, lying: false };
    Make::new(&[body], stands, Some(4_500_000), 9_000_000).unwrap()
}

fn roads(tree: &replica::tree::Tree, ground: replica::ids::Id) -> Vec<Road> {
    let g = tree.handle(ground).unwrap();
    let int = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).unwrap(),
        Value::Nint(n) => -1 - i64::try_from(*n).unwrap(),
        v => panic!("{v:?}"),
    };
    let all = tree.children(g).unwrap_or(&[]).iter();
    all.filter_map(|&h| {
        let n = tree.node(h)?;
        let says = replica::road::read(n.fields().get(&replica::road::F_ROAD)?).unwrap()?;
        let Value::Array(rows) = n.fields().get(&16)? else { return None };
        let line = rows.iter().map(|r| match r {
            Value::Array(r) => [int(&r[0]) * 1_000, int(&r[1]) * 1_000],
            r => panic!("{r:?}"),
        });
        Some(Road { line: line.collect(), wide: int(n.fields().get(&17)?) * 1_000, both: says.both, left: says.left })
    })
    .collect()
}

/// The nearest road to `p`: which, how far off its middle, and how far right of it as the thing faces, µm.
fn nearest(roads: &[Road], p: Pose) -> Vec<(f64, f64)> {
    let near = |r: &Road| {
        let pieces = r.line.windows(2).map(|w| {
            let d = [(w[1][0] - w[0][0]) as f64, (w[1][1] - w[0][1]) as f64];
            let l = d[0].hypot(d[1]).max(1.0);
            let q = [(p.at[0] - w[0][0]) as f64, (p.at[1] - w[0][1]) as f64];
            let t = ((q[0] * d[0] + q[1] * d[1]) / l).clamp(0.0, l);
            let o = [q[0] - d[0] / l * t, q[1] - d[1] / l * t];
            (o[0].hypot(o[1]), o)
        });
        let (off, o) = pieces.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        // Its own right: (-cos, sin) of its yaw.
        let (s, c) = (p.yaw as f64 / 180_000.0 * std::f64::consts::PI).sin_cos();
        (off, -c * o[0] + s * o[1])
    };
    roads.iter().map(near).collect()
}

#[test]
#[ignore = "a measurement"]
fn way_there() {
    let text = std::fs::read_to_string(std::env::var("FACTS").unwrap()).unwrap();
    let mut kinds = Vec::new();
    standing_sweep::read_entries(std::path::Path::new("../../../content/kinds"), &mut kinds).unwrap();
    let _ = import_eden::clear_stand_points(&import_eden::load(&text).unwrap(), &mut kinds);
    let texts: Vec<(String, String)> = kinds.iter().map(|(k, e)| (k.clone(), e.to_json())).collect();
    let im = import_eden::load_with(&text, &texts).unwrap();
    let (world, ground) = (im.nodes["world"], im.nodes["ground"]);
    let header = import_eden::header(world, &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let roads: Vec<Road> = roads(&im.tree, ground);
    println!("ROADS {}: {:?}", roads.len(), roads.iter().map(|r| (r.wide / 1_000_000, r.line.len(), r.both)).collect::<Vec<_>>());
    let doors = sim::links::Doors::new(header, im.rules, next);
    let town = sim::walk::town::Town::new(im.tree, ground, doors).unwrap();
    let (surface, tops) = town.open_ground().expect("open ground");
    let make = car();
    let rows = std::fs::read_to_string(std::env::var("ROWS").unwrap()).unwrap();
    let out = std::env::var("OUT").unwrap();
    let mut at = Pose { at: [0, 0], yaw: 0 };
    for row in rows.lines() {
        let w: Vec<&str> = row.split(' ').collect();
        let (arm, name) = (w[0], w[1]);
        if w[2] != "-" {
            let n: Vec<i64> = w[2].split(',').map(|v| v.parse().unwrap()).collect();
            at = Pose { at: [n[0] * 1_000, n[1] * 1_000], yaw: n[2] };
        }
        let marked = if arm.starts_with("marked") { roads.clone() } else { Vec::new() };
        let free = Ground { surface: surface.clone(), tops: tops.clone(), own: Vec::new(), near: Vec::new(), about: Vec::new(), from: None, roads: marked.into() };
        let mut all: Vec<Pose> = vec![at];
        let (mut longest, mut sum, mut said) = (0, 0, String::new());
        for leg in w[3].split(';') {
            let mut to: Vec<i64> = leg.split(',').map(|v| v.parse::<i64>().unwrap() * 1_000).collect();
            let from = all[all.len() - 1];
            let mut g = free.clone();
            g.from = Some((from.at, make.reach() + 1_000_000));
            let begun = std::time::Instant::now();
            let mut s = Search::new(g.clone(), make.clone(), from, [to[0], to[1]]);
            let (mut stand, mut slices) = (s.stand(), 1);
            let near = loop {
                if let Some(near) = stand.go(8) { break near; }
                slices += 1;
            };
            println!("DIAG {arm} {name} to {to:?} | room there first             {:7.1} ms in {slices} slices | {near:?}", begun.elapsed().as_micros() as f64 / 1e3);
            // As a driver's program goes on: to the place named.
            if let Some(near) = near {
                to = near.to_vec();
                s = Search::new(g, make.clone(), from, near);
            }
            let mut by: Vec<(String, u128, u64, [usize; 3])> = Vec::new();
            let found = loop {
                let (what, _) = s.what();
                let on = std::time::Instant::now();
                let found = s.go(8);
                let took = on.elapsed().as_micros();
                let (now, counts) = s.what();
                match by.last_mut().filter(|l| l.0 == what) {
                    Some(l) => { l.1 += took; l.2 += 1; if now == what { l.3 = counts; } }
                    None => by.push((what, took, 1, counts)),
                }
                if let Some(found) = found { break found; }
            };
            for (what, us, slices, c) in &by {
                println!("DIAG {arm} {name} to {to:?} | {what:28} {:7.1} ms in {slices} slices | tried {} asked {} blocks {}", *us as f64 / 1e3, c[0], c[1], c[2]);
            }
            let ms = begun.elapsed().as_millis();
            (longest, sum) = (longest.max(ms), sum + ms);
            match found {
                Found::Way(way) => all.extend(way.into_iter().skip(1)),
                found => {
                    said = format!(" LEG {from:?} to {to:?}: {found:?}");
                    break;
                }
            }
        }
        at = all[all.len() - 1];
        let Ok(course) = way::course(&all, &make, |p| free.height(p), 0) else {
            println!("NONE {arm} {name}: no course{said}");
            continue;
        };
        let table = course.load().unwrap();
        let seconds = table.legs.last().map_or(0, |l| l.start) as f64 / 1e6;
        let slipped = free.first_blocked(&make, &table, all[0].yaw).is_some();
        let poses: Vec<Pose> = all.windows(2).flat_map(|w| make.between(w[0], w[1]).collect::<Vec<_>>()).collect();
        let far = |a: [i64; 2], b: [i64; 2]| ((a[0] - b[0]) as f64).hypot((a[1] - b[1]) as f64) / 1e6;
        // Metres: in all, on a road, right of its middle, in its lane; and how far off every road it comes between the first
        // road and the last, and how many metres of it.
        let (mut gone, mut on, mut right, mut lane, mut off, mut most, mut most_at) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0f64, [0, 0]);
        let by: Vec<Vec<(f64, f64)>> = poses.iter().map(|p| nearest(&roads, *p)).collect();
        let is = |k: usize| (0..roads.len()).find(|n| by[k][*n].0 <= roads[*n].wide as f64 / 2.0);
        let first = (0..poses.len()).find(|k| is(*k).is_some()).unwrap_or(poses.len());
        let last = (0..poses.len()).rev().find(|k| is(*k).is_some()).unwrap_or(0);
        for k in 1..poses.len() {
            let d = far(poses[k - 1].at, poses[k].at);
            gone += d;
            if let Some(n) = is(k) {
                on += d;
                // In a crossing either road's right will do.
                let good = |r: &(f64, f64), wide: i64| r.0 <= wide as f64 / 2.0 && r.1 > 0.0;
                if (0..roads.len()).any(|n| good(&by[k][n], roads[n].wide)) { right += d; }
                if (by[k][n].1 - roads[n].wide as f64 / 4.0).abs() < 0.5e6 { lane += d; }
            } else if k > first && k < last {
                off += d;
                let near = (0..roads.len()).map(|n| by[k][n].0 - roads[n].wide as f64 / 2.0).fold(f64::MAX, f64::min) / 1e6;
                if near > most { (most, most_at) = (near, poses[k].at.map(|v| v / 1_000_000)); }
            }
        }
        let pc = |v: f64, of: f64| if of > 0.0 { 100.0 * v / of } else { 0.0 };
        println!("DRIVE {arm:13} {name:14} {gone:6.0} m {seconds:5.0} s | on a road {on:5.0} m = {:3.0} % | of that right of the middle {:3.0} %, in its lane {:3.0} % | between its first and its last road {off:4.0} m off all roads, {most:4.0} m at most, at {most_at:?} | longest search {longest} ms, all {sum} ms{}{said}", pc(on, gone), pc(right, on), pc(lane, on), if slipped { " | NO ROOM SOMEWHERE" } else { "" });
        let line: Vec<String> = all.iter().map(|p| format!("[{},{},{}]", p.at[0] / 1_000, p.at[1] / 1_000, p.yaw)).collect();
        std::fs::write(format!("{out}/{arm}.{name}.json"), format!("[{}]", line.join(","))).unwrap();
    }
}
