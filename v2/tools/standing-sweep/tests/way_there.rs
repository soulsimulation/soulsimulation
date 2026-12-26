//! MEASURE ONLY (#4932), never merged: whole drives through a real town, leg by leg as a client gives them: which roads each
//! goes by, on which side, how long it takes, how long it is searched and how near its goal it comes.
//! `WORK=<folder of run.sh> cargo test --release -p standing-sweep --test way_there -- --ignored --nocapture`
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

/// The template's ways: name, width and line, µm.
fn ways(text: &str) -> Vec<(String, Road)> {
    let one = |l: &str| {
        let mut w = l.split(' ');
        let name = w.next().unwrap().to_owned();
        let n: Vec<i64> = w.map(|v| v.parse().unwrap()).collect();
        let line = n[1..].chunks(2).map(|p| [p[0], p[1]]).collect();
        (name, Road { line, wide: n[0], both: true, left: false })
    };
    text.lines().filter(|l| !l.is_empty()).map(one).collect()
}

/// The poses on the way from `a` to `b`, one every 0.1 m or nearer, `b` among them.
fn between(a: Pose, b: Pose) -> Vec<Pose> {
    let d = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
    let n = (d[0].abs() + d[1].abs()) / 100_000 + 1;
    (1..=n).map(|k| Pose { at: [a.at[0] + d[0] * k / n, a.at[1] + d[1] * k / n], yaw: b.yaw }).collect()
}

fn mm(p: [i64; 2]) -> [f64; 2] {
    p.map(|v| (v / 100_000) as f64 / 10.0)
}

#[test]
#[ignore = "a measurement"]
fn way_there() {
    let text = std::fs::read_to_string(format!("{}/facts.json", std::env::var("WORK").unwrap())).unwrap();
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
    let work = std::env::var("WORK").unwrap();
    let ways = ways(&std::fs::read_to_string(format!("{work}/ways.txt")).unwrap());
    let with_camp: Vec<Road> = roads.iter().cloned().chain(ways.iter().filter(|w| w.0 == "camp-road").map(|w| w.1.clone())).collect();
    let asphalt = |n: &str| ["highway-", "town-", "avenue-", "street-"].iter().any(|a| n.starts_with(a));
    let paved: Vec<Road> = ways.iter().filter(|w| asphalt(&w.0)).map(|w| w.1.clone()).collect();
    assert_eq!(paved.len(), 16);
    let all: Vec<Road> = ways.iter().map(|w| w.1.clone()).collect();
    let rows = std::fs::read_to_string(format!("{work}/rows.txt")).unwrap();
    let trips: Vec<&str> = rows.split("\n\n").collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let one = |trip: &str| {
        let mut at = Pose { at: [0, 0], yaw: 0 };
        for row in trip.lines().filter(|l| !l.is_empty()) {
            let w: Vec<&str> = row.split(' ').collect();
            let (arm, name) = (w[0], w[1]);
            if w[2] != "-" {
                let n: Vec<i64> = w[2].split(',').map(|v| v.parse().unwrap()).collect();
                at = Pose { at: [n[0], n[1]], yaw: n[2] };
            }
            let marked = match arm {
                "marked" => roads.clone(),
                "camp" => with_camp.clone(),
                "paved" => paved.clone(),
                _ => Vec::new(),
            };
            let free = Ground { surface: surface.clone(), tops: tops.clone(), own: Vec::new(), near: Vec::new(), about: Vec::new(), from: None, roads: marked.into() };
            let mut poses: Vec<Pose> = vec![at];
            let mut legs: Vec<[i64; 2]> = w[3].split(';').map(|l| { let n: Vec<i64> = l.split(',').map(|v| v.parse().unwrap()).collect(); [n[0], n[1]] }).collect();
            let goal = legs[legs.len() - 1];
            let far = |a: [i64; 2], b: [i64; 2]| ((a[0] - b[0]) as f64).hypot((a[1] - b[1]) as f64) / 1e6;
            let (mut longest, mut sum, mut nearer, mut said, mut asked) = (0, 0, 0, String::new(), 0);
            while !legs.is_empty() {
                let to = legs.remove(0);
                let from = poses[poses.len() - 1];
                if far(from.at, to) < 1.0 { continue; }
                let mut g = free.clone();
                g.from = Some((from.at, make.reach() + 1_000_000));
                let begun = std::time::Instant::now();
                let mut s = Search::new(g, make.clone(), from, to).asks_room();
                let found = (0..2_000_000).find_map(|_| s.go(8)).expect("it ends");
                let ms = begun.elapsed().as_millis();
                asked += 1;
                (longest, sum) = (longest.max(ms), sum + ms);
                let (what, near) = match found {
                    Found::Way(way) => {
                        poses.extend(way.into_iter().skip(1));
                        continue;
                    }
                    Found::None(p) => ("no way", p),
                    Found::Unsure(p) => ("none in time", p),
                    Found::Full(p) => ("no room there", Some(p)),
                };
                // As the client goes on: to the place named, twice at most, if that is nearer by 6 m.
                said += &format!(" | {what} at {:?} after {ms} ms, named {:?}", mm(to), near.map(mm));
                match near.filter(|n| nearer < 2 && far(*n, goal) + 6.0 < far(from.at, goal)) {
                    Some(n) => { nearer += 1; legs.insert(0, n); }
                    None => { said += " | THE DRIVE ENDS"; break; }
                }
            }
            at = poses[poses.len() - 1];
            let left = far(at.at, goal);
            let straight = far(poses[0].at, goal);
            let Ok(course) = way::course(&poses, &make, |p| free.height(p), 0) else {
                println!("DRIVE {arm:6} {name}: it never set off, {left:.0} m to go{said}");
                continue;
            };
            let table = course.load().unwrap();
            let seconds = table.legs.last().map_or(0, |l| l.start) as f64 / 1e6;
            let slipped = free.first_blocked(&make, &table, poses[0].yaw).is_some();
            let every: Vec<Pose> = poses.windows(2).flat_map(|w| between(w[0], w[1])).collect();
            let (mut gone, mut off, mut right) = (0.0, 0.0, 0.0);
            let mut on = vec![0.0; all.len()];
            for k in 1..every.len() {
                let d = far(every[k - 1].at, every[k].at);
                gone += d;
                let by = nearest(&all, every[k]);
                let mut is = (0..all.len()).filter(|n| by[*n].0 <= all[*n].wide as f64 / 2.0).peekable();
                if is.peek().is_none() { off += d; continue; }
                let is: Vec<usize> = is.collect();
                if is.iter().any(|n| by[*n].1 > 0.0) { right += d; }
                on[is[0]] += d;
            }
            let on: Vec<String> = ways.iter().zip(&on).filter(|(_, m)| **m >= 5.0).map(|(w, m)| format!("{} {m:.0}", w.0)).collect();
            println!("DRIVE {arm:6} {name} | straight {straight:.0} m, driven {gone:.0} m, {seconds:.0} s | ends {left:.1} m off its goal {:?} at {:?} | off all ways {off:.0} m; right of the middle {:.0} % of the rest | {} | {asked} steers, longest search {longest} ms, all {sum} ms{}{said}", mm(goal), mm(at.at), 100.0 * right / (gone - off).max(1.0), on.join(", "), if slipped { " | NO ROOM SOMEWHERE" } else { "" });
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(trip) = trips.get(k) else { return };
                one(trip);
            });
        }
    });
}
