//! Trial only (NEXT5 164): how often a turn's steps and a step aside are refused on Eden's level ground for lack of digits.
mod common;
use common::id;
use replica::pose::{Frame, Quat, Vec3};
use sim::ground::scene::NOFIT;

#[test]
fn n2_turns_on_edens_ground() {
    let text = std::fs::read_to_string(std::env::var("EDEN").unwrap()).unwrap();
    let (t, nodes) = common::town_of(import_eden::load(&text).unwrap(), b"souls/n2-turns/1");
    let g = nodes["ground"];
    let s = &t.surfaces[&g];
    let frame = Frame { node: g, slot: None };
    let mut seed = 0x164_u64;
    let mut n = |most: i64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        i64::try_from(seed >> 1).unwrap() % (2 * most + 1) - most
    };
    // The whole of the open ground near the middle, and the ground a rack bay is built on in the served tests.
    for (name, mid, wide) in [("round the middle, 80 m", [0, 0], 80_000_000), ("round (65, -24), 15 m", [65_000_000, -24_000_000], 15_000_000)] {
        // One step of a carrier on its way round the load: 45 mm; a quarter turn, 1.25 m from the middle: 44 of them.
        let (mut steps, mut said_no, mut nofit) = (0u32, 0u32, 0u32);
        let (mut turns, mut turns_no, mut turns_nofit, mut truly) = (0u32, 0u32, 0u32, 0u32);
        for _ in 0..4_000 {
            let c = [mid[0] + n(wide), mid[1] + n(wide)];
            let a0 = n(3_141_592) as f64 / 1e6;
            let at = |k: i64| {
                let a = a0 + k as f64 * std::f64::consts::FRAC_PI_2 / 44.0;
                Vec3::new(c[0] + (1_250_000.0 * a.cos()) as i64, 0, c[1] + (1_250_000.0 * a.sin()) as i64)
            };
            let bodies: Vec<_> = (0..=44).map(|k| s.place(id(1), frame, at(k), Quat::IDENTITY)).collect();
            let Ok(first) = &bodies[0] else { continue };
            let y = first.pose.position.y;
            // A turn over ground that is level all along: every place has one height.
            if !bodies.iter().all(|b| b.as_ref().is_ok_and(|b| b.pose.position.y == y)) {
                continue;
            }
            turns += 1;
            let (mut any, mut only_digits) = (false, true);
            for w in bodies.windows(2) {
                let (a, b) = (w[0].as_ref().unwrap(), w[1].as_ref().unwrap());
                steps += 1;
                if s.check_level_chord(a, b.pose.position).is_err() {
                    said_no += 1;
                    any = true;
                    if NOFIT.get() { nofit += 1 } else { only_digits = false }
                }
            }
            turns_no += u32::from(any);
            turns_nofit += u32::from(any && only_digits);
            truly += u32::from(any && !only_digits);
        }
        println!("N2 {name}: quarter turns over level ground {turns}; refused {turns_no}: only for digits {turns_nofit}, also for another reason {truly}; steps {steps}, no {said_no}, of them for digits {nofit}");
        for long in [500_000i64, 1_000_000, 2_000_000, 4_000_000] {
            let (mut legs, mut no, mut digits, mut uneven, mut wrong) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for _ in 0..8_000 {
                let from = Vec3::new(mid[0] + n(wide), 0, mid[1] + n(wide));
                let a = n(3_141_592) as f64 / 1e6;
                let to = Vec3::new(from.x + (long as f64 * a.cos()) as i64, 0, from.z + (long as f64 * a.sin()) as i64);
                let Ok(b) = s.place(id(1), frame, from, Quat::IDENTITY) else { continue };
                let p = b.pose.position;
                let level = (1..=40).all(|k| {
                    let q = Vec3::new(p.x + (to.x - p.x) * k / 40, 0, p.z + (to.z - p.z) * k / 40);
                    s.place(id(2), frame, q, Quat::IDENTITY).is_ok_and(|c| c.pose.position.y == p.y)
                });
                if !level {
                    uneven += 1;
                    if s.check_level_chord(&b, Vec3::new(to.x, p.y, to.z)).is_ok() {
                        wrong += 1;
                        println!("N2 CALLED LEVEL, IS NOT: from {p:?} to {to:?}");
                    }
                    continue;
                }
                legs += 1;
                if s.check_level_chord(&b, Vec3::new(to.x, p.y, to.z)).is_err() {
                    no += 1;
                    digits += u32::from(NOFIT.get());
                }
            }
            println!("N2 {name}: legs of {long} um over level ground {legs}; no {no}, of them for digits {digits}; over uneven ground {uneven}, called level {wrong}");
        }
    }
}
