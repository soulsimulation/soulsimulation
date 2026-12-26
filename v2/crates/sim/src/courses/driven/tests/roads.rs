//! Keeping to the roads (#4932): a wide road from west to east, one that leaves it to the south, and one across that.
//! North is -z, east +x.
use super::*;

mod lanes;
mod room;

pub(super) fn road(line: &[[i64; 2]], wide: i64) -> Road {
    Road {
        line: line.iter().map(|p| p.map(|v| v * M)).collect(),
        wide: wide * M,
        both: true,
        left: false,
    }
}

fn three() -> Vec<Road> {
    vec![
        road(&[[-140, -80], [0, -83], [140, -80]], 12),
        road(&[[40, -82], [40, 0], [43, 30], [43, 100]], 8),
        road(&[[-40, 50], [140, 50]], 8),
    ]
}

fn land(roads: Vec<Road>, walls: &[Solid]) -> Ground {
    Ground {
        roads: roads.into(),
        ..cut_square(150 * M, walls, None)
    }
}

/// The way found, driven as its course goes: a pose about every 15 cm. It ends at `to`.
fn goes(ground: &Ground, make: &Make, from: Pose, to: Xz) -> Vec<Pose> {
    let way = comes(ground, make, from, to);
    let end = way[way.len() - 1].at;
    let off = len([end[0] - to[0], end[1] - to[1]]);
    assert!(off < M, "it ends at {end:?}, not {to:?}");
    way
}

/// The same, wherever it ends.
fn comes(ground: &Ground, make: &Make, from: Pose, to: Xz) -> Vec<Pose> {
    let way = found(ground, make, from, to);
    let table = drives(ground, make, &way);
    passing(&table, make, from.yaw, 0).map(|p| p.1).collect()
}

/// The way found.
fn found(ground: &Ground, make: &Make, from: Pose, to: Xz) -> Vec<Pose> {
    let mut s = Search::new(ground.clone(), make.clone(), from, to);
    let found = (0..100_000).find_map(|_| s.go(8)).expect("it ends");
    let Found::Way(way) = found else {
        panic!("no way from {from:?} to {to:?}: {found:?}")
    };
    way
}

/// How a pose is on a road: which, how far right of its middle as the thing faces, and the sine of how far it
/// faces off its line, in millionths. `None` off the roads, and within 12 m of where two of them meet.
fn on_road(roads: &[Road], p: Pose) -> Option<(usize, i64, i64)> {
    let near = |r: &Road| {
        let pieces = r.line.windows(2).map(|w| {
            let q = blocks::on_line(p.at, [w[0], w[1]]);
            (len([p.at[0] - q[0], p.at[1] - q[1]]), q, [w[0], w[1]])
        });
        pieces.min_by_key(|n| n.0).unwrap()
    };
    let by: Vec<_> = roads.iter().map(near).collect();
    let on = |k: &usize| by[*k].0 <= roads[*k].wide / 2;
    let k = (0..roads.len()).find(on)?;
    if (0..roads.len()).any(|j| j != k && by[j].0 < roads[j].wide / 2 + 12 * M) {
        return None;
    }
    let (_, q, [a, b]) = by[k];
    // Its own +x is on its left.
    let [left, front] = axes(p.yaw);
    let off = [p.at[0] - q[0], p.at[1] - q[1]];
    let right = -((left[0] * off[0] + left[1] * off[1]) >> 20);
    // How far it goes to the side of the road's line in a million: the sine of how far it faces off it.
    let along = [b[0] - a[0], b[1] - a[1]].map(i128::from);
    let aside = i128::from(front[0]) * along[1] - i128::from(front[1]) * along[0];
    let all = i128::from(len([b[0] - a[0], b[1] - a[1]])) * i128::from(ONE);
    Some((k, right, (aside.abs() * 1_000_000 / all) as i64))
}

/// How much of the way is in its lane, whole metres: within 35 cm of `lane` right of the road's middle, and facing along it.
/// And how much it is out of it each time between the first of those and the last: so neither where it comes onto the road
/// counts, nor where it leaves it.
fn keeps(roads: &[Road], way: &[Pose], lane: impl Fn(&Road) -> i64) -> (i64, Vec<i64>) {
    let good = |(k, right, off): (usize, i64, i64)| {
        (right - lane(&roads[k])).abs() < 350_000 && off < 87_000
    };
    let on = way.windows(2).filter_map(|w| {
        let far = len([0, 1].map(|k| w[1].at[k] - w[0].at[k]));
        on_road(roads, w[1]).map(|on| (far, good(on)))
    });
    let (mut all, mut run, mut out) = (0, 0, Vec::new());
    for (far, is) in on.skip_while(|on| !on.1) {
        if is {
            all += far;
            out.extend((run > 0).then_some(run / M));
            run = 0;
        } else {
            run += far;
        }
    }
    (all / M, out)
}

const WEST: Pose = Pose {
    at: [-120 * M, -60 * M],
    yaw: 0,
};
const EAST: Xz = [120 * M, 60 * M];

#[test]
fn it_keeps_to_the_right_there_and_back() {
    let ground = land(three(), &[]);
    let roads = three();
    for (make, name) in [(car(), "car"), (bicycle(), "bicycle")] {
        let way = goes(&ground, &make, WEST, EAST);
        let back = goes(&ground, &make, way[way.len() - 1], WEST.at);
        for (way, which) in [(way, "there"), (back, "back")] {
            let (all, out) = keeps(&roads, &way, |r| r.wide / 4);
            println!("{name}, {which}: {all} m in its lane, out of it {out:?}");
            assert!(
                all > 150 && out.is_empty(),
                "{name}, {which}: {all}, {out:?}"
            );
        }
    }
}

#[test]
fn it_keeps_to_the_side_the_road_says() {
    let roads: Vec<Road> = (three().into_iter())
        .map(|r| Road { left: true, ..r })
        .collect();
    let way = goes(&land(roads.clone(), &[]), &car(), WEST, EAST);
    let (all, out) = keeps(&roads, &way, |r| -r.wide / 4);
    assert!(all > 150 && out.is_empty(), "{all}, {out:?}");
}

/// A road too narrow for two of it: its middle.
#[test]
fn it_goes_in_the_middle_where_there_is_no_room_for_two() {
    let narrow = |r: Road| Road { wide: 4 * M, ..r };
    let roads: Vec<Road> = three().into_iter().map(narrow).collect();
    let ground = land(roads.clone(), &[]);
    let way = goes(&ground, &car(), WEST, EAST);
    let (all, out) = keeps(&roads, &way, |_| 0);
    assert!(all > 150 && out.is_empty(), "{all}, {out:?}");
    // The bicycle has room there.
    let way = goes(&ground, &bicycle(), WEST, EAST);
    let (all, out) = keeps(&roads, &way, |r| r.wide / 4);
    assert!(all > 150 && out.is_empty(), "{all}, {out:?}");
}

#[test]
fn it_never_goes_against_a_road_driven_one_way() {
    let mut roads = three();
    roads[1].both = false;
    let ground = land(roads.clone(), &[]);
    let there = goes(&ground, &car(), WEST, EAST);
    let down = |way: &[Pose], yaw: i64| {
        let on = way
            .iter()
            .filter(|p| on_road(&roads, **p).is_some_and(|o| o.0 == 1));
        on.filter(|p| turn(yaw, p.yaw).abs() < 45_000).count()
    };
    assert!(down(&there, 0) > 400, "down it");
    let back = goes(&ground, &car(), there[there.len() - 1], WEST.at);
    assert_eq!(down(&back, 180_000), 0, "never up it");
}

/// Somebody who stands in its lane, and a thing put down there: past them, and into the lane again.
#[test]
fn it_goes_round_what_stands_in_its_lane() {
    // Down the second road one drives on its west side.
    let parked = solid(38 * M, -20 * M, 900_000, 2 * M);
    let mut ground = land(three(), &[parked]);
    ground.about = vec![([-20 * M, -80 * M], 300_000), ([90 * M, 52 * M], 300_000)];
    let way = goes(&ground, &car(), WEST, EAST);
    let (all, out) = keeps(&three(), &way, |r| r.wide / 4);
    println!("past three: {all} m in its lane, out of it {out:?}");
    // 15 m to come aside, the 4 m of the parked one and its own length, 15 m to come back.
    let short = out.iter().all(|n| *n < 36);
    assert!(all > 130 && out.len() == 3 && short, "{all}, {out:?}");
}

/// Past one parked beside it, it comes into its lane just before the lane turns down the next road: it is turned as the lane is
/// there before it goes on in it, and not in a jump.
#[test]
fn it_turns_into_its_lane_where_that_bends() {
    let walls = [
        solid(2_798_000, -83_500_000, 2_100_000, 900_000),
        solid(20_065_000, -65_785_000, 2_833_000, 3_204_000),
        solid(18_451_000, -107_290_000, 5_514_000, 4_544_000),
    ];
    let mut ground = land(three(), &walls);
    ground.about = vec![([47_963_000, -82_982_000], 300_000)];
    let from = Pose {
        at: [-2_406_000, -86_334_000],
        yaw: 135_000,
    };
    goes(&ground, &car(), from, [40_354_000, 77_919_000]);
}

/// One that is parked in its lane is passed over the middle of the road, not over its edge, on whichever side one drives.
#[test]
fn it_goes_round_toward_the_middle_of_the_road() {
    for left in [false, true] {
        let lane = if left { -2 * M } else { 2 * M };
        let straight = Road {
            left,
            ..road(&[[-140, 0], [140, 0]], 8)
        };
        let ground = land(vec![straight], &[solid(0, lane, 2_100_000, 900_000)]);
        let from = Pose {
            at: [-120 * M, lane],
            yaw: 90_000,
        };
        let way = goes(&ground, &car(), from, [120 * M, lane]);
        let by = way.iter().map(|p| p.at[1]);
        let (least, most) = (by.clone().min().unwrap(), by.max().unwrap());
        println!("left {left}: its middle is from {least} to {most} beside that of the road");
        // Its middle stays that far from the road's edge that its side does not come over it.
        assert!(least >= -3_100_000 && most <= 3_100_000, "{least}, {most}");
    }
}

/// A road that is shut: it goes round by the others, and on the same road again.
#[test]
fn it_goes_round_a_road_that_is_shut() {
    let roads = vec![
        road(&[[-140, 0], [140, 0]], 8),
        road(&[[-140, 70], [140, 70]], 8),
        road(&[[-60, 0], [-60, 70]], 8),
        road(&[[60, 0], [60, 70]], 8),
    ];
    let from = Pose {
        at: [-120 * M, 2 * M],
        yaw: 90_000,
    };
    for half in [8, 60] {
        let ground = land(roads.clone(), &[solid(0, 0, 200_000, half * M)]);
        goes(&ground, &car(), from, [120 * M, 2 * M]);
    }
}

/// A point on a road is come to in the lane beside it, facing down it, from either end: not in the middle of the road.
#[test]
fn it_stands_in_its_lane_at_a_point_on_a_road() {
    let ground = land(three(), &[]);
    // Down the second road, which bends, and back up it.
    let way = comes(&ground, &car(), WEST, [40 * M, -20 * M]);
    let end = way[way.len() - 1];
    assert!(
        len([end.at[0] - 38 * M, end.at[1] + 20 * M]) < M / 5,
        "{end:?}"
    );
    assert!(turn(0, end.yaw).abs() < 2_000, "{end:?}");
    let (all, out) = keeps(&three(), &way, |r| r.wide / 4);
    assert!(all > 60 && out.is_empty(), "{all}, {out:?}");
    // From there on to a point of the third, on its own right, so in the other lane as it comes: beside it again.
    let way = comes(&ground, &car(), end, [100 * M, 48 * M]);
    let end = way[way.len() - 1];
    assert!(
        len([end.at[0] - 100 * M, end.at[1] - 52 * M]) < M / 5,
        "{end:?}"
    );
    assert!(turn(90_000, end.yaw).abs() < 2_000, "{end:?}");
}

/// How far it goes until it is in its lane, whole metres.
fn until_in_lane(roads: &[Road], way: &[Pose]) -> i64 {
    let is = |p: &Pose| {
        on_road(roads, *p).is_some_and(|(k, right, off)| {
            (right - roads[k].wide / 4).abs() < 350_000 && off < 87_000
        })
    };
    let far = |w: &[Pose]| len([0, 1].map(|k| w[1].at[k] - w[0].at[k]));
    let before = way.windows(2).take_while(|w| !is(&w[1]));
    before.map(far).sum::<i64>() / M
}

/// From beside a road it comes onto it and into its lane, and does not go along beside it over the open ground.
#[test]
fn it_comes_into_its_lane_at_once() {
    let ground = land(three(), &[]);
    // It stands 19 m off its lane and faces away from it: it turns about, comes to it and bends into it.
    let way = goes(&ground, &car(), WEST, EAST);
    let far = until_in_lane(&three(), &way);
    println!("in its lane after {far} m");
    assert!(far < 70, "{far}");
}

/// On a road and facing the other way it turns about, on the side where there is room, and takes its lane from there on.
#[test]
fn it_turns_about_on_a_road() {
    let post = || solid(110 * M, 56 * M, 12 * M, 300_000);
    for (at, walls) in [
        ([110 * M, 50 * M], vec![]),
        ([110 * M, 50 * M], vec![post()]),
        ([110 * M, 52 * M], vec![post()]),
    ] {
        let ground = land(three(), &walls);
        let from = Pose { at, yaw: 90_000 };
        // Back along the third road and up the second.
        let way = goes(&ground, &car(), from, [60 * M, -40 * M]);
        let about = way.iter().position(|p| turn(270_000, p.yaw).abs() < 5_000);
        let way = &way[about.expect("it turns about")..];
        let (all, out) = keeps(&three(), way, |r| r.wide / 4);
        println!("about at {at:?}: {all} m in its lane, out of it {out:?}");
        assert!(all > 75 && out.is_empty(), "{all}, {out:?}");
    }
}

/// Steered from close before a corner, it is in its lane soon past it.
#[test]
fn it_keeps_to_the_road_from_close_before_a_corner() {
    let ground = land(three(), &[]);
    // In the first road's lane, 3 m before it turns into the second's.
    let from = Pose {
        at: [35 * M, -79 * M],
        yaw: 90_000,
    };
    let way = comes(&ground, &car(), from, [43 * M, 80 * M]);
    let past = way.iter().position(|p| p.at[1] > -50 * M);
    let way = &way[past.expect("it goes on")..];
    let (all, out) = keeps(&three(), way, |r| r.wide / 4);
    println!("from beside a corner: {all} m in its lane, out of it {out:?}");
    // From 30 m past the corner to the end, but for where the roads meet.
    assert!(all > 80 && out.is_empty(), "{all}, {out:?}");
}

/// Steered to close past a corner of its road, it stands in its lane there.
#[test]
fn it_keeps_to_the_road_to_close_past_a_corner() {
    let ground = land(three(), &[]);
    let way = comes(&ground, &car(), WEST, [43 * M, 33 * M]);
    let (all, out) = keeps(&three(), &way, |r| r.wide / 4);
    println!("to beside a corner: {all} m in its lane, out of it {out:?}");
    assert!(all > 120 && out.is_empty(), "{all}, {out:?}");
}

/// A short way over open ground is what it was without roads.
#[test]
fn it_takes_no_road_that_does_not_help() {
    let (with, without) = (land(three(), &[]), land(Vec::new(), &[]));
    let to = [-100 * M, -20 * M];
    assert_eq!(
        goes(&with, &car(), WEST, to),
        goes(&without, &car(), WEST, to)
    );
}
