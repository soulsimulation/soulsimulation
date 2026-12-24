//! Trial only: walkers among held loads on an exported map, counted.
mod common;
use common::{humanoid, id, walk};
use replica::ids::Id;
use replica::pose::{Frame, Quat, Vec3};
use sim::host::{Carried, ARM, N5, Runner};
use sim::unstick::Ladder;
use sim::walk::World as _;
use sim::walk::town::Town;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering::Relaxed;

const TICK: i64 = 50_000;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}

fn far(a: [i64; 2], b: [i64; 2]) -> i64 {
    ((a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2)).isqrt()
}

fn one(clients: usize, seed: u64, arm: u8) {
    ARM.store(arm, Relaxed);
    for c in &N5 {
        c.store(0, Relaxed);
    }
    let text = std::fs::read_to_string(std::env::var("EDEN").unwrap()).unwrap();
    let (mut t, nodes): (Town, BTreeMap<String, Id>) =
        common::town_of(import_eden::load(&text).unwrap(), b"souls/n5-count/1");
    let g = nodes["ground"];
    let frame = Frame { node: g, slot: None };
    let place = |t: &Town, who: Id, p: [i64; 2]| {
        t.surfaces[&g].place(who, frame, Vec3::new(p[0], 0, p[1]), Quat::IDENTITY).ok()
    };
    // Where real walkers stood and went when held loads barred them.
    let all: BTreeSet<[i64; 2]> = include_str!("n5_legs.txt")
        .lines()
        .flat_map(|l| {
            let v: Vec<i64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
            [[v[0], v[1]], [v[2], v[3]]]
        })
        .filter(|p| place(&t, id(1), *p).is_some())
        .collect();
    let all: Vec<_> = all.into_iter().collect();
    println!("N5 {} places, arm {arm}", all.len());
    let mut rng = Rng(seed);
    let mut r = Runner::new(TICK);
    let mut l = Ladder::new();
    let mut taken: Vec<[i64; 2]> = Vec::new();
    let (mut loads, mut held) = (Vec::new(), BTreeSet::new());
    let mut n = 1000;
    while loads.len() < clients / 8 {
        let m = all[rng.below(all.len())];
        let d = [[1000, 0], [0, 1000], [707, 707], [707, -707], [924, 383], [383, -924]][rng.below(6)];
        let half = [600, 1000, 1500][rng.below(3)];
        let at = |s: i64| [m[0] + d[0] * s, m[1] + d[1] * s];
        let ends = [at(half + 250), at(-half - 250)];
        let far_off = |p: [i64; 2]| taken.iter().all(|q| far(p, *q) > 900_000);
        let (Some(a), Some(b)) = (place(&t, id(n), ends[0]), place(&t, id(n + 1), ends[1])) else { continue };
        if !ends.iter().all(|p| far_off(*p)) || !far_off(m) {
            continue;
        }
        let y = a.pose.position.y.max(b.pose.position.y);
        let w = [-d[1] * 45, d[0] * 45];
        let mut load = Carried::new(id(5000 + n), g, (at(half), at(-half)), 45_000, y + 900_000, Vec3::ZERO, vec![id(n), id(n + 1)]);
        let c = |s: i64, k: i64| [at(s)[0] + w[0] * k, at(s)[1] + w[1] * k];
        load.outline = Some(([c(-half, 1), c(-half, -1), c(half, -1), c(half, 1)], [y + 800_000, y + 1_000_000]));
        loads.push(load);
        taken.extend([ends[0], ends[1], m]);
        for body in [a, b] {
            held.insert(body.id);
            r.staying.insert(body.id);
            r.add_body(humanoid(), body).unwrap();
        }
        n += 2;
    }
    println!("N5 {} loads held", loads.len());
    r.crews(held.clone());
    r.holders(held);
    r.carrying(loads);
    let walkers: Vec<Id> = (1..).map(id).take(clients - 2 * (clients / 8)).collect();
    let mut at = BTreeMap::new();
    for &w in &walkers {
        loop {
            let p = all[rng.below(all.len())];
            let p = [p[0] + rng.below(4_000_000) as i64 - 2_000_000, p[1] + rng.below(4_000_000) as i64 - 2_000_000];
            if taken.iter().all(|q| far(p, *q) > 900_000)
                && let Some(b) = place(&t, w, p)
                && t.plan(&b, g, Vec3::new(all[0][0], 0, all[0][1])).is_ok()
            {
                r.add_body(humanoid(), b).unwrap();
                taken.push(p);
                break;
            }
        }
        // Its own goals, the same in both ways however long a walk takes.
        at.insert(w, (Rng(seed ^ (w.counter() << 20)), 0i64, 0i64));
    }
    let (mut arrived, mut times, mut ends, mut refused) = (0, Vec::new(), BTreeMap::<String, u32>::new(), 0);
    let (mut order, mut late, mut busy) = (100_000, 0, BTreeSet::new());
    let ticks: i64 = 1200;
    let whole = std::time::Instant::now();
    for now in 0..ticks {
        for &w in &walkers {
            let (rng, since, again) = at.get_mut(&w).unwrap();
            if r.running(w) || now < *again {
                continue;
            }
            if busy.remove(&w) {
                let how = r.ended.get(&w).map_or("nothing said".into(), |(_, p)| format!("{p:?}"));
                if how == "Done" {
                    arrived += 1;
                    times.push(now - *since);
                }
                *ends.entry(how).or_default() += 1;
            }
            let goal = all[rng.below(all.len())];
            let body = *r.controller.body(w).unwrap();
            let goal = Vec3::new(goal[0], 0, goal[1]);
            match walk(&mut r, &mut t, body, 1_400_000, g, goal) {
                Ok(legs) => {
                    order += 1;
                    l.add(w, id(order), 1_400_000, g, goal, legs);
                    *since = now;
                    busy.insert(w);
                }
                Err(_) => {
                    refused += 1;
                    *again = now + 40;
                }
            }
        }
        if now % 200 == 0 {
            println!("N5 step {now} after {} s", whole.elapsed().as_secs());
        }
        let begun = std::time::Instant::now();
        l.step(&mut r, &mut t).unwrap();
        late += i64::from(begun.elapsed().as_millis() >= 50);
    }
    times.sort_unstable();
    let q = |p: usize| times.get(times.len() * p / 100).map_or(0.0, |v| *v as f64 / 20.0);
    let mut rungs = BTreeMap::<String, u32>::new();
    for rec in &l.log {
        let name = match &rec.rung {
            sim::unstick::Rung::Ended { name, .. } => format!("ended {name}"),
            x => x.name().to_owned(),
        };
        *rungs.entry(name).or_default() += 1;
    }
    let c: Vec<i64> = N5.iter().map(|v| v.load(Relaxed)).collect();
    println!("N5 took {} s", whole.elapsed().as_secs());
    println!(
        "N5 {clients} bodies, seed {seed}, {}: searches {} (with a way {}), legs asked {} (with ground {}); arrived {arrived}, s p50 {} p95 {} most {}; ends {ends:?}; no plan {refused}; ladder {rungs:?}; {} looks, body-seconds in a body {}, in a load {}, off the ground {}, standing 10 s with an order {}; late steps {late} of {ticks}; ms in the asked rule {}; beside (ways, legs, ms, same as the walk, only here) {:?}",
        ["the walk", "main", "the proof mended", "all three asked, the walk's taken"][usize::from(arm)],
        c[0], c[1], c[2], c[3], q(50), q(95), q(100.min(99)), c[4], c[5], c[6], c[7], c[8], c[9] / 1_000_000,
        (0..3).map(|k| (c[10 + 5 * k], c[11 + 5 * k], c[12 + 5 * k] / 1_000_000, c[13 + 5 * k], c[14 + 5 * k])).collect::<Vec<_>>()
    );
}

#[test]
fn n5_counts() {
    let clients: usize = std::env::var("CLIENTS").unwrap().parse().unwrap();
    let beside = std::env::var("BESIDE").is_ok_and(|b| b == "1");
    let pure = vec![(1, 0), (1, 2), (1, 1), (2, 0), (2, 2), (2, 1)];
    for (seed, arm) in if beside { vec![(1, 3), (2, 3)] } else { pure } {
        {
            one(clients, seed, arm);
        }
    }
}
