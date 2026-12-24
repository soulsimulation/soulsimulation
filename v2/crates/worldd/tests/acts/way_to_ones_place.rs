//! #10315: whoever is given a place in something done together gets to it, also in a crowd. Six Souls ask for the
//! places of a dance, or of a meal's table, at about the same moment: two rows of three, 0.6 m from place to place in
//! a row. Whoever comes from behind a row that already stands finds no way between two of them. Their walk was ended
//! there after a few seconds, and the step into their own, free place was refused `out-of-reach` from where they were
//! held. Now they walk on until they are in their place, leave, or their time is up.
use super::*;

const REEL: &str = "test:reel";

/// Something done together: its places from its middle, mm, and whether they are seats (a meal) or taken standing (a
/// dance). A place is where the Soul walks to; a seat is 0.64 m from there toward the middle.
#[derive(Clone)]
struct Together {
    places: Vec<[i64; 2]>,
    seats: bool,
}

/// Two rows of three, 1.6 m apart: slots 1 to 3 in the west row, 4 to 6 in the east one.
fn dance() -> Together {
    let row = |x: i64| [-600, 0, 600].map(|z| [x, z]);
    Together {
        places: [row(-800), row(800)].concat(),
        seats: false,
    }
}

/// Three seats on either side of a table, each reached from behind it.
fn meal() -> Together {
    let row = |x: i64| [-600, 0, 600].map(|z| [x, z]);
    Together {
        places: [row(-1_300), row(1_300)].concat(),
        seats: true,
    }
}

/// Fifty places, ten rows of five.
fn fifty() -> Together {
    let row = |r: i64| (0..5).map(move |k| [r * 800 - 3_600, k * 600 - 1_200]);
    Together {
        places: (0..10).flat_map(row).collect(),
        seats: false,
    }
}

impl Together {
    fn entry(&self) -> Json {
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
          "links": {{ "one_of": {{ "n": 1, "from": "body", "most": {}, "audience": {{ "rule": "everyone" }} }} }},
          "points": {{ {} }}, "slots": {{ {} }},
          "geometry": {{ "bounds_mm": [2400, 100, 2400] }},
          "forms": {{ "join": {{ "who": "anyone", "starts": "act",
            "takes": {{ "place": {{ "type": "slot",
              "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
            "needs": [{{ "need": "slot_free", "slot": {{ "arg": "place" }} }}],
            "steps": [{{ "step": "walk_to", "point": {{ "arg": "place" }} }}{sit}],
            "effects": [{{ "change": "link", "link": "one_of", "from": "actor", "event": "joined" }},
              {{ "change": "reparent", "what": "actor", "into": {{ "arg": "place" }}, "event": "took_a_place" }}] }} }} }}"#,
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

/// What one of them does later: walks off to a point (mm from the middle), or stops what it was doing.
#[derive(Clone, Copy)]
enum Then {
    Walks([i64; 2]),
    Stops,
}

fn dancer(k: usize) -> Id {
    id(410 + k as u64)
}

/// The Souls of `comers` on open ground, and the places as a served world registers them.
fn standing(what: &Together, comers: &[Comer]) -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = town();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let mut placed = Vec::new();
    for (k, (from, _)) in comers.iter().enumerate() {
        placed.push(town.surfaces[&ground].place(dancer(k), frame, about(*from), Quat::IDENTITY)?);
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
/// the end; the farthest they came in one row on the ground, µm.
struct Fared {
    answer: Option<(i64, Result<Vec<u64>, String>)>,
    words: String,
    place: (Option<Id>, Option<u64>),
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
    let g = ground();
    let built = || {
        let mut built = vec![
            create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
            borrowing(create(reel(), "test:borrower", g, reel_at()), REEL, &[]),
        ];
        for (k, (from, _)) in comers.iter().enumerate() {
            built.push(create(dancer(k), WALKER, g, about(*from)));
        }
        built.extend(corner_posts(g));
        world_of(zone_place(), built)
    };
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
    let store = Mem::with(Vec::new());
    let world = answers::start(built(), rules, store.clone(), cfg).expect("the world starts");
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
            let named = p(&[(
                1,
                Value::Array(vec![Value::Array(vec![
                    Value::Bytes(b"place".to_vec()),
                    Value::Bytes(format!("p{place}").into_bytes()),
                ])]),
            )]);
            let bytes = intent_bytes(dancer(k), 1, "test:join", Some(reel()), named);
            Some(send(tick, bytes))
        })
        .collect();
    let _later: Vec<_> = (then.iter())
        .map(|(k, then, tick)| {
            let bytes = match then {
                Then::Walks(to) => {
                    intent_bytes(dancer(*k), 2, "test:walk", Some(g), point(about(*to)))
                }
                Then::Stops => stop_bytes(dancer(*k), 2, 1),
            };
            send(*tick, bytes)
        })
        .collect();
    let mut heard: Vec<Option<(i64, Vec<u8>)>> = vec![None; comers.len()];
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
        if (heard.iter().zip(&asked)).all(|(h, a)| h.is_some() || a.is_none()) {
            println!("  all answered by tick {tick}");
            break;
        }
    }
    // Every body row of the log: the farthest each came from one row to the next while on the ground.
    let log = store.0.lock().unwrap().bytes.clone();
    let (mut last, mut step) = (BTreeMap::<Id, Vec3>::new(), BTreeMap::<Id, i64>::new());
    let mut r = built();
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
    (heard.into_iter().enumerate())
        .map(|(k, h)| Fared {
            words: h.as_ref().map_or(String::new(), |(_, f)| {
                (String::from_utf8_lossy(f).chars())
                    .filter(|c| !c.is_control())
                    .collect()
            }),
            answer: h.map(|(tick, f)| (tick, answer_in(&f).1)),
            place: parent(&r, dancer(k)),
            step: step.get(&dancer(k)).copied().unwrap_or(0),
        })
        .collect()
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

/// A place nobody can get to is no wait without an end: the walk goes on for a minute at most, then the join is refused
/// by what keeps it out, with what to do next.
#[test]
fn i10315_a_place_shut_in_by_others_is_refused_within_its_time() {
    let fared = played(&dance(), &shut_in(), &[], 2_400);
    left_out(&shut_in(), &fared);
    let f = &fared[0];
    let (tick, answer) = f.answer.as_ref().expect("answered in the end");
    let why = answer.as_ref().expect_err("refused");
    assert!(["out-of-reach", "walk.blocked"].contains(&why.as_str()), "{why}");
    let time = 1_200..1_600;
    assert!(
        time.contains(tick),
        "after a minute, not at once: tick {tick}"
    );
    assert!(f.words.contains("next: "), "{}", f.words);
    assert_ne!(f.place.0, Some(reel()));
    assert!(f.step <= STEP_MOST, "on its own feet: {}", f.step);
}

/// Two of those in the way leave after half a minute: the Soul that kept trying takes its place, nothing asked again.
#[test]
fn i10315_once_those_in_the_way_leave_the_place_is_taken() {
    let off = |z: i64| Then::Walks([-6_000, z]);
    let then = [(5, off(2_000), 600), (6, off(-2_000), 600)];
    let fared = played(&dance(), &shut_in(), &then, 2_400);
    assert_eq!(left_out(&shut_in(), &fared), 0, "in its place");
    let (tick, _) = fared[0].answer.as_ref().expect("answered");
    assert!((600..1_300).contains(tick), "{tick}");
    assert!(
        fared[0].step <= STEP_MOST,
        "on its own feet: {}",
        fared[0].step
    );
}

/// And a Soul that stops, or walks off, while it is kept from its place is free at once.
#[test]
fn i10315_who_leaves_while_kept_from_its_place_leaves_at_once() {
    for then in [Then::Stops, Then::Walks([-9_000, 0])] {
        for tick in [500, 510, 520, 530, 540] {
            let fared = played(&dance(), &shut_in(), &[(0, then, tick)], 2_400);
            left_out(&shut_in(), &fared);
            let (end, answer) = fared[0].answer.as_ref().expect("answered");
            assert!(answer.is_err() && *end <= tick + 40, "{end}: {answer:?}");
        }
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
    ] {
        for &seed in seeds {
            let fared = played(&what, &drawn(seed), &[], 2_400);
            assert_eq!(left_out(&drawn(seed), &fared), 0, "{name}, crowd {seed}");
            let step = fared.iter().map(|f| f.step).max().unwrap();
            assert!(step <= STEP_MOST, "each on its own feet: {step}");
        }
    }
}

#[test]
fn sweep_who_gets_in() {
    for (name, what) in [("dance", dance()), ("meal", meal())] {
        let (mut out, mut worlds, mut step) = (0, 0, 0);
        for seed in 1..=40 {
            println!("{name} SEED {seed}");
            let fared = played(&what, &drawn(seed), &[], 2_400);
            let left = left_out(&drawn(seed), &fared);
            if left > 0 {
                println!("{name} SEED {seed} LEFT OUT {left}: {:?}", drawn(seed));
                worlds += 1;
            }
            out += left;
            step = fared.iter().map(|f| f.step).fold(step, i64::max);
        }
        println!("{name} SWEEP left out {out} of 240 in {worlds} of 40 worlds, most a row {step}");
    }
}

/// Fifty at once, from one side: into an open block of places, and into one shut in all round.
#[test]
fn sweep_fifty_at_once() {
    let comers = |shut: bool| {
        let mut all: Vec<Comer> = (0..50_i64)
            .map(|k| {
                let from = [-7_000 - (k / 10) * 900, (k % 10) * 900 - 4_000];
                (from, Some((1 + (k as usize * 17) % 50, 100)))
            })
            .collect();
        if shut {
            let (w, h) = (4_500, 2_100);
            let along = |n: i64| (0..=n).map(move |k| k * 2 * 1_000 / n - 1_000);
            all.extend(along(16).flat_map(|a| [([a * w / 1_000, h], None), ([a * w / 1_000, -h], None)]));
            all.extend((1..7).flat_map(|k| {
                let z = k * 2 * h / 7 - h;
                [([w, z], None), ([-w, z], None)]
            }));
        }
        all
    };
    for shut in [false, true] {
        println!("FIFTY shut {shut}");
        let fared = played(&fifty(), &comers(shut), &[], 3_000);
        let left = left_out(&comers(shut), &fared);
        println!("FIFTY SWEEP shut {shut}: left out {left} of 50");
    }
}
