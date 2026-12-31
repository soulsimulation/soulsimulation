//! #11813: Eden's big wheel is ridden in minutes. It stood three minutes at each of its sixteen steps, so whoever got in
//! was up for three quarters of an hour; and with short stops the gondola at the platform as one asks is gone by the time
//! one is there. So a Soul is given the gondola that is there when it is, and waits at the platform for one that is not.
//! #12107: and a ride between two stops is boarded at each.
//! `cargo test -p worldd --test acts cabin_comes -- --nocapture`.
use super::listed::{arrive, ended, run_to};
use super::*;

pub(super) const WHEEL: &str = "eden:big_wheel";
const S: i64 = 20;

pub(super) fn ride() -> Id {
    id(430)
}
pub(super) fn ride_at() -> Vec3 {
    south(30_000_000)
}
fn shipped() -> Json {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../content/kinds/rides/big_wheel.json"
    );
    parse(&std::fs::read_to_string(file).unwrap()).unwrap()
}

fn mm(v: Option<&Json>) -> Vec3 {
    let a = v.and_then(Json::arr).expect("a point");
    let n = |k: usize| match a[k] {
        Json::Int(n) => i64::try_from(n).unwrap() * 1000,
        _ => panic!("mm"),
    };
    Vec3::new(n(0), n(1), n(2))
}

/// The places of a thing of `entry`, every slot of it a body's, as a served world registers them.
pub(super) fn places(entry: &Json, ground: Id) -> BTreeMap<u64, sim::slots::PlaceAt> {
    let at = ride_at();
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    let entries = [(WHEEL.to_owned(), entry.clone())];
    let laid = import_eden::body_slots_of(ride(), WHEEL, &Default::default(), &entries);
    (1..)
        .zip(slots)
        .map(|(n, (_, slot))| {
            let p = mm(slot.get("at_mm"));
            let stand = slot.get("stand").and_then(Json::str).unwrap();
            let stand = mm(entry
                .get("points")
                .unwrap()
                .get(stand)
                .unwrap()
                .get("at_mm"));
            let place = sim::slots::PlaceAt {
                thing: ride(),
                place: replica::moves::Place {
                    slot: n,
                    height: p.y,
                    stand: [stand.x - p.x, stand.z - p.z],
                },
                point: p.plus(at).unwrap(),
                facing: Quat::IDENTITY,
                floor: ground,
                more: laid[n as usize - 1].more.clone(),
                turns: laid[n as usize - 1].turns.clone(),
                yaw: 0,
            };
            (n, place)
        })
        .collect()
}

/// The places of the ride `entry`, and their runs.
pub(super) fn seats(
    entry: &Json,
    ground: Id,
) -> Vec<(sim::slots::PlaceAt, sim::courses::rides::SeatRun)> {
    let (at, places) = (ride_at(), places(entry, ground));
    let floor = |p: Vec3| p.plus(at).ok();
    sim::courses::rides::seat_runs(entry, &places, &floor, &|_, _| Some(0), 0)
        .into_iter()
        .map(|r| (places[&r.slot].clone(), r))
        .collect()
}

fn rider(k: usize) -> Id {
    id(300 + k as u64)
}

/// Souls `from` the wheel's middle (mm).
fn riders(from: &[[i64; 2]]) -> Vec<(Id, Vec3)> {
    let at = ride_at();
    let near = |p: &[i64; 2]| Vec3::new(at.x + p[0] * 1000, 0, at.z + p[1] * 1000);
    (0..).zip(from).map(|(k, p)| (rider(k), near(p))).collect()
}

/// The wheel and those Souls, as built.
fn built(from: &[[i64; 2]]) -> Replica {
    let (g, at) = (ground(), ride_at());
    let mut built = vec![
        create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
        borrowing(create(ride(), "test:borrower", g, at), WHEEL, &[]),
    ];
    let who = riders(from);
    built.extend(who.iter().map(|(b, p)| create(*b, WALKER, g, *p)));
    world_of(zone_place(), built)
}

/// They, served.
fn world(from: &[[i64; 2]]) -> Run {
    world_with(shipped(), from)
}

/// The same with `entry` for the wheel's.
fn world_with(entry: Json, from: &[[i64; 2]]) -> Run {
    let (at, who) = (ride_at(), riders(from));
    let kinds = Json::Obj(vec![(WHEEL.into(), entry.clone())]);
    let make = move || {
        let (town, ground) = super::blocked_by_whom::town_walled(at, &[]);
        let mut b = super::blocked_by_whom::standing((town, ground), &who, &[])?;
        for (p, r) in seats(&entry, ground) {
            b.add_place(p)?;
            b.slots.trip_ends(ride(), r.ends.clone());
            b.slots.run(ride(), r.slot, &r.course, r.stops)?;
        }
        Ok(b)
    };
    lockstep_kinds(built(from), make, Mem::with(Vec::new()), kinds)
}

fn asks(run: &Run, k: usize, form: &str, seat: Option<&str>, tick: i64) -> super::listed::Frames {
    let named = seat.map(|s| {
        let pair = [&b"seat"[..], s.as_bytes()].map(|b| Value::Bytes(b.to_vec()));
        (1, Value::Array(vec![Value::Array(pair.to_vec())]))
    });
    let bytes = intent_bytes(rider(k), 1, form, Some(ride()), named.into_iter().collect());
    arrive(run, tick, bytes)
}

/// Runs on until `rx` is answered or tick `until`: the tick (to a second), the answer, its words.
fn answered(
    run: &Run,
    rx: &super::listed::Frames,
    from: i64,
    until: i64,
) -> Option<(i64, Result<(), String>, String)> {
    let mut got = Vec::new();
    for t in (from / S + 1)..=(until / S) {
        run_to(run, t * S);
        got.extend(rx.try_iter());
        if got
            .last()
            .is_some_and(|f| answers::progress_of(f).is_none())
        {
            let (again, all) = std::sync::mpsc::channel();
            got.into_iter().for_each(|f| again.send(f).unwrap());
            drop(again);
            let (_, how, words) = ended(&all);
            return Some((t, how, words));
        }
    }
    None
}

fn sits(run: &Run, from: &[[i64; 2]], k: usize) -> Option<u64> {
    let (on, slot) = parent(&run.replay_on(built(from)), rider(k));
    (on == Some(ride())).then_some(slot).flatten()
}

/// The words of each wait a Soul was told of in its receipt so far (`souls:place-way-waits`, field 8).
fn told(run: &Run) -> Vec<String> {
    let log = run.store.0.lock().unwrap().bytes.clone();
    let mut all = Vec::new();
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        for e in &Part::read(&rec).unwrap().effects {
            for v in e.events.iter().flatten() {
                if v.name.as_str() == answers::WAY_WAITS
                    && let Some(Value::Bytes(b)) = v.fields.get(&8)
                {
                    all.push(String::from_utf8(b.clone()).unwrap());
                }
            }
        }
    }
    all
}

/// Whenever one asks, from beside the platform and from 30 m off, one is in a gondola half a minute after one could be at
/// the platform: with the wheel standing, and with it on its way between two stops, when it was refused.
#[test]
fn i11813_whoever_asks_gets_into_the_gondola_that_is_there_when_they_are() {
    for from in [[-2_600, 3_000], [-4_000, 32_000]] {
        // (over one step, 14.7 s, of the wheel)
        for asked in (1..16).step_by(3).map(|s| s * S) {
            let only = [from];
            let run = world(&only);
            run_to(&run, asked - 1);
            let rx = asks(&run, 0, "eden:ride", None, asked);
            let got = answered(&run, &rx, asked, asked + 120 * S);
            println!(
                "#11813 from {from:?}, asked at {} s: {got:?}, in {:?}",
                asked / S,
                sits(&run, &only, 0)
            );
            let (at, how, words) = got.expect("answered");
            assert_eq!(how, Ok(()), "{words}");
            assert!(sits(&run, &only, 0).is_some());
            let walk = (from[1] - 2_400) / 1_000;
            assert!(
                at - asked / S <= walk + 35,
                "{} s, of a walk of {walk} m",
                at - asked / S
            );
            run.stop();
        }
    }
}

/// Others get on while one rides, and two asked at once are given places one after the other.
#[test]
fn i11813_others_get_on_while_one_rides() {
    let from = [[-2_600, 3_000], [-4_000, 12_000], [-3_000, 12_000]];
    let run = world(&from);
    let first = asks(&run, 0, "eden:ride", None, 1);
    let (_, how, words) = answered(&run, &first, 1, 60 * S).expect("answered");
    assert_eq!(how, Ok(()), "{words}");
    let more = [1, 2].map(|k| asks(&run, k, "eden:ride", None, 60 * S + 1));
    for (k, rx) in (1..).zip(&more) {
        let got = answered(&run, rx, 60 * S, 200 * S);
        println!("#11813 rider {k}: {got:?}, in {:?}", sits(&run, &from, k));
        assert_eq!(got.expect("answered").1, Ok(()));
    }
    assert!((0..3).all(|k| sits(&run, &from, k).is_some()));
    run.stop();
}

/// A gondola asked for by name is never another: its Soul waits for it at the platform, is told in how many seconds it
/// comes, and is in that one.
#[test]
fn i11813_a_gondola_asked_for_by_name_is_waited_for() {
    let from = [[-2_600, 3_000]];
    let run = world(&from);
    // Gondola 9 is at the top as the world begins.
    let rx = asks(&run, 0, "eden:ride", Some("gondola_9"), 1);
    run_to(&run, 10 * S);
    let told = told(&run);
    println!("#11813 told: {told:?}");
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert!(told[0].contains("is at the platform in"), "{told:?}");
    assert_eq!(sits(&run, &from, 0), None, "it stands at the platform");
    let got = answered(&run, &rx, 10 * S, 240 * S);
    println!("#11813 by name: {got:?}, in {:?}", sits(&run, &from, 0));
    let (at, how, words) = got.expect("answered");
    assert_eq!(how, Ok(()), "{words}");
    assert_eq!(sits(&run, &from, 0), Some(9));
    assert!((60..180).contains(&at), "half a round: {at} s");
    run.stop();
}

/// #12096: a gondola says it takes two, and lets two in: asked in the same moment they get into the same one, side by
/// side, a third who names it is told it is taken and gets into the next, and both get off at the platform.
#[test]
fn i12096_two_ride_in_one_gondola_and_a_third_does_not() {
    let from = [[-2_600, 3_000], [-2_600, 3_800], [-3_400, 3_000]];
    let run = world(&from);
    let two = [0, 1].map(|k| asks(&run, k, "eden:ride", None, 1));
    for (k, rx) in two.iter().enumerate() {
        let got = answered(&run, rx, 1, 60 * S);
        println!("#12096 rider {k}: {got:?}, in {:?}", sits(&run, &from, k));
        assert_eq!(got.expect("answered").1, Ok(()));
    }
    let slot = sits(&run, &from, 0).expect("in a gondola");
    assert_eq!(sits(&run, &from, 1), Some(slot), "beside the first");
    let r = run.replay_on(built(&from));
    let mut across = [0, 1].map(|k| {
        let t = r.tree();
        t.node(t.handle(rider(k)).unwrap())
            .unwrap()
            .place()
            .unwrap()
            .position
            .x
    });
    across.sort();
    println!("#12096 across the gondola: {across:?} um");
    assert_eq!(across, [-560_000, 0]);
    // A third names the gondola the two are in.
    let name = format!("gondola_{slot}");
    let third = asks(&run, 2, "eden:ride", Some(&name), 60 * S + 1);
    let (_, how, words) = answered(&run, &third, 60 * S, 70 * S).expect("answered at once");
    println!("#12096 the third: {how:?}: {words}");
    assert_eq!(how, Err("place-taken".into()));
    let bytes = intent_bytes(rider(2), 2, "eden:ride", Some(ride()), BTreeMap::new());
    let other = arrive(&run, 70 * S + 1, bytes);
    let (_, how, words) = answered(&run, &other, 70 * S, 200 * S).expect("answered");
    assert_eq!(how, Ok(()), "{words}");
    assert!(sits(&run, &from, 2).is_some_and(|s| s != slot));
    // Both ask to get off, again and again: aloft they are told no, at the platform both do, in one stop.
    let mut off: [Option<i64>; 2] = [None, None];
    for (n, t) in (2u64..).zip((200..330).step_by(4)) {
        let open: Vec<usize> = (0..2).filter(|k| off[*k].is_none()).collect();
        let asked: Vec<_> = (open.iter())
            .map(|k| {
                let bytes = intent_bytes(rider(*k), n, "eden:rise", None, BTreeMap::new());
                arrive(&run, t * S + 1 + *k as i64, bytes)
            })
            .collect();
        for (k, rx) in open.into_iter().zip(&asked) {
            match answered(&run, rx, t * S, (t + 4) * S).expect("answered") {
                (at, Ok(()), _) => off[k] = Some(at),
                (_, Err(why), _) => assert_eq!(why, "boarding-frame-away"),
            }
        }
    }
    println!("#12096 off at {off:?} s");
    let [Some(a), Some(b)] = off else {
        panic!("both off: {off:?}")
    };
    assert!((a - b).abs() < 10, "in one stop of ten seconds");
    assert!((0..2).all(|k| sits(&run, &from, k).is_none()));
    run.stop();
}

/// A ride there and back between two stops 30 m apart: two cabins for six, which stand 20 s at each and go 6 s between.
pub(super) fn ropeway() -> Json {
    ropeway_of(true)
}

/// [`ropeway`], one sits in its cabins or stands in them.
fn ropeway_of(sat: bool) -> Json {
    let (posture, sit) = match sat {
        true => (
            r#""posture": "sit","#,
            r#", { "step": "sit", "slot": { "arg": "seat" } }"#,
        ),
        false => ("", ""),
    };
    let seat = format!(
        r#"{{ "admits": "body", {posture} "most": 6, "fits_mm": [1900, 2000, 2300], "stand": "low","#
    );
    parse(&format!(
        r#"{{ "format": "souls-entry/1", "kind": "{WHEEL}", "owner": "thing",
      "points": {{ "low": {{ "role": "stand", "at_mm": [0, 0, 1800], "yaw_mdeg": 0 }},
        "high": {{ "role": "stand", "at_mm": [0, 0, -28200], "yaw_mdeg": 0 }} }},
      "slots": {{ "red": {seat} "at_mm": [-1800, 450, 500] }}, "blue": {seat} "at_mm": [1800, 450, 500] }} }},
      "geometry": {{ "bounds_mm": [6000, 3000, 60000] }},
      "forms": {{ "ride": {{ "who": "anyone", "starts": "act",
        "takes": {{ "seat": {{ "type": "slot",
          "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
        "needs": [{{ "need": "slot_free", "slot": {{ "arg": "seat" }} }}],
        "steps": [{{ "step": "walk_to", "point": {{ "arg": "seat" }} }}{sit}],
        "effects": [{{ "change": "reparent", "what": "actor", "into": {{ "arg": "seat" }}, "event": "boarded" }}] }} }},
      "ride": {{ "seats": ["red", "blue"], "stops": ["low", "high"], "returns": true, "start": "ride",
        "speed_mm_s": 5000, "stands_ms": 20000, "ground": "level" }} }}"#
    ))
    .unwrap()
}

/// #12107: whoever rides somewhere can ride back. Two get into one cabin, one after the other, and off at the far stop.
/// While the cabins stand at the one stop, whoever is by the other is told in how many seconds they are back there, for
/// each of the two, and is walked nowhere; then they get on where they are, and the two come down again.
#[test]
fn i12107_whoever_rides_somewhere_can_ride_back() {
    there_and_back(ropeway());
}

/// The same in cabins one stands in, each at their own place.
#[test]
fn i12107_whoever_rides_somewhere_standing_can_ride_back() {
    there_and_back(ropeway_of(false));
}

fn there_and_back(entry: Json) {
    let from = [[-1_000, 4_000], [-2_000, 5_000], [3_000, 5_000]];
    let run = world_with(entry, &from);
    let mut number = [1u64; 3];
    // Asks at `ms`; the answer and its words, given by `by`.
    let mut act = |k: usize, form: &str, ms: i64, by: i64| {
        number[k] += 1;
        let on = (form != "eden:rise").then(ride);
        let bytes = intent_bytes(rider(k), number[k], form, on, BTreeMap::new());
        let rx = arrive(&run, ms / 50, bytes);
        let (at, how, words) = answered(&run, &rx, ms / 50, by / 50).expect("answered");
        println!("#12107 rider {k} {form} at {ms} ms, by {at} s: {how:?} {words}");
        (how, words)
    };
    let z = |k: usize| {
        let r = run.replay_on(built(&from));
        let t = r.tree();
        let p = t.node(t.handle(rider(k)).unwrap()).unwrap().place();
        p.unwrap().position.z - ride_at().z
    };
    let away = |(how, words): (Result<(), String>, String), s: i64| {
        assert_eq!(how, Err("boarding-frame-away".into()), "{words}");
        let wait = format!("in {s} s; next: wait {s} s, then ask again");
        assert!(words.ends_with(&wait), "{s} s: {words}");
    };
    // At the low stop from 0 s to 20 s: one gets on, then another, into the same cabin.
    assert_eq!(act(0, "eden:ride", 1_000, 9_000).0, Ok(()));
    assert_eq!(act(1, "eden:ride", 9_050, 18_000).0, Ok(()));
    let cabin = sits(&run, &from, 0);
    assert!(cabin.is_some());
    assert_eq!(sits(&run, &from, 1), cabin, "beside the first");
    // At the far stop from 26 s to 46 s. A third by the low one is told when they are back there (52 s), and stays.
    let was = z(2);
    away(act(2, "eden:ride", 27_000, 28_000), 25);
    for (k, ms) in [(0, 29_000), (1, 33_000)] {
        assert_eq!(act(k, "eden:rise", ms, ms + 3_900).0, Ok(()));
        assert!(z(k) < -25_000_000, "off at the far stop: {}", z(k));
    }
    // At the low stop again from 52 s to 72 s: the two by the far one are told so (78 s), and the third gets on.
    // (each has stepped clear of the stand point by then, for the next)
    run_to(&run, 53_000 / 50);
    let there = [z(0), z(1)];
    away(act(0, "eden:ride", 54_000, 55_000), 24);
    assert_eq!(z(2), was, "walked nowhere");
    assert_eq!(act(2, "eden:ride", 55_050, 68_000).0, Ok(()));
    assert_eq!([z(0), z(1)], there, "walked nowhere");
    // At the far stop from 78 s to 98 s: they get on there, and come down (104 s to 124 s).
    assert_eq!(act(0, "eden:ride", 79_000, 87_000).0, Ok(()));
    assert_eq!(act(1, "eden:ride", 87_050, 97_000).0, Ok(()));
    assert!([0, 1].iter().all(|k| sits(&run, &from, *k).is_some()));
    for (k, ms) in [(0, 105_000), (1, 109_000)] {
        assert_eq!(act(k, "eden:rise", ms, ms + 3_900).0, Ok(()));
        assert!(z(k) > 0, "off at the low stop: {}", z(k));
    }
    run.stop();
}
