//! Trial only.
mod common;
use common::id;
use replica::pose::{Frame, Quat, Vec3};
use sim::ground::scene::WHY;
use std::collections::BTreeMap;

#[test]
fn n5_why_the_chord_says_no() {
    let text = std::fs::read_to_string(std::env::var("EDEN").unwrap()).unwrap();
    let (t, nodes) = common::town_of(import_eden::load(&text).unwrap(), b"souls/n5-chord/1");
    let g = nodes["ground"];
    let s = &t.surfaces[&g];
    let frame = Frame { node: g, slot: None };
    let (mut asked, mut both, mut only_new, mut only_old) = (0, 0, 0, 0);
    let mut why: BTreeMap<String, (u32, Vec<String>)> = BTreeMap::new();
    for l in include_str!("n5_legs.txt").lines() {
        let v: Vec<i64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
        let Ok(b) = s.place(id(1), frame, Vec3::new(v[0], 0, v[1]), Quat::IDENTITY) else { continue };
        let p = b.pose.position;
        let mut ends = vec![[v[2], v[3]]];
        for (c, n) in [(1000, 0), (707, 707), (0, 1000), (-707, 707), (-1000, 0), (-707, -707), (0, -1000), (707, -707), (924, 383), (-383, 924)] {
            for r in [1_111, 2_345, 5_678, 11_123] {
                ends.push([p.x + c * r, p.z + n * r]);
            }
        }
        for e in ends {
            asked += 1;
            WHY.take();
            let old = s.check_level_chord(&b, Vec3::new(e[0], p.y, e[1])).is_ok();
            let w = WHY.take();
            let new = s.leads_to(&b, e);
            match (old, new) {
                (true, true) => both += 1,
                (true, false) => only_old += 1,
                (false, false) => {}
                (false, true) => {
                    only_new += 1;
                    let level = (0..=50).all(|k| {
                        let q = Vec3::new(p.x + (e[0] - p.x) * k / 50, 0, p.z + (e[1] - p.z) * k / 50);
                        s.place(id(2), frame, q, Quat::IDENTITY).is_ok_and(|c| c.pose.position.y == p.y)
                    });
                    let first = w.first().cloned().unwrap_or_else(|| "nothing said".into());
                    let kind = format!("{} | level at 51 looks: {level}", first.split([':', ';']).next().unwrap().split(char::is_numeric).next().unwrap());
                    let r = why.entry(kind).or_default();
                    r.0 += 1;
                    if r.1.len() < 12 && r.0 % 7 == 1 {
                        r.1.push(format!("from {:?} y {} to {e:?}: {}", [p.x, p.z], p.y, w.join(" || ")));
                    }
                }
            }
        }
    }
    println!("N5 legs {asked}: both say yes {both}, only the walk {only_new}, only the chord {only_old}");
    for (k, (n, l)) in why {
        println!("N5 {n} x {k}");
        for x in l {
            println!("N5    {x}");
        }
    }
}
