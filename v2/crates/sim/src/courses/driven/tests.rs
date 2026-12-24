//! What the search and the course of a driven thing hold to (#4932), on a yard cut as the walkers' ground is: squares of
//! half a metre, one left out wherever a body could not stand.
use super::*;
use crate::ground::Piece;
use replica::ids::{Id, Scope};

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
    assert_eq!(ground.first_blocked(make, &t, way[0].yaw), None);
    let end = way[way.len() - 1];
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
        // A bend of a quarter turn at most in eight pieces and one straight.
        assert!(way.len() <= 11, "{name}: {} poses", way.len());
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

/// Shut in on wide ground, all of which is read before that is known; and a way round a wall. No slice reads more of
/// the ground than its share, so what else is asked has its turn, and where slices end changes nothing of what is found.
#[test]
fn a_slice_reads_its_share_of_the_ground_and_changes_nothing() {
    let shut = yard(120, &[solid(10 * M, 0, 200_000, 21 * M)]);
    let round = yard(60, &[solid(10 * M, -2 * M, 200_000, 18 * M)]);
    for (ground, to, wide) in [(&shut, [100 * M, 0], true), (&round, [40 * M, 0], false)] {
        let found = [1, 5, 100_000].map(|slice| {
            let mut s = Seek::new(ground.clone(), bicycle(), at(0, 0, 0), to);
            let read = |s: &Seek| {
                let out = s.out.as_ref().map_or(0, |o| o.0.done.len());
                s.guide.done.len() + out
            };
            let (mut most, mut all) = (0, 0);
            let found = loop {
                let was = read(&s);
                let found = s.go(slice);
                let now = read(&s).saturating_sub(was);
                (most, all) = (most.max(now), all + now);
                if let Some(found) = found {
                    break found;
                }
            };
            println!("driven: {slice} poses a slice: {most} squares in one, {all} in all");
            assert!(most <= slice * SQUARES_A_POSE, "{most} squares in a slice");
            assert!(all > 10_000 || !wide, "all of the ground: {all}");
            found
        });
        assert!(matches!(found[0], Found::None(Some(_))) == wide);
        assert!(found.iter().all(|f| *f == found[0]), "{found:?}");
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

fn braked_at(c: &Course, t: Micros, by: Micros, m: &Moving) -> Course {
    c.clocked(t, 0, m.within(t, by)).unwrap()
}

/// TRIAL, never merged: what a search costs in a town of 100 houses of 16 m with streets of 6 m, a field about it, and one
/// closed yard, cut in squares of 16 m as the walkers' open ground is.
#[test]
#[ignore = "a measure"]
#[allow(clippy::disallowed_methods)]
fn what_a_search_costs_in_a_town() {
    use crate::ground::{HUMAN_RADIUS, scene};
    let mut solids = Vec::new();
    for i in 0..10 {
        for j in 0..10 {
            let (x, z) = ((11 + 22 * i) * M, (11 + 22 * j) * M);
            if (i, j) == (5, 5) {
                solids.push(solid(x, z - 7_900_000, 8 * M, 100_000));
                solids.push(solid(x, z + 7_900_000, 8 * M, 100_000));
                solids.push(solid(x - 7_900_000, z, 100_000, 8 * M));
                solids.push(solid(x + 7_900_000, z, 100_000, 8 * M));
            } else {
                solids.push(solid(x, z, 8 * M, 8 * M));
            }
        }
    }
    // A yard whose gate it is not too wide for, with a wall behind the gate it is too long to turn before.
    solids.retain(|s| s.ring[0] != [(33 - 8) * M, (55 - 8) * M]);
    let (x, z) = (33 * M, 55 * M);
    solids.push(solid(x, z - 7_900_000, 8 * M, 100_000));
    solids.push(solid(x, z + 7_900_000, 8 * M, 100_000));
    solids.push(solid(x + 7_900_000, z, 100_000, 8 * M));
    solids.push(solid(x - 7_900_000, z - 4_650_000, 100_000, 3_350_000));
    solids.push(solid(x - 7_900_000, z + 4_650_000, 100_000, 3_350_000));
    solids.push(solid(x - 5_100_000, z, 100_000, 5 * M));
    let begun = std::time::Instant::now();
    let far = [-48 * M, 720 * M];
    let town = crate::ground::OpenGround::prepare(
        &scene::Scene {
            surfaces: vec![scene::Surface {
                y: 0,
                ring: vec![[far[0], far[0]], [far[1], far[0]], [far[1], far[1]], [far[0], far[1]]],
            }],
            solids,
            ..Default::default()
        },
        HUMAN_RADIUS,
    )
    .unwrap();
    let pieces: Vec<Piece> = (town.cut_all(4).into_iter()).flat_map(|(_, p)| p.pieces).collect();
    println!("COST the town is cut in {} ms, {} pieces", begun.elapsed().as_millis(), pieces.len());
    let ground = Ground {
        surface: Surface::new(Id::new(Scope([1; 16]), 1).unwrap(), pieces),
        tops: None,
        own: Vec::new(),
        near: Vec::new(),
        about: Vec::new(),
        from: None,
    };
    let street = |i: i64, j: i64| at(22 * i, 22 * j, 0);
    let to = |i: i64, j: i64| [22 * i * M, 22 * j * M];
    let yard = [121 * M, 121 * M];
    let within = Pose { at: yard, yaw: 0 };
    for (make, name) in [(bicycle(), "bicycle"), (car(), "car")] {
        for (what, from, to) in [
            ("one street on", street(1, 1), to(1, 3)),
            ("across the town, 240 m", street(1, 1), to(9, 8)),
            ("across the field, 500 m", street(0, 0), [-30 * M, 500 * M]),
            ("into a closed yard", street(1, 1), yard),
            ("into a house", street(1, 1), [77 * M, 99 * M]),
            ("out of a closed yard", within, to(1, 1)),
            ("through a gate and round a corner", street(1, 1), [36 * M, 55 * M]),
        ] {
            let begun = std::time::Instant::now();
            let mut s = Seek::new(ground.clone(), make.clone(), from, to);
            let (mut n, mut most) = (0, 0);
            let found = loop {
                let one = std::time::Instant::now();
                let f = s.go(8);
                most = most.max(one.elapsed().as_micros());
                n += 1;
                if let Some(f) = f {
                    break f;
                }
            };
            let all = begun.elapsed().as_micros();
            let let_go = std::time::Instant::now();
            drop(s);
            let said = match found {
                Found::Way(w) => format!("a way of {} poses", w.len()),
                Found::None(p) => format!("none, nearest {p:?}"),
            };
            println!(
                "COST {name} {what}: {:.1} ms in {n} slices, the longest {:.1} ms, let go in {:.1} ms: {said}",
                all as f64 / 1e3,
                most as f64 / 1e3,
                let_go.elapsed().as_micros() as f64 / 1e3
            );
        }
    }
}
