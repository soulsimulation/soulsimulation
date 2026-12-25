//! A second read of the road rule (#4932): rows that say what a driven thing gets with roads and what it got without them.
//! They print; only a way that goes where there is no room fails.
#![allow(clippy::disallowed_methods)]
use super::*;
use std::time::Instant;

/// Whole numbers that are the same on every machine.
struct Dice(u64);
impl Dice {
    fn to(&mut self, n: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as i64
    }
    fn from(&mut self, a: i64, b: i64) -> i64 {
        a + self.to(b - a + 1)
    }
}

fn mm_road(line: &[[i64; 2]], wide: i64) -> Road {
    Road {
        line: line.iter().map(|p| p.map(|v| v * 1_000)).collect(),
        wide: wide * 1_000,
        both: true,
        left: false,
    }
}

fn searched(ground: &Ground, make: &Make, from: Pose, to: Xz) -> (Found, u128) {
    let t = Instant::now();
    let mut s = Search::new(ground.clone(), make.clone(), from, to);
    let found = (0..2_000_000).find_map(|_| s.go(8)).expect("it ends");
    (found, t.elapsed().as_millis())
}

fn without(ground: &Ground) -> Ground {
    Ground {
        roads: Arc::default(),
        ..ground.clone()
    }
}

/// Driven as its course goes: its poses, how many milliseconds it takes, and where it turns by 10 degrees or more in a tick;
/// `None` where it has no room somewhere.
struct Driven {
    poses: Vec<Pose>,
    ms: i64,
    jumps: Vec<(Pose, Pose)>,
}

fn driven(ground: &Ground, make: &Make, way: &[Pose]) -> Option<Driven> {
    let c = course(way, make, |p| ground.height(p), 7 * M).unwrap();
    let t = c.load().unwrap();
    if ground.first_blocked(make, &t, way[0].yaw).is_some() {
        return None;
    }
    let at: Vec<Pose> = (0..=c.within / 50_000)
        .map(|n| pose_of(&t, 0, n * 50_000))
        .collect();
    let jumps = at.windows(2).filter(|w| turn(w[0].yaw, w[1].yaw).abs() >= 10_000);
    Some(Driven {
        poses: passing(&t, make, way[0].yaw, 0).map(|p| p.1).collect(),
        ms: c.within / 1_000,
        jumps: jumps.map(|w| (w[0], w[1])).collect(),
    })
}

fn metres(way: &[Pose]) -> i64 {
    way.windows(2)
        .map(|w| len([0, 1].map(|k| w[1].at[k] - w[0].at[k])))
        .sum::<i64>()
        / M
}

fn off(a: Xz, b: Xz) -> i64 {
    len([a[0] - b[0], a[1] - b[1]])
}

fn says(found: &Found) -> String {
    match found {
        Found::Way(w) => format!("way of {} poses", w.len()),
        Found::None(n) => format!("none, nearest {:?}", n.map(|p| p.map(|v| v / 1_000))),
        Found::Unsure(n) => format!("unsure, nearest {:?}", n.map(|p| p.map(|v| v / 1_000))),
    }
}

/// One drive with roads and without: what came of it, in a line.
fn row(name: &str, ground: &Ground, make: &Make, from: Pose, to: Xz) -> [Option<Vec<Pose>>; 2] {
    let both = [ground.clone(), without(ground)].map(|g| {
        let (found, ms) = searched(&g, make, from, to);
        let way = match &found {
            Found::Way(w) => driven(&g, make, w),
            _ => None,
        };
        let more = way.as_ref().map(|d| {
            let (w, s) = (&d.poses, d.ms / 1_000);
            let end = w[w.len() - 1];
            let (lane, out) = keeps(&ground.roads, w, |r| r.wide / 4);
            format!(
                "{} m, {s} s, ends {} mm off at {:?} facing {}, {lane} m right of the middle in its lane, out of it {out:?}",
                metres(w),
                off(end.at, to) / 1_000,
                end.at.map(|v| v / 1_000),
                end.yaw / 1_000,
            )
        });
        println!("ROW {name} | {} | {} | {ms} ms", says(&found), more.unwrap_or_default());
        way.map(|w| w.poses)
    });
    both
}

fn wagon() -> Make {
    let stands = vec![[-1_650_000, 2_000_000], [1_650_000, 2_000_000]];
    Make::new(&[solid(0, 0, 1_150_000, 4_000_000)], stands, Some(9 * M), 6 * M).unwrap()
}

fn field(far: i64, roads: Vec<Road>, walls: &[Solid]) -> Ground {
    Ground {
        roads: roads.into(),
        ..cut_square(far * M, walls, None)
    }
}

/// A box by its middle and halves, mm.
fn bx(x: i64, z: i64, hx: i64, hz: i64) -> Solid {
    solid(x * 1_000, z * 1_000, hx * 1_000, hz * 1_000)
}

/// Whether the thing has room at `p` facing any of eight ways: the yaws it has.
fn room(ground: &Ground, make: &Make, p: Xz) -> Vec<i64> {
    let all = (0..8).map(|k| k * 45_000);
    all.filter(|yaw| ground.clear(make, Pose { at: p, yaw: *yaw }))
        .collect()
}

/// A town: three roads with houses beside them, fences with gaps along them, cars parked in the lanes and people about.
fn town(d: &mut Dice, fences: bool) -> Ground {
    let roads = three();
    let near = |x: i64, z: i64| {
        let by = roads.iter().map(|r| {
            let q = r.line.windows(2).map(|w| {
                let q = blocks::on_line([x * 1_000, z * 1_000], [w[0], w[1]]);
                off([x * 1_000, z * 1_000], q)
            });
            (q.min().unwrap() - r.wide / 2) / 1_000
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
    if fences {
        // Along both sides of the first and the third road, 1.6 m off it, a gap of 5 m in every 24 m.
        for (z, half) in [(-81_000, 9_500), (50_000, 5_600)] {
            for side in [-1, 1] {
                for k in -5..6 {
                    let x = k * 24_000 + 9_500;
                    if near(x, z + side * half) > 1_000 && (x - 40_000).abs() > 18_000 {
                        walls.push(bx(x, z + side * half, 9_500, 100));
                    }
                }
            }
        }
    }
    for _ in 0..d.from(0, 5) {
        // In a lane of the first or the third road.
        let (z, lane) = [(-80_500, 3_000), (50_000, 2_000)][d.to(2) as usize];
        let side = [-1, 1][d.to(2) as usize];
        let x = d.from(-30_000, 130_000);
        walls.push(bx(x, z + side * lane, 2_100, 900));
    }
    let mut g = field(150, roads, &walls);
    g.about = (0..d.from(0, 6))
        .map(|_| {
            let (z, x) = ([-80_500, 50_000][d.to(2) as usize], d.from(-35_000, 130_000));
            ([x * 1_000, (z + d.from(-5_000, 5_000)) * 1_000], 300_000)
        })
        .collect();
    g
}

/// Narrow lanes between walls, with dead ends and yards.
fn lanes(d: &mut Dice) -> Ground {
    let wide = d.from(3_600, 5_000);
    let gap = d.from(2_300, 3_000);
    let roads = vec![
        mm_road(&[[-100_000, 0], [100_000, 0]], wide),
        mm_road(&[[0, 0], [0, 90_000]], wide),
        mm_road(&[[-60_000, -90_000], [-60_000, 0]], wide),
        mm_road(&[[0, 60_000], [70_000, 60_000]], wide),
    ];
    let mut walls = Vec::new();
    // Beside a lane from a to b along x (or z), but where another opens on it, and at some yards.
    let mut beside = |x: bool, from: i64, to: i64, at: i64, open: &[i64]| {
        let mut a = from;
        while a < to {
            let b = (a + 6_000).min(to);
            let mid = (a + b) / 2;
            let shut = open.iter().all(|o| (o - mid).abs() > gap + 4_000);
            if shut && d.to(9) != 0 {
                let h = (b - a) / 2;
                walls.push(if x { bx(mid, at, h, 100) } else { bx(at, mid, 100, h) });
            }
            a = b;
        }
    };
    beside(true, -100_000, 100_000, -gap, &[-60_000]);
    beside(true, -100_000, 100_000, gap, &[0]);
    beside(false, gap, 90_000, -gap, &[]);
    beside(false, gap, 90_000, gap, &[60_000]);
    beside(false, -90_000, -gap, -60_000 - gap, &[]);
    beside(false, -90_000, -gap, -60_000 + gap, &[]);
    beside(true, gap, 70_000, 60_000 - gap, &[]);
    beside(true, gap, 70_000, 60_000 + gap, &[]);
    // The ends are shut.
    walls.push(bx(-101_000, 0, 100, gap));
    walls.push(bx(101_000, 0, 100, gap));
    walls.push(bx(0, 91_000, gap, 100));
    walls.push(bx(-60_000, -91_000, gap, 100));
    walls.push(bx(71_000, 60_000, 100, gap));
    field(110, roads, &walls)
}

/// Many drives, each with roads and without: how often one is refused that was found a way before, and what each took.
fn many(name: &str, seed: u64, scenes: usize, each: usize, make: &Make, scene: impl Fn(&mut Dice) -> Ground) {
    let mut d = Dice(seed);
    let (mut all, mut worse, mut better, mut unsafe_) = (0, 0, 0, 0);
    let (mut ms, mut most) = ([0u128; 2], [0u128; 2]);
    let mut slower: Vec<i64> = Vec::new();
    let mut longest = Vec::new();
    let (mut jumps, mut late) = ([0; 2], [0; 2]);
    for n in 0..scenes {
        println!("STATE {name} scene {n}: {}", d.0);
        let g = scene(&mut d);
        let free = without(&g);
        let mut k = 0;
        for _ in 0..each * 40 {
            if k == each {
                break;
            }
            let roads = g.roads.clone();
            let place = |d: &mut Dice| {
                // On a road, or beside one.
                let r = &roads[d.to(roads.len() as i64) as usize];
                let p = d.to(r.line.len() as i64 - 1) as usize;
                let (a, b) = (r.line[p], r.line[p + 1]);
                let t = d.to(1_001);
                let by = if d.to(2) == 0 { r.wide / 2_000 } else { r.wide / 2_000 + 22_000 };
                let on = [0, 1].map(|k| a[k] + (b[k] - a[k]) / 1_000 * t);
                [on[0] + d.from(-by, by) * 1_000, on[1] + d.from(-by, by) * 1_000]
            };
            let (at, to) = (place(&mut d), place(&mut d));
            let yaws = room(&g, make, at);
            if yaws.is_empty() || room(&g, make, to).is_empty() || off(at, to) < 25 * M {
                continue;
            }
            k += 1;
            all += 1;
            let from = Pose { at, yaw: yaws[d.to(yaws.len() as i64) as usize] };
            let (with, a) = searched(&g, make, from, to);
            println!("SPENT {name} scene {n} | {:?} | all {a} ms | {from:?} to {to:?}", crate::courses::driven::ways::LOG.take());
            let (was, b) = searched(&free, make, from, to);
            for (k, v) in [a, b].into_iter().enumerate() {
                ms[k] += v;
                most[k] = most[k].max(v);
                late[k] += usize::from(v > 5_000);
            }
            let is = |f: &Found| matches!(f, Found::Way(_));
            if is(&with) != is(&was) {
                *(if is(&with) { &mut better } else { &mut worse }) += 1;
                let how = if is(&with) { "BETTER" } else { "WORSE" };
                println!("{how} {name} scene {n}: {from:?} to {to:?}: with {} in {a} ms, without {} in {b} ms", says(&with), says(&was));
            }
            if let (Found::Way(w), Found::Way(v)) = (&with, &was) {
                let both = (driven(&g, make, w), driven(&free, make, v));
                for (k, (d, way)) in [(&both.0, w), (&both.1, v)].into_iter().enumerate() {
                    for (a, b) in d.iter().flat_map(|d| &d.jumps) {
                        jumps[k] += 1;
                        let by: Vec<_> = way.iter().enumerate().filter(|(_, p)| off(p.at, a.at) < 3 * M).collect();
                        println!("JUMP {name} scene {n}, {}: {from:?} to {to:?}: {a:?} {b:?}; the way there {by:?} of {}", ["with", "without"][k], way.len());
                    }
                }
                match both {
                    (Some(w), Some(v)) => {
                        slower.push(w.ms * 100 / v.ms.max(1));
                        longest.push((w.ms * 100 / v.ms.max(1), w.ms / 1_000, v.ms / 1_000, metres(&w.poses), metres(&v.poses), n, from.at, from.yaw, to));
                    }
                    (None, _) => {
                        unsafe_ += 1;
                        println!("UNSAFE {name} scene {n}: {from:?} to {to:?}");
                    }
                    _ => println!("the old way has no room, {name} scene {n}"),
                }
            }
        }
    }
    slower.sort_unstable();
    let at = |p: usize| slower.get((slower.len() * p / 100).min(slower.len().saturating_sub(1)));
    println!(
        "MANY {name}: {all} drives, {worse} refused only with roads, {better} only without, {unsafe_} without room; jumps {jumps:?}; over 5 s of search {late:?}; ms with/without {ms:?}, most {most:?}; time of the drive in % of before: {:?} {:?} {:?} {:?}",
        at(50), at(90), at(99), at(100)
    );
    longest.sort_unstable();
    println!("LONGEST {name}: % of before, s with, s without, m with, m without: {:?}", longest.iter().rev().take(4).collect::<Vec<_>>());
    assert_eq!(unsafe_, 0);
}

#[test]
fn many_town_car() {
    many("town, car", 11, 12, 12, &car(), |d| town(d, false));
}
#[test]
fn many_fenced_car() {
    many("fenced town, car", 22, 12, 12, &car(), |d| town(d, true));
}
#[test]
fn many_fenced_wagon() {
    many("fenced town, wagon 2.3 x 8 m", 33, 10, 10, &wagon(), |d| town(d, true));
}
#[test]
fn many_fenced_bicycle() {
    many("fenced town, bicycle", 44, 8, 12, &bicycle(), |d| town(d, true));
}
#[test]
fn many_lanes_car() {
    many("lanes, car", 55, 12, 12, &car(), lanes);
}
#[test]
fn many_lanes_sofa() {
    many("lanes, sofa", 66, 6, 10, &sofa(), lanes);
}

fn straight(wide: i64) -> Road {
    mm_road(&[[-140_000, 0], [140_000, 0]], wide)
}
const EASTWARD: Pose = Pose { at: [-120 * M, 2 * M], yaw: 90_000 };

/// One that stands in the lane is passed toward the middle: on the right-hand side, and where one keeps to the left?
#[test]
fn passes_on_which_side() {
    for left in [false, true] {
        let lane = if left { -2_000 } else { 2_000 };
        let g = field(150, vec![Road { left, ..straight(8_000) }], &[bx(0, lane, 2_100, 900)]);
        let from = Pose { at: [-120 * M, lane * 1_000], yaw: 90_000 };
        let (found, _) = searched(&g, &car(), from, [120 * M, lane * 1_000]);
        let Found::Way(w) = found else { panic!("{found:?}") };
        let w = driven(&g, &car(), &w).unwrap().poses;
        let by = w.iter().filter(|p| p.at[0].abs() < 40 * M).map(|p| p.at[1] / 1_000);
        println!(
            "ROW passes, keeps {} | its middle goes from {} to {} mm of the road's middle; the lane is at {lane}, the edge at {}",
            if left { "left" } else { "right" },
            by.clone().min().unwrap(), by.max().unwrap(), lane * 2
        );
    }
}

/// Metres driven up a road that is driven one way, against it, with a way round by other roads there.
#[test]
fn against_one_way() {
    let mut one = mm_road(&[[0, -100_000], [0, 100_000]], 6_000);
    one.both = false;
    let roads = vec![
        one,
        mm_road(&[[-100_000, -90_000], [100_000, -90_000]], 8_000),
        mm_road(&[[-100_000, 90_000], [100_000, 90_000]], 8_000),
        mm_road(&[[60_000, -100_000], [60_000, 100_000]], 8_000),
    ];
    let g = field(150, roads, &[]);
    for far in [30, 60, 90, 120, 150] {
        let from = Pose { at: [0, 70 * M], yaw: 0 };
        let [way, _] = row(&format!("up a one-way road, {far} m"), &g, &car(), from, [0, (70 - far) * M]);
        let up = way.map(|w| {
            let up = w.windows(2).filter(|w| w[1].at[0].abs() < 3 * M && turn(180_000, w[1].yaw).abs() < 45_000);
            up.map(|w| off(w[0].at, w[1].at)).sum::<i64>() / M
        });
        println!("ROW up a one-way road, {far} m | {up:?} m against it");
    }
}

/// Cars parked in the lane, one behind the other.
#[test]
fn many_parked_in_the_lane() {
    for (n, by) in [(4, 15_000), (8, 15_000), (12, 15_000), (16, 7_000)] {
        let walls: Vec<_> = (0..n).map(|k| bx(-90_000 + k * by, 2_900, 2_100, 900)).collect();
        let g = field(150, vec![straight(8_000)], &walls);
        row(&format!("{n} parked {by} mm apart at the edge of an 8 m road"), &g, &car(), EASTWARD, [130 * M, 2 * M]);
    }
    for n in [14, 16, 18, 22] {
        let walls: Vec<_> = (0..n).map(|k| bx(-500_000 + k * 48_000, 2_000, 2_100, 900)).collect();
        let g = field(620, vec![mm_road(&[[-600_000, 0], [600_000, 0]], 8_000)], &walls);
        let from = Pose { at: [-580 * M, 2 * M], yaw: 90_000 };
        row(&format!("{n} parked 48 m apart on 1,160 m"), &g, &car(), from, [580 * M, 2 * M]);
    }
}

/// The road is shut by something across it, and other roads go round.
#[test]
fn a_shut_road() {
    let roads = vec![
        mm_road(&[[-140_000, 0], [140_000, 0]], 8_000),
        mm_road(&[[-140_000, 70_000], [140_000, 70_000]], 8_000),
        mm_road(&[[-60_000, 0], [-60_000, 70_000]], 8_000),
        mm_road(&[[60_000, 0], [60_000, 70_000]], 8_000),
    ];
    for (z, half) in [(0, 8_000), (0, 60_000), (-42_000, 102_000)] {
        let g = field(150, roads.clone(), &[bx(0, z, 200, half)]);
        let name = format!("a wall across the road from {} to {} mm", z - half, z + half);
        row(&name, &g, &car(), EASTWARD, [120 * M, 2 * M]);
    }
}

/// A place on the road that is taken, one near by, one on a very wide road, one beside a road on its other side.
#[test]
fn where_it_comes_to_stand() {
    let g = field(150, vec![straight(8_000)], &[]);
    let make = car();
    for to in [[60 * M, 0], [60 * M, 2 * M], [60 * M, -3 * M]] {
        row(&format!("to {to:?} on the road"), &g, &make, EASTWARD, to);
        let mut taken = g.clone();
        let there = Pose { at: [60 * M, 2 * M], yaw: 90_000 };
        taken.about = make.covers(there).map(|p| (p, 700_000)).collect();
        row(&format!("to {to:?}, a car stands there"), &taken, &make, EASTWARD, to);
    }
    for (x, z) in [(-110, -2), (-108, 0), (-100, -2), (-130, 2), (-100, 2)] {
        row(&format!("near by, to ({x}, {z})"), &g, &make, EASTWARD, [x * M, z * M]);
    }
    for wide in [12_000, 30_000, 60_000] {
        let g = field(150, vec![straight(wide)], &[]);
        let to = [60 * M, -(wide / 2 - 2_000) * 1_000];
        row(&format!("the far side of a road {wide} mm wide"), &g, &make, EASTWARD, to);
    }
}

/// At the end of a lane between walls, facing its end.
#[test]
fn out_of_a_dead_end() {
    for gap in [2_400, 3_000, 5_000] {
        let walls = [
            bx(0, -gap, 60_000, 100), bx(0, gap, 60_000, 100), bx(60_500, 0, 100, gap),
        ];
        let g = field(150, vec![mm_road(&[[-140_000, 0], [58_000, 0]], 4_000)], &walls);
        let from = Pose { at: [55 * M, 0], yaw: 90_000 };
        row(&format!("out of a dead end between walls {gap} mm off the middle"), &g, &car(), from, [-120 * M, 0]);
    }
}

/// Without a road it is the search it was; with one that does not help, too.
#[test]
fn the_same_without_roads() {
    let mut d = Dice(77);
    let mut n = 0;
    for _ in 0..4 {
        let g = without(&town(&mut d, true));
        for _ in 0..40 {
            let (at, to) = ([0; 2].map(|_: i64| d.from(-130, 130) * M), [0; 2].map(|_: i64| d.from(-130, 130) * M));
            let yaws = room(&g, &car(), at);
            if yaws.is_empty() {
                continue;
            }
            let from = Pose { at, yaw: yaws[0] };
            let mut s = Seek::new(g.clone(), car(), from, to);
            let was = (0..2_000_000).find_map(|_| s.go(8)).unwrap();
            assert_eq!(searched(&g, &car(), from, to).0, was);
            n += 1;
        }
    }
    println!("ROW the same without roads: {n} of {n}");
}

/// The plan alone, over many roads: a square net, 100 m from one to the next.
#[test]
fn a_plan_over_many_roads() {
    let g = field(10, Vec::new(), &[]);
    for n in [5, 10, 20, 40, 60] {
        let far = (n - 1) * 100_000;
        let along = |k: i64| -> Vec<[i64; 2]> { (0..=(n - 1) * 5).map(|j| [j * 20_000, k * 100_000]).collect() };
        let mut roads: Vec<Road> = (0..n).map(|k| mm_road(&along(k), 8_000)).collect();
        roads.extend((0..n).map(|k| {
            let line: Vec<_> = along(k).into_iter().map(|p| [p[1], p[0]]).collect();
            mm_road(&line, 8_000)
        }));
        let g = Ground { roads: roads.into(), ..g.clone() };
        let to = (far.min(1_000_000) - 30_000) * 1_000;
        let t = Instant::now();
        let mut s = Search::new(g, car(), at(-20, -20, 0), [to, to]);
        let none = s.go(8).is_none();
        println!("ROW a net of {} roads, {} crossings | the first step takes {} ms ({none})", 2 * n, n * n, t.elapsed().as_millis());
    }
}
