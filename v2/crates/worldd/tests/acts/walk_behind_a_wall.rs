//! A walk is done only on its target's own side of a wall. A thing among furniture, or a point in a doorway's
//! clearance, cannot be stood on; the place chosen beside it was the cheapest by walk and gap alone, so with a long way
//! round it lay behind the wall, and the walk was called done there: 2.8 to 4.2 m off in three houses, 6.3 m in a
//! fourth. Now the walk goes round; where no place on the target's side can be walked to, it ends
//! `walk.stopped-short` and says how far off.
//! `cargo test -p worldd --test acts walk_behind_a_wall -- --nocapture`.
use super::*;

/// What stands on the thing's place, so that nobody stands there: its middle and half sizes, mm.
const FURNITURE: [i64; 4] = [0, 0, 400, 300];
/// A wall 0.9 m from the thing, 8 m long.
const WALL: [i64; 4] = [0, 900, 4_000, 50];

/// One who comes from `from` walks to the thing standing at `at`, or to the point there: the answer, its words, and
/// where it stands at the end; `walls` and all places in mm from `at`.
fn walks(
    at: Vec3,
    walls: &[[i64; 4]],
    from: [i64; 2],
    to_thing: bool,
) -> (Result<Vec<u64>, String>, String, [i64; 2]) {
    let start = Vec3::new(at.x + from[0] * 1000, 0, at.z + from[1] * 1000);
    let g = ground();
    let who = id(300);
    let built = world_of(
        zone_place(),
        vec![
            create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
            create(vessel(), VESSEL, g, at),
            create(who, WALKER, g, start),
        ],
    );
    let all = walls.to_vec();
    let make = move || {
        let town = super::blocked_by_whom::town_walled(at, &all);
        super::blocked_by_whom::standing(town, &[(who, start)], &[])
    };
    let run = lockstep_on(built, make);
    let (reply, rx) = std::sync::mpsc::channel();
    let (target, with) = match to_thing {
        true => (vessel(), BTreeMap::new()),
        false => (g, point(at)),
    };
    let bytes = intent_bytes(who, 1, "test:walk", Some(target), with);
    let ask = answers::Event::ArrivalAt {
        tick: 1,
        bytes,
        reply,
    };
    run.world.events.send(ask).unwrap();
    let (done, ran) = std::sync::mpsc::channel();
    let end = answers::Event::RunTo { tick: 700, done };
    run.world.events.send(end).unwrap();
    ran.recv().unwrap();
    let said = rx.try_iter().filter(|f| answers::progress_of(f).is_none());
    let last = said.last().expect("answered in time");
    let log = run.store.0.lock().unwrap().bytes.clone();
    let mut stood = start;
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        if let Some(Value::Array(rows)) = Part::read(&rec).unwrap().rest.get(&answers::BODIES) {
            for (_, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                stood = pose.position;
            }
        }
    }
    run.stop();
    let words = String::from_utf8_lossy(&last);
    let words = words.chars().filter(|c| !c.is_control()).collect();
    let mm = [(stood.x - at.x) / 1000, (stood.z - at.z) / 1000];
    let answer = answer_in(&last).1;
    println!("from {from:?}, thing {to_thing}: {answer:?} at {mm:?} mm of it: {words}");
    (answer, words, mm)
}

fn thing_at() -> Vec3 {
    south(12_000_000)
}

/// With nothing between them the Soul stops on its own side, as before; with the wall, it goes round it.
#[test]
fn a_walk_to_a_thing_behind_a_wall_goes_round_it() {
    let (answer, words, at) = walks(thing_at(), &[FURNITURE], [0, 2_400], true);
    assert!(answer.is_ok(), "{answer:?} {words}");
    assert!(at[1] > 0 && at[1] < 1_300, "beside it, on its side: {at:?}");
    for from in [[0, 2_400], [1_500, 2_000], [-2_500, 1_400]] {
        let (answer, words, at) = walks(thing_at(), &[FURNITURE, WALL], from, true);
        assert!(answer.is_ok(), "from {from:?}: {answer:?} {words}");
        assert!(at[1] < 850, "from {from:?}, on the thing's side: {at:?}");
    }
}

/// A thing in a full corner: the only floor within 1.5 m of it is a strip a quarter of a metre wide between its own
/// furniture and a screen. The walk ends there, not at the end of the furniture 2.1 m off.
#[test]
fn a_walk_to_a_thing_in_a_narrow_corner_ends_beside_it() {
    let corner = [[0, 0, 1_100, 500], [0, 1_490, 2_000, 50]];
    for from in [[0, 2_400], [2_600, 0]] {
        let (answer, words, at) = walks(thing_at(), &corner, from, true);
        assert!(answer.is_ok(), "from {from:?}: {answer:?} {words}");
        let off = (at[0].pow(2) + at[1].pow(2)).isqrt();
        assert!(off <= 1_400, "from {from:?}: {off} mm off, {at:?}");
    }
}

/// The room about the thing is shut: the walk ends outside it and is no arrival.
#[test]
fn a_walk_to_a_thing_in_a_shut_room_is_never_done_outside_it() {
    let room = [
        FURNITURE,
        [0, 900, 2_000, 50],
        [0, -1_700, 2_000, 50],
        [-2_000, -400, 50, 1_350],
        [2_000, -400, 50, 1_350],
    ];
    let (answer, words, at) = walks(thing_at(), &room, [0, 2_400], true);
    let no = answer.expect_err("nobody can come to it");
    assert_eq!(no, "walk.stopped-short", "{words}");
    let off = (at[0].pow(2) + at[1].pow(2)).isqrt();
    let said = words
        .split("stopped ")
        .nth(1)
        .and_then(|w| w.split(' ').next()?.parse::<i64>().ok())
        .expect("how far off it stands");
    assert!(
        (said - off).abs() <= 2,
        "says {said} mm, stands {off} mm off"
    );
}

/// A point 0.5 m before the hall's front door, where nobody stops, and a screen before it: the walk is moved out of
/// the doorway's clearance on the point's side of the screen.
#[test]
fn a_walk_to_a_point_by_a_doorway_is_not_done_behind_a_screen() {
    let door = testworld::HALL_Z - testworld::HALL_DEPTH / 2 - testworld::WALL / 2;
    let at = Vec3::new(0, 0, (door - 500) * 1000);
    for (screen, from) in [
        ([0, -900, 5_000, 50], [0, -2_400]),
        ([0, -900, 5_000, 50], [1_200, -1_900]),
    ] {
        let (answer, words, at) = walks(at, &[screen], from, false);
        assert!(answer.is_ok(), "from {from:?}: {answer:?} {words}");
        assert!(at[1] > -850, "from {from:?}, on the point's side: {at:?}");
    }
}
