//! lane5, a trial, never lands: lone walks over Eden's open ground, each walked to its end: how far, and whether it arrived.
mod common;
use common::{arrived, dist, id, town_of};
use replica::pose::{Frame, Quat, Vec3};
use sim::host::Runner;
use sim::spots::Target;

#[test]
fn walks() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let (mut t, _) = town_of(import_eden::load(&text).unwrap(), b"souls/zz-walks/1");
    let g = t.ground;
    let mut x: u64 = 88_172_645_463_325_252;
    let mut next = |span: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % (2 * span) as u64) as i64 - span
    };
    let frame = Frame { node: g, slot: None };
    let (mut n, mut all, mut there) = (0, 0i64, 0);
    while n < 1_000 {
        let a = Vec3::new(next(110_000_000), 0, next(110_000_000));
        let b = Vec3::new(a.x + next(70_000_000), 0, a.z + next(70_000_000));
        let s = &t.surfaces[&g];
        let (Ok(body), Ok(_)) = (
            s.place(id(1), frame, a, Quat::IDENTITY),
            s.place(id(2), frame, b, Quat::IDENTITY),
        ) else {
            continue;
        };
        if t.view().plan(&body, g, b).is_err() {
            continue;
        }
        n += 1;
        let mut r = Runner::new(50_000);
        if common::send(&mut r, body, 1_400_000, Target::new(g, b), id(9_001)).is_err() {
            println!("walk {n} not-sent");
            continue;
        }
        let (mut was, mut len, mut ticks, mut node) = (a, 0i64, 0, g);
        while !r.runs.is_empty() && ticks < 8_000 {
            r.tick(&mut t).expect("a tick");
            ticks += 1;
            let b = r.controller.body(id(1)).unwrap();
            let (on, p) = (sim::walk::node_of(b), b.pose.position);
            if on == node {
                len += dist(was, p);
            }
            (was, node) = (p, on);
        }
        let ok = arrived(&r, id(1)).is_some();
        all += len;
        there += i32::from(ok);
        println!("walk {n} {ok} {} {:?} {:?}", len / 1000, [a.x / 1000, a.z / 1000], [b.x / 1000, b.z / 1000]);
    }
    println!("walks {n} arrived {there} in all {} m", all / 1_000_000);
}
