//! What a line holds to (#10182), on three that have nothing in common but the rule: one that goes round on a road, one
//! that goes there and back on rails without turning, and one that goes along a river.
use super::*;
use crate::ground::scene::Solid;
use replica::ids::Scope;
use replica::rules::json::parse;

const M: i64 = 1_000_000;
const S: Micros = 1_000_000;
const TICK: Micros = 50_000;

/// A line to lay: what it is, its door, its way, its stops, and what stands behind it.
struct Case {
    section: Section,
    make: Make,
    door: Xz,
    way: Drawn,
    stops: Vec<Xz>,
    behind: Vec<Car>,
}

/// A thing of half this width and length.
fn made([x, z]: Xz, turn: i64, speed: i64) -> Make {
    let solid = Solid {
        ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
        y0: 0,
        y1: 3 * M,
        loose: false,
        lying: false,
    };
    Make::new(&[solid], Vec::new(), Some(turn), speed).unwrap()
}

impl Case {
    fn new(half: Xz, turn: i64, speed: i64, returns: bool, way: &[[i64; 2]], width: i64) -> Case {
        Case {
            section: Section {
                along: vec!["a".into()],
                calls_at: vec!["b".into()],
                hauls: Vec::new(),
                driver: None,
                stands: 20 * S,
                waits: 60 * S,
                returns,
                speed,
                turn: Some(turn),
            },
            make: made(half, turn, speed),
            door: [half[0] + 600_000, 0],
            way: Drawn {
                line: way.iter().map(|p| p.map(|v| v * M)).collect(),
                width,
            },
            stops: Vec::new(),
            behind: Vec::new(),
        }
    }

    /// The first of it, standing where its way begins.
    fn first(&self) -> Car {
        let [a, b] = [
            self.way.line[0],
            self.way.line.get(1).copied().unwrap_or([0, M]),
        ];
        Car {
            make: self.make.clone(),
            at: Pose {
                at: a,
                yaw: yaw_toward(b[0] - a[0], b[1] - a[1], 0).unwrap(),
            },
            doors: vec![self.door],
        }
    }

    fn lay(&self) -> R<Laid> {
        let cars: Vec<Car> = [self.first()]
            .into_iter()
            .chain(self.behind.clone())
            .collect();
        lay(&self.section, &cars, &self.way, &self.stops, |_| 0)
    }

    fn refused(&self) -> &'static str {
        self.lay().expect_err("it is laid").name
    }

    /// How far off the drawn way `p` is.
    fn off(&self, p: Xz) -> i64 {
        let to = |w: &[Xz]| {
            let (d, q) = (minus(w[1], w[0]), minus(p, w[0]));
            let l = sq(d[0]) + sq(d[1]);
            let t = (i128::from(q[0]) * i128::from(d[0]) + i128::from(q[1]) * i128::from(d[1]))
                .clamp(0, l);
            let on = |i: usize| (i128::from(d[i]) * t / l) as i64;
            len(minus(q, [on(0), on(1)]))
        };
        self.way.line.windows(2).map(to).min().unwrap()
    }
}

/// Ten metres long, round a town block of 200 m by 100 m with square corners. Along +z its own +x is +x: it goes round so
/// that its stops stand on the outside.
fn road() -> Case {
    let way = [[0, 0], [0, 100], [-200, 100], [-200, 0], [0, 0]];
    let mut c = Case::new([1_250_000, 5 * M], 10 * M, 8 * M, false, &way, 7 * M);
    c.door = [1_850_000, 4 * M];
    c.stops = vec![
        [3_500_000, 50 * M],
        [-60 * M, 103_500_000],
        [-203_500_000, 40 * M],
        [-120 * M, -3_500_000],
    ];
    c
}

/// On rails, with a bend in them; its stops stand on one side.
fn rails() -> Case {
    let way = [[0, 0], [0, 200], [80, 300], [80, 500]];
    let mut c = Case::new([1_200_000, 4 * M], 30 * M, 10 * M, true, &way, 2 * M);
    c.stops = vec![[3 * M, 20 * M], [83 * M, 340 * M], [83 * M, 480 * M]];
    c
}

/// Afloat along a winding river.
fn river() -> Case {
    let way = [[0, 0], [60, 20], [120, 0], [180, 40], [260, 40]];
    let mut c = Case::new([2 * M, 6 * M], 12 * M, 3 * M, true, &way, 14 * M);
    // Along +x its own +x is -z.
    c.stops = vec![[10 * M, -M], [240 * M, 36 * M]];
    c
}

fn cases() -> [(&'static str, Case); 3] {
    [("road", road()), ("rails", rails()), ("river", river())]
}

/// Where it is and how it is turned at world time `t`.
fn pose(t: &Table, at: Micros) -> Pose {
    let (p, _) = t.at(at).unwrap();
    Pose {
        at: [p.x, p.z],
        yaw: t.yaw(at).unwrap().unwrap(),
    }
}

#[test]
fn each_goes_along_its_way_and_stops_with_its_door_at_every_stop() {
    for (name, c) in cases() {
        let laid = c.lay().unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let t = laid.course.load().unwrap();
        assert_eq!(
            Course::read(&laid.course.to_value()),
            Some(laid.course.clone())
        );
        // Every stop, there and back twice but for the ends.
        let n = c.stops.len();
        let want = if c.section.returns { 2 * (n - 1) } else { n };
        assert_eq!(laid.calls.len(), want, "{name}");
        for stop in t.next(0, None, want) {
            let call = laid
                .calls
                .iter()
                .find(|k| k.station == stop.station)
                .expect("a call");
            let door = {
                let p = pose(&t, stop.arrives);
                put(p.at, axes(p.yaw), c.door)
            };
            let far = len(minus(c.stops[call.stop], door));
            assert!(
                far <= 2_500_000,
                "{name}: its door is {far} um from stop {}",
                call.stop
            );
            assert_eq!(stop.leaves - stop.arrives, c.section.stands, "{name}");
        }
        // A whole lap: on its way, never faster than it goes, facing the way it goes or straight back, turning evenly.
        let room = c.way.width / 2 - c.make.half[0];
        let mut last = pose(&t, 0);
        let mut corner = 0;
        for k in 1..=t.period / TICK {
            let p = pose(&t, k * TICK);
            let far = len(minus(p.at, last.at));
            assert!(
                far <= c.make.speed * TICK / S + 2,
                "{name}: {far} um in a tick"
            );
            let by = turn(last.yaw, p.yaw).abs();
            assert!(
                by <= 4_000,
                "{name}: it turns {by} in a tick at {}",
                metres(p.at)
            );
            if far > 50_000 {
                let d = minus(p.at, last.at);
                let goes = yaw_toward(d[0], d[1], 0).unwrap();
                let off = turn(goes, p.yaw).abs();
                assert!(
                    off.min(180_000 - off) <= 8_000,
                    "{name}: it slides, {off} off its heading"
                );
                assert!(
                    c.section.returns || off <= 8_000,
                    "{name}: it goes backward"
                );
            }
            corner = corner.max(c.off(p.at));
            last = p;
        }
        // Off the drawn line only in its corners, as far as its own circle makes it: 0.42 of a radius at a square one.
        assert!(
            corner <= room.max(c.make.turn * 42 / 100),
            "{name}: {corner} um off its way"
        );
        // What a change of its clock writes and sends, for the record.
        println!(
            "{name}: {} stations, lap {} s, {} bytes",
            laid.course.stations.len(),
            t.period / S,
            replica::encode::encoded_len(&laid.course.to_value())
        );
    }
}

#[test]
fn there_and_back_it_does_not_turn_round_and_goes_as_fast() {
    let c = rails();
    let laid = c.lay().unwrap();
    let t = laid.course.load().unwrap();
    let first = |k: usize| t.next(0, Some(laid.calls[k].station), 1)[0];
    // Between its first two stops, out and back.
    let (out, back) = (
        first(1).arrives - first(0).leaves,
        t.period - first(3).leaves,
    );
    assert!((out - back).abs() < S, "out in {out} us, back in {back}");
    for z in [60 * M, 120 * M] {
        let seen: Vec<i64> = (0..t.period / TICK)
            .map(|k| pose(&t, k * TICK))
            .filter(|p| p.at[0].abs() < 1_000 && (p.at[1] - z).abs() < 300_000)
            .map(|p| p.yaw)
            .collect();
        assert!(
            seen.len() >= 2 && seen.iter().all(|y| *y == 0),
            "at {z}: {seen:?}"
        );
    }
}

#[test]
fn what_cannot_be_laid_is_refused_by_name() {
    // Stops on the side it has no door on are not its stops.
    let mut c = road();
    c.door[0] = -c.door[0];
    assert_eq!(c.refused(), FEW_STOPS);
    // One left.
    let mut c = road();
    c.stops.truncate(1);
    assert_eq!(c.refused(), FEW_STOPS);
    // One that stands a street away is no stop of it.
    let mut c = road();
    c.stops = vec![c.stops[0], [30 * M, 50 * M]];
    assert_eq!(c.refused(), FEW_STOPS);
    let mut c = road();
    c.stops.push([3_500_000, 53 * M]);
    assert_eq!(c.refused(), STOPS_NEAR);
    let mut c = road();
    c.way.line.pop();
    assert_eq!(c.refused(), NOT_ROUND);
    let mut c = road();
    c.way.line.truncate(1);
    assert_eq!(c.refused(), NOT_ROUND);
    // A way that turns back on itself, and a bend with no room for its circle.
    let mut c = rails();
    c.way.line = vec![[0, 0], [0, 200 * M], [0, 10 * M]];
    assert_eq!(c.refused(), TOO_TIGHT);
    let mut c = road();
    c.way.line.insert(1, [5 * M, 50 * M]);
    c.way.line.insert(2, [0, 55 * M]);
    assert_eq!(c.refused(), TOO_TIGHT);
}

/// Runs a line from world time 0 for `last` µs, `boarding` asked as the world is: what it did and when, its course at the
/// end, and how often it was asked. Its clock is stopped and started as the world does it.
fn run(
    laid: &Laid,
    waits: Micros,
    last: Micros,
    boarding: impl Fn(Micros) -> Boarding,
) -> (Vec<(Micros, Do)>, Course, u32) {
    run_driven(laid, waits, last, boarding, |_| true)
}

/// [`run`], of one that is driven when `driven` says so.
fn run_driven(
    laid: &Laid,
    waits: Micros,
    last: Micros,
    boarding: impl Fn(Micros) -> Boarding,
    driven: impl Fn(Micros) -> bool,
) -> (Vec<(Micros, Do)>, Course, u32) {
    let mut course = laid.course.clone();
    let mut table = course.load().unwrap();
    let mut line = Line::new(laid.calls.clone());
    let (mut did, asked) = (Vec::new(), std::cell::Cell::new(0));
    for now in (0..last).step_by(TICK as usize) {
        let ask = || {
            asked.set(asked.get() + 1);
            boarding(now)
        };
        line.drives(driven(now));
        let Some(d) = line.due(&table, now, TICK, waits, ask) else {
            continue;
        };
        did.push((now, d));
        let to = match d {
            Do::Waits(_) | Do::Stands => 0,
            Do::Goes => FULL_RATE,
            _ => continue,
        };
        course = course.clocked(now, to, 0).unwrap();
        table = course.load().unwrap();
        line.wake = now;
    }
    (did, course, asked.get())
}

fn who(n: u64) -> Id {
    Id::new(Scope([7; 16]), n).unwrap()
}

/// When it first leaves its first stop.
fn left(did: &[(Micros, Do)]) -> Micros {
    let first = did.iter().find(|(_, d)| matches!(d, Do::Leaves(_)));
    first.expect("it leaves").0
}

#[test]
fn with_nobody_it_keeps_its_times_and_is_asked_next_to_nothing() {
    let laid = road().lay().unwrap();
    let t = laid.course.load().unwrap();
    let (did, _, asked) = run(&laid, 60 * S, 2 * t.period, |_| Boarding::None);
    let arrivals: Vec<(Micros, usize)> = did
        .iter()
        .filter_map(|(at, d)| match d {
            Do::Arrives(k) => Some((*at, *k)),
            _ => None,
        })
        .collect();
    let stops = t.next(0, None, 8);
    assert_eq!(arrivals.len(), 8);
    for ((at, k), stop) in arrivals.iter().zip(&stops) {
        assert_eq!(laid.calls[*k].station, stop.station);
        assert!(
            (0..TICK).contains(&(at - stop.arrives)),
            "{at} for {}",
            stop.arrives
        );
    }
    // As it leaves each it says which is next.
    let next: Vec<usize> = did
        .iter()
        .filter_map(|(_, d)| match d {
            Do::Leaves(k) => Some(*k),
            _ => None,
        })
        .collect();
    assert_eq!(next[..7], [1, 2, 3, 0, 1, 2, 3]);
    assert!(
        !did.iter()
            .any(|(_, d)| matches!(d, Do::Waits(_) | Do::Goes))
    );
    // Only in the last two seconds of each stop, once a tick.
    let most = 8 * (CROSSING / TICK + 2);
    assert!(
        i64::from(asked) <= most,
        "asked {asked} times in two laps, at most {most}"
    );
}

/// #10926: one whose entry says from where it is driven goes only while somebody sits there. With nobody there it stands at
/// its stop and does nothing more; somebody there, it goes on after the rest of its stop; left between two stops it comes
/// to the next, and stands there. Whoever gets on or off it keeps none of that waiting.
#[test]
fn i10926_with_nobody_at_its_wheel_it_stands_at_its_next_stop() {
    let laid = road().lay().unwrap();
    let t = laid.course.load().unwrap();
    let stops = t.next(0, None, 2);
    let (comes, stands) = (stops[0].arrives, stops[0].leaves - stops[0].arrives);
    let way = stops[1].arrives - stops[0].leaves;
    let there = comes + 500 * S;
    let gone = there + stands + way / 2;
    let end = gone + way + 500 * S;
    for boarding in [Boarding::None, Boarding::Crossing(who(1))] {
        // Somebody gets on as it stands without a driver; nobody does once it is driven.
        let boards = |now: Micros| {
            if now < there {
                boarding
            } else {
                Boarding::None
            }
        };
        let (did, course, _) = run_driven(&laid, 60 * S, end, boards, |now| {
            (there..gone).contains(&now)
        });
        let what: Vec<Do> = did.iter().map(|d| d.1).collect();
        let all = [
            Do::Arrives(0),
            Do::Stands,
            Do::Goes,
            Do::Leaves(1),
            Do::Arrives(1),
            Do::Stands,
        ];
        assert_eq!(what, all, "{did:?}");
        assert!((comes..=comes + 2 * TICK).contains(&did[1].0), "at once");
        assert!((there..=there + TICK).contains(&did[2].0), "at once");
        // It goes on where it stood, as far as its stop had come: nothing of its way is left out.
        let late = did[3].0 - there;
        assert!(
            (stands - 3 * TICK..=stands + TICK).contains(&late),
            "{late}"
        );
        let on = did[4].0 - did[3].0;
        assert!((way - 2 * TICK..=way + 2 * TICK).contains(&on), "{on}");
        let table = course.load().unwrap();
        let stop = table.stopped(end).unwrap().expect("at its stop");
        assert_eq!(stop.station, stops[1].station);
        assert_eq!(table.clock.expect("it stands").to, 0);
    }
}

/// Its driver goes in the last moments of a stop, and somebody drives it again just as somebody else gets on: it waits for
/// them, however little of its stop is left.
#[test]
fn driven_again_it_waits_for_whoever_gets_on_just_then() {
    let laid = road().lay().unwrap();
    let leaves = laid.course.load().unwrap().next(0, None, 1)[0].leaves;
    for before in [TICK, 2 * TICK, 40 * TICK] {
        let gone = (leaves - before).div_euclid(TICK) * TICK;
        let back = gone + 500 * S;
        let done = back + 2 * S;
        let boards = |now: Micros| match (back - TICK..done).contains(&now) {
            true => Boarding::Crossing(who(1)),
            false => Boarding::None,
        };
        let away = |now: Micros| !(gone..back).contains(&now);
        let (did, ..) = run_driven(&laid, 60 * S, back + 60 * S, boards, away);
        let after: Vec<_> = did.iter().filter(|(at, _)| *at >= back).collect();
        assert_eq!(after[0], &(back, Do::Waits(who(1))), "{before}: {did:?}");
        assert_eq!(after[1], &(done, Do::Goes), "{before}: {did:?}");
        assert!(matches!(after[2].1, Do::Leaves(1)), "{before}: {did:?}");
    }
}

#[test]
fn it_waits_for_one_who_comes_and_only_its_times_move() {
    let laid = road().lay().unwrap();
    let t = laid.course.load().unwrap();
    let leaves = t.next(0, None, 1)[0].leaves;
    // Somebody walks to it until 30 s after it was to leave.
    let there = leaves + 30 * S;
    let coming = |now: Micros| {
        if now < there {
            Boarding::Coming(who(1))
        } else {
            Boarding::None
        }
    };
    let (did, course, _) = run(&laid, 60 * S, t.period, coming);
    let waits: Vec<_> = did
        .iter()
        .filter(|(_, d)| matches!(d, Do::Waits(_) | Do::Goes))
        .collect();
    assert_eq!(waits.len(), 2, "{waits:?}");
    assert!(waits[0].0 < leaves && leaves - waits[0].0 <= CROSSING + 2 * TICK);
    assert!((0..=TICK).contains(&(waits[1].0 - there)));
    let by = waits[1].0 - waits[0].0;
    // Everything after it is later by the wait, and where it goes is the same to the micrometre.
    let after = course.load().unwrap();
    let (was, is) = (
        t.next(leaves + S, None, 8),
        after.next(leaves + by + S, None, 8),
    );
    for (a, b) in was.iter().zip(&is) {
        assert_eq!(
            (a.station, a.arrives + by, a.leaves + by),
            (b.station, b.arrives, b.leaves)
        );
    }
    for k in 0..200 {
        let at = leaves + k * S / 3;
        assert_eq!(t.at(at).unwrap(), after.at(at + by).unwrap());
        assert_eq!(t.yaw(at).unwrap(), after.yaw(at + by).unwrap());
    }
}

#[test]
fn it_waits_for_one_who_never_comes_no_longer_than_it_says() {
    let laid = road().lay().unwrap();
    let t = laid.course.load().unwrap();
    let leaves = t.next(0, None, 1)[0].leaves;
    let (did, ..) = run(&laid, 60 * S, t.period, |now| {
        if now < leaves + 200 * S {
            Boarding::Coming(who(1))
        } else {
            Boarding::None
        }
    });
    let late = left(&did) - leaves;
    assert!(
        (60 * S..=60 * S + 4 * TICK).contains(&late),
        "it left {late} us late"
    );
}

#[test]
fn it_never_leaves_while_somebody_is_getting_on_or_off() {
    let laid = road().lay().unwrap();
    let t = laid.course.load().unwrap();
    let leaves = t.next(0, None, 1)[0].leaves;
    // One walks to it for nearly as long as it waits, and is still sitting down as its wait ends.
    let sits = leaves + 57 * S..leaves + 66 * S;
    let (did, ..) = run(&laid, 60 * S, t.period, |now| {
        if sits.contains(&now) {
            Boarding::Crossing(who(1))
        } else if now < sits.start {
            Boarding::Coming(who(1))
        } else {
            Boarding::Coming(who(2))
        }
    });
    let left = left(&did);
    assert!(
        left >= sits.end,
        "it left {} us before they sat",
        sits.end - left
    );
    // The next one who walks to it does not hold it a second time.
    assert!(
        left <= sits.end + CROSSING + 4 * TICK,
        "it left {} us after",
        left - sits.end
    );
}

#[test]
fn what_stands_on_its_way_is_named_and_what_it_passes_is_not() {
    let c = road();
    let t = c.lay().unwrap().course.load().unwrap();
    let going = driven::Moving {
        make: c.make.clone(),
        table: t.clone(),
        placed: 0,
    };
    // Along its first side, +z, with a box of 2 m across its middle or beside it.
    let stop = t.next(0, None, 1)[0];
    let way = going.over([stop.leaves, stop.leaves + 4 * S]);
    let [_, [_, far]] = way.bounds;
    let ahead = far - c.make.reach();
    let boxed = |x: i64, y: [i64; 2]| Solid {
        ring: [
            [x - M, ahead],
            [x + M, ahead],
            [x + M, ahead + M],
            [x - M, ahead + M],
        ],
        y0: y[0],
        y1: y[1],
        loose: false,
        lying: false,
    };
    let at = |x: i64, y: [i64; 2]| blocked(&c.make, &way, &[(who(3), &boxed(x, y))], 3 * M, |_| 0);
    let (by, whose) = at(0, [0, M]).expect("it stands on its way");
    assert_eq!(whose, who(3));
    // By then it has come to it as near as one pose, and has not touched it.
    let front = pose(&t, by).at[1] + c.make.middle[1] + c.make.half[1];
    assert!(
        front <= ahead && front > ahead - M,
        "its front at {front}, the box at {ahead}"
    );
    // Beside it, strided over, sunk in the ground, and over its top.
    assert_eq!(at(c.make.half[0] + 3 * M, [0, M]), None);
    assert_eq!(at(0, [0, 100_000]), None);
    assert_eq!(at(0, [-M, 20_000]), None);
    assert_eq!(at(0, [4 * M, 5 * M]), None);
    // Low, but walked round or stood on, as a mat is somebody may lie on.
    assert_eq!(at(0, [0, 150_000]), Some((by, who(3))));
    // The same where the ground's height has the box's own top, and on a slope of 1 in 20.
    let on = |y: [i64; 2], height: &dyn Fn(Xz) -> i64| {
        blocked(&c.make, &way, &[(who(3), &boxed(0, y))], 3 * M, height)
    };
    let own = |p: Xz| {
        let in_it = p[0].abs() <= M && (ahead..=ahead + M).contains(&p[1]);
        if in_it { 150_000 } else { 0 }
    };
    assert_eq!(on([0, 150_000], &own), Some((by, who(3))));
    let slope = |p: Xz| p[1] / 20;
    let there = slope([0, ahead + M / 2]);
    assert_eq!(on([there, there + 50_000], &slope), None);
    assert_eq!(on([there, there + 150_000], &slope), Some((by, who(3))));
}

/// The things of [`rails`] and of [`road`] with three more behind each, at `at` along the first piece of its way: 7 m
/// long, 0.3 m apart, the last of them turned round.
fn with_three_behind(mut c: Case, at: i64) -> (Case, Vec<i64>) {
    let first = c.first().at;
    c.section.turn = Some(c.make.turn);
    c.section.hauls = vec!["c".into()];
    let by: Vec<i64> = (0..3)
        .map(|k| c.make.half[1] + 3_800_000 + k * 7_300_000)
        .collect();
    let on = |far: i64| put(first.at, axes(first.yaw), [0, far]);
    c.behind = by
        .iter()
        .enumerate()
        .map(|(k, by)| Car {
            make: made([M, 3_500_000], 10 * M, c.make.speed),
            at: Pose {
                at: on(at - by),
                yaw: (first.yaw + if k == 2 { 180_000 } else { 0 }).rem_euclid(360_000),
            },
            doors: vec![[1_600_000, 0], [-1_600_000, 0]],
        })
        .collect();
    (c, by)
}

#[test]
fn what_it_hauls_stays_so_far_behind_it_through_every_bend() {
    for (name, c, goes) in [("rails", rails(), 60 * M), ("road", road(), 70 * M)] {
        let alone = c.lay().unwrap();
        let (c, by) = with_three_behind(c, goes);
        let mut cars = vec![c.first()];
        cars[0].at.at = put(cars[0].at.at, axes(cars[0].at.yaw), [0, goes]);
        cars.extend(c.behind.clone());
        // Some stand elsewhere on the way: they are none of it.
        let mut far = c.behind[0].clone();
        far.at.at = put(far.at.at, axes(far.at.yaw), [0, 30 * M]);
        cars.insert(1, far);
        let laid = lay(&c.section, &cars, &c.way, &c.stops, |_| 0)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(
            laid.behind.iter().map(|b| b.car).collect::<Vec<_>>(),
            [2, 3, 4],
            "{name}"
        );
        let t = laid.course.load().unwrap();
        let own: Vec<Table> = laid
            .behind
            .iter()
            .map(|b| b.course.load().unwrap())
            .collect();
        // The way as the first one goes it, to find how far apart any two of them are along it.
        let along = Along::new(rounded(&c.way.line, !c.section.returns, c.make.turn, 0).unwrap());
        let whole = along.whole();
        for (b, o) in laid.behind.iter().zip(&own) {
            assert_eq!(o.period, t.period, "{name}");
            assert!(
                b.course.stations.len() < 3 * laid.course.stations.len(),
                "{name}"
            );
        }
        let on = |p: Pose| -> Vec<i64> {
            let near = along.beside(p.at).into_iter().filter(|b| b.off < 20_000);
            near.map(|b| b.along).collect()
        };
        for k in 0..=t.period / (5 * TICK) {
            let now = k * 5 * TICK;
            let first = on(pose(&t, now));
            for (i, (o, by)) in own.iter().zip(&by).enumerate() {
                let p = pose(o, now);
                let mut near = i64::MAX;
                for a in &first {
                    for b in on(p) {
                        near = near.min(((a - b).rem_euclid(whole) - by).abs());
                    }
                }
                assert!(
                    near < 20_000,
                    "{name}: {i} is {near} um from {by} behind at {now}"
                );
                // It turns where the way does, not where the first one does, and faces as it was placed.
                let faces = if i == 2 { 180_000 } else { 0 };
                let turned = on(p)
                    .into_iter()
                    .map(|b| turn(along.pose(b).yaw + faces, p.yaw).abs());
                let turned = turned.min().unwrap_or(i64::MAX);
                assert!(
                    turned < 1_500,
                    "{name}: {i} is turned {turned} off its way at {now}"
                );
            }
        }
        // At every stop all of them stand from the same moment, for as long, to a few milliseconds.
        for (n, call) in laid.calls.iter().enumerate() {
            let stop = t.next(0, Some(call.station), 1)[0];
            for (b, o) in laid.behind.iter().zip(&own) {
                let s = o.next(0, Some(b.stations[n]), 1)[0];
                assert_eq!(s.arrives, stop.arrives, "{name}");
                assert!(
                    (s.leaves - stop.leaves).abs() < 5_000,
                    "{name}: {} and {}",
                    s.leaves,
                    stop.leaves
                );
            }
        }
        // Nothing behind it, nothing hauled; and with them it takes no bend faster than they may.
        assert!(alone.behind.is_empty());
        assert!(t.period >= alone.course.load().unwrap().period, "{name}");
        println!(
            "{name}: {} stations first, {:?} behind",
            laid.course.stations.len(),
            laid.behind
                .iter()
                .map(|b| b.course.stations.len())
                .collect::<Vec<_>>()
        );
    }
}

/// One that hauls others keeps to the middle of its way, and takes a square corner on a circle of 24 m: 9.94 m inside it, as
/// the page draws a railway's rails there (`packages/generators/src/road.ts`, `railLine`).
#[test]
fn one_that_hauls_keeps_to_the_middle_of_its_way() {
    let mut c = rails();
    c.section.returns = true;
    c.way = Drawn {
        line: [[-80, 0], [70, 0], [70, 90]]
            .map(|p: Xz| p.map(|v| v * M))
            .to_vec(),
        width: 2_800_000,
    };
    c.make = made([1_120_000, 4 * M], 24 * M, 6 * M);
    // Along +x its own +x is -z, and along +z it is +x.
    c.stops = vec![[-40 * M, -3 * M], [73 * M, 70 * M]];
    let (c, _) = with_three_behind(c, 25 * M);
    let mut first = c.first();
    first.at.at[0] += 25 * M;
    let cars: Vec<Car> = [first].into_iter().chain(c.behind.clone()).collect();
    let laid = lay(&c.section, &cars, &c.way, &c.stops, |_| 0).unwrap();
    assert_eq!(laid.behind.len(), 3);
    let courses = [&laid.course]
        .into_iter()
        .chain(laid.behind.iter().map(|b| &b.course));
    for (k, course) in courses.enumerate() {
        let t = course.load().unwrap();
        let near =
            (0..t.period / (S / 20)).map(|n| len(minus(pose(&t, n * S / 20).at, [70 * M, 0])));
        let near = near.min().unwrap();
        // Its circle passes 9.941 m from the corner, and a straight piece of it lies up to CHORD inside it.
        let circle = 9_941_000;
        assert!(
            (circle - 10_000..=circle + CHORD).contains(&near),
            "{k}: {near} um from the corner"
        );
        let most = (0..t.period / S)
            .map(|n| c.off(pose(&t, n * S).at))
            .max()
            .unwrap();
        assert!(most < 7_200_000, "{k}: {most} um off");
    }
}

/// One that could come back along its way goes round it where it is closed.
#[test]
fn a_way_that_closes_is_gone_round_by_one_that_returns() {
    let mut c = road();
    let round = c.lay().unwrap();
    c.section.returns = true;
    assert_eq!(c.lay().unwrap().course, round.course);
    // Open, there and back.
    c.way.line.truncate(4);
    c.stops.truncate(3);
    assert_eq!(c.lay().unwrap().calls.len(), 4);
}

#[test]
fn it_goes_the_way_it_faces() {
    // Drawn from the other end, a line is the same line.
    for c in [rails(), road()] {
        let mut other = c.way.clone();
        other.line.reverse();
        let laid = lay(&c.section, &[c.first()], &other, &c.stops, |_| 0).unwrap();
        let was = c.lay().unwrap();
        assert_eq!(laid.calls.len(), was.calls.len());
        let [a, b] = [&laid, &was].map(|l| l.course.load().unwrap());
        assert!(
            (a.period - b.period).abs() < S / 10,
            "{} and {}",
            a.period,
            b.period
        );
    }
}

#[test]
fn it_begins_where_it_stands() {
    let c = road();
    let laid = c.lay().unwrap();
    // At a stop, a hand's breadth off: at that stop, for its whole stand.
    let t = laid.course.load().unwrap();
    let stop = t.next(0, None, 3)[2];
    let mut p = pose(&t, stop.arrives);
    p.at[0] += 200_000;
    let now = 1_700_000_000 * S;
    let there = begun(&laid, &c.make, p, MEET, now).unwrap().load().unwrap();
    let first = there.next(now, None, 1)[0];
    assert_eq!(
        (first.station, first.leaves),
        (stop.station, now + c.section.stands)
    );
    // On its way between two: from a stand, there.
    let between = pose(&t, stop.leaves + 10 * S);
    let there = begun(&laid, &c.make, between, MEET, now)
        .unwrap()
        .load()
        .unwrap();
    assert!(len(minus(pose(&there, now).at, between.at)) < 1_000);
    assert_eq!(there.at(now).unwrap().1, Vec3::ZERO);
    assert!(there.stopped(now).unwrap().is_none());
    // Beside its way: not.
    p.at = [p.at[0] + 40 * M, p.at[1] + 40 * M];
    assert_eq!(
        begun(&laid, &c.make, p, MEET, now).unwrap_err().name,
        OFF_WAY
    );
}

#[test]
fn an_entry_says_it_and_one_that_says_half_of_it_has_no_line() {
    let read = |t: &str| Section::of(&parse(t).unwrap());
    let whole = r#"{"ride":{"line":{"along":["w"],"calls_at":["s"],"stands_ms":20000,"waits_ms":60000},
        "returns":false,"speed_mm_s":8000,"turn_mm":10000,"ground":"level"}}"#;
    let s = read(whole).unwrap();
    assert_eq!(
        (s.stands, s.waits, s.speed, s.turn),
        (20 * S, 60 * S, 8 * M, Some(10 * M))
    );
    assert_eq!(
        (s.along, s.calls_at, s.returns),
        (vec!["w".to_owned()], vec!["s".to_owned()], false)
    );
    assert_eq!(read(&whole.replace(r#""along":["w"],"#, "")), None);
    assert_eq!(read(&whole.replace("20000", "1000")), None);
    let aloft = r#"{"ride":{"stops":["x","x"],"returns":false,"speed_mm_s":6000,"ground":"air"}}"#;
    assert_eq!(read(aloft), None);
    // #10926: the place it is driven from, by its number among its slots; one no body takes, or none of its own, is no line.
    let slots = r#""slots":{"hold":{"admits":"thing"},"wheel":{"admits":"body"}},"ride""#;
    let driven = |by: &str| {
        let says = format!(r#""driver":"{by}","waits_ms""#);
        read(
            &whole
                .replacen(r#""ride""#, slots, 1)
                .replace(r#""waits_ms""#, &says),
        )
    };
    assert_eq!(s.driver, None, "by itself");
    assert_eq!(driven("wheel").unwrap().driver, Some(2));
    assert_eq!((driven("hold"), driven("none")), (None, None));
}

#[test]
fn two_ways_that_cross_come_together_and_two_side_by_side_stay_apart() {
    let a = [[0, 0], [100 * M, 0]];
    assert_eq!(apart(&a, &[[50 * M, -50 * M], [50 * M, 50 * M]]), 0);
    assert_eq!(apart(&a, &[[0, 7 * M], [100 * M, 7 * M]]), 7 * M);
    assert_eq!(apart(&a, &[[103 * M, 4 * M], [200 * M, 40 * M]]), 5 * M);
}

#[test]
fn a_thing_drawn_onto_its_way_goes_over_all_the_ground_between() {
    let c = road();
    let pose = |x: i64, yaw: i64| Pose { at: [x, 0], yaw };
    let way = Swept::drawn(&c.make, pose(0, 0), pose(2 * M, 0));
    // Beside it on the side it goes to, a rider who has just stepped off; and one on the side it leaves.
    let side = c.make.half[0];
    assert!(way.nearer([side + 600_000, 0], 300_000).is_some());
    assert!(way.nearer([-side - 300_000, 0], 300_000).is_none());
    // Turned on the spot its ends sweep a circle.
    let round = Swept::drawn(&c.make, pose(0, 0), pose(0, 90_000));
    assert!(round.nearer([3 * M, 3 * M], 300_000).is_some());
    let stays = Swept::drawn(&c.make, pose(0, 0), pose(0, 0));
    assert!(stays.nearer([3 * M, 3 * M], 300_000).is_none());
}

/// #10440: each number of a line, of what goes by itself and of what is driven, at the most and the least a kind may have,
/// one at a time and all at once: it is laid and runs, with somebody who comes and somebody who is getting on, or it is
/// refused by name.
#[test]
fn every_number_of_a_line_at_its_most_and_least_is_run_or_refused() {
    use crate::courses::driven::Moving;
    use replica::kinds::defined::{TOP, most_of};
    let ride = |n: [i128; 4]| {
        parse(&format!(
            r#"{{"ride":{{"line":{{"along":["w"],"calls_at":["s"],"stands_ms":{},"waits_ms":{}}},"returns":false,"speed_mm_s":{},"turn_mm":{},"ground":"level"}}}}"#,
            n[0], n[1], n[2], n[3]
        ))
        .unwrap()
    };
    let of = |k| most_of(TOP.named(k, false)).0;
    let most = ["stands_ms", "waits_ms", "speed_mm_s", "turn_mm"].map(of);
    let plain = [20_000, 60_000, 8_000, 10_000];
    let mut tried = vec![most, [1; 4]];
    for k in 0..4 {
        for n in [most[k], 1, 0, -most[k]] {
            let mut one = plain;
            one[k] = n;
            tried.push(one);
        }
    }
    let mut laid = 0;
    for n in tried {
        let entry = ride(n);
        let Some(section) = Section::of(&entry) else {
            continue;
        };
        for (name, mut c) in cases() {
            c.section = Section {
                returns: c.section.returns,
                ..section.clone()
            };
            let turn = section.turn.unwrap();
            c.make = made(c.make.half, turn, section.speed);
            let l = match c.lay() {
                Ok(l) => l,
                Err(why) => {
                    println!("{name} {n:?}: {}", why.name);
                    continue;
                }
            };
            laid += 1;
            let table = l.course.load().unwrap();
            for t in [0, table.period / 2, table.period, 400 * 86_400 * S] {
                pose(&table, t);
                let on = Moving {
                    make: c.make.clone(),
                    table: table.clone(),
                    placed: 0,
                };
                on.over(on.span(t));
            }
            slowing(c.make.speed);
            for who in [
                Boarding::None,
                Boarding::Coming(who(1)),
                Boarding::Crossing(who(1)),
            ] {
                run(&l, section.waits, 60 * S, |_| who);
            }
        }
    }
    assert!(laid > 12, "{laid} were laid");
}
