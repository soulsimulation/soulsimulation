//! What a line holds to (#10182), on three that have nothing in common but the rule: one that goes round on a road, one
//! that goes there and back on rails without turning, and one that goes along a river.
use super::*;
use crate::ground::scene::Solid;
use replica::ids::Scope;
use replica::rules::json::parse;

const M: i64 = 1_000_000;
const S: Micros = 1_000_000;
const TICK: Micros = 50_000;

/// A line to lay: what it is, its door, its way and its stops.
struct Case {
    section: Section,
    make: Make,
    door: Xz,
    way: Drawn,
    stops: Vec<Xz>,
}

impl Case {
    fn new(half: Xz, turn: i64, speed: i64, returns: bool, way: &[[i64; 2]], width: i64) -> Case {
        let [x, z] = half;
        let solid = Solid {
            ring: [[-x, -z], [x, -z], [x, z], [-x, z]],
            y0: 0,
            y1: 3 * M,
            loose: false,
            lying: false,
        };
        Case {
            section: Section {
                along: vec!["a".into()],
                calls_at: vec!["b".into()],
                stands: 20 * S,
                waits: 60 * S,
                returns,
                speed,
                turn: Some(turn),
            },
            make: Make::new(&[solid], Vec::new(), Some(turn), speed).unwrap(),
            door: [x + 600_000, 0],
            way: Drawn {
                line: way.iter().map(|p| p.map(|v| v * M)).collect(),
                width,
            },
            stops: Vec::new(),
        }
    }

    fn lay(&self) -> R<Laid> {
        lay(
            &self.section,
            &self.make,
            self.door,
            &self.way,
            &self.stops,
            |_| 0,
        )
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
    let mut course = laid.course.clone();
    let mut table = course.load().unwrap();
    let mut line = Line::new(laid.calls.clone());
    let (mut did, asked) = (Vec::new(), std::cell::Cell::new(0));
    for now in (0..last).step_by(TICK as usize) {
        let ask = || {
            asked.set(asked.get() + 1);
            boarding(now)
        };
        let Some(d) = line.due(&table, now, TICK, waits, ask) else {
            continue;
        };
        did.push((now, d));
        let to = match d {
            Do::Waits(_) => 0,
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

/// TRIAL, never merged: a real round of 5.8 km.
#[test]
fn trial_a_long_round() {
    let cm: Vec<[i64; 2]> = vec![[-95810,47640],[-129640,59230],[-130570,59590],[-131480,60020],[-132350,60500],[-301420,162940],[-521620,333090],[-741710,538180],[-931710,718180],[-1009760,791350],[-1010910,792310],[-1012150,793150],[-1013470,793850],[-1072760,821210],[-1074640,821920],[-1076610,822350],[-1078620,822500],[-1858500,822500],[-1861230,822770],[-1863860,823570],[-1866280,824860],[-1868400,826600],[-1870140,828720],[-1871430,831140],[-1872230,833770],[-1872500,836500],[-1872500,1408500],[-1872230,1411230],[-1871430,1413860],[-1870140,1416280],[-1868400,1418400],[-1866280,1420140],[-1863860,1421430],[-1861230,1422230],[-1858500,1422500],[-1586500,1422500],[-1583770,1422770],[-1581140,1423570],[-1578720,1424860],[-1576600,1426600],[-1574860,1428720],[-1573570,1431140],[-1572770,1433770],[-1572500,1436500],[-1572500,1498240],[-1572430,1499660],[-1572220,1501050],[-1571860,1502420],[-1547390,1580750],[-1546890,1582940],[-1546750,1585190],[-1546970,1587430],[-1547550,1589600],[-1548470,1591650],[-1549710,1593530],[-1551180,1595820],[-1552220,1598330],[-1552780,1600980],[-1552860,1603690],[-1552450,1606370],[-1551560,1608940],[-1550220,1611300],[-1548480,1613380],[-1546390,1615120],[-1544030,1616450],[-1541460,1617330],[-1538780,1617740],[-1536070,1617650],[-1533410,1617080],[-1530910,1616040],[-1528630,1614560],[-1526650,1612700],[-1525050,1610520],[-1523860,1608080],[-1523130,1605460],[-1522890,1602760],[-1523130,1600060],[-1523860,1597440],[-1525050,1595000],[-1526660,1592820],[-1528630,1590960],[-1530910,1589480],[-1533420,1588440],[-1535510,1587600],[-1537430,1586440],[-1539150,1584980],[-1540610,1583270],[-1541770,1581340],[-1542610,1579250],[-1566860,1501660],[-1567220,1500290],[-1567430,1498890],[-1567500,1497480],[-1567500,1420000],[-1567500,941500],[-1567230,938770],[-1566430,936140],[-1565140,933720],[-1563400,931600],[-1561280,929860],[-1558860,928570],[-1556230,927770],[-1553500,927500],[-1481500,927500],[-1478770,927230],[-1476140,926430],[-1473720,925140],[-1471600,923400],[-1469860,921280],[-1468570,918860],[-1467770,916230],[-1467500,913500],[-1467500,841500],[-1467230,838770],[-1466430,836140],[-1465140,833720],[-1463400,831600],[-1461280,829860],[-1458860,828570],[-1456230,827770],[-1453500,827500],[-1077530,827500],[-1075510,827350],[-1073550,826920],[-1071660,826210],[-1010640,798050],[-1009320,797350],[-1008080,796510],[-1006930,795550],[-928290,721820],[-738290,541820],[-518380,336910],[-298580,167060],[-130220,65060],[-129350,64570],[-128440,64150],[-127510,63790],[-94190,52360],[-92010,51810],[-89770,51610],[-87520,51770],[-85330,52290],[-83250,53150],[-81340,54340],[-79020,55750],[-76480,56710],[-73810,57200],[-71100,57210],[-68430,56720],[-65890,55760],[-63570,54360],[-61530,52560],[-59860,50430],[-58590,48030],[-57780,45440],[-57450,42750],[-57610,40040],[-58250,37400],[-59360,34920],[-60900,32690],[-62810,30760],[-65040,29220],[-67510,28100],[-70150,27440],[-72860,27270],[-75550,27590],[-78140,28390],[-80550,29650],[-82690,31310],[-84500,33340],[-85910,35660],[-86880,38190],[-87660,40300],[-88770,42260],[-90180,44010],[-91850,45520],[-93750,46740],[-95810,47640],[-95810,47640]];
    let long: Vec<[i64; 2]> = vec![[-95800,47600],[-129600,59200],[-301400,162900],[-521600,333100],[-741700,538200],[-931700,718200],[-1009800,791400],[-1072800,821200],[-1074600,821900],[-1076600,822400],[-1078600,822500],[-1858500,822500],[-1861200,822800],[-1863900,823600],[-1866300,824900],[-1868400,826600],[-1870100,828700],[-1871400,831100],[-1872200,833800],[-1872500,836500],[-1872500,1408500],[-1872200,1411200],[-1871400,1413900],[-1870100,1416300],[-1868400,1418400],[-1866300,1420100],[-1863900,1421400],[-1861200,1422200],[-1858500,1422500],[-1586500,1422500],[-1583800,1422800],[-1581100,1423600],[-1578700,1424900],[-1576600,1426600],[-1574900,1428700],[-1573600,1431100],[-1572800,1433800],[-1572500,1436500],[-1572500,1498200],[-1547400,1580700],[-1546900,1582900],[-1546800,1585200],[-1547000,1587400],[-1547600,1589600],[-1548500,1591700],[-1549700,1593500],[-1551200,1595800],[-1552200,1598300],[-1552800,1601000],[-1552900,1603700],[-1552400,1606400],[-1551600,1608900],[-1550200,1611300],[-1548500,1613400],[-1546400,1615100],[-1544000,1616400],[-1541500,1617300],[-1538800,1617700],[-1536100,1617700],[-1533400,1617100],[-1530900,1616000],[-1528600,1614600],[-1526700,1612700],[-1525000,1610500],[-1523900,1608100],[-1523100,1605500],[-1522900,1602800],[-1523100,1600100],[-1523900,1597400],[-1525100,1595000],[-1526700,1592800],[-1528600,1591000],[-1530900,1589500],[-1533400,1588400],[-1535500,1587600],[-1537400,1586400],[-1539100,1585000],[-1540600,1583300],[-1541800,1581300],[-1542600,1579300],[-1566900,1501700],[-1567500,1420000],[-1567500,941500],[-1567200,938800],[-1566400,936100],[-1565100,933700],[-1563400,931600],[-1561300,929900],[-1558900,928600],[-1556200,927800],[-1553500,927500],[-1481500,927500],[-1478800,927200],[-1476100,926400],[-1473700,925100],[-1471600,923400],[-1469900,921300],[-1468600,918900],[-1467800,916200],[-1467500,913500],[-1467500,841500],[-1467200,838800],[-1466400,836100],[-1465100,833700],[-1463400,831600],[-1461300,829900],[-1458900,828600],[-1456200,827800],[-1453500,827500],[-1077500,827500],[-1075500,827400],[-1073500,826900],[-1071700,826200],[-1010600,798000],[-928300,721800],[-738300,541800],[-518400,336900],[-298600,167100],[-130200,65100],[-94200,52400],[-92000,51800],[-89800,51600],[-87500,51800],[-85300,52300],[-83300,53200],[-81300,54300],[-79000,55700],[-76500,56700],[-73800,57200],[-71100,57200],[-68400,56700],[-65900,55800],[-63600,54400],[-61500,52600],[-59900,50400],[-58600,48000],[-57800,45400],[-57400,42700],[-57600,40000],[-58300,37400],[-59400,34900],[-60900,32700],[-62800,30800],[-65000,29200],[-67500,28100],[-70100,27400],[-72900,27300],[-75600,27600],[-78100,28400],[-80500,29600],[-82700,31300],[-84500,33300],[-85900,35700],[-86900,38200],[-87700,40300],[-88800,42300],[-90200,44000],[-91900,45500],[-93700,46700],[-95800,47600],[-95800,47600]];
    let stops: Vec<[i64; 2]> = vec![[-1876000,870000],[-1576000,1480000],[-1545000,931000],[-108800,61080]];
    let mm = |p: &[i64; 2]| [p[0] * 1_000, p[1] * 1_000];
    for (name, way, width, side) in [("cm, 3 m wide, door on -x", &cm, 3 * M, -1), ("pieces of 1.9 m, 3 m wide, door on -x", &long, 3 * M, -1), ("cm, 3 m wide, door on +x", &cm, 3 * M, 1)] {
        let mut c = Case::new([1_280_000, 5_065_000], 10 * M, 8 * M, false, &[[0, 0], [1, 1]], width);
        c.door = [side * 1_880_000, 250_000];
        c.way.line = way.iter().map(mm).collect();
        c.way.line.dedup();
        c.stops = stops.iter().map(mm).collect();
        let began = std::time::Instant::now();
        let laid = match c.lay() {
            Ok(l) => l,
            Err(r) => {
                println!("TRIAL {name}: {} {}", r.name, r.detail);
                continue;
            }
        };
        let took = began.elapsed();
        let t = laid.course.load().unwrap();
        let bytes = replica::encode::encode(&laid.course.to_value()).unwrap().len();
        let (mut off, mut at) = (0, 0);
        while at < t.period {
            let (p, _) = t.at(at).unwrap();
            off = off.max(c.off([p.x, p.z]));
            at += 500_000;
        }
        println!(
            "TRIAL {name}: {} calls, a lap {} s, {bytes} bytes, laid in {took:?}, at most {} mm off its way",
            laid.calls.len(), t.period / S, off / 1000
        );
        for (i, call) in laid.calls.iter().enumerate() {
            println!("TRIAL   call {i}: {call:?}");
        }
    }
}
