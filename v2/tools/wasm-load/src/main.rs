//! Prints `replica::load_probe(<input>)` from the native build. v2/tools/ci.sh passes the value to node.mjs and
//! browser.mjs, which load the WASM build and must return the same (K1, #2638).
//!
//! `wasm-load roam <walks>` prints made-up walks of things the world itself moves (#10179) as their nodes' fields hold
//! them, and where the native build reads each to be, over the ends of rounds and through changes: one JSON object a line.
//! roam.mjs reads the same fields with the WASM build.

use replica::encode::{encode, to_hex};
use replica::pose::Vec3;
use replica::roam::{self, Change, Doing, Moved, ONE, Run, TURN, Walk};

const S: i64 = 1_000_000;

fn main() {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some("roam") {
        let walks = args.next().and_then(|a| a.parse().ok()).unwrap_or(200);
        return walks_read(walks);
    }
    let input: u32 = first
        .and_then(|arg| arg.parse().ok())
        .expect("usage: wasm-load <u32 input>");
    println!("{}", replica::load_probe(input));
}

/// The `k`th made-up number from `lo` to `hi` of walk `n`.
fn some(n: i64, k: i64, lo: i64, hi: i64) -> i64 {
    roam::between(roam::mix(8_108, n, k, 0), lo, hi)
}

fn walks_read(walks: i64) {
    let mut reads = 0;
    for n in 0..walks {
        let speed = some(n, 0, 100_000, 700_000);
        let least = some(n, 1, TURN, 5 * S);
        let places = (0..some(n, 2, 1, 8)).map(|k| {
            // One in each square of a grid, so no two are near each other.
            let at = |j| some(n, 100 + 2 * k + j, -900_000, 900_000);
            Vec3::new(
                (k % 3) * 5_000_000 + at(0),
                at(1) / 9,
                (k / 3) * 5_000_000 + at(1),
            )
        });
        let roam = Walk {
            places: places.collect(),
            speed,
            rest: [least, least + some(n, 3, 0, 10 * S)],
            bow: some(n, 4, 0, 300_000),
            seed: roam::seed(roam::mix(2, n, 0, 0)),
        }
        .load()
        .expect("a made-up walk loads");
        let day = some(n, 5, 0, 40_000_000 * S);
        let border = roam.open(day).ends();
        let mut m = Moved { roam, change: None };
        let mut windows = vec![
            (border - 5 * S, 97_003),
            (day, 100_003),
            (border - S, 20_001),
        ];
        if n % 2 == 1 {
            let c = made_way(n, &m, day);
            windows = vec![
                (day, (c.until() - day + 4 * S) / 100),
                (c.until() - S, 20_001),
            ];
            m.change = Some(c);
        }
        let rows: Vec<String> = windows
            .iter()
            .map(|&(from, step)| {
                let read = m.window(from, step, 100);
                reads += read.len();
                let row = |r: &roam::Reading| {
                    let [sx, sz] = r.sees.unwrap_or([0, 0]);
                    let ([fx, fz], doing) = (r.facing, doing(r.doing));
                    let (x, y, z) = (r.at.x, r.at.y, r.at.z);
                    format!(
                        "{x},{y},{z},{fx},{fz},{},{},{doing},{sx},{sz}",
                        r.speed, r.went
                    )
                };
                let rows: Vec<String> = read.iter().map(row).collect();
                format!(
                    r#"{{"from":{from},"step":{step},"rows":[{}]}}"#,
                    rows.join(",")
                )
            })
            .collect();
        let hex = |v| to_hex(&encode(&v).expect("a field encodes"));
        let change = m
            .change
            .as_ref()
            .map_or(String::new(), |c| hex(c.to_value()));
        println!(
            r#"{{"walk":"{}","change":"{change}","windows":[{}]}}"#,
            hex(m.roam.walk().to_value()),
            rows.join(",")
        );
    }
    eprintln!("native: {reads} places of {walks} walks read");
}

fn doing(d: Doing) -> u8 {
    match d {
        Doing::Walks => 0,
        Doing::Turns => 1,
        Doing::Stands => 2,
        Doing::Looks => 3,
        Doing::Hurries => 4,
        Doing::Waits => 5,
    }
}

/// Somebody is in its way at `t`: aside, a wait, and on to the next rest it can catch.
fn made_way(n: i64, m: &Moved, t: i64) -> Change {
    let now = m.at(t);
    let aside = Vec3::new(
        now.at.x + some(n, 10, -900_000, 900_000),
        now.at.y,
        now.at.z + some(n, 11, -900_000, 900_000),
    );
    let run = |to, speed, hurries| Run {
        to,
        speed,
        stay: 0,
        hurries,
        sees: hurries.then_some([-ONE, 0]),
    };
    for rest in m.roam.rests(t) {
        let mut c = Change {
            since: t,
            from: now.at,
            facing: now.facing,
            heads: now.heads,
            glide: now.speed,
            went: now.went,
            runs: vec![
                run(aside, 600_000, true),
                run(rest.at, m.roam.walk().speed, false),
            ],
            last: rest.facing,
        };
        c.runs[0].stay = 2 * S;
        if c.until() < rest.until - TURN {
            c.runs[1].stay = (rest.from - c.until()).max(0);
            return c;
        }
    }
    panic!("no rest to catch in two rounds");
}
