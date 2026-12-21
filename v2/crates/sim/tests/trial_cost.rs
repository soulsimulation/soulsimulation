//! TRIAL BRANCH ONLY. #6034: a crew's way with room for its load ([`sim::activity::carry::room`]): the joist of #9202 beside its bay's
//! post, both ways of proving that there is none, a body that stands still, and a load that is no rack part.

use replica::rules::json::parse;
use sim::activity::carry::room::{
    Ask, BUDGET, Standing, Stop, led, room_way, stopped_by, walk_clear,
};
use sim::activity::carry::turn::Ends;
use sim::activity::carry::{Fixed, Load, Quad, way};

const MM: i64 = 1000;

fn load(kind: &str) -> Load {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction")
        .join(kind);
    Load::of(&parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap()
}

fn ends(front: [i64; 2], back: [i64; 2]) -> Ends {
    (front.map(|v| v * MM), back.map(|v| v * MM))
}

/// A crew of two at `from` with `load` between them, sent to `to`.
fn ask(load: Load, (from, to): (Ends, Ends)) -> Ask {
    let d = [from.0[0] - from.1[0], from.0[1] - from.1[1]].map(|v| v as f64);
    Ask {
        load,
        span: d[0].hypot(d[1]) as i64,
        held: None,
        sides: Vec::new(),
        radius: 280 * MM,
        from,
        to,
        began: None,
        standing: Vec::new(),
        seated: Vec::new(),
        ahead: 140 * MM,
        pace: 1_400_000,
    }
}

fn rect(x0: i64, z0: i64, x1: i64, z1: i64) -> Quad {
    [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(|p| p.map(|v| v * MM))
}

/// The bay of #9202 as the crew of its first joist met it: two uprights, each two posts and the plane between them,
/// and the beams between the uprights at both levels (measured on a served world, 21 Dec).
fn bay() -> Fixed {
    let mut quads = Vec::new();
    let mut heights = Vec::new();
    for z in [-22590, -25486] {
        for x in [64390, 65534] {
            quads.push(rect(x, z, x + 76, z + 76));
            heights.push([0, 3_658 * MM]);
        }
        quads.push(rect(64466, z + 19, 65534, z + 57));
        heights.push([0, 3_658 * MM]);
    }
    for x in [64403, 65547] {
        for [lo, hi] in [[500, 602], [1800, 1902]] {
            quads.push(rect(x, -25371, x + 50, -22629));
            heights.push([lo * MM, hi * MM]);
        }
    }
    Fixed::with_heights(quads, heights)
}

/// Every walk of `way` is clear as a step asks it, in pieces of 50 mm.
fn walked(fixed: &Fixed, load: &Load, way_: &[Ends]) {
    for w in way_.windows(2) {
        let poses = led(w[0], w[1], 100).expect("less than a quarter turn");
        for p in poses.windows(2) {
            way(fixed, load, p[0], p[1], &[]).unwrap_or_else(|r| panic!("{w:?}: {}", r.detail));
        }
    }
}

#[test]
fn cost() {
    use std::time::Instant;
    let two = load("two_by_four.json");
    let mut quads = bay().quads.clone();
    let mut heights = bay().heights.clone();
    // A full ground: 5,000 more boxes about it, none on the way.
    for k in 0..5_000i64 {
        let (x, z) = (k % 100 * 1_500 - 75_000, k / 100 * 1_500 + 5_000);
        quads.push(rect(x, z, x + 100, z + 100));
        heights.push([0, 2_000 * MM]);
    }
    let fixed = Fixed::with_heights(quads, heights);
    let row = |name: &str, n: u32, f: &mut dyn FnMut()| {
        let mut all: Vec<u128> = (0..n)
            .map(|_| {
                let t = Instant::now();
                f();
                t.elapsed().as_micros()
            })
            .collect();
        all.sort();
        println!(
            "COST {name}: median {} us, worst {} us, {n} runs",
            all[all.len() / 2],
            all[all.len() - 1]
        );
    };
    let from = ends([66082, -21895], [63918, -21895]);
    let to = ends([68451, -25172], [66287, -25172]);
    let a = ask(two, (from, to));
    row("copy of the ground's 5,000 boxes", 50, &mut || {
        std::hint::black_box(fixed.clone());
    });
    row("one walk checked, blocked", 200, &mut || {
        std::hint::black_box(walk_clear(&a, &fixed));
    });
    let open = ask(two, (from, ends([66082, -11895], [63918, -11895])));
    row("one walk of 10 m checked, clear", 200, &mut || {
        assert!(walk_clear(&open, &fixed));
    });
    let mut held = open.clone();
    held.standing = vec![sim::activity::carry::room::Standing {
        at: [70_000 * MM, -17_000 * MM],
        load: 280 * MM,
        carrier: 560 * MM,
    }];
    row("the same with a holder about it", 200, &mut || {
        assert!(walk_clear(&held, &fixed));
    });
    let mut by = a.clone();
    by.standing = held.standing.clone();
    by.standing[0].at = [67_600 * MM, -20_500 * MM];
    row("the joist's way searched past a holder", 20, &mut || {
        let _ = std::hint::black_box(room_way(&by, &fixed, BUDGET));
    });
    row("the joist's way searched", 50, &mut || {
        room_way(&a, &fixed, BUDGET).unwrap();
    });
    let ring = |r: i64| {
        Fixed::new(vec![
            rect(-r, -r, r, 100 - r),
            rect(-r, r - 100, r, r),
            rect(-r, -r, 100 - r, r),
            rect(r - 100, -r, r, r),
        ])
    };
    for r in [1_500, 2_500, 4_000, 8_000] {
        let far = ask(
            two,
            (
                ends([1082, 0], [-1082, 0]),
                ends([1082, 12_000], [-1082, 12_000]),
            ),
        );
        let yard = ring(r);
        let said = room_way(&far, &yard, BUDGET).unwrap_err();
        row(
            &format!("no way out of a yard {} mm wide ({})", 2 * r, said.name),
            5,
            &mut || {
                room_way(&far, &yard, BUDGET).unwrap_err();
            },
        );
    }
}
