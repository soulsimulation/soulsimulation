/// Trial only: ways between the rails past two who lie, chosen by a fixed seed; those that do not arrive are printed.
#[test]
fn n23_search_two_lying() {
    let ways = 40_000_u64;
    std::thread::scope(|s| {
        for part in 0..4_u64 {
            s.spawn(move || {
                let things = [boxes("rails", [0, 0], [900, 1550], 2000, RAILS)];
                for i in (part..ways).step_by(4) {
                    let mut x = (i + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                    let mut pick = |lo: i64, hi: i64| {
                        x ^= x >> 30;
                        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
                        x ^= x >> 27;
                        x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
                        x ^= x >> 31;
                        lo + (x % u64::try_from(hi - lo + 1).unwrap()) as i64
                    };
                    let from = [pick(-400, 400), -1833];
                    let at = [pick(-500, 500), pick(-900, 700)];
                    let turned = pick(0, 179);
                    let beyond = ([pick(-700, 700), at[1] + pick(700, 2200)], pick(0, 179));
                    let goal = [pick(-400, 400), 3600];
                    let height = 2000;
                    let r = std::panic::catch_unwind(|| {
                        Past { things: &things, height, at, turned, beyond: Some(beyond), lying: true }.goes(from, &[goal])
                    });
                    match r {
                        Ok(w) => println!("WAY {i} {} {} {} {from:?} {at:?} {turned} {beyond:?} {goal:?}", w.there, w.ticks, w.under),
                        Err(_) => println!("WAY {i} unplaced"),
                    }
                }
            });
        }
    });
}
