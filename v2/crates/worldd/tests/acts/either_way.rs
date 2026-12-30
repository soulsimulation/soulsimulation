//! #11808: a way with two ends is walked from the end its walker comes to, out at the other. A bridge's `cross` went to
//! one end and then to the other, always in that order: who came from the second end crossed, turned round and was back
//! on their own side, 50 m for nothing, and was told `done`.
//! `cargo test -p worldd --test acts either_way -- --nocapture`.
use super::listed::{arrive, ended, run_to};
use super::*;

const WAY: &str = "test:way";
/// Half its length, mm.
const HALF: i64 = 6_000;
/// Ticks given to one act.
const EACH: i64 = 900;

/// A way from its west end to its east end, `word` in its one act.
fn entry(word: &str, to_areas: bool) -> Json {
    let ends = format!(
        r#""points": {{ "west": {{ "role": "stand", "at_mm": [-{HALF}, 0, 0] }},
            "east": {{ "role": "stand", "at_mm": [{HALF}, 0, 0] }} }}"#
    );
    // (a bridge's ends are areas, 1 m round)
    let areas = format!(
        r#""areas": {{ "west": {{ "at_mm": [-{HALF}, 0, 0], "radius_mm": 1000 }},
            "east": {{ "at_mm": [{HALF}, 0, 0], "radius_mm": 1000 }} }}"#
    );
    let ends = if to_areas { areas } else { ends };
    parse(&format!(
        r#"{{ "format": "souls-entry/1", "kind": "{WAY}", "owner": "place", {ends},
          "geometry": {{ "bounds_mm": [12000, 100, 2000] }},
          "forms": {{ "cross": {{ "who": "anyone", "starts": "act", {word} "needs": [],
            "steps": [{{ "step": "walk_to", "point": "west" }}, {{ "step": "walk_to", "point": "east" }}],
            "effects": [] }} }} }}"#
    ))
    .unwrap()
}

fn way() -> Id {
    id(420)
}
fn way_at() -> Vec3 {
    south(14_000_000)
}

/// One who stands at `from` (mm from the way's middle) crosses `times` times: where they are after each, and how often
/// they came past its middle.
fn crossed(word: &str, walls: &[[i64; 4]], from: [i64; 2], times: i64) -> Vec<([i64; 2], usize)> {
    crossed_on(borrowed(), entry(word, false), walls, from, times)
}

/// The same of a way whose ends are areas, as a bridge's are.
fn crossed_over(walls: &[[i64; 4]], from: [i64; 2], times: i64) -> Vec<([i64; 2], usize)> {
    crossed_on(borrowed(), entry(EITHER, true), walls, from, times)
}

fn borrowed() -> (Id, Change) {
    borrowing(create(way(), "test:borrower", ground(), way_at()), WAY, &[])
}

/// The same on the way `laid`, whose middle is at [`way_at`].
fn crossed_on(
    laid: (Id, Change),
    entry: Json,
    walls: &[[i64; 4]],
    from: [i64; 2],
    times: i64,
) -> Vec<([i64; 2], usize)> {
    let at = way_at();
    let start = Vec3::new(at.x + from[0] * 1000, 0, at.z + from[1] * 1000);
    let (g, who) = (ground(), id(300));
    let built = world_of(
        zone_place(),
        vec![
            create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
            laid,
            create(who, WALKER, g, start),
        ],
    );
    let all = walls.to_vec();
    let make = move || {
        let town = super::blocked_by_whom::town_walled(at, &all);
        super::blocked_by_whom::standing(town, &[(who, start)], &[])
    };
    let kinds = Json::Obj(vec![(WAY.into(), entry)]);
    let run = lockstep_kinds(built, make, Mem::with(Vec::new()), kinds);
    for k in 0..times {
        let bytes = intent_bytes(
            who,
            k as u64 + 1,
            "test:cross",
            Some(way()),
            BTreeMap::new(),
        );
        let rx = arrive(&run, k * EACH + 1, bytes);
        run_to(&run, (k + 1) * EACH);
        let (_, answer, words) = ended(&rx);
        assert!(answer.is_ok(), "from {from:?}, {k}: {answer:?} {words}");
    }
    let log = run.store.0.lock().unwrap().bytes.clone();
    let mut rows: Vec<(i64, [i64; 2])> = Vec::new();
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        let part = Part::read(&rec).unwrap();
        let Some(Value::Uint(tick)) = part.rest.get(&answers::TICK) else {
            continue;
        };
        let tick = i64::try_from(*tick).unwrap();
        if let Some(Value::Array(all)) = part.rest.get(&answers::BODIES) {
            for (_, pose, _) in all.iter().filter_map(worldd::bodies::read_row) {
                let mm = [
                    (pose.position.x - at.x) / 1000,
                    (pose.position.z - at.z) / 1000,
                ];
                rows.push((tick, mm));
            }
        }
    }
    run.stop();
    let mut before = from;
    let mut each = Vec::new();
    for k in 0..times {
        let mut past = 0;
        for (_, mm) in rows
            .iter()
            .filter(|(t, _)| (k * EACH..(k + 1) * EACH).contains(t))
        {
            past += usize::from((before[0] < 0) != (mm[0] < 0));
            before = *mm;
        }
        each.push((before, past));
    }
    println!("#11808 from {from:?}, walls {walls:?}: {each:?}");
    each
}

const EITHER: &str = r#""either_way": true,"#;

fn is_at(at: [i64; 2], x: i64) -> bool {
    (at[0] - x).abs() < 700 && at[1].abs() < 700
}

/// From either side one crossing ends at the other end and comes past the middle once; the next goes back.
#[test]
fn i11808_a_way_is_crossed_once_from_whichever_end_one_comes() {
    for (from, first) in [
        ([-8_000, 1_500], HALF),
        ([8_000, 1_500], -HALF),
        // (on it already, a little nearer to one end)
        ([1_000, 0], -HALF),
    ] {
        let went = crossed(EITHER, &[], from, 3);
        for (k, (at, past)) in went.iter().enumerate() {
            let end = if k % 2 == 0 { first } else { -first };
            assert!(is_at(*at, end), "from {from:?}, act {k}: {at:?}");
            assert_eq!(*past, 1, "from {from:?}, act {k}: past the middle");
        }
    }
}

/// An act that doesn't say so keeps its written order: a round, a procession.
#[test]
fn i11808_walks_in_an_order_keep_it() {
    let went = crossed("", &[], [8_000, 1_500], 1);
    assert!(is_at(went[0].0, HALF) && went[0].1 == 2, "{went:?}");
}

/// The nearer end is the far one on foot: a lane with walls on both sides and shut in the west, and one who stands
/// outside it by its west end. The way there goes in at the east end; that was the crossing, and it ends in the west.
#[test]
fn i11808_who_comes_in_by_the_other_end_is_not_sent_back() {
    let lane = [
        [-1_000, 1_100, 6_500, 50],
        [-1_000, -1_100, 6_500, 50],
        [-7_500, 0, 50, 1_100],
    ];
    let went = crossed(EITHER, &lane, [-4_000, 2_400], 1);
    let (at, past) = went[0];
    assert!(is_at(at, -HALF), "{at:?}");
    // (once outside the lane, once in it)
    assert_eq!(past, 2);
}

/// A way drawn along a line of its own, as Eden's bridges are: it is placed at the world's origin, far off, and its ends
/// are the line's. Measured by the origin, the same end was the nearer one from everywhere.
#[test]
fn i11808_a_way_drawn_along_a_line_is_crossed_once_from_either_end() {
    let at = way_at();
    let mm = |v: i64| match u64::try_from(v) {
        Ok(v) => Value::Uint(v),
        Err(_) => Value::Nint(v.unsigned_abs() - 1),
    };
    let end = |by: i64| Value::Array(vec![mm(at.x / 1000 + by), mm(at.z / 1000)]);
    let line = Value::Array(vec![end(-HALF), end(HALF)]);
    for (from, first) in [([-8_000, 1_500], HALF), ([8_000, 1_500], -HALF)] {
        let drawn = create(way(), "test:borrower", ground(), Vec3::ZERO);
        let laid = borrowing(drawn, WAY, &[(import_eden::F_LINE, line.clone())]);
        let went = crossed_on(laid, entry(EITHER, false), &[], from, 2);
        for (k, (at, past)) in went.iter().enumerate() {
            let end = if k % 2 == 0 { first } else { -first };
            assert!(is_at(*at, end), "from {from:?}, act {k}: {at:?}");
            assert_eq!(*past, 1, "from {from:?}, act {k}: past the middle");
        }
    }
}

/// #11970: between two areas, as a bridge's ends are, whoever crosses stands past the far end when the act is done. Before,
/// it ended on the near side of that area, 1.6 m before the end, on the planks. Where a wall right behind the far end
/// leaves no ground past it, it ends by the end, as before: also behind a thin one with open ground on its other side,
/// round which it would have to go.
#[test]
fn i11970_who_crosses_stands_on_the_other_side() {
    for (from, side) in [([-8_000, 1_500], 1), ([8_000, 1_500], -1)] {
        let went = crossed_over(&[], from, 2);
        for (k, (at, past)) in went.iter().enumerate() {
            let out = at[0] * if k % 2 == 0 { side } else { -side } - HALF;
            assert!(
                (300..1_500).contains(&out),
                "from {from:?}, act {k}: {at:?}"
            );
            assert_eq!(*past, 1, "from {from:?}, act {k}: past the middle");
        }
    }
    // Half their width along the way: 3.4 m from 0.3 m past the end, and 0.2 m from 1.5 m, then from 0.5 m past it.
    for (middle, half) in [(2_000, 1_700), (1_600, 100), (600, 100)] {
        let wall = [[HALF + middle, 0, half, 4_000]];
        let (at, past) = crossed_over(&wall, [-8_000, 1_500], 1)[0];
        assert!(
            (HALF - 1_800..HALF + middle - half).contains(&at[0]),
            "a wall {middle} mm past the end: {at:?}"
        );
        assert_eq!(past, 1);
    }
}
