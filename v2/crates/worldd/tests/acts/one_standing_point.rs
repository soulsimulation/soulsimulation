//! #10293: a thing used from one standing point serves everyone who comes, not the first alone. A form walks to the point
//! its entry gives and then makes its move. While whoever used it last still stood there, the next one's walk stopped
//! behind them and its move was refused `out-of-reach`. Now that walk ends on the nearest free place on the same side
//! from which the move reaches; with none left, the act is refused `place.none-free`, naming who stands on the point.
use super::*;

/// A board 1.6 m wide, used from one point 0.8 m before it. Its front faces +z.
fn board_entry() -> Json {
    parse(
        r#"{ "format": "souls-entry/1", "kind": "test:vessel", "owner": "thing",
      "points": { "front": { "role": "stand", "at_mm": [0, 0, 800], "yaw_mdeg": 180000 },
        "sheet": { "role": "contact", "at_mm": [0, 1320, 65] } },
      "geometry": { "bounds_mm": [1600, 1960, 400] },
      "forms": { "post": { "who": "anyone", "starts": "act",
        "steps": [{ "step": "walk_to", "point": "front" }, { "step": "move", "move": "press", "at": "sheet" }],
        "effects": [] } } }"#,
    )
    .unwrap()
}

/// Where the board stands: on open ground, everyone's way to it clear.
fn board_at() -> Vec3 {
    south(12_000_000)
}

/// Who comes, in this order: three from before the board, the third past the first two, one from behind it, then five
/// more from before it.
fn comers() -> Vec<(Id, Vec3)> {
    let b = board_at();
    let front = |k: i64| Vec3::new(b.x - 4_000_000 + k * 1_000_000, 0, b.z + 5_000_000);
    let mut all: Vec<(Id, Vec3)> = (0..8).map(|k| (id(300 + k as u64), front(k))).collect();
    all.insert(3, (id(320), Vec3::new(b.x, 0, b.z - 4_000_000)));
    all
}

fn crowd() -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = super::blocked_by_whom::town_walled(board_at(), &[[0, 0, 800, 50]]);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let mut b = Bodies::new(town, 50_000)?;
    for (who, at) in comers() {
        let placed = b.town.surfaces[&ground].place(who, frame, at, Quat::IDENTITY)?;
        b.add_body(humanoid(), placed)?;
    }
    Ok(b)
}

/// Every one of them uses the board, one after the other, and stays where it ended: each one's answer, its words, and
/// where it stands.
fn in_turn() -> Vec<(Id, Result<Vec<u64>, String>, Vec3)> {
    let g = ground();
    let mut built = vec![
        create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
        create(vessel(), VESSEL, g, board_at()),
    ];
    built.extend(
        comers()
            .iter()
            .map(|(who, at)| create(*who, WALKER, g, *at)),
    );
    let kinds = Json::Obj(vec![(VESSEL.into(), board_entry())]);
    let run = lockstep_kinds(
        world_of(zone_place(), built),
        crowd,
        Mem::with(Vec::new()),
        kinds,
    );
    let mut answers = Vec::new();
    for (k, (who, _)) in comers().iter().enumerate() {
        let (tx, rx) = std::sync::mpsc::channel();
        let tick = 1 + 400 * k as i64;
        let bytes = intent_bytes(*who, 1, "test:post", Some(vessel()), BTreeMap::new());
        let events = &run.world.events;
        events
            .send(answers::Event::ArrivalAt {
                tick,
                bytes,
                reply: tx,
            })
            .unwrap();
        let (done, ran) = std::sync::mpsc::channel();
        events
            .send(answers::Event::RunTo {
                tick: tick + 399,
                done,
            })
            .unwrap();
        ran.recv().unwrap();
        let last = (rx.try_iter())
            .filter(|f| answers::progress_of(f).is_none())
            .last();
        let frame = last.expect("answered within 20 s");
        println!("{who:?}: {:?}", String::from_utf8_lossy(&frame));
        answers.push((*who, answer_in(&frame).1));
    }
    let log = run.store.0.lock().unwrap().bytes.clone();
    let mut at = BTreeMap::new();
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        if let Some(Value::Array(rows)) = Part::read(&rec).unwrap().rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                at.insert(body, pose.position);
            }
        }
    }
    run.stop();
    (answers.into_iter())
        .map(|(who, a)| (who, a, at[&who]))
        .collect()
}

#[test]
fn whoever_comes_to_a_board_with_one_standing_point_uses_it_beside_those_who_stay() {
    let b = board_at();
    let all = in_turn();
    let from = |p: Vec3| Vec3::new((p.x - b.x) / 1000, 0, (p.z - b.z) / 1000);
    for (who, answer, at) in &all {
        let p = from(*at);
        println!("{who:?} {answer:?} at ({}, {}) mm of the board", p.x, p.z);
    }
    let used: Vec<Vec3> = (all.iter())
        .filter(|(_, a, _)| a.is_ok())
        .map(|(_, _, at)| from(*at))
        .collect();
    assert!(
        all[..5].iter().all(|(_, a, _)| a.is_ok()),
        "the first five use it, the one from behind it among them"
    );
    assert!(
        used.iter().all(|p| p.z > 65),
        "each before the board: {used:?}"
    );
    for (k, p) in used.iter().enumerate() {
        for q in &used[..k] {
            let gap = ((p.x - q.x).pow(2) + (p.z - q.z).pow(2)).isqrt();
            assert!(
                gap >= 500,
                "two who use it stand {gap} mm apart: {p:?} {q:?}"
            );
        }
    }
    for (who, answer, _) in &all {
        if let Err(name) = answer {
            assert_eq!(name, "place.none-free", "{who:?}");
        }
    }
}
