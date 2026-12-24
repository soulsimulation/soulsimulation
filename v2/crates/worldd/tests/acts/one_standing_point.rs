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

/// Those of `who` on the test world's open ground with the board there, those of `staying` by their own orders to stay.
fn about_board(who: &[(Id, Vec3)], staying: &[Id]) -> Result<Bodies, replica::effects::Refusal> {
    let town = super::blocked_by_whom::town_walled(board_at(), &[[0, 0, 800, 50]]);
    super::blocked_by_whom::standing(town, who, staying)
}

/// What is asked: from which tick, by whom, the act and at what, and what it is given.
type Asked = (i64, Id, &'static str, Id, BTreeMap<u64, Value>);

/// `who` about the board, the body `own` for its own Soul alone, `asks` played in turn until tick `until`: the last word
/// on each, and where everyone stands.
fn played(
    make: fn() -> Result<Bodies, replica::effects::Refusal>,
    who: &[(Id, Vec3)],
    own: Option<Id>,
    asks: Vec<Asked>,
    until: i64,
) -> (Vec<Vec<u8>>, BTreeMap<Id, Vec3>) {
    let g = ground();
    let mut built = vec![
        create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
        create(vessel(), VESSEL, g, board_at()),
    ];
    built.extend(who.iter().map(|(b, at)| {
        let mut made = create(*b, WALKER, g, *at);
        if let Change::Create { audience, .. } = &mut made.1
            && own == Some(*b)
        {
            *audience = Audience::Of(*b);
        }
        made
    }));
    let kinds = Json::Obj(vec![(VESSEL.into(), board_entry())]);
    let store = Mem::with(Vec::new());
    let run = lockstep_kinds(world_of(zone_place(), built), make, store, kinds);
    let events = &run.world.events;
    let mut replies = Vec::new();
    let mut asked: BTreeMap<Id, u64> = BTreeMap::new();
    for (tick, by, verb, target, given) in asks {
        let (reply, rx) = std::sync::mpsc::channel();
        let sequence = asked.entry(by).or_default();
        *sequence += 1;
        let bytes = intent_bytes(by, *sequence, verb, Some(target), given);
        let ask = answers::Event::ArrivalAt { tick, bytes, reply };
        events.send(ask).unwrap();
        replies.push(rx);
    }
    let (done, ran) = std::sync::mpsc::channel();
    let end = answers::Event::RunTo { tick: until, done };
    events.send(end).unwrap();
    ran.recv().unwrap();
    let last = (replies.iter())
        .map(|rx| {
            let said = rx.try_iter().filter(|f| answers::progress_of(f).is_none());
            said.last().expect("answered in time")
        })
        .collect();
    let log = run.store.0.lock().unwrap().bytes.clone();
    let mut at: BTreeMap<Id, Vec3> = who.iter().copied().collect();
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
    (last, at)
}

/// From the board, mm.
fn of_board(p: Vec3) -> [i64; 2] {
    let b = board_at();
    [(p.x - b.x) / 1000, (p.z - b.z) / 1000]
}

/// `who` posts from tick `tick`.
fn posts(tick: i64, who: Id) -> Asked {
    (tick, who, "test:post", vessel(), BTreeMap::new())
}

/// Everyone who comes uses the board, one after the other, and stays where it ended: the first `first` do, and any later
/// one that does not is refused by one of `names`. Then each posts once more, and whoever did before does again: where
/// those stood after the first time and after the second.
fn in_turn(
    make: fn() -> Result<Bodies, replica::effects::Refusal>,
    first: usize,
    names: &[&str],
) -> Vec<[[i64; 2]; 2]> {
    let who = comers();
    let many = who.len() as i64;
    let once = (who.iter().zip(0..)).map(|((b, _), k)| posts(1 + 400 * k, *b));
    let more = (who.iter().zip(0..)).map(|((b, _), k)| posts(1 + 400 * many + 200 * k, *b));
    let (last, at) = played(make, &who, None, once.clone().collect(), 400 * many);
    let all: Vec<_> = (who.iter().zip(&last))
        .map(|((b, _), f)| (*b, answer_in(f).1, of_board(at[b])))
        .collect();
    for (b, answer, p) in &all {
        println!("{b:?} {answer:?} at {p:?} mm of the board");
    }
    let used: Vec<[i64; 2]> = (all.iter())
        .filter(|(_, a, _)| a.is_ok())
        .map(|(_, _, p)| *p)
        .collect();
    assert!(
        all[..first].iter().all(|(_, a, _)| a.is_ok()),
        "the first {first} use it, the one from behind it among them"
    );
    assert!(
        used.iter().all(|p| p[1] > 65),
        "each before the board: {used:?}"
    );
    for (k, p) in used.iter().enumerate() {
        for q in &used[..k] {
            let gap = ((p[0] - q[0]).pow(2) + (p[1] - q[1]).pow(2)).isqrt();
            assert!(gap >= 500, "two stand {gap} mm apart: {p:?} {q:?}");
        }
    }
    for (b, answer, _) in &all {
        if let Err(name) = answer {
            assert!(names.contains(&name.as_str()), "{b:?}: {name}");
        }
    }
    let (last, later) = played(make, &who, None, once.chain(more).collect(), 600 * many);
    let used = (all.iter().zip(&last[who.len()..])).filter(|((_, a, _), _)| a.is_ok());
    used.map(|((b, _, p), f)| {
        let (now, q) = (answer_in(f).1, of_board(later[b]));
        println!("once more {now:?}: from {p:?} to {q:?} mm of the board");
        assert!(now.is_ok(), "{b:?} at {p:?} posted, then {now:?}");
        [*p, q]
    })
    .collect()
}

#[test]
fn whoever_comes_to_a_board_with_one_standing_point_uses_it_beside_those_who_stay() {
    in_turn(|| about_board(&comers(), &[]), 5, &["place.none-free"]);
}

/// As above, and nobody who stands there makes way for anyone: a walk to a free place may then be stopped by one of them,
/// as any walk is. Nobody is refused as out of reach, and whoever posts again does it from where they stand.
#[test]
fn whoever_comes_uses_it_beside_those_who_stay_by_their_own_orders() {
    let stood = in_turn(
        || {
            about_board(
                &comers(),
                &comers().iter().map(|(b, _)| *b).collect::<Vec<_>>(),
            )
        },
        4,
        &["place.none-free", "walk.blocked"],
    );
    for [p, q] in stood {
        let moved = (p[0] - q[0]).abs().max((p[1] - q[1]).abs());
        assert!(moved <= 2, "from {p:?} to {q:?}");
    }
}

/// The front of the board full of those who stay, one of them on its point; and one who comes. No place before the board
/// that the move reaches from is further than 0.34 m from one of them, and a walk passes a body 0.365 m off.
fn front_full() -> Vec<(Id, Vec3)> {
    let b = board_at();
    let mut places: Vec<(i64, i64)> = (-3..=3).map(|k| (k * 500, 800)).collect();
    places.extend([-750, -250, 250, 750].map(|x| (x, 460)));
    places.extend([(1_230, 460), (1_600, 370), (1_260, 80), (1_610, -20)]);
    places.extend([(-1_230, 460), (-1_600, 370), (-1_260, 80), (-1_610, -20)]);
    places.push((0, 5_000));
    (places.into_iter().enumerate())
        .map(|(k, (x, z))| {
            let at = Vec3::new(b.x + x * 1000, 0, b.z + z * 1000);
            (id(330 + k as u64), at)
        })
        .collect()
}

/// With no place left the act is refused at once, by name and with who stands on the point, and nobody walks. One the
/// asker is not told of is "somebody", as in every answer.
#[test]
fn with_no_place_left_before_it_the_act_is_refused_and_says_who_stands_there() {
    let who = front_full();
    let on_point = who
        .iter()
        .find(|(_, p)| of_board(*p) == [0, 800])
        .unwrap()
        .0;
    let (comer, from) = *who.last().unwrap();
    let make = || {
        let who = front_full();
        let stay: Vec<Id> = who.iter().map(|(b, _)| *b).collect();
        about_board(&who, &stay)
    };
    let shown = replica::world_model::show(on_point);
    for (own, says) in [(None, shown.as_str()), (Some(on_point), "somebody")] {
        let (last, at) = played(make, &who, own, vec![posts(1, comer)], 400);
        let words = String::from_utf8_lossy(&last[0]).into_owned();
        println!("{:?} {words:?}", answer_in(&last[0]).1);
        assert_eq!(answer_in(&last[0]).1, Err("place.none-free".to_owned()));
        let says = format!("{says} stands where this is done from");
        assert!(words.contains(&says), "{words}");
        assert_eq!(own.is_none(), words.contains(&shown), "{words}");
        assert_eq!(of_board(at[&comer]), of_board(from), "nobody walks");
    }
}

/// One who posts from 12 m off, and one who walks onto the board's point meanwhile and stays there.
fn meanwhile() -> [(Id, Vec3); 2] {
    let b = board_at();
    let before = |z: i64| Vec3::new(b.x, 0, b.z + z);
    [(id(370), before(12_000_000)), (id(371), before(3_000_000))]
}

/// Somebody comes to rest on the point only once the walk to it is under way: it is planned once more, past them.
#[test]
fn a_point_taken_while_somebody_walks_to_it_is_passed_over_too() {
    let [poster, other] = meanwhile().map(|(b, _)| b);
    let make = || about_board(&meanwhile(), &[meanwhile()[1].0]);
    let b = board_at();
    let onto = point(Vec3::new(b.x, 0, b.z + 800_000));
    let asks = vec![(1, other, "eden:walk", ground(), onto), posts(2, poster)];
    let (last, at) = played(make, &meanwhile(), None, asks, 800);
    let said: Vec<_> = last.iter().map(|f| answer_in(f).1).collect();
    let [p, o] = [poster, other].map(|b| of_board(at[&b]));
    println!("{said:?}: poster at {p:?}, the other at {o:?} mm of the board");
    assert!(said.iter().all(Result::is_ok), "{said:?}");
    assert!(
        o[0].abs() <= 60 && (o[1] - 800).abs() <= 60,
        "on its point: {o:?}"
    );
    assert!(p[1] > 65, "before the board: {p:?}");
}

/// One on the point, one 2 m beside it, and one who posts from before the board.
fn beside_one_on_its_way() -> [(Id, Vec3); 3] {
    let b = board_at();
    let at = |x: i64, z: i64| Vec3::new(b.x + x, 0, b.z + z);
    [
        (id(380), at(0, 800_000)),
        (id(381), at(2_000_000, 800_000)),
        (id(382), at(0, 5_000_000)),
    ]
}

/// The world moves the second one to and fro for the whole time: whoever posts is told at once where to walk all the same.
#[test]
fn whoever_comes_while_the_world_moves_somebody_near_the_board_uses_it_too() {
    let make = || {
        let [on_point, moved, _] = beside_one_on_its_way();
        let mut b = about_board(&beside_one_on_its_way(), &[on_point.0, moved.0])?;
        let end = |k: i64| Vec3::new(moved.1.x, 0, moved.1.z + (k % 2) * 1_000_000);
        let track = sim::controller::Track {
            link: None,
            line: (1..=40).map(end).collect(),
            speed: 700_000,
            to: b.town.ground,
            arrive: None,
            hold: false,
        };
        b.runner.controller.carry(moved.0, track)?;
        Ok(b)
    };
    let who = beside_one_on_its_way();
    let (last, at) = played(make, &who, None, vec![posts(1, who[2].0)], 250);
    let [_, moved, poster] = who.map(|(b, _)| of_board(at[&b]));
    let said = answer_in(&last[0]).1;
    println!("{said:?}: poster at {poster:?}, the moved one at {moved:?} mm of the board");
    assert_ne!(moved, of_board(who[1].1), "the world moves it");
    assert!(said.is_ok() && poster[1] > 65, "{said:?} at {poster:?}");
}

/// Two who post at the same moment while a third stays on the point: an act that ends in a move holds its thing, so the
/// second is told to wait; asked again once the first is done, it posts beside the other two.
#[test]
fn of_two_who_come_at_once_the_second_uses_it_once_the_first_is_done() {
    fn who() -> [(Id, Vec3); 3] {
        let b = board_at();
        let at = |x: i64, z: i64| Vec3::new(b.x + x, 0, b.z + z);
        [
            (id(390), at(0, 800_000)),
            (id(391), at(-300_000, 5_000_000)),
            (id(392), at(300_000, 5_000_000)),
        ]
    }
    let make = || about_board(&who(), &[who()[0].0]);
    let [_, first, second] = who().map(|(b, _)| b);
    let asks = vec![posts(1, first), posts(1, second), posts(400, second)];
    let (last, at) = played(make, &who(), None, asks, 800);
    let said: Vec<_> = last.iter().map(|f| answer_in(f).1).collect();
    let [_, p, q] = who().map(|(b, _)| of_board(at[&b]));
    println!("{said:?}: at {p:?} and {q:?} mm of the board");
    assert_eq!(said[1], Err("thing-reserved".to_owned()));
    assert!(said[0].is_ok() && said[2].is_ok(), "{said:?}");
    assert!(p[1] > 65 && q[1] > 65, "both before the board");
    let gap = ((p[0] - q[0]).pow(2) + (p[1] - q[1]).pow(2)).isqrt();
    assert!(gap >= 500, "{gap} mm apart");
}
