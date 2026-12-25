//! Keeping to the roads (#4932): a wide road from west to east, one that leaves it to the south, and one across that.
//! North is -z, east +x.
use super::*;

fn road(line: &[[i64; 2]], wide: i64) -> Road {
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
    let mut s = Search::new(ground.clone(), make.clone(), from, to);
    let found = (0..100_000).find_map(|_| s.go(8)).expect("it ends");
    let Found::Way(way) = found else {
        panic!("no way from {from:?} to {to:?}: {found:?}")
    };
    let table = drives(ground, make, &way);
    passing(&table, make, from.yaw, 0).map(|p| p.1).collect()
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

/// Of the poses on a road, how many are in its lane: within 35 cm of `lane` right of its middle, and facing along it. And
/// how long it is out of it each time between the first of those and the last, in poses: so neither where it comes onto the
/// road counts, nor where it leaves it.
fn keeps(roads: &[Road], way: &[Pose], lane: impl Fn(&Road) -> i64) -> (usize, Vec<usize>) {
    let on = way.iter().filter_map(|p| on_road(roads, *p));
    let good = |(k, right, off): (usize, i64, i64)| {
        (right - lane(&roads[k])).abs() < 350_000 && off < 87_000
    };
    let (mut all, mut run, mut out) = (0, 0, Vec::new());
    for is in on.map(good).skip_while(|is| !is) {
        if is {
            all += 1;
            out.extend((run > 0).then_some(run));
            run = 0;
        } else {
            run += 1;
        }
    }
    (all, out)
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
            println!("{name}, {which}: {all} poses in its lane, out of it {out:?}");
            assert!(
                all > 1_200 && out.is_empty(),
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
    assert!(all > 1_200 && out.is_empty(), "{all}, {out:?}");
}

/// A road too narrow for two of it: its middle.
#[test]
fn it_goes_in_the_middle_where_there_is_no_room_for_two() {
    let narrow = |r: Road| Road { wide: 4 * M, ..r };
    let roads: Vec<Road> = three().into_iter().map(narrow).collect();
    let ground = land(roads.clone(), &[]);
    let way = goes(&ground, &car(), WEST, EAST);
    let (all, out) = keeps(&roads, &way, |_| 0);
    assert!(all > 1_200 && out.is_empty(), "{all}, {out:?}");
    // The bicycle has room there.
    let way = goes(&ground, &bicycle(), WEST, EAST);
    let (all, out) = keeps(&roads, &way, |r| r.wide / 4);
    assert!(all > 1_200 && out.is_empty(), "{all}, {out:?}");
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
    println!("past three: {all} poses in its lane, out of it {out:?}");
    // A pose is some 15 cm: 15 m to come aside, the 4 m of the parked one and its own length, 15 m to come back.
    let short = out.iter().all(|n| *n < 240);
    assert!(all > 1_000 && out.len() == 3 && short, "{all}, {out:?}");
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
    // About 150 m of lane, away from where the two roads meet: four poses a metre.
    let (all, out) = keeps(&three(), &way, |r| r.wide / 4);
    assert!(all > 500 && out.is_empty(), "{all}, {out:?}");
    // From there on to a point of the third, on its own right, so in the other lane as it comes: beside it again.
    let way = comes(&ground, &car(), end, [100 * M, 48 * M]);
    let end = way[way.len() - 1];
    assert!(
        len([end.at[0] - 100 * M, end.at[1] - 52 * M]) < M / 5,
        "{end:?}"
    );
    assert!(turn(90_000, end.yaw).abs() < 2_000, "{end:?}");
}

/// On a road and facing the other way it turns about, and takes its lane from there on.
#[test]
fn it_turns_about_on_a_road() {
    let ground = land(three(), &[]);
    for at in [[110 * M, 50 * M], [110 * M, 52 * M]] {
        let from = Pose { at, yaw: 90_000 };
        // Back along the third road and up the second.
        let way = goes(&ground, &car(), from, [60 * M, -40 * M]);
        let (all, out) = keeps(&three(), &way, |r| r.wide / 4);
        println!("about at {at:?}: {all} poses in its lane, out of it {out:?}");
        // More than 100 m of lane, away from where the roads meet: four poses a metre.
        assert!(all > 300 && out.is_empty(), "{all}, {out:?}");
    }
}

/// Steered from close before a corner, it keeps to its lanes from there on.
#[test]
fn it_keeps_to_the_road_from_close_before_a_corner() {
    let ground = land(three(), &[]);
    // In the first road's lane, 3 m before it turns into the second's.
    let from = Pose {
        at: [35 * M, -79 * M],
        yaw: 90_000,
    };
    let way = comes(&ground, &car(), from, [43 * M, 80 * M]);
    let (all, out) = keeps(&three(), &way, |r| r.wide / 4);
    println!("from beside a corner: {all} poses in its lane, out of it {out:?}");
    // More than 100 m of lane, away from where the roads meet: four poses a metre.
    assert!(all > 300 && out.is_empty(), "{all}, {out:?}");
}

/// Steered to close past a corner of its road, it stands in its lane there.
#[test]
fn it_keeps_to_the_road_to_close_past_a_corner() {
    let ground = land(three(), &[]);
    let way = comes(&ground, &car(), WEST, [43 * M, 33 * M]);
    let (all, out) = keeps(&three(), &way, |r| r.wide / 4);
    println!("to beside a corner: {all} poses in its lane, out of it {out:?}");
    assert!(all > 500 && out.is_empty(), "{all}, {out:?}");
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

/// TRIAL, never merged: where it comes into its lane, trip by trip: a pose every 2 m or so.
#[test]
fn look_where_it_comes_into_its_lane() {
    let ground = land(three(), &[]);
    let beside = Pose { at: [35 * M, -79 * M], yaw: 90_000 };
    let own = Pose { at: [110 * M, 52 * M], yaw: 90_000 };
    for (name, from, to) in [("corner", beside, [43 * M, 80 * M]), ("west", WEST, [40 * M, -20 * M]), ("about", own, [60 * M, -40 * M])] {
        let way = comes(&ground, &car(), from, to);
        let all: i64 = way.windows(2).map(|w| len([w[1].at[0] - w[0].at[0], w[1].at[1] - w[0].at[1]])).sum();
        println!("LOOK {name}: {} poses, {} m", way.len(), all / M);
        let mut gone = 0;
        let mut next = 0;
        for w in way.windows(2) {
            gone += len([w[1].at[0] - w[0].at[0], w[1].at[1] - w[0].at[1]]);
            if gone >= next && gone < 130 * M {
                next = gone + 2 * M;
                let p = w[1];
                println!("LOOK {name} {} m: ({:.2}, {:.2}) yaw {:.1} {:?}", gone / M, p.at[0] as f64 / 1e6, p.at[1] as f64 / 1e6, p.yaw as f64 / 1e3, on_road(&three(), p).map(|(k, r, o)| (k, r / 10_000, o / 1_000)));
            }
        }
    }
}
