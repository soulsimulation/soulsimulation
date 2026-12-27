//! Narrow lanes between walls, with dead ends and yards, thrown by dice: drives that a road once made worse than they are
//! without one. Each is named by what the dice stood at before its lanes were thrown.
use super::*;

/// Whole numbers that are the same on every machine.
pub(super) struct Dice(pub(super) u64);
impl Dice {
    pub(super) fn to(&mut self, n: i64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as i64
    }
    pub(super) fn from(&mut self, a: i64, b: i64) -> i64 {
        a + self.to(b - a + 1)
    }
}

/// A box by its middle and halves, mm.
pub(super) fn bx(x: i64, z: i64, hx: i64, hz: i64) -> Solid {
    solid(x * 1_000, z * 1_000, hx * 1_000, hz * 1_000)
}

/// Four lanes 3.6 to 5 m wide, walls beside them but where another opens on one, and at some yards.
pub(super) fn lanes(d: &mut Dice) -> Ground {
    let wide = d.from(3_600, 5_000);
    let gap = d.from(2_300, 3_000);
    let lane = |line: &[[i64; 2]]| Road {
        wide: wide * 1_000,
        ..road(line, 0)
    };
    let roads = vec![
        lane(&[[-100, 0], [100, 0]]),
        lane(&[[0, 0], [0, 90]]),
        lane(&[[-60, -90], [-60, 0]]),
        lane(&[[0, 60], [70, 60]]),
    ];
    let mut walls = Vec::new();
    // Beside a lane from a to b along x (or z).
    let mut beside = |x: bool, [from, to]: [i64; 2], at: i64, open: &[i64]| {
        let mut a = from;
        while a < to {
            let b = (a + 6_000).min(to);
            let (mid, half) = ((a + b) / 2, (b - a) / 2);
            let shut = open.iter().all(|o| (o - mid).abs() > gap + 4_000);
            if shut && d.to(9) != 0 {
                walls.push(match x {
                    true => bx(mid, at, half, 100),
                    false => bx(at, mid, 100, half),
                });
            }
            a = b;
        }
    };
    beside(true, [-100_000, 100_000], -gap, &[-60_000]);
    beside(true, [-100_000, 100_000], gap, &[0]);
    beside(false, [gap, 90_000], -gap, &[]);
    beside(false, [gap, 90_000], gap, &[60_000]);
    beside(false, [-90_000, -gap], -60_000 - gap, &[]);
    beside(false, [-90_000, -gap], -60_000 + gap, &[]);
    beside(true, [gap, 70_000], 60_000 - gap, &[]);
    beside(true, [gap, 70_000], 60_000 + gap, &[]);
    // The ends are shut.
    for (x, z, along) in [
        (-101_000, 0, true),
        (101_000, 0, true),
        (0, 91_000, false),
        (-60_000, -91_000, false),
        (71_000, 60_000, true),
    ] {
        let half = if along { [100, gap] } else { [gap, 100] };
        walls.push(bx(x, z, half[0], half[1]));
    }
    Ground {
        roads: roads.into(),
        ..cut_square(110 * M, &walls, None)
    }
}

fn without(ground: &Ground) -> Ground {
    Ground {
        roads: Arc::default(),
        ..ground.clone()
    }
}

/// A drive in lanes: the dice, where from and to, mm, and the yaw it begins with, degrees.
type Drive = (u64, Xz, i64, Xz);

fn of(&(dice, at, yaw, to): &Drive) -> (Ground, Pose, Xz) {
    let mm = |p: Xz| p.map(|v| v * 1_000);
    let from = Pose {
        at: mm(at),
        yaw: yaw * 1_000,
    };
    (lanes(&mut Dice(dice)), from, mm(to))
}

/// Four drives whose last stretch, from the lane to the point, was not found, and that was the answer: over the ground
/// alone each is found.
#[test]
fn a_way_that_is_there_is_found_with_roads_too() {
    let all: [Drive; 4] = [
        (
            13_050_257_668_569_308_669,
            [6_933, 20_906],
            135,
            [74_985, 50_623],
        ),
        (
            4_347_749_564_461_915_853,
            [396, 61_167],
            270,
            [92_722, 19_533],
        ),
        (
            9_857_318_065_677_959_208,
            [-51_073, -8_697],
            180,
            [82_573, -4_715],
        ),
        (
            9_857_318_065_677_959_208,
            [-13_432, 41_136],
            45,
            [83_571, 65_681],
        ),
    ];
    for drive in &all {
        let (ground, from, to) = of(drive);
        goes(&ground, &car(), from, to);
    }
}

/// By the roads these took 111, 46 and 85 s, over the ground 32, 13 and 22 s: nobody is sent about so far.
#[test]
fn no_road_takes_more_than_three_times_as_long() {
    let all: [Drive; 3] = [
        (
            7_963_634_004_081_480_603,
            [2_846, -16_172],
            135,
            [73_828, 56_354],
        ),
        (
            17_958_507_544_421_633_523,
            [-12_333, 39_871],
            270,
            [-54_238, 539],
        ),
        (55, [-31_322, 5_738], 315, [-53_714, -60_746]),
    ];
    for drive in &all {
        let (ground, from, to) = of(drive);
        let takes = |ground: &Ground| {
            let way = found(ground, &car(), from, to);
            let course = course(&way, &car(), |p| ground.height(p), 0);
            course.unwrap().within / M
        };
        let (with, over) = (takes(&ground), takes(&without(&ground)));
        println!("{with} s, over the ground {over} s");
        assert!(with <= 3 * over, "{with} s, over the ground {over} s");
    }
}

/// On ground without roads it is the search over the ground, whatever that comes to.
#[test]
fn without_roads_it_is_the_search_it_was() {
    let ground = without(&lanes(&mut Dice(13_050_257_668_569_308_669)));
    let mut d = Dice(77);
    let mut n = 0;
    while n < 12 {
        let [at, to] = [0; 2].map(|_: i64| [0; 2].map(|_: i64| d.from(-100, 100) * M));
        let from = Pose {
            at,
            yaw: d.to(8) * 45_000,
        };
        if !ground.clear(&car(), from) {
            continue;
        }
        n += 1;
        let mut s = Seek::new(ground.clone(), car(), from, to);
        let was = (0..100_000).find_map(|_| s.go(8)).expect("it ends");
        let mut s = Search::new(ground.clone(), car(), from, to);
        let is = (0..100_000).find_map(|_| s.go(8)).expect("it ends");
        assert_eq!(is, was, "{from:?} to {to:?}");
    }
}
