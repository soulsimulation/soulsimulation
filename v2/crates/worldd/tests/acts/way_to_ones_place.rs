//! #10315: whoever is given a place in something done together gets to it, also in a crowd. Six Souls ask for the
//! places of a dance at the same moment: two rows of three, 1.6 m apart, 0.6 m from place to place in a row. Whoever
//! comes from behind a row that already stands finds no way between two of them. Their walk was ended there after a few
//! seconds, and the step into their own, free place was refused `out-of-reach` from where they were held. Now the walk
//! goes on until they are in their place.
use super::*;

const REEL: &str = "test:reel";

/// The dance's places from its middle, mm: slots 1 to 3 in the west row, 4 to 6 in the east one.
const PLACES: [[i64; 2]; 6] = [
    [-800, -600],
    [-800, 0],
    [-800, 600],
    [800, -600],
    [800, 0],
    [800, 600],
];

fn reel_entry() -> Json {
    let of = |f: &dyn Fn(usize, [i64; 2]) -> String| {
        let all: Vec<String> = PLACES.iter().enumerate().map(|(k, p)| f(k, *p)).collect();
        all.join(", ")
    };
    parse(&format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:reel", "owner": "thing",
      "links": {{ "dancer": {{ "n": 1, "from": "body", "most": 6, "audience": {{ "rule": "everyone" }} }} }},
      "points": {{ {} }}, "slots": {{ {} }},
      "geometry": {{ "bounds_mm": [2400, 100, 2400] }},
      "forms": {{ "join": {{ "who": "anyone", "starts": "act",
        "takes": {{ "place": {{ "type": "slot",
          "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
        "needs": [{{ "need": "slot_free", "slot": {{ "arg": "place" }} }}],
        "steps": [{{ "step": "walk_to", "point": {{ "arg": "place" }} }}],
        "effects": [{{ "change": "link", "link": "dancer", "from": "actor", "event": "joined_the_dance" }},
          {{ "change": "reparent", "what": "actor", "into": {{ "arg": "place" }}, "event": "took_a_place" }}] }} }} }}"#,
        of(&|k, [x, z]| format!(r#""by_{}": {{ "role": "stand", "at_mm": [{x}, 0, {z}] }}"#, k + 1)),
        of(&|k, [x, z]| format!(
            r#""p{0}": {{ "admits": "body", "most": 1, "at_mm": [{x}, 0, {z}], "stand": "by_{0}" }}"#,
            k + 1
        )),
    ))
    .unwrap()
}

fn reel() -> Id {
    id(400)
}
fn reel_at() -> Vec3 {
    south(14_000_000)
}

/// A point `[x, z]` mm from the dance's middle.
fn about([x, z]: [i64; 2]) -> Vec3 {
    let m = reel_at();
    Vec3::new(m.x + x * 1000, 0, m.z + z * 1000)
}

/// Who comes: from where (mm from the dance's middle), the place asked for (1 to 6), and at which tick. None: stands
/// there and stays.
type Comer = ([i64; 2], Option<(usize, i64)>);

fn dancer(k: usize) -> Id {
    id(410 + k as u64)
}

/// The Souls of `comers` on open ground, and the dance's six places as a served world registers them.
fn standing(comers: &[Comer]) -> Result<Bodies, replica::effects::Refusal> {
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
    for (k, p) in PLACES.iter().enumerate() {
        b.add_place(sim::slots::PlaceAt {
            thing: reel(),
            place: replica::moves::Place {
                slot: k as u64 + 1,
                height: 0,
                stand: [0, 0],
            },
            point: about(*p),
            facing: Quat::IDENTITY,
            floor: ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        })?;
    }
    Ok(b)
}

/// How one who asked fared: answered at which tick (to a second) and how, with a refusal's words; where they stand at
/// the end; the farthest they came in one row on the ground, µm.
struct Fared {
    answer: Option<(i64, Result<Vec<u64>, String>)>,
    words: String,
    place: (Option<Id>, Option<u64>),
    step: i64,
}

fn played(
    make: fn() -> Result<Bodies, replica::effects::Refusal>,
    comers: &[Comer],
    until: i64,
) -> Vec<Fared> {
    let g = ground();
    let mut built = vec![
        create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
        borrowing(create(reel(), "test:borrower", g, reel_at()), REEL, &[]),
    ];
    for (k, (from, _)) in comers.iter().enumerate() {
        built.push(create(dancer(k), WALKER, g, about(*from)));
    }
    built.extend(corner_posts(g));
    let kinds = Json::Obj(vec![(REEL.into(), reel_entry())]);
    let run = lockstep_kinds(
        world_of(zone_place(), built),
        make,
        Mem::with(Vec::new()),
        kinds,
    );
    let mut asked = Vec::new();
    for (k, (_, asks)) in comers.iter().enumerate() {
        let Some((place, tick)) = asks else {
            asked.push(None);
            continue;
        };
        let (reply, rx) = std::sync::mpsc::channel();
        let named = p(&[(
            1,
            Value::Array(vec![Value::Array(vec![
                Value::Bytes(b"place".to_vec()),
                Value::Bytes(format!("p{place}").into_bytes()),
            ])]),
        )]);
        let bytes = intent_bytes(dancer(k), 1, "test:join", Some(reel()), named);
        run.world
            .events
            .send(answers::Event::ArrivalAt {
                tick: *tick,
                bytes,
                reply,
            })
            .unwrap();
        asked.push(Some(rx));
    }
    let mut heard: Vec<Option<(i64, Vec<u8>)>> = vec![None; comers.len()];
    for tick in (20..=until).step_by(20) {
        let (done, ran) = std::sync::mpsc::channel();
        run.world
            .events
            .send(answers::Event::RunTo { tick, done })
            .unwrap();
        ran.recv().unwrap();
        for (h, rx) in heard.iter_mut().zip(&asked) {
            let Some(rx) = rx else { continue };
            if let Some(f) = rx.try_iter().find(|f| answers::progress_of(f).is_none()) {
                assert!(h.is_none(), "one final answer");
                *h = Some((tick, f));
            }
        }
        if heard.iter().zip(&asked).all(|(h, a)| h.is_some() || a.is_none()) {
            break;
        }
    }
    // Every body row of the log: the farthest each came from one row to the next while on the ground.
    let log = run.store.0.lock().unwrap().bytes.clone();
    let (mut last, mut step) = (BTreeMap::<Id, Vec3>::new(), BTreeMap::<Id, i64>::new());
    for rec in recover(&log).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        if let Some(Value::Array(rows)) = Part::read(&rec).unwrap().rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if matches!(pose.support, Support::Slot) {
                    last.remove(&body);
                    continue;
                }
                let q = pose.position;
                if let Some(was) = last.insert(body, q) {
                    let d = (i128::from(q.x - was.x).pow(2) + i128::from(q.z - was.z).pow(2)).isqrt();
                    let most = step.entry(body).or_default();
                    *most = (*most).max(d as i64);
                }
            }
        }
    }
    let r = run.replay();
    run.stop();
    heard
        .into_iter()
        .enumerate()
        .map(|(k, h)| Fared {
            words: h.as_ref().map_or(String::new(), |(_, f)| {
                String::from_utf8_lossy(f)
                    .chars()
                    .filter(|c| !c.is_control())
                    .collect()
            }),
            answer: h.map(|(tick, f)| (tick, answer_in(&f).1)),
            place: parent(&r, dancer(k)),
            step: step.get(&dancer(k)).copied().unwrap_or(0),
        })
        .collect()
}

/// Everyone who asked is in the place they asked for, and walked there.
fn all_in(comers: &[Comer], fared: &[Fared]) -> usize {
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

static SEED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
        let from = [-3_000 - next(5_000) as i64, -3_000 + k * 1_100 + next(200) as i64];
        all.push((from, Some((place, 1 + next(40) as i64))));
    }
    all
}

#[test]
fn sweep_who_gets_in() {
    let (mut out, mut worlds) = (0, 0);
    for seed in 1..=60 {
        SEED.store(seed, std::sync::atomic::Ordering::SeqCst);
        let comers = drawn(seed);
        let fared = played(
            || standing(&drawn(SEED.load(std::sync::atomic::Ordering::SeqCst))),
            &comers,
            2_400,
        );
        println!("SEED {seed}");
        let left = all_in(&comers, &fared);
        if left > 0 {
            println!("SEED {seed} LEFT OUT {left}: {comers:?}");
            worlds += 1;
        }
        out += left;
    }
    println!("SWEEP left out {out} of 360 in {worlds} of 60 worlds");
}
