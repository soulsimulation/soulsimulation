//! #8885: a load is carried along the side its grips are on, so a tall thing held at the two ends of a level side is
//! carried standing; its foot is never under the floor; and its carried shape, foot to top, is what a way and a lift
//! are judged on.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use replica::pose::{Quat, Vec3};
use replica::rules::json::{Value as Json, parse};

use super::{Carry, Fixed, LOW_CLEAR, Load, Quad, lift_way, states_load, sweep_load};

const M: i64 = 1_000_000;

/// The nine tall kinds two Souls carry standing, each held at the ends of its x side.
const STANDING: [&str; 9] = [
    "eden:arcade_cabinet",
    "eden:bookcase",
    "eden:bookshelf",
    "eden:conference_question",
    "eden:fridge",
    "eden:podium",
    "eden:screen",
    "eden:wall_board",
    "eden:wardrobe",
];

/// Every entry under `content/kinds`, by kind.
fn library() -> BTreeMap<String, Json> {
    fn files(d: &Path, out: &mut Vec<PathBuf>) {
        for f in std::fs::read_dir(d).expect("the library") {
            let p = f.expect("a file").path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "json") {
                out.push(p);
            }
        }
    }
    let mut all = Vec::new();
    files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds"),
        &mut all,
    );
    let mut out = BTreeMap::new();
    for p in all {
        let Ok(e) = parse(&std::fs::read_to_string(&p).expect("read")) else {
            continue;
        };
        if e.get("format").and_then(Json::str) != Some("souls-entry/1") {
            continue;
        }
        let kind = e.get("kind").and_then(Json::str).unwrap_or("?").to_owned();
        out.insert(kind, e);
    }
    out
}

/// The loads the library states ([`Load::stated`]), by kind.
fn stated() -> BTreeMap<String, Load> {
    library()
        .into_iter()
        .filter_map(|(k, e)| Load::stated(&e).expect("it reads").map(|l| (k, l)))
        .collect()
}

/// An entry of bounds `w, h, d` mm with a crew of two and a grip at each end of its x side, `up` mm above its foot.
fn held_at_its_sides([w, h, d]: [i64; 3], up: i64) -> Json {
    parse(&format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:tall", "geometry": {{ "bounds_mm": [{w}, {h}, {d}] }},
          "state": {{ "carry_crew": {{ "type": "int", "default": 2 }} }},
          "points": {{ "l": {{ "role": "grip", "at_mm": [{}, {up}, 0], "hand_offsets_mm": [[0, 0, -100], [0, 0, 100]] }},
                       "r": {{ "role": "grip", "at_mm": [{}, {up}, 0], "hand_offsets_mm": [[0, 0, -100], [0, 0, 100]] }} }} }}"#,
        -(w / 2 - 20),
        w / 2 - 20
    ))
    .expect("an entry")
}

fn rect(x0: i64, z0: i64, x1: i64, z1: i64) -> Quad {
    [[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
}

/// Fails on main: `Load::of` took the longest side, the height, so grips at one height were "not apart along its
/// longest side" and the thing was no load.
#[test]
fn a_tall_thing_held_at_the_ends_of_a_level_side_is_carried_standing() {
    for load in [
        Load::of(&held_at_its_sides([670, 1685, 693], 900)).expect("a load"),
        stated()["eden:fridge"],
    ] {
        // Along its own x, its upright kept, the grips at hand height: foot 150 mm, top 1835 mm above the floor.
        assert_eq!(load.long, Vec3::new(335_000, 0, 0));
        assert_eq!(load.turn, Quat::IDENTITY);
        assert_eq!(load.half_length, 335_000);
        assert_eq!(load.rest, 842_500, "set down, it stands on its foot");
        let (plan, heights) = load.as_held().unwrap();
        assert_eq!(heights, [150_000, 1_835_000]);
        // Its own small rectangle on the plan: 670 by 693 mm, not its height laid across.
        assert_eq!((plan.half_length, plan.half_width), (335_000, 346_500));
        // Set down at a place, it is turned about the vertical only and its foot is on the floor.
        let yaw = Quat::from_yaw_mdeg(40_000).unwrap();
        let (at, turn) = load.resting(Vec3::new(3 * M, 0, 4 * M), yaw).unwrap();
        let [_, x, _, z] = turn.parts();
        assert_eq!((x, z, at.y), (0, 0, 0));
    }
}

/// A control, passing on main too: grips up a thing's height lay it lengthways, as before. A frame of a timber
/// shade (not furniture, not a rack part) is 1.8 m wide and 1.9 m high, held low and high.
#[test]
fn grips_up_its_height_lay_a_load_lengthways_as_before() {
    let bent = stated()["mars:timber_bent"];
    assert_eq!(bent.long, Vec3::new(0, 950_000, 0));
    assert_ne!(bent.turn, Quat::IDENTITY);
    assert_eq!(bent.half_length, 950_000);
}

/// Fails on main with a load as tall as a 2.29 m screen: held by its middle at 1.05 m, its foot 94 mm under the
/// floor.
#[test]
fn no_load_is_carried_with_its_foot_under_the_floor() {
    let screen = Load::of(&held_at_its_sides([2400, 2288, 500], 900)).expect("a load");
    assert_eq!(screen.as_held().unwrap().1, [50_000, 2_338_000]);
    // A part of a building already in that fallback keeps its numbers: its middle at 1.05 m.
    assert_eq!(
        stated()["mars:stair_flight"].as_held().unwrap().1,
        [60_000, 2_040_000]
    );
    let all = stated();
    assert!(all.len() >= 30);
    for (kind, load) in &all {
        let [foot, top] = load.as_held().unwrap().1;
        println!("{kind}: carried from {} to {} mm", foot / 1000, top / 1000);
        assert!(
            foot >= LOW_CLEAR,
            "{kind}: its foot {foot} µm above the floor"
        );
    }
}

/// The set of loads is pinned, and only the nine change side: every other stated load is carried along its longest
/// side as before (a control: that half passes on main), and what states no load still reads by its longest side.
#[test]
fn only_the_nine_tall_kinds_change_the_side_they_are_carried_along() {
    let library = library();
    let all = stated();
    let longest = |e: &Json| {
        let b = e.get("geometry").and_then(|g| g.get("bounds_mm")).unwrap();
        let s: Vec<i128> = b
            .arr()
            .unwrap()
            .iter()
            .map(|v| match v {
                Json::Int(n) => *n,
                _ => 0,
            })
            .collect();
        (0..3).max_by_key(|i| (s[*i], 3 - *i)).unwrap()
    };
    let side = |l: &Load| {
        [l.long.x, l.long.y, l.long.z]
            .iter()
            .position(|v| *v != 0)
            .unwrap()
    };
    let mut moved = Vec::new();
    for (kind, load) in &all {
        if side(load) != longest(&library[kind]) {
            moved.push(kind.as_str());
        }
    }
    // The seven of the nine that are taller than wide; the others' level x side is their longest already.
    assert_eq!(
        moved,
        [
            "eden:arcade_cabinet",
            "eden:bookcase",
            "eden:bookshelf",
            "eden:conference_question",
            "eden:fridge",
            "eden:podium",
            "eden:wardrobe"
        ]
    );
    for kind in STANDING {
        let load = all[kind];
        assert_eq!(side(&load), 0, "{kind}: along its x side");
        assert_eq!(load.turn, Quat::IDENTITY, "{kind}: its upright kept");
        assert_eq!(load.crew, 2);
    }
    // What states no load reads, when it reads at all, along its longest side as before: grip points alone never
    // make a thing a load by being apart along a shorter side.
    for (kind, e) in &library {
        if states_load(e) {
            continue;
        }
        if let Ok(load) = Load::of(e) {
            assert_eq!(side(&load), longest(e), "{kind}");
        }
    }
    let names: Vec<&str> = all.keys().map(String::as_str).collect();
    println!("{} loads: {names:?}", names.len());
    assert_eq!(names, LOADS);
}

/// Fails on main: the straight way was swept at a walking body's heights only (0.22 to 1.8 m), so a box from 1.9 m
/// up was not seen and the lift was admitted.
#[test]
fn a_way_under_a_box_lower_than_the_load_as_carried_is_refused_before_the_lift() {
    let flight = stated()["mars:stair_flight"];
    let (back, front, to) = ([-2 * M, 0], [2 * M, 0], [12 * M, 0]);
    // A deck from 1.9 m up over the whole ground: nobody's body meets it, the flight's top at 2.04 m does.
    let deck = Fixed::with_heights(
        vec![rect(-50 * M, -50 * M, 50 * M, 50 * M)],
        vec![[1_900_000, 2_200_000]],
    );
    let why = flight.way_to(&deck, front, back, to).expect_err("refused");
    assert_eq!(why.name, "carry-load-blocked", "{}", why.detail);
    assert!(
        why.detail.contains("from 60 to 2040 mm above the floor")
            && why.detail.contains("from 1900 to 2200 mm above the floor"),
        "{}",
        why.detail
    );
    // The whole of it fits an answer's detail, far from the origin too.
    let far = |p: [i64; 2]| [p[0] - 400 * M, p[1] - 80 * M];
    let far_deck = Fixed::with_heights(
        vec![rect(-500 * M, -500 * M, 500 * M, 500 * M)],
        vec![[1_900_000, 2_200_000]],
    );
    let why = flight
        .way_to(&far_deck, far(front), far(back), far(to))
        .expect_err("refused");
    assert!(
        why.detail.len() <= replica::intents::DETAIL_MOST
            && why.detail.ends_with("from 1900 to 2200 mm above the floor"),
        "{} bytes: {}",
        why.detail.len(),
        why.detail
    );
    // Controls: a deck over its top, and no deck, are a straight way.
    let high = Fixed::with_heights(
        vec![rect(-50 * M, -50 * M, 50 * M, 50 * M)],
        vec![[2_050_000, 2_200_000]],
    );
    assert_eq!(flight.way_to(&high, front, back, to), Ok(None));
    // A beam across the way, 2.1 m up: a walker and a low load pass under, a 2.29 m screen does not, and the words
    // hold both heights.
    let beam = Fixed::with_heights(
        vec![rect(6 * M, -30 * M, 6 * M + 200_000, 30 * M)],
        vec![[2_100_000, 2_300_000]],
    );
    let path = [back, front, to];
    let screen = stated()["eden:screen"];
    let why = sweep_load(&path, &beam, &screen, 4 * M).expect_err("refused");
    assert!(
        why.detail.contains("from 50 to 2338 mm above the floor")
            && why.detail.contains("from 2100 to 2300 mm above the floor"),
        "{}",
        why.detail
    );
    assert!(screen.way_to(&beam, front, back, to).is_err());
    assert!(sweep_load(&path, &beam, &stated()["eden:fridge"], 4 * M).is_ok());
    assert!(sweep_load(&path, &beam, &flight, 4 * M).is_ok());
}

/// A door is judged on the shape as carried: a standing fridge, 693 mm across, goes through an opening 0.8 m wide.
/// On main the sweep took half its height as its half width, so it would not (and it was no load at all).
#[test]
fn a_standing_load_goes_through_a_door_as_wide_as_it_is_across() {
    let fridge = stated()["eden:fridge"];
    let door = |half: i64| {
        Fixed::with_heights(
            vec![
                rect(6 * M, -30 * M, 6 * M + 200_000, -half),
                rect(6 * M, half, 6 * M + 200_000, 30 * M),
                rect(6 * M, -half, 6 * M + 200_000, half),
            ],
            vec![[0, 2_500_000], [0, 2_500_000], [2_000_000, 2_500_000]],
        )
    };
    let path = [[-M, 0], [M, 0], [12 * M, 0]];
    assert!(sweep_load(&path, &door(400_000), &fridge, 2 * M).is_ok());
    let why = sweep_load(&path, &door(300_000), &fridge, 2 * M).expect_err("too narrow");
    assert!(why.detail.contains("from 0 to 2500 mm"), "{}", why.detail);
    // A lintel at 1.8 m, under its top at 1.835 m: refused with both heights.
    let mut low = door(400_000);
    low.heights[2] = [1_800_000, 2_500_000];
    let why = sweep_load(&path, &low, &fridge, 2 * M).expect_err("too low");
    assert!(
        why.detail.contains("from 150 to 1835 mm above the floor")
            && why.detail.contains("from 1800 to 2500 mm above the floor"),
        "{}",
        why.detail
    );
}

/// Fails on main, which has no such check: a lift under a box lower than the load's top as carried was admitted and
/// stopped by the first step of its rise.
#[test]
fn a_lift_into_a_box_over_the_load_is_refused_with_both_heights() {
    let fridge = stated()["eden:fridge"];
    // It stands at (10, 20) m; its carriers at its two sides bring it to hand height between them.
    let lay = (Vec3::new(10 * M, 0, 20 * M), Quat::IDENTITY);
    let from = fridge.lying(lay).unwrap();
    let to = Carry::pose_at(
        Vec3::new(10 * M + 685_000, 0, 20 * M),
        Vec3::new(10 * M - 685_000, 0, 20 * M),
        fridge.carried,
    )
    .unwrap();
    let over = |lo: i64, hi: i64| {
        Fixed::with_heights(vec![rect(9 * M, 19 * M, 11 * M, 21 * M)], vec![[lo, hi]])
    };
    // At rest its top is 1685 mm up; carried, 1835 mm. A shelf from 1.7 m is in between.
    let why = lift_way(&over(1_700_000, 1_900_000), &fridge, from, to, 0).expect_err("refused");
    assert_eq!(why.name, "carry-load-blocked");
    assert_eq!(
        why.detail,
        "lifted, it reaches from 150 to 1835 mm above the floor; the box at (9000, 19000) mm is from 1700 to 1900 mm \
         above the floor; next: clear what is in its way"
    );
    // One above its top as carried, the floor under it, and a box beside it stop nothing.
    assert_eq!(
        lift_way(&over(1_835_000, 2_500_000), &fridge, from, to, 0),
        Ok(())
    );
    assert_eq!(lift_way(&over(-200_000, 0), &fridge, from, to, 0), Ok(()));
    let beside = Fixed::with_heights(vec![rect(12 * M, 19 * M, 13 * M, 21 * M)], vec![[0, 3 * M]]);
    assert_eq!(lift_way(&beside, &fridge, from, to, 0), Ok(()));
    // A wall it already stands in where it rests (its own box, a thing it leans in) is nothing new to rise into.
    let wall = Fixed::with_heights(
        vec![rect(10 * M + 300_000, 19 * M, 11 * M, 21 * M)],
        vec![[0, 3 * M]],
    );
    assert_eq!(lift_way(&wall, &fridge, from, to, 0), Ok(()));
    // A low load lifted under the same shelf is not stopped: its top as carried stays under it.
    let low = Load::of(&held_at_its_sides([1200, 700, 600], 400)).unwrap();
    let from = low.lying(lay).unwrap();
    let to = Carry::pose_at(
        Vec3::new(11 * M, 0, 20 * M),
        Vec3::new(9 * M, 0, 20 * M),
        low.carried,
    )
    .unwrap();
    assert_eq!(
        lift_way(&over(1_700_000, 1_900_000), &low, from, to, 0),
        Ok(())
    );
}

/// A load lying at `lay` with its carriers 0.45 m off its line, on its left, as they would lift it, and a seated
/// part from `near` to 1 m beyond that off its side there (µm from the load's own side), of `heights`, with `more`
/// boxes (each a quad, 3 m high): the lying node, the node as those carriers would lift it, and the boxes.
fn beside(
    load: &Load,
    lay: (Vec3, Quat),
    near: i64,
    heights: [i64; 2],
    more: Vec<Quad>,
) -> ((Vec3, Quat), (Vec3, Quat), Fixed) {
    let from = load.lying(lay).expect("it lies");
    let x = from.1.rotate(Vec3::new(M, 0, 0)).unwrap();
    let (a, middle) = ([x.x, x.z], [from.0.x, from.0.z]);
    let [b, f] = load.places();
    let off = |along: i64| {
        let p = Load::stand_at(middle, a, [along, 450_000]);
        Vec3::new(p[0], lay.0.y, p[1])
    };
    let to = Carry::pose_at(off(f), off(b), load.carried).unwrap();
    // The load's own side, as it lies: the farthest of its outline's corners off its line, on that side.
    let (q, _) = super::outline_at(load, from, 0).unwrap();
    let n = [-a[1], a[0]];
    let w = q
        .iter()
        .map(|c| {
            let d = [c[0] - middle[0], c[1] - middle[1]];
            (i128::from(d[0]) * i128::from(n[0]) + i128::from(d[1]) * i128::from(n[1])) as i64 / M
        })
        .max()
        .unwrap();
    let l = load.half_length;
    let part = [
        [-l, w + near],
        [l, w + near],
        [l, w + near + M],
        [-l, w + near + M],
    ]
    .map(|p| Load::stand_at(middle, a, p));
    let mut quads = vec![part];
    let mut spans = vec![heights];
    for q in more {
        quads.push(q);
        spans.push([0, 3 * M]);
    }
    (from, to, Fixed::with_heights(quads, spans))
}

/// The two places a refusal's next names, front then back (µm), or None.
fn named_places(detail: &str) -> Option<[i64; 4]> {
    let next = detail
        .split("; next: lift it where it lies, front at ")
        .nth(1)?;
    let n: Vec<i64> = next
        .split(|c: char| !(c.is_ascii_digit() || c == '-'))
        .filter(|t| !t.is_empty())
        .map(|t| t.parse::<i64>().unwrap() * 1000)
        .collect();
    n[..].try_into().ok()
}

/// #8961: carriers who stand off a lying load's line bring it between them as they lift it, onto what stands beside
/// it: refused, and the next names where its front and back stand to lift it where it lies, from which the same lift
/// is admitted. A rack's beam and a load that is no rack's. Fails on main, whose refusal named no next.
#[test]
fn a_lift_onto_what_is_beside_it_names_where_to_lift_it_from() {
    let generic = Load::of(&held_at_its_sides([2400, 80, 60], 40)).expect("a load");
    for load in [stated()["mars:rack_beam"], generic] {
        let lay = (Vec3::new(10 * M, 0, 20 * M), Quat::IDENTITY);
        let (from, to, fixed) = beside(&load, lay, 200_000, [0, 3 * M], Vec::new());
        let why = lift_way(&fixed, &load, from, to, 0).expect_err("refused");
        assert_eq!(why.name, "carry-load-blocked");
        let [fx, fz, bx, bz] = named_places(&why.detail)
            .unwrap_or_else(|| panic!("a place to lift it from: {}", why.detail));
        let there =
            Carry::pose_at(Vec3::new(fx, 0, fz), Vec3::new(bx, 0, bz), load.carried).unwrap();
        assert_eq!(
            lift_way(&fixed, &load, from, there, 0),
            Ok(()),
            "{}",
            why.detail
        );
        assert!(why.detail.len() <= super::LIFT_WORDS_MOST, "{}", why.detail);
    }
}

/// #8961 (review): a place where a body cannot stand (a post there, or a box off an axis nearer than the 0.34 m a
/// standing body keeps) is never named; the next is to clear the way. Fails on fe4e77f294, which named the place the
/// post stands on, and on 76e0c646c2, which named the place the box is beside.
#[test]
fn a_lift_advises_no_place_a_body_cannot_stand_on() {
    let generic = Load::of(&held_at_its_sides([2400, 80, 60], 40)).expect("a load");
    for load in [stated()["mars:rack_beam"], generic] {
        let lay = (Vec3::new(10 * M, 0, 20 * M), Quat::IDENTITY);
        let (from, _, _) = beside(&load, lay, 200_000, [0, 3 * M], Vec::new());
        let [_, front] = super::lift_stations(&load, from).unwrap().unwrap();
        let post = rect(
            front[0] - 100_000,
            front[1] - 100_000,
            front[0] + 100_000,
            front[1] + 100_000,
        );
        let (from, to, fixed) = beside(&load, lay, 200_000, [0, 3 * M], vec![post]);
        let why = lift_way(&fixed, &load, from, to, 0).expect_err("refused");
        assert!(
            why.detail.ends_with("; next: clear what is in its way"),
            "{}",
            why.detail
        );
        // A box whose corner is 250 mm from the place at 22.5° off an axis: within the ground a standing body keeps
        // (0.34 m), where two squares, one turned an eighth, leave a notch (they reach 0.765 of their radius there).
        let k = [250_000 * 924 / 1000, 250_000 * 383 / 1000];
        let c = [front[0] + k[0], front[1] + k[1]];
        let notch = rect(c[0], c[1], c[0] + 200_000, c[1] + 200_000);
        let (from, to, fixed) = beside(&load, lay, 200_000, [0, 3 * M], vec![notch]);
        let why = lift_way(&fixed, &load, from, to, 0).expect_err("refused");
        assert!(
            why.detail.ends_with("; next: clear what is in its way"),
            "a box in a notch: {}",
            why.detail
        );
    }
}

/// #8961 (review): a lift from the places that would be clear by less than a carrier's arrival tolerance
/// ([`super::LIFT_ADVICE_MARGIN`], 100 mm) is not advised: carriers that far off would be refused again in the same
/// words. One clear by more is. Fails on fe4e77f294, which advised the lift clear by 20 mm.
#[test]
fn a_lift_clear_by_a_hair_is_not_advised() {
    let generic = Load::of(&held_at_its_sides([2400, 80, 60], 40)).expect("a load");
    for load in [stated()["mars:rack_beam"], generic] {
        let lay = (Vec3::new(10 * M, 0, 20 * M), Quat::IDENTITY);
        let (from, to, fixed) = beside(&load, lay, 20_000, [0, 3 * M], Vec::new());
        let why = lift_way(&fixed, &load, from, to, 0).expect_err("refused");
        assert!(
            why.detail.ends_with("; next: clear what is in its way"),
            "{}",
            why.detail
        );
        let (from, to, fixed) = beside(&load, lay, 150_000, [0, 3 * M], Vec::new());
        let why = lift_way(&fixed, &load, from, to, 0).expect_err("refused");
        assert!(named_places(&why.detail).is_some(), "{}", why.detail);
    }
}

/// #8961 (review): far from the origin (about 1 km either way) and with every height negative (the carriers' floor 5 m
/// above where it lies), the words still fit an answer with the thing's short id before them: the box's clause goes
/// first and the next stays whole. Fails on fe4e77f294, whose words ran past that.
#[test]
fn a_lift_refusal_far_out_with_negative_heights_fits_an_answer() {
    let load = stated()["mars:rack_beam"];
    let lay = (
        Vec3::new(-1_000 * M - 123_456, 0, -1_000 * M - 654_321),
        Quat::IDENTITY,
    );
    let (from, to, fixed) = beside(&load, lay, 200_000, [-6 * M, -3 * M], Vec::new());
    let why = lift_way(&fixed, &load, from, to, 5 * M).expect_err("refused");
    let sent = format!("ff:18446744073709551615: {}", why.detail);
    assert!(
        sent.len() <= replica::intents::DETAIL_MOST,
        "{} bytes: {sent}",
        sent.len()
    );
    assert!(
        why.detail.starts_with("lifted, it reaches from -4"),
        "{}",
        why.detail
    );
    assert!(!why.detail.contains("the box at"), "{}", why.detail);
    let [fx, fz, bx, bz] = named_places(&why.detail).unwrap_or_else(|| panic!("{}", why.detail));
    assert!(
        fx < -M * 1000 / 2 && fz < -M * 1000 / 2 && bx < 0 && bz < 0,
        "{}",
        why.detail
    );
}

/// #8961 (review): advice that cannot be worked out never replaces the refusal: its words keep the plain next.
#[test]
fn a_lift_whose_advice_fails_keeps_its_refusal() {
    let fixed = Fixed::with_heights(vec![rect(0, 0, M, M)], vec![[0, 3 * M]]);
    let failed = super::refuse("part-pose", "no outline");
    let words = super::lift_words(&fixed, 0, [100_000, 1_100_000], failed);
    assert_eq!(
        words,
        "lifted, it reaches from 100 to 1100 mm above the floor; the box at (0, 0) mm is from 0 to 3000 mm above the \
         floor; next: clear what is in its way"
    );
}

/// The loads the library has, 47: the 31 before #8885, the nine tall kinds, the camp's lectern (#11683), and the six
/// that one alone moves too: benches, tables, a desk, a sofa (#12181). A kind that newly reads as a load is a decision,
/// so it is added here by name.
const LOADS: &[&str] = &[
    "eden:arcade_cabinet",
    "eden:bed",
    "eden:bench",
    "eden:bench_seat",
    "eden:bookcase",
    "eden:bookshelf",
    "eden:bunk",
    "eden:camp_bench",
    "eden:camp_lectern",
    "eden:camp_table",
    "eden:canoe",
    "eden:conference_question",
    "eden:desk",
    "eden:fridge",
    "eden:gravel_sieve",
    "eden:log",
    "eden:long_table",
    "eden:office_desk",
    "eden:pew",
    "eden:piano",
    "eden:picnic_table",
    "eden:podium",
    "eden:pool_table",
    "eden:pot",
    "eden:repairable_bench",
    "eden:rowing_boat",
    "eden:screen",
    "eden:shop_shelving",
    "eden:sofa",
    "eden:table",
    "eden:wall_board",
    "eden:wardrobe",
    "eden:workbench",
    "mars:deck_beam",
    "mars:generator",
    "mars:pallet_crates",
    "mars:plywood_sheet",
    "mars:rack_beam",
    "mars:rack_upright",
    "mars:rack_upright_12ft",
    "mars:rack_upright_6m",
    "mars:shade_cloth",
    "mars:stair_flight",
    "mars:timber_bent",
    "mars:timber_bundle",
    "mars:timber_rail",
    "mars:two_by_four",
];
