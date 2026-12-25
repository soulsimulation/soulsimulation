
#[cfg(test)]
mod rdt_left {
    use super::*;
    const TICK: Micros = 50_000;
    const SPEED: i64 = 1_400_000;

    /// One walk on one leg, straight at its end: from `a` m before it, freely to `d1` m, held there 3 s, routed over a link
    /// and back to the same leg at `r1` m after `away` s, freely to `d2`, held 3 s, routed over a link again, back at `r2`,
    /// and then freely all the way. On which stretch and how far from the end (mm) the order ends, if it does; `keeps`: as
    /// the head does it, else with a fresh clock at each return.
    fn walk(a: i64, d1: i64, r1: i64, d2: i64, r2: i64, away: i64, keeps: bool) -> Option<(i64, i64)> {
        let end = [0, 0];
        let mut now = 0;
        let mut c = Clock::new(0, now);
        let stops = [(a, d1), (r1, d2), (r2, 0)];
        for (k, (from, to)) in stops.into_iter().enumerate() {
            if k > 0 {
                now += away * 1_000_000;
                let here = [from * 1_000_000, 0];
                let old = c;
                c = if keeps { old.back(0, now, here) } else { Clock::new(0, now) };
            }
            let mut x = from * 1_000_000;
            let mut held = 0;
            loop {
                if x > to * 1_000_000 { x = (x - 70_000).max(to * 1_000_000); } else if to == 0 { return None; } else { held += TICK; }
                let here = [x, 0];
                c.seen(now, here, Some(end), end);
                if now - c.at >= SECOND {
                    c.second(now, here, SPEED);
                    if c.idle == 0 { c.rung = 0; }
                }
                if c.idle >= END { return Some((k as i64, x / 1000)); }
                now += TICK;
                if held >= 3_000_000 && c.idle >= REROUTE && c.rung < 1 { c.rung = 1; break; }
                if held >= 20_000_000 { return Some((k as i64, x / 1000)); }
            }
        }
        None
    }

    #[test]
    fn rdt_left_clock() {
        for away in [5, 15, 40, 90] {
            for (a, d1, r1, d2, r2) in [(60, 40, 45, 20, 25), (60, 40, 45, 20, 30), (60, 40, 45, 20, 35), (60, 40, 45, 20, 38), (60, 40, 45, 20, 40), (60, 40, 45, 20, 50), (40, 30, 35, 5, 25)] {
                println!("RDT L away {away} s, held at {d1} m, back at {r1}, held at {d2}, back at {r2}: head {:?}, a fresh clock {:?}",
                    walk(a, d1, r1, d2, r2, away, true), walk(a, d1, r1, d2, r2, away, false));
            }
        }
    }
}
