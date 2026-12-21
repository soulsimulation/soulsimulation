//! TRIAL ONLY (#6034): what the load's own outline changes in the carry's sweep, how much it costs, and whether it ever
//! passes material through a box. The reference is computed apart from the code under test, in floating point.
use replica::pose::{Quat, Vec3};
use replica::rules::json::parse;
use sim::activity::carry::{Fixed, Load, OWN_ASKED, Quad, way_by};
use std::sync::atomic::Ordering::Relaxed;

const M: i64 = 1_000_000;

fn load(kind: &str, askew_mdeg: i64) -> Load {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction")
        .join(kind);
    let mut l = Load::of(&parse(&std::fs::read_to_string(root).unwrap()).unwrap()).unwrap();
    l.turn = Quat::from_yaw_mdeg(askew_mdeg)
        .unwrap()
        .then(l.turn)
        .unwrap();
    l
}

struct Rng(u64);
impl Rng {
    fn next(&mut self, lo: i64, hi: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        lo + (self.0 % (hi - lo) as u64) as i64
    }
}

type Ends = ([i64; 2], [i64; 2]);

/// The eight corners' hull on the plan, as a rectangle, from the load's half extents and its turns alone.
fn material(l: &Load, e: Ends) -> [[f64; 2]; 4] {
    let c = [
        (e.0[0] + e.1[0]) as f64 / 2.0,
        (e.0[1] + e.1[1]) as f64 / 2.0,
    ];
    let d = [(e.0[0] - e.1[0]) as f64, (e.0[1] - e.1[1]) as f64];
    let n = d[0].hypot(d[1]);
    let u = [d[0] / n, d[1] / n];
    // The load's x and z sides in its carriers' frame (x along their line, z across it).
    let side = |v: Vec3| {
        let r = l.turn.rotate(v).unwrap();
        let (x, z) = (r.x as f64, r.z as f64);
        [u[0] * x - u[1] * z, u[1] * x + u[0] * z]
    };
    let (a, b) = (
        side(Vec3::new(l.half.x, 0, 0)),
        side(Vec3::new(0, 0, l.half.z)),
    );
    [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)]
        .map(|(s, t)| [c[0] + s * a[0] + t * b[0], c[1] + s * a[1] + t * b[1]])
}

/// How deep two rectangles overlap, µm; 0 or less when apart.
fn deep(a: &[[f64; 2]; 4], b: &Quad) -> f64 {
    let b = b.map(|p| [p[0] as f64, p[1] as f64]);
    let mut least = f64::MAX;
    for q in [a, &b] {
        for i in 0..2 {
            let (p, r) = (q[i], q[i + 1]);
            let ax = [p[1] - r[1], r[0] - p[0]];
            let l = ax[0].hypot(ax[1]);
            let span = |s: &[[f64; 2]; 4]| {
                s.iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| {
                    let d = (ax[0] * v[0] + ax[1] * v[1]) / l;
                    (lo.min(d), hi.max(d))
                })
            };
            let ((a0, a1), (b0, b1)) = (span(a), span(&b));
            least = least.min(a1.min(b1) - a0.max(b0));
        }
    }
    least
}

fn line(f: &mut Rng, half: i64, from: Option<Ends>) -> Ends {
    let (c, a) = match from {
        None => (
            [f.next(-3 * M, 3 * M), f.next(-3 * M, 3 * M)],
            f.next(0, 360_000) as f64,
        ),
        Some(e) => {
            let d = [(e.0[0] - e.1[0]) as f64, (e.0[1] - e.1[1]) as f64];
            let r = 400_000;
            (
                [
                    (e.0[0] + e.1[0]) / 2 + f.next(-r, r),
                    (e.0[1] + e.1[1]) / 2 + f.next(-r, r),
                ],
                d[1].atan2(d[0]).to_degrees() * 1000.0 + f.next(-30_000, 30_000) as f64,
            )
        }
    };
    let (s, k) = (a / 1000.0).to_radians().sin_cos();
    let d = [(k * half as f64) as i64, (s * half as f64) as i64];
    ([c[0] + d[0], c[1] + d[1]], [c[0] - d[0], c[1] - d[1]])
}

#[test]
fn t6034_own_outline_never_passes_material_through_a_box() {
    for kind in [
        "two_by_four.json",
        "deck_beam.json",
        "plywood_sheet.json",
        "rack_upright_12ft.json",
    ] {
        for askew in [0i64, 90_000, 10_000, 25_000, 45_000, 70_000] {
            let l = load(kind, askew);
            let [b, f] = l.places();
            let half = (f - b) / 2;
            let mut rng = Rng(0x9e37_79b9 ^ (askew as u64 + 1));
            let (mut was, mut now, mut both, mut wrong) = (0, 0, 0, 0);
            let (mut old_deep, mut new_deep) = (0f64, 0f64);
            for _ in 0..4_000 {
                let boxes: Vec<Quad> = (0..6)
                    .map(|_| {
                        let (x, z) = (rng.next(-4 * M, 4 * M), rng.next(-4 * M, 4 * M));
                        let (w, d) = (rng.next(40_000, 600_000), rng.next(40_000, 600_000));
                        [[x, z], [x + w, z], [x + w, z + d], [x, z + d]]
                    })
                    .collect();
                let fixed = Fixed::new(boxes.clone());
                let from = line(&mut rng, half, None);
                let to = line(&mut rng, half, Some(from));
                let old = way_by(&fixed, &l, from, to, &[], false).is_ok();
                let new = way_by(&fixed, &l, from, to, &[], true).is_ok();
                was += i32::from(old);
                now += i32::from(new);
                both += i32::from(old && new);
                if askew % 90_000 == 0 {
                    assert_eq!(old, new, "{kind} {askew}: a load that lies square");
                }
                // Every 2 mm of the way or finer, apart from where the code samples; the start is not the step's.
                let mut worst = f64::MIN;
                for k in 1..=400i64 {
                    let at = |a: [i64; 2], b: [i64; 2]| {
                        [
                            a[0] + (b[0] - a[0]) * k / 400,
                            a[1] + (b[1] - a[1]) * k / 400,
                        ]
                    };
                    let m = material(&l, (at(from.0, to.0), at(from.1, to.1)));
                    worst = boxes.iter().map(|q| deep(&m, q)).fold(worst, f64::max);
                }
                if old {
                    old_deep = old_deep.max(worst);
                }
                if new {
                    new_deep = new_deep.max(worst);
                    wrong += i32::from(worst > 30_000.0);
                }
            }
            println!(
                "T6034S {kind} askew {} deg: of 4000 steps the bounds pass {was}, the own outline {now}, both {both}; \
                 deepest between samples: bounds {:.1} mm, own {:.1} mm, over 30 mm {wrong}",
                askew / 1000,
                old_deep / 1000.0,
                new_deep / 1000.0
            );
            assert_eq!(both, was, "nothing the bounds pass is refused");
        }
    }
}

#[test]
fn t6034_cost_of_a_tick() {
    let posts: Vec<Quad> = (0..900)
        .map(|k| {
            let (x, z) = ((k % 30) * 1_500_000, (k / 30) * 1_500_000);
            [
                [x, z],
                [x + 100_000, z],
                [x + 100_000, z + 100_000],
                [x, z + 100_000],
            ]
        })
        .collect();
    let fixed = Fixed::new(posts);
    for askew in [0i64, 25_000] {
        let l = load("two_by_four.json", askew);
        let [b, f] = l.places();
        let h = (f - b) / 2;
        // 70 mm a tick, from places where the load's own outline is clear.
        for own in [false, true] {
            let mut rng = Rng(77);
            let mut steps = Vec::new();
            while steps.len() < 2_000 {
                let from = line(&mut rng, h, None);
                let o = 20 * M;
                let from = (
                    [from.0[0] + o, from.0[1] + o],
                    [from.1[0] + o, from.1[1] + o],
                );
                let to = (
                    [from.0[0] + 70_000, from.0[1]],
                    [from.1[0] + 70_000, from.1[1]],
                );
                if way_by(&fixed, &l, from, to, &[], true).is_ok() {
                    steps.push((from, to));
                }
            }
            let a = OWN_ASKED.load(Relaxed);
            let t = std::time::Instant::now();
            let mut ok = 0;
            for _ in 0..20 {
                for &(from, to) in &steps {
                    ok += i32::from(way_by(&fixed, &l, from, to, &[], own).is_ok());
                }
            }
            let took = t.elapsed();
            println!(
                "T6034C askew {} deg, own {own}: {:.2} us a tick, {:.2} own outlines a tick, {ok} of 40000 pass",
                askew / 1000,
                took.as_secs_f64() * 1e6 / 40_000.0,
                (OWN_ASKED.load(Relaxed) - a) as f64 / 40_000.0
            );
        }
    }
}
