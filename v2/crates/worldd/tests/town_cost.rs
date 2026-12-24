//! TRIAL, never merged: what a way search costs in the streets of the template `mars-bombay-beach` (102 houses), on the
//! walkers' own ground cut from it. `TOWN_FACTS` names the facts, `--ignored --nocapture`.
#![allow(clippy::disallowed_methods)]
use std::collections::BTreeMap;
use std::time::Instant;

use replica::effects::{Header, schema_hash};
use replica::encode::{Value, encode};
use replica::ids::{Hash, Purpose};
use sim::courses::driven::{Found, Ground, Make, Pose, Seek};
use sim::ground::scene::Solid;
use sim::links::Doors;
use sim::walk::town::Town;

const M: i64 = 1_000_000;

fn make([x, z]: [i64; 2], stands: &[i64], turn: Option<i64>, speed: i64) -> Make {
    let size = Solid {
        ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
        y0: 0,
        y1: M,
        loose: false,
        lying: false,
    };
    let stands = stands.iter().map(|s| [*s, 0]).collect();
    Make::new(&[size], stands, turn, speed).unwrap()
}

#[test]
#[ignore = "a measure"]
fn what_a_search_costs_in_bombay_beach() {
    let text = std::fs::read_to_string(std::env::var("TOWN_FACTS").unwrap()).unwrap();
    let im = import_eden::load(&text).unwrap();
    let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
    let header = Header::read(
        &encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(Hash::of(Purpose::Fixture, b"souls/n8/1").to_bytes())),
            (2, Value::Bytes(schema_hash().to_bytes())),
            (3, Value::Bytes(root.scope().0.to_vec())),
            (4, root.to_value()),
            (5, Value::Uint(0)),
            (6, Value::Array(vec![])),
            (7, Value::Array(vec![])),
        ])))
        .unwrap(),
    )
    .unwrap();
    let next = im.tree.to_state().next;
    let begun = Instant::now();
    let town = Town::new(im.tree, ground, Doors::new(header, im.rules, next)).unwrap();
    println!("COST the town is built in {} ms", begun.elapsed().as_millis());
    let (surface, tops) = town.open_ground().expect("open ground");
    let ground = Ground {
        surface,
        tops,
        own: Vec::new(),
        near: Vec::new(),
        about: Vec::new(),
        from: None,
    };
    // Avenue A at 1st Street; the crossings by the avenues' and streets' places from the town's middle.
    let at = |x: i64, z: i64| [(-1460 + x) * M, (1230 + z) * M];
    let mut to: Vec<(String, [i64; 2])> = Vec::new();
    for (x, z) in [(-310, -405), (-410, -205), (-10, -205), (90, -5), (290, -405), (385, 190), (-410, 190)] {
        to.push((format!("the crossing at {x}, {z}"), at(x, z)));
    }
    for (what, x, z) in [
        ("in the cafe", -1545, 945),
        ("in a mobile home", -1787, 876),
        ("in a cottage", -1853, 1276),
        ("in a shed", -1753, 901),
        ("in a parked car", -1762, 1132),
        ("behind a mobile home, 5 m", -1792, 876),
        ("behind a cottage, 6 m", -1859, 1276),
        ("in the sea", -1460, 1780),
        ("in the camp, 1.9 km", -30, 25),
    ] {
        to.push((what.to_owned(), [x * M, z * M]));
    }
    let bicycle = make([275_000, 900_000], &[-600_000], None, 5 * M);
    let car = make([900_000, 2_100_000], &[-1_400_000, 1_400_000], Some(5 * M), 8 * M);
    if std::env::var_os("TOWN_SPLIT").is_some() {
        for (make, name) in [(&bicycle, "bicycle"), (&car, "car")] {
            for tops in [true, false] {
                let mut g = ground.clone();
                if !tops {
                    g.tops = None;
                }
                let begun = Instant::now();
                let mut n = 0;
                for i in 0..200 {
                    for j in 0..200 {
                        let p = Pose { at: at(-450 + i, -420 + j), yaw: i * 1_700 };
                        n += u32::from(g.clear(make, p));
                    }
                }
                println!("COST {name} tops {tops}: 40000 poses, {n} clear, {} us", begun.elapsed().as_micros());
                for (x, z) in [(-10, -205), (90, -5), (-410, 190)] {
                    let from = Pose { at: [-1_870 * M, 825 * M], yaw: 0 };
                    let begun = Instant::now();
                    let mut s = Seek::new(g.clone(), make.clone(), from, at(x, z));
                    let mut n = 0;
                    while s.go(8).is_none() {
                        n += 1;
                    }
                    println!("COST {name} tops {tops} to {x}, {z}: {n} slices, {} ms", begun.elapsed().as_millis());
                }
            }
        }
        return;
    }
    for (make, name) in [(bicycle, "bicycle"), (car, "car")] {
        let mut from = Pose { at: at(-410, -405), yaw: 0 };
        while !ground.clear(&make, from) {
            from.at[1] += M / 2;
            assert!(from.at[1] < at(0, 0)[1], "nowhere to stand");
        }
        println!("COST {name} stands at {from:?}");
        for (what, to) in &to {
            let begun = Instant::now();
            let mut s = Seek::new(ground.clone(), make.clone(), from, *to);
            let (mut n, mut most) = (0, 0);
            let found = loop {
                let one = Instant::now();
                let f = s.go(8);
                most = most.max(one.elapsed().as_micros());
                n += 1;
                assert!(begun.elapsed().as_secs() < 120, "{name} to {what}: no end after {n} slices");
                if let Some(f) = f {
                    break f;
                }
            };
            let all = begun.elapsed().as_micros();
            let sure = matches!(found, Found::None(_));
            let said = match found {
                Found::Way(w) => format!("a way of {} poses", w.len()),
                Found::None(p) | Found::Unsure(p) => format!(
                    "{}, nearest {:?}, {:?} m off",
                    if sure { "none" } else { "none in time" },
                    p.map(|p| p.map(|v| v / M)),
                    p.map(|p| ((p[0] - to[0]) as f64 / 1e6).hypot((p[1] - to[1]) as f64 / 1e6).round())
                ),
            };
            println!(
                "COST {name} to {what}: {:.1} ms in {n} slices, the longest {:.1} ms: {said}",
                all as f64 / 1e3,
                most as f64 / 1e3
            );
        }
    }
}
