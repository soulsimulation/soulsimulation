//! #6034: a load held askew is judged on its way by its own outline, not by the wider box about it.
use replica::pose::{Quat, Vec3};
use replica::rules::json::parse;
use sim::activity::carry::{Carry, Fixed, Load, Quad, SWEEP_STEP, outline, outline_at, way};

const M: i64 = 1_000_000;
type Ends = ([i64; 2], [i64; 2]);

fn load(kind: &str, askew_mdeg: i64) -> Load {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/");
    let entry = std::fs::read_to_string(format!("{root}{kind}.json")).unwrap();
    let mut l = Load::of(&parse(&entry).unwrap()).unwrap();
    let askew = Quat::from_yaw_mdeg(askew_mdeg).unwrap();
    l.turn = askew.then(l.turn).unwrap();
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

/// `k` of `n` of the way from `a` to `b`.
fn on((a, b): (Ends, Ends), k: i64, n: i64) -> Ends {
    let at = |p: [i64; 2], q: [i64; 2]| [0, 1].map(|i| p[i] + (q[i] - p[i]) * k / n);
    (at(a.0, b.0), at(a.1, b.1))
}

/// The ends of a crew about `c`, `half` either side of it, facing `mdeg`.
fn ends(c: [i64; 2], half: i64, mdeg: i64) -> Ends {
    let v = Quat::from_yaw_mdeg(mdeg).unwrap();
    let v = v.rotate(Vec3::new(half, 0, 0)).unwrap();
    ([c[0] + v.x, c[1] + v.z], [c[0] - v.x, c[1] - v.z])
}

/// The load's own outline there, the one a pose of it is drawn and rested by.
fn own(l: &Load, e: Ends) -> Quad {
    let [f, b] = [e.0, e.1].map(|p| Vec3::new(p[0], 0, p[1]));
    let node = Carry::pose_at(f, b, l.carried).unwrap();
    outline_at(l, node, 0).unwrap().0
}

/// How deep two rectangles overlap, um; 0 or less when apart.
fn deep(a: &Quad, b: &Quad) -> i64 {
    let mut least = f64::MAX;
    for q in [a, b] {
        for i in 0..2 {
            let ax = [q[i][1] - q[i + 1][1], q[i + 1][0] - q[i][0]].map(|v| v as f64);
            let along = |s: &Quad| {
                let d = s.map(|v| (ax[0] * v[0] as f64 + ax[1] * v[1] as f64) / ax[0].hypot(ax[1]));
                (
                    d.iter().copied().fold(f64::MAX, f64::min),
                    d.iter().copied().fold(f64::MIN, f64::max),
                )
            };
            let ((a0, a1), (b0, b1)) = (along(a), along(b));
            least = least.min(a1.min(b1) - a0.max(b0));
        }
    }
    least as i64
}

/// Six boxes about the middle, and `n` steps among them, each as far as `far` and turned as far as `turn`: for each step
/// whether the bounds as the load is held are clear at every sample, whether [`way`] is, and the deepest its material is
/// in a box at a hundred poses of it.
fn steps(l: &Load, n: usize, far: i64, turn: i64) -> Vec<(bool, bool, i64)> {
    let mut rng = Rng(0x9e37_79b9);
    let [b, f] = l.places();
    let (half, plan) = ((f - b) / 2, l.as_held().unwrap().0);
    let mut out = Vec::new();
    for _ in 0..n {
        let mut at = |r: i64| [rng.next(-r, r), rng.next(-r, r)];
        let boxes: Vec<Quad> = (0..6)
            .map(|_| {
                let ([x, z], [w, d]) = (at(4 * M), at(280_000).map(|v| v + 320_000));
                [[x, z], [x + w, z], [x + w, z + d], [x, z + d]]
            })
            .collect();
        let (c, d) = (at(3 * M), at(far));
        let yaw = rng.next(0, 360_000);
        let from = ends(c, half, yaw);
        let to = ends(
            [c[0] + d[0], c[1] + d[1]],
            half,
            yaw + rng.next(-turn, turn),
        );
        let fixed = Fixed::new(boxes.clone());
        let moved =
            |p: [i64; 2], q: [i64; 2]| ((q[0] - p[0]).pow(2) + (q[1] - p[1]).pow(2)).isqrt();
        let k = moved(from.0, to.0).max(moved(from.1, to.1)) / SWEEP_STEP + 1;
        let bounds = (1..=k).all(|i| {
            let e = on((from, to), i, k);
            let q = outline(e.0, e.1, &plan);
            boxes.iter().all(|b| !sim::activity::carry::overlap(&q, b))
        });
        let ok = way(&fixed, l, from, to, &[]).is_ok();
        let depth = |i: i64| {
            let q = own(l, on((from, to), i, 100));
            boxes.iter().map(|b| deep(&q, b)).max().unwrap()
        };
        let worst = (1..=100).map(depth).max().unwrap();
        if bounds && worst > 0 {
            eprintln!(
                "CHECK legacy from {from:?} to {to:?} initial {} worst {worst} last {}",
                depth(0),
                depth(100)
            );
        }
        out.push((bounds, ok, worst));
    }
    out
}

const KINDS: [&str; 3] = [
    "construction/two_by_four",
    "construction/plywood_sheet",
    "carpentry/timber_rail",
];

/// Nothing its bounds pass is refused, more is passed, and between two samples of a long step its material is never
/// deeper in a box than a load that lies square may be; in a step of one tick by a few millimetres at most.
#[test]
fn a_load_held_askew_goes_where_its_own_outline_does() {
    for kind in KINDS {
        for askew in [10_000, 25_000, 45_000, 70_000] {
            let l = load(kind, askew);
            for (far, turn, most) in [(400_000, 30_000, 43_000), (70_000, 2_000, 8_000)] {
                let all = steps(&l, 600, far, turn);
                eprintln!(
                    "CHECK depth {kind} {askew} far {far} old {:?} extra {:?} accepted {} old_lost {}",
                    all.iter().filter(|s| s.0).map(|s| s.2).max(),
                    all.iter().filter(|s| !s.0 && s.1).map(|s| s.2).max(),
                    all.iter().filter(|s| !s.0 && s.1).count(),
                    all.iter().filter(|s| s.0 && !s.1).count()
                );
                assert!(
                    all.iter().all(|s| s.1 || !s.0),
                    "{kind} {askew}: its bounds were clear"
                );
                assert!(
                    all.iter().any(|s| s.1 && !s.0),
                    "{kind} {askew}: no wider way"
                );
                let worst = all.iter().filter(|s| s.1).map(|s| s.2).max().unwrap();
                eprintln!("{kind} {askew}, {far} um a step: at most {worst} um deep");
                assert!(
                    worst <= most,
                    "{kind} {askew}, {far} um a step: {worst} um deep"
                );
            }
        }
    }
}

/// A load that lies along its carriers' line, or across it, is judged as it was.
#[test]
fn a_load_that_lies_square_is_judged_by_its_bounds() {
    for kind in KINDS {
        for square in [0, 90_000] {
            for (far, turn) in [(400_000, 30_000), (70_000, 2_000)] {
                let all = steps(&load(kind, square), 600, far, turn);
                assert!(all.iter().all(|s| s.0 == s.1), "{kind} {square}");
            }
        }
    }
}

fn small_post([x, z]: [i64; 2]) -> Quad {
    [
        [x - 100, z - 100],
        [x + 100, z - 100],
        [x + 100, z + 100],
        [x - 100, z + 100],
    ]
}

fn slant(width: i64) -> Load {
    Load {
        turn: Quat::from_yaw_mdeg(45_000).unwrap(),
        half: Vec3::new(M, 20_000, width),
        ..Load::board()
    }
}

/// The thin edge meets a pin before the first bounds sample. That sample
/// is clear. A second post meets only the wider bounds at the final sample.
#[test]
fn an_earlier_interval_is_checked_even_when_its_last_pose_is_clear() {
    let load = slant(1_000);
    let a = ends([0, 0], M, 0);
    let b = ends([0, 96_000], M, 0);
    let plan = load.as_held().unwrap().0;
    let [x, z] = *own(&load, a).iter().max_by_key(|p| p[0]).unwrap();
    let pin = small_post([x - 800, z + 24_000]);
    let wide = small_post([x - 800, plan.half_width + 70_000]);
    let fixed = Fixed::new(vec![pin, wide]);
    let e = on((a, b), 1, 2);
    assert!(fixed.hits(&own(&load, a)).is_empty());
    assert!(fixed.hits(&outline(e.0, e.1, &plan)).is_empty());
    assert_eq!(fixed.hits(&outline(b.0, b.1, &plan)), [wide]);
    assert_eq!(fixed.hits(&own(&load, on((a, b), 1, 4))), [pin]);
    assert!(way(&Fixed::new(vec![wide]), &load, a, b, &[]).is_ok());
    assert_eq!(
        way(&fixed, &load, a, b, &[]).unwrap_err().name,
        "carry-load-blocked"
    );
}

/// The diagonal between both horizontal and vertical holds clears the post.
/// Re-entering the post after that clearance spends an exception twice.
#[test]
fn a_turn_cannot_leave_and_reenter_an_initial_contact() {
    let load = slant(100_000);
    let a = ends([0, 0], M, -45_000);
    let b = ends([0, 0], M, 45_000);
    let post = small_post([78_000, 78_000]);
    let fixed = Fixed::new(vec![post]);
    let middle = on((a, b), 1, 2);
    assert_eq!(fixed.hits(&own(&load, a)), [post]);
    assert!(fixed.hits(&own(&load, middle)).is_empty());
    assert_eq!(fixed.hits(&own(&load, b)), [post]);
    assert!(way(&fixed, &load, a, middle, &[post]).is_ok());
    assert_eq!(
        way(&fixed, &load, a, b, &[post]).unwrap_err().name,
        "carry-load-blocked"
    );
}

#[test]
fn nearly_coincident_carriers_keep_the_bounds_refusal() {
    let load = slant(100_000);
    let post = small_post([490_000, 490_000]);
    let fixed = Fixed::new(vec![post]);
    let a = ends([0, 0], 1, 0);
    let b = ends([0, 0], 2, 0);
    assert_eq!(
        way(&fixed, &load, a, b, &[]).unwrap_err().name,
        "carry-load-blocked"
    );
}

#[test]
fn compare_sweeps() {
    let a = ends([0, 0], M, 0);
    let b = ends([0, 70_000], M, 2_000);
    for (angle, post) in [
        (0, [2 * M, 0]),
        (45_000, [2 * M, 0]),
        (45_000, [600_000, 600_000]),
        (45_000, [0, 0]),
    ] {
        let l = Load {
            turn: Quat::from_yaw_mdeg(angle).unwrap(),
            ..slant(50_000)
        };
        let fixed = Fixed::new(vec![small_post(post)]);
        let mut samples = Vec::new();
        for _ in 0..5 {
            let begin = std::time::Instant::now();
            for _ in 0..2000 {
                let _ = std::hint::black_box(way(&fixed, &l, a, b, &[]));
            }
            samples.push(begin.elapsed().as_nanos() / 2000);
        }
        samples.sort();
        eprintln!("CHECK sweep angle {angle} post {post:?} ns {samples:?}");
    }
}
#[test]
fn every_new_clearance() {
    for kind in KINDS {
        for askew in [10_000, 25_000, 45_000, 70_000] {
            let l = load(kind, askew);
            for (far, turn, _most) in [(400_000, 30_000, 43_000), (70_000, 2_000, 8_000)] {
                let all = steps(&l, 600, far, turn);
                eprintln!(
                    "CHECK depth {kind} {askew} far {far} old {:?} extra {:?} accepted {} old_lost {}",
                    all.iter().filter(|s| s.0).map(|s| s.2).max(),
                    all.iter().filter(|s| !s.0 && s.1).map(|s| s.2).max(),
                    all.iter().filter(|s| !s.0 && s.1).count(),
                    all.iter().filter(|s| s.0 && !s.1).count()
                );
                assert!(
                    all.iter().all(|s| s.1 || !s.0),
                    "{kind} {askew}: its bounds were clear"
                );
                assert!(
                    all.iter().any(|s| s.1 && !s.0),
                    "{kind} {askew}: no wider way"
                );
                let worst = all
                    .iter()
                    .filter(|s| !s.0 && s.1)
                    .map(|s| s.2)
                    .max()
                    .unwrap();
                eprintln!("{kind} {askew}, {far} um a step: at most {worst} um deep");
                assert!(
                    worst <= 0,
                    "{kind} {askew}, {far} um a step: {worst} um deep"
                );
            }
        }
    }
}

/// Check both sides of the yaw wrap, keeping the stock on the same
/// diagonal. A post deep inside the empty corner of the carrier-aligned
/// box can be passed. A post in the strip between the ends cannot.
#[test]
fn a_clear_corner_and_a_thin_pin_across_the_yaw_wrap() {
    let l = slant(1_000);
    let a = ends([0, 0], M, 359_000);
    let b = ends([0, 0], M, 1_000);
    let plan = l.as_held().unwrap().0;
    for (a, b) in [(a, b), (b, a)] {
        let empty = small_post([600_000, 600_000]);
        let pin = small_post([500_000, -500_000]);
        let fixed = Fixed::new(vec![empty, pin]);
        assert_eq!(fixed.hits(&outline(b.0, b.1, &plan)).len(), 2);
        for e in [a, b] {
            assert!(fixed.hits(&own(&l, e)).is_empty());
        }
        assert_eq!(fixed.hits(&own(&l, on((a, b), 1, 2))), [pin]);
        assert!(way(&Fixed::new(vec![empty]), &l, a, b, &[]).is_ok());
        assert_eq!(
            way(&fixed, &l, a, b, &[]).unwrap_err().name,
            "carry-load-blocked"
        );
    }
}

/// A turn through a collapsed grip line cannot certify an empty corner.
/// Likewise a route too long for the capped sweep, a load with initial
/// exceptions, or a load tilted about a horizontal axis.
#[test]
fn uncertain_sweeps_keep_the_first_refusal() {
    let l = slant(10_000);
    let a = ends([0, 0], M, 0);
    let post = small_post([600_000, 600_000]);
    let fixed = Fixed::new(vec![post]);
    assert!(way(&fixed, &l, a, a, &[]).is_ok());
    for b in [ends([0, 0], M, 179_000), ends([60 * M, 0], M, 0)] {
        assert_eq!(
            way(&fixed, &l, a, b, &[]).unwrap_err().name,
            "carry-load-blocked"
        );
    }
    assert_eq!(
        way(&fixed, &l, a, a, &[small_post([0, 0])])
            .unwrap_err()
            .name,
        "carry-load-blocked"
    );
    let [w, _, x, _] = Quat::from_yaw_mdeg(5_000).unwrap().parts();
    let tilted = Load {
        turn: l.turn.then(Quat::new(w, x, 0, 0).unwrap()).unwrap(),
        ..l
    };
    assert_eq!(
        way(&fixed, &tilted, a, a, &[]).unwrap_err().name,
        "carry-load-blocked"
    );
}
