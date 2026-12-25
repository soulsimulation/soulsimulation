//! MEASURE ONLY (#4932), never merged: can a car that was stopped anywhere on its way through a world drive on?
//! `FACTS=<facts.json> STOPS=<rows> cargo test --release -p standing-sweep --test drive_on -- --ignored --nocapture`
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use sim::courses::driven::{Found, Ground, Make, Pose, Seek};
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

#[test]
#[ignore = "a measurement"]
fn drive_on() {
    let text = std::fs::read_to_string(std::env::var("FACTS").unwrap()).unwrap();
    let mut kinds = Vec::new();
    standing_sweep::read_entries(std::path::Path::new("../../../content/kinds"), &mut kinds).unwrap();
    let _ = import_eden::clear_stand_points(&import_eden::load(&text).unwrap(), &mut kinds);
    let texts: Vec<(String, String)> = kinds.iter().map(|(k, e)| (k.clone(), e.to_json())).collect();
    let im = import_eden::load_with(&text, &texts).unwrap();
    let (world, ground) = (im.nodes["world"], im.nodes["ground"]);
    let header = import_eden::header(world, &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let doors = sim::links::Doors::new(header, im.rules, next);
    let town = sim::walk::town::Town::new(im.tree, ground, doors).unwrap();
    let (surface, tops) = town.open_ground().expect("open ground");
    let make = car();
    let free = Ground { surface, tops, own: Vec::new(), near: Vec::new(), about: Vec::new(), from: None };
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
        let mut add = |what: String, ms: u128| {
            let c = count.entry(what).or_default();
            *c = (c.0 + 1, c.1.max(ms));
        };
        if !free.clear(&make, *p) {
            return add(format!("{name}: it could not stand there"), 0);
        }
        // Whether it could stand at the goal at all, however turned.
        let goal = (0..36).any(|k| free.clear(&make, Pose { at: *to, yaw: k * 10_000 }));
        for out in [&[][..], &[1], &[0, 1, 2, 3]] {
            let mut g = free.clone();
            g.from = Some((p.at, make.reach() + 1_000_000));
            g.about = out.iter().map(|i: &usize| (off(*p, make.stands[*i]), 300_000)).collect();
            let begun = std::time::Instant::now();
            let mut s = Seek::new(g, make.clone(), *p, *to);
            let found = (0..400_000).find_map(|_| s.go(8)).expect("it ends");
            let ms = begun.elapsed().as_millis();
            let is = match &found {
                Found::Way(_) => "a way",
                Found::None(_) => "NO WAY",
                Found::Unsure(_) => "NONE IN TIME",
            };
            add(format!("{name}, out {}, room at the goal {goal}: {is}", out.len()), ms);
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
