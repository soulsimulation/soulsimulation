//! #10315: whoever is given a place in something done together gets to it, also in a crowd. Six Souls ask for the
//! places of a dance, or of a meal's table, at about the same moment: two rows of three, 0.6 m from place to place in
//! a row. Whoever comes from behind a row that already stands finds no way between two of them. Their walk was ended
//! there after a few seconds, and the step into their own, free place was refused `out-of-reach` from where they were
//! held. Now they walk on until they are in their place, leave, or their time is up.
use super::listed::{arrive, ended, run_to};
use super::*;

const REEL: &str = "test:reel";

/// Something done together: its places from its middle, mm, and whether they are seats (a meal) or taken standing (a
/// dance). A place is where the Soul walks to; a seat is 0.64 m from there toward the middle.
#[derive(Clone)]
struct Together {
    places: Vec<[i64; 2]>,
    seats: bool,
    /// Content's petanque piste as it is written, its places being `places`.
    piste: bool,
    /// Walls about it: each its middle and its half sizes, mm.
    walls: Vec<[i64; 4]>,
}

/// Two rows of three, 1.6 m apart: slots 1 to 3 in the west row, 4 to 6 in the east one.
fn dance() -> Together {
    let row = |x: i64| [-600, 0, 600].map(|z| [x, z]);
    Together {
        places: [row(-800), row(800)].concat(),
        seats: false,
        piste: false,
        walls: Vec::new(),
    }
}

/// Three seats on either side of a table, each reached from behind it.
fn meal() -> Together {
    let row = |x: i64| [-600, 0, 600].map(|z| [x, z]);
    Together {
        places: [row(-1_300), row(1_300)].concat(),
        seats: true,
        piste: false,
        walls: Vec::new(),
    }
}

/// Content's petanque: three a side, 0.6 m apart, the sides 1.6 m apart, 4.8 m off the piste's middle.
fn petanque() -> Together {
    let side = |x: i64| [-5_400, -4_800, -4_200].map(|z| [x, z]);
    Together {
        places: [side(-800), side(800)].concat(),
        seats: false,
        piste: true,
        walls: Vec::new(),
    }
}

/// `rows` rows of `each` places, 0.8 m from row to row.
fn block(rows: i64, each: i64) -> Together {
    let row =
        |r: i64| (0..each).map(move |k| [r * 800 - (rows - 1) * 400, k * 600 - (each - 1) * 300]);
    Together {
        places: (0..rows).flat_map(row).collect(),
        seats: false,
        piste: false,
        walls: Vec::new(),
    }
}

impl Together {
    fn entry(&self) -> Json {
        if self.piste {
            let written = include_str!("../../../../../content/kinds/play/petanque_piste.json");
            let kind = "\"kind\": \"eden:petanque_piste\"";
            assert!(written.contains(kind));
            return parse(&written.replace(kind, "\"kind\": \"test:reel\"")).unwrap();
        }
        let of = |f: &dyn Fn(usize, [i64; 2]) -> String| {
            let all: Vec<String> = (self.places.iter().enumerate())
                .map(|(k, p)| f(k + 1, *p))
                .collect();
            all.join(", ")
        };
        let (posture, sit) = match self.seats {
            true => (
                r#""posture": "sit", "#,
                r#", { "step": "sit", "slot": { "arg": "place" } }"#,
            ),
            false => ("", ""),
        };
        parse(&format!(
            r#"{{ "format": "souls-entry/1", "kind": "test:reel", "owner": "thing",
          "state": {{ "over": {{ "n": 28, "type": "bool", "default": false, "audience": {{ "rule": "everyone" }} }},
            "came": {{ "n": 29, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 1000,
              "audience": {{ "rule": "everyone" }} }} }},
          "links": {{ "one_of": {{ "n": 1, "from": "body", "most": {}, "audience": {{ "rule": "everyone" }} }} }},
          "points": {{ {} }}, "slots": {{ {} }},
          "geometry": {{ "bounds_mm": [2400, 100, 2400] }},
          "forms": {{ "join": {{ "who": "anyone", "starts": "act",
            "takes": {{ "place": {{ "type": "slot",
              "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
            "needs": [{{ "need": "slot_free", "slot": {{ "arg": "place" }} }},
              {{ "need": "state", "field": "over", "is": false }}],
            "steps": [{{ "step": "walk_to", "point": {{ "arg": "place" }} }}{sit}],
            "effects": [{{ "change": "link", "link": "one_of", "from": "actor", "event": "joined" }},
              {{ "change": "reparent", "what": "actor", "into": {{ "arg": "place" }}, "event": "took_a_place" }}] }},
            "join_and_count": {{ "who": "anyone", "starts": "act",
            "takes": {{ "place": {{ "type": "slot",
              "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
            "needs": [{{ "need": "slot_free", "slot": {{ "arg": "place" }} }},
              {{ "need": "state", "field": "came", "at_most": 999 }}],
            "steps": [{{ "step": "walk_to", "point": {{ "arg": "place" }} }}{sit}],
            "effects": [{{ "change": "set", "field": "came", "by": 1, "event": "counted" }},
              {{ "change": "reparent", "what": "actor", "into": {{ "arg": "place" }}, "event": "took_a_place" }}] }},
            "join_and_dance": {{ "who": "anyone", "starts": "act",
            "takes": {{ "place": {{ "type": "slot",
              "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
            "needs": [{{ "need": "slot_free", "slot": {{ "arg": "place" }} }}],
            "steps": [{{ "step": "walk_to", "point": {{ "arg": "place" }} }},
              {{ "step": "move", "move": "dance", "for_s": 60 }}],
            "effects": [{{ "change": "link", "link": "one_of", "from": "actor", "event": "joined" }},
              {{ "change": "reparent", "what": "actor", "into": {{ "arg": "place" }}, "event": "took_a_place" }}] }},
            "finish": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
              "effects": [{{ "change": "set", "field": "over", "to": true, "event": "finished" }},
                {{ "change": "unlink", "link": "one_of", "from": "all", "event": "all_went" }}] }},
            "fold": {{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
              "effects": [{{ "change": "remove", "what": "this", "event": "folded" }}] }} }} }}"#,
            self.places.len(),
            of(&|n, [x, z]| format!(
                r#""by_{n}": {{ "role": "stand", "at_mm": [{x}, 0, {z}] }}"#
            )),
            of(&|n, p| {
                let ([x, z], y) = (self.seat(p), if self.seats { 450 } else { 0 });
                format!(
                    r#""p{n}": {{ "admits": "body", {posture}"most": 1, "at_mm": [{x}, {y}, {z}], "stand": "by_{n}" }}"#
                )
            }),
        ))
        .unwrap()
    }

    /// The act that takes place `n`, and the place's name.
    fn join(&self, n: usize) -> (String, String) {
        match self.piste {
            true => {
                let side = if n <= 3 { "a" } else { "b" };
                let place = format!("side_{side}_{}", (n - 1) % 3 + 1);
                (format!("test:join_side_{side}"), place)
            }
            false => ("test:join".to_owned(), format!("p{n}")),
        }
    }

    /// Where the body is in the place that is walked to at `p`.
    fn seat(&self, [x, z]: [i64; 2]) -> [i64; 2] {
        match self.seats {
            true => [x - 640 * x.signum(), z],
            false => [x, z],
        }
    }
}

fn reel() -> Id {
    id(400)
}
fn reel_at() -> Vec3 {
    south(14_000_000)
}

/// A point `[x, z]` mm from the middle.
fn about([x, z]: [i64; 2]) -> Vec3 {
    let m = reel_at();
    Vec3::new(m.x + x * 1000, 0, m.z + z * 1000)
}

/// Who comes: from where (mm from the middle), the place asked for (from 1), and at which tick. None: stands there and
/// stays.
type Comer = ([i64; 2], Option<(usize, i64)>);

/// What one of them does later: walks off to a point (mm from the middle), stops what it was doing, asks for a place
/// (by the act that also counts who came, which holds the thing whole), or asks the thing's own act.
#[derive(Clone, Copy)]
enum Then {
    Walks([i64; 2]),
    Stops,
    Joins(usize),
    JoinsAndCounts(usize),
    Does(&'static str),
}

fn dancer(k: usize) -> Id {
    id(410 + k as u64)
}

/// The Souls of `comers` on open ground, and the places as a served world registers them.
fn standing(what: &Together, comers: &[Comer]) -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = match what.walls[..] {
        [] => town(),
        _ => super::blocked_by_whom::town_walled(reel_at(), &what.walls),
    };
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let mut placed = Vec::new();
    for (k, (from, _)) in comers.iter().enumerate() {
        placed.push(town.surfaces[&ground].place(
            dancer(k),
            frame,
            about(*from),
            Quat::IDENTITY,
        )?);
    }
    let mut b = Bodies::new(town, 50_000)?;
    for p in placed {
        b.add_body(humanoid(), p)?;
    }
    for (k, (_, asks)) in comers.iter().enumerate() {
        if asks.is_none() {
            b.runner.staying.insert(dancer(k));
        }
    }
    for (k, p) in what.places.iter().enumerate() {
        let (seat, height) = (what.seat(*p), if what.seats { 450_000 } else { 0 });
        let mut point = about(seat);
        point.y = height;
        b.add_place(sim::slots::PlaceAt {
            thing: reel(),
            place: replica::moves::Place {
                slot: k as u64 + 1,
                height,
                stand: [(p[0] - seat[0]) * 1000, (p[1] - seat[1]) * 1000],
            },
            point,
            facing: Quat::IDENTITY,
            floor: ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        })?;
    }
    Ok(b)
}

/// How one who asked fared: answered at which tick (to a second) and how, with a refusal's words; where they are at
/// the end, and the point if they are on their feet; the farthest they came in one row on the ground, µm.
struct Fared {
    answer: Option<(i64, Result<Vec<u64>, String>)>,
    words: String,
    place: (Option<Id>, Option<u64>),
    at: Option<Vec3>,
    step: i64,
}

/// `soul`'s stop of its act `of`.
fn stop_bytes(soul: Id, sequence: u64, of: u64) -> Vec<u8> {
    let i = Intent {
        actor: Actor::Soul(soul),
        verb: name("souls:cancel"),
        target: None,
        parameters: BTreeMap::new(),
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: answers::now() + 600_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: Some(of),
        body: None,
        reflex: false,
    };
    encode(&i.to_value()).unwrap()
}

/// `comers` at `what` until all are answered, or tick `until`; `then`: what one of them does later, sent at which tick.
fn played(
    what: &Together,
    comers: &[Comer],
    then: &[(usize, Then, i64)],
    until: i64,
) -> Vec<Fared> {
    played_on(what, comers, then, until).0
}

/// A final answer: at which tick (to a second), how, and a refusal's words.
type Said = (i64, Result<Vec<u64>, String>, String);

/// The thing on open ground, and those who come to it.
fn built(comers: &[Comer]) -> Replica {
    let g = ground();
    let mut built = vec![
        create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
        borrowing(create(reel(), "test:borrower", g, reel_at()), REEL, &[]),
    ];
    for (k, (from, _)) in comers.iter().enumerate() {
        built.push(create(dancer(k), WALKER, g, about(*from)));
    }
    built.extend(corner_posts(g));
    world_of(zone_place(), built)
}

/// [`built`] served in lockstep on the log `store` holds.
fn begun(what: &Together, comers: &[Comer], store: Mem) -> Run {
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    let (of, who) = (what.clone(), comers.to_vec());
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        standing(&of, &who)
    }));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(PAIR, ["test:first", "test:second"])],
    ));
    let rules = Rules {
        kinds: Json::Obj(vec![(REEL.into(), what.entry())]).into(),
        moves: Json::Obj(Vec::new()),
    };
    let world = answers::start(built(comers), rules, store.clone(), cfg).expect("the world starts");
    Run {
        world,
        store,
        path: std::path::PathBuf::new(),
    }
}

/// [`played`], with the answer to each act of `then`.
fn played_on(
    what: &Together,
    comers: &[Comer],
    then: &[(usize, Then, i64)],
    until: i64,
) -> (Vec<Fared>, Vec<Option<Said>>) {
    let g = ground();
    let store = Mem::with(Vec::new());
    let world = begun(what, comers, store.clone()).world;
    let send = |tick: i64, bytes: Vec<u8>| {
        let (reply, rx) = std::sync::mpsc::channel();
        world
            .events
            .send(answers::Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
        rx
    };
    let asked: Vec<_> = (comers.iter().enumerate())
        .map(|(k, (_, asks))| {
            let (place, tick) = (*asks)?;
            Some(send(tick, join_bytes(what, k, 1, place)))
        })
        .collect();
    let later: Vec<_> = (then.iter())
        .map(|(k, then, tick)| {
            let bytes = match then {
                Then::Walks(to) => {
                    intent_bytes(dancer(*k), 2, "test:walk", Some(g), point(about(*to)))
                }
                Then::Stops => stop_bytes(dancer(*k), 2, 1),
                Then::Joins(place) => join_bytes(what, *k, 2, *place),
                Then::JoinsAndCounts(place) => {
                    place_bytes(*k, 2, "test:join_and_count", what.join(*place).1)
                }
                Then::Does(verb) => {
                    intent_bytes(dancer(*k), 2, verb, Some(reel()), BTreeMap::new())
                }
            };
            send(*tick, bytes)
        })
        .collect();
    let mut heard: Vec<Option<(i64, Vec<u8>)>> = vec![None; comers.len()];
    let mut heard_later: Vec<Option<(i64, Vec<u8>)>> = vec![None; then.len()];
    let mut ended = None;
    for tick in (20..=until).step_by(20) {
        let (done, ran) = std::sync::mpsc::channel();
        world
            .events
            .send(answers::Event::RunTo { tick, done })
            .unwrap();
        ran.recv().unwrap();
        for (h, rx) in heard.iter_mut().zip(&asked) {
            let Some(rx) = rx else { continue };
            if let Some(f) = (rx.try_iter()).find(|f| answers::progress_of(f).is_none()) {
                assert!(h.is_none(), "one final answer");
                *h = Some((tick, f));
            }
        }
        for (h, rx) in heard_later.iter_mut().zip(&later) {
            if let Some(f) = (rx.try_iter()).find(|f| answers::progress_of(f).is_none()) {
                *h = Some((tick, f));
            }
        }
        let all = (heard.iter().zip(&asked)).all(|(h, a)| h.is_some() || a.is_none())
            && heard_later.iter().all(Option::is_some);
        if all && ended.is_none() {
            println!("  all answered by tick {tick}");
        }
        // Two seconds on, whoever was to step aside has.
        if all && tick >= *ended.get_or_insert(tick) + 40 {
            break;
        }
    }
    // Every body row of the log: the farthest each came from one row to the next while on the ground.
    let log = store.0.lock().unwrap().bytes.clone();
    let mut last: BTreeMap<Id, Vec3> = (comers.iter().enumerate())
        .map(|(k, (from, _))| (dancer(k), about(*from)))
        .collect();
    let mut step = BTreeMap::<Id, i64>::new();
    let mut r = built(comers);
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        let part = Part::read(&rec).unwrap();
        if !part.effects.is_empty() {
            r.apply(&part).expect("the log replays");
        }
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if matches!(pose.support, Support::Slot) {
                    last.remove(&body);
                    continue;
                }
                let q = pose.position;
                if let Some(was) = last.insert(body, q) {
                    let d =
                        (i128::from(q.x - was.x).pow(2) + i128::from(q.z - was.z).pow(2)).isqrt();
                    let most = step.entry(body).or_default();
                    *most = (*most).max(d as i64);
                }
            }
        }
    }
    world.stop();
    let words = |f: &[u8]| -> String {
        (String::from_utf8_lossy(f).chars())
            .filter(|c| !c.is_control())
            .collect()
    };
    let fared = (heard.into_iter().enumerate())
        .map(|(k, h)| Fared {
            words: h.as_ref().map_or(String::new(), |(_, f)| words(f)),
            answer: h.map(|(tick, f)| (tick, answer_in(&f).1)),
            place: parent(&r, dancer(k)),
            at: last.get(&dancer(k)).copied(),
            step: step.get(&dancer(k)).copied().unwrap_or(0),
        })
        .collect();
    let said = (heard_later.into_iter())
        .map(|h| h.map(|(tick, f)| (tick, answer_in(&f).1, words(&f))))
        .collect();
    (fared, said)
}

/// The ask of dancer `k` for place `place`.
fn join_bytes(what: &Together, k: usize, sequence: u64, place: usize) -> Vec<u8> {
    let (verb, slot) = what.join(place);
    place_bytes(k, sequence, &verb, slot)
}

/// Dancer `k`'s act `verb` with the place `slot` named.
fn place_bytes(k: usize, sequence: u64, verb: &str, slot: String) -> Vec<u8> {
    let named = p(&[(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"place".to_vec()),
            Value::Bytes(slot.into_bytes()),
        ])]),
    )]);
    intent_bytes(dancer(k), sequence, verb, Some(reel()), named)
}

/// How many of those who asked are not in the place they asked for; each is printed.
fn left_out(comers: &[Comer], fared: &[Fared]) -> usize {
    let mut out = 0;
    for (k, ((from, asks), f)) in comers.iter().zip(fared).enumerate() {
        let Some((place, tick)) = asks else { continue };
        let there = f.place == (Some(reel()), Some(*place as u64));
        println!(
            "  {k} from {from:?} at tick {tick} to p{place}: {:?} there {there}, most a row {} mm {}",
            f.answer.as_ref().map(|(t, a)| (t, a.as_ref().map(|_| ()))),
            f.step / 1000,
            if there { "" } else { &f.words }
        );
        out += usize::from(!there);
    }
    out
}

/// The farthest a body comes from one row to the next on foot, µm.
const STEP_MOST: i64 = 250_000;

/// Souls who stand shoulder to shoulder all round place 2 of a dance and stay, and one who asks for that place.
fn shut_in() -> Vec<Comer> {
    let ring = [
        [800, 0],
        [613, 514],
        [139, 788],
        [-400, 693],
        [-752, 274],
        [-752, -274],
        [-400, -693],
        [139, -788],
        [613, -514],
    ];
    let mut all: Vec<Comer> = vec![([-4_000, 0], Some((2, 1)))];
    all.extend(ring.map(|[x, z]| ([x - 800, z], None)));
    all
}

/// A room 3 m wide about the thing with one gap, 0.84 m wide, in its west wall, and its one place in that gap.
fn kept_door() -> Together {
    Together {
        places: vec![[-1_500, 0]],
        seats: false,
        piste: false,
        walls: vec![
            [-1_500, -960, 50, 540],
            [-1_500, 960, 50, 540],
            [0, -1_500, 1_550, 50],
            [0, 1_500, 1_550, 50],
            [1_500, 0, 50, 1_550],
        ],
    }
}

/// #10423: a walk of its own into a room whose one gap somebody keeps, in their place there, ends as it comes no nearer.
/// They step aside for nobody, so it is told who it is and to walk to another point first, as a first walk of an act is.
#[test]
fn i10423_a_walk_closed_off_by_one_in_its_place_names_it() {
    // (whoever asks for nothing stays by its own order, and the world watches no walk of theirs: this one asks after the end)
    let all: Vec<Comer> = vec![([-3_750, 0], Some((1, 1))), ([-5_000, 0], Some((1, 9_000)))];
    let (fared, said) = played_on(&kept_door(), &all, &[(1, Then::Walks([0, 0]), 300)], 1_600);
    let (tick, answer) = fared[0].answer.as_ref().expect("answered");
    assert!(answer.is_ok() && *tick < 300, "{tick}, {}", fared[0].words);
    let (tick, how, words) = said[0].as_ref().expect("answered");
    println!("#10423 a walk into the kept room: {how:?} at {tick}: {words}");
    assert_eq!(*how, Err("goal-unreachable".to_owned()), "{words}");
    let says = format!(
        "{} is in the way, in its place there; next: walk to another point first, then send this again",
        replica::world_model::show(dancer(0))
    );
    assert!(words.contains(&says), "{words}");
}

/// A place nobody can get to is no wait without an end: the join is refused by what keeps it out, with what to do next.
#[test]
fn i10315_a_place_shut_in_by_others_is_refused_within_its_time() {
    let fared = played(&dance(), &shut_in(), &[], 2_400);
    left_out(&shut_in(), &fared);
    let f = &fared[0];
    let (_, answer) = f.answer.as_ref().expect("answered in the end");
    let why = answer.as_ref().expect_err("refused");
    assert!(
        ["out-of-reach", "walk.blocked"].contains(&why.as_str()),
        "{why}"
    );
    assert!(f.words.contains("next: "), "{}", f.words);
    assert_ne!(f.place.0, Some(reel()));
    assert!(f.step <= STEP_MOST, "on its own feet: {}", f.step);
}

/// A Soul the crowd keeps from its place (the fourth of crowd 9, refused there once at tick 200) may stop, or walk off:
/// it is free at once.
#[test]
fn i10315_who_leaves_while_kept_from_its_place_leaves_at_once() {
    for then in [Then::Stops, Then::Walks([-9_000, 0])] {
        for tick in [202, 208, 214, 221] {
            let fared = played(&dance(), &drawn(9), &[(3, then, tick)], 2_400);
            left_out(&drawn(9), &fared);
            let (end, answer) = fared[3].answer.as_ref().expect("answered");
            assert!(answer.is_err(), "{answer:?}");
            assert!((tick..=tick + 40).contains(end), "{end}, asked at {tick}");
        }
    }
}

/// A Soul that stands well off everybody and stays, to do the thing's own acts.
const HOST: Comer = ([3_000, 6_000], None);

/// While the crowd keeps a Soul from its place it keeps that place and nothing else (red before): the thing's own act is
/// done, and the Soul is told soon why there is nothing to join now. Whoever asks for the very place it is kept hears
/// for how long, not how far its walk is.
#[test]
fn i10315_a_soul_kept_from_its_place_keeps_no_act_waiting() {
    let mut all = shut_in();
    all.extend([HOST, ([3_000, 7_500], None)]);
    let (host, other) = (all.len() - 2, all.len() - 1);
    let then = [
        (other, Then::Joins(2), 280),
        (host, Then::Does("test:finish"), 300),
    ];
    let (fared, said) = played_on(&dance(), &all, &then, 2_400);
    left_out(&all, &fared);
    println!("#10315 while one is kept: {said:?}");
    let (_, asked, words) = said[0].as_ref().expect("answered");
    assert_eq!(asked, &Err("place-taken".to_owned()), "{words}");
    assert!(
        words.contains("no new way to it is begun after "),
        "{words}"
    );
    assert!(words.contains("next: "), "{words}");
    let (_, finish, words) = said[1].as_ref().expect("answered");
    assert!(finish.is_ok(), "the thing's own act is done: {words}");
    let f = &fared[0];
    let (tick, answer) = f.answer.as_ref().expect("answered");
    assert!(answer.is_err(), "{answer:?}");
    assert!((300..=700).contains(tick), "told soon: {tick}");
    assert!(
        f.words.contains("while you were on your way"),
        "{}",
        f.words
    );
}

/// The thing is not taken away from under a Soul that is kept from its place there: whoever asks hears for how long,
/// and it goes once that Soul has its answer.
#[test]
fn i10315_a_thing_is_not_taken_away_while_a_place_of_it_is_kept() {
    let mut all = shut_in();
    all.extend([HOST, ([3_000, 7_500], None)]);
    let (host, other) = (all.len() - 2, all.len() - 1);
    let then = [
        (host, Then::Does("test:fold"), 300),
        (other, Then::Does("test:fold"), 1_500),
    ];
    let (fared, said) = played_on(&dance(), &all, &then, 2_400);
    println!(
        "#10315 folded: {said:?}, {:?} {}",
        fared[0].answer, fared[0].words
    );
    let (_, first, words) = said[0].as_ref().expect("answered");
    assert_eq!(first, &Err("thing-reserved".to_owned()), "{words}");
    assert!(
        words.contains("no new way to it is begun after "),
        "{words}"
    );
    // #10423: no other place helps who wants the thing away.
    assert!(words.contains("next: ask again then"), "{words}");
    let (tick, answer) = fared[0].answer.as_ref().expect("answered");
    assert!(answer.is_err() && *tick < 1_500, "{tick}: {answer:?}");
    let (_, again, words) = said[1].as_ref().expect("answered");
    assert!(again.is_ok(), "{words}");
}

/// An act that holds the thing whole for its walk would keep everybody from it while the crowd keeps it from its place:
/// it is refused at once, with what to do next, and the thing is free.
#[test]
fn i10423_who_holds_the_thing_whole_is_refused_at_once() {
    let mut all = shut_in();
    all[0].1 = None;
    all.push(HOST);
    let then = [
        (0, Then::JoinsAndCounts(2), 1),
        (all.len() - 1, Then::Does("test:fold"), 700),
    ];
    let (_, said) = played_on(&dance(), &all, &then, 2_400);
    println!("#10423 held whole: {said:?}");
    let (tick, answer, words) = said[0].as_ref().expect("answered");
    assert!(answer.is_err() && *tick < 600, "{tick}: {answer:?}");
    assert!(words.contains("next: "), "{words}");
    let (_, fold, words) = said[1].as_ref().expect("answered");
    assert!(fold.is_ok(), "{words}");
}

/// A world started again while the crowd keeps a Soul from its place keeps nothing for it: the thing can be taken away
/// at once, and the same join sent again is answered as the first would have been.
#[test]
fn i10423_a_restart_while_one_is_kept_leaves_nothing_kept() {
    let mut all = shut_in();
    all.push(HOST);
    let fold = |sequence| {
        let host = dancer(all.len() - 1);
        intent_bytes(host, sequence, "test:fold", Some(reel()), BTreeMap::new())
    };
    // (the same bytes: a join sent again is the same order)
    let asks = join_bytes(&dance(), 0, 1, 2);
    for again in [false, true] {
        let store = Mem::with(Vec::new());
        let run = begun(&dance(), &all, store.clone());
        let join = arrive(&run, 1, asks.clone());
        let refused = arrive(&run, 300, fold(1));
        run_to(&run, 340);
        let (_, how, words) = ended(&refused);
        assert_eq!(how, Err("thing-reserved".to_owned()), "{words}");
        assert!(words.contains("is kept for "), "{words}");
        let open = |f: Vec<u8>| answers::progress_of(&f).is_some();
        assert!(join.try_iter().all(open), "still on its way");
        run.world.stop();

        let run = begun(&dance(), &all, store);
        let mut tick = 345;
        if again {
            let join = arrive(&run, tick, asks.clone());
            tick += 2_400;
            run_to(&run, tick);
            let (_, how, words) = ended(&join);
            println!("#10423 sent again after a restart: {how:?} {words}");
            assert!(how.is_err() && words.contains("next: "), "{how:?} {words}");
        }
        let folded = arrive(&run, tick + 5, fold(2));
        run_to(&run, tick + 100);
        let (_, how, words) = ended(&folded);
        assert_eq!(how, Ok(()), "again {again}: {words}");
        run.world.stop();
    }
}

/// A dancer whose act's time ends while it dances is told so, in words that fit one who stands: it is in its place
/// still, and may leave it when it wants to.
#[test]
fn i10423_a_dancer_whose_time_ends_in_the_dance_is_still_in_its_place() {
    let all: Vec<Comer> = vec![([-4_000, 0], Some((2, 1)))];
    let store = Mem::with(Vec::new());
    let run = begun(&dance(), &all, store.clone());
    let asks = place_bytes(0, 1, "test:join_and_dance", dance().join(2).1);
    let mut asks = Intent::read(&asks).unwrap();
    // (world time, which lockstep counts from 0: 20 s in, its walk of 3 m done, its dance not)
    asks.expiry = 400 * 50_000;
    let join = arrive(&run, 1, encode(&asks.to_value()).unwrap());
    run_to(&run, 440);
    let (_, how, words) = ended(&join);
    println!("#10423 time over in the dance: {how:?} {words}");
    assert_eq!(how, Err(worldd::acts::STILL_SEATED.to_owned()), "{words}");
    let said = "you are still in your place; next: leave it when you want to go";
    assert!(words.contains(said), "{words}");
    run.world.stop();
    let mut r = built(&all);
    for rec in recover(&store.0.lock().unwrap().bytes).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        let part = Part::read(&rec).unwrap();
        if !part.effects.is_empty() {
            r.apply(&part).expect("the log replays");
        }
    }
    assert_eq!(parent(&r, dancer(0)), (Some(reel()), Some(2)));
}

/// Two who stand in each other's places, each asking for the other's: neither waits for ever, and none ends inside the
/// other.
#[test]
fn i10315_two_in_each_others_places_are_both_answered() {
    let all: Vec<Comer> = vec![([-800, 0], Some((5, 1))), ([800, 0], Some((2, 1)))];
    let fared = played(&dance(), &all, &[], 3_000);
    let left = left_out(&all, &fared);
    println!("#10315 swap: {left} left out");
    for f in &fared {
        let (_, answer) = f.answer.as_ref().expect("answered in the end");
        assert!(answer.is_ok() || f.words.contains("next: "), "{}", f.words);
    }
}

fn drawn(seed: u64) -> Vec<Comer> {
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut next = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    let mut places = vec![1, 2, 3, 4, 5, 6];
    let mut all: Vec<Comer> = Vec::new();
    for k in 0..6_i64 {
        let place = places.remove(next(places.len() as u64) as usize);
        // From the west, as people come from a path: 3 to 9 m off, 1 m apart at least.
        let from = [
            -3_000 - next(5_000) as i64,
            -3_000 + k * 1_100 + next(200) as i64,
        ];
        all.push((from, Some((place, 1 + next(40) as i64))));
    }
    all
}

/// Six who come at about the same moment from one side all get to their places. In each of these one or two were left
/// out: behind the row that stood already, 2 m from a free place of their own.
#[test]
fn i10315_all_who_come_together_get_to_their_places() {
    for (name, what, seeds) in [
        ("dance", dance(), &[4, 9, 34][..]),
        ("meal", meal(), &[17]),
        ("petanque", petanque(), &[4, 9, 34]),
    ] {
        for &seed in seeds {
            let mut all = drawn(seed);
            if what.piste {
                all.iter_mut().for_each(|(from, _)| from[1] -= 4_800);
            }
            let fared = played(&what, &all, &[], 2_400);
            assert_eq!(left_out(&all, &fared), 0, "{name}, crowd {seed}");
            let step = fared.iter().map(|f| f.step).max().unwrap();
            assert!(step <= STEP_MOST, "each on its own feet: {step}");
        }
    }
}

/// `n` at once from one side to a block of `n` places, `shut` in all round by others who stay or not.
fn at_once(n: usize, shut: bool) -> (Together, Vec<Comer>) {
    let each = if n > 50 { 10 } else { 5 };
    let rows = n as i64 / each;
    let mut all: Vec<Comer> = (0..n as i64)
        .map(|k| {
            let from = [
                -(rows * 400 + 3_000) - (k / (2 * each)) * 900,
                (k % (2 * each)) * 900 - each * 800,
            ];
            (from, Some((1 + (k as usize * 17) % n, 100)))
        })
        .collect();
    if shut {
        let (w, h) = (rows * 400 + 500, each * 300 + 600);
        let (along, up) = (2 * w / 562, 2 * h / 600);
        for k in 0..=along {
            let x = k * 2 * w / along - w;
            all.extend([([x, h], None), ([x, -h], None)]);
        }
        for k in 1..up {
            let z = k * 2 * h / up - h;
            all.extend([([w, z], None), ([-w, z], None)]);
        }
    }
    (block(rows, each), all)
}

/// The two nearest to each other of whom one asked and is on its feet, µm.
fn nearest_two(comers: &[Comer], fared: &[Fared]) -> i64 {
    let on_feet = |k: usize| fared[k].at;
    let asked = (0..comers.len()).filter(|k| comers[*k].1.is_some());
    let apart = |a: Vec3, b: Vec3| {
        (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
    };
    asked
        .flat_map(|a| {
            (0..comers.len())
                .filter(move |b| *b != a)
                .map(move |b| (a, b))
        })
        .filter_map(|(a, b)| Some(apart(on_feet(a)?, on_feet(b)?)))
        .min()
        .unwrap_or(i64::MAX)
}

/// Fifty at once, from one side: into an open block of places, and into one shut in all round by others who stay.
/// Everybody is answered, and whoever is left out hears what to do next (#10423: also one whose first walk stalled among
/// Souls in their places); whoever still tried when its minute was over, from the place itself.
#[test]
fn i10315_fifty_at_once_are_all_answered() {
    for shut in [false, true] {
        let (what, all) = at_once(50, shut);
        let fared = played(&what, &all, &[], 3_000);
        let left = left_out(&all, &fared);
        println!("FIFTY shut {shut}: left out {left} of 50");
        println!("NEAREST shut {shut}: {} um", nearest_two(&all, &fared));
        assert!(shut || left <= 6, "{left} left out");
        for (k, f) in fared.iter().take(50).enumerate() {
            let (tick, answer) = f.answer.as_ref().expect("answered in the end");
            if let Err(why) = answer {
                if *tick > 1_300 {
                    assert_ne!(why, "act.timed-out", "{k}");
                    assert_ne!(why, "walk.blocked", "{k}");
                }
                let said = ["next: ", "ask again"].iter().any(|s| f.words.contains(s));
                assert!(said, "{k}: {why} {}", f.words);
            }
            assert!(f.step <= STEP_MOST, "on its own feet: {}", f.step);
        }
    }
}

/// Two rows of three chairs at a long table, 2.8 m from row to row, as posts that a body goes round, and the middle
/// place of the near row.
fn long_table() -> Together {
    let mut walls = vec![[1_400, -1_200, 335, 25], [1_400, 1_200, 335, 25]];
    for col in [-1_100, 0, 1_100] {
        for (row, dir) in [(0, 1), (2_800, -1)] {
            for side in [-1, 1] {
                for depth in [-150, 150] {
                    walls.push([row + depth, col + side * 160, 22, 22]);
                }
                walls.push([row - dir * 190, col + side * 200, 20, 20]);
            }
        }
    }
    Together {
        places: vec![[549, 0]],
        seats: true,
        piste: false,
        walls,
    }
}

/// One who stands still between the row and the table, by its own order to stay, shuts the short way to a free place in
/// that row. Whoever asked for it goes round the row and comes from the other end, and nobody is asked to move. With the
/// other across the table the short way is open, and is taken.
#[test]
fn a_free_place_is_come_to_from_its_other_side_when_one_stands_on_the_way() {
    let mut late = Vec::new();
    for (by, most) in [([2_256, -1_116], 300), ([542, -1_112], 800)] {
        let all: [Comer; 2] = [(by, None), ([315, -2_835], Some((1, 1)))];
        let fared = played(&long_table(), &all, &[], 1_600);
        let me = &fared[1];
        println!(
            "SEAT past {by:?}: {:?} {} in {:?}",
            me.answer, me.words, me.place
        );
        assert_eq!(fared[0].step, 0, "the one at {by:?} stayed");
        assert!(me.step <= STEP_MOST, "on its own feet: {}", me.step);
        let sat = me
            .answer
            .as_ref()
            .is_some_and(|(t, a)| a.is_ok() && *t <= most);
        if !sat || me.place != (Some(reel()), Some(1)) {
            late.push((by, me.answer.clone(), me.words.clone()));
        }
    }
    assert!(late.is_empty(), "{late:?}");
}

/// #12211: two come to a piste, some points are made, and they go one by one, by the leave and by stepping off its place: the count
/// stands while one of them is there and is nil after the last. The next one plays a game of its own.
#[test]
fn i12211_a_piste_is_new_again_once_the_last_player_has_gone() {
    let what = petanque();
    let comers: Vec<Comer> = [[-2_000, -7_000], [2_000, -7_000], [0, -8_500]]
        .into_iter()
        .map(|from| (from, None))
        .collect();
    let run = begun(&what, &comers, Mem::with(Vec::new()));
    let tick = std::cell::Cell::new(0);
    let ran_on = |ticks: i64| {
        let (done, ran) = std::sync::mpsc::channel();
        tick.set(tick.get() + ticks);
        let to = answers::Event::RunTo {
            tick: tick.get(),
            done,
        };
        run.world.events.send(to).unwrap();
        ran.recv().unwrap();
    };
    let does = |bytes: Vec<u8>, ticks: i64| {
        let (reply, rx) = std::sync::mpsc::channel();
        let arrival = answers::Event::ArrivalAt {
            tick: tick.get() + 1,
            bytes,
            reply,
        };
        run.world.events.send(arrival).unwrap();
        ran_on(ticks);
        let end = (rx.try_iter()).find(|f| answers::progress_of(f).is_none());
        answer_in(&end.expect("answered")).1.expect("done");
    };
    let act = |k: usize, n: u64, verb: &str| {
        intent_bytes(dancer(k), n, verb, Some(reel()), BTreeMap::new())
    };
    // The two counts and whose turn it is.
    let count = || {
        let r = run.replay_on(built(&comers));
        let t = r.tree();
        let piste = t.handle(reel()).and_then(|h| t.node(h)).expect("the piste");
        let n = |f: u64| (piste.fields().get(&f)).and_then(replica::sky::as_int);
        let turn = piste.fields().get(&33).cloned();
        (n(31).unwrap_or(0), n(32).unwrap_or(0), turn)
    };
    does(join_bytes(&what, 0, 1, 1), 400);
    does(join_bytes(&what, 1, 1, 4), 400);
    for (k, n, verb) in [
        (0, 2, "test:score_side_a"),
        (1, 2, "test:score_side_b"),
        (0, 3, "test:score_side_a"),
    ] {
        does(act(k, n, verb), 200);
    }
    let on = count();
    assert_eq!((on.0, on.1), (2, 1), "a game is on");
    does(act(0, 4, "test:leave_side_a"), 100);
    assert_eq!(count(), on, "side B is there");
    does(
        intent_bytes(dancer(1), 3, "test:rise", None, BTreeMap::new()),
        400,
    );
    let (a, b, turn) = count();
    println!("#12211: after the last: {a} to {b}, {turn:?}");
    assert_eq!((a, b), (0, 0), "nobody is left");
    assert_eq!(turn, Some(Value::Text(name("test:side_a"))));
    does(join_bytes(&what, 2, 1, 1), 400);
    does(act(2, 2, "test:score_side_a"), 200);
    let (a, b, _) = count();
    assert_eq!((a, b), (1, 0), "a game of its own");
    // The third is there, and then its client is away: within two minutes nothing is wiped, after them all is new.
    for (here, whole, ticks, left) in [
        (true, true, 20, 1),
        (false, false, 2_300, 1),
        (false, false, 300, 0),
    ] {
        let word = answers::Event::Presence(1, vec![(dancer(2), here)], whole);
        run.world.events.send(word).unwrap();
        ran_on(ticks);
        assert_eq!(count().0, left, "here {here}, {ticks} ticks on");
    }
    run.stop();
}
