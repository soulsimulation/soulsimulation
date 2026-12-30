//! #9248: a walk that ends says who closed its way, and leaves no body inside another's room.
//!
//! A pen stands round the sofa, its one gap 0.84 m wide in the east wall, and two Souls stand in it, one behind the other.
//! Before, a Soul refused there was told of the nearest furniture and of no Soul; and one that had come round a corner
//! had no straight way out of another's room, so it stood 239 mm from it for minutes.
use super::listed::{arrive, ended, run_to};
use super::*;
use sim::unstick::Rest;

/// Two standing bodies' room, µm.
const ROOM: i64 = 2 * replica::kinds::sizes::Size::Standard.radius_mm() * 1000;

/// The Souls standing in the gap and just inside it, 560 mm apart.
fn in_gap() -> [(Id, Vec3); 2] {
    let x = sofa_at().x + 2_500_000;
    [
        (w2(), Vec3::new(x, 0, sofa_at().z)),
        (id(60), Vec3::new(x - 560_000, 0, sofa_at().z)),
    ]
}

/// The Souls that ask, 2.5 m east of the gap.
fn askers() -> [(Id, Vec3); 3] {
    let p = at1();
    [
        (w1(), p),
        (id(61), Vec3::new(p.x, 0, p.z - 1_000_000)),
        (id(62), Vec3::new(p.x, 0, p.z + 1_000_000)),
    ]
}

/// The test world's town with walls 2.4 m high about `at` on its open ground: each a box, its middle's x and z from
/// `at` and its half sizes, mm.
pub(super) fn town_walled(at: Vec3, walls: &[[i64; 4]]) -> (Town, Id) {
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let at = format!("[{}, 0, {}, 0]", at.x / 1000, at.z / 1000);
    let kind = format!(
        r#"{{"ref": "core-wall@1", "hash": "{}", "name": "core:wall", "form": "point", "layer": "solid",
            "door": false, "mesh": false, "slots": 0}}"#,
        "cd".repeat(32)
    );
    let solids: Vec<String> = walls
        .iter()
        .map(|[x, z, hx, hz]| format!("[{x}, {z}, {hx}, {hz}, 0, 0, 2400, 0, 0]"))
        .collect();
    let thing = format!(
        r#"{{"id": "wall", "def": "core-wall@1", "ref": "core-wall@1", "parent": null, "pose": {at}, "world": {at},
            "scale_ppm": 1000000, "name": "wall", "solids": [{}]}}"#,
        solids.join(", ")
    );
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(parse(&kind).unwrap()),
            ("things", Json::Arr(a)) => a.push(parse(&thing).unwrap()),
            _ => {}
        }
    }
    let (town, nodes) = town_from(&facts.to_json());
    (town, nodes["ground"])
}

/// `who` standing on `town`'s ground, those of `staying` by their own orders to stay.
pub(super) fn standing(
    (town, ground): (Town, Id),
    who: &[(Id, Vec3)],
    staying: &[Id],
) -> Result<Bodies, replica::effects::Refusal> {
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let placed: Vec<_> = who
        .iter()
        .map(|&(b, p)| town.surfaces[&ground].place(b, frame, p, Quat::IDENTITY))
        .collect::<Result<_, _>>()?;
    let mut b = Bodies::new(town, 50_000)?;
    for p in placed {
        b.add_body(humanoid(), p)?;
    }
    b.runner.staying.extend(staying);
    Ok(b)
}

/// The pen's walls about the sofa, its gap at the middle of the last side ([`town_walled`]).
const PEN: [[i64; 4]; 5] = [
    [-2_500, 0, 50, 2_550],
    [0, -2_500, 2_550, 50],
    [0, 2_500, 2_550, 50],
    [2_500, -1_485, 50, 1_065],
    [2_500, 1_485, 50, 1_065],
];

fn pen() -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = town_walled(sofa_at(), &PEN);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let more: Vec<_> = askers()
        .into_iter()
        .chain(in_gap())
        .filter(|(b, _)| *b != w1() && *b != w2())
        .map(|(b, p)| town.surfaces[&ground].place(b, frame, p, Quat::IDENTITY))
        .collect::<Result<_, _>>()?;
    let first = [(ground, askers()[0].1), (ground, in_gap()[0].1)];
    let mut b = bodies_on(town, ground, first)?;
    for p in more {
        b.add_body(humanoid(), p)?;
    }
    b.runner.staying.extend(in_gap().map(|(b, _)| b));
    Ok(b)
}

/// A rack in the pen, for the third asker to walk to.
fn pen_rack() -> Id {
    id(73)
}

fn pen_world() -> Replica {
    let mut changes = built();
    for (b, p) in askers().into_iter().chain(in_gap()) {
        if b != w1() && b != w2() {
            changes.push(create(b, WALKER, ground(), p));
        }
    }
    let at = Vec3::new(sofa_at().x + 500_000, 0, sofa_at().z - 1_000_000);
    changes.push(create(pen_rack(), RACK, ground(), at));
    world_of(zone_place(), changes)
}

/// Where each body last stood by the log's rows.
fn stood(store: &Mem) -> BTreeMap<Id, Vec3> {
    let log = store.0.lock().unwrap().bytes.clone();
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
    at
}

fn apart(p: Vec3, q: Vec3) -> i64 {
    (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt() as i64
}

/// The nearest two of `at` with one of `of` among them.
fn nearest(at: &BTreeMap<Id, Vec3>, of: &[Id]) -> i64 {
    of.iter()
        .flat_map(|a| {
            at.iter()
                .filter(move |(b, _)| *b != a)
                .map(|(_, q)| apart(at[a], *q))
        })
        .min()
        .unwrap()
}

#[test]
fn i9248_a_walk_blocked_by_souls_names_them_and_the_same_walk_arrives_once_they_go() {
    assert!(pen().is_ok(), "they stand");
    let run = lockstep_on(pen_world(), pen);
    let sit = |sequence| {
        intent_bytes(
            w1(),
            sequence,
            "test:sit_first",
            Some(sofa()),
            BTreeMap::new(),
        )
    };
    let rx = arrive(&run, 1, sit(1));
    // It goes to and fro before the gap, so the watch's 30 s of walking with no gain end it (`stall::LONG`).
    run_to(&run, 2_400);
    let (_, how, words) = ended(&rx);
    println!("#9248 refused: {how:?}: {words}");
    assert_eq!(how, Err(worldd::acts::BLOCKED.to_owned()));
    // The nearer of the two in the gap is named first; the one straight behind it only where the walker's line was
    // aimed past the first.
    let first = replica::world_model::show(in_gap()[0].0);
    assert!(words.starts_with(&first), "{words}");
    let next = ["ask it to step aside", "ask them to step aside"];
    assert!(
        next.iter()
            .any(|n| words.ends_with(&format!("next: {n}, then send this again"))),
        "{words}"
    );
    // They walk off, out of the gap to either side.
    let gone: Vec<_> = in_gap()
        .into_iter()
        .zip([-4_000_000, 4_000_000])
        .map(|((b, _), dz)| {
            let to = Vec3::new(at1().x, 0, at1().z + dz);
            let walk = intent_bytes(b, 1, "test:walk", Some(ground()), point(to));
            arrive(&run, 2_401, walk)
        })
        .collect();
    run_to(&run, 2_700);
    for rx in &gone {
        assert_eq!(ended(rx).1, Ok(()), "walked off");
    }
    let rx = arrive(&run, 2_701, sit(2));
    run_to(&run, 3_400);
    let (_, how, words) = ended(&rx);
    let r = run.replay_on(pen_world());
    run.stop();
    assert_eq!(how, Ok(()), "{words}");
    assert_eq!(parent(&r, w1()), (Some(sofa()), Some(1)), "in its seat");
}

/// #9344: the same refusal in three worlds. Where those in the gap are not shown to the one who asks (their audience is
/// their own), it names nobody and no distance. In a private house it names them, to a guest and to its owner alike: a
/// mark says who may use a thing, not who is seen.
#[test]
fn i9344_a_walk_blocked_by_souls_not_shown_to_it_says_somebody() {
    for (says, house, shown) in [
        ("apart", None, false),
        ("a third's house", Some(id(62)), true),
        ("the asker's house", Some(w1()), true),
    ] {
        let mut changes = built();
        let is = |c: &Change, id: Id| matches!(c, Change::Create { node, .. } if *node == id);
        for (_, change) in &mut changes {
            if let Change::Create { node, fields, .. } = change
                && let Some(owner) = house
                && (*node == ground() || *node == sofa())
            {
                fields.extend(marks(owner, if *node == ground() { 2 } else { 1 }));
            }
        }
        changes.retain(|(_, c)| shown || !is(c, w2()));
        for (b, p) in askers().into_iter().chain(in_gap()) {
            let gap = in_gap().iter().any(|(g, _)| *g == b);
            if b == w1() || b == w2() && shown {
                continue;
            }
            let mut made = create(b, WALKER, ground(), p);
            if let Change::Create { audience, .. } = &mut made.1
                && gap
                && !shown
            {
                *audience = Audience::Of(b);
            }
            changes.push(made);
        }
        let run = lockstep_on(world_of(zone_place(), changes), pen);
        let act = intent_bytes(w1(), 1, "test:sit_first", Some(sofa()), BTreeMap::new());
        let rx = arrive(&run, 1, act);
        run_to(&run, 2_400);
        let (_, how, words) = ended(&rx);
        run.stop();
        println!("#9344 {says}: {how:?}: {words}");
        assert_eq!(
            how,
            Err(worldd::acts::BLOCKED.to_owned()),
            "{says}: {words}"
        );
        if shown {
            let first = replica::world_model::show(in_gap()[0].0);
            assert!(
                words.starts_with(&first) && words.contains(" m away"),
                "{words}"
            );
            assert!(words.contains("next: ask "), "{says}: {words}");
            continue;
        }
        let whole = [
            "somebody is in the way; next: wait a few seconds, then send this again",
            "somebody and somebody are in the way; next: wait a few seconds, then send this again",
        ];
        assert!(whole.contains(&words.as_str()), "{words}");
    }
}

#[test]
fn i9248_three_walks_blocked_at_one_gap_leave_nobody_inside_anothers_room() {
    assert!(pen().is_ok(), "they stand");
    let run = lockstep_on(pen_world(), pen);
    let asks = [
        ("test:sit_first", sofa()),
        ("test:sit", sofa()),
        ("test:ring_by_hand", pen_rack()),
    ];
    let answers: Vec<_> = askers()
        .into_iter()
        .zip(asks)
        .map(|((b, _), (verb, thing))| {
            let act = intent_bytes(b, 1, verb, Some(thing), BTreeMap::new());
            arrive(&run, 1, act)
        })
        .collect();
    // #10315: one whose walk was let end close by walks on to its seat for a minute before it is refused.
    run_to(&run, 2_400);
    let how: Vec<_> = answers.iter().map(ended).collect();
    println!("#9248 three at the gap: {how:?}");
    // One whose walk was let end close by is refused at the move after it instead (#9251).
    assert_eq!(how[0].1, Err(worldd::acts::BLOCKED.to_owned()));
    assert!(how.iter().all(|(_, how, _)| how.is_err()), "none gets in");
    // 5 s on.
    run_to(&run, 2_500);
    let mut at: BTreeMap<Id, Vec3> = askers().into_iter().chain(in_gap()).collect();
    at.extend(stood(&run.store));
    run.stop();
    let least = nearest(&at, &askers().map(|(b, _)| b));
    println!("#9248 they stand at {at:?}: the nearest two {least} um");
    assert!(least >= ROOM - 1_000, "{least} um");
}

/// The places measured in the rehearsal, about its floor's origin put on open ground: the listener refused, 239 mm from
/// one player and 286 mm from the other, walls behind it and to its east and west, and the way it had come.
fn corner() -> Vec3 {
    Vec3::new(-54_000_000, 0, 40_000_000)
}
fn off(x: i64, z: i64) -> Vec3 {
    Vec3::new(corner().x + x * 1000, 0, corner().z + z * 1000)
}
/// Each face 345 mm (a body's radius and the ground's margin) beyond where it may stand: the line it stands on, and
/// 450 mm east and 300 mm west.
const CORNER: [[i64; 4]; 3] = [
    [0, 716, 3_000, 50],
    [845, 1_800, 50, 1_100],
    [-695, 1_800, 50, 1_100],
];
fn in_corner() -> [(Id, Vec3); 3] {
    [
        (w1(), off(24, 1_111)),
        (w2(), off(78, 1_344)),
        (id(60), off(-194, 1_296)),
    ]
}
/// The way the listener had come, oldest first.
fn way_in() -> [Vec3; 3] {
    [off(414, 1_805), off(256, 1_111), off(93, 1_111)]
}
fn cornered_by(
    walls: &[[i64; 4]],
    who: &[(Id, Vec3)],
) -> Result<Bodies, replica::effects::Refusal> {
    standing(town_walled(corner(), walls), who, &[w2(), id(60)])
}
fn cornered() -> Bodies {
    cornered_by(&CORNER, &in_corner()).expect("they stand")
}
fn place(b: &Bodies, who: Id) -> Vec3 {
    b.runner.controller.body(who).expect("a body").pose.position
}
fn walk_out(b: &mut Bodies) {
    for _ in 0..100 {
        let now = b.runner.now + b.runner.tick;
        b.step(now);
    }
    assert!(!b.runner.controller.carried(w1()), "it stands");
}

/// A landing can coincide exactly with the occupied goal. The short approach
/// has no point with room and the positive x direction is also taken.
#[test]
fn i9248_a_walk_ending_exactly_on_a_body_finds_a_clear_step() {
    let who = [(w1(), off(0, 0)), (w2(), off(0, 0)), (id(60), off(600, 0))];
    for exact in [false, true] {
        let mut b = standing(town(), &who, &[w2(), id(60)]).expect("they stand");
        let at = place(&b, w1());
        assert_eq!(at, place(&b, w2()));
        let goal = if exact { at } else { off(-100, 0) };
        let way = [off(-100, 0), at];
        let (from, to) = b
            .step_out_blocked(w1(), goal, &way)
            .expect("a clear way out even at the exact goal");
        assert_eq!(from, at);
        assert_ne!(to.z, at.z, "the first direction is blocked");
        walk_out(&mut b);
        let end = place(&b, w1());
        println!("#9248 exact goal {exact}, stepped {} um", apart(end, at));
        for other in [w2(), id(60)] {
            assert!(apart(end, place(&b, other)) >= ROOM - 1_000);
        }
        assert_eq!(place(&b, w2()), at);
    }
}

#[test]
fn i9248_a_walk_ended_round_a_corner_goes_back_the_way_it_came() {
    let mut b = cornered();
    let goal = off(-1_500, 1_111);
    // As before: no straight way out has both bodies' room at its end.
    assert_eq!(b.step_out_blocked(w1(), goal, &[]), None);
    let way = way_in();
    let (_, to) = b.step_out_blocked(w1(), goal, &way).expect("a way back");
    assert_eq!(to, way[0], "the last point of its way with room");
    walk_out(&mut b);
    let at: BTreeMap<_, _> = [w1(), w2(), id(60)].map(|w| (w, place(&b, w))).into();
    let least = nearest(&at, &[w1()]);
    println!("#9248 back at {:?}, {least} um from the nearest", at[&w1()]);
    assert!(least >= ROOM - 1_000, "{least} um");
}

/// #12038: in a blind lane 0.84 m wide between two walls on open ground, one Soul stopped at its end inside the room of
/// another that came in behind it. It has no way out, straight or back. The other has, and steps out instead, and gets up
/// for it if it sits or lies on the ground (#12167); with an order of its own to stay it does not, and both stay.
#[test]
fn i12038_who_shuts_another_in_at_a_blind_end_steps_out_instead() {
    let lane = [
        [2_000, 470, 2_500, 50],
        [2_000, -470, 2_500, 50],
        [-470, 0, 50, 520],
    ];
    let who = [(w1(), off(0, 0)), (w2(), off(300, 0))];
    let down = [None, Some([0, 0]), Some([-ROOM, ROOM])];
    let cases = down.map(|down| (false, down)).into_iter();
    for (told, down) in cases.chain([(true, None)]) {
        let staying: &[Id] = if told { &[w2()] } else { &[] };
        let town = town_walled(corner(), &lane);
        let mut b = standing(town, &who, staying).expect("they stand");
        b.runner.controller.goes_down(w2(), down);
        let way = [off(4_000, 0), off(1_000, 0), off(0, 0)];
        assert_eq!(b.step_out_blocked(w1(), off(-1_000, 0), &way), None);
        walk_out(&mut b);
        assert!(!b.runner.controller.carried(w2()), "it stands");
        let (p, q) = (place(&b, w1()), place(&b, w2()));
        println!(
            "#12038 told to stay {told}, down {down:?}: {} um apart, the other at {q:?}",
            apart(p, q)
        );
        assert_eq!(p, off(0, 0), "the one shut in stays");
        assert_eq!(b.stepped().contains(&w2()), !told, "it is up as it steps");
        if told {
            assert_eq!(q, off(300, 0));
            continue;
        }
        assert!(apart(p, q) >= ROOM - 1_000, "{} um", apart(p, q));
        assert!(q.x > p.x && (q.z - p.z).abs() < 80_000, "along the lane");
    }
}

/// Forty-nine Souls close together on open ground: those in the middle have no way out.
fn crowd() -> Vec<(Id, Vec3)> {
    let p = circle_at();
    (0..49)
        .map(|k| {
            let (x, z) = (k % 7 - 3, k / 7 - 3);
            let at = Vec3::new(p.x + 12_000_000 + 400_000 * x, 0, p.z + 400_000 * z);
            (id(200 + k as u64), at)
        })
        .collect()
}

/// The crowd's world on `store` ([`kept_on`]), at its start each refused on its way 6 m east.
fn crowd_on(store: Mem, checkpoints: Option<std::path::PathBuf>) -> Run {
    let scene = Scene {
        who: crowd(),
        stand: |who| standing(town(), who, &[]),
        first: |b| {
            for (body, p) in crowd() {
                let _ = b.step_out_blocked(body, Vec3::new(p.x + 6_000_000, 0, p.z), &[]);
            }
        },
    };
    kept_on(store, checkpoints, scene)
}

/// The ground of a world and those who stand on it.
type Stand = fn(&[(Id, Vec3)]) -> Result<Bodies, replica::effects::Refusal>;

/// Who stands in a world, on what ground, and what happens to them as it starts for the first time.
struct Scene {
    who: Vec<(Id, Vec3)>,
    stand: Stand,
    first: fn(&mut Bodies),
}

/// A scene's world on `store`: a new one, or the one its log and `checkpoints` hold, each body where they had it.
fn kept_on(store: Mem, checkpoints: Option<std::path::PathBuf>, scene: Scene) -> Run {
    let Scene { who, stand, first } = scene;
    let mut built = vec![create(ground(), OPEN_GROUND, zone_place(), Vec3::ZERO)];
    built.extend((who.iter()).map(|&(b, p)| create(b, WALKER, ground(), p)));
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.checkpoints = checkpoints.map(|d| (d, 1));
    cfg.bodies = Some(Box::new(move |placed: &worldd::bodies::Placed| {
        let at = |(b, p)| (b, placed.get(&b).map_or(p, |(pose, _)| pose.position));
        let who: Vec<_> = who.iter().copied().map(at).collect();
        let mut b = stand(&who)?;
        if placed.is_empty() {
            first(&mut b);
        }
        Ok(b)
    }));
    let rules = Rules {
        kinds: entries().into(),
        moves: Json::Obj(Vec::new()),
    };
    let built = world_of(zone_place(), built);
    let world = answers::start(built, rules, store.clone(), cfg).expect("the world starts");
    Run {
        world,
        store,
        path: std::path::PathBuf::new(),
    }
}

/// Who was asked to step out of another's room, or on the way, by the log's field 9 (`answers::ASKS`), after each tick
/// that changed it.
fn asks_by_tick(store: &Mem) -> BTreeMap<u64, sim::unstick::Asks> {
    let bytes = store.0.lock().unwrap().bytes.clone();
    let (mut asks, mut by) = (sim::unstick::Asks::new(), BTreeMap::new());
    for record in recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&record) {
            continue;
        }
        let part = Part::read(&record).unwrap();
        if let (Some(Value::Uint(tick)), Some(change)) =
            (part.rest.get(&answers::TICK), part.rest.get(&9))
        {
            worldd::unstick::asks_read(&mut asks, change);
            by.insert(*tick, asks.clone());
        }
    }
    by
}
fn asks_at(store: &Mem, tick: u64) -> sim::unstick::Asks {
    let by = asks_by_tick(store);
    let last = by.range(..=tick).next_back();
    last.map(|(_, a)| a.clone()).unwrap_or_default()
}

/// #12038: the walks of forty-nine who stand crowded are all refused at once, and those asked to step out of a
/// neighbour's room look over the ticks after. The world stops in the middle of that, by a kill (nothing but its log) and
/// with checkpoints: after its next start all come to stand exactly where they do when it never stops.
#[test]
fn i12038_who_was_still_asked_when_the_world_stopped_steps_after_its_next_start() {
    let run = crowd_on(Mem::with(Vec::new()), None);
    run_to(&run, 400);
    let (asks, stands) = (asks_by_tick(&run.store), stood(&run.store));
    run.stop();
    let by: Vec<_> = asks.iter().map(|(tick, a)| (tick, a.len())).collect();
    println!("#12038 asked or on their way, by tick: {by:?}");
    let (last, open) = asks.iter().next_back().expect("somebody is asked");
    assert!(
        open.is_empty() && *last >= 20,
        "over many ticks, and all are done"
    );
    let moved = (crowd().into_iter()).filter(|(b, p)| stands.get(b).is_some_and(|at| at != p));
    assert!(moved.count() >= 24, "those round the edge step");
    let stops = [0, 1, 4, 9, 14, 21];
    for (stop, kept) in stops.into_iter().flat_map(|k| [(k, false), (k, true)]) {
        let dir = std::env::temp_dir().join(format!("i12038-{stop}-{}", std::process::id()));
        let checkpoints = kept.then(|| dir.clone());
        let run = crowd_on(Mem::with(Vec::new()), checkpoints.clone());
        run_to(&run, stop);
        // A kill leaves what the log had by then; a stop also the last checkpoint.
        let bytes = run.store.0.lock().unwrap().bytes.clone();
        let store = if kept {
            run.store.clone()
        } else {
            Mem::with(bytes)
        };
        let waiting = asks_at(&store, 400).len();
        run.stop();
        let again = crowd_on(store, checkpoints);
        let from = again.world.restart.clone();
        assert_eq!(from.checkpoint.is_some(), kept, "{from:?}");
        run_to(&again, 400);
        let at = stood(&again.store);
        again.stop();
        let _ = std::fs::remove_dir_all(&dir);
        let other: Vec<_> = (stands.iter())
            .filter(|(b, p)| at.get(b) != Some(p))
            .map(|(b, p)| (b.counter(), *p, at.get(b).copied()))
            .collect();
        println!(
            "#12038 stopped in tick {stop} with {waiting} asked or on their way, {from:?}: {} stand elsewhere {other:?}",
            other.len()
        );
        assert!(waiting > 0, "somebody still is");
        assert!(
            other.is_empty(),
            "stopped in tick {stop}, checkpoints {kept}"
        );
    }
}

/// The listener in its corner, refused at the world's first start and on its way back round it, on the ground `stand` has.
fn corner_on(store: Mem, checkpoints: Option<std::path::PathBuf>, stand: Stand) -> Run {
    let scene = Scene {
        who: in_corner().to_vec(),
        stand,
        first: |b| {
            let _ = b.step_out_blocked(w1(), off(-1_500, 1_111), &way_in());
        },
    };
    kept_on(store, checkpoints, scene)
}

/// Where `who` was after tick `after`, each place once, in order.
fn places_after(store: &Mem, who: Id, after: u64) -> Vec<Vec3> {
    let bytes = store.0.lock().unwrap().bytes.clone();
    let mut places = Vec::new();
    for record in recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&record) {
            continue;
        }
        let part = Part::read(&record).unwrap();
        let (Some(Value::Uint(tick)), Some(Value::Array(rows))) = (
            part.rest.get(&answers::TICK),
            part.rest.get(&answers::BODIES),
        ) else {
            continue;
        };
        let rows = rows.iter().filter_map(worldd::bodies::read_row);
        places.extend(
            rows.filter(|(b, _, _)| *b == who && *tick > after)
                .map(|(_, pose, _)| pose.position),
        );
    }
    places.dedup();
    places
}

/// #12038: a Soul on its way back round a corner as the world stops, by a kill and with checkpoints: after the next start
/// it goes on round it, over the very places it goes over when the world never stops, never straight to the end. Where a
/// wall has come to stand across the rest of its way meanwhile it stays where it is.
#[test]
fn i12038_who_was_on_its_way_round_a_corner_goes_on_round_it_after_a_start() {
    let as_it_was = |who: &[(Id, Vec3)]| cornered_by(&CORNER, who);
    let walled = |who: &[(Id, Vec3)]| {
        let [a, b, c] = CORNER;
        cornered_by(&[a, b, c, [622, 1_600, 172, 50]], who)
    };
    let run = corner_on(Mem::with(Vec::new()), None, as_it_was);
    run_to(&run, 200);
    let asks = asks_by_tick(&run.store);
    let round = |a: &sim::unstick::Asks| a.values().any(|a| a.way.len() > 1);
    let before: Vec<u64> = (0..200)
        .filter(|&t| round(&asks_at(&run.store, t)))
        .collect();
    let whole = run.store.clone();
    run.stop();
    println!(
        "#12038 before the corner in ticks {before:?}, {} changes",
        asks.len()
    );
    assert!(before.len() >= 3, "{before:?}");
    let stops = [
        before[0],
        before[before.len() / 2],
        before[before.len() - 1],
    ];
    for (stop, kept, wall) in stops
        .into_iter()
        .flat_map(|k| [(k, false, false), (k, true, false), (k, false, true)])
    {
        let dir = std::env::temp_dir().join(format!("i12038-round-{stop}-{}", std::process::id()));
        let checkpoints = kept.then(|| dir.clone());
        let run = corner_on(Mem::with(Vec::new()), checkpoints.clone(), as_it_was);
        run_to(&run, stop as i64);
        let bytes = run.store.0.lock().unwrap().bytes.clone();
        let store = if kept {
            run.store.clone()
        } else {
            Mem::with(bytes)
        };
        assert!(round(&asks_at(&store, 200)), "stopped before the corner");
        let from = (stood(&store).get(&w1()).copied()).unwrap_or(in_corner()[0].1);
        run.stop();
        let again = if wall {
            corner_on(store, checkpoints, walled)
        } else {
            corner_on(store, checkpoints, as_it_was)
        };
        run_to(&again, 200);
        let mut after = places_after(&again.store, w1(), stop);
        // A start says again where everybody stands.
        if after.first() == Some(&from) {
            after.remove(0);
        }
        let end = stood(&again.store)[&w1()];
        again.stop();
        let _ = std::fs::remove_dir_all(&dir);
        println!("#12038 stopped in tick {stop}, checkpoints {kept}, a wall {wall}: {after:?}");
        if wall {
            assert_eq!(end, from, "it stays");
            continue;
        }
        assert_eq!(after, places_after(&whole, w1(), stop), "round the corner");
        assert_eq!(end, way_in()[0], "to its end");
    }
}

/// #12038: a build from before the field went on with such a log: its parts after tick 4 say nothing of who is asked, and
/// one who was on its way out of a room then has walked elsewhere since. The next start of this one moves nobody for what
/// was asked then.
#[test]
fn i12038_what_was_asked_before_an_older_build_went_on_is_forgotten() {
    let run = crowd_on(Mem::with(Vec::new()), None);
    run_to(&run, 4);
    let asks = asks_at(&run.store, 4);
    let ((who, _), _) = (asks.iter())
        .find(|(_, a)| !a.way.is_empty())
        .expect("one on its way");
    let away = Vec3::new(circle_at().x + 6_000_000, 0, circle_at().z);
    let walk = intent_bytes(*who, 1, "eden:walk", Some(ground()), point(away));
    let walk = arrive(&run, 200, walk);
    run_to(&run, 600);
    assert_eq!(ended(&walk).1, Ok(()));
    let bytes = run.store.0.lock().unwrap().bytes.clone();
    let stands = stood(&run.store);
    run.stop();
    let (mut log, _) = sim::log::Log::open(Mem::with(Vec::new()), 1).unwrap();
    for record in recover(&bytes).unwrap().records {
        let mut v = decode(&record).unwrap().value;
        if !sim::recorder::is_input(&record)
            && let Value::Map(m) = &mut v
            && matches!(m.get(&answers::TICK), Some(Value::Uint(t)) if *t > 4)
        {
            m.remove(&9);
        }
        log.append(encode(&v).unwrap()).unwrap();
    }
    let store = log.close();
    assert_eq!(asks_at(&store, 600), asks, "as they were in tick 4");
    let again = crowd_on(store, None);
    run_to(&again, 1_000);
    let at = stood(&again.store);
    again.stop();
    assert_eq!(at, stands, "nobody moves");
}

#[test]
fn i9248_a_walk_that_arrived_steps_apart_and_where_no_place_is_free_says_who_is_there() {
    // In the open, by one other: apart, and still within its role's reach of the thing.
    let near = [(w1(), off(0, 0)), (w2(), off(276, 0))];
    let mut b = standing(town(), &near, &[]).expect("they stand");
    let about = Some((off(0, 500), 3_000_000));
    assert_eq!(b.stand_apart(w1(), about), Rest::Stepping);
    walk_out(&mut b);
    let (p, q) = (place(&b, w1()), place(&b, w2()));
    println!("#9248 stands {} um from the other", apart(p, q));
    assert!(apart(p, q) >= ROOM - 1_000);
    assert!(apart(p, off(0, 500)) <= 3_000_000);
    assert_eq!(b.stand_apart(w1(), about), Rest::Room, "and stays");
    // In the corner, with no more than 0.6 m allowed: nowhere, and it is told by whom.
    let mut b = cornered();
    let about = Some((off(24, 1_111), 600_000));
    assert_eq!(
        b.stand_apart(w1(), about),
        Rest::Crowded(vec![w2(), id(60)])
    );
    // Nor anywhere within that of the point: who fills it, the nearest to the point first.
    let who = b.full_about(w1(), (off(24, 1_111), 600_000));
    assert_eq!(who, Some(vec![w2(), id(60)]));
}

/// A Soul comes to a table with three others close about that side of it. No straight step has room, and the far side of
/// the table is free: the ground about it is not full.
#[test]
fn i9248_a_crowd_on_one_side_of_a_thing_does_not_fill_the_ground_about_it() {
    let who = [
        (w1(), off(720, 0)),
        (w2(), off(850, 480)),
        (id(60), off(850, -480)),
        (id(61), off(1_300, 0)),
    ];
    let table = town_walled(corner(), &[[0, 0, 350, 350]]);
    let mut b = standing(table, &who, &[]).expect("they stand");
    let about = (corner(), 1_500_000);
    let how = b.stand_apart(w1(), Some(about));
    assert!(matches!(how, Rest::Crowded(_)), "no step: {how:?}");
    assert_eq!(b.full_about(w1(), about), None, "the far side is free");
}

/// Three who arrive on one another in one tick are each sent to a place of its own: nobody to where another goes.
#[test]
fn i9248_three_stepped_apart_in_one_tick_never_go_to_one_point() {
    let who = [
        (w1(), off(0, 0)),
        (w2(), off(276, 0)),
        (id(60), off(138, 239)),
    ];
    let about = Some((off(138, 500), 3_000_000));
    let mut b = standing(town(), &who, &[]).expect("they stand");
    let how = who.map(|(w, _)| b.stand_apart(w, about));
    let to = who.map(|(w, p)| b.runner.controller.lands_at(w).map_or(p, |(_, p)| p));
    println!("#9248 three in one tick: {how:?}, to {to:?}");
    for (k, l) in [(0, 1), (0, 2), (1, 2)] {
        assert!(apart(to[k], to[l]) >= ROOM - 1_000, "{k} and {l}: {to:?}");
    }
    for (w, _) in who {
        walk_out(&mut b);
        assert!(!b.runner.controller.carried(w));
    }
    let at: BTreeMap<_, _> = who.map(|(w, _)| (w, place(&b, w))).into();
    let least = nearest(&at, &who.map(|(w, _)| w));
    println!("#9248 they stand at {at:?}: the nearest two {least} um");
    assert!(least >= ROOM - 1_000, "{least} um");
}

/// A thing with no places of its own, its members within 3 m of it.
fn gathering() -> Json {
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    let entry = parse(
        r#"{ "format": "souls-entry/1", "kind": "test:circle", "owner": "thing",
      "links": { "member": { "n": 2, "from": "body", "most": 5, "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [300, 100, 300] },
      "roles": { "member": { "need": "optional", "places": { "in": "here", "within_mm": 3000 } } },
      "forms": { "join_in": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
          "effects": [{ "change": "link", "link": "member", "from": "actor", "event": "joined" }] } } }"#,
    )
    .unwrap();
    for (kind, e) in &mut all {
        if kind == CIRCLE {
            *e = entry.clone();
        }
    }
    Json::Obj(all)
}

/// Four Souls 12 m east of the thing, a metre apart.
fn guests() -> [(Id, Vec3); 4] {
    let p = circle_at();
    [w1(), w2(), id(60), id(61)]
        .into_iter()
        .enumerate()
        .map(|(k, b)| {
            let dz = 1_000_000 * k as i64 - 1_500_000;
            (b, Vec3::new(p.x + 12_000_000, 0, p.z + dz))
        })
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

#[test]
fn i9248_souls_that_join_a_thing_with_no_places_of_its_own_stand_apart_about_it() {
    let mut built = vec![
        create(ground(), OPEN_GROUND, zone_place(), Vec3::ZERO),
        create(circle(), CIRCLE, ground(), circle_at()),
    ];
    for (b, p) in guests() {
        built.push(create(b, WALKER, ground(), p));
    }
    let initial = world_of(zone_place(), built);
    let run = lockstep_kinds(
        initial.frozen(),
        || standing(town(), &guests(), &[]),
        Mem::with(Vec::new()),
        gathering(),
    );
    let answers: Vec<_> = guests()
        .into_iter()
        .map(|(b, _)| {
            let join = intent_bytes(b, 1, "test:join_in", Some(circle()), BTreeMap::new());
            arrive(&run, 1, join)
        })
        .collect();
    run_to(&run, 900);
    let how: Vec<_> = answers.iter().map(ended).collect();
    let at = stood(&run.store);
    let r = run.replay_on(initial);
    run.stop();
    println!("#9248 joined: {how:?}; they stand at {at:?}");
    for (_, how, words) in &how {
        assert_eq!(*how, Ok(()), "{words}");
    }
    let who = guests().map(|(b, _)| b);
    let members = r
        .tree()
        .links_at(circle())
        .iter()
        .filter(|e| r.tree().ty(e).as_str().ends_with("member"))
        .count();
    assert_eq!(members, 4, "each is a member");
    let least = nearest(&at, &who);
    println!("#9248 the nearest two {least} um");
    assert!(least >= ROOM - 1_000, "{least} um");
    for b in who {
        assert!(apart(at[&b], circle_at()) <= 3_000_000 + ROOM);
        // Each faces the thing.
        let node = r.tree().node(r.tree().handle(b).unwrap()).unwrap();
        let q = node.place().expect("it stands somewhere").orientation;
        let want = sim::controller::facing_toward(at[&b], circle_at()).unwrap();
        let ahead = |q: Quat| q.rotate(Vec3::new(0, 0, 1_000_000)).unwrap();
        let off = apart(ahead(q), ahead(want));
        assert!(off <= 50_000, "{b:?} faces {off} um off the thing");
    }
}

/// One layout of the closed way: who stands where (east of the pen's gap, mm; 0 in it, below 0 inside), how many of
/// them, the nearest first, are shown to their own Souls alone, whether they stay where they are when the world would step
/// them aside, whether each is held there in a place of a thing (#10423), and whether a wall closes the gap.
#[derive(Clone, Copy)]
struct Layout {
    says: &'static str,
    stand: &'static [i64],
    apart: usize,
    stay: bool,
    placed: bool,
    walled: bool,
}

const LAYOUTS: [Layout; 11] = {
    let both = Layout {
        says: "both in line",
        stand: &[0, -560],
        apart: 0,
        stay: true,
        placed: false,
        walled: false,
    };
    [
        both,
        Layout {
            says: "one, in its place",
            stand: &[0],
            placed: true,
            ..both
        },
        Layout {
            says: "one, in its place, not shown",
            stand: &[0],
            placed: true,
            apart: 1,
            ..both
        },
        Layout {
            says: "the nearer gone",
            stand: &[-560],
            ..both
        },
        Layout {
            says: "the farther gone",
            stand: &[0],
            ..both
        },
        Layout {
            says: "both gone",
            stand: &[],
            ..both
        },
        Layout {
            says: "both, the nearer not shown",
            apart: 1,
            ..both
        },
        Layout {
            says: "neither shown",
            apart: 2,
            ..both
        },
        Layout {
            says: "both, free to be stepped aside",
            stay: false,
            ..both
        },
        Layout {
            says: "a wall in the gap, nobody",
            stand: &[],
            walled: true,
            ..both
        },
        Layout {
            says: "a wall in the gap, two before it",
            stand: &[1_060, 500],
            walled: true,
            ..both
        },
    ]
};

/// The layout the next world is made in (a world's bodies are made by a function that takes nothing).
static LAYOUT: std::sync::Mutex<Layout> = std::sync::Mutex::new(LAYOUTS[0]);
/// Held by the one test that makes its worlds in layouts at a time.
static IN_LAYOUTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Who stands in `l`, the nearest to the asker first.
fn standers(l: &Layout) -> Vec<(Id, Vec3)> {
    let at = |mm: i64| Vec3::new(sofa_at().x + 2_500_000 + mm * 1000, 0, sofa_at().z);
    l.stand
        .iter()
        .zip([id(60), id(61)])
        .map(|(mm, who)| (who, at(*mm)))
        .collect()
}

fn off_way() -> Vec3 {
    Vec3::new(at1().x + 6_000_000, 0, at1().z + 6_000_000)
}

/// The pen in the layout set; the test world's second walker stands far off.
fn pen_as_set() -> Result<Bodies, replica::effects::Refusal> {
    let l = *LAYOUT.lock().unwrap();
    let mut walls = PEN.to_vec();
    if l.walled {
        walls.push([2_500, 0, 50, 450]);
    }
    let (town, ground) = town_walled(sofa_at(), &walls);
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let more: Vec<_> = standers(&l)
        .into_iter()
        .map(|(b, p)| town.surfaces[&ground].place(b, frame, p, Quat::IDENTITY))
        .collect::<Result<_, _>>()?;
    let mut b = bodies_on(town, ground, [(ground, at1()), (ground, off_way())])?;
    for mut p in more {
        if l.placed {
            p.pose.support = Support::Slot;
        }
        b.add_body(humanoid(), p)?;
    }
    if l.stay {
        b.runner
            .staying
            .extend(standers(&l).iter().map(|(b, _)| *b));
    }
    Ok(b)
}

fn world_as(l: &Layout) -> Replica {
    let mut changes = built();
    let at = Vec3::new(sofa_at().x + 500_000, 0, sofa_at().z - 1_000_000);
    changes.push(create(pen_rack(), RACK, ground(), at));
    for (k, (who, p)) in standers(l).into_iter().enumerate() {
        let mut made = create(who, WALKER, ground(), p);
        if let Change::Create { audience, .. } = &mut made.1
            && k < l.apart
        {
            *audience = Audience::Of(who);
        }
        changes.push(made);
    }
    world_of(zone_place(), changes)
}

/// #9344: a Soul whose way into the pen is closed is told the same by every order: two acts that walk to their place (a
/// seat, and a rack rung by hand) and a walk of its own to a point inside, in every layout above. Who stands on the line
/// its walk has is named, with how far the nearest is and one next step; one it may not be told of is "somebody", at no
/// distance. It is never sent to a point past them. Behind a wall nobody is blamed. One held there in a place of a thing
/// steps aside for nobody: every order says so, and to walk to another point first (#10423).
#[test]
fn i9344_an_act_and_a_walk_are_told_the_same_of_a_closed_way() {
    let _one = IN_LAYOUTS.lock().unwrap_or_else(|e| e.into_inner());
    let inside = Vec3::new(sofa_at().x + 1_000_000, 0, sofa_at().z + 1_000_000);
    let show = replica::world_model::show;
    let mut wrong = Vec::new();
    for l in LAYOUTS {
        for (order, verb, target, p) in [
            ("act: sit", "test:sit_first", sofa(), BTreeMap::new()),
            (
                "act: ring",
                "test:ring_by_hand",
                pen_rack(),
                BTreeMap::new(),
            ),
            ("walk", "test:walk", ground(), point(inside)),
        ] {
            *LAYOUT.lock().unwrap() = l;
            let run = lockstep_on(world_as(&l), pen_as_set);
            let rx = arrive(&run, 1, intent_bytes(w1(), 1, verb, Some(target), p));
            let (again, got) = std::sync::mpsc::channel();
            let (mut over, mut tick) = (false, 1);
            while !over && tick < 2_400 {
                tick += 10;
                run_to(&run, tick);
                for f in rx.try_iter() {
                    over |= answers::progress_of(&f).is_none();
                    again.send(f).unwrap();
                }
            }
            run.stop();
            assert!(over, "{}, {order}: answered within 120 s", l.says);
            let (_, how, words) = ended(&got);
            let answer = how.as_ref().map_or_else(Clone::clone, |()| "done".into());
            let row = format!("{}, {order}: {answer}, {} s: {words}", l.says, tick / 20);
            println!("#9344: {row}");
            let standers = standers(&l);
            let says = |k: usize| words.contains(&show(standers[k].0));
            let fine = if l.walled {
                how.is_err() && !words.contains("somebody") && (0..standers.len()).all(|k| !says(k))
            } else if how.is_ok() {
                // Nobody in the gap, or those there were stepped aside.
                l.stand.first() != Some(&0) || !l.stay
            } else if l.placed {
                let who = if l.apart == 0 {
                    show(standers[0].0)
                } else {
                    "somebody".into()
                };
                let next = "next: walk to another point first, then send this again";
                words.contains(&format!("{who} is in the way, in its place there; {next}"))
            } else {
                l.stand.first() == Some(&0)
                    && words.contains(" in the way")
                    && words.contains("; next: ")
                    && !words.contains("stand at")
                    && (0..l.apart).all(|k| !says(k))
                    && (l.apart == 0 && says(0) && words.contains(" m away")
                        || l.apart > 0 && words.contains("somebody") && !words.contains(" m away"))
            };
            if !fine {
                wrong.push(row);
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// #9344: a walk whose own time limit ends it while it walks freely says what it always said, whoever is within a metre
/// ahead on its line: one who stands there, or one who walks ahead of it, and shown to it or not. Only a walk that stood
/// still says who closed its way.
#[test]
fn i9344_a_walk_cut_short_while_it_walks_blames_nobody() {
    let _one = IN_LAYOUTS.lock().unwrap_or_else(|e| e.into_inner());
    // Through the pen's gap to a point inside.
    let inside = Vec3::new(sofa_at().x + 1_900_000, 0, sofa_at().z);
    for (says, stand, limit, ahead) in [
        ("one walks ahead", &[1_950][..], 1_200_000, true),
        ("one stands ahead", &[700][..], 900_000, false),
    ] {
        for hidden in [0, 1] {
            let l = Layout {
                says,
                stand,
                apart: hidden,
                stay: !ahead,
                placed: false,
                walled: false,
            };
            *LAYOUT.lock().unwrap() = l;
            let run = lockstep_on(world_as(&l), pen_as_set);
            let first = standers(&l)[0].0;
            let until = 50_000 + limit;
            let walk = super::crowd_5605::intent_until(w1(), 1, point(inside), until);
            let rx = arrive(&run, 1, walk);
            // The one ahead sets off on the same way when the other has nearly come up to it.
            let on = ahead.then(|| {
                let walk = intent_bytes(first, 1, "test:walk", Some(ground()), point(inside));
                arrive(&run, 12, walk)
            });
            // Where both are as the walk ends, before the one ahead walks on.
            run_to(&run, until / 50_000 + 1);
            let at = stood(&run.store);
            run_to(&run, until / 50_000 + 3);
            let (_, how, words) = ended(&rx);
            run.stop();
            drop(on);
            let was = standers(&l)[0].1;
            let one = at.get(&first).copied().unwrap_or(was);
            assert_eq!(apart(one, was) > 500_000, ahead, "{says}: it has walked");
            let far = apart(at[&w1()], one);
            println!("#9344: {says}, hidden {hidden}: {how:?}, {far} um from it: {words}");
            assert_eq!(how, Err(answers::TIMED_OUT.to_owned()), "{says}: {words}");
            assert!(far < 1_000_000, "{says}: within a metre: {far}");
            assert_eq!(words, answers::TIMED_OUT_NEXT, "{says}, hidden {hidden}");
        }
    }
}
