//! #8860: a thing is taken only from where an arm of the body reaches it, from its shoulder, height included (the
//! rule of a hand's place, `sim::slots::hand_places::from_shoulder`). Before, a body within 1.5 m of a thing across
//! the ground (and half the thing's size) took it from where it stood, at any height: from 966 mm off a hold 795 mm
//! up, which no arm reaches, the thing leapt into the hand (#8856).
//!
//! Each scene is served, a Soul asking the thing's own bare `take`, for bodies 1.75 m, 1.5 m and 1.4 m tall:
//!
//! - on a table, on the floor and 1.6 m up: the Soul steps closer first, and takes from within its arm;
//! - in the middle of a top 1.6 m square, which no place to stand reaches: taken as before, from as near as the walk
//!   comes, and counted (the count is a gauge of the process, checked in `worldd`'s `measures`);
//! - from a seat: a seated body takes what its arm reaches from the seat and rises for what it does not; a lying body
//!   always rises;
//! - from a standing place: the body is measured as standing there, so it steps out for a thing on the floor and
//!   stays for a hold overhead;
//! - seated on a thing that moves, which only that thing's forms take it out of: taken as before (the arm is not
//!   measured, so no walk is asked of legs the seat holds); out of reach of the seat, refused `out-of-reach` with a
//!   rider's next step (get off), never a walk (#8915);
//! - kept off the place that reaches by a ring of bodies, inside the old 1.5 m: refused `out-of-reach`, with that
//!   place as the next step, and nothing taken.
//!
//! `cargo test -p worldd --test acts arm_reach -- --nocapture`.
use super::*;

use replica::kinds::sizes::Build;
use sim::slots::hand_places::{ARM, from_shoulder};

/// A thing with no grip, held at its place: its hold is at the height it lies at.
const COIN: &str = r#"{ "format": "souls-entry/1", "kind": "test:coin", "owner": "thing",
  "geometry": { "bounds_mm": [60, 10, 60] },
  "forms": { "take": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }],
    "steps": [{ "step": "take" }],
    "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }] } },
  "motion": { "how": "one_hand" }, "loose": { "ever": true } }"#;

/// The watering can's grip over its place, µm (`test:can`'s entry).
const CAN_GRIP: i64 = 305_000;

/// A place to stand in, of one body, with a `stand_in` that takes it: the body is held there standing.
const SPOT: &str = r#"{ "format": "souls-entry/1", "kind": "test:spot", "owner": "thing",
  "points": { "by": { "role": "stand", "at_mm": [0, 0, -600] } },
  "slots": { "spot": { "admits": "body", "most": 1, "at_mm": [0, 0, 0], "stand": "by" } },
  "forms": { "stand_in": { "who": "anyone", "starts": "act",
    "takes": { "place": { "type": "slot",
      "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 } } },
    "needs": [{ "need": "slot_free", "slot": { "arg": "place" } }],
    "steps": [{ "step": "walk_to", "point": { "arg": "place" } }],
    "effects": [{ "change": "reparent", "what": "actor", "into": { "arg": "place" }, "event": "took_a_place" }] } } }"#;

fn spot() -> Id {
    id(8861)
}
/// The standing place, 4 m south of the site, µm.
fn spot_at() -> Vec3 {
    Vec3::new(site().x, 0, site().z - 4_000_000)
}

/// Clear ground west of the test world's fixtures, µm.
fn site() -> Vec3 {
    Vec3::new(-54_000_000, 0, 40_000_000)
}
fn thing() -> Id {
    id(8860)
}
/// How far a hand of a body of this build reaches from its shoulder, µm: the standard body's, by its height.
fn arm(build: Build) -> i64 {
    ARM * build.height_mm / Build::STANDARD.height_mm
}
fn tall(height_mm: i64) -> Build {
    Build {
        height_mm,
        ..Build::STANDARD
    }
}
/// The three bodies: 1.75 m, 1.5 m and 1.4 m tall.
const HEIGHTS: [i64; 3] = [1_750, 1_500, 1_400];

/// Where a scene's thing is.
#[derive(Clone, Copy, Debug)]
enum On {
    /// On the open ground at this point (its height above the ground included).
    Ground(Vec3),
    /// In the middle of the top of a table at the site: half its width and depth and its top's height, mm.
    Table([i64; 3]),
}

/// One scene: the thing's entry (the can, held by its grip 305 mm up, or the coin, held at its place), where it is,
/// where the two walkers stand, and how tall the first is, mm.
#[derive(Clone, Copy, Debug)]
struct Scene {
    coin: bool,
    on: On,
    from: (Vec3, Vec3),
    height_mm: i64,
}

impl Scene {
    /// The point the thing is held by, on the ground's plan with its height, µm.
    fn hold(&self) -> Vec3 {
        let grip = if self.coin { 0 } else { CAN_GRIP };
        match self.on {
            On::Ground(p) => Vec3::new(p.x, p.y + grip, p.z),
            On::Table([_, _, top]) => Vec3::new(site().x, top * 1000 + grip, site().z),
        }
    }
    /// The old limit across the ground: half the thing's size and 1.5 m.
    fn old_reach(&self) -> i64 {
        1_500_000 + if self.coin { 30_000 } else { 380_000 }
    }
}

/// The test world's town, with the scene's table on its open ground: one box under its top, as a table's walk boxes
/// block.
fn hall(on: On) -> (Town, BTreeMap<String, Id>) {
    let On::Table([hx, hz, top]) = on else {
        return town_named();
    };
    let mut facts = parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(all) = &mut facts else {
        panic!("facts")
    };
    let p = site();
    let at = format!("[{}, 0, {}, 0]", p.x / 1000, p.z / 1000);
    let kind = format!(
        r#"{{"ref": "core-table@1", "hash": "{}", "name": "core:table", "form": "point", "layer": "solid",
            "door": false, "mesh": false, "slots": 0}}"#,
        "ab".repeat(32)
    );
    let table = format!(
        r#"{{"id": "table", "def": "core-table@1", "ref": "core-table@1", "parent": null, "pose": {at}, "world": {at},
            "scale_ppm": 1000000, "name": "table", "solids": [[0, 0, {hx}, {hz}, 0, 0, {top}, 0, 0]]}}"#
    );
    for (k, v) in all.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(parse(&kind).unwrap()),
            ("things", Json::Arr(a)) => a.push(parse(&table).unwrap()),
            _ => {}
        }
    }
    town_from(&facts.to_json())
}

/// The world as built: the two walkers, the sofa, the scene's table as the town has it, and the thing.
fn made(s: Scene) -> Replica {
    let int =
        |n: i64| u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint);
    let nodes = hall(s.on).1;
    let g = nodes["ground"];
    let mut all = vec![
        create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
        create(w1(), WALKER, g, s.from.0),
        create(w2(), WALKER, g, s.from.1),
        create(sofa(), SOFA, g, sofa_at()),
        borrowing(create(spot(), CIRCLE, g, spot_at()), "test:spot", &[]),
    ];
    let (host, at) = match s.on {
        On::Ground(p) => (g, p),
        On::Table([hx, hz, top]) => {
            let table = nodes["table"];
            let (on, mut table_made) = create(table, WALLS, g, site());
            if let Change::Create { fields, .. } = &mut table_made {
                let row = Value::Array([0, 0, hx, hz, 0, 0, top].map(int).to_vec());
                fields.insert(sim::ground::scene::F_SOLIDS, Value::Array(vec![row]));
            }
            all.push((on, table_made));
            (table, Vec3::new(0, top * 1000, 0))
        }
    };
    let lies = create(thing(), CAN, host, at);
    all.push(if s.coin {
        borrowing(lies, "test:coin", &[])
    } else {
        lies
    });
    world_of(zone_place(), all)
}

/// The scene's bodies: the first walker of the scene's height, the second a standard one, and the sofa's seats.
fn walkers(s: Scene) -> Result<Bodies, replica::effects::Refusal> {
    let (town, nodes) = hall(s.on);
    let ground = nodes["ground"];
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let on = |who: Id, p: Vec3| town.surfaces[&ground].place(who, frame, p, Quat::IDENTITY);
    let (p1, p2) = (on(w1(), s.from.0)?, on(w2(), s.from.1)?);
    let mut b = Bodies::new(town, 50_000)?;
    b.add_body_built(humanoid(), p1, tall(s.height_mm))?;
    b.add_body(humanoid(), p2)?;
    for p in sofa_places(ground) {
        b.add_place(p)?;
    }
    b.add_place(sim::slots::PlaceAt {
        thing: spot(),
        place: replica::moves::Place {
            slot: 1,
            height: 0,
            stand: [0, -600_000],
        },
        point: spot_at(),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })?;
    Ok(b)
}

/// What a take in a scene came to: the answer and its words, where the first walker stood before and after, what
/// holds the thing, and what the walker is in.
#[derive(Debug)]
struct Taken {
    got: Result<(), String>,
    words: String,
    before: Vec3,
    after: Vec3,
    holder: Option<Id>,
    seat: Option<Id>,
}

impl Taken {
    /// How far the shoulder of the scene's body, where it ended, is from the hold, and its arm, µm.
    fn shoulder(&self, s: &Scene) -> (i64, i64) {
        let build = tall(s.height_mm);
        (from_shoulder(self.after, s.hold(), build), arm(build))
    }
}

fn across(p: Vec3, q: Vec3) -> i64 {
    (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt() as i64
}

/// The scene served on a thread of its own (the helpers count an act's one progress answer by thread): the first
/// walker's Soul does `first`, then asks for the take.
fn take(s: Scene, tag: &str, first: fn(&mut Client)) -> Taken {
    let tag = format!("i8860-{tag}-{}", s.height_mm);
    std::thread::scope(|scope| {
        scope
            .spawn(move || {
                let mut cfg = Config::new(LINEAGE, 1);
                cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| walkers(s)));
                cfg.engine = Some((tree_rules(), Vec::new()));
                let mut kinds = entries();
                if let Json::Obj(o) = &mut kinds {
                    o.push(("test:coin".to_owned(), parse(COIN).unwrap()));
                    o.push(("test:spot".to_owned(), parse(SPOT).unwrap()));
                }
                let (run, mut a, _) = serve_world(&tag, made(s), kinds, cfg, Mem::with(Vec::new()));
                first(&mut a);
                let before = at(&run.replay_on(made(s)), w1());
                let got = a
                    .act("test:take", Some(thing()), BTreeMap::new())
                    .map(|_| ());
                let words = a.detail().unwrap_or_default();
                stands_still(&run);
                let r = run.replay_on(made(s));
                run.stop();
                let taken = Taken {
                    got,
                    words,
                    before,
                    after: at(&r, w1()),
                    holder: parent(&r, thing()).0,
                    seat: parent(&r, w1()).0,
                };
                println!("#8860 {tag}: {taken:?}");
                taken
            })
            .join()
            .expect("the scene's thread")
    })
}

/// Waits until the log has the first walker standing still: its last motion record there has no speed. The answer
/// to a take is sent in the tick the walk ends and the hand takes; the body's stop is written after it, and until
/// then the log has the last keyframe of the walk (one every 200 ms), up to four ticks short of where the body
/// took. A place read before the stop is not where the take was made.
fn stands_still(run: &Run) {
    let still = || {
        let log = run.store.0.lock().unwrap().bytes.clone();
        let mut speed = Vec3::ZERO;
        for rec in recover(&log).unwrap().records {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            for e in Part::read(&rec).unwrap().effects {
                let Body::Changes(cs) = &e.body else { continue };
                for c in cs {
                    if let Change::Motion(h) = &c.change
                        && h.node == w1()
                    {
                        speed = h.linear;
                    }
                }
            }
        }
        speed == Vec3::ZERO
    };
    // 250 looks 20 ms apart.
    for _ in 0..250 {
        if still() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the first walker's stop is in the log within 5 s of the answer");
}

fn nothing(_: &mut Client) {}

/// The walkers `off` µm west of the site and 15 m east of it.
fn west(off: i64) -> (Vec3, Vec3) {
    let p = site();
    (
        Vec3::new(p.x - off, 0, p.z),
        Vec3::new(p.x + 15_000_000, 0, p.z),
    )
}

/// The Soul, standing inside the old limit and outside its arm, steps closer and takes from within its arm.
fn steps_closer(s: Scene, tag: &str) {
    let t = take(s, tag, nothing);
    let hold = s.hold();
    assert!(
        across(t.before, hold) <= s.old_reach(),
        "{tag}: it stood inside the old limit: {t:?}"
    );
    assert_eq!(t.got, Ok(()), "{tag}: {}", t.words);
    assert_eq!(t.holder, Some(w1()), "{tag}: in the hand");
    assert!(
        across(t.after, hold) + 100_000 < across(t.before, hold),
        "{tag}: it stepped closer: {t:?}"
    );
    let (gap, arm) = t.shoulder(&s);
    assert!(
        gap <= arm,
        "{tag}: taken from {gap} µm, shoulder to hold; its arm reaches {arm} µm"
    );
}

/// The scene of #8856: a can on a table, its grip 795 mm up, the Soul 966 mm from it and standing still.
#[test]
fn i8860_on_a_table_966_mm_off_the_soul_steps_closer_and_takes_within_its_arm() {
    for height_mm in HEIGHTS {
        let s = Scene {
            coin: false,
            on: On::Table([300, 300, 490]),
            from: west(966_000),
            height_mm,
        };
        assert_eq!(s.hold().y, 795_000);
        steps_closer(s, "table");
    }
}

/// A coin on the floor 1.2 m off: taken from within the crouched reach (642 mm for the standard body, 514 mm for one
/// 1.4 m tall, whose walk aims no further short of the coin than it reaches).
#[test]
fn i8860_on_the_floor_the_soul_comes_within_its_crouched_reach() {
    for height_mm in HEIGHTS {
        let s = Scene {
            coin: true,
            on: On::Ground(site()),
            from: west(1_200_000),
            height_mm,
        };
        steps_closer(s, "floor");
    }
}

/// A coin 1.6 m up (a shelf's height), the Soul 1.3 m off.
#[test]
fn i8860_a_hold_1600_mm_up_is_taken_from_within_the_arm() {
    for height_mm in HEIGHTS {
        let p = site();
        let s = Scene {
            coin: true,
            on: On::Ground(Vec3::new(p.x, 1_600_000, p.z)),
            from: west(1_300_000),
            height_mm,
        };
        steps_closer(s, "shelf");
    }
}

/// The middle of a top 1.6 m square: no place a body stands reaches it. The take is done as before, from as near as
/// the walk comes, inside the old limit: nothing became untakeable.
#[test]
fn i8860_the_middle_of_a_wide_top_is_taken_as_before() {
    for height_mm in HEIGHTS {
        let s = Scene {
            coin: false,
            on: On::Table([800, 800, 490]),
            from: west(1_300_000),
            height_mm,
        };
        let t = take(s, "wide", nothing);
        assert_eq!(t.got, Ok(()), "{}", t.words);
        assert_eq!(t.holder, Some(w1()), "in the hand");
        let (gap, arm) = t.shoulder(&s);
        assert!(gap > arm, "no place reaches it: {gap} µm, arm {arm} µm");
        assert!(across(t.after, s.hold()) <= s.old_reach(), "{t:?}");
    }
}

/// The sofa's first seat's point on the ground's plan, µm.
fn seat() -> Vec3 {
    Vec3::new(sofa_at().x - 500_000, 0, sofa_at().z + 100_000)
}

/// A can `off` µm before the first seat, its grip 805 mm up, in a seated body's span (800 to 1,050 mm for the
/// standard body on a seat 450 mm up); the first walker starts by the sofa.
fn by_the_seat(off: i64) -> Scene {
    let p = seat();
    Scene {
        coin: false,
        on: On::Ground(Vec3::new(p.x, 500_000, p.z + off)),
        from: (
            Vec3::new(p.x, 0, p.z + 3_000_000),
            Vec3::new(p.x + 15_000_000, 0, p.z),
        ),
        height_mm: 1_750,
    }
}

fn sits(a: &mut Client) {
    a.act("test:sit_first", Some(sofa()), BTreeMap::new())
        .expect("seated on the sofa's first seat");
}

fn lies_down(a: &mut Client) {
    a.act("test:stretch_out", Some(sofa()), BTreeMap::new())
        .expect("lying on the sofa");
}

/// A can 700 mm before the seat is within the seated arm: taken from the seat, nobody rises.
#[test]
fn i8860_a_seated_soul_takes_what_its_arm_reaches_from_the_seat() {
    let t = take(by_the_seat(700_000), "seated-near", sits);
    assert_eq!(t.got, Ok(()), "{}", t.words);
    assert_eq!(t.holder, Some(w1()), "in the hand");
    assert_eq!(t.seat, Some(sofa()), "still seated");
}

/// A can 1.3 m before the seat is beyond the seated arm (and was inside the old 1.5 m, taken from the seat with a
/// leap): the Soul rises, and takes it standing, from within its arm.
#[test]
fn i8860_a_seated_soul_rises_for_what_its_arm_does_not_reach() {
    let s = by_the_seat(1_300_000);
    let t = take(s, "seated-far", sits);
    assert_eq!(t.got, Ok(()), "{}", t.words);
    assert_eq!(t.holder, Some(w1()), "in the hand");
    assert_ne!(t.seat, Some(sofa()), "risen from the seat");
    let (gap, arm) = t.shoulder(&s);
    assert!(gap <= arm, "taken from {gap} µm; its arm reaches {arm} µm");
}

/// A lying Soul always rises to take, also what lies within an arm of where it lies.
#[test]
fn i8860_a_lying_soul_rises_to_take() {
    let s = by_the_seat(700_000);
    let t = take(s, "lying", lies_down);
    assert_eq!(t.got, Ok(()), "{}", t.words);
    assert_eq!(t.holder, Some(w1()), "in the hand");
    assert_ne!(t.seat, Some(sofa()), "risen");
    let (gap, arm) = t.shoulder(&s);
    assert!(gap <= arm, "taken from {gap} µm; its arm reaches {arm} µm");
}

/// A coin `at` from the standing place (its height included); the first walker starts 2 m south of the place.
fn by_the_spot(at: Vec3) -> Scene {
    let p = spot_at();
    Scene {
        coin: true,
        on: On::Ground(Vec3::new(p.x + at.x, at.y, p.z + at.z)),
        from: (
            Vec3::new(p.x, 0, p.z - 2_000_000),
            Vec3::new(p.x + 15_000_000, 0, p.z),
        ),
        height_mm: 1_750,
    }
}

fn stands_in(a: &mut Client) {
    let place = Value::Array(vec![Value::Array(vec![
        Value::Bytes(b"place".to_vec()),
        Value::Bytes(b"spot".to_vec()),
    ])]);
    a.act("test:stand_in", Some(spot()), p(&[(1, place)]))
        .expect("standing in the place");
}

/// A body held in a standing place is measured as it stands. A coin on the floor 750 mm off is beyond a standing
/// body's crouched reach (642 mm across the floor); a seated span would count it reached, from 883 mm. The Soul
/// steps out of the place and takes it from within its arm.
#[test]
fn i8860_a_soul_in_a_standing_place_steps_out_for_a_thing_on_the_floor() {
    let s = by_the_spot(Vec3::new(750_000, 0, 0));
    let t = take(s, "standing-floor", stands_in);
    assert_eq!(t.got, Ok(()), "{}", t.words);
    assert_eq!(t.holder, Some(w1()), "in the hand");
    assert_ne!(t.seat, Some(spot()), "stepped out of the place");
    let (gap, arm) = t.shoulder(&s);
    assert!(gap <= arm, "taken from {gap} µm; its arm reaches {arm} µm");
}

/// And the other way: a coin 1.6 m up, 300 mm off, is within a standing body's arm (its shoulder reaches 1.45 m up);
/// a seated span from the floor would never reach it. The Soul takes it where it stands, still in the place.
#[test]
fn i8860_a_soul_in_a_standing_place_takes_a_hold_overhead_from_the_place() {
    let s = by_the_spot(Vec3::new(300_000, 1_600_000, 0));
    let t = take(s, "standing-high", stands_in);
    assert_eq!(t.got, Ok(()), "{}", t.words);
    assert_eq!(t.holder, Some(w1()), "in the hand");
    assert_eq!(t.seat, Some(spot()), "still in the place");
}

/// The can 1.2 m east of the lift's cabin seat at its low stop.
fn can_by_the_stop() -> Id {
    id(8862)
}

/// The test world with the can 1.2 m east of the lift's cabin seat at its low stop.
fn by_the_low_stop() -> Replica {
    by_the_lift(0)
}

/// The test world with the can 1.2 m east of the lift's cabin seat at its far stop, 4 m north of the low one.
fn by_the_far_stop() -> Replica {
    by_the_lift(4_000_000)
}

/// The test world with the can 1.2 m east of the lift's cabin seat and `north` µm north of its low stop.
fn by_the_lift(north: i64) -> Replica {
    let mut all = built();
    all.push(create(
        can_by_the_stop(),
        CAN,
        ground(),
        Vec3::new(lift_at().x + 1_200_000, 0, lift_at().z + north),
    ));
    world_of(zone_place(), all)
}

/// One intent sent at `tick` and the world run to `to`: its answer and its words, if it ended by then.
fn asked(
    run: &Run,
    sequence: u64,
    verb: &str,
    target: Id,
    tick: i64,
    to: i64,
) -> Option<(Result<Vec<u64>, String>, String)> {
    asked_by(run, (w1(), sequence), verb, target, tick, to)
}

/// [`asked`], of Soul `soul`'s body.
fn asked_by(
    run: &Run,
    (soul, sequence): (Id, u64),
    verb: &str,
    target: Id,
    tick: i64,
    to: i64,
) -> Option<(Result<Vec<u64>, String>, String)> {
    asked_with(
        run,
        (soul, sequence),
        (verb, target, BTreeMap::new()),
        tick,
        to,
    )
}

/// [`asked_by`], with parameters `params`.
fn asked_with(
    run: &Run,
    (soul, sequence): (Id, u64),
    (verb, target, params): (&str, Id, BTreeMap<u64, Value>),
    tick: i64,
    to: i64,
) -> Option<(Result<Vec<u64>, String>, String)> {
    let asked = (verb, target, params);
    ended_with(run, (soul, sequence), asked, tick, to).map(|f| (answer_in(&f).1, words_in(&f)))
}

/// [`asked_with`], the final answer's frame as it is.
fn ended_with(
    run: &Run,
    (soul, sequence): (Id, u64),
    (verb, target, params): (&str, Id, BTreeMap<u64, Value>),
    tick: i64,
    to: i64,
) -> Option<Vec<u8>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let bytes = intent_bytes(soul, sequence, verb, Some(target), params);
    run.world
        .events
        .send(answers::Event::ArrivalAt {
            tick,
            bytes,
            reply: tx,
        })
        .unwrap();
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: to, done })
        .unwrap();
    ran.recv().unwrap();
    rx.try_iter().find(|f| answers::progress_of(f).is_none())
}

/// The seconds an answer frame's next step says to wait (its field 10, `{4: seconds}`), when it states a wait (#9480).
fn wait_in(frame: &[u8]) -> Option<u64> {
    let Value::Map(m) = decode(frame).ok()?.value else {
        return None;
    };
    let Value::Map(a) = m.get(&2)? else {
        return None;
    };
    match a.get(&10)? {
        Value::Map(step) => match step.get(&4)? {
            Value::Uint(s) => Some(*s),
            _ => None,
        },
        _ => None,
    }
}

/// A Soul seated in the lift's cabin, back at its low stop after a lap, asks for a can 1.2 m from its seat: inside the old 1.5 m and
/// beyond a seated arm. A cabin's seat is left only by the lift's own form, so the body gets no rise and its legs
/// are the seat's: measured by the arm, the take asked a walk of them and ended `resource-held`. Its arm is not
/// measured there: the can is taken as before, the Soul still in its seat.
#[test]
fn i8860_a_soul_seated_on_a_thing_that_moves_takes_as_before() {
    let made = by_the_low_stop;
    let run = lockstep_on(made(), bodies);
    // Boarded by 7 s; the cabin leaves 8 s in, stands at its far stop from 12 s to 20 s, and is back at its low
    // stop from 24 s to 32 s, the Soul still in its seat.
    let boarded = asked(&run, 1, "test:board", lift(), 1, 140);
    println!("#8860 rider boards: {boarded:?}");
    assert_eq!(boarded.map(|b| b.0.map(|_| ())), Some(Ok(())), "boarded");
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 495, done })
        .unwrap();
    ran.recv().unwrap();
    let took = asked(&run, 2, "test:take", can_by_the_stop(), 500, 580);
    let r = run.replay_on(made());
    println!(
        "#8860 rider takes: {took:?}; the can's parent {:?}, the rider's {:?}",
        parent(&r, can_by_the_stop()),
        parent(&r, w1())
    );
    run.stop();
    let (answer, words) = took.expect("the take ended within 4 s");
    assert_eq!(answer.map(|_| ()), Ok(()), "{words}");
    assert_eq!(parent(&r, can_by_the_stop()).0, Some(w1()), "in the hand");
    assert_eq!(
        parent(&r, w1()),
        (Some(lift()), Some(1)),
        "still in its seat"
    );
}

/// How far out the ring stands round the can, µm: a body kept outside it is inside the old limit (the can's half
/// size and 1.5 m) and beyond its arm (864 mm across the ground to a grip 305 mm up).
const OUT: i64 = 1_000_000;
/// The bodies in the ring: 0.57 m apart, too close for a walker to pass between two.
const RING: u64 = 11;

/// The first walker where it stands, and the ring round the can 2.2 m south of it, standing still.
fn ringed_close() -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = town();
    let frame = Frame {
        node: ground,
        slot: None,
    };
    let can = south(2_200_000);
    let mut placed = vec![town.surfaces[&ground].place(w1(), frame, at1(), Quat::IDENTITY)?];
    for k in 0..RING {
        let a = std::f64::consts::TAU * k as f64 / RING as f64;
        let (dx, dz) = ((a.sin() * OUT as f64) as i64, (a.cos() * OUT as f64) as i64);
        let who = if k == 0 { w2() } else { id(100 + k) };
        let at = Vec3::new(can.x + dx, 0, can.z + dz);
        placed.push(town.surfaces[&ground].place(who, frame, at, Quat::IDENTITY)?);
    }
    let mut b = Bodies::new(town, 50_000)?;
    for p in placed {
        b.add_body(humanoid(), p)?;
    }
    Ok(b)
}

/// A refusal's words in an answer frame (its field 8).
pub(crate) fn words_in(frame: &[u8]) -> String {
    let Ok(Value::Map(m)) = decode(frame).map(|d| d.value) else {
        return String::new();
    };
    match m.get(&2) {
        Some(Value::Map(a)) => match a.get(&8) {
            Some(Value::Bytes(b)) => String::from_utf8(b.clone()).unwrap_or_default(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

/// Amendment 1: the walk ends short of the place that reaches, kept off it by a ring of bodies 1 m round the can,
/// inside the old 1.5 m. Before, the can was handed over from there, a leap of over a metre. Now the take is refused
/// `out-of-reach`, nothing is taken, and the words name the place a body of this size reaches it from, and who stands in
/// the way there (#9344): not to stand there, where the walk was just kept from.
#[test]
fn i8860_a_soul_kept_short_of_the_place_that_reaches_is_refused_with_that_place() {
    let run = lockstep_with(ringed_close);
    let (tx, rx) = std::sync::mpsc::channel();
    let bytes = intent_bytes(w1(), 1, "test:take", Some(beyond_can()), BTreeMap::new());
    run.world
        .events
        .send(answers::Event::ArrivalAt {
            tick: 1,
            bytes,
            reply: tx,
        })
        .unwrap();
    let mut ended = None;
    for tick in (20..=1400).step_by(20) {
        let (done, ran) = std::sync::mpsc::channel();
        run.world
            .events
            .send(answers::Event::RunTo { tick, done })
            .unwrap();
        ran.recv().unwrap();
        let frames: Vec<_> = rx.try_iter().collect();
        if let Some(f) = frames.iter().find(|f| answers::progress_of(f).is_none()) {
            ended = Some((tick, answer_in(f).1, words_in(f)));
            break;
        }
    }
    let r = run.replay();
    let (can, me) = (at(&r, beyond_can()), at(&r, w1()));
    println!(
        "#8860 kept short: {ended:?}; the body {} µm from the can, whose parent is {:?}",
        across(me, can),
        parent(&r, beyond_can())
    );
    run.stop();
    let (_, answer, words) = ended.expect("the take ended within 70 s");
    assert_eq!(answer, Err("out-of-reach".to_owned()), "{words}");
    assert_eq!(parent(&r, beyond_can()).0, Some(ground()), "not taken");
    assert!(
        words.contains("from the shoulder")
            && words.contains(" in the way, ")
            && words.contains("; next: ask ")
            && !words.contains("next: stand there"),
        "{words}"
    );
    let (_, rest) = words
        .split_once("a body of this size reaches it from (")
        .expect("the place named");
    let (place, _) = rest.split_once(") mm").expect("the place named");
    let (x, z) = place.split_once(", ").expect("x and z");
    let named = Vec3::new(
        x.parse::<i64>().unwrap() * 1_000,
        0,
        z.parse::<i64>().unwrap() * 1_000,
    );
    let hold = Vec3::new(can.x, CAN_GRIP, can.z);
    let reach = from_shoulder(named, hold, Build::STANDARD);
    assert!(
        reach <= arm(Build::STANDARD),
        "the place named reaches it: {reach} µm from the shoulder there"
    );
}

/// #8915: a Soul seated in the lift's cabin, at its low stop after a lap, asks for a can by the far stop, 4.2 m off:
/// out of reach of its seat. Before, the walk to it was asked of legs the seat holds, and the take ended
/// `resource-held` with no next step. Now it ends `out-of-reach`, naming the can and how far it is (#8917), with a
/// next step a rider can take (wait for a stop, or get off; no walk), and nothing moves: the can stays on the ground,
/// the Soul in its seat.
#[test]
fn i8915_a_rider_asking_for_a_thing_out_of_reach_is_told_so_with_a_rider_s_next_step() {
    let made = by_the_far_stop;
    let run = lockstep_on(made(), bodies);
    let boarded = asked(&run, 1, "test:board", lift(), 1, 140);
    assert_eq!(boarded.map(|b| b.0.map(|_| ())), Some(Ok(())), "boarded");
    // Back at its low stop from 24 s to 32 s, as in the take above.
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 495, done })
        .unwrap();
    ran.recv().unwrap();
    let took = asked(&run, 2, "test:take", can_by_the_stop(), 500, 580);
    let r = run.replay_on(made());
    println!(
        "#8915 rider asks for the can by the far stop: {took:?}; the can's parent {:?}, the rider's {:?}",
        parent(&r, can_by_the_stop()),
        parent(&r, w1())
    );
    run.stop();
    let (answer, words) = took.expect("the take ended within 4 s");
    assert_eq!(answer, Err("out-of-reach".to_owned()), "{words}");
    // #8917: measured from where the cabin has carried the rider, the can named with its distance (about 4 m north
    // and 1.2 m east of the seat, less the body's edge) and a rider's next step.
    told_from_the_ride(&words, 3_500..=4_300);
    assert_eq!(parent(&r, can_by_the_stop()).0, Some(ground()), "not taken");
    assert_eq!(
        parent(&r, w1()),
        (Some(lift()), Some(1)),
        "still in its seat"
    );
}

/// #8917: the words of a rider's `out-of-reach`: the can named, how far it is from where the body rides now (whole mm,
/// within `mm`), the reach, and a rider's next step.
fn told_from_the_ride(words: &str, mm: std::ops::RangeInclusive<i64>) {
    let can = replica::world_model::show(can_by_the_stop());
    let (gap, rest) = words.split_once(" mm to ").expect(words);
    let gap: i64 = gap.parse().expect(words);
    assert!(mm.contains(&gap), "{gap} mm, not in {mm:?}: {words}");
    assert!(
        rest.starts_with(&format!("{can} from the place the body rides in, reach ")),
        "{words}"
    );
    assert!(
        rest.ends_with(
            " mm; next: wait for a stop where it is within reach, or get off, then ask again"
        ),
        "{words}"
    );
}

/// #8917: what a rider's act at the far stop came to: its answer and words, what holds its target after, and what the
/// Soul is in.
type AtFarStop = (
    Result<(), String>,
    String,
    Option<Id>,
    (Option<Id>, Option<u64>),
);

/// #8917: a Soul seated in the lift's cabin, carried to its far stop (there from 12 s to 20 s), asks `verb` of
/// `target`: the answer and its words, what holds the target after, and what the Soul is in.
fn asked_at_the_far_stop(made: impl Fn() -> Replica, verb: &str, target: Id) -> AtFarStop {
    watched_at_the_far_stop(made, verb, target, target)
}

/// [`asked_at_the_far_stop`], reading what holds `watch` after (#8971: a thing a selector picks, not the act's own).
fn watched_at_the_far_stop(
    made: impl Fn() -> Replica,
    verb: &str,
    target: Id,
    watch: Id,
) -> AtFarStop {
    kinds_at_the_far_stop(made, verb, (target, watch), entries())
}

/// [`asked_at_the_far_stop`], reading what holds `watch` after (#8971: a thing a selector picks, not the act's own),
/// in a world whose entries are `kinds`.
fn kinds_at_the_far_stop(
    made: impl Fn() -> Replica,
    verb: &str,
    (target, watch): (Id, Id),
    kinds: Json,
) -> AtFarStop {
    let run = lockstep_kinds(made(), bodies, Mem::with(Vec::new()), kinds);
    let boarded = asked(&run, 1, "test:board", lift(), 1, 140);
    assert_eq!(boarded.map(|b| b.0.map(|_| ())), Some(Ok(())), "boarded");
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 255, done })
        .unwrap();
    ran.recv().unwrap();
    let got = asked(&run, 2, verb, target, 260, 340);
    let r = run.replay_on(made());
    let tree = r.tree();
    let held = tree.handle(watch).and_then(|h| tree.node(h)?.parent());
    let seat = parent(&r, w1());
    println!(
        "#8917 rider at the far stop, {verb}: {got:?}; the target's parent {held:?}, the rider's {seat:?}"
    );
    run.stop();
    let (answer, words) = got.expect("the act ended within 4 s");
    (answer.map(|_| ()), words, held, seat)
}

fn taken_at_the_far_stop(made: fn() -> Replica) -> AtFarStop {
    asked_at_the_far_stop(made, "test:take", can_by_the_stop())
}

/// #8917: a rider is measured from where its seat is now. At the lift's far stop, a can 1.2 m beside the cabin there
/// is taken from the seat; on main the rider was measured from its seat's low stop, 4 m away, and refused.
#[test]
fn i8917_a_rider_at_the_far_stop_takes_a_can_beside_it() {
    let (answer, words, held, seat) = taken_at_the_far_stop(by_the_far_stop);
    assert_eq!(answer, Ok(()), "{words}");
    assert_eq!(held, Some(w1()), "in the hand");
    assert_eq!(seat, (Some(lift()), Some(1)), "still in its seat");
}

/// #8917: and at the far stop a can by the low stop, about 4 m away, is refused `out-of-reach` with its distance and a
/// rider's next step; on main the rider was measured from the low stop and took it from 4 m off.
#[test]
fn i8917_a_rider_at_the_far_stop_cannot_take_a_can_by_the_low_stop() {
    let (answer, words, held, seat) = taken_at_the_far_stop(by_the_low_stop);
    assert_eq!(answer, Err("out-of-reach".to_owned()), "{words}");
    told_from_the_ride(&words, 3_500..=4_300);
    assert_eq!(held, Some(ground()), "not taken");
    assert_eq!(seat, (Some(lift()), Some(1)), "still in its seat");
}

/// #8917: a planter 700 mm east of the lift's cabin seat, `north` µm north of its low stop, beside the can's world.
fn planter_by_the_lift(north: i64) -> Replica {
    let mut all = built();
    all.push(create(
        id(8917),
        PLANTER,
        ground(),
        Vec3::new(lift_at().x + 700_000, 0, lift_at().z + north),
    ));
    world_of(zone_place(), all)
}

/// #8917: a move's own reach (a press where the body is, `from: here`, at a planter's soil: `Sight::body_on_floor`,
/// not the take's measure) from a rider is measured from where its seat is now: at the far stop, a planter beside it
/// is pressed, and one by the low stop, 4 m away, is refused `out-of-reach`. On main both were measured from the low
/// stop: the first refused, the second pressed. The refusal's next step is a rider's (wait for a stop, or get off),
/// never "rise": a rider cannot rise.
#[test]
fn i8917_a_rider_at_the_far_stop_presses_what_is_beside_it_only() {
    let (beside, words, ..) = asked_at_the_far_stop(
        || planter_by_the_lift(4_000_000),
        "test:press_here",
        id(8917),
    );
    assert_eq!(beside, Ok(()), "the planter beside the far stop: {words}");
    let (away, words, ..) =
        asked_at_the_far_stop(|| planter_by_the_lift(0), "test:press_here", id(8917));
    assert_eq!(
        away,
        Err("out-of-reach".to_owned()),
        "the planter by the low stop: {words}"
    );
    // A rider is never told to rise: it waits for a stop, or gets off, as a rider's take is told.
    assert!(
        words.ends_with(
            "; measured from the place the body rides in; next: wait for a stop where it is within reach, or get \
             off, then ask again"
        ) && !words.contains("rise"),
        "the press by the low stop: {words}"
    );
}

/// #8971: a hand-only take (`take_here`: its hand step made where the body is, no walk before it) from a rider at the
/// lift's far stop is measured at intake from where its seat is now. A can 1.2 m beside the far stop is taken; on main
/// intake measured from the low stop and refused it "walk to it first", a step a rider cannot take.
#[test]
fn i8971_a_rider_at_the_far_stop_takes_by_hand_a_can_beside_it() {
    let (answer, words, held, seat) =
        asked_at_the_far_stop(by_the_far_stop, "test:take_here", can_by_the_stop());
    assert_eq!(answer, Ok(()), "{words}");
    assert_eq!(held, Some(w1()), "in the hand");
    assert_eq!(seat, (Some(lift()), Some(1)), "still in its seat");
}

/// #8971: and a can by the low stop, about 4 m away, is refused with a rider's words: how far it is from where the
/// body rides, and wait for a stop or get off, never a walk or "from where the body stands". On main intake passed it
/// (measured from the low stop) and the hand step refused it with a standing body's words.
#[test]
fn i8971_a_rider_at_the_far_stop_is_refused_by_hand_a_can_by_the_low_stop_with_rider_words() {
    let (answer, words, held, seat) =
        asked_at_the_far_stop(by_the_low_stop, "test:take_here", can_by_the_stop());
    assert!(
        matches!(
            answer.as_ref().map_err(String::as_str),
            Err("out_of_reach" | "out-of-reach")
        ),
        "{answer:?}: {words}"
    );
    told_from_the_ride(&words, 3_500..=4_300);
    assert!(
        !words.contains("walk") && !words.contains("stands"),
        "{words}"
    );
    assert_eq!(held, Some(ground()), "not taken");
    assert_eq!(seat, (Some(lift()), Some(1)), "still in its seat");
}

/// #8971: the test world with one can 1.2 m east of the cabin seat at the far stop ([`can_by_the_stop`]), another
/// 1.2 m east of it at the low stop, and a third, the act's own ([`the_act_s_can`]), 1.6 m east of it at the far stop.
fn cans_by_both_stops() -> Replica {
    let mut all = built();
    for (can, east, north) in [
        (can_by_the_stop(), 1_200_000, 4_000_000),
        (id(8971), 1_200_000, 0),
        (the_act_s_can(), 1_600_000, 4_000_000),
    ] {
        all.push(create(
            can,
            CAN,
            ground(),
            Vec3::new(lift_at().x + east, 0, lift_at().z + north),
        ));
    }
    world_of(zone_place(), all)
}

/// #8971: the can a `take_nearest` is asked of: a selector never picks the act's own thing.
fn the_act_s_can() -> Id {
    id(8972)
}

/// #8971: a selector anchored on the rider (`take_nearest`, asked of a third can: the nearest other can here) is
/// measured from where its seat is now: at the far stop it picks the can beside the far stop, and the one by the low
/// stop stays on the ground. On main the rider was at the low stop for the selector.
#[test]
fn i8971_a_rider_s_nearest_is_by_where_its_seat_is_now() {
    let (answer, words, held, seat) = watched_at_the_far_stop(
        cans_by_both_stops,
        "test:take_nearest",
        the_act_s_can(),
        can_by_the_stop(),
    );
    assert_eq!(answer, Ok(()), "{words}");
    // The can beside the far stop is in the hand; had the selector picked the one by the low stop, this one would
    // still be on the ground.
    assert_eq!(
        held,
        Some(w1()),
        "the can beside the far stop is in the hand"
    );
    assert_eq!(seat, (Some(lift()), Some(1)), "still in its seat");
}

/// #8971: a closed locker that keeps what it holds from everyone (nobody owns it), and the can on its shelf.
fn locker() -> Id {
    id(8973)
}
fn can_in_the_locker() -> Id {
    id(8974)
}

/// #8971: the test world with the locker 1.2 m east of the cabin seat at its low stop, a can on its shelf.
fn locker_by_the_low_stop() -> Replica {
    let mut all = built();
    all.push(create(
        locker(),
        "test:locker",
        ground(),
        Vec3::new(lift_at().x + 1_200_000, 0, lift_at().z),
    ));
    let (on, mut can) = create(can_in_the_locker(), CAN, locker(), Vec3::ZERO);
    if let Change::Create { pose, .. } = &mut can {
        pose.frame.slot = Some(1);
        pose.support = Support::Slot;
    }
    all.push((on, can));
    world_of(zone_place(), all)
}

/// #8971: the test entries with the locker's.
fn with_the_locker() -> Json {
    let Json::Obj(mut kinds) = entries() else {
        unreachable!("the entries")
    };
    kinds.push((
        "test:locker".into(),
        parse(
            r#"{ "format": "souls-entry/1", "kind": "test:locker", "owner": "thing",
      "points": { "front": { "role": "stand", "at_mm": [0, 0, 900], "yaw_mdeg": 180000 } },
      "slots": { "shelf": { "admits": "thing", "most": 1, "at_mm": [0, 1000, 0], "stand": "front" } },
      "closed": { "audience": { "rule": "owner" }, "fields": [] },
      "geometry": { "bounds_mm": [1600, 1800, 1000] } }"#,
        )
        .unwrap(),
    ));
    Json::Obj(kinds)
}

/// #8971 (R43's read): a rider at the far stop asks a hand-only take of a can kept from it in a closed locker by the
/// low stop, about 4 m away. It is told nothing of where the can is: no distance, no next step that names a stop. The
/// gate is intake's earlier check (#8878): a thing kept from the Soul in a closed container is answered
/// `thing-missing`, before any reach, so the rider's words with their distance (`needs::hand_reach`) are never
/// reached for it.
#[test]
fn i8971_a_rider_is_told_no_distance_to_a_thing_kept_in_a_closed_locker() {
    let (answer, words, held, seat) = kinds_at_the_far_stop(
        locker_by_the_low_stop,
        "test:take_here",
        (can_in_the_locker(), can_in_the_locker()),
        with_the_locker(),
    );
    assert_eq!(answer, Err("thing-missing".to_owned()), "{words}");
    assert!(
        !words.contains(" mm") && !words.contains("rides in"),
        "no distance told: {words}"
    );
    assert_eq!(held, Some(locker()), "still in the locker");
    assert_eq!(seat, (Some(lift()), Some(1)), "still in its seat");
}

/// #8990: where the second walker stands, 1.2 m east of the lift's cabin seat at its far stop.
fn by_the_far_stop_on_foot() -> Vec3 {
    Vec3::new(lift_at().x + 1_200_000, 0, lift_at().z + 4_000_000)
}

/// #8990: the test world with the second walker standing by the far stop.
fn second_by_the_far_stop() -> Replica {
    let all: Vec<_> = built()
        .into_iter()
        .map(|(parent, c)| match c {
            Change::Create { node, .. } if node == w2() => {
                create(w2(), WALKER, ground(), by_the_far_stop_on_foot())
            }
            c => (parent, c),
        })
        .collect();
    world_of(zone_place(), all)
}

/// #8990: the walkers' bodies, the second standing by the far stop.
fn second_walker_by_the_far_stop() -> Result<Bodies, replica::effects::Refusal> {
    let (town, ground) = town();
    bodies_on(
        town,
        ground,
        [(ground, at1()), (ground, by_the_far_stop_on_foot())],
    )
}

/// #8990: the entries with a walker's `pick_up`: a take of the body made from where the one taking stands (`"from":
/// "here"`: no walk first), so intake asks its reach before the act starts.
fn with_a_pick_up() -> Json {
    with_a_form(
        WALKER,
        "pick_up",
        r#"{ "who": "anyone", "starts": "act", "steps": [{ "step": "take", "from": "here" }], "effects": [] }"#,
    )
}

/// The entries, `kind`'s with the form `form` as well.
fn with_a_form(kind: &str, name: &str, form: &str) -> Json {
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    let form = parse(form).unwrap();
    for (k, entry) in &mut all {
        if k.as_str() == kind
            && let Json::Obj(fields) = entry
            && let Some((_, Json::Obj(forms))) = fields.iter_mut().find(|(k, _)| k == "forms")
        {
            forms.push((name.into(), form.clone()));
        }
    }
    Json::Obj(all)
}

/// #8990: a target that is itself in a seat that runs is measured where its run has it, as the one asking is (#8971).
/// The second walker reaches for the first from the lift's far stop: out of its reach where that one starts, and within
/// it once it has ridden the cabin there, 1.2 m off. So it is refused there only for being a body (`not-a-thing`), and
/// the rider keeps its seat. Before, the rider was measured at its slot's still point, at the low stop 4 m off, and
/// refused as out of reach there too. A thing in the cabin is taken there: #9048.
#[test]
fn i8990_a_target_riding_a_seat_that_runs_is_measured_where_its_seat_is_now() {
    let run = lockstep_kinds(
        second_by_the_far_stop(),
        second_walker_by_the_far_stop,
        Mem::with(Vec::new()),
        with_a_pick_up(),
    );
    let far = asked_by(&run, (w2(), 1), "test:pick_up", w1(), 1, 10);
    let boarded = asked(&run, 1, "test:board", lift(), 11, 150);
    assert_eq!(boarded.map(|b| b.0.map(|_| ())), Some(Ok(())), "boarded");
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 255, done })
        .unwrap();
    ran.recv().unwrap();
    let before = parent(&run.replay_on(second_by_the_far_stop()), w1());
    assert_eq!(before, (Some(lift()), Some(1)), "the rider is in the cabin");
    let got = asked_by(&run, (w2(), 2), "test:pick_up", w1(), 260, 340);
    let after = parent(&run.replay_on(second_by_the_far_stop()), w1());
    run.stop();
    println!(
        "#8990 the second walker reaches for the first: {far:?}, and at the far stop {got:?}; the rider then in {after:?}"
    );
    let (answer, words) = far.expect("refused at once");
    assert_eq!(
        answer.map(|_| ()),
        Err("out_of_reach".to_owned()),
        "{words}"
    );
    let (answer, words) = got.expect("refused within 4 s");
    assert_eq!(answer.map(|_| ()), Err("not-a-thing".to_owned()), "{words}");
    assert_eq!(
        after,
        (Some(lift()), Some(1)),
        "the rider is in its own seat"
    );
}

/// Where the two walkers start for the sofa: the first before its first seat, the second a little behind.
fn by_the_sofa() -> [Vec3; 2] {
    [(-500_000, 2_000_000), (500_000, 3_000_000)]
        .map(|(x, z)| Vec3::new(sofa_at().x + x, 0, sofa_at().z + z))
}

/// A thing whose form removes the thing it is given takes no body out of the world: the first walker sits on the sofa,
/// and the second asks the sofa's `clear` for that walker. Refused `not-a-thing` before any walk, with what to do next;
/// the first keeps its seat.
#[test]
fn a_seated_body_is_no_thing_to_clear_away() {
    let made = || {
        let [first, second] = by_the_sofa();
        let all = built().into_iter().map(|(on, c)| match c {
            Change::Create { node, .. } if node == w1() => create(node, WALKER, ground(), first),
            Change::Create { node, .. } if node == w2() => create(node, WALKER, ground(), second),
            c => (on, c),
        });
        world_of(zone_place(), all.collect())
    };
    let clear = r#"{ "who": "anyone", "starts": "act", "takes": { "what": { "type": "thing" } },
      "steps": [{ "step": "walk_to", "point": "by_lamp" }],
      "effects": [{ "change": "remove", "what": { "arg": "what" }, "event": "cleared" }] }"#;
    let run = lockstep_kinds(
        made(),
        || {
            let (town, ground) = town();
            bodies_on(town, ground, by_the_sofa().map(|p| (ground, p)))
        },
        Mem::with(Vec::new()),
        with_a_form(SOFA, "clear", clear),
    );
    let sat = asked(&run, 1, "test:sit_first", sofa(), 1, 200);
    assert_eq!(sat.map(|b| b.0.map(|_| ())), Some(Ok(())), "seated");
    let what = BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"what".to_vec()),
            w1().to_value(),
        ])]),
    )]);
    let got = asked_with(&run, (w2(), 1), ("test:clear", sofa(), what), 201, 400);
    let then = run.replay_on(made());
    run.stop();
    println!("the second walker asks to clear the first away: {got:?}");
    let (answer, words) = got.expect("answered within 10 s");
    assert_eq!(answer.map(|_| ()), Err("not-a-thing".to_owned()), "{words}");
    assert!(words.contains("next: name a thing"), "{words}");
    assert_eq!(
        parent(&then, w1()),
        (Some(sofa()), Some(1)),
        "still in its seat"
    );
}

/// #9005: the can the first walker holds as it rides.
fn can_in_hand() -> Id {
    id(9005)
}

/// #9005: the test world with the second walker standing by the far stop and the first holding a can.
fn second_by_the_far_stop_a_can_in_hand() -> Replica {
    let mut all: Vec<_> = built()
        .into_iter()
        .map(|(parent, c)| match c {
            Change::Create { node, .. } if node == w2() => {
                create(w2(), WALKER, ground(), by_the_far_stop_on_foot())
            }
            c => (parent, c),
        })
        .collect();
    let (on, mut can) = create(can_in_hand(), CAN, w1(), Vec3::ZERO);
    if let Change::Create { pose, .. } = &mut can {
        pose.frame.slot = Some(1);
        pose.support = Support::Slot;
    }
    all.push((on, can));
    world_of(zone_place(), all)
}

/// #9005: a thing one level below a seat that runs (in its rider's hand) is measured where the seat's run has it, as
/// the rider is (#8990). The first walker rides the lift's cabin to its far stop with a can in hand; the second,
/// standing 1.2 m from the cabin there, asks to take the can from where it stands. The can is within its reach, so the
/// take is refused only as the can is in another's hand (`held-by-another`, naming the rider). Before, the can was
/// carried up from the cabin seat's still point at the low stop, 4 m off, and the take was refused `out-of-reach`.
#[test]
fn i9005_a_thing_in_a_riders_hand_is_measured_where_its_seat_is_now() {
    let run = lockstep_kinds(
        second_by_the_far_stop_a_can_in_hand(),
        second_walker_by_the_far_stop,
        Mem::with(Vec::new()),
        entries(),
    );
    let held = parent(
        &run.replay_on(second_by_the_far_stop_a_can_in_hand()),
        can_in_hand(),
    );
    assert_eq!(held, (Some(w1()), Some(1)), "the can in the rider's hand");
    let boarded = asked(&run, 1, "test:board", lift(), 1, 140);
    assert_eq!(boarded.map(|b| b.0.map(|_| ())), Some(Ok(())), "boarded");
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 255, done })
        .unwrap();
    ran.recv().unwrap();
    let rider = parent(&run.replay_on(second_by_the_far_stop_a_can_in_hand()), w1());
    assert_eq!(rider, (Some(lift()), Some(1)), "the rider is in the cabin");
    let got = asked_by(&run, (w2(), 1), "test:take_here", can_in_hand(), 260, 340);
    let after = parent(
        &run.replay_on(second_by_the_far_stop_a_can_in_hand()),
        can_in_hand(),
    );
    run.stop();
    println!(
        "#9005 the second walker asks for the can in the rider's hand at the far stop: {got:?}; the can then in {after:?}"
    );
    let (answer, words) = got.expect("the take ended within 4 s");
    assert_eq!(
        answer.map(|_| ()),
        Err("held-by-another".to_owned()),
        "{words}"
    );
    assert_eq!(after, (Some(w1()), Some(1)), "still in the rider's hand");
}

/// #9048: a can left in the lift's cabin seat, with nobody in it.
fn can_in_the_cabin() -> Id {
    id(9048)
}

/// #9048: the test world with the second walker standing by the far stop and a can in the cabin's seat.
fn second_by_the_far_stop_a_can_in_the_cabin() -> Replica {
    let mut all: Vec<_> = built()
        .into_iter()
        .map(|(parent, c)| match c {
            Change::Create { node, .. } if node == w2() => {
                create(w2(), WALKER, ground(), by_the_far_stop_on_foot())
            }
            c => (parent, c),
        })
        .collect();
    let (on, mut can) = create(can_in_the_cabin(), CAN, lift(), Vec3::ZERO);
    if let Change::Create { pose, .. } = &mut can {
        pose.frame.slot = Some(1);
        pose.support = Support::Slot;
    }
    all.push((on, can));
    world_of(zone_place(), all)
}

/// #9048: the test entries with the lift's cabin seat taking two: the can left in it and the first walker, whose
/// boarding sets the cabin off (a ride's run is laid when it starts).
fn with_a_cabin_for_two() -> Json {
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    let mut set = false;
    for (kind, entry) in &mut all {
        if kind.as_str() == LIFT
            && let Json::Obj(fields) = entry
            && let Some((_, Json::Obj(slots))) = fields.iter_mut().find(|(k, _)| k == "slots")
            && let Some((_, Json::Obj(cabin))) = slots.iter_mut().find(|(k, _)| k == "cabin")
            && let Some((_, most)) = cabin.iter_mut().find(|(k, _)| k == "most")
        {
            *most = Json::Int(2);
            set = true;
        }
    }
    assert!(set, "the lift's cabin seat");
    Json::Obj(all)
}

/// #9048: a thing riding in a seat that runs, held by no body (a can left in the lift's cabin seat), is walked to and
/// reached where the seat's run has it, as intake measures it (#8990). The first walker boards beside the can and the
/// cabin sets off; it is at its far stop from 12 s to 20 s. The second walker, standing 1.2 m from the seat there, asks
/// to take the can (a walk to it, then the hand step). It is taken: in the second walker's hand. Before, intake passed
/// it (measured at the far stop), but the walk went to the seat's still point at the low stop, 4 m off, and the hand
/// step's reach and arm checks measured it there: refused after intake.
#[test]
fn i9048_a_can_in_a_cabin_seat_is_taken_at_the_far_stop() {
    let made = second_by_the_far_stop_a_can_in_the_cabin;
    let run = lockstep_kinds(
        made(),
        second_walker_by_the_far_stop,
        Mem::with(Vec::new()),
        with_a_cabin_for_two(),
    );
    assert_eq!(
        parent(&run.replay_on(made()), can_in_the_cabin()),
        (Some(lift()), Some(1)),
        "the can in the cabin's seat"
    );
    let boarded = asked(&run, 1, "test:board", lift(), 1, 140);
    assert_eq!(
        boarded.map(|b| b.0.map(|_| ())),
        Some(Ok(())),
        "boarded beside the can"
    );
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 255, done })
        .unwrap();
    ran.recv().unwrap();
    let got = asked_by(&run, (w2(), 1), "test:take", can_in_the_cabin(), 260, 380);
    let after = parent(&run.replay_on(made()), can_in_the_cabin());
    // where the second walker stood to take it: by the far stop, not by the seat's still point at the low stop
    let stood = {
        let r = run.replay_on(made());
        let t = r.tree();
        t.node(t.handle(w2()).unwrap())
            .and_then(|n| n.place())
            .unwrap()
            .position
    };
    run.stop();
    println!(
        "#9048 the second walker takes the can in the cabin at the far stop: {got:?}; the can then in {after:?}"
    );
    let (answer, words) = got.expect("the take ended within 6 s");
    assert_eq!(answer.map(|_| ()), Ok(()), "{words}");
    assert_eq!(after.0, Some(w2()), "in the second walker's hand");
    let far = lift_at().z + 4_000_000;
    assert!(
        (stood.z - far).abs() <= 1_500_000,
        "taken from beside the far stop: the second walker at {stood:?}"
    );
}

/// #9049: the can that lies in the vessel.
fn can_in_the_vessel() -> Id {
    id(9049)
}

/// #9049: the test world with the vessel (300 mm east of the first walker, as built) on a course of its own: from
/// where it was placed, once, 20 m east at 5 m/s from world time 0, and standing there for good (as a punt rowed out
/// stands where it was steered). A can lies in it.
fn the_vessel_rowed_out() -> Replica {
    vessel_on_course(0)
}

/// The test world with the vessel on its course from world time 0, first standing at home for `dwell` µs, then once
/// 20 m east at 5 m/s, and a can in it.
fn vessel_on_course(dwell: i64) -> Replica {
    use replica::schedule::course::{Course, Shape, Station};
    let placed = Vec3::new(at1().x + 300_000, 0, at1().z);
    let course = Course {
        stations: vec![
            Station { at: placed, dwell },
            Station {
                at: Vec3::new(placed.x + 20_000_000, 0, placed.z),
                dwell: 0,
            },
        ],
        shape: Shape::Once,
        speed: 5_000_000,
        t0: 0,
        within: 20_000_000,
        going: Default::default(),
    };
    let mut all: Vec<_> = built()
        .into_iter()
        .map(|(parent, c)| match c {
            Change::Create {
                node,
                kind,
                pose,
                audience,
                mut fields,
            } if node == vessel() => {
                fields.insert(replica::schedule::F_COURSE, course.to_value());
                (
                    parent,
                    Change::Create {
                        node,
                        kind,
                        pose,
                        audience,
                        fields,
                    },
                )
            }
            c => (parent, c),
        })
        .collect();
    all.push(create(can_in_the_vessel(), CAN, vessel(), Vec3::ZERO));
    world_of(zone_place(), all)
}

/// #9049: a thing on a thing under way on a course of its own (a punt rowed out, a balloon aloft) is measured where
/// its course has it now, not where it was placed. The vessel, placed 300 mm from the first walker, has gone 20 m east
/// on its course; the first walker, still where it stood, asks to take the can in it from where it stands. It is 20 m
/// off: refused as beyond its reach. On main the can was measured where the vessel was placed, and taken.
#[test]
fn i9049_a_thing_on_a_vessel_under_way_is_measured_where_its_course_has_it() {
    let run = lockstep_kinds(
        the_vessel_rowed_out(),
        bodies,
        Mem::with(Vec::new()),
        entries(),
    );
    let got = asked(&run, 1, "test:take_here", can_in_the_vessel(), 100, 180);
    let after = parent(&run.replay_on(the_vessel_rowed_out()), can_in_the_vessel());
    run.stop();
    println!(
        "#9049 the first walker asks for the can in the vessel 20 m out: {got:?}; the can then in {after:?}"
    );
    let (answer, words) = got.expect("the take ended within 4 s");
    assert!(
        matches!(
            answer.as_ref().map_err(String::as_str),
            Err("out_of_reach" | "out-of-reach")
        ),
        "{answer:?}: {words}"
    );
    assert!(words.contains("beyond its reach"), "{words}");
    // #9075: its course ended away for good, so it never comes back: the next step is still to walk to it.
    assert!(words.contains("walk to it first"), "{words}");
    assert_eq!(after, (Some(vessel()), None), "still in the vessel");
}

/// #9049: the entries with the vessel given a seat and a `board` that walks to it and sits (as the lift's, with no ride
/// of its own and nothing set off): what carries its rider is the vessel's own course.
fn with_a_seat_in_the_vessel() -> Json {
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    let more = parse(
        r#"{ "points": { "low": { "role": "stand", "at_mm": [0, 0, -800], "yaw_mdeg": 0 } },
      "slots": { "cabin": { "admits": "body", "posture": "sit", "most": 1, "at_mm": [0, 450, 0], "stand": "low" } },
      "board": { "who": "anyone", "starts": "act",
        "takes": { "seat": { "type": "slot",
          "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 } } },
        "needs": [{ "need": "slot_free", "slot": { "arg": "seat" } }],
        "steps": [{ "step": "walk_to", "point": { "arg": "seat" } }, { "step": "sit", "slot": { "arg": "seat" } }],
        "effects": [{ "change": "reparent", "what": "actor", "into": { "arg": "seat" }, "event": "boarded" }] } }"#,
    )
    .unwrap();
    let Json::Obj(more) = more else {
        unreachable!("an object")
    };
    let get = |key: &str| {
        more.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    for (kind, entry) in &mut all {
        if kind.as_str() != VESSEL {
            continue;
        }
        let Json::Obj(fields) = entry else {
            unreachable!("the vessel's entry")
        };
        for (key, value) in fields.iter_mut() {
            match (key.as_str(), value) {
                ("points", Json::Obj(points)) => {
                    let Json::Obj(low) = get("points") else {
                        unreachable!("points")
                    };
                    points.extend(low);
                }
                ("forms", Json::Obj(forms)) => forms.push(("board".into(), get("board"))),
                _ => {}
            }
        }
        fields.push(("slots".into(), get("slots")));
    }
    Json::Obj(all)
}

/// #9049: the test world with the vessel on a course of its own: standing at home for 8 s of world time (the first
/// walker boards it there), then once 20 m east at 5 m/s, there for good; a can in it.
fn the_vessel_rowed_out_later() -> Replica {
    vessel_on_course(8_000_000)
}

/// #9049: the walkers' bodies, with the vessel's seat ([`with_a_seat_in_the_vessel`]) as a served world registers it.
fn walkers_and_the_vessels_seat() -> Result<Bodies, replica::effects::Refusal> {
    let mut b = bodies()?;
    let at = Vec3::new(at1().x + 300_000, 0, at1().z);
    b.add_place(sim::slots::PlaceAt {
        thing: vessel(),
        place: replica::moves::Place {
            slot: 1,
            height: 450_000,
            stand: [0, -800_000],
        },
        point: Vec3::new(at.x, 450_000, at.z),
        facing: Quat::IDENTITY,
        floor: ground(),
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })?;
    Ok(b)
}

/// #9049: a rider seated in a vessel under way is measured where the vessel's course has it, as the can in the vessel
/// is. The first walker boards the vessel at home; the vessel then goes 20 m east on its course, and the rider asks to
/// take the can in the vessel from its seat. The can is beside it: the take is done. Measured at the vessel's home and
/// the can 20 m out, it was admitted at intake and then refused mid-run.
#[test]
fn i9049_a_rider_in_a_vessel_under_way_takes_a_can_in_it() {
    let run = lockstep_kinds(
        the_vessel_rowed_out_later(),
        walkers_and_the_vessels_seat,
        Mem::with(Vec::new()),
        with_a_seat_in_the_vessel(),
    );
    let boarded = asked(&run, 1, "test:board", vessel(), 1, 140);
    assert_eq!(boarded.map(|b| b.0.map(|_| ())), Some(Ok(())), "boarded");
    let (done, ran) = std::sync::mpsc::channel();
    run.world
        .events
        .send(answers::Event::RunTo { tick: 260, done })
        .unwrap();
    ran.recv().unwrap();
    let rider = parent(&run.replay_on(the_vessel_rowed_out_later()), w1());
    assert_eq!(
        rider,
        (Some(vessel()), Some(1)),
        "the rider is in the vessel"
    );
    let got = asked(&run, 2, "test:take_here", can_in_the_vessel(), 265, 345);
    let after = parent(
        &run.replay_on(the_vessel_rowed_out_later()),
        can_in_the_vessel(),
    );
    run.stop();
    println!(
        "#9049 the rider takes the can in the vessel 20 m out: {got:?}; the can then in {after:?}"
    );
    let (answer, words) = got.expect("the take ended within 4 s");
    assert_eq!(answer.map(|_| ()), Ok(()), "{words}");
    assert_eq!(
        after,
        (Some(w1()), Some(1)),
        "the can is in the rider's hand"
    );
}

/// #9075: the test world with the vessel placed at `placed` and on a course of its own from there, once, to `to` at
/// 5 m/s from world time 0, standing there for good; the can in it.
fn vessel_from(placed: Vec3, to: Vec3) -> Replica {
    use replica::schedule::course::{Course, Shape, Station};
    let course = Course {
        stations: vec![
            Station {
                at: placed,
                dwell: 0,
            },
            Station { at: to, dwell: 0 },
        ],
        shape: Shape::Once,
        speed: 5_000_000,
        t0: 0,
        within: 20_000_000,
        going: Default::default(),
    };
    vessel_from_course(placed, course)
}

/// #9075: the test world with the vessel placed at `placed` on `course`, the can in it.
fn vessel_from_course(placed: Vec3, course: replica::schedule::course::Course) -> Replica {
    let mut all: Vec<_> = built()
        .into_iter()
        .map(|(parent, c)| match c {
            Change::Create {
                node,
                kind,
                mut pose,
                audience,
                mut fields,
            } if node == vessel() => {
                pose.position = placed;
                fields.insert(replica::schedule::F_COURSE, course.to_value());
                (
                    parent,
                    Change::Create {
                        node,
                        kind,
                        pose,
                        audience,
                        fields,
                    },
                )
            }
            c => (parent, c),
        })
        .collect();
    all.push(create(can_in_the_vessel(), CAN, vessel(), Vec3::ZERO));
    world_of(zone_place(), all)
}

/// #9075: the vessel placed 40 m east of the first walker, come on its course to 300 mm from it by 8 s.
fn the_vessel_come_near() -> Replica {
    let near = Vec3::new(at1().x + 300_000, 0, at1().z);
    vessel_from(Vec3::new(at1().x + 40_000_000, 0, at1().z), near)
}

/// #9075: a thing on a vessel come near on its course is a candidate of an `in: here` selector where the course has it.
/// The vessel was placed 40 m east of the first walker and has come to 300 mm from it; the walker asks `take_nearest`
/// of the can 2.2 m south (the nearest other can here). The can in the vessel is the nearest, and is taken. On main the
/// selector's index had the vessel where it was placed, 40 m off: the can 1.5 m south was taken in its place.
#[test]
fn i9075_a_vessel_come_near_on_its_course_is_found_here() {
    let made = the_vessel_come_near;
    let run = lockstep_kinds(made(), bodies, Mem::with(Vec::new()), entries());
    let got = asked(&run, 1, "test:take_nearest", beyond_can(), 200, 280);
    let after = parent(&run.replay_on(made()), can_in_the_vessel());
    let near = parent(&run.replay_on(made()), near_can());
    run.stop();
    println!(
        "#9075 the first walker asks for the nearest can, the vessel come near: {got:?}; the vessel's can then in \
         {after:?}, the can 1.5 m south in {near:?}"
    );
    let (answer, words) = got.expect("the take ended within 4 s");
    assert_eq!(answer.map(|_| ()), Ok(()), "{words}");
    assert_eq!(after.0, Some(w1()), "the vessel's can is in the hand");
    assert_eq!(near.0, Some(ground()), "the can 1.5 m south is not taken");
}

/// #9075: a thing on a vessel gone far on its course is not offered by an `in: here` selector. The vessel, placed
/// 300 mm from the first walker, has gone 20 m east; the walker asks `take_nearest` of the can 2.2 m south. The can in
/// the vessel is not chosen: another is taken, and it stays in the vessel. On main the selector's index had the vessel
/// at home, chose its can, and the take was refused as beyond reach.
#[test]
fn i9075_a_vessel_gone_far_on_its_course_is_not_offered() {
    let made = the_vessel_rowed_out;
    let run = lockstep_kinds(made(), bodies, Mem::with(Vec::new()), entries());
    let got = asked(&run, 1, "test:take_nearest", beyond_can(), 100, 180);
    let after = parent(&run.replay_on(made()), can_in_the_vessel());
    run.stop();
    println!(
        "#9075 the first walker asks for the nearest can, the vessel gone far: {got:?}; the vessel's can then in \
         {after:?}"
    );
    let (answer, words) = got.expect("the take ended within 4 s");
    assert_eq!(answer.map(|_| ()), Ok(()), "{words}");
    assert_eq!(after, (Some(vessel()), None), "still in the vessel");
}

/// #9075: the vessel on a course there and back: at home 2 s, 20 m east at 5 m/s, 2 s there, and back; a can in it.
fn the_vessel_out_and_back() -> Replica {
    use replica::schedule::course::{Course, Shape, Station};
    let placed = Vec3::new(at1().x + 300_000, 0, at1().z);
    let course = Course {
        stations: vec![
            Station {
                at: placed,
                dwell: 2_000_000,
            },
            Station {
                at: Vec3::new(placed.x + 20_000_000, 0, placed.z),
                dwell: 2_000_000,
            },
        ],
        shape: Shape::ThereAndBack,
        speed: 5_000_000,
        t0: 0,
        within: 20_000_000,
        going: Default::default(),
    };
    vessel_from_course(placed, course)
}

/// #9075: a thing on a vessel away from its stop on a course that brings it back is out of reach until then, and the
/// words say when it is back and to wait for it, not to walk to it. The vessel left the first walker's side at 2 s and is
/// out on the water at 5 s; the walker asks for the can in it from where it stands.
#[test]
fn i9075_a_thing_on_a_vessel_away_that_comes_back_is_waited_for() {
    let made = the_vessel_out_and_back;
    let run = lockstep_kinds(made(), bodies, Mem::with(Vec::new()), entries());
    let got = asked(&run, 1, "test:take_here", can_in_the_vessel(), 100, 180);
    let after = parent(&run.replay_on(made()), can_in_the_vessel());
    run.stop();
    println!("#9075 the first walker asks for the can in the vessel out and coming back: {got:?}");
    let (answer, words) = got.expect("the take ended within 4 s");
    assert!(
        matches!(
            answer.as_ref().map_err(String::as_str),
            Err("out_of_reach" | "out-of-reach")
        ),
        "{answer:?}: {words}"
    );
    assert!(
        words.contains("on a thing under way: at rest at a stop at ")
            && words.ends_with(" us, in 1 s; next: wait 1 s, then ask again")
            && !words.contains("walk to it first"),
        "{words}"
    );
    assert_eq!(after, (Some(vessel()), None), "still in the vessel");
}

/// #9075: the planter that rides the vessel.
fn planter_on_the_vessel() -> Id {
    id(9076)
}

/// #9075: the vessel placed 40 m east of the first walker, come on its course to 750 mm east of it, a planter on it.
fn a_planter_come_near() -> Replica {
    let near = Vec3::new(at1().x + 750_000, 0, at1().z);
    let mut all: Vec<_> = built()
        .into_iter()
        .map(|(parent, c)| match c {
            Change::Create {
                node,
                kind,
                mut pose,
                audience,
                mut fields,
            } if node == vessel() => {
                use replica::schedule::course::{Course, Shape, Station};
                let placed = Vec3::new(at1().x + 40_000_000, 0, at1().z);
                pose.position = placed;
                let course = Course {
                    stations: vec![
                        Station {
                            at: placed,
                            dwell: 0,
                        },
                        Station { at: near, dwell: 0 },
                    ],
                    shape: Shape::Once,
                    speed: 5_000_000,
                    t0: 0,
                    within: 20_000_000,
                    going: Default::default(),
                };
                fields.insert(replica::schedule::F_COURSE, course.to_value());
                (
                    parent,
                    Change::Create {
                        node,
                        kind,
                        pose,
                        audience,
                        fields,
                    },
                )
            }
            c => (parent, c),
        })
        .collect();
    all.push(create(
        planter_on_the_vessel(),
        PLANTER,
        vessel(),
        Vec3::ZERO,
    ));
    world_of(zone_place(), all)
}

/// #9075: a move at a point of a thing that rides a vessel come near on its course is measured where the vessel is
/// ([`Sight::carry_now`], which a spot beside a thing is judged by too): the first walker presses the soil of the planter
/// on the vessel, 750 mm off, from where it stands. On main the point was carried up from where the vessel was placed,
/// 40 m off, and the move was refused.
#[test]
fn i9075_a_move_at_a_thing_on_a_vessel_come_near_is_measured_where_it_is() {
    let made = a_planter_come_near;
    let run = lockstep_kinds(made(), bodies, Mem::with(Vec::new()), entries());
    let got = asked(
        &run,
        1,
        "test:press_here",
        planter_on_the_vessel(),
        200,
        280,
    );
    run.stop();
    println!("#9075 the first walker presses the planter on the vessel come near: {got:?}");
    let (answer, words) = got.expect("the press ended within 4 s");
    assert_eq!(answer.map(|_| ()), Ok(()), "{words}");
}

/// #9075: no body is walked toward a thing under way: a take that walks to the can in the vessel, out on its course
/// there and back and moving, is refused as away, with when it is back. The can stays in the vessel.
#[test]
fn i9075_a_walking_take_of_a_thing_under_way_is_refused_as_away() {
    let made = the_vessel_out_and_back;
    let run = lockstep_kinds(made(), bodies, Mem::with(Vec::new()), entries());
    let got = asked(&run, 1, "test:take", can_in_the_vessel(), 100, 180);
    let after = parent(&run.replay_on(made()), can_in_the_vessel());
    run.stop();
    println!(
        "#9075 the first walker asks to walk to and take the can in the vessel under way: {got:?}"
    );
    let (answer, words) = got.expect("the take ended within 4 s");
    assert_eq!(
        answer.map(|_| ()),
        Err("boarding-frame-away".to_owned()),
        "{words}"
    );
    assert!(
        words.contains(&format!(
            "{} is under way; at rest at a stop at ",
            replica::world_model::show(vessel())
        )) && words.ends_with(" us, in 1 s; next: wait 1 s, then ask again"),
        "{words}"
    );
    assert_eq!(after, (Some(vessel()), None), "still in the vessel");
}

/// #9480: the wait for a ride that is away is the answer's next step as a fact, the same number its words say: of an act
/// that would walk to the ride, and of one done where the body stands. It is true: the vessel, on its way at 5 s, rests at
/// its far stop from 6 s; asked again after the second it was told, the walking take is not refused as away.
#[test]
fn i9480_the_wait_for_a_ride_away_is_the_next_step_and_true() {
    let run = lockstep_kinds(
        the_vessel_out_and_back(),
        bodies,
        Mem::with(Vec::new()),
        entries(),
    );
    let ask = |n, verb, tick, to| {
        let asked = (verb, can_in_the_vessel(), BTreeMap::new());
        ended_with(&run, (w1(), n), asked, tick, to)
    };
    let here = ask(1, "test:take_here", 98, 99).expect("refused as it is asked");
    let walks = ask(2, "test:take", 100, 101).expect("refused as it is asked");
    let again = ask(3, "test:take", 120, 122);
    run.stop();
    let told = [&here, &walks].map(|f| (answer_in(f).1, wait_in(f), words_in(f)));
    let again = again.map(|f| (answer_in(&f).1, words_in(&f)));
    println!("#9480 the vessel under way: {told:?}; asked again a second later: {again:?}");
    for (_, wait, words) in &told {
        let s = wait.expect("a wait, as a fact");
        assert!(
            words.ends_with(&format!("in {s} s; next: wait {s} s, then ask again")),
            "{words}"
        );
    }
    assert_eq!(told[1].1, Some(1), "at rest at 6 s, asked at 5 s");
    let away = Err("boarding-frame-away".to_owned());
    assert!(again.is_none_or(|(a, _)| a != away), "true when waited");
}

/// #9075: a body riding the thing under way is not refused for it: the rider, seated in the vessel as it goes out on
/// its course (8 s to 12 s), asks to take the can in the vessel at 10 s, with a take that walks to it. It is not
/// refused as away: the gate is for bodies walked toward a moving boat, not one in it.
#[test]
fn i9075_a_rider_is_not_refused_for_the_thing_it_rides() {
    let run = lockstep_kinds(
        the_vessel_rowed_out_later(),
        walkers_and_the_vessels_seat,
        Mem::with(Vec::new()),
        with_a_seat_in_the_vessel(),
    );
    let boarded = asked(&run, 1, "test:board", vessel(), 1, 140);
    assert_eq!(boarded.map(|b| b.0.map(|_| ())), Some(Ok(())), "boarded");
    let got = asked(&run, 2, "test:take", can_in_the_vessel(), 200, 280);
    run.stop();
    println!("#9075 the rider asks to take the can in the vessel under way: {got:?}");
    let (answer, words) = got.expect("the take ended within 4 s");
    assert_ne!(
        answer.map(|_| ()),
        Err("boarding-frame-away".to_owned()),
        "{words}"
    );
}

/// #9075: the walk a move toward a thing argument makes goes to that argument (#6980), so it is the argument's carrier
/// that is judged: the first walker asks the planter on the ground to `push` toward the can in the vessel, out on its
/// course there and back and moving. Refused as away, the vessel named; the body is not walked.
#[test]
fn i9075_a_move_toward_a_thing_on_a_vessel_under_way_is_refused_as_away() {
    let made = the_vessel_out_and_back;
    let run = lockstep_kinds(made(), bodies, Mem::with(Vec::new()), entries());
    let who = BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"who".to_vec()),
            can_in_the_vessel().to_value(),
        ])]),
    )]);
    let got = asked_with(&run, (w1(), 1), ("test:push", planter(), who), 100, 180);
    run.stop();
    println!("#9075 the first walker pushes toward the can in the vessel under way: {got:?}");
    let (answer, words) = got.expect("the push ended within 4 s");
    assert_eq!(
        answer.map(|_| ()),
        Err("boarding-frame-away".to_owned()),
        "{words}"
    );
    assert!(
        words.contains(&format!(
            "{} is under way; at rest at a stop at ",
            replica::world_model::show(vessel())
        )),
        "{words}"
    );
}
