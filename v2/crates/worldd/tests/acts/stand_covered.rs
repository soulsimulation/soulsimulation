//! A thing's stand point may be covered by furniture: a bench stands before the long table that is wiped from there
//! (Mars camp's kitchen, Eden's railway station). The walk to such a point ended on the nearest place beside it, chosen
//! by the walk alone, and the move after it was refused `no-place-to-stand` from 700 mm off, though the same Soul did it
//! from another side. Now that walk ends on a place its move reaches from, where there is one it can walk to; the
//! reach is the same, no wall is reached through, and with no such place the refusal stays.
//! `cargo test -p worldd --test acts stand_covered -- --nocapture`.
use super::*;

/// The long table as content writes it: 2.77 m by 0.87 m, wiped from 0.85 m before its middle with a reach of 0.6 m.
fn table() -> Json {
    let written = include_str!("../../../../../content/kinds/furniture/long_table.json");
    let kind = "\"kind\": \"eden:long_table\"";
    assert!(written.contains(kind));
    parse(&written.replace(kind, "\"kind\": \"test:vessel\"")).unwrap()
}

/// What the table's legs keep a body off: its middle and half sizes, mm from the table's middle.
const LEGS: [i64; 4] = [0, 0, 1225, 335];

fn table_at() -> Vec3 {
    south(12_000_000)
}

/// One who comes from `from` (mm from the table's middle) wipes the table among `walls`: the answer, its words, and
/// where it stands at the end, mm.
fn wipes(walls: &[[i64; 4]], from: [i64; 2]) -> (Result<Vec<u64>, String>, String, [i64; 2]) {
    let t = table_at();
    let start = Vec3::new(t.x + from[0] * 1000, 0, t.z + from[1] * 1000);
    let g = ground();
    let who = id(300);
    let built = world_of(
        zone_place(),
        vec![
            create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
            create(vessel(), VESSEL, g, t),
            create(who, WALKER, g, start),
        ],
    );
    let all: Vec<[i64; 4]> = [LEGS].iter().chain(walls).copied().collect();
    let make = move || {
        let town = super::blocked_by_whom::town_walled(table_at(), &all);
        super::blocked_by_whom::standing(town, &[(who, start)], &[])
    };
    let store = Mem::with(Vec::new());
    let kinds = Json::Obj(vec![(VESSEL.into(), table())]);
    let run = lockstep_kinds(built, make, store, kinds);
    let (reply, rx) = std::sync::mpsc::channel();
    let bytes = intent_bytes(who, 1, "test:wipe", Some(vessel()), BTreeMap::new());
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
    let mut at = start;
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        if let Some(Value::Array(rows)) = Part::read(&rec).unwrap().rest.get(&answers::BODIES) {
            for (_, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                at = pose.position;
            }
        }
    }
    run.stop();
    let words = String::from_utf8_lossy(&last);
    let words = words.chars().filter(|c| !c.is_control()).collect();
    let mm = [(at.x - t.x) / 1000, (at.z - t.z) / 1000];
    let answer = answer_in(&last).1;
    println!("from {from:?}: {answer:?} at {mm:?} mm of the table: {words}");
    (answer, words, mm)
}

/// Where a bench stands before the table in Mars camp's kitchen and in Eden's railway station: from every side the
/// table is wiped, from a place beside the bench.
#[test]
fn a_table_with_a_bench_before_it_is_wiped_whichever_way_one_comes() {
    for bench in [950, 922] {
        for from in [
            [-1_500, 4_200],
            [0, 4_200],
            [1_800, 3_600],
            [-3_500, -2_650],
            [0, -3_000],
        ] {
            let (answer, words, at) = wipes(&[[0, bench, 615, 135]], from);
            assert!(
                answer.is_ok(),
                "bench at {bench}, from {from:?}: {answer:?} {words}, stood at {at:?}"
            );
        }
    }
}

/// The near side and both ends shut off: it is wiped from the far side.
#[test]
fn a_table_shut_off_on_its_near_side_is_wiped_from_the_far_side() {
    let shut = [
        [0, 950, 2_300, 150],
        [-1_650, 300, 150, 500],
        [1_650, 300, 150, 500],
    ];
    let (answer, words, at) = wipes(&shut, [0, 4_200]);
    assert!(answer.is_ok(), "{answer:?} {words}, stood at {at:?}");
    assert!(at[1] < 0, "on its far side: {at:?}");
}

/// Shut in all round, or with a wall along its far side: nobody reaches it, nobody goes behind the wall for it, and the
/// refusal says so.
#[test]
fn a_table_nobody_can_come_to_is_refused_as_before() {
    let near = [
        [0, 950, 2_300, 150],
        [-2_150, 0, 150, 1_100],
        [2_150, 0, 150, 1_100],
    ];
    for far in [[0, -950, 2_300, 150], [0, -480, 6_000, 25]] {
        let walls: Vec<[i64; 4]> = near.iter().chain([&far]).copied().collect();
        let (answer, words, at) = wipes(&walls, [0, 4_200]);
        let no = answer.expect_err("nobody reaches it");
        assert_eq!(no, "no-place-to-stand", "{words}");
        assert!(at[1] > 0, "not behind it: {at:?}");
    }
}
