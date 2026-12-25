//! MEASURE ONLY (#4932), never merged: does a car keep to the right of a real town's roads, from wherever it sets off?
//! `FACTS=<facts.json> STOPS=<rows> cargo test --release -p standing-sweep --test keep_right -- --ignored --nocapture`
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use replica::encode::Value;
use sim::courses::driven::{Found, Ground, Make, Pose, Road, Search};
use sim::ground::scene::Solid;

fn car() -> Make {
    let mm = |v: [i64; 2]| v.map(|v| v * 1_000);
    let stands = [[1_200, 150], [-1_200, 150], [1_200, -750], [-1_200, -750]].map(mm).to_vec();
    let (x, z) = (850_000, 1_850_000);
    let body = Solid { ring: [[-x, -z], [x, -z], [x, z], [-x, z]], y0: 0, y1: 1_400_000, loose: false, lying: false };
    Make::new(&[body], stands, Some(4_500_000), 9_000_000).unwrap()
}

fn off(p: Pose, q: [i64; 2]) -> [i64; 2] {
    let (s, c) = (p.yaw as f64 / 180_000.0 * std::f64::consts::PI).sin_cos();
    let [x, z] = q.map(|v| v as f64);
    [p.at[0] + (x * c + z * s) as i64, p.at[1] + (z * c - x * s) as i64]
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

/// Of a way's poses, one about every 30 cm: how many are on a road, more than 15 m from another and more than 30 m from the
/// way's two ends; how many of them are in its lane, and in the half of those who come the other way; the longest run of
/// them out of its lane, and where that begins.
struct Kept { on: usize, lane: usize, other: usize, long: usize, at: [i64; 2] }

fn kept(roads: &[Road], make: &Make, way: &[Pose]) -> Kept {
    let poses: Vec<Pose> = way.windows(2).flat_map(|w| make.between(w[0], w[1]).collect::<Vec<_>>()).step_by(2).collect();
    let far = |a: [i64; 2], b: [i64; 2]| ((a[0] - b[0]) as f64).hypot((a[1] - b[1]) as f64);
    let (first, last) = (poses[0].at, poses[poses.len() - 1].at);
    let mut k = Kept { on: 0, lane: 0, other: 0, long: 0, at: [0, 0] };
    let (mut run, mut from) = (0, [0, 0]);
    for p in &poses {
        if far(p.at, first) < 30e6 || far(p.at, last) < 30e6 {
            continue;
        }
        let near = |r: &Road| {
            let pieces = r.line.windows(2).map(|w| {
                let d = [(w[1][0] - w[0][0]) as f64, (w[1][1] - w[0][1]) as f64];
                let l = d[0].hypot(d[1]).max(1.0);
                let q = [(p.at[0] - w[0][0]) as f64, (p.at[1] - w[0][1]) as f64];
                let t = ((q[0] * d[0] + q[1] * d[1]) / l).clamp(0.0, l);
                let o = [q[0] - d[0] / l * t, q[1] - d[1] / l * t];
                (o[0].hypot(o[1]), o)
            });
            pieces.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
        };
        let by: Vec<_> = roads.iter().map(near).collect();
        let Some(n) = (0..roads.len()).find(|n| by[*n].0 <= roads[*n].wide as f64 / 2.0) else { continue };
        if (0..roads.len()).any(|j| j != n && by[j].0 < roads[j].wide as f64 / 2.0 + 15e6) {
            continue;
        }
        // Its own right: (-cos, sin) of its yaw.
        let (s, c) = (p.yaw as f64 / 180_000.0 * std::f64::consts::PI).sin_cos();
        let right = -c * by[n].1[0] + s * by[n].1[1];
        let want = roads[n].wide as f64 / 4.0;
        k.on += 1;
        if (right - want).abs() < 0.5e6 {
            k.lane += 1;
            run = 0;
            continue;
        }
        k.other += usize::from(right < 0.0);
        if run == 0 { from = p.at; }
        run += 1;
        if run > k.long { (k.long, k.at) = (run, from); }
    }
    k
}

#[test]
#[ignore = "a measurement"]
fn keep_right() {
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
    let free = Ground { surface, tops, own: Vec::new(), near: Vec::new(), about: Vec::new(), from: None, roads: roads.clone().into() };
    let rows = std::fs::read_to_string(std::env::var("STOPS").unwrap()).unwrap();
    let rows: Vec<(Pose, [i64; 2], &str)> = rows
        .lines()
        .map(|l| {
            let w: Vec<&str> = l.split(' ').collect();
            let n = |i: usize| w[i].parse::<i64>().unwrap();
            (Pose { at: [n(0) * 1_000, n(1) * 1_000], yaw: n(2) }, [n(3) * 1_000, n(4) * 1_000], w[5])
        })
        .collect();
    type Count = BTreeMap<String, (usize, u128)>;
    let next = AtomicUsize::new(0);
    let one = |k: usize, count: &mut Count| {
        let (p, to, name) = &rows[k];
        if !free.clear(&make, *p) {
            { count.entry(format!("{name}: it could not stand there")).or_default().0 += 1; return; }
        }
        // Whether it could stand at the goal at all, however turned.
        let goal = (0..36).any(|k| free.clear(&make, Pose { at: *to, yaw: k * 10_000 }));
        for out in [&[][..], &[0, 1, 2, 3]] {
            let mut g = free.clone();
            g.from = Some((p.at, make.reach() + 1_000_000));
            g.about = out.iter().map(|i: &usize| (off(*p, make.stands[*i]), 300_000)).collect();
            let begun = std::time::Instant::now();
            let mut s = Search::new(g, make.clone(), *p, *to);
            let found = (0..400_000).find_map(|_| s.go(8)).expect("it ends");
            let ms = begun.elapsed().as_millis();
            let is = match &found {
                Found::Way(_) => "a way",
                Found::None(_) => "NO WAY",
                Found::Unsure(_) => "NONE IN TIME",
            };
            let c = count.entry(format!("{name}, out {}, room at the goal {goal}: {is}", out.len())).or_default();
            *c = (c.0 + 1, c.1.max(ms));
            if let Found::Way(w) = &found {
                let k = kept(&roads, &make, w);
                for (what, n) in [("on a road", k.on), ("  in its lane", k.lane), ("  in the other half", k.other), ("  other", k.on - k.lane - k.other)] {
                    let c = count.entry(format!("poses {name}, out {}: {what}", out.len())).or_default();
                    c.0 += n;
                }
                if k.long > 200 || k.on == 0 {
                    println!("AWAY {name} out {} from {:?} yaw {} to {:?}: {} on a road, longest {} out of its lane, from {:?}; {ms} ms", out.len(), p.at.map(|v| v / 1_000_000), p.yaw / 1_000, to.map(|v| v / 1_000_000), k.on, k.long, k.at.map(|v| v / 1_000_000));
                }
            }
            if is != "a way" && goal {
                println!("STOPS {is} {p:?} out {out:?} {name} to {to:?}: {found:?} {ms} ms");
            }
        }
    };
    let threads: usize = std::env::var("THREADS").map_or(4, |n| n.parse().unwrap());
    let all: Vec<Count> = std::thread::scope(|scope| {
        let work = || {
            let mut count = Count::new();
            loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= rows.len() {
                    return count;
                }
                one(k, &mut count);
            }
        };
        let hands: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        hands.into_iter().map(|h| h.join().expect("no panic")).collect()
    });
    let mut count = Count::new();
    for (k, v) in all.into_iter().flatten() {
        let c = count.entry(k).or_default();
        *c = (c.0 + v.0, c.1.max(v.1));
    }
    for (k, (n, ms)) in count {
        println!("COUNT {n:6} {k}; at most {ms} ms");
    }
}
