//! The walk's formula (#10179): no jump, also where one round ends and the next begins; what is read many at a time is
//! what is read alone; a change begins and ends where the walk is; every way inside its envelope.

use super::*;
use crate::encode::{decode, encode};

const S: Micros = 1_000_000;

/// The `k`th made-up number from `lo` to `hi` of case `n`.
fn some(n: i64, k: i64, lo: i64, hi: i64) -> i64 {
    between(mix(10_179, n, k, 99), lo, hi)
}

/// A made-up walk: up to eight places in a field of up to 20 m, no two nearer than two seconds' walk.
fn made_up(n: i64) -> Roam {
    let speed = some(n, 0, 100_000, 1_200_000);
    let wide = some(n, 1, 2_500_000, 10_000_000);
    let apart = (2 * speed).max(600_000);
    let mut places: Vec<Vec3> = Vec::new();
    for k in 0..some(n, 2, 1, 40) {
        let at = |j| some(n, 100 + 3 * k + j, -wide, wide);
        let p = Vec3::new(at(0), at(1) / 100, at(2));
        let far = |q: &Vec3| Way::new(*q, p, 1, [0, 0]).len >= apart;
        if places.len() < PLACES_MOST && places.iter().all(far) {
            places.push(p);
        }
    }
    let least = some(n, 3, TURN, 5 * S);
    Walk {
        places,
        speed,
        rest: [least, least + some(n, 4, 0, 10 * S)],
        bow: some(n, 5, 0, 300_000),
        seed: seed(mix(1, n, 0, 0)),
    }
    .load()
    .expect("a made-up walk loads")
}

/// A change made at `t` for somebody in the way: aside, a wait, and on to the next rest it can catch.
fn made_way(n: i64, roam: &Roam, t: Micros) -> Change {
    let now = roam.at(t);
    let mut c = Change {
        since: t,
        from: now.at,
        facing: now.facing,
        heads: now.heads,
        glide: now.speed,
        went: now.went,
        runs: Vec::new(),
        last: now.facing,
    };
    let stands = c.stands();
    let side = |k| some(n, k, -900_000, 900_000);
    c.runs.push(Run {
        to: Vec3::new(stands.x + side(10), stands.y, stands.z + side(11)),
        speed: 600_000,
        stay: 2 * S,
        hurries: true,
        sees: Some([0, -ONE]),
    });
    for rest in roam.rests(t) {
        let mut c = c.clone();
        c.runs.push(Run {
            to: rest.at,
            speed: roam.walk().speed,
            stay: 0,
            hurries: false,
            sees: None,
        });
        c.last = rest.facing;
        if c.until() < rest.until - TURN {
            c.runs[1].stay = (rest.from - c.until()).max(0);
            return c.load().expect("a made-up change loads");
        }
    }
    panic!("no rest to catch in two rounds");
}

/// Two readings `dt` µs apart are one motion of a thing no faster than `speed`.
fn follows(a: &Reading, b: &Reading, dt: Micros, speed: i64) -> Result<(), String> {
    let d = [b.at.x - a.at.x, b.at.z - a.at.z];
    let gone = (d[0] * d[0] + d[1] * d[1]).isqrt();
    // A bowed way is up to three tenths longer than the line its speed is meant for.
    if gone > speed * 13 / 10 * dt / S + 5 {
        return Err(format!("{gone} um in {dt} us at {speed} um/s"));
    }
    let (f, g) = (a.facing, b.facing);
    for f in [f, g] {
        let long = (f[0] * f[0] + f[1] * f[1]).isqrt();
        if (long - ONE).abs() > 2 {
            return Err(format!("a facing of length {long}"));
        }
    }
    // 200 degrees a second: the sine of 2 degrees in 10 ms.
    let cross = (f[0] * g[1] - f[1] * g[0]).abs() / ONE;
    if cross > 34_900 * dt / 10_000 + 3 || f[0] * g[0] + f[1] * g[1] < 0 {
        return Err(format!("turned from {f:?} to {g:?} in {dt} us"));
    }
    Ok(())
}

fn no_jump(what: &str, m: &Moved, from: Micros, to: Micros, fastest: i64) {
    const DT: Micros = 10_000;
    let count = usize::try_from((to - from) / DT).unwrap();
    let rows = m.window(from, DT, count);
    for (k, w) in rows.windows(2).enumerate() {
        if let Err(e) = follows(&w[0], &w[1], DT, fastest) {
            panic!("{what}, {} us: {e}: {w:?}", from + k as i64 * DT);
        }
    }
}

#[test]
fn nothing_jumps_on_the_walk_or_where_rounds_meet() {
    for n in 0..300 {
        let roam = made_up(n);
        let speed = roam.walk().speed;
        let m = Moved { roam, change: None };
        let border = some(n, 20, -1_000, 1_000_000) * ROUND - m.roam.shift();
        no_jump("a border", &m, border - 60 * S, border + 60 * S, speed);
        let t = some(n, 21, 0, 40_000_000 * S);
        no_jump("some time", &m, t, t + 60 * S, speed);
        // To the microsecond, where the rounds meet.
        let (a, b) = (m.at(border - 1), m.at(border));
        follows(&a, &b, 1, speed).unwrap();
    }
}

#[test]
fn many_read_at_once_are_the_ones_read_alone() {
    for n in 0..200 {
        let roam = made_up(n);
        let border = some(n, 30, 0, 1_000_000) * ROUND - roam.shift();
        let t = border - some(n, 31, 0, 90 * S);
        let change = (n % 2 == 0).then(|| made_way(n, &roam, t));
        let m = Moved { roam, change };
        let step = some(n, 32, 1, 2 * S);
        for (k, r) in m.window(t - S, step, 120).iter().enumerate() {
            let t = t - S + k as i64 * step;
            assert_eq!(*r, m.at(t), "case {n} at {t}");
        }
    }
}

/// The page draws straight between readings 100 ms apart: within 5 mm of the walk for a thing no faster than 0.7 m/s,
/// within a hundredth of a second's way for a faster one.
#[test]
fn straight_between_readings_is_near_the_walk() {
    let mut worst = [0, 0];
    for n in 0..400 {
        let roam = made_up(n);
        let speed = roam.walk().speed;
        let t = some(n, 40, 0, 1_000_000) * ROUND - roam.shift() - 20 * S;
        let change = (n % 2 == 0).then(|| made_way(n, &roam, t));
        let rows = Moved { roam, change }.window(t, 50_000, 1_601);
        for w in rows.windows(3).step_by(2) {
            let off = |f: fn(&Vec3) -> i64| f(&w[1].at) - (f(&w[0].at) + f(&w[2].at)) / 2;
            let d = [off(|p| p.x), off(|p| p.z)];
            let k = usize::from(speed > 700_000);
            worst[k] = worst[k].max((d[0] * d[0] + d[1] * d[1]).isqrt());
        }
    }
    println!(
        "straight between readings 100 ms apart: {} um off up to 0.7 m/s, {} um up to 1.2 m/s",
        worst[0], worst[1]
    );
    assert!(worst[0] < 5_000 && worst[1] < 12_000, "{worst:?} um");
}

#[test]
fn a_change_begins_and_ends_where_the_walk_is() {
    for n in 0..300 {
        let roam = made_up(n);
        let t = some(n, 50, 0, 40_000_000 * S);
        let change = made_way(n, &roam, t);
        let end = change.until();
        let fastest = roam.walk().speed.max(600_000);
        let (began, holds) = (roam.at(t), roam.at(end));
        let m = Moved {
            roam,
            change: Some(change),
        };
        assert_eq!((m.at(t).at, m.at(t).facing), (began.at, began.facing));
        assert_eq!(m.at(end), holds);
        no_jump("a change", &m, t, end + 10 * S, fastest);
        // A copy without the older fields stands it where the change began.
        assert_eq!(m.at(t - 1).at, began.at);
        // A change of a change, in the middle of it.
        let mid = t + (end - t) * some(n, 51, 1, 9) / 10;
        let now = m.at(mid);
        let again = Change {
            since: mid,
            from: now.at,
            facing: now.facing,
            heads: now.heads,
            glide: now.speed,
            went: now.went,
            runs: Vec::new(),
            last: now.facing,
        };
        let m2 = Moved {
            change: Some(again.load().unwrap()),
            ..m.clone()
        };
        follows(&m.at(mid - 10_000), &m2.at(mid), 10_000, fastest).unwrap();
        no_jump("a change of a change", &m2, mid, mid + 2 * S, fastest);
    }
}

/// One that is stopped as it still turns glides on the way it went, not the way it faced: its glide ends on that way, or
/// as it is about to stand there, a step past its end (the world asks whether that is open ground).
#[test]
fn a_glide_ends_on_the_way_it_was_on() {
    let mut turned = 0;
    for n in 0..200 {
        let roam = made_up(n);
        let t = some(n, 45, 0, 1_000_000 * S);
        let c = made_way(n, &roam, t);
        let (from, run) = (c.stands(), c.runs[0]);
        let way = Way::new(from, run.to, run.speed, [0, 0]);
        if way.len < 100_000 {
            continue;
        }
        for k in (c.gliding().max(10_000)..way.dur()).step_by(30_000) {
            let at = t + k;
            let now = c.read(at).expect("it is on its way");
            turned += usize::from(now.heads != now.facing);
            let again = Change {
                since: at,
                from: now.at,
                facing: now.facing,
                heads: now.heads,
                glide: now.speed,
                went: now.went,
                runs: Vec::new(),
                last: now.facing,
            };
            assert_eq!(Change::from_value(&again.to_value()), Some(again.clone()));
            let end = again.stands();
            let along = |p: Vec3| Way::new(from, p, 1, [0, 0]).len;
            let left = Way::new(end, run.to, 1, [0, 0]).len;
            assert!(along(end) >= along(now.at), "case {n}, {k} us: it goes on");
            let longer = along(end) + left - way.len;
            let past = if way.dur() - k < GLIDE {
                2 * run.speed / 30
            } else {
                0
            };
            let what = format!("case {n}, {k} of {} us: {longer} um", way.dur());
            assert!(longer <= past + 10, "{what}");
        }
    }
    assert!(turned > 200, "{turned} moments as it turned");
}

/// One that hurries goes as it turns: right after the change began it is on its way, and it is there no later than a
/// turn and then the way would take.
#[test]
fn one_that_hurries_goes_as_it_turns() {
    for n in 0..200 {
        let roam = made_up(n);
        let t = some(n, 40, 0, 1_000_000 * S);
        let c = made_way(n, &roam, t);
        let run = &c.runs[0];
        let from = c.stands();
        let way = Way::new(from, run.to, run.speed, [0, 0]);
        if way.len < 100_000 {
            continue;
        }
        let soon = c.read(t + GLIDE).expect("it is on its way").at;
        assert!(Way::new(from, soon, 1, [0, 0]).len > 20_000, "case {n}");
        // Until it has glided out, never outside the corner its glide and its run make, and one sum of what it went.
        let (far, mut went) = (Way::new(c.from, from, 1, [0, 0]).len, c.went);
        for k in (0..=GLIDE).step_by(20_000) {
            let now = c.read(t + k).expect("it is on its way");
            let run = Way::new(from, soon, 1, [0, 0]).len;
            let [a, b, d] = [c.from, from, soon].map(|p| Way::new(p, now.at, 1, [0, 0]).len);
            assert!(
                b <= far.max(run) + 10 && a <= far + run + 10 && d <= far + run + 10,
                "case {n}"
            );
            assert!(now.went >= went, "case {n}: {} then {}", went, now.went);
            went = now.went;
        }
        let there = t + way.dur().max(2 * HASTE);
        assert_eq!(c.read(there).expect("it stays").at, run.to, "case {n}");
        // Where it still goes, in order: the ends of its runs, the first left out once it is over.
        let ends: Vec<Vec3> = c.runs.iter().map(|r| r.to).collect();
        assert_eq!(c.ahead(t + c.gliding()), ends, "case {n}");
        assert_eq!(c.ahead(there + run.stay + 1).first(), Some(&ends[1]));
        assert_eq!(c.ahead(c.until()), Vec::new());
    }
}

#[test]
fn it_rests_where_its_rests_say_and_never_shorter() {
    for n in 0..200 {
        let roam = made_up(n);
        let t = some(n, 60, 0, 40_000_000 * S);
        let rests = roam.rests(t);
        assert!(rests[0].until > t);
        for r in &rests {
            assert!(r.until - r.from >= roam.walk().rest[0], "case {n}: {r:?}");
            for t in [r.from, r.until - 1] {
                assert_eq!((roam.at(t).at, roam.at(t).speed), (r.at, 0), "case {n}");
            }
            assert_eq!(roam.at(r.until - TURN).facing, r.facing, "case {n}");
        }
    }
}

#[test]
fn every_way_lies_in_its_envelope() {
    for n in 0..500 {
        let at = |k| some(n, k, -5_000_000, 5_000_000);
        let (a, c) = (Vec3::new(at(70), 0, at(71)), Vec3::new(at(72), 0, at(73)));
        let bow = some(n, 74, 0, 300_000);
        let len = Way::new(a, c, 1, [0, 0]).len;
        let [arch, snake] = terms(bow, len);
        let outer = Way::new(a, c, 1, [arch, snake]);
        let w = Way::new(
            a,
            c,
            1,
            [some(n, 75, -arch, arch), some(n, 76, -snake, snake)],
        );
        for k in 0..=100_i128 {
            let u = k * i128::from(ONE) / 100;
            let most = outer.off(u.min(i128::from(ONE) - u));
            assert!(w.off(u).abs() <= most + 1, "case {n} at {u}");
            assert!(most <= i128::from(bow) + bow_slack(bow), "case {n} at {u}");
        }
        let [left, line, right] = envelope(a, c, bow);
        for side in [&left, &line, &right] {
            assert_eq!((side[0], side[8]), (a, c));
        }
        // There and back lie between the same lines.
        let [back, _, _] = envelope(c, a, bow);
        for (p, q) in back.iter().rev().zip(&right) {
            assert!((p.x - q.x).abs() <= 2 && (p.z - q.z).abs() <= 2);
        }
    }
}

/// The two terms' peaks lie at different places, so their sum stays under the bow; the snake's factor is rounded.
fn bow_slack(bow: i64) -> i128 {
    i128::from(bow) / 500 + 2
}

#[test]
fn a_walk_goes_to_all_its_places_and_never_straight_back() {
    let roam = (0..).map(made_up).find(|r| r.walk().places.len() == 8);
    let roam = roam.unwrap();
    let (mut seen, mut last) = (std::collections::BTreeSet::new(), Vec::new());
    for r in 0..144 {
        for s in roam.round(r) {
            seen.insert(s.from);
            if last.last() != Some(&s.from) {
                last.push(s.from);
            }
        }
    }
    assert_eq!(seen.len(), 8);
    let back = last.windows(3).filter(|w| w[0] == w[2]).count();
    // Only the way that ends a round and the one that begins the next may lead back.
    assert!(back <= 288, "{back} of {}", last.len());
}

#[test]
fn what_is_stored_is_what_is_read() {
    for n in 0..100 {
        let roam = made_up(n);
        let change = made_way(n, &roam, some(n, 80, 0, 40_000_000 * S));
        let store = |v: Value| decode(&encode(&v).unwrap()).unwrap().value;
        let (walk, now) = (store(roam.walk().to_value()), store(change.to_value()));
        let fields = BTreeMap::from([(F_ROAM, walk), (F_ROAM_NOW, now)]);
        let read = Moved::of(&fields).unwrap();
        assert_eq!((&read.roam, read.change.as_ref()), (&roam, Some(&change)));
    }
    assert_eq!(Moved::of(&BTreeMap::new()), None);
    // One of another formula, or that names none, is no walk here: the thing is at its home.
    let home = Vec3::new(1, 2, 3);
    for says in [None, Some(FORMULA + 1)] {
        let Value::Map(mut walk) = made_up(1).walk().to_value() else {
            unreachable!("a map")
        };
        walk.remove(&6);
        walk.extend(says.map(|n| (6, Value::Uint(n))));
        let fields = BTreeMap::from([(F_ROAM, Value::Map(walk))]);
        assert_eq!(Moved::of(&fields), None);
        assert_eq!(place_at(&fields, home, 60 * S), home);
    }
}

#[test]
fn a_walk_out_of_bounds_does_not_load() {
    let good = made_up(1).walk().clone();
    let p = |x| Vec3::new(x, 0, 0);
    let cases: [(&str, Walk); 8] = [
        (
            "no place",
            Walk {
                places: vec![],
                ..good.clone()
            },
        ),
        (
            "one point twice",
            Walk {
                places: vec![p(1), p(1)],
                ..good.clone()
            },
        ),
        (
            "too far apart",
            Walk {
                places: vec![p(0), p(APART_MOST + 1)],
                ..good.clone()
            },
        ),
        (
            "the end of numbers",
            Walk {
                places: vec![p(i64::MIN), p(i64::MAX)],
                ..good.clone()
            },
        ),
        (
            "no speed",
            Walk {
                speed: 0,
                ..good.clone()
            },
        ),
        (
            "a seed the log cannot hold",
            Walk {
                seed: SEED_MOST + 1,
                ..good.clone()
            },
        ),
        (
            "a rest too short to turn",
            Walk {
                rest: [TURN - 1, TURN],
                ..good.clone()
            },
        ),
        (
            "too slow for a round",
            Walk {
                places: vec![p(0), p(9_000_000)],
                speed: 10_000,
                ..good
            },
        ),
    ];
    for (what, walk) in cases {
        assert_eq!(walk.load().unwrap_err().name, "roam-malformed", "{what}");
    }
}

/// A walk taken away is an empty map, whatever stands beside it: no walk, and the thing is where it was placed.
#[test]
fn an_empty_walk_is_none() {
    let roam = made_up(3);
    let change = made_way(3, &roam, 50 * S);
    let placed = Vec3::new(7, 8, 9);
    let why = Value::Map(BTreeMap::from([(
        WHY,
        Value::Text(crate::encode::Name::new(NO_GROUND).unwrap()),
    )]));
    let empty = Value::Map(BTreeMap::new());
    for (walk, now, has) in [
        (Some(roam.walk().to_value()), Some(change.to_value()), true),
        (Some(empty.clone()), Some(change.to_value()), false),
        (Some(empty.clone()), Some(empty.clone()), false),
        (Some(empty), Some(why), false),
        (None, None, false),
    ] {
        let walk = walk.map(|v| (F_ROAM, v));
        let now = now.map(|v| (F_ROAM_NOW, v));
        let fields: BTreeMap<u64, Value> = walk.into_iter().chain(now).collect();
        assert_eq!(
            (has_walk(&fields), Moved::of(&fields).is_some()),
            (has, has)
        );
        assert_eq!(place_at(&fields, placed, 60 * S) == placed, !has);
    }
}
