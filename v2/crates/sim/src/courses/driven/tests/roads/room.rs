//! A point a thing has no room at, where there are roads ([`Search::asks_room`]): one on a road is come to in the lane
//! beside it, whatever stands at the point itself; and the place named for one off the roads is not on the other side of
//! a wall, a long way about.
use super::lanes::{Dice, bx, lanes};
use super::*;

fn ends(mut s: Search) -> Found {
    (0..2_000_000).find_map(|_| s.go(8)).expect("it ends")
}

fn searched(ground: &Ground, from: Pose, to: Xz) -> Found {
    ends(Search::new(ground.clone(), car(), from, to))
}

fn asked(ground: &Ground, from: Pose, to: Xz) -> Found {
    ends(Search::new(ground.clone(), car(), from, to).asks_room())
}

/// How far the way there goes, m, if there is one.
fn metres(ground: &Ground, from: Pose, to: Xz) -> Option<i64> {
    let Found::Way(way) = searched(ground, from, to) else {
        return None;
    };
    let far = |w: &[Pose]| len([0, 1].map(|k| w[1].at[k] - w[0].at[k]));
    Some(way.windows(2).map(far).sum::<i64>() / M)
}

#[test]
fn a_point_on_a_road_that_is_taken_is_come_to_in_the_lane_beside_it() {
    let land = |wide, walls: &[Solid]| land(vec![road(&[[-140, 0], [140, 0]], wide)], walls);
    let from = Pose {
        at: [-60 * M, 2 * M],
        yaw: 90_000,
    };
    let parked = |z| bx(60_000, z, 2_100, 900);
    let house = |z| bx(60_000, z, 9_000, 4_000);
    let somebody = |z: i64| Ground {
        about: vec![([60 * M, z], 300_000)],
        ..land(8, &[])
    };
    let both = [house(-8_200), house(8_200)];
    for (what, ground, z) in [
        ("a car at the far edge", land(8, &[parked(-3_000)]), -3 * M),
        ("somebody at the far edge", somebody(-3 * M), -3 * M),
        ("somebody in the middle", somebody(0), 0),
        (
            "by a house over there",
            land(8, &[house(-8_000)]),
            -3_400_000,
        ),
        ("by a house over here", land(8, &[house(8_500)]), 3_900_000),
        ("between two houses", land(8, &both), -3_600_000),
    ] {
        let Found::Way(way) = asked(&ground, from, [60 * M, z]) else {
            panic!("{what}: the lane beside it is free");
        };
        let end = way[way.len() - 1].at;
        assert!(
            len([end[0] - 60 * M, end[1] - 2 * M]) < M,
            "{what}: {end:?}"
        );
    }
    // One stands in the lane itself: the nearest place beside it.
    let ground = land(10, &[parked(4_000)]);
    let Found::Full(near) = asked(&ground, from, [60 * M, 4 * M]) else {
        panic!("no room there");
    };
    assert!(metres(&ground, from, near).is_some(), "{near:?}");
}

/// Three roads with houses beside them, fences with gaps along two, cars parked in the lanes and people about.
fn town(d: &mut Dice) -> Ground {
    let roads = three();
    let near = |x: i64, z: i64| {
        let p = [x * 1_000, z * 1_000];
        let by = roads.iter().map(|r| {
            let off = r.line.windows(2).map(|w| {
                let q = blocks::on_line(p, [w[0], w[1]]);
                len([p[0] - q[0], p[1] - q[1]])
            });
            (off.min().unwrap() - r.wide / 2) / 1_000
        });
        by.min().unwrap()
    };
    let mut walls = Vec::new();
    for _ in 0..60 {
        let (x, z) = (d.from(-135_000, 135_000), d.from(-135_000, 135_000));
        let (hx, hz) = (d.from(2_000, 6_000), d.from(2_000, 6_000));
        if near(x, z) > hx.max(hz) * 3 / 2 + 1_500 {
            walls.push(bx(x, z, hx, hz));
        }
    }
    // 1.6 m off the first and the third road, a gap of 5 m in every 24 m.
    for (z, half) in [(-81_000, 9_500), (50_000, 5_600)] {
        for (side, k) in [-1, 1]
            .into_iter()
            .flat_map(|s| (-5..6).map(move |k| (s, k)))
        {
            let (x, z) = (k * 24_000 + 9_500, z + side * half);
            if near(x, z) > 1_000 && (x - 40_000).abs() > 18_000 {
                walls.push(bx(x, z, 9_500, 100));
            }
        }
    }
    for _ in 0..d.from(0, 5) {
        let (z, lane) = [(-80_500, 3_000), (50_000, 2_000)][d.to(2) as usize];
        let side = [-1, 1][d.to(2) as usize];
        let x = d.from(-30_000, 130_000);
        walls.push(bx(x, z + side * lane, 2_100, 900));
    }
    let mut ground = land(roads, &walls);
    let about = 0..d.from(0, 6);
    ground.about = about
        .map(|_| {
            let (z, x) = (
                [-80_500, 50_000][d.to(2) as usize],
                d.from(-35_000, 130_000),
            );
            let z = z + d.from(-5_000, 5_000);
            ([x * 1_000, z * 1_000], 300_000)
        })
        .collect();
    ground
}

/// Drives to points in a road and up to 6 m beside it, 14 in each of 12 scenes.
fn thrown(seed: u64, scene: fn(&mut Dice) -> Ground) -> Vec<(Ground, Pose, Xz)> {
    let mut d = Dice(seed);
    let mut all = Vec::new();
    for n in 1..=12 {
        let ground = scene(&mut d);
        for _ in 0..14 * 60 {
            if all.len() == n * 14 {
                break;
            }
            let mut place = |past: i64| {
                let r = &ground.roads[d.to(ground.roads.len() as i64) as usize];
                let p = d.to(r.line.len() as i64 - 1) as usize;
                let (a, b) = (r.line[p], r.line[p + 1]);
                let (t, by) = (d.to(1_001), r.wide / 2_000 + past);
                [0, 1].map(|k| a[k] + (b[k] - a[k]) / 1_000 * t + d.from(-by, by) * 1_000)
            };
            let (at, to) = (place(0), place(6_000));
            let yaws = (0..8).map(|k| k * 45_000);
            let yaws = yaws.filter(|yaw| ground.clear(&car(), Pose { at, yaw: *yaw }));
            let yaws: Vec<i64> = yaws.collect();
            if yaws.is_empty() || len([at[0] - to[0], at[1] - to[1]]) < 25 * M {
                continue;
            }
            let yaw = yaws[d.to(yaws.len() as i64) as usize];
            all.push((ground.clone(), Pose { at, yaw }, to));
        }
    }
    all
}

/// What a scene's dice begin at, the scene, and the points of it that are known, mm.
type Known<'a> = (u64, fn(&mut Dice) -> Ground, &'a [Xz]);

/// Of those the points, mm, that were once refused although the lane beside them was free, and those for which a place
/// over 40 m farther to drive was named, beyond a wall, or one so close before a wall that no way led there. With `ALL` set, every point: those farther are told.
#[test]
fn it_is_told_no_worse_place_than_the_search_finds() {
    let all = std::env::var("ALL").is_ok();
    let in_lanes: &[Xz] = &[
        [50_333, 58_913],
        [-61_225, -33_573],
        [-33_744, -1_310],
        [-61_639, -48_231],
        [-57_896, -47_632],
        [1_894, 24_622],
        [-61_690, -62_998],
        [-80_225, 2_243],
        [31_775, 57_670],
        [11_464, 61_565],
    ];
    let in_town: &[Xz] = &[[2_188, 53_130]];
    let scenes: [Known; 2] = [(51, lanes, in_lanes), (52, town, in_town)];
    for (seed, scene, known) in scenes {
        let (mut met, mut full, mut other) = (0, 0, 0);
        for (ground, from, to) in thrown(seed, scene) {
            let is_known = known.contains(&to.map(|v| v / 1_000));
            met += usize::from(is_known);
            if !is_known && !all {
                continue;
            }
            let (now, before) = (asked(&ground, from, to), searched(&ground, from, to));
            let what = format!("{from:?} to {to:?}: {now:?}");
            let (Found::Full(near), Found::None(p) | Found::Unsure(p)) = (&now, &before) else {
                other += 1;
                assert_eq!(now, before, "{what}");
                continue;
            };
            full += 1;
            // What a driver's program comes to by the place named, against what it came to before.
            if let Some(was) = p.and_then(|p| metres(&ground, from, p)) {
                let is = metres(&ground, from, *near);
                assert!(is.is_some(), "{what}: no way there, {was} m before");
                if is > Some(was + 40) {
                    println!("driven: farther, {what}: {is:?} m, {was} before");
                    assert!(!is_known, "{what}: {is:?} m, {was} before");
                }
            }
        }
        println!("driven: scenes {seed}: {full} told to have no room, {other} searched as before");
        assert_eq!(met, known.len(), "the scenes are those they were");
    }
}
