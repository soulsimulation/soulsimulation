//! What the search and the course of a driven thing hold to (#4932), on a yard cut as the walkers' ground is: squares of
//! half a metre, one left out wherever a body could not stand.
use super::*;
use crate::ground::Piece;
use replica::ids::{Id, Scope};

mod near;
mod roads;
mod spots;

const M: i64 = 1_000_000;

fn solid(x: i64, z: i64, hx: i64, hz: i64) -> Solid {
    Solid {
        ring: [
            [x - hx, z - hz],
            [x + hx, z - hz],
            [x + hx, z + hz],
            [x - hx, z + hz],
        ],
        y0: 0,
        y1: M,
        loose: false,
        lying: false,
    }
}

/// A yard from (-20, -20) to (`x`, 20) m, with no ground within a body's radius of each of `walls`.
fn yard(x: i64, walls: &[Solid]) -> Ground {
    let mut pieces = Vec::new();
    let open = |i: i64, j: i64| {
        let middle = [(i * 500 + 250) * 1000, (j * 500 + 250) * 1000];
        i < x * 2
            && walls
                .iter()
                .all(|w| off_ring(&w.ring, middle) >= 280_000 + 354_000)
    };
    for j in -40..40 {
        // The open squares of a row, side by side, as one piece.
        let mut from = None;
        for i in -40..=x * 2 {
            if open(i, j) {
                from = from.or(Some(i));
                continue;
            }
            let Some(a) = from.take() else { continue };
            let [x0, z0, x1, z1] = [a * 500, j * 500, i * 500, j * 500 + 500].map(|v| v as i32);
            let corners = vec![[x0, 0, z0], [x1, 0, z0], [x1, 0, z1], [x0, 0, z1]];
            pieces.push(Piece {
                outline: vec![corners.clone()],
                vertices: corners,
                triangles: vec![[0, 2, 1], [0, 3, 2]],
                ground: crate::gaits::Ground::Dry,
            });
        }
    }
    Ground {
        surface: Surface::new(Id::new(Scope([1; 16]), 1).unwrap(), pieces),
        tops: None,
        own: Vec::new(),
        near: Vec::new(),
        about: Vec::new(),
        from: None,
        roads: Arc::default(),
    }
}

/// A bicycle's size, a car's, and a sofa on wheels': wider than it is long.
fn bicycle() -> Make {
    Make::new(
        &[solid(0, 0, 275_000, 900_000)],
        vec![[-600_000, 0]],
        None,
        5 * M,
    )
    .unwrap()
}
fn car() -> Make {
    let stands = vec![[-1_400_000, 300_000], [1_400_000, 300_000]];
    Make::new(
        &[solid(0, 0, 900_000, 2_100_000)],
        stands,
        Some(5 * M),
        8 * M,
    )
    .unwrap()
}
fn sofa() -> Make {
    Make::new(
        &[solid(0, 0, 1_050_000, 450_000)],
        vec![[0, 900_000]],
        None,
        2 * M,
    )
    .unwrap()
}

fn at(x: i64, z: i64, yaw: i64) -> Pose {
    Pose {
        at: [x * M, z * M],
        yaw,
    }
}

/// How long it took is only printed.
#[allow(clippy::disallowed_methods)]
fn seek(ground: &Ground, make: &Make, from: Pose, to: Xz) -> Found {
    let begun = std::time::Instant::now();
    let mut s = Seek::new(ground.clone(), make.clone(), from, to);
    for n in 0..10_000 {
        if let Some(f) = s.go(16) {
            let ms = begun.elapsed().as_millis();
            println!("driven: at most {} poses tried, {ms} ms", (n + 1) * 16);
            return f;
        }
    }
    panic!("the search never ends");
}

/// The way's course loads, begins and ends at a stand, is free all along, and never jumps.
fn drives(ground: &Ground, make: &Make, way: &[Pose]) -> Table {
    let c = course(way, make, |p| ground.height(p), 7 * M).unwrap();
    let t = c.load().unwrap();
    assert_eq!(Course::read(&c.to_value()), Some(c.clone()));
    let end = way[way.len() - 1];
    assert_eq!(
        ground.first_blocked(make, &t, way[0].yaw),
        None,
        "{:?} from {:?} to {end:?}",
        make.half,
        way[0]
    );
    let (last, _) = t.pose(c.within);
    assert_eq!([last.x, last.z], end.at);
    let mut was = pose_of(&t, 0, 0);
    assert_eq!(was, way[0]);
    for ms in 1..=c.within / 50_000 {
        let p = pose_of(&t, 0, ms * 50_000);
        let gone = len([p.at[0] - was.at[0], p.at[1] - was.at[1]]);
        assert!(gone <= make.speed / 20 + 10, "{gone} um in a tick at {ms}");
        assert!(turn(was.yaw, p.yaw).abs() < 10_000, "{was:?} {p:?}");
        was = p;
    }
    t
}

#[test]
fn the_points_cover_the_whole_thing() {
    for make in [bicycle(), car(), sofa()] {
        let p = Pose {
            at: [3 * M, -2 * M],
            yaw: 33_000,
        };
        for i in -10..=10 {
            for j in -10..=10 {
                let own = [make.half[0] * i / 10, make.half[1] * j / 10];
                let q = put(p.at, axes(p.yaw), own);
                assert_eq!(make.off(p, q).max(5), 5, "in it");
                let near = make
                    .covers(p)
                    .map(|s| len([s[0] - q[0], s[1] - q[1]]))
                    .min()
                    .unwrap();
                assert!(near <= COVERS + 5, "{near} um from every point");
            }
        }
        let beside = put(p.at, axes(p.yaw), [make.half[0] + M, 0]);
        assert!((make.off(p, beside) - M).abs() < 10);
    }
}

#[test]
fn over_open_ground_it_turns_once_and_goes_straight() {
    let ground = yard(320, &[]);
    for (make, name) in [(bicycle(), "bicycle"), (car(), "car"), (sofa(), "sofa")] {
        let Found::Way(way) = seek(&ground, &make, at(0, 0, 0), [300 * M, 5 * M]) else {
            panic!("{name}: no way");
        };
        let t = drives(&ground, &make, &way);
        assert_eq!(way.last().unwrap().at, [300 * M, 5 * M]);
        // A bend of a quarter turn at most in eight pieces and one straight, which is laid 64 m at a time; the first of
        // these begins with what the bend is off the line, on a wide circle and so in two pieces more.
        assert!(
            way.len() <= 13 + 300usize.div_ceil(64),
            "{name}: {} poses",
            way.len()
        );
        let end = t.legs.last().unwrap().start;
        println!(
            "driven: {name} goes 300 m in {} s, {} stations",
            end / M,
            t.legs.len()
        );
        assert!(end < 300 * M * M / make.speed + 20 * M, "{name}: {end}");
    }
}

#[test]
fn it_goes_round_a_wall_and_backs_out_of_a_corner() {
    // A wall right across the yard but for 3 m at one side, and one close before its front.
    let walls = [
        solid(10 * M, -2 * M, 200_000, 18 * M),
        solid(0, 3 * M, 2 * M, 200_000),
    ];
    let ground = yard(30, &walls);
    for (make, name) in [(bicycle(), "bicycle"), (car(), "car"), (sofa(), "sofa")] {
        let from = Pose {
            at: [0, -600_000],
            yaw: 0,
        };
        let Found::Way(way) = seek(&ground, &make, from, [20 * M, 0]) else {
            panic!("{name}: no way");
        };
        println!("driven: {name} goes round the wall in {} poses", way.len());
        drives(&ground, &make, &way);
    }
}

/// A bank right across the yard: a thing goes over one of one in ten, and over none of one in three.
#[test]
fn it_goes_over_a_bank_only_where_that_is_level_enough() {
    let bank = |run: i64| move |x: i64, _: i64| (M - (x - 12 * M).abs() / run).max(0);
    let up = |f: &dyn Fn(i64, i64) -> i64| Ground {
        tops: Some(std::sync::Arc::new(Terrain::shaped(f))),
        ..yard(30, &[])
    };
    for (make, name) in [(bicycle(), "bicycle"), (car(), "car")] {
        let to = [25 * M, 0];
        let steep = seek(&up(&bank(3)), &make, at(-6, 0, 0), to);
        assert!(!matches!(steep, Found::Way(_)), "{name}: over one in three");
        let ground = up(&bank(10));
        let Found::Way(way) = seek(&ground, &make, at(-6, 0, 90_000), to) else {
            panic!("{name}: no way over one in ten");
        };
        drives(&ground, &make, &way);
    }
}

/// A sofa with its back to a wall, wider than it is long: no round as wide as it has room there, and it drives off all
/// the same.
#[test]
fn what_stands_against_a_wall_drives_off() {
    let ground = yard(30, &[solid(0, -M, 3 * M, 200_000)]);
    let make = sofa();
    let from = Pose {
        at: [0, 360_000],
        yaw: 0,
    };
    assert!(
        ground.clear(&make, from),
        "there is room for it as it stands"
    );
    let Found::Way(way) = seek(&ground, &make, from, [20 * M, 4 * M]) else {
        panic!("no way");
    };
    drives(&ground, &make, &way);
}

#[test]
fn where_there_is_no_way_it_names_the_nearest_place_it_can_come_to() {
    // Shut in behind a wall across the whole yard; and a gap a body passes and a car does not.
    let shut = yard(30, &[solid(10 * M, 0, 200_000, 21 * M)]);
    let Found::None(Some(near)) = seek(&shut, &bicycle(), at(0, 0, 0), [20 * M, 0]) else {
        panic!("none, and the nearest");
    };
    assert!(near[0] > 7 * M && near[0] < 10 * M, "{near:?}");
    assert!(
        matches!(seek(&shut, &bicycle(), at(0, 0, 0), near), Found::Way(_)),
        "it can go there"
    );
    let gap = [
        solid(10 * M, -11 * M, 200_000, 9_750_000),
        solid(10 * M, 11 * M, 200_000, 9_750_000),
    ];
    let gap = yard(30, &gap);
    assert!(
        gap.open([10 * M + 250_000, 250_000]),
        "a body passes the gap"
    );
    assert!(matches!(
        seek(&gap, &car(), at(0, 0, 90_000), [20 * M, 0]),
        Found::None(Some(_))
    ));
    // The point itself is in the wall: the nearest place beside it.
    let Found::None(Some(near)) = seek(&shut, &bicycle(), at(0, 0, 0), [10 * M, 5 * M]) else {
        panic!("none, and the nearest");
    };
    assert!(len([near[0] - 10 * M, near[1] - 5 * M]) < 3 * M, "{near:?}");
}

/// A point close before a wall, as where a road ends at the foot of a jetty, is ground, and wide enough for a round as wide
/// as the car; the car has room there in no heading. That is known before any way there is looked for, and the place
/// named is come to. A point it has room at in one heading, and one with no room anywhere near, are for the search.
#[test]
fn a_point_with_no_room_for_it_is_known_before_a_way_is_looked_for() {
    let stands = |ground: &Ground, to: Xz| {
        let mut s = Stand::new(ground.clone(), car(), to);
        let room = (0..1_000).find_map(|_| s.go(8)).expect("it ends");
        match room {
            Room::At(at) => {
                assert_eq!(at, to, "the point itself");
                None
            }
            Room::Full(near) => Some(near),
            Room::Taken(_) => panic!("nothing is kept: {room:?}"),
        }
    };
    let wall = yard(60, &[solid(52 * M, 0, M, 15 * M)]);
    let to = [49_800_000, 0];
    let mut s = Seek::new(wall.clone(), car(), at(0, 0, 90_000), to);
    let found = (0..10_000).find_map(|_| s.go(16)).expect("it ends");
    println!("driven: {} poses asked in vain, {found:?}", s.asked());
    assert!(!matches!(found, Found::Way(_)), "{found:?}");
    let near = stands(&wall, to).expect("another place");
    assert!(len([near[0] - to[0], near[1] - to[1]]) < 4 * M, "{near:?}");
    assert!(near.iter().all(|v| v % 100_000 == 0), "as it is said");
    let way = seek(&wall, &car(), at(0, 0, 90_000), near);
    assert!(matches!(way, Found::Way(_)), "{way:?}");
    // In the open; in a bay as wide as it needs; and in the middle of a block.
    let sides = [-1, 1].map(|k| solid(45 * M, k * 6_400_000, 6 * M, 4 * M));
    assert_eq!(stands(&wall, [20 * M, 0]), None);
    assert_eq!(stands(&yard(60, &sides), [45 * M, 0]), None);
    let block = yard(60, &[solid(40 * M, 0, 12 * M, 12 * M)]);
    assert_eq!(stands(&block, [40 * M, 0]), None);
}

/// Shut in on wide ground, and a way round a wall. No slice reads more of the ground than its share, so what else is asked
/// has its turn, and where slices end changes nothing of what is found.
#[test]
fn a_slice_reads_its_share_of_the_ground_and_changes_nothing() {
    let shut = yard(120, &[solid(10 * M, 0, 200_000, 21 * M)]);
    let round = yard(60, &[solid(10 * M, -2 * M, 200_000, 18 * M)]);
    for (ground, to, wide) in [(&shut, [100 * M, 0], true), (&round, [40 * M, 0], false)] {
        let found = [1, 5, 50].map(|slice| {
            let mut s = Seek::new(ground.clone(), bicycle(), at(0, 0, 0), to);
            let mut most = 0;
            let found = loop {
                let was = s.blocks.read;
                let found = s.go(slice);
                most = most.max(s.blocks.read - was);
                if let Some(found) = found {
                    break found;
                }
            };
            let all = s.blocks.read;
            println!("driven: {slice} poses a slice: {most} blocks in one, {all} in all");
            // The last block it goes on from, or the last pose, may have a few more about it.
            let share = slice * seek::BLOCKS_A_POSE;
            assert!(most <= share + 100, "{most} blocks in a slice");
            found
        });
        assert!(matches!(found[0], Found::None(Some(_))) == wide);
        assert!(found.iter().all(|f| *f == found[0]), "{found:?}");
    }
}

/// A search that ends because it may read or try no more never says that there is no way.
#[test]
fn a_search_cut_short_does_not_say_that_there_is_no_way() {
    let ground = yard(30, &[solid(10 * M, -2 * M, 200_000, 18 * M)]);
    let whole = Seek::new(ground.clone(), car(), at(0, 0, 0), [20 * M, 0]);
    let cut = [(5, usize::MAX), (usize::MAX, 50)].map(|(tries, left)| {
        let mut s = Seek::new(ground.clone(), car(), at(0, 0, 0), [20 * M, 0]);
        s.tries = s.tries.min(tries);
        s.most = s.most.min(left);
        s
    });
    let ends = |mut s: Seek| (0..10_000).find_map(|_| s.go(16)).expect("it ends");
    assert!(matches!(ends(whole), Found::Way(_)));
    for found in cut.map(ends) {
        assert!(matches!(found, Found::Unsure(_)), "{found:?}");
    }
}

#[test]
fn a_body_in_the_way_is_gone_round_and_its_own_place_is_no_wall() {
    let make = bicycle();
    // It stands where its own boxes cut the ground.
    let mut ground = yard(30, &[solid(0, 0, 275_000, 900_000)]);
    assert!(!ground.clear(&make, at(0, 0, 0)));
    // The yard leaves whole squares out: up to their far corner.
    ground.own = vec![solid(0, 0, 275_000 + 708_000, 900_000 + 708_000).ring];
    assert!(ground.clear(&make, at(0, 0, 0)));
    // A box beside it that its own cut hides is still in its way.
    ground.near = vec![solid(0, M, 100_000, 100_000)];
    assert!(!ground.clear(&make, at(0, 0, 0)));
    ground.near.clear();
    ground.about = vec![([5 * M, 0], 300_000)];
    let Found::Way(way) = seek(&ground, &make, at(0, 0, 90_000), [12 * M, 0]) else {
        panic!("round it");
    };
    let t = drives(&ground, &make, &way);
    let near = passing(&t, &make, 0, 0)
        .map(|(_, p)| make.off(p, [5 * M, 0]))
        .min()
        .unwrap();
    assert!(near >= 299_000, "{near} um from the body");
}

/// The same on ground cut as the world cuts it, round the thing itself (its box a hand narrower than its outline, as an
/// entry's is) and round a wall half a metre beside it: it drives off whichever way it is to go.
#[test]
fn it_drives_off_out_of_its_own_cut_in_the_walkers_ground() {
    use crate::ground::{HUMAN_RADIUS, Turn, cut_floor, scene};
    let far = 20 * M;
    for (make, name) in [(bicycle(), "bicycle"), (car(), "car"), (sofa(), "sofa")] {
        let own = solid(0, 0, make.half[0] - 100_000, make.half[1] - 50_000);
        let wall = solid(-make.half[0] - 600_000, 0, 100_000, 3 * M);
        let s = scene::Scene {
            surfaces: vec![scene::Surface {
                y: 0,
                ring: vec![[-far, -far], [far, -far], [far, far], [-far, far]],
            }],
            solids: vec![own.clone(), wall.clone()],
            ..Default::default()
        };
        let cut = cut_floor(&s, HUMAN_RADIUS, Turn::NONE).unwrap();
        let ground = Ground {
            surface: Surface::new(Id::new(Scope([1; 16]), 1).unwrap(), cut.pieces),
            tops: None,
            own: vec![own.ring],
            near: vec![wall],
            about: Vec::new(),
            from: Some(([0, 0], make.reach() + M)),
            roads: Arc::default(),
        };
        for to in [[0, 12 * M], [0, -12 * M], [12 * M, 0], [-12 * M, 0]] {
            let Found::Way(way) = seek(&ground, &make, at(0, 0, 0), to) else {
                panic!("the {name} does not drive off to {to:?}");
            };
            drives(&ground, &make, &way);
        }
    }
}

/// It books what it needs to come to a stand, and braking begun a step later ends within it; one that waits books only
/// where it stands; told of something in front it brakes short of it.
#[test]
fn it_books_the_ground_it_needs_to_come_to_a_stand() {
    let ground = yard(120, &[]);
    for make in [bicycle(), car(), sofa()] {
        let Found::Way(way) = seek(&ground, &make, at(0, 0, 90_000), [100 * M, 0]) else {
            panic!("a way");
        };
        let c = course(&way, &make, |_| 0, 0).unwrap();
        let on = |c: &Course| Moving {
            make: make.clone(),
            table: c.load().unwrap(),
            placed: 90_000,
        };
        let step = 50_000;
        for k in 0..c.within / step {
            let t = k * step;
            let [_, to] = on(&c).span(t);
            let m = on(&c);
            let braked = c
                .clocked(t + step, 0, m.within(t + step, Micros::MAX / 4))
                .unwrap();
            let [_, end] = on(&braked).span(t + step);
            assert!(end <= to, "{k}: {end} past {to}");
        }
        // A body 10 m on is seen when the booked ground reaches it, and the thing stands short of it.
        let body = [10 * M, 0];
        let seen = (0..).map(|k| k * step).find(|&t| {
            let m = on(&c);
            m.over(m.span(t)).meets(body, 300_000).is_some()
        });
        let t = seen.unwrap();
        let m = on(&c);
        let by = m.over(m.span(t)).meets(body, 300_000).unwrap();
        let braked = on(&c.clocked(t, 0, m.within(t, by)).unwrap());
        let [_, end] = braked.span(t);
        let stood = pose_of(&braked.table, 0, end);
        let off = make.off(stood, body);
        println!("driven: seen at {t} us, it stands {off} um short");
        assert!((280_000..1_500_000).contains(&off), "{off}");
        let still = on(&braked_at(&c, t, by, &m));
        assert_eq!(still.span(t + 60 * M), [end, end]);
        assert_eq!(still.over([end, end]).poses().count(), 1);
    }
}

/// The speed it goes at world time `t` on `table`, µm/s, along the ground.
fn speed(table: &Table, t: Micros) -> i64 {
    let (_, v) = table.at(t).unwrap();
    len([v.x, v.z])
}

/// The slowest it goes on `table` from world time `a` to `b`, µm/s.
fn slowest(table: &Table, a: Micros, b: Micros) -> i64 {
    let at = (0..=(b - a) / 50_000).map(|k| speed(table, a + k * 50_000));
    at.min().unwrap()
}

/// From piece to piece of `c` it brakes and speeds up no harder than at [`BRAKE`].
fn is_gentle(c: &Course) {
    let far = |k: usize| {
        let [a, b] = [c.stations[k].at, c.stations[k + 1].at];
        len([b.x - a.x, b.z - a.z])
    };
    for k in 0..c.stations.len() - 2 {
        let [p, q] = [k, k + 1].map(|k| i128::from(c.going.ways[k].pace));
        let by = (p * p - q * q).abs();
        let most = 2 * i128::from(BRAKE) * i128::from(far(k) + far(k + 1));
        assert!(by <= most + most / 100, "from {p} to {q} um/s at piece {k}");
    }
}

/// The bend of `by` from `from` on the circle of radius `turn`, ten degrees at a time, and `on` straight on.
fn round(from: Pose, turn: i64, by: i64, on: i64) -> Vec<Pose> {
    let mut way = vec![from];
    let side = by.signum() * 5_000;
    for _ in 0..by.abs() / 10_000 {
        let p = way[way.len() - 1];
        // The chord of ten degrees, along the way it faces half through it.
        let at = put(p.at, axes(p.yaw + side), [0, turn * 174_311 / 1_000_000]);
        let yaw = (p.yaw + 2 * side).rem_euclid(360_000);
        way.push(Pose { at, yaw });
    }
    let p = way[way.len() - 1];
    way.push(Pose {
        at: put(p.at, axes(p.yaw), [0, on]),
        ..p
    });
    way
}

/// Two ways of 100 m, one laid on to the other: before it brakes for the end of the first it goes on as if both had been
/// one from the start; while it brakes, from the speed it has; and what it went before stays as it was.
#[test]
fn a_way_laid_on_before_it_brakes_is_gone_without_a_stand() {
    let flat = |_: Xz| 0;
    let [first, on] = [[at(0, 0, 0), at(0, 100, 0)], [at(0, 100, 0), at(0, 200, 0)]];
    // With so many parts of its braking left before the end of the first, it goes on no slower than so many of its speed: a
    // slow thing's braking is only a piece or two.
    for (make, late) in [
        (sofa(), vec![]),
        (bicycle(), vec![(50, 30)]),
        (car(), vec![(50, 40), (25, 10)]),
    ] {
        let whole = course(&[first[0], on[1]], &make, flat, 0).unwrap();
        let c = course(&first, &make, flat, 0).unwrap();
        let table = c.load().unwrap();
        let brakes = make.speed * 1_000_000 / BRAKE;
        let early = [(brakes + 2_000_000, 90)].into_iter();
        for (left, least) in early.chain(late.iter().map(|(p, l)| (brakes * p / 100, *l))) {
            let by = c.within - left;
            let joined = join(&c, &table, by, &on, &make, flat).unwrap();
            let to = joined.load().unwrap();
            for t in (0..=by).step_by(50_000) {
                assert_eq!(table.at(t), to.at(t), "what is gone by {by} stays: at {t}");
            }
            let slow = slowest(&to, brakes, joined.within - brakes);
            println!("{left} us before its end: {slow} um/s at least");
            assert!(
                slow >= make.speed * least / 100,
                "{left} us before its end: {slow} um/s"
            );
            is_gentle(&joined);
            assert_eq!(pose_of(&to, 0, joined.within).at, on[1].at);
            if left > brakes {
                let late = joined.within - whole.within;
                assert!(
                    late.abs() < 100_000,
                    "as one from the start: {late} us later"
                );
            }
        }
        // Its last piece has begun: it stands at its end, as it was to.
        assert!(join(&c, &table, c.within - 1, &on, &make, flat).is_none());
        // Nor is anything laid on where it does not end.
        assert!(join(&c, &table, 0, &[at(0, 99, 0), on[1]], &make, flat).is_none());
    }
}

/// While it waits for somebody on its way, its clock at a stand, the way on is laid on all the same: it stands where it
/// did, and goes on over both once its clock runs.
#[test]
fn a_way_is_laid_on_while_it_waits() {
    let (make, flat) = (car(), |_: Xz| 0);
    let c = course(&[at(0, 0, 0), at(0, 100, 0)], &make, flat, 0).unwrap();
    let on = [at(0, 100, 0), at(0, 200, 0)];
    let m = Moving {
        make: make.clone(),
        table: c.load().unwrap(),
        placed: 0,
    };
    let waits = c.clocked(5_000_000, 0, m.brakes()).unwrap();
    let table = waits.load().unwrap();
    let t = 60_000_000;
    let stood = pose_of(&table, 0, table.phase(t).unwrap().0);
    let joined = join(&waits, &table, table.phase(t).unwrap().0, &on, &make, flat).unwrap();
    let to = joined.load().unwrap();
    assert_eq!(joined.going.clock, waits.going.clock);
    assert_eq!(pose_of(&to, 0, to.phase(t).unwrap().0), stood);
    // Nothing of it is let go while its clock stands.
    assert_eq!(since(&joined, &to, t), joined);
    let goes = joined.clocked(t, FULL_RATE, m.brakes()).unwrap();
    let to = goes.load().unwrap();
    let end = (t..)
        .step_by(1_000_000)
        .find(|t| to.phase(*t).unwrap().0 >= goes.within);
    let end = end.unwrap();
    let slow = slowest(&to, t + m.brakes(), end - m.brakes() - 1_000_000);
    assert!(slow >= make.speed * 9 / 10, "{slow} um/s");
    assert_eq!(pose_of(&to, 0, goes.within).at, on[1].at);
}

/// Laid on again and again it does not grow: the legs it has gone fall away, and from then on it is where it was to be at
/// every time.
#[test]
fn what_it_has_gone_falls_away() {
    let (make, flat) = (car(), |_: Xz| 0);
    let mut c = course(&[at(0, 0, 0), at(0, 100, 0)], &make, flat, 7_000_000).unwrap();
    let mut most = 0;
    for k in 1..=10 {
        let table = c.load().unwrap();
        // Eight seconds before it would stand it is told where to go on to: round a corner each time.
        let now = c.t0 + c.within - 8_000_000;
        let from = pose_of(&table, 0, c.within);
        let way = round(
            from,
            make.turn,
            if k % 2 == 0 { 40_000 } else { -40_000 },
            90 * M,
        );
        let by = table.phase(now).unwrap().0 + AHEAD;
        let joined = join(&c, &table, by, &way, &make, flat).unwrap();
        let long = joined.load().unwrap();
        let less = since(&joined, &long, now - 2_000_000);
        let short = less.load().unwrap();
        for t in (now - 2_000_000..now + 40_000_000).step_by(50_000) {
            assert_eq!(long.at(t), short.at(t), "after {k}: at {t}");
            assert_eq!(long.yaw(t), short.yaw(t), "after {k}: turned at {t}");
        }
        assert!(less.t0 <= now - 2_000_000);
        most = most.max(less.stations.len());
        // Once it is off, the turn at each corner is its slowest: it stands nowhere.
        let slow = slowest(&short, now, less.t0 + less.within - 6_000_000);
        is_gentle(&less);
        assert!(slow > 2 * M, "after {k} it goes {slow} um/s at least");
        c = less;
    }
    println!("{most} stations at most");
    assert!(most < 150, "{most} stations");
}

/// How far `p` is from the line through `way`, µm.
fn off_way(way: &[Pose], p: Xz) -> i64 {
    let off = |w: &[Pose]| {
        let [a, b] = [w[0].at, w[1].at];
        let d = [b[0] - a[0], b[1] - a[1]].map(i128::from);
        let q = [p[0] - a[0], p[1] - a[1]].map(i128::from);
        let l = (d[0] * d[0] + d[1] * d[1]).max(1);
        let on = (d[0] * q[0] + d[1] * q[1]).clamp(0, l);
        len([0, 1].map(|k| (q[k] - d[k] * on / l) as i64))
    };
    way.windows(2).map(off).min().unwrap()
}

/// How fast it goes at least while it turns on `way`, before which it comes 60 m straight on, µm/s.
fn in_bend(make: &Make, way: &[Pose]) -> i64 {
    let before = Pose {
        at: put(way[0].at, axes(way[0].yaw), [0, -60 * M]),
        yaw: way[0].yaw,
    };
    let whole: Vec<Pose> = std::iter::once(before).chain(way.iter().copied()).collect();
    let c = course(&whole, make, |_| 0, 0).unwrap();
    let t = c.load().unwrap();
    let yaw = |at: i64| t.yaw(at).unwrap();
    (0..c.within - 50_000)
        .step_by(50_000)
        .filter(|at| yaw(*at) != yaw(*at + 50_000))
        .map(|at| speed(&t, at))
        .min()
        .unwrap()
}

/// A slight bend is gone at full speed, a sharper one as fast as one that leads it a metre off the tightest one's line at
/// most.
#[test]
fn a_bend_is_as_wide_as_its_speed_wants() {
    let (from, ground) = (at(0, -18, 0), yard(30, &[]));
    // The point's side, 34 m on; how fast it goes through the bend at least and at most, µm/s.
    for (x, least, most) in [
        (100_000, 7_900_000, 8_000_000),
        (1_000_000, 7_900_000, 8_000_000),
        (4_000_000, 7_000_000, 8_000_000),
        (12_000_000, 4_000_000, 5_500_000),
    ] {
        let to = [x, 16 * M];
        let Found::Way(way) = seek(&ground, &car(), from, to) else {
            panic!("a way to {to:?}")
        };
        drives(&ground, &car(), &way);
        let tight = Seek::new(yard(30, &[]), car(), from, to);
        let mut line = vec![from];
        line.extend(tight.toward(from, to, car().turn).unwrap());
        let off = way.iter().map(|p| off_way(&line, p.at)).max().unwrap();
        let slow = in_bend(&car(), &way);
        println!("driven: {x} um aside over 34 m: {slow} um/s, {off} um off the tightest line");
        assert!((least..=most).contains(&slow), "{x}: {slow} um/s");
        assert!(off <= 1_050_000, "{x}: {off} um off it");
    }
}

/// Where something stands beside the bend that its speed wants, it takes one half as wide, and where that has no room
/// either the tightest.
#[test]
fn a_bend_is_no_wider_than_there_is_room() {
    let (from, to) = (at(0, -18, 0), [12 * M, 16 * M]);
    for (post, least, most) in [
        ([-1_200_000, -12_500_000], 3_000_000, 3_600_000),
        ([-700_000, -12_000_000], 2_500_000, 2_800_000),
    ] {
        let ground = yard(30, &[solid(post[0], post[1], 200_000, 200_000)]);
        let Found::Way(way) = seek(&ground, &car(), from, to) else {
            panic!("a way beside {post:?}")
        };
        drives(&ground, &car(), &way);
        let slow = in_bend(&car(), &way);
        println!("driven: beside {post:?}: {slow} um/s in its bend");
        assert!((least..=most).contains(&slow), "{post:?}: {slow} um/s");
    }
}

/// What lies up to 120 degrees off its front is onward, what lies behind it is not.
#[test]
fn what_is_onward_of_it() {
    let p = at(10, 10, 90_000);
    for (to, is) in [
        ([50, 10], true),
        ([10, 50], true),
        ([10, -30], true),
        ([0, 30], true),
        ([-30, 10], false),
        ([-10, 20], false),
    ] {
        assert_eq!(onward(p, to.map(|v| v * M)), is, "{to:?}");
    }
}

/// One whose entry, kept from before there was a most, says a speed and a bend past all measure goes by the most there is:
/// how it brakes, what it books and its way are reckoned as any other's.
#[test]
fn it_has_a_fastest_speed_and_a_widest_bend_whatever_its_entry_says() {
    let most = i64::MAX / 1_000 * 1_000;
    let boxes = [solid(0, 0, 900_000, 2_100_000)];
    let make = Make::new(&boxes, Vec::new(), Some(most), most).unwrap();
    assert_eq!((make.speed, make.turn), (FASTEST, WIDEST));
    let c = course(&[at(0, 0, 90_000), at(100, 0, 90_000)], &make, |_| 0, 0).unwrap();
    let m = Moving {
        make,
        table: c.load().unwrap(),
        placed: 90_000,
    };
    assert_eq!(m.brakes(), FASTEST / BRAKE * M);
    let [_, stands] = m.span(c.within / 2);
    assert!((c.within / 2..m.wants(c.within)[1]).contains(&stands));
    assert_eq!(car().speed, 8 * M, "one below it goes as fast as it says");
}

/// A thing on its way is given to another's search as the ground it needs to come to a stand, some thousand points. The
/// search finds its way past them, and of the most of them it is told by their place alone that they are far off.
#[test]
fn past_another_on_its_way_it_measures_only_what_is_near() {
    let (make, mut ground) = (car(), yard(120, &[]));
    let Found::Way(way) = seek(&ground, &make, at(0, 0, 0), [80 * M, 0]) else {
        panic!("a way");
    };
    let other = Moving {
        make: make.clone(),
        table: course(&way, &make, |_| 0, 0).unwrap().load().unwrap(),
        placed: 0,
    };
    // As it turns, and as it goes straight on.
    for t in [100_000, 6 * M] {
        let (points, r) = other.over(other.span(t)).points();
        ground.about = points.into_iter().map(|p| (p, r)).collect();
        let (of, mut all, mut near) = (ground.about.len(), 0, 0);
        for k in 0..1_000 {
            let p = at(k % 50 * 2, k / 50 - 10, k * 7_000 % 360_000);
            let apart = (ground.about.iter()).all(|(q, r)| make.off(p, *q) >= *r);
            assert_eq!(ground.apart(&make, p), apart, "{p:?}");
            let by = 2 * M;
            let told: Vec<_> = ground.about_near(p.at, by).collect();
            let within = |(q, r): &&(Xz, i64)| len([p.at[0] - q[0], p.at[1] - q[1]]) < r + by;
            for q in ground.about.iter().filter(within) {
                assert!(told.contains(q), "{q:?} is near {p:?}");
            }
            (all, near) = (all + of, near + told.len());
        }
        println!("driven: {of} points of another on its way, {near} of {all} measured");
        assert!(of > 500 && near * 20 < all, "{near} of {all}");
        let found = seek(&ground, &make, at(10, -15, 90_000), [90 * M, 15 * M]);
        assert!(matches!(found, Found::Way(_)), "past it: {found:?}");
    }
}

/// The room it needs between two walls: all of it, and its riders beside it.
#[test]
fn it_says_how_wide_its_way_is() {
    assert_eq!(car().lane(), 2_800_000 + 2 * (280_000 + CUT_ROOM * 1_000));
}

fn braked_at(c: &Course, t: Micros, by: Micros, m: &Moving) -> Course {
    c.clocked(t, 0, m.within(t, by)).unwrap()
}

/// A yard cut as the world cuts its ground, 30 m to every side, and heights where it has some.
fn cut_yard(walls: &[Solid], tops: Option<Terrain>) -> Ground {
    cut_square(30 * M, walls, tops)
}

/// The same, `far` to every side.
fn cut_square(far: i64, walls: &[Solid], tops: Option<Terrain>) -> Ground {
    use crate::ground::{HUMAN_RADIUS, Turn, cut_floor, scene};
    let s = scene::Scene {
        surfaces: vec![scene::Surface {
            y: 0,
            ring: vec![[-far, -far], [far, -far], [far, far], [-far, far]],
        }],
        solids: walls.to_vec(),
        ..Default::default()
    };
    let cut = cut_floor(&s, HUMAN_RADIUS, Turn::NONE).unwrap();
    Ground {
        surface: Surface::new(Id::new(Scope([1; 16]), 1).unwrap(), cut.pieces),
        tops: tops.map(std::sync::Arc::new),
        own: Vec::new(),
        near: Vec::new(),
        about: Vec::new(),
        from: None,
        roads: Arc::default(),
    }
}

/// Numbers that are the same on every machine.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, from: i64, to: i64) -> i64 {
        self.0 = (self.0)
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        from + ((self.0 >> 33) as i64) % (to - from + 1)
    }
}

/// Yard `n`: walls with gates a little narrower or wider than `make` needs, streets between houses, boxes strewn about
/// with a pen, or walls on a hillside; and a body or two standing in it.
fn strewn(n: u64, make: &Make) -> (Ground, String) {
    let (walls, hill, about, what) = plan(n, make);
    let mut ground = cut_yard(&walls, hill);
    ground.about = about;
    (ground, what)
}

/// A box in the frame of what stands at `p`: its middle `at`, `half` to its sides, turned by `by` besides.
fn beside(p: Pose, at: Xz, half: Xz, by: i64) -> Solid {
    let (to, own) = (put(p.at, axes(p.yaw), at), axes(p.yaw + by));
    let corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
    Solid {
        ring: corners.map(|c| put(to, own, [c[0] * half[0], c[1] * half[1]])),
        ..solid(0, 0, 1, 1)
    }
}

/// `ground` cut round `make` where it stands at `p` too (its boxes a hand narrower than its outline, as an entry's are),
/// as a driver has it who sets off from there; `solids` is every other box.
fn cut_round_it(far: i64, solids: &[Solid], hill: Option<Terrain>, make: &Make, p: Pose) -> Ground {
    let own = [make.half[0] - 100_000, make.half[1] - 50_000];
    let own = beside(p, make.middle, own, 0);
    let mut all = solids.to_vec();
    all.push(own.clone());
    let span = |r: &[Xz; 4], k: usize| {
        let on = r.map(|q| q[k]);
        (on.into_iter().min().unwrap(), on.into_iter().max().unwrap())
    };
    let meets = |s: &&Solid| {
        (0..2).all(|k| {
            let ((a, b), (c, d)) = (span(&own.ring, k), span(&s.ring, k));
            c <= b + M && d >= a - M
        })
    };
    Ground {
        near: solids.iter().filter(meets).cloned().collect(),
        from: Some((p.at, make.reach() + M)),
        own: vec![own.ring],
        ..cut_square(far, &all, hill)
    }
}

/// Yard `n` with the thing standing in it, its own boxes cut out of the ground, and one or two more close beside it,
/// from where they touch what it needs to 70 cm off: where it stands, or nothing where the yard has no room for it.
fn parked(n: u64, make: &Make) -> Option<(Ground, Pose, String)> {
    let (mut walls, hill, about, what) = plan(n, make);
    let (free, _) = strewn(n, make);
    let mut d = Dice(n * 104_729 + 41);
    let mut stand = || Pose {
        at: [0, 1].map(|_| d.roll(-25_000, 25_000) * 1_000),
        yaw: d.roll(0, 359) * 1_000,
    };
    let p = (0..200).map(|_| stand()).find(|p| free.clear(make, *p))?;
    let mut said = Vec::new();
    for _ in 0..d.roll(1, 2) {
        let half = [d.roll(75, 400), d.roll(75, 1_200)].map(|v| v * 1_000);
        let (k, by) = (d.roll(0, 1) as usize, d.roll(-20, 20) * 1_000);
        let gap = [100, 130, 160, 200, 250, 300, 400, 550, 700][d.roll(0, 8) as usize] * 1_000;
        let mut at = make.middle;
        at[k] += (make.half[k] + half[k] + gap) * (2 * d.roll(0, 1) - 1);
        let slide = make.half[1 - k] + half[1 - k];
        at[1 - k] += d.roll(-slide / 1_000, slide / 1_000) * 1_000;
        walls.push(beside(p, at, half, by));
        said.push(gap / 1_000);
    }
    let mut ground = cut_round_it(30 * M, &walls, hill, make, p);
    ground.about = about;
    let stands = ground.clear(make, p);
    stands.then(|| (ground, p, format!("{what}, beside it {said:?} mm")))
}

type Plan = (Vec<Solid>, Option<Terrain>, Vec<(Xz, i64)>, String);

/// What stands in yard `n`.
fn plan(n: u64, make: &Make) -> Plan {
    let mut d = Dice(n * 7_919 + 13);
    let mut walls = Vec::new();
    // What a gate leaves room for: each point of the thing, a body's room about it, and whoever steps off.
    let across = || make.spots.iter().chain(&make.stands).map(|s| s[0]);
    let need = across().max().unwrap() - across().min().unwrap() + 2 * 341_000;
    let gate = |d: &mut Dice, walls: &mut Vec<Solid>, x: i64| {
        let by = [-600, -150, -60, -20, 5, 20, 60, 150, 600, 3_000][d.roll(0, 9) as usize] * 1_000;
        let wide = (need + by).max(300_000);
        let z = d.roll(-20 * M, 20 * M);
        let (lo, hi) = (z - wide / 2, z + wide / 2);
        for (a, b) in [(-31 * M, lo), (hi, 31 * M)] {
            walls.push(solid(x, (a + b) / 2, 150_000, (b - a) / 2));
        }
        by / 1_000
    };
    let mut hill = None;
    let what = match n % 4 {
        0 | 3 => {
            let by = [-8, 8].map(|x| gate(&mut d, &mut walls, x * M));
            if n % 4 == 3 {
                let (run, at) = (d.roll(4, 12), d.roll(-15, 15) * M);
                hill = Some(Terrain::shaped(move |x: i64, z: i64| {
                    (3 * M - (x + z / 2 - at).abs() / run).max(0)
                }));
            }
            format!(
                "gates {by:?} mm over what it needs, hill {}",
                hill.is_some()
            )
        }
        1 => {
            let street = need + d.roll(-300, 3_000) * 1_000;
            let (half, mut x) = (4 * M, -26 * M);
            while x < 28 * M {
                let mut z = -26 * M;
                while z < 28 * M {
                    if d.roll(0, 9) > 0 {
                        walls.push(solid(x, z, half, half));
                    }
                    z += 2 * half + street;
                }
                x += 2 * half + street;
            }
            format!("streets {street} um wide")
        }
        _ => {
            for _ in 0..d.roll(5, 40) {
                let at = [0, 1].map(|_| d.roll(-28_000, 28_000) * 1_000);
                let half = [0, 1].map(|_| d.roll(100, 2_500) * 1_000);
                walls.push(solid(at[0], at[1], half[0], half[1]));
            }
            "strewn".to_owned()
        }
    };
    let mut about = Vec::new();
    for _ in 0..d.roll(0, 2) {
        let at = [0, 1].map(|_| d.roll(-25_000, 25_000) * 1_000);
        about.push((at, 380_000));
    }
    (walls, hill, about, what)
}

/// Poses about `p`, up to `by` off it, the most of them turned nearly as it is.
fn about(d: &mut Dice, p: Pose, by: i64) -> Pose {
    let wide = [2, 10, 180][d.roll(0, 2) as usize] * 1_000;
    Pose {
        at: [0, 1].map(|k| p.at[k] + d.roll(-by, by)),
        yaw: (p.yaw + d.roll(-wide, wide)).rem_euclid(360_000),
    }
}

/// Whatever ground a thing has room on, however it stands, is in no block that is shut to it: only so is it a proof that
/// there is no way where the free blocks join nothing.
#[test]
fn where_it_has_room_no_block_is_shut() {
    let mut room = 0;
    for n in 0..16 {
        for make in [bicycle(), car(), sofa()] {
            let (ground, what) = strewn(n, &make);
            let mut blocks = blocks::Blocks::new(&make);
            let mut d = Dice(n + 5);
            for _ in 0..1_500 {
                let p = Pose {
                    at: [0, 1].map(|_| d.roll(-29_000_000, 29_000_000)),
                    yaw: d.roll(0, 359_999),
                };
                if ground.clear(&make, p) {
                    room += 1;
                    let (b, free) = blocks.find(&ground, make.mid(p));
                    assert!(free, "{n} ({what}): {p:?} is in {b:?}");
                }
            }
        }
    }
    println!("driven: room at {room} poses");
    assert!(room > 5_000);
}

/// The same where it stands, in what its own boxes cut out of the ground and close by, with something beside it.
#[test]
fn beside_something_no_block_it_has_room_in_is_shut() {
    let (mut yards, mut room, mut shut) = (0, 0, 0);
    for n in 0..120 {
        for make in [bicycle(), car(), sofa()] {
            let Some((ground, from, what)) = parked(n, &make) else {
                continue;
            };
            yards += 1;
            let mut blocks = blocks::Blocks::new(&make);
            let mut d = Dice(n + 5);
            for k in 0..400 {
                let p = match k {
                    0 => from,
                    _ => about(&mut d, from, [50_000, 400_000, 1_500_000][k % 3]),
                };
                let (b, free) = blocks.find(&ground, make.mid(p));
                if ground.clear(&make, p) {
                    room += 1;
                    assert!(free, "{n} ({what}): {p:?} is in {b:?}");
                }
                shut += u32::from(!free);
            }
        }
    }
    println!("driven: {yards} parked, room at {room} poses, {shut} in blocks that are shut");
    assert!(yards > 100 && room > 10_000 && shut > 1_000);
}

/// The search asks first where the ground ends, and only near that of each point of the thing: it finds room at the same
/// poses.
#[test]
fn where_the_ground_ends_says_what_each_point_says() {
    let (mut room, mut steep) = (0, 0);
    for n in 0..24 {
        for make in [bicycle(), car(), sofa()] {
            let (mut ground, what) = strewn(n, &make);
            if n % 2 == 1 {
                // Rises of one in 5 to one in 25, and of one in 6 and a little: across, and aslant.
                let (run, along) = (
                    [500, 595, 605, 620, 700, 2_500][(n / 2 % 6) as usize],
                    n / 12,
                );
                let rise = move |x: i64, z: i64| (x + along as i64 * z + 60 * M) * 100 / run;
                ground.tops = Some(Terrain::shaped(rise).into());
            }
            let mut s = Seek::new(ground.clone(), make.clone(), at(0, 0, 0), [M, M]);
            let mut d = Dice(n + 9);
            for _ in 0..1_000 {
                let p = Pose {
                    at: [0, 1].map(|_| d.roll(-29_000_000, 29_000_000)),
                    yaw: d.roll(0, 359_999),
                };
                let is = ground.clear(&make, p);
                assert_eq!(s.clear(p), is, "{n} ({what}): {p:?}");
                room += u32::from(is);
                steep += u32::from(!is);
            }
        }
    }
    println!("driven: room at {room} poses, none at {steep}");
    assert!(room > 5_000 && steep > 5_000);
}

/// The same where it stands, in what its own boxes cut out of the ground and close by, with something beside it.
#[test]
fn beside_something_it_is_asked_what_each_point_says() {
    let (mut room, mut none) = (0, 0);
    for n in 0..60 {
        for make in [bicycle(), car(), sofa()] {
            let Some((ground, from, what)) = parked(n, &make) else {
                continue;
            };
            let mut s = Seek::new(ground.clone(), make.clone(), from, [M, M]);
            let mut d = Dice(n + 9);
            for k in 0..400 {
                let p = about(&mut d, from, [50_000, 400_000, 1_500_000][k % 3]);
                let is = ground.clear(&make, p);
                assert_eq!(s.clear(p), is, "{n} ({what}): {p:?}");
                room += u32::from(is);
                none += u32::from(!is);
            }
        }
    }
    println!("driven: room at {room} poses, none at {none}");
    assert!(room > 10_000 && none > 5_000);
}

/// The middle one of three that stand side by side, close to one another, goes straight on or back, wherever on the
/// ground's own squares they stand.
#[test]
fn the_middle_one_of_a_row_drives_off() {
    for (make, gaps) in [(bicycle(), [70, 150]), (car(), [160, 300])] {
        for gap in gaps {
            for k in 0..64 {
                let place = [k % 8, k / 8].map(|v| v * 1_015_625);
                let p = Pose { at: place, yaw: 0 };
                let half = [make.half[0] - 100_000, make.half[1] - 50_000];
                let next = 2 * make.half[0] + gap * 1_000;
                let row = [-next, next].map(|x| beside(p, [x, 0], half, 0));
                let ground = cut_round_it(24 * M, &row, None, &make, p);
                assert!(
                    ground.clear(&make, p),
                    "{gap} mm apart it has no room at all"
                );
                for to in [10 * M, -10 * M] {
                    let to = [place[0], place[1] + to];
                    match seek(&ground, &make, p, to) {
                        Found::Way(way) => drop(drives(&ground, &make, &way)),
                        other => panic!("{gap} mm apart, at {place:?}, to {to:?}: {other:?}"),
                    }
                }
            }
        }
    }
}

/// Shut in before and behind and free to its side, where it cannot go: it has no room to move off, and that is said.
#[test]
fn what_has_not_one_step_to_go_is_told_so() {
    let (make, p) = (car(), at(0, 0, 0));
    let ends = [-1, 1].map(|s| beside(p, [0, s * (make.half[1] + 700_000)], [M, 500_000], 0));
    let ground = cut_round_it(24 * M, &ends, None, &make, p);
    assert!(ground.clear(&make, p));
    let found = seek(&ground, &make, p, [10 * M, 0]);
    assert!(matches!(found, Found::None(None)), "{found:?}");
}

/// Against the search as it was before, on yards and streets of every kind (`YARDS` of them): each way found is driven;
/// where that one finds a way it is never said that there is none; and wherever the two differ it is printed.
#[test]
#[allow(clippy::disallowed_methods)]
fn it_says_no_way_only_where_the_slow_search_finds_none() {
    let of = |name: &str, n: u64| std::env::var(name).map_or(n, |n| n.parse().expect("a number"));
    let mut count: std::collections::BTreeMap<(&str, &str), usize> = Default::default();
    let (mut quick, mut slow, mut longest) = (0, 0, 0);
    let mut rooms = 0;
    // Of the ways that both find: how long they are in all, mm, and the most one is longer now, in hundredths.
    let (mut long, mut more) = ([0, 0], 0);
    // `PARKED`: only the yards it stands in with its own boxes cut out of the ground and others beside them, or none.
    let (from, to, only) = (of("FROM", 0), of("YARDS", 12), of("PARKED", 2));
    let yards = (0..2).filter(|p| only == 2 || *p == only);
    for (parked_in, n) in yards.flat_map(|p| (from..to).map(move |n| (p == 1, n))) {
        for (make, name) in [(bicycle(), "bicycle"), (car(), "car"), (sofa(), "sofa")] {
            let mut d = Dice(n + 77);
            let mut stand = || Pose {
                at: [0, 1].map(|_| d.roll(-27_000, 27_000) * 1_000),
                yaw: d.roll(0, 359) * 1_000,
            };
            let begins = if parked_in {
                parked(n, &make)
            } else {
                let (ground, what) = strewn(n, &make);
                let from = (0..200).map(|_| stand()).find(|p| ground.clear(&make, *p));
                from.map(|p| (ground, p, what))
            };
            let Some((ground, from, what)) = begins else {
                continue;
            };
            let to = stand().at;
            let begun = std::time::Instant::now();
            let mut s = Seek::new(ground.clone(), make.clone(), from, to);
            let new = (0..100_000).find_map(|_| s.go(8)).expect("it ends");
            let took = begun.elapsed().as_micros();
            let s = judge::Seek::new(ground.clone(), make.clone(), from, to);
            let mut s = s.at_most(1_000);
            let old = (0..100_000).find_map(|_| s.go(8)).expect("it ends");
            let took_old = begun.elapsed().as_micros() - took;
            (quick, slow, longest) = (quick + took, slow + took_old, longest.max(took));
            let says = |f: &Found| match f {
                Found::Way(_) => "a way",
                Found::None(_) => "no way",
                Found::Unsure(_) => "none in time",
                Found::Full(_) | Found::Taken(_) | Found::Kept(_) => "no room there",
            };
            // Where either comes to, it has room: that is never told to have none.
            if matches!(new, Found::Way(_)) || matches!(old, Found::Way(_)) {
                let mut s = Stand::new(ground.clone(), make.clone(), to);
                let full = (0..1_000).find_map(|_| s.go(8)).expect("it ends");
                assert_eq!(full, Room::At(to), "{to:?} has room");
                rooms += 1;
            }
            let goes = |f: &Found| match f {
                Found::Way(w) => {
                    let w = w.windows(2);
                    w.map(|w| len([w[1].at[0] - w[0].at[0], w[1].at[1] - w[0].at[1]]))
                        .sum()
                }
                _ => 0,
            };
            if let Found::Way(way) = &new
                && way.len() > 1
            {
                drives(&ground, &make, way);
            }
            let (a, b) = (says(&old), says(&new));
            *count.entry((a, b)).or_default() += 1;
            let far = [goes(&old), goes(&new)].map(|v| v / 1_000);
            if (a, b) == ("a way", "a way") {
                long = [long[0] + far[0], long[1] + far[1]];
                more = more.max((far[1] - far[0]) * 100 / far[0].max(1_000));
            }
            if a != b || far[1] > far[0] * 12 / 10 + 2_000 {
                println!(
                    "driven: DIFFERS yard {n}, {name}, {what}: {a} ({} mm, {took_old} us), now {b} ({} mm, {took} us); {from:?} to {to:?}",
                    far[0], far[1]
                );
            }
            assert!(
                (a, b) != ("a way", "no way"),
                "yard {n}, {name}, {what}: {from:?} to {to:?}"
            );
        }
    }
    println!(
        "driven: before and now {count:?}; {slow} us before, {quick} us now, the longest {longest} us; the ways both find are {} mm in all before and {} now, one at most {more} per cent longer",
        long[0], long[1]
    );
    println!("driven: a way there was found {rooms} times, and it had room there each time");
}

/// Where the car of the served test (`v2/crates/worldd/tests/driven.rs`) stood when it was stopped on its first way, how it
/// was turned, and where the one who got out stood then, µm and mdeg. At the first 23 the search for its next way once
/// came to its limit.
const STOPS: [(Xz, i64, Xz); 62] = [
    ([9_494_709, -40_454_683], 181_379, [11_279_497, -40_651_083]),
    ([9_491_272, -40_597_421], 181_379, [11_276_060, -40_793_821]),
    ([9_487_834, -40_740_158], 181_379, [11_272_622, -40_936_558]),
    ([9_484_397, -40_882_895], 181_379, [11_269_185, -41_079_295]),
    ([9_458_295, -41_293_385], 183_488, [11_234_646, -41_555_334]),
    ([9_442_468, -41_422_216], 185_144, [11_210_507, -41_735_390]),
    ([9_410_813, -41_679_877], 188_454, [11_157_821, -42_094_612]),
    ([9_394_986, -41_808_708], 190_110, [11_129_279, -42_273_755]),
    ([9_379_158, -41_937_539], 191_765, [11_099_297, -42_452_480]),
    ([9_355_361, -42_064_878], 193_419, [11_059_919, -42_629_255]),
    ([9_087_319, -43_004_578], 196_362, [10_760_653, -43_655_728]),
    ([8_816_665, -43_926_462], 196_362, [10_489_999, -44_577_612]),
    ([8_769_580, -44_086_840], 196_362, [10_442_914, -44_737_990]),
    ([8_508_576, -44_975_856], 196_362, [10_181_910, -45_627_006]),
    ([8_397_075, -45_355_645], 196_362, [10_070_409, -46_006_795]),
    ([8_338_727, -45_554_384], 196_362, [10_012_061, -46_205_534]),
    ([8_280_380, -45_753_124], 196_362, [9_953_714, -46_404_274]),
    ([8_036_149, -46_585_010], 196_362, [9_709_483, -47_236_160]),
    ([7_972_924, -46_800_362], 196_362, [9_646_258, -47_451_512]),
    ([7_909_699, -47_015_715], 196_362, [9_583_033, -47_666_865]),
    ([7_707_394, -47_704_792], 196_362, [9_380_728, -48_355_942]),
    ([7_569_116, -48_175_785], 196_362, [9_242_450, -48_826_935]),
    ([6_810_443, -50_759_931], 196_362, [8_483_777, -51_411_081]),
    ([9_480_959, -41_025_632], 181_379, [11_265_747, -41_222_032]),
    ([9_474_123, -41_164_554], 181_833, [11_257_298, -41_375_091]),
    ([9_426_641, -41_551_046], 186_799, [11_184_899, -41_915_153]),
    ([9_322_860, -42_190_590], 195_073, [11_010_418, -42_803_932]),
    ([9_288_648, -42_318_823], 196_362, [10_961_982, -42_969_973]),
    ([9_248_382, -42_455_974], 196_362, [10_921_716, -43_107_124]),
    ([9_208_116, -42_593_125], 196_362, [10_881_450, -43_244_275]),
    ([9_167_850, -42_730_276], 196_362, [10_841_184, -43_381_426]),
    ([9_127_585, -42_867_427], 196_362, [10_800_919, -43_518_577]),
    ([9_047_053, -43_141_729], 196_362, [10_720_387, -43_792_879]),
    ([9_005_004, -43_284_953], 196_362, [10_678_338, -43_936_103]),
    ([8_957_919, -43_445_331], 196_362, [10_631_253, -44_096_481]),
    ([8_910_835, -43_605_708], 196_362, [10_584_169, -44_256_858]),
    ([8_863_750, -43_766_085], 196_362, [10_537_084, -44_417_235]),
    ([8_720_654, -44_253_489], 196_362, [10_393_988, -44_904_639]),
    ([8_667_635, -44_434_081], 196_362, [10_340_969, -45_085_231]),
    ([8_614_615, -44_614_672], 196_362, [10_287_949, -45_265_822]),
    ([8_561_596, -44_795_264], 196_362, [10_234_930, -45_446_414]),
    ([8_455_422, -45_156_905], 196_362, [10_128_756, -45_808_055]),
    ([8_222_033, -45_951_864], 196_362, [9_895_367, -46_603_014]),
    ([8_162_599, -46_154_305], 196_362, [9_835_933, -46_805_455]),
    ([8_099_374, -46_369_657], 196_362, [9_772_708, -47_020_807]),
    ([7_842_895, -47_243_258], 196_362, [9_516_229, -47_894_408]),
    ([7_775_145, -47_474_025], 196_362, [9_448_479, -48_125_175]),
    ([7_639_643, -47_935_559], 196_362, [9_312_977, -48_586_709]),
    ([7_497_126, -48_420_995], 196_362, [9_170_460, -49_072_145]),
    ([7_425_135, -48_666_204], 196_362, [9_098_469, -49_317_354]),
    ([7_353_145, -48_911_414], 196_362, [9_026_479, -49_562_564]),
    ([7_278_101, -49_167_023], 196_362, [8_951_435, -49_818_173]),
    ([7_202_107, -49_425_870], 196_362, [8_875_441, -50_077_020]),
    ([7_126_113, -49_684_716], 196_362, [8_799_447, -50_335_866]),
    ([7_049_832, -49_944_538], 196_362, [8_723_166, -50_595_688]),
    ([6_970_036, -50_216_336], 196_362, [8_643_370, -50_867_486]),
    ([6_890_239, -50_488_134], 196_362, [8_563_573, -51_139_284]),
    ([6_728_601, -51_038_698], 196_362, [8_401_935, -51_689_848]),
    ([6_645_175, -51_322_855], 196_362, [8_318_509, -51_974_005]),
    ([6_561_750, -51_607_013], 196_362, [8_235_084, -52_258_163]),
    ([6_216_906, -52_781_598], 196_362, [7_890_240, -53_432_748]),
    ([6_036_480, -53_396_152], 196_362, [7_709_814, -54_047_302]),
];

/// An open car, and where its four riders step off.
fn open_car() -> Make {
    let stands = [[1_200, 150], [-1_200, 150], [1_200, -750], [-1_200, -750]];
    let stands = stands.map(|s: Xz| s.map(|v| v * 1_000)).to_vec();
    let boxes = [solid(0, 0, 850_000, 1_850_000)];
    Make::new(&boxes, stands, Some(4_500_000), 9 * M).unwrap()
}

/// It finds a way from `p` to `to` past those who stand `about` it, and drives it, whether or not the walkers' ground is cut
/// round it by now: for how many poses the ground was asked at most.
fn drives_on(far: i64, walls: &[Solid], p: Pose, about: &[Xz], to: Xz) -> usize {
    let make = open_car();
    let own = beside(p, [0, 0], [850_000, 1_850_000], 0);
    let with_it: Vec<Solid> = walls.iter().chain([&own]).cloned().collect();
    let cut = Ground {
        own: vec![own.ring],
        ..cut_square(far, &with_it, None)
    };
    let asked = [cut_square(far, walls, None), cut].map(|ground| {
        let ground = Ground {
            from: Some((p.at, make.reach() + M)),
            about: about.iter().map(|q| (*q, 300_000)).collect(),
            ..ground
        };
        let mut s = Seek::new(ground.clone(), make.clone(), p, to);
        let found = (0..100_000).find_map(|_| s.go(16)).expect("it ends");
        let Found::Way(way) = found else {
            panic!(
                "from {p:?}, {about:?} beside it, {} poses asked: {found:?}",
                s.asked()
            )
        };
        drives(&ground, &make, &way);
        s.asked()
    });
    asked[0].max(asked[1])
}

/// Stopped on its way, one of its riders beside it where they got out, it finds its way on from every place, and nowhere
/// near the search's limit.
#[test]
fn it_drives_on_from_wherever_it_was_stopped() {
    let walls = [
        ([45_000, -300_000], [100, 100]),
        ([25_000, -100_000], [30_000, 200]),
        ([-20_000, -60_000], [4_000, 100]),
        ([-20_000, -68_000], [4_000, 100]),
        ([-24_000, -64_000], [100, 4_000]),
        ([-16_000, -64_000], [100, 4_000]),
        ([-2_100, -50_000], [1_000, 5_000]),
        ([2_100, -50_000], [1_000, 5_000]),
    ];
    let walls = walls.map(|(at, half): (Xz, Xz)| {
        solid(
            at[0] * 1_000,
            at[1] * 1_000,
            half[0] * 1_000,
            half[1] * 1_000,
        )
    });
    let asked = STOPS.map(|(at, yaw, out)| {
        let to = [330 * M, -330 * M];
        drives_on(345 * M, &walls, Pose { at, yaw }, &[out], to)
    });
    println!("driven: {asked:?} poses asked");
    assert!(asked.iter().all(|n| *n < 25_000), "{asked:?}");
}

/// The same whichever way it faces, with one of its riders beside it or all four.
#[test]
fn it_drives_on_past_those_who_stand_beside_it() {
    let stands = open_car().stands;
    for yaw in (0..360).step_by(15) {
        let p = at(0, 0, yaw * 1_000);
        for out in [&[1][..], &[0, 1, 2, 3]] {
            let about = out.iter().map(|k| put(p.at, axes(p.yaw), stands[*k]));
            let about: Vec<Xz> = about.collect();
            drives_on(170 * M, &[], p, &about, [150 * M, -60 * M]);
        }
    }
}
