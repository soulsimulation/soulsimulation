//! #6034: a crew's way with room for its load ([`sim::activity::carry::room`]): the joist of #9202 beside its bay's
//! post, both ways of proving that there is none, a body that stands still, and a load that is no rack part.

use replica::rules::json::parse;
use sim::activity::carry::room::{
    Ask, BUDGET, Search, Standing, Stop, led, quad_distance, room_way, stopped_by, walk_clear,
    walks_into,
};
use sim::activity::carry::trail::trailing;
use sim::activity::carry::turn::Ends;
use sim::activity::carry::{Fixed, Load, Quad, way};

const MM: i64 = 1000;

fn load(kind: &str) -> Load {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../content/kinds/construction")
        .join(kind);
    Load::of(&parse(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap()
}

fn ends(front: [i64; 2], back: [i64; 2]) -> Ends {
    (front.map(|v| v * MM), back.map(|v| v * MM))
}

/// A crew of two at `from` with `load` between them, sent to `to`.
fn ask(load: Load, (from, to): (Ends, Ends)) -> Ask {
    let d = [from.0[0] - from.1[0], from.0[1] - from.1[1]].map(|v| v as f64);
    Ask {
        load,
        span: d[0].hypot(d[1]) as i64,
        held: None,
        sides: Vec::new(),
        radii: vec![280 * MM; 2],
        highs: vec![1_800 * MM; 2],
        from,
        to,
        began: None,
        standing: Vec::new(),
        seated: Vec::new(),
        ahead: 140 * MM,
        pace: 1_400 * MM,
    }
}

fn rect(x0: i64, z0: i64, x1: i64, z1: i64) -> Quad {
    [[x0, z0], [x1, z0], [x1, z1], [x0, z1]].map(|p| p.map(|v| v * MM))
}

/// The bay of #9202 as the crew of its first joist met it: two uprights, each two posts and the plane between them,
/// and the beams between the uprights at both levels (measured on a served world, 21 Dec).
fn bay() -> Fixed {
    let mut quads = Vec::new();
    let mut heights = Vec::new();
    for z in [-22590, -25486] {
        for x in [64390, 65534] {
            quads.push(rect(x, z, x + 76, z + 76));
            heights.push([0, 3_658 * MM]);
        }
        quads.push(rect(64466, z + 19, 65534, z + 57));
        heights.push([0, 3_658 * MM]);
    }
    for x in [64403, 65547] {
        for [lo, hi] in [[500, 602], [1800, 1902]] {
            quads.push(rect(x, -25371, x + 50, -22629));
            heights.push([lo * MM, hi * MM]);
        }
    }
    Fixed::with_heights(quads, heights)
}

/// Every walk of `way` is clear as a step asks it, in pieces of 50 mm.
fn walked(fixed: &Fixed, load: &Load, way_: &[Ends]) {
    for w in way_.windows(2) {
        let poses = led(w[0], w[1], 100).expect("less than a quarter turn");
        for p in poses.windows(2) {
            way(fixed, load, p[0], p[1], &[]).unwrap_or_else(|r| panic!("{w:?}: {}", r.detail));
        }
    }
}

/// The joist's crew at its first lift, sent to the bay's far side: straight on it meets the post, and there is a way
/// round it in a few walks. In pieces as a step takes them, the load meets nothing on it.
#[test]
fn e6034_a_joist_beside_a_post_has_a_way_round_it() {
    let (load, fixed) = (load("two_by_four.json"), bay());
    let from = ends([66082, -21895], [63918, -21895]);
    let to = ends([68451, -25172], [66287, -25172]);
    let straight = led(from, to, 100).unwrap();
    assert!(
        straight
            .windows(2)
            .any(|w| way(&fixed, &load, w[0], w[1], &[]).is_err()),
        "straight on it is refused"
    );
    let found = room_way(&ask(load, (from, to)), &fixed, BUDGET).expect("a way");
    assert_eq!((found[0], found[found.len() - 1]), (from, to));
    assert!(found.len() > 2 && found.len() <= 7, "{} poses", found.len());
    walked(&fixed, &load, &found);
}

/// With nothing in the way the crew goes straight there, turning on the way.
#[test]
fn e6034_a_clear_way_is_one_walk() {
    let load = load("two_by_four.json");
    let from = ends([1082, 0], [-1082, 0]);
    let to = ends([5000, 4000], [5000, 1836]);
    let to = (to.0, [to.1[0] - 400 * MM, to.1[1]]);
    let found = room_way(&ask(load, (from, to)), &Fixed::new(Vec::new()), BUDGET);
    assert_eq!(found, Ok(vec![from, to]));
}

/// No way, proven: the place it is sent to is not clear, or the crew stands in a yard it cannot leave with its load. Not
/// proven: the search gave up.
#[test]
fn e6034_a_refusal_says_whether_it_is_proven() {
    let load = load("two_by_four.json");
    let from = ends([1082, 0], [-1082, 0]);
    let to = ends([1082, 8000], [-1082, 8000]);
    let ask = |quads: Vec<Quad>, budget: usize| {
        room_way(&ask(load, (from, to)), &Fixed::new(quads), budget)
    };
    let Err(refusal) = ask(vec![rect(-100, 7900, 100, 8100)], BUDGET) else {
        panic!("a post where it goes");
    };
    assert_eq!(refusal.name, "carry-load-blocked");
    assert!(
        refusal.detail.contains("(-100, 7900) mm"),
        "{}",
        refusal.detail
    );

    let yard = || {
        vec![
            rect(-2200, -900, 2200, -800),
            rect(-2200, 800, 2200, 900),
            rect(-2200, -900, -2100, 900),
            rect(2100, -900, 2200, 900),
        ]
    };
    let Err(refusal) = ask(yard(), BUDGET) else {
        panic!("a closed yard");
    };
    assert_eq!(refusal.name, "carry-load-blocked");
    assert!(refusal.detail.contains("straight on"), "{}", refusal.detail);

    let Err(refusal) = ask(yard(), 3) else {
        panic!("a closed yard, given up");
    };
    assert_eq!(refusal.name, "carry-unproven");
}

/// A body that holds something on the straight way is gone round, load and carriers both; and a load that is no rack
/// part (a frame stand's plywood) keeps the same rule.
#[test]
fn e6034_a_body_that_stands_still_is_gone_round() {
    for kind in [
        "two_by_four.json",
        "plywood_sheet.json",
        "pallet_crates.json",
    ] {
        let load = load(kind);
        let [b, f] = load.places();
        let (from, to) = ((([f, 0]), [b, 0]), ([f, 6_000 * MM], [b, 6_000 * MM]));
        let at = [0, 3_000 * MM];
        let body = Standing {
            at,
            load: 280 * MM,
            carrier: 560 * MM,
        };
        let mut ask = ask(load, (from, to));
        ask.standing.push(body);
        let found = room_way(&ask, &Fixed::new(Vec::new()), BUDGET)
            .unwrap_or_else(|n| panic!("{kind}: {n:?}"));
        assert!(found.len() > 2, "{kind}: not through the body");
        for w in found.windows(2) {
            for (p, q) in led(w[0], w[1], 200).unwrap() {
                for end in [p, q] {
                    let d = [end[0] - at[0], end[1] - at[1]].map(|v| v as f64);
                    assert!(
                        d[0].hypot(d[1]) >= 555_000.0,
                        "{kind}: a carrier at {end:?}"
                    );
                }
                // The line between the carriers, less half the load's width, off the body.
                let (d, v) = (
                    [(q[0] - p[0]) as f64, (q[1] - p[1]) as f64],
                    [(at[0] - p[0]) as f64, (at[1] - p[1]) as f64],
                );
                let t = (d[0] * v[0] + d[1] * v[1]) / (d[0] * d[0] + d[1] * d[1]);
                let off = (v[0] - t * d[0]).hypot(v[1] - t * d[1]);
                assert!(
                    !(0.2..0.8).contains(&t) || off >= 275_000.0,
                    "{kind}: the load {off} from the body"
                );
            }
        }
    }
}

/// Where the crew stands already nearer to something than the room asked for, it may still move off, never closer.
#[test]
fn e6034_a_crew_close_to_a_post_and_a_holder_moves_off() {
    let load = load("two_by_four.json");
    let from = ends([1082, 0], [-1082, 0]);
    let to = ends([1082, 5000], [-1082, 5000]);
    // 40 mm behind the joist's side; and a holder 500 mm from the front carrier, behind it.
    let fixed = Fixed::new(vec![rect(-50, -160, 50, -60)]);
    let holder = Standing {
        at: [1082 * MM, -500 * MM],
        load: 280 * MM,
        carrier: 560 * MM,
    };
    let mut ask = ask(load, (from, to));
    ask.standing.push(holder);
    let found = room_way(&ask, &fixed, BUDGET);
    assert_eq!(found, Ok(vec![from, to]));
}

/// A rail taken from opposite sides (#8143's trellis: its carriers stand 0.45 m off either side of it, so it lies
/// across their line) is asked for where it is held, not on its carriers' line.
#[test]
fn e6034_a_load_held_off_its_carriers_line_is_asked_for_where_it_is() {
    let mut a = ask(
        load("two_by_four.json"),
        (ends([500, 0], [-500, 0]), ends([500, 4000], [-500, 4000])),
    );
    // Held 1 m ahead of its carriers' middle, across their line: it runs from z -914 to 914 at x 1000.
    let quarter = replica::pose::Quat::from_yaw_mdeg(90_000).unwrap();
    a.held = Some((replica::pose::Vec3::new(1000 * MM, 0, 0), quarter));
    let beside = Fixed::new(vec![rect(-50, 2000, 50, 2100)]);
    let ahead = Fixed::new(vec![rect(950, 2000, 1050, 2100)]);
    let straight = Ok(vec![a.from, a.to]);
    assert_ne!(room_way(&a, &ahead, BUDGET), straight, "the rail meets it");
    let between = room_way(&a, &beside, BUDGET);
    assert_eq!(between, straight, "nothing of the crew passes there");
}

/// A seated part is met by a carrier as its walk's own guard reads it: a circle of its radius, to the micrometre. One
/// that would stand nearer it has no way there, and it is named; one already nearer may walk off.
#[test]
fn a_carrier_keeps_off_a_seated_part_as_its_walk_does() {
    let beam = rect(-2_000, 3_000, 2_000, 3_050);
    let fixed = Fixed::with_heights(vec![beam], vec![[500 * MM, 602 * MM]]);
    let from = ends([1_500, 0], [-1_500, 0]);
    let to = |z| ends([1_500, z], [-1_500, z]);
    let asked = |from, to| Ask {
        seated: vec![beam],
        ..ask(load("plywood_sheet.json"), (from, to))
    };
    assert!(walk_clear(&asked(from, to(2_720)), &fixed));
    let near = asked(from, to(2_721));
    assert!(!walk_clear(&near, &fixed));
    let why = room_way(&near, &fixed, BUDGET).unwrap_err();
    assert_eq!(why.name, "carry-load-blocked", "{}", why.detail);
    assert_eq!(stopped_by(&near, &fixed), Some(Stop::Carrier(0, beam)));
    assert!(walk_clear(&asked(to(2_800), from), &fixed));

    // From rest a carrier is looked for a step ahead straight toward its own place, not along the curve the pair turns
    // on: here its front stands and its back goes round by 80 degrees, past a beam that only the straight line nears.
    let beam = rect(-2_715, -50, -2_600, 50);
    let fixed = Fixed::with_heights(vec![beam], vec![[500 * MM, 602 * MM]]);
    let from = ends([0, 0], [-3_000, 0]);
    let turned = |ahead| Ask {
        seated: vec![beam],
        ahead,
        ..ask(
            load("two_by_four.json"),
            (from, ends([0, 0], [-521, -2_954])),
        )
    };
    assert!(walk_clear(&turned(0), &fixed), "its way is clear");
    assert!(!walk_clear(&turned(140 * MM), &fixed));
    assert_eq!(
        stopped_by(&turned(140 * MM), &fixed),
        Some(Stop::Carrier(1, beam))
    );
}

/// A post keeps a carrier as far off as the walkers' ground is cut round it, for no walk of its own takes it nearer;
/// but where the crew is sent to stand nearer, it may come as near as that, and never nearer than its body.
#[test]
fn a_carrier_keeps_the_walkers_room_off_a_post() {
    let post = rect(1_900, 3_000, 2_000, 3_100);
    let fixed = Fixed::with_heights(vec![post], vec![[0, 1_800 * MM]]);
    let load = load("pallet_crates.json");
    let to = |x: i64, z: i64| ends([x, z], [x - 3_000, z]);
    let from = |x: i64| to(x, 0);
    let clear = |x: i64, end: Ends| walk_clear(&ask(load, (from(x), end)), &fixed);
    assert!(clear(1_560, to(1_560, 6_000)));
    assert!(!clear(1_561, to(1_561, 6_000)), "past it in its cut");
    assert!(clear(1_600, to(1_600, 3_050)), "to stand 300 mm from it");
    assert!(!clear(1_621, to(1_621, 3_050)), "into it");
}

/// #8145: what a usual body walks under is in the way of one whose head is higher. Its crew is led round it, and has no way
/// to a place under it.
#[test]
fn what_hangs_too_low_for_a_head_is_gone_round() {
    let tie = rect(-50, -1_400, 0, 1_400);
    let fixed = Fixed::with_heights(vec![tie], vec![[1_800 * MM, 1_902 * MM]]);
    let load = load("two_by_four.json");
    let at = |x: i64| ends([x, 1_082], [x, -1_082]);
    let each = |highs: [i64; 2], to: i64| Ask {
        highs: highs.map(|h| h * MM).to_vec(),
        ..ask(load, (at(1_500), at(to)))
    };
    let asked = |high: i64, to: i64| each([high; 2], to);
    let usual = asked(1_800, -1_500);
    assert_eq!(
        room_way(&usual, &fixed, BUDGET),
        Ok(vec![usual.from, usual.to])
    );
    assert!(walk_clear(&asked(1_800, 100), &fixed));

    let tall = asked(2_000, -1_500);
    assert!(!walk_clear(&tall, &fixed));
    assert_eq!(stopped_by(&tall, &fixed), Some(Stop::Carrier(0, tie)));
    let way = room_way(&tall, &fixed, BUDGET).expect("a way round it");
    assert_eq!((way[0], way[way.len() - 1]), (tall.from, tall.to));
    for w in way.windows(2) {
        for (front, back) in led(w[0], w[1], 100).unwrap() {
            for p in [front, back] {
                assert!(quad_distance(&tie, p) >= 280 * MM, "{p:?} is under it");
            }
        }
    }
    let why = room_way(&asked(2_000, 100), &fixed, BUDGET).unwrap_err();
    assert_eq!(why.name, "carry-load-blocked", "{}", why.detail);

    // Each by its own head: a usual one stands under the tie's end, where a tall one is in its way.
    let post = Fixed::with_heights(
        vec![rect(-50, 800, 0, 1_400)],
        vec![[1_800 * MM, 1_902 * MM]],
    );
    let blocked = |highs| stopped_by(&each(highs, 100), &post);
    assert_eq!(
        blocked([1_800, 2_000]),
        None,
        "the tall one is at the free end"
    );
    assert!(matches!(blocked([2_000, 1_800]), Some(Stop::Carrier(0, _))));
}

/// Two carry a part to where one of them stands 0.4 m from a post: a usual one has room there with a wide one at the other
/// end, and a wide one has none.
#[test]
fn each_carrier_needs_the_room_of_its_own_body() {
    let post = rect(400, 1_000, 480, 1_160);
    let fixed = Fixed::with_heights(vec![post], vec![[0, 3_000 * MM]]);
    let load = load("two_by_four.json");
    let at = |x: i64| ends([x, 1_082], [x, -1_082]);
    let stopped = |radii: [i64; 2]| {
        let ask = Ask {
            radii: radii.map(|r| r * MM).to_vec(),
            ..ask(load, (at(-1_500), at(0)))
        };
        // Whatever is beside it, it is seated: the ground is not cut round it.
        let ask = Ask {
            seated: vec![post],
            ..ask
        };
        (stopped_by(&ask, &fixed), walk_clear(&ask, &fixed))
    };
    assert_eq!(stopped([280, 280]), (None, true));
    assert_eq!(
        stopped([280, 390]),
        (None, true),
        "the wide one is away from it"
    );
    let (by, clear) = stopped([420, 280]);
    assert_eq!((by, clear), (Some(Stop::Carrier(0, post)), false));
}

/// A row of `n` bays as the deck's stands: two posts and a web at each end of a bay, and beams at two heights along it.
fn row(n: i64) -> Fixed {
    let mut quads = Vec::new();
    let mut heights = Vec::new();
    for z in (0..=n).map(|k| k * 2_896) {
        for x in [0, 1_144] {
            quads.push(rect(x, z, x + 76, z + 76));
            heights.push([0, 3_658 * MM]);
        }
        quads.push(rect(76, z + 19, 1_144, z + 57));
        heights.push([0, 3_658 * MM]);
        for x in [13, 1_157].into_iter().filter(|_| z < n * 2_896) {
            for [lo, hi] in [[500, 602], [1_800, 1_902]] {
                quads.push(rect(x, z + 115, x + 50, z + 2_857));
                heights.push([lo * MM, hi * MM]);
            }
        }
    }
    Fixed::with_heights(quads, heights)
}

/// How far a crew's way leads round what stands before it, and what the search takes for it: one post between the
/// carriers, two posts, right round a bay to its other side, and round the end of a row of three from its middle.
#[test]
fn a_way_round_a_post_a_bay_and_a_row_is_found() {
    let joist = load("two_by_four.json");
    let long = |z: i64| ends([1_500, z], [-1_500, z]);
    let side = |x: i64, z: i64| ends([x, z + 1_082], [x, z - 1_082]);
    let post = |x: i64, z: i64| rect(x, z, x + 200, z + 200);
    let span = 3_000 * MM;
    let past = || Ask {
        span,
        ..ask(joist, (long(0), long(5_000)))
    };
    let cases = [
        ("one post", past(), Fixed::new(vec![post(500, 2_400)])),
        (
            "two posts",
            past(),
            Fixed::new(vec![post(500, 2_400), post(-1_000, 2_800)]),
        ),
        (
            "a bay",
            ask(joist, (side(2_510, 1_444), side(-1_390, 1_444))),
            row(1),
        ),
        (
            "a row's end",
            ask(joist, (side(2_510, 4_340), side(-1_390, 4_340))),
            row(3),
        ),
    ];
    for (name, ask, fixed) in cases {
        let mut search = Search::new(BUDGET);
        let mut slices = 1;
        let way = loop {
            match search.go(&ask, &fixed, 100) {
                Some(said) => break said.unwrap_or_else(|r| panic!("{name}: {}", r.detail)),
                None => slices += 1,
            }
        };
        println!(
            "{name}: {} poses tried, {} walks",
            search.tried(),
            way.len() - 1
        );
        assert_eq!((way[0], way[way.len() - 1]), (ask.from, ask.to), "{name}");
        assert!(
            way.len() > 2 && search.tried() < 2_500,
            "{name}: {}",
            search.tried()
        );
        assert!(slices > search.tried() / 100, "{name}: {slices} slices");
        assert_eq!(
            room_way(&ask, &fixed, BUDGET),
            Ok(way),
            "{name}: the same in one go"
        );
    }
}

/// Where the back carrier is on a walk that turns its crew: as a served world had it (the turned bay's second frame, its
/// front 62326, -22329), and further off its place the longer the crew is.
#[test]
fn a_back_carrier_is_off_its_place_while_its_crew_turns() {
    let far =
        |a: [i64; 2], b: [i64; 2]| ((a[0] - b[0]) as f64).hypot((a[1] - b[1]) as f64) / 1000.0;
    let from = ends([62_699, -21_126], [66_419, -21_126]);
    let to = ends([62_043, -23_241], [64_674, -20_610]);
    let real = trailing(from, to, 1_400_000);
    let held = [62_326_256, -22_329_606];
    let near = |e: &&Ends| far(e.0, held) as i64;
    let there = real.iter().min_by_key(near).unwrap();
    assert!(far(there.0, held) < 5.0, "{there:?}");
    let off = far(there.1, [65_742_978, -20_817_335]);
    assert!(off < 20.0, "{off} mm from where it was");
    assert!(far(real[real.len() - 1].1, to.1) < 50.0, "it arrives");
    // The most either crew's back is off its place at the same share of the way.
    let most = |span: i64| {
        let part = span * 707 / 1000;
        let (a, b) = (
            ends([0, 0], [-span, 0]),
            ends([0, 2_000], [-part, 2_000 + part]),
        );
        let places = led(a, b, 2_000).unwrap();
        let place = |f: [i64; 2]| places[(f[1] / 1000).clamp(0, 2_000) as usize].1;
        let off = trailing(a, b, 1_400_000)
            .into_iter()
            .map(|e| far(place(e.0), e.1));
        off.fold(0.0, f64::max) as i64
    };
    let [short, long] = [1_500, 3_720].map(most);
    println!("off its place: {short} mm in a crew of 1.5 m, {long} mm in one of 3.72 m");
    assert!(long > short, "{short} {long}");
}

/// The turned bay, measured on a served world: its second frame is carried past the body that holds the first. By its
/// carriers' places the walk is clear of that body; with the back trailing its place the load swings into it.
#[test]
fn a_load_that_swings_into_a_holder_is_led_round_it() {
    let load = load("rack_upright_12ft.json");
    let from = ends([62_699, -21_126], [66_419, -21_126]);
    let mut ask = ask(load, (from, ends([62_043, -23_241], [64_673, -20_610])));
    ask.standing = vec![Standing {
        at: [64_040 * MM, -22_552 * MM],
        load: 280 * MM,
        carrier: 560 * MM,
    }];
    let fixed = Fixed::new(Vec::new());
    assert!(!walk_clear(&ask, &fixed));
    assert_eq!(stopped_by(&ask, &fixed), Some(Stop::Standing(0)));
    let way = room_way(&ask, &fixed, BUDGET).unwrap();
    assert!(way.len() > 2, "{way:?}");
    // As if every carrier stood at its place at once, the same walk was clear.
    ask.pace = 0;
    assert!(walk_clear(&ask, &fixed));
}

/// The same crew past a post its frame clears only while every carrier is at its place. With its back trailing, the frame
/// swings into the post: that walk is not clear, and each long walk of the way round is clear as the crew really goes.
#[test]
fn a_load_that_swings_into_a_post_is_led_round_it() {
    let load = load("rack_upright_12ft.json");
    let from = ends([62_699, -21_126], [66_419, -21_126]);
    let ask = ask(load, (from, ends([62_043, -23_241], [64_673, -20_610])));
    let clear = |fixed: &Fixed, poses: &[Ends]| {
        let goes = |p: &[Ends]| way(fixed, &load, p[0], p[1], &[]).is_ok();
        poses.windows(2).all(goes)
    };
    // Its back is at its place once it is a tick from it, its front there.
    let near = |a: [i64; 2], b: [i64; 2]| {
        let d = [a[0] - b[0], a[1] - b[1]].map(|d| d.unsigned_abs().pow(2));
        d[0] + d[1] <= (ask.pace / 20).unsigned_abs().pow(2)
    };
    let really = |a: Ends, b: Ends| -> Vec<Ends> {
        let real = trailing(a, b, ask.pace).into_iter();
        let on = real.take_while(|e| e.0 != b.0 || !near(e.1, b.1));
        std::iter::once(a).chain(on).chain([b]).collect()
    };
    let (by_place, real) = (led(from, ask.to, 100).unwrap(), really(from, ask.to));
    let posts = (0..60).flat_map(|x| (0..50).map(move |z| (61_000 + x * 100, -25_000 + z * 100)));
    let swung: Vec<Fixed> = posts
        .map(|(x, z)| Fixed::new(vec![rect(x, z, x + 76, z + 76)]))
        .filter(|post| clear(post, &by_place) && !clear(post, &real))
        .collect();
    assert!(
        !swung.is_empty(),
        "no post is met only as the crew really goes"
    );
    println!("{} posts are met only as the crew really goes", swung.len());
    for post in &swung {
        assert!(!walk_clear(&ask, post));
        assert!(matches!(stopped_by(&ask, post), Some(Stop::Load(_))));
        let at_once = Ask {
            pace: 0,
            ..ask.clone()
        };
        assert!(walk_clear(&at_once, post), "by its carriers' places");
    }
    for post in swung.iter().step_by(swung.len().div_ceil(6)) {
        let way = room_way(&ask, post, BUDGET).unwrap();
        assert!(way.len() > 2, "{way:?}");
        // A walk no longer than a step of the search is asked for by its places alone.
        for w in way.windows(2) {
            let d = [w[1].0[0] - w[0].0[0], w[1].0[1] - w[0].0[1]];
            let long = d.iter().any(|d| d.abs() > 1_200_000);
            assert!(!long || clear(post, &really(w[0], w[1])), "{post:?}: {w:?}");
            assert!(
                clear(post, &led(w[0], w[1], 100).unwrap()),
                "{post:?}: {w:?}"
            );
        }
    }
}

#[test]
fn a_distant_box_can_be_ruled_out_before_measuring_its_edges() {
    let q = [[-8, 1], [0, -5], [6, 3], [-2, 9]];
    for x in -16..=16 {
        for z in -16..=16 {
            let to = [x, z];
            for from in [[0, 0], [7, 3], [-18, 0]] {
                let now = quad_distance(&q, to);
                let was = quad_distance(&q, from);
                for r in [1, 3, 6, 9] {
                    assert_eq!(walks_into(&q, from, to, r), now < r && now < was);
                }
            }
        }
    }
}
