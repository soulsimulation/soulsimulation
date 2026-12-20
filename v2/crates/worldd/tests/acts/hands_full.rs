//! #8800: a carrier needs the hands its grip takes. A crew's lift with a carrier whose hands are full is refused
//! `hands-full`, naming the carrier, what it holds and the way out; a grip of one hand leaves the other for what it
//! holds. The other way round, nothing is taken up with a hand that is on the crew's load: a take asked while carrying
//! is no step of the crew's (`in-a-crew`), and one begun before the lift is refused where it is written. The lift is
//! asked again there too, so of a take and a lift that cross, one is refused. A world that had both (a carrier holding
//! a thing and the load) starts again: the load is set down, the thing stays in its hand.
use super::*;
use replica::world_model::show;

/// The entries, the plank's two grips taking one hand each when `one_hand`: both hand points at the grip itself.
fn plank_grips(one_hand: bool) -> Json {
    let Json::Obj(mut kinds) = entries() else {
        unreachable!("entries")
    };
    if one_hand {
        let plank = parse(
            r#"{ "format": "souls-entry/1", "kind": "test:plank", "owner": "thing",
          "points": {
            "end_a": { "role": "grip", "at_mm": [-1000, 25, 0], "hand_offsets_mm": [[0, 0, 0], [0, 0, 0]] },
            "end_b": { "role": "grip", "at_mm": [1000, 25, 0], "hand_offsets_mm": [[0, 0, 0], [0, 0, 0]] } },
          "geometry": { "bounds_mm": [2000, 50, 300] } }"#,
        )
        .unwrap();
        kinds.iter_mut().find(|(k, _)| k == PLANK).unwrap().1 = plank;
    }
    Json::Obj(kinds)
}

fn config() -> Config {
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| bodies()));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(CARRY, ["test:front", "test:back"])],
    ));
    cfg
}

fn served(tag: &str, one_hand: bool, store: Mem) -> (Run, Client, Client) {
    serve_world(tag, world(), plank_grips(one_hand), config(), store)
}

fn role(r: &str) -> BTreeMap<u64, Value> {
    p(&[(1, Value::Text(name(r)))])
}

/// The two Souls' crew, started at the plank, nothing lifted.
fn crew(run: &Run, a: &mut Client, b: &mut Client) -> Id {
    let kind = p(&[(1, Value::Text(name(&fullname(CARRY))))]);
    let proposed = a
        .act("activity:propose", Some(ground()), kind)
        .expect("proposed");
    let carry = run.created(&proposed, CARRY);
    a.act("activity:join", Some(carry), role("test:front"))
        .expect("the front joins");
    b.act("activity:join", Some(carry), role("test:back"))
        .expect("the back joins");
    a.act("activity:start", Some(carry), BTreeMap::new())
        .expect("started");
    carry
}

fn the_plank() -> BTreeMap<u64, Value> {
    p(&[(1, plank().to_value())])
}

fn in_hand_of(r: &Replica, body: Id, thing: Id) -> bool {
    let (node, slot) = parent(r, thing);
    node == Some(body) && slot.is_some()
}

/// The case of #8656: the crew's lift, asked by either, while one of them holds something its grip needs the hand of.
/// Refused by name and nothing moves; once it has put the thing down the lift goes through. While they carry, neither
/// takes anything up; set down, they do again.
#[test]
fn i8800_a_lift_waits_for_a_carriers_hands_and_a_load_keeps_them() {
    let (run, mut a, mut b) = served("i8800-full", false, Mem::with(Vec::new()));
    a.act("test:take", Some(vessel()), BTreeMap::new())
        .expect("a takes the vessel");
    let carry = crew(&run, &mut a, &mut b);
    // Asked by b, whose own hands are free: the refusal says whose are not.
    let lift = b.act("carry:lift", Some(carry), the_plank());
    let detail = b.detail().unwrap_or_default();
    println!("#8800 lift, a holding the vessel: {lift:?} {detail:?}");
    assert_eq!(lift, Err("hands-full".to_owned()));
    for said in [show(w1()), show(vessel()), show(plank())] {
        assert!(detail.contains(&said), "names {said}: {detail}");
    }
    assert!(detail.contains("next:"), "and the way out: {detail}");
    let r = run.replay();
    assert_eq!(parent(&r, plank()).0, Some(ground()), "nothing is lifted");
    assert!(in_hand_of(&r, w1(), vessel()), "nor put down for it");

    let item = Value::Array(vec![Value::Array(vec![
        Value::Bytes(b"item".to_vec()),
        vessel().to_value(),
    ])]);
    a.act("test:put", Some(rack()), p(&[(1, item)]))
        .expect("a puts the vessel in the rack");
    a.act("carry:lift", Some(carry), the_plank())
        .expect("both have both hands free: lifted");
    assert_eq!(parent(&run.replay(), plank()), (Some(carry), Some(1)));

    let took = a.act("test:take", Some(near_can()), BTreeMap::new());
    let detail = a.detail().unwrap_or_default();
    println!("#8800 a take while carrying: {took:?} {detail:?}");
    assert_eq!(took, Err("in-a-crew".to_owned()));
    assert!(
        detail.contains(&show(plank())) && detail.contains("try: activity:leave"),
        "names the load and the way out: {detail}"
    );
    let r = run.replay();
    assert_eq!(parent(&r, near_can()).0, Some(ground()), "not taken");
    assert_eq!(parent(&r, plank()).0, Some(carry), "and still carried");

    b.act("carry:set-down", Some(carry), BTreeMap::new())
        .expect("set down");
    a.act("test:take", Some(near_can()), BTreeMap::new())
        .expect("set down, a's hands are its own again");
    run.stop();
}

/// A grip that takes one hand leaves the other to the carrier: a lift with one hand full goes through.
#[test]
fn i8800_a_grip_of_one_hand_leaves_the_other() {
    let (run, mut a, mut b) = served("i8800-one", true, Mem::with(Vec::new()));
    a.act("test:take", Some(vessel()), BTreeMap::new())
        .expect("a takes the vessel");
    let carry = crew(&run, &mut a, &mut b);
    a.act("carry:lift", Some(carry), the_plank())
        .expect("one hand full, the grip needs the other: lifted");
    let r = run.replay();
    assert_eq!(parent(&r, plank()), (Some(carry), Some(1)));
    assert!(in_hand_of(&r, w1(), vessel()), "a holds both");
    run.stop();
}

/// An act's answers as they come.
type Frames = std::sync::mpsc::Receiver<Vec<u8>>;

/// The world in lockstep, its two Souls asking at the ticks they name.
struct Lock {
    run: Run,
    sequence: BTreeMap<Id, u64>,
}

impl Lock {
    /// The world on the log `store` holds, the plank's grips as [`plank_grips`] gives them.
    fn on(store: Mem, one_hand: bool) -> Lock {
        Lock::start(store, one_hand, world(), config())
    }

    /// [`Lock::on`], the world `world` served with `cfg`.
    fn start(store: Mem, one_hand: bool, world: Replica, mut cfg: Config) -> Lock {
        cfg.lockstep = true;
        let rules = Rules {
            kinds: plank_grips(one_hand).into(),
            moves: Json::Obj(Vec::new()),
        };
        let world = answers::start(world, rules, store.clone(), cfg).expect("the world starts");
        Lock {
            run: Run {
                world,
                store,
                path: std::path::PathBuf::new(),
            },
            sequence: BTreeMap::new(),
        }
    }

    fn ask(
        &mut self,
        tick: i64,
        soul: Id,
        verb: &str,
        target: Id,
        parameters: BTreeMap<u64, Value>,
    ) -> Frames {
        let s = self.sequence.entry(soul).or_default();
        *s += 1;
        let (reply, rx) = std::sync::mpsc::channel();
        let bytes = intent_bytes(soul, *s, verb, Some(target), parameters);
        self.run
            .world
            .events
            .send(answers::Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
        rx
    }

    fn to(&self, tick: i64) {
        let (done, ran) = std::sync::mpsc::channel();
        self.run
            .world
            .events
            .send(answers::Event::RunTo { tick, done })
            .unwrap();
        ran.recv().expect("the clock ran");
    }

    /// The crew, started by the end of tick 3 with nothing lifted.
    fn crew(&mut self) -> Id {
        let kind = p(&[(1, Value::Text(name(&fullname(CARRY))))]);
        let proposed = self.ask(1, w1(), "activity:propose", ground(), kind);
        self.to(1);
        let carry = self
            .run
            .created(&ended(&proposed).0.expect("proposed"), CARRY);
        let steps = [
            self.ask(2, w1(), "activity:join", carry, role("test:front")),
            self.ask(2, w2(), "activity:join", carry, role("test:back")),
            self.ask(3, w1(), "activity:start", carry, BTreeMap::new()),
        ];
        self.to(3);
        for rx in &steps {
            ended(rx).0.expect("the crew stands at the plank");
        }
        carry
    }
}

/// An act's final answer, and a refusal's detail.
fn ended(rx: &Frames) -> (Result<Vec<u64>, String>, String) {
    let f = rx
        .try_iter()
        .find(|f| answers::progress_of(f).is_none())
        .expect("a final answer");
    let detail = match decode(&f).map(|d| d.value) {
        Ok(Value::Map(m)) => match m.get(&2) {
            Some(Value::Map(a)) => match a.get(&8) {
                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                _ => String::new(),
            },
            _ => String::new(),
        },
        _ => String::new(),
    };
    (answer_in(&f).1, detail)
}

/// The most ticks a load found in its crew's hands at a start takes to lie on the ground.
const DOWN_IN: i64 = 200;

/// An old world, where a carrier holds a thing and the load at once, starts again by the rule: the load is set down as
/// after any restart, within [`DOWN_IN`] ticks, the thing stays in its hand, and the next lift is refused until it is
/// put down. The old world is one whose plank took a hand of each; started again, its grips take two.
#[test]
fn i8800_a_world_where_a_carrier_holds_both_sets_the_load_down_and_goes_on() {
    let store = Mem::with(Vec::new());
    let mut old = Lock::on(store.clone(), true);
    let carry = old.crew();
    let take = old.ask(4, w1(), "test:take", vessel(), BTreeMap::new());
    old.to(60);
    ended(&take).0.expect("a takes the vessel");
    let lift = old.ask(61, w2(), "carry:lift", carry, the_plank());
    old.to(70);
    ended(&lift).0.expect("lifted with one hand each");
    let r = old.run.replay();
    assert_eq!(parent(&r, plank()).0, Some(carry), "a holds the load");
    assert!(in_hand_of(&r, w1(), vessel()), "and the vessel");
    let sequence = old.sequence.clone();
    old.run.world.stop();

    let mut new = Lock::on(store, false);
    new.sequence = sequence;
    let mut tick = 70;
    while parent(&new.run.replay(), plank()).0 != Some(ground()) {
        tick += 1;
        assert!(
            tick <= 70 + DOWN_IN,
            "the load is set down in {DOWN_IN} ticks"
        );
        new.to(tick);
    }
    println!("#8800 set down {} ticks after the start", tick - 70);
    assert!(in_hand_of(&new.run.replay(), w1(), vessel()), "still held");
    let lift = new.ask(tick + 1, w2(), "carry:lift", carry, the_plank());
    new.to(tick + 10);
    let (lift, detail) = ended(&lift);
    println!("#8800 after the restart: {lift:?} {detail:?}");
    assert_eq!(lift, Err("hands-full".to_owned()));
    assert!(detail.contains(&show(vessel())), "{detail}");
    new.run.world.stop();
}

/// What became of a's take of the vessel and b's lift, and where each thing ended.
struct Crossed {
    take: Result<Vec<u64>, String>,
    lift: Option<Result<Vec<u64>, String>>,
    held: bool,
    carried: bool,
}

/// In lockstep: the crew is started by tick 3, a takes the vessel from tick [`TAKE_AT`], b asks the lift at `lift_at`
/// (never when none), the plank's grips as [`plank_grips`] gives them. Also the first tick after which the vessel is in
/// a's hand.
fn crossed(lift_at: Option<i64>, one_hand: bool) -> (Crossed, Option<i64>) {
    let mut w = Lock::on(Mem::with(Vec::new()), one_hand);
    let carry = w.crew();
    let mut lift = None;
    // Asked in the order they arrive.
    if let Some(at) = lift_at.filter(|at| *at < TAKE_AT) {
        lift = Some(w.ask(at, w2(), "carry:lift", carry, the_plank()));
    }
    let take = w.ask(TAKE_AT, w1(), "test:take", vessel(), BTreeMap::new());
    if let Some(at) = lift_at.filter(|at| *at >= TAKE_AT) {
        lift = Some(w.ask(at, w2(), "carry:lift", carry, the_plank()));
    }
    let mut in_hand = None;
    for tick in TAKE_AT..TAKE_AT + 40 {
        w.to(tick);
        if in_hand.is_none() && in_hand_of(&w.run.replay(), w1(), vessel()) {
            in_hand = Some(tick);
        }
    }
    let r = w.run.replay();
    let out = Crossed {
        take: ended(&take).0,
        lift: lift.as_ref().map(|l| ended(l).0),
        held: in_hand_of(&r, w1(), vessel()),
        carried: parent(&r, plank()).0 == Some(carry),
    };
    w.run.world.stop();
    (out, in_hand)
}

/// The tick a's take arrives at.
const TAKE_AT: i64 = 5;

/// Whichever tick the lift is asked in beside a's take, a never ends with both: whichever is written first stands and
/// the other is refused `hands-full`. The take reaches the vessel ticks after it is asked, and the lift is written a
/// tick after its check, so the ticks before the take is written are the ones where only the second question, at the
/// write, finds it: both ways round.
#[test]
fn i8800_a_take_and_a_lift_that_cross_never_both_land() {
    let (alone, written) = crossed(None, false);
    alone.take.expect("the take alone");
    let written = written.expect("written");
    let (mut lifts, mut takes) = (0, 0);
    for lift_at in TAKE_AT - 1..=written + 2 {
        let (c, at) = crossed(Some(lift_at), false);
        let lift = c.lift.expect("asked");
        println!(
            "#8800 take written at {written} alone; lift at {lift_at}: {lift:?}; take {:?} at {at:?}",
            c.take
        );
        assert!(
            c.held != c.carried,
            "lift at {lift_at}: one of them, never both: held {} carried {}",
            c.held,
            c.carried
        );
        assert_eq!((c.take.is_ok(), lift.is_ok()), (c.held, c.carried));
        let refused = if c.held { lift } else { c.take };
        assert_eq!(refused, Err("hands-full".to_owned()), "lift at {lift_at}");
        if c.held && lift_at <= written {
            lifts += 1;
        }
        if c.carried {
            takes += 1;
        }
    }
    println!(
        "#8800 crossed: {lifts} lifts checked before the take was written, {takes} takes refused"
    );
    assert!(lifts > 0, "a lift refused at its write");
    assert!(takes > 0, "a take refused by the load");
}

/// The same crossing where a grip takes one hand: the take begun before the lift is written after it, into the hand the
/// load leaves free, and both land.
#[test]
fn i8800_a_take_that_crosses_a_lift_of_one_hand_lands() {
    let (c, at) = crossed(Some(TAKE_AT), true);
    println!(
        "#8800 one hand each: take {:?} at {at:?}, lift {:?}",
        c.take, c.lift
    );
    c.lift.expect("asked").expect("lifted");
    c.take.expect("taken");
    assert!(c.held && c.carried, "a holds the vessel and the load");
}

/// #8867: a third Soul, whose body stands beside a's, within reach of the vessel and within a give's reach of a.
fn giver() -> Id {
    id(8867)
}
fn giver_at() -> Vec3 {
    Vec3::new(at1().x + 700_000, 0, at1().z + 400_000)
}

/// The world as built with [`giver`] standing at [`giver_at`].
fn giver_world() -> Replica {
    let mut changes = built();
    changes.push(create(giver(), WALKER, ground(), giver_at()));
    world_of(zone_place(), changes)
}

/// [`giver_world`], served with gives (an offer of the pair that names a thing).
fn with_giver(store: Mem) -> Lock {
    let world = giver_world();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| {
        let (town, ground) = town();
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let at = town.surfaces[&ground].place(giver(), frame, giver_at(), Quat::IDENTITY)?;
        let mut b = bodies()?;
        b.add_body(humanoid(), at)?;
        Ok(b)
    }));
    let mut rules = tree_rules();
    rules.souls.insert(giver());
    cfg.engine = Some((
        rules,
        vec![
            activity(CARRY, ["test:front", "test:back"]),
            activity(PAIR, ["test:first", "test:second"]),
        ],
    ));
    Lock::start(store, false, world, cfg)
}

/// The offer a give made, by the `souls:offer` event its receipt names (field 1, the offer; field 6, the thing).
fn the_offer(run: &Run, entries: &[u64], thing: Id) -> Id {
    let log = run.store.0.lock().unwrap().bytes.clone();
    recover(&log)
        .unwrap()
        .records
        .into_iter()
        .filter(|rec| !sim::recorder::is_input(rec))
        .flat_map(|rec| Part::read(&rec).unwrap().effects)
        .filter(|e| entries.contains(&e.envelope.sequence))
        .flat_map(|e| e.events.into_iter().flatten())
        .find(|ev| {
            ev.name.as_str() == "souls:offer" && ev.fields.get(&6) == Some(&thing.to_value())
        })
        .and_then(|ev| replica::effects::read_id(ev.fields.get(&1)?).ok())
        .expect("the give's offer")
}

/// The tick b asks the lift at, in [`gave`].
const GIVE_LIFT_AT: i64 = 60;

/// What became of the give and the lift that crossed it in [`gave`].
#[derive(Debug)]
struct Gave {
    accept: Result<Vec<u64>, String>,
    lift: Result<Vec<u64>, String>,
    /// Where the vessel was once both were answered: in a's hand, and whether the load was carried.
    held: bool,
    carried: bool,
    /// a's accept asked again once the load is down, when the first did not land: its answer, and whether a holds the
    /// vessel then.
    again: Option<(Result<Vec<u64>, String>, bool)>,
}

/// In lockstep: the crew is started by tick 3, the giver takes the vessel and offers it to a, b asks the lift at
/// [`GIVE_LIFT_AT`] and a accepts the give at `accept_at`. The plank takes both hands of each carrier. When a does not
/// hold the vessel once both are answered, the load is set down and a accepts again.
fn gave(accept_at: i64) -> Gave {
    let mut w = with_giver(Mem::with(Vec::new()));
    let carry = w.crew();
    let take = w.ask(4, giver(), "test:take", vessel(), BTreeMap::new());
    w.to(40);
    ended(&take).0.expect("the giver takes the vessel");
    let offer = p(&[
        (1, Value::Text(name(&fullname(PAIR)))),
        (2, Value::Text(name("test:first"))),
        (3, Value::Array(vec![w1().to_value()])),
        (4, vessel().to_value()),
    ]);
    let offered = w.ask(41, giver(), "activity:offer", ground(), offer);
    w.to(45);
    let entries = ended(&offered).0.expect("the giver offers the vessel to a");
    let offer = the_offer(&w.run, &entries, vessel());
    let (lift, accept) = if accept_at < GIVE_LIFT_AT {
        let accept = w.ask(accept_at, w1(), "activity:accept", offer, BTreeMap::new());
        (
            w.ask(GIVE_LIFT_AT, w2(), "carry:lift", carry, the_plank()),
            accept,
        )
    } else {
        let lift = w.ask(GIVE_LIFT_AT, w2(), "carry:lift", carry, the_plank());
        (
            lift,
            w.ask(accept_at, w1(), "activity:accept", offer, BTreeMap::new()),
        )
    };
    w.to(GIVE_LIFT_AT + 40);
    let r = w.run.replay_on(giver_world());
    let held = in_hand_of(&r, w1(), vessel());
    let carried = parent(&r, plank()).0 == Some(carry);
    let mut out = Gave {
        accept: ended(&accept).0,
        lift: ended(&lift).0,
        held,
        carried,
        again: None,
    };
    if !held {
        if carried {
            let down = w.ask(
                GIVE_LIFT_AT + 41,
                w2(),
                "carry:set-down",
                carry,
                BTreeMap::new(),
            );
            w.to(GIVE_LIFT_AT + 80);
            ended(&down).0.expect("set down");
        }
        let again = w.ask(
            GIVE_LIFT_AT + 81,
            w1(),
            "activity:accept",
            offer,
            BTreeMap::new(),
        );
        w.to(GIVE_LIFT_AT + 120);
        let held = in_hand_of(&w.run.replay_on(giver_world()), w1(), vessel());
        out.again = Some((ended(&again).0, held));
    }
    w.run.world.stop();
    out
}

/// #8867: a give accepted in the tick a lift of the taker's crew is written is refused where it is written, as it should
/// be, and its offer stands as it was: accepted again once the load is down, the vessel is in a's hand. Whichever tick
/// the accept comes in, a never holds the vessel and the load at once, and a give that did not land can be taken still.
#[test]
fn i8867_a_give_refused_where_it_is_written_keeps_its_offer() {
    let mut refused_at_write = 0;
    for accept_at in GIVE_LIFT_AT - 2..=GIVE_LIFT_AT + 3 {
        let g = gave(accept_at);
        println!("#8867 accept at {accept_at}, lift at {GIVE_LIFT_AT}: {g:?}");
        assert!(!(g.held && g.carried), "accept at {accept_at}: never both");
        if g.held {
            continue;
        }
        if g.accept.is_err() && g.lift.is_ok() {
            refused_at_write += 1;
        }
        let (again, held) = g.again.expect("asked again");
        assert!(
            again.is_ok() && held,
            "accept at {accept_at}: the offer is still open and the give lands: {again:?}"
        );
    }
    println!("#8867 gives refused while the lift was written or after: {refused_at_write}");
}
