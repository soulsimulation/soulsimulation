//! I4 (#2687): each `aN_` test is one acceptance box (A1 and A2 are the `act-latency` bench).
use super::*;
use crate::checkers::toggles;
use replica::intents::Fallback;
use replica::sync::{self, wire};
use sim::log::{Mem, recover};
use std::sync::{Condvar, Mutex};

#[test]
fn i9346_a_real_first_busy_sample_is_distinct_from_no_sample() {
    let quiet = Quiet::default();
    assert_eq!(quiet.sample(), None);
    assert_eq!(quiet.read(), (false, None, 0));
    quiet.set(false, None, 0);
    assert_eq!(quiet.sample(), Some((false, None, 0)));
    quiet.set(true, Some(81), 7);
    assert_eq!(quiet.sample(), Some((true, Some(81), 7)));
    let first = Quiet::default();
    first.set(true, None, 0);
    assert_eq!(first.sample(), Some((true, None, 0)));
}

/// K2 (#3934): a link is named a new id when the edit is lowered, so it is reserved at intake as a place is. Before,
/// an import's links took ids the live counter then gave again: the next edit was refused `id-duplicate`.
/// #6893: the answers thread never says the world got past a tick whose records it has not sent. A tick waiting
/// in the queue holds the clock's mark back until its batch is sent; a batch's own end is passed at once.
/// #8276: a list's refusal keeps the first's words whole clause by clause, never half an id or half a `next:`.
#[test]
fn the_newest_intents_taken_are_kept_only_while_a_list_may_read_them() {
    let id = |n| Id::new(LINEAGE, n).unwrap();
    let mut taken = BTreeMap::from([
        (id(1), (id(10), 5)),
        (id(2), (id(11), 9)),
        (id(3), (id(12), 9)),
    ]);
    // A list blocked at tick 8: what was taken before it goes, and so does a body that left (3).
    keep_taken(&mut taken, Some(8), |b| b != id(3));
    assert_eq!(taken, BTreeMap::from([(id(2), (id(11), 9))]));
    // No list open: nothing is kept.
    keep_taken(&mut taken, None, |_| true);
    assert!(taken.is_empty());
}

/// #8926: a thing left on a ride that walkers go round is not put down by the clock, and is asked again only half a
/// minute on, as one no place fits: each try reads every footprint in the world. Before, it was asked every second
/// its seat stood at a stop. Only a put written now does not wait.
#[test]
fn i8926_a_thing_left_on_a_ride_that_walkers_go_round_is_tried_again_only_half_a_minute_on() {
    let id = Id::new(LINEAGE, 1).unwrap();
    let planned = |walk| {
        Ok(sim::setdown::SetDown {
            chosen: sim::setdown::Chosen {
                thing: id,
                parent: id,
                pose: Pose {
                    frame: Frame {
                        node: id,
                        slot: None,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::None,
                },
                surface: id,
                ring: 0,
                k: 0,
            },
            entries: Vec::new(),
            hand_off: None,
            walk,
            outline: Vec::new(),
            rest: None,
        })
    };
    assert!(
        left_tried_again(&planned(true)),
        "one walkers go round waits"
    );
    assert!(
        left_tried_again(&Err(Refusal {
            name: "setdown.no-room",
            detail: String::new(),
        })),
        "one no place fits waits"
    );
    assert!(!left_tried_again(&planned(false)), "one put now does not");
}

#[test]
fn a_lists_refusal_cuts_the_firsts_words_at_a_clause() {
    let r = |name, detail: &str| Refusal {
        name,
        detail: detail.to_owned(),
    };
    let c = |n| Candidate {
        this: Id::new(Scope([0x7c; 16]), n).unwrap(),
        form: "sit".into(),
    };
    let long = format!("{}; next: walk round it", "x".repeat(170));
    let l = Listed {
        next: 3,
        failed: vec![
            (c(1), r(acts::BLOCKED, &long)),
            (c(2), r("place-taken", "")),
            (c(3), r(acts::BLOCKED, "y")),
        ],
        blocked: 0,
    };
    let d = l.refusal().unwrap().detail;
    assert_eq!(
        d,
        format!(
            "{}; then tried sit 7c:2: place-taken, sit 7c:3: walk.blocked",
            "x".repeat(170)
        )
    );
    assert!(d.len() <= replica::intents::DETAIL_MOST);
    // Room enough: every clause.
    let l = Listed {
        next: 2,
        failed: vec![
            (c(1), r(acts::BLOCKED, "a bench; next: go round")),
            (c(2), r("place-taken", "")),
        ],
        blocked: 0,
    };
    assert_eq!(
        l.refusal().unwrap().detail,
        "a bench; next: go round; then tried sit 7c:2: place-taken"
    );
    // One clause longer than the room: cut at a word, saying so.
    let words = "a eden:bench ".repeat(30);
    let l = Listed {
        next: 2,
        failed: vec![
            (c(1), r(acts::BLOCKED, &words)),
            (c(2), r("place-taken", "")),
        ],
        blocked: 0,
    };
    let d = l.refusal().unwrap().detail;
    assert!(d.len() <= replica::intents::DETAIL_MOST, "{d}");
    assert!(d.starts_with("a eden:bench a eden:bench"), "{d}");
    let said = d
        .strip_suffix("…; then tried sit 7c:2: place-taken")
        .expect("cut, then the others");
    assert!(
        words.starts_with(said) && words[said.len()..].starts_with(' '),
        "cut at a word: {d}"
    );
    // No words of its own: the others alone.
    let l = Listed {
        next: 2,
        failed: vec![(c(1), r(acts::BLOCKED, "")), (c(2), r("place-taken", ""))],
        blocked: 0,
    };
    assert_eq!(
        l.refusal().unwrap().detail,
        "then tried sit 7c:2: place-taken"
    );
}

#[test]
fn synced_to_never_passes_a_tick_not_yet_sent() {
    use std::sync::atomic::{AtomicI64, Ordering};
    let tick = |to: Micros| Tick {
        inputs: None,
        record: Some(vec![1]),
        placed: None,
        replies: Vec::new(),
        started: None,
        handed: None,
        parts: Vec::new(),
        words: 0,
        bare: Vec::new(),
        ran: None,
        size: 1,
        to: Some(to),
    };
    let progress: SyncedProgress = (
        Arc::new(AtomicI64::new(Micros::MIN)),
        Arc::new(AtomicI64::new(Micros::MIN)),
    );
    let said = || progress.1.load(Ordering::Acquire);
    let (tx, rx) = channel();
    let mut next = None;
    // The clock sent the tick ending at 1.05 s, then raised its mark; the answers thread has not taken it yet.
    tx.send(tick(1_050_000)).unwrap();
    progress.0.store(1_050_000, Ordering::Release);
    pass_progress(&progress, &rx, &mut next, None);
    assert_eq!(
        said(),
        Micros::MIN,
        "a tick in the queue holds the mark back"
    );
    assert!(next.is_some(), "and is kept for the next batch");
    // Its batch sent: its end is said, and with nothing waiting, the clock's mark (no newer tick sent).
    let t = next.take().unwrap();
    pass_progress(&progress, &rx, &mut next, t.to);
    assert_eq!(said(), 1_050_000);
    // Still ticks with no record (none sent): the clock's mark is passed once no tick waits.
    progress.0.store(1_200_000, Ordering::Release);
    pass_progress(&progress, &rx, &mut next, None);
    assert_eq!(said(), 1_200_000);
    // A tick sent while a batch was on the disk: the batch's end is said, never the clock's past the waiting tick.
    tx.send(tick(1_300_000)).unwrap();
    progress.0.store(1_300_000, Ordering::Release);
    pass_progress(&progress, &rx, &mut next, Some(1_250_000));
    assert_eq!(said(), 1_250_000);
    assert_eq!(next.as_ref().and_then(|t| t.to), Some(1_300_000));
}

#[test]
fn live_joint_ids_allow_either_order_but_never_the_next_intent() {
    use replica::edit::{Op, Ref, Spot};
    use replica::pose::{Quat, Support, Vec3};
    let w = toggles::World::build(1, 0, 0);
    let boot = w.replica.header().kinds[0].clone();
    let root = w.replica.tree().node(w.replica.tree().root()).unwrap().id();
    let live = Name::new("atelier:span").unwrap();
    let place = |name, kind, parent, slot| Op::Place {
        name,
        kind,
        parent,
        at: Spot {
            slot,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let batch = |parent: Name, a: Name, b: Name| Edit {
        intent: Id::new(LINEAGE, 8).unwrap(),
        actor: Actor::Creator(root),
        planned: 0,
        ops: vec![
            place(1, parent, Ref::Node(root), None),
            place(2, a, Ref::New(1), Some(1)),
            place(3, b, Ref::New(1), Some(2)),
        ],
        claim: None,
    };
    let extra = |e: &Edit| crate::edit_joins::live_joint_ids(e, &w.replica);
    assert_eq!(extra(&batch(boot.clone(), boot.clone(), boot.clone())), 0);
    // A persisted parent already has one child. Even many more potential
    // peers cannot grow the checked batch beyond its operation limit.
    let mut persisted = batch(boot.clone(), boot.clone(), boot.clone());
    persisted.ops = vec![place(1, live.clone(), Ref::Node(root), Some(1))];
    assert_eq!(extra(&persisted), 1);
    for n in 2..edit::OPS_WITH_PARTS_MOST as u64 {
        persisted
            .ops
            .push(place(n, live.clone(), Ref::Node(root), Some(n)));
    }
    assert_eq!(extra(&persisted), 1);
    persisted.ops.push(place(
        edit::OPS_WITH_PARTS_MOST as u64,
        live.clone(),
        Ref::Node(root),
        Some(1),
    ));
    assert_eq!(extra(&persisted), 0);
    for mut e in [
        batch(live.clone(), boot.clone(), boot.clone()),
        batch(boot.clone(), live.clone(), boot.clone()),
        batch(boot.clone(), boot.clone(), live.clone()),
    ] {
        assert_eq!(extra(&e), 1);
        // A reopened intent keeps its original number. Its names start at today's cursor.
        let mut next = 80;
        let start = reserve_edit(&e, LINEAGE, &mut next, extra(&e)).unwrap();
        assert_eq!((start.next(), next), (80, 84));
        let link = Op::Link {
            name: 4,
            ty: Name::new("atelier:joint").unwrap(),
            ends: [Ref::New(3), Ref::New(2)],
            owner: replica::world_model::End::First,
            field: 0,
            row: Vec::new(),
            door: None,
            bare: true,
        };
        e.ops.push(link);
        check_reservation(&e, &start, next).unwrap();
        // A changed copy could require one more peer than intake saw.
        e.ops.push(Op::Link {
            name: 5,
            ty: Name::new("atelier:joint").unwrap(),
            ends: [Ref::New(3), Ref::Node(root)],
            owner: replica::world_model::End::First,
            field: 0,
            row: Vec::new(),
            door: None,
            bare: true,
        });
        assert_eq!(
            check_reservation(&e, &start, next).unwrap_err().name,
            "edit.stale"
        );
    }
}

#[test]
fn k2_a_links_id_is_reserved_at_intake() {
    let id = |n| Id::new(Scope([0x42; 16]), n).unwrap();
    let link = edit::Op::Link {
        name: 1,
        ty: Name::new("eden:doorway").unwrap(),
        ends: [edit::Ref::Node(id(2)), edit::Ref::Node(id(3))],
        owner: replica::world_model::End::First,
        field: 22,
        row: Vec::new(),
        door: None,
        bare: false,
    };
    let e = Edit {
        intent: id(9),
        actor: Actor::Creator(id(8)),
        planned: 0,
        ops: vec![link],
        claim: None,
    };
    let mut next = 5;
    reserve_edit(&e, Scope([0x42; 16]), &mut next, 0).unwrap();
    assert_eq!(next, 6, "the link's id is reserved");
    // #5006: a placed building's parts, which the edit checker adds after intake, are reserved with it.
    let mut next = 5;
    reserve_edit(&e, Scope([0x42; 16]), &mut next, 19).unwrap();
    assert_eq!(next, 25, "the link's id and the parts' ids are reserved");
}

/// #4117 review (0.132 scaling, #1960): a motion sample whose pose the log's reader refuses fails the tick's
/// motion part in every build (this runs in release in CI too), so `write_motion` takes its per-sample fallback:
/// the good sample's part is built and the bad one is refused by the reader's own name, never logged.
#[test]
fn a4117_a_bad_motion_pose_takes_the_per_sample_fallback() {
    use replica::pose::{HandOff, Owner};
    let w = toggles::World::build(1, 1, 0);
    let header = w.replica.header().clone();
    let id = |n| Id::new(Scope([0x41; 16]), n).unwrap();
    let sample = |n, slot, support| bodies::Sample {
        audience: Audience::Everyone,
        to: None,
        handoff: HandOff {
            node: id(n),
            at: 50_000,
            from: Owner::Mover,
            to: Owner::Mover,
            pose: Pose {
                frame: Frame { node: id(1), slot },
                position: Vec3::new(1_000_000, 0, 2_000_000),
                orientation: Quat::IDENTITY,
                support,
            },
            linear: Vec3::new(1_400_000, 0, 0),
            angular: Vec3::ZERO,
        },
    };
    let on_ground = Support::Surface {
        surface: id(1),
        height: 0,
    };
    let good = sample(10, None, on_ground);
    // A pose in a slot that says a surface holds it: the reader's `support-not-slot`.
    let bad = sample(11, Some(1), on_ground);
    let own = |samples: &[bodies::Sample]| {
        Part::of_effects(
            header.hash().to_bytes(),
            motion_effects(&header, 0, 100_000, samples),
        )
    };
    let read = |samples: &[bodies::Sample]| {
        let effects = motion_effects(&header, 0, 100_000, samples);
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (
                2,
                Value::Array(effects.iter().map(Effect::to_value).collect()),
            ),
        ]));
        Part::read(&encode(&v).unwrap())
    };
    let both = [good.clone(), bad.clone()];
    let refused = own(&both).expect_err("the tick's part is refused");
    assert_eq!(refused.name, "support-not-slot");
    assert_eq!(
        refused.name,
        read(&both).unwrap_err().name,
        "as the reader refuses it"
    );
    // The fallback: a part per sample; the good one is written, the bad one named.
    assert_eq!(
        own(std::slice::from_ref(&good)),
        read(std::slice::from_ref(&good))
    );
    let fallback = own(std::slice::from_ref(&good)).unwrap();
    assert!(
        fallback
            .effects
            .iter()
            .all(|effect| effect.envelope.at == 100_000)
    );
    let Body::Changes(changes) = &fallback.effects[0].body else {
        panic!("motion changes");
    };
    let Change::Motion(handoff) = &changes[0].change else {
        panic!("the original motion sample");
    };
    assert_eq!(*handoff, good.handoff);
    assert_eq!(handoff.at, 50_000);
    let mut crossing = good.clone();
    crossing.to = Some(good.handoff.pose);
    let transfer = own(&[crossing]).unwrap();
    assert!(
        transfer
            .effects
            .iter()
            .all(|effect| effect.envelope.at == 100_000)
    );
    assert!(matches!(
        transfer.effects[0].body,
        Body::Transfer(TransferRec::Leave { .. })
    ));
    assert!(matches!(
        transfer.effects[1].body,
        Body::Transfer(TransferRec::Arrive { .. })
    ));
    let Body::Changes(changes) = &transfer.effects[2].body else {
        panic!("sample follows the unchanged leave/arrive order");
    };
    assert!(matches!(&changes[0].change, Change::Motion(handoff) if *handoff == good.handoff));
    assert_eq!(
        own(std::slice::from_ref(&bad)).unwrap_err().name,
        "support-not-slot"
    );
}

/// #3784: the frame of Souls' words names each by its grant, as the tokens file does, with its word.
#[test]
fn a3784_a_states_frame_names_each_soul_by_its_grant() {
    let soul = Id::new(Scope([0x4d; 16]), 3).unwrap();
    let frame = states_frame(&[(soul, "asleep"), (soul, "awake")]);
    let Value::Map(m) = decode(&frame).unwrap().value else {
        panic!("a map")
    };
    let Some(Value::Array(rows)) = m.get(&STATES) else {
        panic!("rows under STATES")
    };
    let grant = format!("soul-{}-3", "4d".repeat(16));
    assert_eq!(
        rows,
        &vec![
            Value::Array(vec![
                Value::Bytes(grant.clone().into_bytes()),
                Value::Text(Name::new("asleep").unwrap())
            ]),
            Value::Array(vec![
                Value::Bytes(grant.into_bytes()),
                Value::Text(Name::new("awake").unwrap())
            ]),
        ]
    );
}

const LINEAGE: Scope = Scope([9; 16]);

/// A disk in memory whose sync waits while the test holds it.
#[derive(Clone)]
struct Held {
    mem: Mem,
    held: Arc<(Mutex<bool>, Condvar)>,
}

impl Held {
    fn new(bytes: Vec<u8>) -> Held {
        Held {
            mem: Mem::with(bytes),
            held: Arc::new((Mutex::new(false), Condvar::new())),
        }
    }

    fn hold(&self, on: bool) {
        *self.held.0.lock().unwrap() = on;
        self.held.1.notify_all();
    }

    fn bytes(&self) -> Vec<u8> {
        self.mem.0.lock().unwrap().bytes.clone()
    }
}

impl Storage for Held {
    fn append(&mut self, bytes: &[u8]) -> R<()> {
        self.mem.append(bytes)
    }
    fn sync(&mut self) -> R<()> {
        let mut on = self.held.0.lock().unwrap();
        while *on {
            on = self.held.1.wait(on).unwrap();
        }
        drop(on);
        self.mem.sync()
    }
    fn read(&mut self) -> R<Vec<u8>> {
        self.mem.read()
    }
    fn truncate(&mut self, len: u64) -> R<()> {
        self.mem.truncate(len)
    }
}

fn world(store: Held, checkers: usize, deadline: Micros) -> (World, Vec<(Id, Id)>) {
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.tick = Duration::from_millis(10);
    cfg.checkers = checkers;
    cfg.deadline = deadline;
    let world = start(w.replica, toggles::rules(), store, cfg).expect("the world starts");
    (world, pairs)
}

/// A toggle of the body's own: switch it on, or else off (a fallback).
fn toggle(body: Id, thing: Id, sequence: u64, expiry: Micros) -> Intent {
    let n = |s: &str| Name::new(s).unwrap();
    Intent {
        actor: Actor::Soul(body),
        verb: n("r2:switch_on"),
        target: Some(Target::Node(thing)),
        parameters: BTreeMap::new(),
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry,
        resources: Vec::new(),
        fallbacks: vec![Fallback {
            verb: n("r2:switch_off"),
            target: Some(Target::Node(thing)),
            parameters: BTreeMap::new(),
            resources: Vec::new(),
        }],
        replaces: None,
        body: None,
        reflex: false,
    }
}

fn send(w: &World, i: &Intent) -> Receiver<Vec<u8>> {
    let (reply, rx) = channel();
    let bytes = encode(&i.to_value()).unwrap();
    assert!(w.door().arrive(bytes, reply));
    rx
}

/// The answer on `rx`. The deadline only stops a hung test: a loaded runner can take seconds per tick.
fn answer(rx: &Receiver<Vec<u8>>) -> Vec<u8> {
    rx.recv_timeout(Duration::from_secs(30)).expect("an answer")
}

/// (kind, field 4, entries) of an answer frame: kind 1 a receipt (intent id, entries), 2 a refusal (reason).
fn read(frame: &[u8]) -> (u64, Value, Vec<u64>) {
    let Value::Map(m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer")
    };
    let entries = match a.get(&5) {
        Some(Value::Array(e)) if a.get(&3) == Some(&Value::Uint(1)) => e
            .iter()
            .map(|v| match v {
                Value::Uint(n) => *n,
                _ => panic!("an entry"),
            })
            .collect(),
        _ => Vec::new(),
    };
    match a.get(&3) {
        Some(Value::Uint(k)) => (*k, a.get(&4).cloned().unwrap(), entries),
        other => panic!("a kind: {other:?}"),
    }
}

/// A frame without its times (O4's field 3): the answer as logged.
fn bare(frame: &[u8]) -> Vec<u8> {
    let Value::Map(mut m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    assert!(
        m.remove(&replica::intents::ANSWER_TIMES).is_some(),
        "a frame with its times"
    );
    encode(&Value::Map(m)).unwrap()
}

fn reason(frame: &[u8]) -> String {
    match read(frame) {
        (2, Value::Text(t), _) => t.as_str().to_owned(),
        other => panic!("a refusal, not {other:?}"),
    }
}

/// The log's entries caused by intent `id`, by sequence.
fn caused(log: &[u8], id: Id) -> Vec<u64> {
    recover(log)
        .unwrap()
        .records
        .iter()
        .filter(|r| !recorder::is_input(r))
        .flat_map(|r| Part::read(r).unwrap().effects)
        .filter(|e| e.envelope.cause == Cause::Intent(id))
        .map(|e| e.envelope.sequence)
        .collect()
}

#[test]
fn a3_no_answer_leaves_before_its_ticks_sync() {
    let store = Held::new(Vec::new());
    let (w, pairs) = world(store.clone(), 2, 10_000_000);
    store.hold(true);
    let rx = send(&w, &toggle(pairs[0].0, pairs[0].1, 1, now() + 60_000_000));
    assert!(
        rx.recv_timeout(Duration::from_millis(300)).is_err(),
        "no answer while the tick's sync is held"
    );
    store.hold(false);
    let (kind, id, entries) = read(&answer(&rx));
    assert_eq!(kind, 1, "a receipt once the sync returns");
    w.stop();
    let id = replica::effects::read_id(&id).unwrap();
    assert!(!entries.is_empty());
    assert_eq!(
        caused(&store.bytes(), id),
        entries,
        "the receipt names the log's entries"
    );
}

/// Catch-up owes more time on every reading, but complete ticks still give FIFO events a turn.
#[test]
fn a5995_overrun_services_expired_arrivals_and_stop_before_catching_up() {
    use std::sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    };

    const ANCHOR: Micros = 1_000_000;
    const PERIOD: Micros = 50_000;
    const ADVANCES: usize = 32;
    struct OverrunPace {
        startup: bool,
        entered: Option<Sender<()>>,
        gate: Arc<Barrier>,
        advances: Arc<AtomicUsize>,
        at: Micros,
    }
    impl Pace for OverrunPace {
        fn now(&mut self) -> Micros {
            if self.startup {
                self.startup = false;
                return self.at;
            }
            if let Some(entered) = self.entered.take() {
                entered.send(()).unwrap();
                self.gate.wait();
            } else if self.advances.load(Ordering::SeqCst) < ADVANCES {
                self.advances.fetch_add(1, Ordering::SeqCst);
                self.at += 2 * PERIOD;
            }
            self.at
        }
        fn sleep_until(&mut self, _: Micros) {}
    }

    let gate = Arc::new(Barrier::new(2));
    let advances = Arc::new(AtomicUsize::new(0));
    let (entered, ready) = channel();
    let seed = toggles::World::build(1, 1, 0);
    let (body, thing) = seed.pairs[0];
    let store = Held::new(Vec::new());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.tick = Duration::from_micros(PERIOD as u64);
    cfg.rate = Some((1, 1));
    // Every tick states, so none of the parts counted below is a stop's own (#11928).
    cfg.state_every = 0;
    cfg.clock = Some(Box::new(OverrunPace {
        startup: true,
        entered: Some(entered),
        gate: Arc::clone(&gate),
        advances: Arc::clone(&advances),
        at: ANCHOR,
    }));
    let world = start(seed.replica, toggles::rules(), store.clone(), cfg).unwrap();
    ready.recv_timeout(Duration::from_secs(30)).unwrap();
    let (reply, replies) = channel();
    for sequence in 1..=3 {
        let intent = toggle(body, thing, sequence, 1);
        assert!(
            world
                .door()
                .arrive(encode(&intent.to_value()).unwrap(), reply.clone())
        );
    }
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: 0, done }).unwrap();
    world.events.send(Event::Stop).unwrap();
    let beat = Arc::clone(&world.beat);
    gate.wait();
    // Join before any behavioral assertion: the finite script lets the old draining loop stop too.
    world.stop();

    let first = ANCHOR / PERIOD;
    assert_eq!(
        ran.try_recv().unwrap().tick,
        first + 3,
        "report follows the fourth completed tick"
    );
    assert_eq!(
        beat.read().0,
        first + 4,
        "Stop follows the fifth completed tick"
    );
    let used = advances.load(Ordering::SeqCst);
    assert!(
        used < ADVANCES,
        "Stop was serviced while the clock still advanced"
    );
    assert!(
        ANCHOR + used as Micros * 2 * PERIOD > (beat.read().0 + 1) * PERIOD,
        "Stop was serviced with ticks still owed"
    );
    let frames: Vec<_> = replies.try_iter().collect();
    assert_eq!(frames.len(), 3, "every queued expired intent is answered");
    for (frame, sequence) in frames.iter().zip(1..=3) {
        assert_eq!(reason(frame), "intent.expired");
        let Value::Map(frame) = decode(frame).unwrap().value else {
            panic!("frame")
        };
        let Some(Value::Map(answer)) = frame.get(&2) else {
            panic!("answer")
        };
        assert_eq!(
            answer.get(&1),
            Some(&Value::Map(
                [(1, Value::Uint(1)), (2, body.to_value())].into()
            ))
        );
        assert_eq!(
            answer.get(&2),
            Some(&Value::Uint(sequence)),
            "attributed FIFO reply"
        );
    }
    let parts: Vec<_> = recover(&store.bytes())
        .unwrap()
        .records
        .iter()
        .filter(|r| !recorder::is_input(r))
        .map(|r| Part::read(r).unwrap())
        .collect();
    let ticks: Vec<_> = parts
        .iter()
        .filter_map(|p| match p.rest.get(&TICK) {
            Some(Value::Uint(n)) => Some(*n as i64),
            _ => None,
        })
        .collect();
    assert_eq!(
        ticks,
        (first..=first + 3).collect::<Vec<_>>(),
        "consecutive journal ticks; final idle tick needs no record"
    );
    for part in parts {
        let Some(Value::Uint(n)) = part.rest.get(&TICK) else {
            continue;
        };
        for effect in part.effects {
            assert_eq!(
                effect.envelope.at,
                *n as Micros * PERIOD,
                "the unchanged mapped tick start"
            );
        }
    }
}

#[test]
fn a4_a_repeat_gets_its_answer_an_old_one_is_stale_and_an_expiry_leaves_a_gap() {
    let store = Held::new(Vec::new());
    let (w, pairs) = world(store.clone(), 2, 10_000_000);
    let (body, thing) = pairs[1];
    let later = now() + 60_000_000;
    let first = answer(&send(&w, &toggle(body, thing, 1, later)));
    assert_eq!(read(&first).0, 1);
    let again = answer(&send(&w, &toggle(body, thing, 1, later)));
    assert_eq!(
        bare(&again),
        bare(&first),
        "the kept answer (its times are its own)"
    );
    let gone = answer(&send(&w, &toggle(body, thing, 2, 1)));
    assert_eq!(reason(&gone), "intent.expired");
    let next = answer(&send(&w, &toggle(body, thing, 3, later)));
    assert_eq!(read(&next).0, 1, "the gap is accepted");
    for s in 4..=(4 + sim::commit::acts::KEPT as u64) {
        answer(&send(&w, &toggle(body, thing, s, later)));
    }
    let old = answer(&send(&w, &toggle(body, thing, 3, later)));
    assert_eq!(reason(&old), "intent.stale-seq");
    let kept = answer(&send(&w, &toggle(body, thing, 20, later)));
    w.stop();

    // A restart replays the log: the repeat gets the same answer, and a new intent a new id.
    let (w, _) = world(Held::new(store.bytes()), 2, 10_000_000);
    let again = answer(&send(&w, &toggle(body, thing, 20, later)));
    assert_eq!(bare(&again), bare(&kept), "kept across a restart");
    let (k, id, _) = read(&answer(&send(&w, &toggle(body, thing, 21, later))));
    assert_eq!(k, 1);
    assert_ne!(id, read(&kept).1, "an id is never minted twice");
    w.stop();
}

#[test]
fn a5_words_never_reach_the_log() {
    let store = Held::new(Vec::new());
    let (w, pairs) = world(store.clone(), 2, 10_000_000);
    let words = "meet me by the well at noon";
    let mut i = toggle(pairs[2].0, pairs[2].1, 1, now() + 60_000_000);
    let said = Value::Map([(23, Value::Bytes(words.as_bytes().to_vec()))].into());
    i.parameters.insert(1, said);
    // Kept in K16's store and logged by reference (V1b, #3361): the act goes on as any other.
    assert_eq!(read(&answer(&send(&w, &i))).0, 1);
    w.stop();
    let log = store.bytes();
    let records = recover(&log).unwrap().records;
    let refs: Vec<_> = records
        .iter()
        .flat_map(|r| replica::audience::references(&decode(r).unwrap().value))
        .collect();
    assert!(!refs.is_empty(), "the intent is logged with its reference");
    assert!(
        !log.windows(words.len()).any(|b| b == words.as_bytes()),
        "none of the words' bytes are in the log"
    );
}

/// #9986: after a restore, new words never take a number that was used before, whichever of the words' file and the
/// log goes further, and also on a machine whose clock is slow.
#[test]
fn a9986_words_never_take_a_number_that_was_used_before() {
    /// The machine's clock, 20 s slow.
    struct Slow(Real);
    const SLOW: Micros = 20_000_000;
    impl Pace for Slow {
        fn now(&mut self) -> Micros {
            self.0.now_us() - SLOW
        }
        fn sleep_until(&mut self, t: Micros) {
            self.0.sleep_until(t + SLOW);
        }
    }
    let scope = words::scope(LINEAGE);
    // Starts a world on `log` and the words' file `text`, says something, and gives the highest number in the log.
    let say = |log: &Held, text: &Mem, sequence: u64, slow: bool| {
        let kept = Store::open_mem(text.clone(), Mem::default(), Minter::new(scope)).unwrap();
        let w = toggles::World::build(1, 4, 0);
        let (body, thing) = w.pairs[2];
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.tick = Duration::from_millis(10);
        cfg.deadline = 10_000_000;
        cfg.text = Some(Arc::new(kept));
        if slow {
            cfg.clock = Some(Box::new(Slow(Real::start())));
        }
        let w = start(w.replica, toggles::rules(), log.clone(), cfg).expect("the world starts");
        let mut i = toggle(body, thing, sequence, now() + 60_000_000);
        let said = Value::Map([(23, Value::Bytes(b"by the well".to_vec()))].into());
        i.parameters.insert(1, said);
        assert_eq!(read(&answer(&send(&w, &i))).0, 1);
        w.stop();
        let records = recover(&log.bytes()).unwrap().records;
        let refs = records
            .iter()
            .flat_map(|r| replica::audience::references(&decode(r).unwrap().value));
        refs.filter(|r| r.scope() == scope)
            .map(|r| r.counter())
            .max()
            .expect("the words' reference")
    };
    let before = u64::try_from(now()).unwrap();
    let log = Held::new(Vec::new());
    let first = say(&log, &Mem::default(), 1, false);
    assert!(first >= before);
    // The log goes further than the file.
    let log = Held::new(log.bytes());
    let second = say(&log, &Mem::default(), 2, true);
    assert!(second > first, "{second} after {first}");
    // The file goes further than the log, and than the clock.
    let text = Mem::default();
    let far = Minter::at(scope, before + 3_600_000_000);
    let kept = Store::open_mem(text.clone(), Mem::default(), far).unwrap();
    let author = Id::new(LINEAGE, 1).unwrap();
    let last = kept.write(b"later", Audience::Everyone, author);
    drop(kept);
    let third = say(&Held::new(Vec::new()), &text, 1, false);
    assert!(third > last.unwrap().counter());
}

/// #4134: an intent's words are queued and the clock ticks on while their sync is held; its answer and its tick's
/// records wait for the words, so a sync that never returns leaves the log with no reference to them, and the
/// failed store halts the answers thread by name ([`Config::halted`]).
#[test]
fn a4134_the_clock_ticks_on_while_the_words_sync_is_held() {
    let store = Held::new(Vec::new());
    let text = Mem::default();
    let words_store = Store::open_mem(
        text.clone(),
        Mem::default(),
        Minter::new(words::scope(LINEAGE)),
    )
    .unwrap();
    {
        let mut d = text.0.lock().unwrap();
        d.stall_sync = Some(d.syncs + 1);
    }
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.tick = Duration::from_millis(10);
    cfg.deadline = 10_000_000;
    cfg.text = Some(Arc::new(words_store));
    let (halt, halted) = channel();
    cfg.halted = Some(Box::new(move |why| {
        let _ = halt.send(why);
    }));
    let w = start(w.replica, toggles::rules(), store.clone(), cfg).expect("the world starts");
    let mut i = toggle(pairs[2].0, pairs[2].1, 1, now() + 60_000_000);
    let said = Value::Map([(23, Value::Bytes(b"by the well".to_vec()))].into());
    i.parameters.insert(1, said);
    let rx = send(&w, &i);
    // On the world, not the wall clock (a loaded machine runs fewer 10 ms ticks in a fixed sleep): the words' sync
    // is held, then the clock runs ten more ticks while it is.
    let until = Instant::now() + Duration::from_secs(10);
    let held = || {
        let d = text.0.lock().unwrap();
        d.stall_sync.is_some_and(|n| d.syncs >= n)
    };
    while !held() {
        assert!(Instant::now() < until, "the words' sync is asked for");
        thread::sleep(Duration::from_millis(5));
    }
    let from = w.beat.read().0;
    while w.beat.read().0 < from + 10 {
        assert!(
            Instant::now() < until,
            "the clock ticks on: tick {from} to {}",
            w.beat.read().0
        );
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        rx.try_recv().is_err(),
        "no answer before its words are on the disk"
    );
    text.0.lock().unwrap().power_cut(0);
    // The failed store ends the answers thread by name, for the process to end (`worldd serve`).
    let why = halted
        .recv_timeout(Duration::from_secs(10))
        .expect("halted");
    assert!(why.starts_with("the text store failed"), "{why}");
    w.stop();
    assert!(
        rx.try_recv().is_err(),
        "words never on the disk are never answered"
    );
    let records = recover(&store.bytes()).unwrap().records;
    assert!(
        records
            .iter()
            .all(|r| replica::audience::references(&decode(r).unwrap().value).is_empty()),
        "the log holds no reference to words a crash lost"
    );
}

fn ask(w: &World, m: BTreeMap<u64, Value>) -> BTreeMap<u64, Value> {
    let (reply, rx) = channel();
    let bytes = encode(&Value::Map(m)).unwrap();
    assert!(w.door().arrive(bytes, reply));
    let Value::Map(a) = decode(&answer(&rx)).unwrap().value else {
        panic!("a map")
    };
    a
}

/// R5b A1 (#3164), the world's end: a client compares and descends through sync frames alone.
fn sync_by_frames(w: &World, copy: &mut sync::Copy, place: Id) -> sync::Synced {
    // Asked as the world, which is told every field: its copy's root is the world's own. An asker with no name
    // is nobody, and its copy is without the fields a kind keeps to some.
    let world =
        Value::Bytes(replica::encode::encode(&Value::Map([(1, Value::Uint(3))].into())).unwrap());
    let a = ask(
        w,
        BTreeMap::from([
            (wire::ASK, Value::Uint(1)),
            (wire::IDS, Value::Array(vec![])),
            (wire::ACTOR, world.clone()),
        ]),
    );
    assert_eq!(a.get(&wire::ASK), Some(&Value::Uint(1)));
    let (ids, hashes) = sync::read_hashes(&a).unwrap();
    assert_eq!(ids, vec![place], "granted the place");
    let mut d = copy.compare(&ids, hashes);
    loop {
        let asked = copy.ask(&mut d, wire::RECORDS_MOST);
        if asked.is_empty() {
            return copy.finish(d).unwrap();
        }
        let hs = asked.iter().cloned().map(Value::Bytes).collect();
        let a = ask(
            w,
            BTreeMap::from([
                (wire::ASK, Value::Uint(2)),
                (wire::RECORDS, Value::Array(hs)),
                (wire::ACTOR, world.clone()),
            ]),
        );
        copy.take(&mut d, &asked, sync::read_records(&a).unwrap())
            .unwrap();
    }
}

/// #10015: what the sync thread worked out for a Soul goes by the gateway's word, which the clock thread hands on:
/// never while its client is here, and once it is not, or the gateway itself has gone, after its time.
#[test]
#[allow(clippy::disallowed_methods)] // the test's seal clock starts at the machine's now, off the world's clock
fn a_souls_redaction_goes_by_the_gateways_word() {
    use replica::rules::json::{Value as Json, parse};
    use std::sync::atomic::{AtomicU64, Ordering};
    let w = toggles::World::build(1, 1, 0);
    // The lamps' kind made a closed container, so a Soul's copy is not the world's own.
    let mut rules = toggles::rules();
    let kinds = (rules.kinds.obj().unwrap().iter()).map(|(kind, entry)| {
        let mut entry = entry.obj().unwrap().to_vec();
        let closed = r#"{"audience": {"rule": "creator"}, "fields": []}"#;
        entry.push(("closed".into(), parse(closed).unwrap()));
        (kind.clone(), Json::Obj(entry))
    });
    rules.kinds = Json::Obj(kinds.collect()).into();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    let (from, passed) = (Instant::now(), Arc::new(AtomicU64::new(0)));
    let clock = Arc::clone(&passed);
    cfg.seal_clock = Some(Arc::new(move || {
        from + Duration::from_secs(clock.load(Ordering::SeqCst))
    }));
    let world = start(w.replica, rules, Held::new(Vec::new()), cfg).expect("the world starts");
    let soul = Id::new(Scope([9; 16]), 1).unwrap();
    let key = Value::Map([(1, Value::Uint(1)), (2, soul.to_value())].into());
    let key = Value::Bytes(encode(&key).unwrap());
    let asks = || {
        let a = ask(
            &world,
            BTreeMap::from([
                (wire::ASK, Value::Uint(1)),
                (wire::IDS, Value::Array(vec![])),
                (wire::ACTOR, key.clone()),
            ]),
        );
        assert!(a.contains_key(&wire::IDS), "{a:?}");
    };
    // `word`, taken by the clock thread, then how many redactions are held once the time has passed.
    let mut tick = 0;
    let held = || {
        let (to, held) = channel();
        world.syncs.send(ToSync::Held(to)).unwrap();
        held.recv().unwrap()
    };
    let mut after = |word: Event| {
        tick += 1;
        world.events.send(word).unwrap();
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        // The sync thread has taken the word before the time passes.
        held();
        passed.fetch_add(syncs::KEPT_FOR.as_secs(), Ordering::SeqCst);
        held()
    };
    asks();
    let here = |whole| Event::Presence(1, vec![(soul, true)], whole);
    assert_eq!(after(here(true)), 1, "its client is here");
    assert_eq!(after(Event::Presence(1, vec![(soul, false)], false)), 0);
    asks();
    assert_eq!(after(here(false)), 1, "made again, its client back");
    assert_eq!(after(Event::PresenceEnded(1)), 0, "the gateway has gone");
    world.stop();
}

#[test]
fn r5b_a1_answers_sync_requests_for_the_granted_place() {
    let roots = std::env::temp_dir().join(format!("worldd-r5b-roots-{}", std::process::id()));
    let _ = std::fs::remove_file(&roots);
    let built = toggles::World::build(1, 4, 0);
    let (place, pairs) = (built.replica.header().zone, built.pairs.clone());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.tick = Duration::from_millis(10);
    cfg.roots = Some(File::create(&roots).unwrap());
    let w = start(built.replica, toggles::rules(), Mem::default(), cfg).unwrap();
    let mut copy = sync::Copy::default();
    let first = sync_by_frames(&w, &mut copy, place);
    assert_eq!(
        first.held, 10,
        "the place, its room, four bodies and their four toggles"
    );
    assert_eq!(first.fetched, 10);
    let receipt = answer(&send(
        &w,
        &toggle(pairs[0].0, pairs[0].1, 1, now() + 60_000_000),
    ));
    assert_eq!(read(&receipt).0, 1, "a receipt");
    let s = sync_by_frames(&w, &mut copy, place);
    assert_eq!(
        (s.changed, s.fetched, s.held),
        (1, 3, 10),
        "the place, the room and the one toggle switched"
    );
    let said = std::fs::read_to_string(&roots).unwrap();
    let last = said
        .lines()
        .last()
        .expect("a line for the tick that switched it");
    let hex: String = copy.roots()[&place]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        last.split(' ').nth(1),
        Some(hex.as_str()),
        "the world's hash"
    );
    let refused = ask(
        &w,
        BTreeMap::from([
            (wire::ASK, Value::Uint(3)),
            (wire::RECORDS, Value::Array(vec![Value::Uint(1)])),
        ]),
    );
    assert!(
        matches!(refused.get(&wire::REFUSED), Some(Value::Text(n)) if n.as_str() == "sync-ask")
    );
    let other = Id::new(Scope([9; 16]), 1).unwrap();
    let a = ask(
        &w,
        BTreeMap::from([
            (wire::ASK, Value::Uint(4)),
            (wire::IDS, Value::Array(vec![other.to_value()])),
        ]),
    );
    assert_eq!(sync::read_hashes(&a).unwrap().1, vec![None], "not granted");
    w.stop();
    let _ = std::fs::remove_file(&roots);
}

/// World time the hand clock starts at ([`by_hand`]).
const HAND0: Micros = 1_800_000_000_000_000;

/// A clock the test moves (#6602): world time stands where the test last set it, so a deadline is reached when
/// the test says, however slowly the runner goes. The world runs free on it, as on the machine's clock.
fn by_hand() -> (Arc<Mutex<Micros>>, Box<dyn Pace + Send>) {
    let clock = Arc::new(Mutex::new(HAND0));
    (Arc::clone(&clock), Box::new(Stepped(Arc::clone(&clock))))
}

/// Sets the hand clock to `t` and returns once the world has run every tick due by it. A free-running loop runs at
/// most one tick, then takes one event, so two reports in a row that name the same tick mean none was left due.
/// An intent sent before a call that leaves the clock where it stood is in hand by its return, and is taken at
/// the next tick the clock reaches; one sent just before the clock moves may be taken a tick later.
fn run_until(w: &World, clock: &Mutex<Micros>, t: Micros) {
    *clock.lock().unwrap() = t;
    let report = || {
        let (done, ran) = channel();
        w.events.send(Event::RunTo { tick: 0, done }).unwrap();
        ran.recv_timeout(Duration::from_secs(30))
            .expect("a report")
            .tick
    };
    let mut last = report();
    loop {
        let tick = report();
        if tick == last {
            return;
        }
        last = tick;
    }
}

/// Whether `rx` is still without an answer. Only ever a pass on a slow runner, never a false failure: the clock
/// stands short of the deadline, so an answer here is the world's own.
fn still_open(rx: &Receiver<Vec<u8>>) -> bool {
    rx.recv_timeout(Duration::from_millis(100)).is_err()
}

/// An act no checker answers ends `act.timed-out` at its deadline, by world time (#6602: on a clock the test
/// moves, so a loaded runner's late ticks neither hurry nor miss it).
#[test]
fn an_act_no_checker_answers_ends_timed_out_at_its_deadline() {
    const DEADLINE: Micros = 100_000;
    let (clock, pace) = by_hand();
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.tick = Duration::from_millis(10);
    cfg.checkers = 0;
    cfg.deadline = DEADLINE;
    cfg.clock = Some(pace);
    let world = start(w.replica, toggles::rules(), Held::new(Vec::new()), cfg).unwrap();
    // The start's tick runs first, then the act is taken at the next: after HAND0, by HAND0 + 10 ms.
    run_until(&world, &clock, HAND0);
    let rx = send(
        &world,
        &toggle(pairs[3].0, pairs[3].1, 1, HAND0 + 60_000_000),
    );
    // The clock unmoved: the act is in hand before the next tick can run.
    run_until(&world, &clock, HAND0);
    run_until(&world, &clock, HAND0 + 10_000);
    // Its deadline is after HAND0 + 100 ms: still open there.
    run_until(&world, &clock, HAND0 + DEADLINE);
    assert!(still_open(&rx), "open until its deadline");
    // And by HAND0 + 110 ms: ended at that tick.
    run_until(&world, &clock, HAND0 + DEADLINE + 10_000);
    assert_eq!(reason(&answer(&rx)), TIMED_OUT);
    world.stop();
}

/// #8792: the heartbeat of a world whose clock thread still loads (held here as it makes its bodies) says the loop
/// has not begun, so the watchdog counts no stall; from the loop's beginning its time is that beginning's.
#[test]
fn a_world_loading_its_bodies_has_not_begun_to_tick() {
    let long = Duration::from_secs(30);
    let (held, loading) = channel();
    let (go, release) = channel::<()>();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_: &Placed| {
        held.send(()).unwrap();
        let _ = release.recv();
        Err(Refusal {
            name: "test.no-bodies",
            detail: "held, then none".into(),
        })
    }));
    let w = toggles::World::build(1, 1, 0);
    let world = start(w.replica, toggles::rules(), Held::new(Vec::new()), cfg).unwrap();
    loading.recv_timeout(long).unwrap();
    assert!(!world.beat.begun(), "it loads");
    assert_eq!(world.beat.read().0, -1);
    let loaded = world.real.now_us();
    go.send(()).unwrap();
    let end = Instant::now() + long;
    while !world.beat.begun() {
        assert!(Instant::now() < end, "its loop begins");
        thread::sleep(Duration::from_millis(1));
    }
    let (tick, at) = world.beat.read();
    assert!(
        at >= loaded,
        "tick {tick}: counted from {at}, loaded after {loaded}"
    );
    world.stop();
}

/// #8614: an act taken by a clock that is behind keeps its whole open time. The clock is moved 2 s on in one step,
/// as a slow start or a held clock thread leaves it, so the owed ticks run back to back, each at its own past
/// start, and the first of them takes the act. Counted from that tick's start, its deadline was 1.9 s behind the
/// clock: the catch-up ended it `act.timed-out` at once, before a check off the clock could come back (a creator's
/// edit sent as a loaded machine's world came up). It is open for its deadline from the newest tick due.
#[test]
fn an_act_taken_while_the_clock_catches_up_is_open_for_its_deadline_from_the_newest_tick_due() {
    const DEADLINE: Micros = 100_000;
    const BEHIND: Micros = 2_000_000;
    let (clock, pace) = by_hand();
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.tick = Duration::from_millis(10);
    cfg.checkers = 0;
    cfg.deadline = DEADLINE;
    cfg.clock = Some(pace);
    let world = start(w.replica, toggles::rules(), Held::new(Vec::new()), cfg).unwrap();
    run_until(&world, &clock, HAND0);
    let rx = send(
        &world,
        &toggle(pairs[3].0, pairs[3].1, 1, HAND0 + 60_000_000),
    );
    // The clock unmoved: the act is in hand before the next tick can run.
    run_until(&world, &clock, HAND0);
    // 200 ticks owed at once: the first takes the act, and the rest run past its start by 2 s.
    run_until(&world, &clock, HAND0 + BEHIND);
    assert!(still_open(&rx), "open after the catch-up");
    // The newest tick due as it was taken started at HAND0 + 2 s: open until the tick 100 ms after that one.
    run_until(&world, &clock, HAND0 + BEHIND + DEADLINE - 10_000);
    assert!(still_open(&rx), "open until its deadline");
    run_until(&world, &clock, HAND0 + BEHIND + DEADLINE);
    assert_eq!(reason(&answer(&rx)), TIMED_OUT);
    world.stop();
}

/// A hand clock that jumps by itself after a number of reads, so a test says between which two of them it moves.
struct Jumps {
    clock: Arc<Mutex<Micros>>,
    /// The reads left before the jump, and where it goes.
    jump: Arc<Mutex<Option<(u32, Micros)>>>,
}

impl Pace for Jumps {
    fn now(&mut self) -> Micros {
        let mut jump = self.jump.lock().unwrap();
        match jump.as_mut() {
            Some((0, to)) => {
                *self.clock.lock().unwrap() = *to;
                *jump = None;
            }
            Some((left, _)) => *left -= 1,
            None => {}
        }
        *self.clock.lock().unwrap()
    }

    fn sleep_until(&mut self, _: Micros) {}
}

/// #8777: #8614's promise holds wherever in its loop the clock thread stands as the clock moves on. The thread is
/// held with the act in hand, and the clock jumps 2 s after the thread's next 0, 1 or 2 reads of it. The loop once
/// read how far the clock had got and then, again, which ticks were due: a jump between the two ended the act at
/// once. Both are one reading now.
#[test]
fn an_act_in_hand_as_the_clock_jumps_is_open_after_the_catch_up_whichever_read_sees_the_jump() {
    const BEHIND: Micros = 2_000_000;
    let mut open = Vec::new();
    for reads in 0..3 {
        let clock = Arc::new(Mutex::new(HAND0));
        let jump = Arc::new(Mutex::new(None));
        let w = toggles::World::build(1, 4, 0);
        let pairs = w.pairs.clone();
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.tick = Duration::from_millis(10);
        cfg.checkers = 0;
        cfg.deadline = 100_000;
        cfg.clock = Some(Box::new(Jumps {
            clock: Arc::clone(&clock),
            jump: Arc::clone(&jump),
        }));
        let world = start(w.replica, toggles::rules(), Held::new(Vec::new()), cfg).unwrap();
        run_until(&world, &clock, HAND0);
        let rx = send(
            &world,
            &toggle(pairs[3].0, pairs[3].1, 1, HAND0 + 60_000_000),
        );
        let (held, is_held) = channel();
        let (release, until) = channel();
        world
            .events
            .send(Event::Hold {
                held,
                release: until,
            })
            .unwrap();
        // Held behind the act: the thread has taken it, and reads the clock next at the top of its loop.
        is_held.recv().expect("the clock thread held");
        *jump.lock().unwrap() = Some((reads, HAND0 + BEHIND));
        release.send(()).unwrap();
        while jump.lock().unwrap().is_some() {
            thread::yield_now();
        }
        run_until(&world, &clock, HAND0 + BEHIND);
        let is_open = still_open(&rx);
        println!("#8777: the clock jumped after {reads} reads: open after the catch-up: {is_open}");
        open.push(is_open);
        world.stop();
    }
    assert_eq!(
        open, [true; 3],
        "open after the catch-up, by the reads before the jump"
    );
}

/// The creators whose worlds' edit checkers hold each job before checking it (#6285): an edit whose check cannot
/// finish. Keyed by the creator, so no other test's checker is held.
static HELD: Mutex<BTreeSet<Id>> = Mutex::new(BTreeSet::new());

/// Whether the edit checker of `creator`'s world holds its jobs ([`HELD`]).
pub(super) fn held(creator: Id) -> bool {
    HELD.lock()
        .unwrap_or_else(|p| p.into_inner())
        .contains(&creator)
}

/// The creators whose worlds' edit checkers panic in the next undo they check (#10197).
static BREAKS: Mutex<BTreeSet<Id>> = Mutex::new(BTreeSet::new());

/// Whether the edit checker of `creator`'s world panics now ([`BREAKS`]): once each time it is asked to.
pub(super) fn breaks(creator: Id) -> bool {
    BREAKS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(&creator)
}

/// How many checked edits the edit checker of each creator's world has put on its clock's queue (#8670), and the
/// word that one more was. Keyed by the creator, so a test reads its own world's alone.
static SENT: (Mutex<BTreeMap<Id, u64>>, Condvar) = (Mutex::new(BTreeMap::new()), Condvar::new());

/// The edit checker of `creator`'s world has just put a checked edit on its clock's queue ([`SENT`]).
pub(super) fn sent(creator: Id) {
    *SENT
        .0
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .entry(creator)
        .or_default() += 1;
    SENT.1.notify_all();
}

/// Returns once the edit checker of `creator`'s world has put `n` checked edits on its clock's queue. The bound
/// only stops a hung test.
fn sent_wait(creator: Id, n: u64) {
    let (sent, _) = SENT
        .1
        .wait_timeout_while(
            SENT.0.lock().unwrap_or_else(|p| p.into_inner()),
            Duration::from_secs(30),
            |sent| sent.get(&creator).copied().unwrap_or(0) < n,
        )
        .unwrap_or_else(|p| p.into_inner());
    assert!(
        sent.get(&creator).copied().unwrap_or(0) >= n,
        "the checker sent its result"
    );
}

/// #6285 A2, on a world whose act deadline is the served 10 s and whose edit checker is held (no check comes
/// back): a creator's edit is answered `act.timed-out` by 8 s of world time, 2 s inside the 10 s its client waits
/// (`EDIT_WITHIN`), so the refusal reaches it. At the act's own 10 s the client had stopped listening and the edit
/// was lost with no reason. An ordinary act (no checker answers it) and a bulk edit (over `INTENT_MOST`, waited
/// 120 s) stay open past 8 s, to their 10 s. The world runs on a clock the test moves (#6602), so a loaded runner's
/// late ticks never carry the edit past 10 s.
#[test]
fn an_edit_whose_check_is_late_is_answered_while_its_creator_still_waits() {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref, Spot};
    let (clock, pace) = by_hand();
    let w = toggles::World::build(1, 4, 0);
    let (body, thing) = w.pairs[0];
    let tree = w.replica.tree();
    let room = tree
        .children(tree.root())
        .and_then(|c| c.first())
        .and_then(|h| tree.node(*h))
        .map(|n| n.id())
        .expect("a room");
    let kinds = toggles::kinds();
    let item = kinds
        .keys()
        .find(|k| k.starts_with("souls:item@"))
        .map(|k| Name::new(k).unwrap())
        .unwrap();
    let creator = Id::new(Scope([0xc6; 16]), 6285).unwrap();
    // Held until the test ends, however it ends: a held checker never lets its world stop.
    struct Release(Id);
    impl Drop for Release {
        fn drop(&mut self) {
            HELD.lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(&self.0);
        }
    }
    HELD.lock().unwrap().insert(creator);
    let release = Release(creator);
    let mut cfg = Config::new(LINEAGE, 1);
    assert_eq!(cfg.deadline, 10_000_000, "the served act deadline");
    cfg.checkers = 0;
    cfg.measures = false;
    cfg.clock = Some(pace);
    cfg.edits = Some(edit::World { creator, kinds });
    let world = start(w.replica, toggles::rules(), Held::new(Vec::new()), cfg).unwrap();
    let edit = |sequence: u64, words: usize| {
        let mut fields = BTreeMap::new();
        if words > 0 {
            fields.insert(900, Value::Bytes(vec![b'w'; words]));
        }
        Intent {
            actor: Actor::Creator(creator),
            verb: Name::new(VERB).unwrap(),
            target: None,
            parameters: parameters(&[Op::Place {
                name: 1,
                kind: item.clone(),
                parent: Ref::Node(room),
                at: Spot {
                    slot: None,
                    position: Vec3::new(1_000_000, 0, 0),
                    orientation: Quat::IDENTITY,
                    support: Support::None,
                },
                audience: Audience::Everyone,
                fields,
            }]),
            sequence,
            basis: Version {
                lineage: LINEAGE,
                zone: Id::new(LINEAGE, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        }
    };
    let (small, bulk) = (edit(1, 0), edit(2, 6_000));
    assert!(encode(&small.to_value()).unwrap().len() as u64 <= INTENT_MOST);
    assert!(encode(&bulk.to_value()).unwrap().len() as u64 > INTENT_MOST);
    // The start's tick runs first, then all three are taken at the next: after HAND0, by HAND0 + its tick.
    let tick = Config::new(LINEAGE, 1).tick.as_micros() as Micros;
    run_until(&world, &clock, HAND0);
    let small = send(&world, &small);
    let bulk = send(&world, &bulk);
    let act = send(&world, &toggle(body, thing, 1, i64::MAX));
    // The clock unmoved: all three are in hand before the next tick can run.
    run_until(&world, &clock, HAND0);
    run_until(&world, &clock, HAND0 + tick);
    // The edit: open to 8 s (its deadline), `act.timed-out` from then and before 10 s, while the other two are
    // still open.
    run_until(&world, &clock, HAND0 + EDIT_ANSWERED_WITHIN);
    assert!(still_open(&small), "the edit is open to its 8 s");
    run_until(&world, &clock, HAND0 + EDIT_ANSWERED_WITHIN + tick);
    assert_eq!(
        reason(&answer(&small)),
        TIMED_OUT,
        "the late edit is refused by name, inside the client's 10 s wait"
    );
    assert!(still_open(&bulk), "the bulk edit is still open");
    assert!(still_open(&act), "the act is still open");
    // The bulk edit and the act: at their 10 s.
    run_until(&world, &clock, HAND0 + 10_000_000);
    assert!(still_open(&bulk), "the bulk edit stays open to its 10 s");
    assert!(still_open(&act), "the act stays open to its 10 s");
    run_until(&world, &clock, HAND0 + 10_000_000 + tick);
    for (what, rx) in [("bulk edit", &bulk), ("act", &act)] {
        assert_eq!(reason(&answer(rx)), TIMED_OUT, "{what}");
    }
    drop(release);
    world.stop();
}

// --- #8670: a creator's edit whose check comes back late, in a free run and in its lockstep replay. -----------

/// What a run of #8670's edit left, read from its log: the edit's answer (a receipt's entries, or a refusal's
/// name), the tick whose part holds the answer, the last state hash logged and the effects' hash.
#[derive(Debug, PartialEq)]
struct LateCheck {
    answer: Result<Vec<u64>, String>,
    answered_at: u64,
    state: Vec<u8>,
    effects: [u8; 32],
}

/// The edit's intent as the recorder kept it: the tick that took it and its bytes (the answer row's field 5).
fn late_check_taken(log: &[u8]) -> (i64, Vec<u8>) {
    let records = recover(log).unwrap().records;
    let ticks: Vec<u64> = recorder::inputs(&records)
        .unwrap()
        .into_iter()
        .filter(|(_, inputs)| inputs.iter().any(|i| matches!(i, Input::Intent { .. })))
        .map(|(tick, _)| tick)
        .collect();
    assert_eq!(ticks.len(), 1, "one intent recorded");
    let (_, _, row) = late_check_row(log);
    (ticks[0] as i64, encode(&row[&5]).unwrap())
}

/// The one answer row a #8670 log holds, with its part's tick and state hash.
fn late_check_row(log: &[u8]) -> (u64, Vec<u8>, BTreeMap<u64, Value>) {
    let mut rows = Vec::new();
    for r in recover(log)
        .unwrap()
        .records
        .iter()
        .filter(|r| !recorder::is_input(r))
    {
        let part = Part::read(r).unwrap();
        let (Some(Value::Uint(tick)), Some(Value::Bytes(state))) =
            (part.rest.get(&TICK), part.rest.get(&STATE))
        else {
            continue;
        };
        if let Some(Value::Array(answered)) = part.rest.get(&ANSWERED) {
            for row in answered {
                let Value::Map(m) = row else {
                    panic!("an answer row")
                };
                rows.push((*tick, state.clone(), m.clone()));
            }
        }
    }
    assert_eq!(rows.len(), 1, "one answer logged");
    rows.remove(0)
}

/// The recorder's `Late` inputs in `log`, by tick.
fn late_inputs(log: &[u8]) -> Vec<(u64, u64)> {
    recorder::inputs(&recover(log).unwrap().records)
        .unwrap()
        .into_iter()
        .flat_map(|(tick, inputs)| {
            inputs.into_iter().filter_map(move |i| match i {
                Input::Late { due } => Some((tick, due)),
                _ => None,
            })
        })
        .collect()
}

/// The last state hash `log` holds.
fn late_check_state(log: &[u8]) -> Vec<u8> {
    recover(log)
        .unwrap()
        .records
        .iter()
        .filter(|r| !recorder::is_input(r))
        .filter_map(|r| match Part::read(r).unwrap().rest.get(&STATE) {
            Some(Value::Bytes(b)) => Some(b.clone()),
            _ => None,
        })
        .next_back()
        .expect("a part with a state")
}

fn late_check_read(log: &[u8], frame: &[u8]) -> LateCheck {
    let (answered_at, _, row) = late_check_row(log);
    let Some(Value::Bytes(logged)) = row.get(&4) else {
        panic!("the answer row's frame")
    };
    assert_eq!(logged, frame, "the log holds the answer as sent");
    let answer = match read(frame) {
        (1, _, entries) => Ok(entries),
        (2, Value::Text(t), _) => Err(t.as_str().to_owned()),
        other => panic!("an answer, not {other:?}"),
    };
    LateCheck {
        answer,
        answered_at,
        state: late_check_state(log),
        effects: recorder::effect_hash(&recover(log).unwrap().records),
    }
}

/// Two Souls' acts taken at one lockstep tick, their checks handed back in the order `back` gives (the test is the
/// checker pool: the world has none), and the next tick run. The log.
fn two_acts_checked(back: [usize; 2]) -> Vec<u8> {
    let w = toggles::World::build(1, 2, 0);
    let (pairs, copy, rules) = (w.pairs.clone(), w.replica.frozen(), toggles::rules());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.checkers = 0;
    let store = Held::new(Vec::new());
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let run = |tick| {
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv_timeout(Duration::from_secs(30)).unwrap();
    };
    let mut answers = Vec::new();
    for (body, thing) in &pairs[..2] {
        let (reply, rx) = channel();
        let bytes = encode(&toggle(*body, *thing, 1, i64::MAX).to_value()).unwrap();
        let sent = Event::ArrivalAt {
            tick: 1,
            bytes,
            reply,
        };
        world.events.send(sent).unwrap();
        answers.push(rx);
    }
    run(1);
    for k in back {
        // The world's first two intents.
        let (id, (body, thing)) = (k as u64 + 1, pairs[k]);
        let mut act = toggles::toggle(id, body, thing);
        act.cause = Cause::Intent(Id::new(LINEAGE, id).unwrap());
        act.actor = Actor::Soul(body);
        let checks = checkers::check(&copy, &rules, &act);
        let checked = Event::Checked(Box::new((act, checks)));
        world.events.send(checked).unwrap();
    }
    run(2);
    let done: Vec<_> = answers.iter().map(|rx| read(&answer(rx))).collect();
    assert!(done.iter().all(|d| d.0 == 1), "both acts are done");
    assert!(done[0].2 < done[1].2, "the act taken first commits first");
    world.stop();
    store.bytes()
}

/// #8788: two acts taken at one tick commit in the order they were taken, whichever of the checker pool's threads
/// finished first. Before, they committed in the order their checks came back, and two lockstep runs of the same
/// inputs could write two logs.
#[test]
fn i8788_acts_of_one_tick_commit_in_the_order_taken_whichever_check_is_back_first() {
    let (first, second) = (two_acts_checked([0, 1]), two_acts_checked([1, 0]));
    let records = recover(&first).unwrap().records;
    assert!(!records.is_empty(), "the log holds what the acts did");
    assert!(first == second, "the same inputs write the same log");
}

/// #8822: one Soul's two toggles of its one thing, taken at ticks 1 and 2, in lockstep with one checker thread;
/// the second is taken at the tick the first commits, which tick 2's copy (6) holds and tick 1's does not. The
/// checker thread is held back `check` before it takes a copy, and the clock `publish` before it publishes tick 2's
/// copy (each a planted pause, as a busy machine's). Run to tick 8; the log.
fn toggled_twice(check: Duration, publish: Duration) -> Vec<u8> {
    let w = toggles::World::build(1, 1, 0);
    let (body, thing) = w.pairs[0];
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.checkers = 1;
    cfg.hold_publish = Some((2, publish));
    cfg.hold_check = check;
    let store = Held::new(Vec::new());
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let mut answers = Vec::new();
    for (tick, sequence) in [(1, 1), (2, 2)] {
        let (reply, rx) = channel();
        let bytes = encode(&toggle(body, thing, sequence, i64::MAX).to_value()).unwrap();
        world
            .events
            .send(Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
        answers.push(rx);
    }
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: 8, done }).unwrap();
    ran.recv_timeout(Duration::from_secs(30)).unwrap();
    let done: Vec<_> = answers.iter().map(|rx| read(&answer(rx))).collect();
    assert!(done.iter().all(|d| d.0 == 1), "both toggles are done");
    world.stop();
    store.bytes()
}

/// #8822: in lockstep, which copy a check reads follows from the inputs alone. The second toggle, taken at tick 2,
/// is checked on the copy out as tick 2 began (tick 1's), whether the checker thread takes it before tick 2's copy
/// is out or after: the same inputs write the same log. Before, a thread held back took tick 2's copy (the first
/// toggle done) and the act committed at tick 3; a quick one took tick 1's, was re-checked, and committed later.
#[test]
fn i8822_a_check_held_back_past_its_ticks_copy_writes_the_same_log() {
    let held_back = toggled_twice(Duration::from_millis(300), Duration::ZERO);
    let quick = toggled_twice(Duration::ZERO, Duration::from_millis(300));
    assert!(
        !recover(&held_back).unwrap().records.is_empty(),
        "the log holds what the toggles did"
    );
    assert!(held_back == quick, "the same inputs write the same log");
}

/// #8670's world: a room, no bodies, a creator, and that creator's place of one thing in the room. Ticks of 50 ms.
fn late_check_world(creator: Id) -> (Replica, Config, Intent) {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref, Spot};
    let w = toggles::World::build(1, 0, 0);
    let tree = w.replica.tree();
    let room = tree
        .children(tree.root())
        .and_then(|c| c.first())
        .and_then(|h| tree.node(*h))
        .map(|n| n.id())
        .expect("a room");
    let kinds = toggles::kinds();
    let item = kinds
        .keys()
        .find(|k| k.starts_with("souls:item@"))
        .map(|k| Name::new(k).unwrap())
        .unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    assert_eq!(cfg.deadline, 10_000_000, "the served act deadline");
    cfg.measures = false;
    cfg.edits = Some(edit::World { creator, kinds });
    let place = Intent {
        actor: Actor::Creator(creator),
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters: parameters(&[Op::Place {
            name: 1,
            kind: item,
            parent: Ref::Node(room),
            at: Spot {
                slot: None,
                position: Vec3::new(1_000_000, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }]),
        sequence: 1,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    (w.replica, cfg, place)
}

/// The tick #8670's free run takes its edit at: the one after the start's.
const LATE_CHECK_TAKEN: u64 = 2;

/// #8670's free run, on a clock the test moves one tick at a time (no tick runs late, so #8614's `Late` input is
/// never in play), from its start to the tick that takes the creator's place, [`LATE_CHECK_TAKEN`].
struct LateCheckRun {
    world: World,
    clock: Arc<Mutex<Micros>>,
    store: Held,
    rx: Receiver<Vec<u8>>,
    tick: Micros,
    /// The newest tick the clock was set to.
    at: Micros,
    /// With `hold`, the checker's thread holds the edit's check until this is dropped.
    release: Option<LateCheckRelease>,
}

/// Lets the held checker go, however its run ends: a held checker never lets its world stop.
struct LateCheckRelease(Id);

impl Drop for LateCheckRelease {
    fn drop(&mut self) {
        HELD.lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.0);
    }
}

impl LateCheckRun {
    fn start(creator: Id, hold: bool) -> Self {
        let (replica, mut cfg, place) = late_check_world(creator);
        let tick = cfg.tick.as_micros() as Micros;
        // World time from the first tick, so the replay's ticks (lockstep counts from tick 0) start where these do.
        let clock = Arc::new(Mutex::new(tick));
        cfg.clock = Some(Box::new(Stepped(Arc::clone(&clock))));
        let store = Held::new(Vec::new());
        let release = hold.then(|| {
            HELD.lock().unwrap().insert(creator);
            LateCheckRelease(creator)
        });
        let world = start(replica, toggles::rules(), store.clone(), cfg).unwrap();
        // The start's tick (1), then the edit in hand before tick 2 can run, and taken there.
        run_until(&world, &clock, tick);
        let rx = send(&world, &place);
        run_until(&world, &clock, tick);
        let at = LATE_CHECK_TAKEN as Micros;
        run_until(&world, &clock, at * tick);
        LateCheckRun {
            world,
            clock,
            store,
            rx,
            tick,
            at,
            release,
        }
    }

    /// The clock one tick on, and that tick run.
    fn step(&mut self) {
        self.at += 1;
        run_until(&self.world, &self.clock, self.at * self.tick);
    }

    /// The world stopped, and its log.
    fn stop(self) -> Vec<u8> {
        drop(self.release);
        self.world.stop();
        self.store.bytes()
    }
}

/// #8670's free run with its check back before the next tick, by order and not by waiting: the clock stands at the
/// tick that took the edit until the checker has put its result on the clock's queue ([`sent_wait`]) and the clock
/// thread has answered one report asked after that (the same queue, so the result was read first); only then
/// does the next tick run. The log and the answer.
fn late_check_live_at_once(creator: Id) -> (Vec<u8>, Vec<u8>) {
    let mut run = LateCheckRun::start(creator, false);
    sent_wait(creator, 1);
    let (done, ran) = channel();
    run.world
        .events
        .send(Event::RunTo { tick: 0, done })
        .unwrap();
    let ran = ran.recv().unwrap();
    assert_eq!(ran.tick as u64, LATE_CHECK_TAKEN, "the clock stood");
    run.step();
    let frame = answer(&run.rx);
    (run.stop(), frame)
}

/// #8670's free run with its check held on the checker's thread until the clock has run `held` more ticks; then
/// the check is let go and the clock goes on, a tick at a time, until the edit is answered, and `after` ticks
/// more. The log and the answer.
fn late_check_live_held(creator: Id, held: i64, after: i64) -> (Vec<u8>, Vec<u8>) {
    let mut run = LateCheckRun::start(creator, true);
    let mut frame = None;
    for _ in 0..held {
        run.step();
        frame = frame.or_else(|| run.rx.try_recv().ok());
    }
    run.release = None;
    // The check let go is given the machine's time to come back before each further tick, more each time, so
    // the clock never carries the edit to its deadline while a slow runner still checks it. A failure bound only.
    let mut wait = Duration::from_millis(5);
    let mut ticks = 0;
    while frame.is_none() {
        ticks += 1;
        assert!(ticks < 100, "the edit is answered");
        thread::sleep(wait);
        wait = (wait * 2).min(Duration::from_millis(500));
        run.step();
        frame = run.rx.try_recv().ok();
    }
    // A check let go after its edit ended may still be on its way back: given the machine's time to arrive, then
    // ticks to be read at.
    if after > 0 {
        thread::sleep(Duration::from_millis(300));
    }
    for _ in 0..after {
        run.step();
    }
    (run.stop(), frame.unwrap())
}

/// #8670's free run replayed in lockstep: the recorded intent at the tick that took it, run to `to`.
fn late_check_replay(creator: Id, log: &[u8], to: i64) -> LateCheck {
    let (replica, mut cfg, _) = late_check_world(creator);
    cfg.lockstep = true;
    cfg.late = late_inputs(log).into_iter().collect();
    let store = Held::new(Vec::new());
    let world = start(replica, toggles::rules(), store.clone(), cfg).unwrap();
    let (tick, bytes) = late_check_taken(log);
    let (reply, rx) = channel();
    world
        .events
        .send(Event::ArrivalAt { tick, bytes, reply })
        .unwrap();
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: to, done }).unwrap();
    let ran = ran.recv().unwrap();
    let frame = answer(&rx);
    world.stop();
    let mut replayed = late_check_read(&store.bytes(), &frame);
    // The state the replay stands in at `to`, the tick the free run's log ends at.
    replayed.state = ran.state.to_vec();
    replayed
}

/// The last tick `log` holds a part of.
fn late_check_last(log: &[u8]) -> i64 {
    recover(log)
        .unwrap()
        .records
        .iter()
        .filter(|r| !recorder::is_input(r))
        .filter_map(|r| match Part::read(r).unwrap().rest.get(&TICK) {
            Some(Value::Uint(n)) => Some(*n as i64),
            _ => None,
        })
        .next_back()
        .expect("a part with a tick")
}

/// A creator no other test's world has ([`HELD`] is keyed by it).
fn late_check_creator(n: u64) -> Id {
    Id::new(Scope([0xc7; 16]), 8_670_000 + n).unwrap()
}

/// What each of #8670's known-limit asserts says when it fails: the limit is gone, and the assert is due a change.
const KNOWN_LIMIT: &str = "known limit (\"Replay\" in docs/architecture/engine-contract.md): this becomes an \
                           equality with the free run once the recorder keeps the tick a late result was taken at \
                           and what it was checked on";

/// #8670's control: a free-running world whose edit check is back before the next tick commits the edit at that
/// tick, as lockstep does, and its recording replayed in lockstep gives the same answer at the same tick, the same
/// state and the same effects. The check is back by order, never by a wait on the machine
/// ([`late_check_live_at_once`]): one run, read once.
#[test]
fn i8670_an_edit_whose_check_is_back_before_the_next_tick_replays_in_lockstep_the_same() {
    let creator = late_check_creator(0);
    let (log, frame) = late_check_live_at_once(creator);
    let live = late_check_read(&log, &frame);
    println!("#8670 check back at once: free-running {live:?}");
    assert_eq!(
        live.answered_at,
        LATE_CHECK_TAKEN + 1,
        "a check read before the next tick commits its edit at that tick"
    );
    assert!(live.answer.is_ok(), "the edit commits: {:?}", live.answer);
    assert!(late_inputs(&log).is_empty(), "no tick ran late");
    let replayed = late_check_replay(creator, &log, late_check_last(&log));
    println!("#8670 check back at once: replayed {replayed:?}");
    assert_eq!(
        replayed, live,
        "the replay answers the same at the same tick, ends in the same state and writes the same effects"
    );
}

/// #8670, a known limit of the recorder as it stands (K12; the design question is #8711), not behaviour to keep:
/// when a check off the clock comes back is the machine's doing, and a free-running tick that does not find it
/// back goes on without it; the recorder keeps no input for that, and a lockstep replay waits for every check
/// before each tick. Here the check of a creator's edit is held for 20 ticks (1 s of world time, well inside the
/// edit's 8 s): the free run commits the edit after them, the replay at the tick after it took it. The answer
/// and the end state are the same; the tick, and so the effects written, are not.
#[test]
fn i8670_known_limit_an_edit_whose_check_is_back_ticks_late_is_committed_earlier_by_its_lockstep_replay()
 {
    const HELD_TICKS: i64 = 20;
    let creator = late_check_creator(10);
    let (log, frame) = late_check_live_held(creator, HELD_TICKS, 0);
    let live = late_check_read(&log, &frame);
    println!("#8670 check back {HELD_TICKS} ticks late: free-running {live:?}");
    assert!(late_inputs(&log).is_empty(), "no tick ran late");
    assert!(live.answer.is_ok(), "the edit commits: {:?}", live.answer);
    assert!(
        live.answered_at > LATE_CHECK_TAKEN + HELD_TICKS as u64,
        "after the ticks its check was held for: {}",
        live.answered_at
    );
    let replayed = late_check_replay(creator, &log, late_check_last(&log));
    println!("#8670 check back {HELD_TICKS} ticks late: replayed {replayed:?}");
    assert_eq!(replayed.answer, live.answer, "the same answer");
    assert_eq!(replayed.state, live.state, "the same end state");
    assert_eq!(
        replayed.answered_at,
        LATE_CHECK_TAKEN + 1,
        "the replay commits it at the tick after it was taken, not at the free run's; {KNOWN_LIMIT}"
    );
    assert_ne!(
        replayed.effects, live.effects,
        "so its effects differ; {KNOWN_LIMIT}"
    );
}

/// #8670, the same known limit past the deadline (#8711), not behaviour to keep: a creator's edit whose check is
/// not back 8 s of world time after it was taken is refused `act.timed-out` ([`EDIT_ANSWERED_WITHIN`]) and its
/// check, when it comes, is dropped. No tick ran late (#8614's `Late` input is not in play, and none is
/// recorded). The recording replayed in lockstep waits for the check and commits the edit at the tick after it
/// took it: another answer, another end state (the thing placed) and other effects.
#[test]
fn i8670_known_limit_an_edit_timed_out_for_its_late_check_is_committed_by_its_lockstep_replay() {
    let creator = late_check_creator(20);
    let within = (EDIT_ANSWERED_WITHIN / Config::new(LINEAGE, 1).tick.as_micros() as Micros) as u64;
    // Held to the tick past its 8 s; then let go, and five ticks more for the dropped check to be read at.
    let (log, frame) = late_check_live_held(creator, within as i64 + 1, 5);
    let live = late_check_read(&log, &frame);
    println!("#8670 check back after the deadline: free-running {live:?}");
    assert!(late_inputs(&log).is_empty(), "no tick ran late");
    assert_eq!(live.answer, Err(TIMED_OUT.to_owned()));
    assert_eq!(
        live.answered_at,
        LATE_CHECK_TAKEN + within,
        "at the tick 8 s after it was taken"
    );
    assert_eq!(
        late_check_last(&log) as u64,
        live.answered_at,
        "the check dropped afterwards writes nothing"
    );
    let replayed = late_check_replay(creator, &log, late_check_last(&log));
    println!("#8670 check back after the deadline: replayed {replayed:?}");
    assert!(
        matches!(&replayed.answer, Ok(entries) if !entries.is_empty()),
        "the replay commits the edit the free run refused: {:?}; {KNOWN_LIMIT}",
        replayed.answer
    );
    assert_eq!(
        replayed.answered_at,
        LATE_CHECK_TAKEN + 1,
        "at the tick after it was taken; {KNOWN_LIMIT}"
    );
    assert_ne!(
        replayed.state, live.state,
        "another end state; {KNOWN_LIMIT}"
    );
    assert_ne!(
        replayed.effects, live.effects,
        "and other effects; {KNOWN_LIMIT}"
    );
}

// --- O4 (#2694): measures. A1 and A3 are the `measures` bench. ---------------------------------------------

/// The log of `acts` acts sent one at a time, each after the last's answer, with measures on or off. Lockstep
/// (K18): world time is the ticker's, so two runs log the same bytes.
fn seeded_log(measures: bool, acts: u64) -> Vec<u8> {
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.measures = measures;
    cfg.lockstep = true;
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).expect("the world starts");
    for s in 1..=acts {
        let (body, thing) = pairs[(s % 4) as usize];
        let rx = send(&world, &toggle(body, thing, s / 4 + 1, 1_000_000_000_000));
        // Taken at the next tick, committed at the one after (its check back in between).
        let (done, ran) = channel();
        world
            .events
            .send(Event::RunTo {
                tick: 2 * s as i64,
                done,
            })
            .unwrap();
        ran.recv().unwrap();
        let f = answer(&rx);
        let Value::Map(m) = decode(&f).unwrap().value else {
            panic!("a frame")
        };
        assert_eq!(
            m.contains_key(&replica::intents::ANSWER_TIMES),
            measures,
            "the block rides the answer exactly when measures are on"
        );
        assert_eq!(read(&f).0, 1, "a receipt");
    }
    world.stop();
    store.bytes()
}

#[test]
fn o4_a5_the_log_is_the_same_with_measures_on_and_off() {
    let on = seeded_log(true, 200);
    let off = seeded_log(false, 200);
    assert_eq!(
        recover(&on).unwrap().records.len(),
        400,
        "one input record (K12) and one part per act"
    );
    assert_eq!(
        replica::ids::sha256(&on),
        replica::ids::sha256(&off),
        "the log hash, measures on and off"
    );
}

// --- G1b (#3362): edits on K18's loop. -----------------------------------------------------------------------

/// The log of a creator placing a thing in the room and removing it, and a Soul's refused edit, in lockstep: each
/// edit taken at one tick and committed at the next (its check back in between). The answers' kinds, in order.
fn edits_log() -> (Vec<u8>, Vec<u64>) {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref, Spot};
    use replica::pose::{Quat, Support, Vec3};
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 0, 0);
    let tree = w.replica.tree();
    let room = tree
        .children(tree.root())
        .and_then(|c| c.first())
        .and_then(|h| tree.node(*h))
        .map(|n| n.id())
        .expect("a room");
    let kinds = toggles::kinds();
    let item = kinds
        .keys()
        .find(|k| k.starts_with("souls:item@"))
        .map(|k| Name::new(k).unwrap())
        .unwrap();
    let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.edits = Some(edit::World { creator, kinds });
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let intent = |actor: Actor, sequence: u64, planned: u64, op: Op| Intent {
        actor,
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters: parameters(&[op]),
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: planned,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let place = Op::Place {
        name: 1,
        kind: item,
        parent: Ref::Node(room),
        at: Spot {
            slot: None,
            position: Vec3::new(1_000_000, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let mut kinds_seen = Vec::new();
    let mut run = |i: Intent, tick: i64| {
        let rx = send(&world, &i);
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        let f = answer(&rx);
        kinds_seen.push(read(&f).0);
        f
    };
    let placed = run(intent(Actor::Creator(creator), 1, 0, place.clone()), 2);
    let Value::Map(m) = decode(&placed).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer")
    };
    let Some(Value::Map(names)) = a.get(&6) else {
        panic!("the receipt's names: {a:?}")
    };
    let thing = replica::effects::read_id(&names[&1]).unwrap();
    let remove = Op::Remove {
        node: Ref::Node(thing),
    };
    // Planned against the version the place's answer gave.
    let Some(Value::Array(v)) = m.get(&1) else {
        panic!("a version")
    };
    let Some(Value::Uint(planned)) = v.get(3) else {
        panic!("a sequence")
    };
    run(intent(Actor::Creator(creator), 2, *planned, remove), 4);
    let soul = Actor::Soul(Id::new(Scope([0xdd; 16]), 1).unwrap());
    run(intent(soul, 1, 0, place), 6);
    world.stop();
    (store.bytes(), kinds_seen)
}

/// #3695: a creator's weather is five plain sets on the world node; once committed, E6's weather event follows and
/// its timer is due at the creator's end. A level over 100 is refused by name and changes nothing.
#[test]
fn a_creators_weather_commits_with_e6s_event_and_its_end_on_the_timer() {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref};
    use replica::sky::{self, int};
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 0, 0);
    let initial = w.replica.frozen();
    let root = w.replica.tree().node(w.replica.tree().root()).unwrap().id();
    let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.edits = Some(edit::World {
        creator,
        kinds: toggles::kinds(),
    });
    let cal = sky::Calendar {
        day_s: 86_400,
        origin: 0,
        offsets: vec![(0, 0)],
    };
    cfg.sky = Some(sim::daylight::Config::today(cal, 3695));
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let until: i64 = 40 * 3_600_000_000;
    let weather = |rain: i64| {
        [
            (
                sky::F_WEATHER,
                Value::Text(Name::new("souls:storm").unwrap()),
            ),
            (sky::F_CLOUD, int(100)),
            (sky::F_RAIN, int(rain)),
            (sky::F_WIND, int(80)),
            (sky::F_WEATHER_UNTIL, int(until)),
        ]
        .into_iter()
        .map(|(field, to)| Op::Set {
            node: Ref::Node(root),
            field,
            to,
        })
        .collect::<Vec<_>>()
    };
    let intent = |sequence: u64, planned: u64, ops: &[Op]| Intent {
        actor: Actor::Creator(creator),
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters: parameters(ops),
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: planned,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    // (kind, reason, the version the answer gives)
    let run = |i: Intent, tick: i64| {
        let rx = send(&world, &i);
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        let f = answer(&rx);
        let Value::Map(m) = decode(&f).unwrap().value else {
            panic!("a frame")
        };
        let Some(Value::Array(v)) = m.get(&1) else {
            panic!("a version")
        };
        let Some(Value::Uint(version)) = v.get(3) else {
            panic!("a sequence")
        };
        let (kind, reason, _) = read(&f);
        (kind, reason, *version)
    };
    // The sky's first start wrote the world node after version 0: planned before it, the batch is stale.
    let (kind, reason, now) = run(intent(1, 0, &weather(90)), 2);
    assert_eq!(
        (kind, reason),
        (2, Value::Text(Name::new("edit.stale").unwrap()))
    );
    let (kind, reason, now) = run(intent(2, now, &weather(101)), 4);
    assert_eq!(kind, 2, "a level of 101 is refused");
    assert_eq!(
        reason,
        Value::Text(Name::new("edit.weather-level").unwrap())
    );
    let (kind, _, _) = run(intent(3, now, &weather(90)), 6);
    assert_eq!(kind, 1, "the storm is set");
    world.stop();
    let mut live = initial;
    let mut events = Vec::new();
    for bytes in recover(&store.bytes()).unwrap().records {
        if !recorder::is_input(&bytes) {
            let part = replica::effects::Part::read(&bytes).unwrap();
            for e in &part.effects {
                for ev in e.events.iter().flatten() {
                    events.push((e.envelope.actor, ev.name.as_str().to_owned()));
                }
            }
            live.apply(&part).unwrap();
        }
    }
    let tree = live.tree();
    let node = tree.node(tree.root()).unwrap();
    let f = node.fields();
    assert_eq!(
        f.get(&sky::F_WEATHER),
        Some(&Value::Text(Name::new("souls:storm").unwrap()))
    );
    assert_eq!(f.get(&sky::F_RAIN), Some(&int(90)));
    assert_eq!(
        f.get(&sky::F_WEATHER_NEXT),
        Some(&int(until)),
        "the next change is the creator's end"
    );
    let due: Vec<_> = tree
        .timers()
        .iter()
        .filter(|(_, t)| t.name.as_str() == sky::T_WEATHER)
        .map(|(_, t)| t.due)
        .collect();
    assert_eq!(due, [until], "one weather timer, due at the end");
    assert_eq!(
        events.last().map(|(_, n)| n.as_str()),
        Some(sky::EV_WEATHER),
        "E6's weather event follows the creator's record"
    );
}

/// #5073 follow-up: a creator's weather (the panel's Lightning: with a strike) is undone to the weather before it,
/// through the same served undo the page and the agent send: the kind, its levels and E6's next change as they
/// were, the creator's end and the strike read as none (0 and [], as T6 has no unset), and E6's weather timer due
/// where it was. The edit log names the undo (`souls:undone`) and the redo (`souls:redone`) by the creator, and
/// the redo gives the storm and its end back.
#[test]
fn a_creators_weather_is_undone_to_the_weather_before_it_and_redone() {
    use replica::edit::wire::{Asked, VERB, parameters, parameters_of};
    use replica::edit::{Op, Ref};
    use replica::sky::{self, int};
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 0, 0);
    let initial = w.replica.frozen();
    let root = w.replica.tree().node(w.replica.tree().root()).unwrap().id();
    let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.edits = Some(edit::World {
        creator,
        kinds: toggles::kinds(),
    });
    let cal = sky::Calendar {
        day_s: 86_400,
        origin: 0,
        offsets: vec![(0, 0)],
    };
    cfg.sky = Some(sim::daylight::Config::today(cal, 3695));
    // One-second ticks (the longest a tick may be), so the run reaches the weather's next change after the undo.
    cfg.tick = Duration::from_secs(1);
    let tick_us: i64 = 1_000_000;
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let until: i64 = 40 * 3_600_000_000;
    let storm: Vec<Op> = [
        (
            sky::F_WEATHER,
            Value::Text(Name::new("souls:storm").unwrap()),
        ),
        (sky::F_CLOUD, int(100)),
        (sky::F_RAIN, int(90)),
        (sky::F_WIND, int(80)),
        (sky::F_WEATHER_UNTIL, int(until)),
        // The panel's Lightning: the storm and one strike, in one batch (#5006 row 13).
        (
            sky::F_STRIKE,
            Value::Array(vec![int(1_000), int(2_000), int(0)]),
        ),
    ]
    .into_iter()
    .map(|(field, to)| Op::Set {
        node: Ref::Node(root),
        field,
        to,
    })
    .collect();
    let intent = |sequence: u64, planned: u64, parameters| Intent {
        actor: Actor::Creator(creator),
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters,
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: planned,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let run = |i: Intent, tick: i64| {
        let rx = send(&world, &i);
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        let f = answer(&rx);
        let Value::Map(m) = decode(&f).unwrap().value else {
            panic!("a frame")
        };
        let Some(Value::Array(v)) = m.get(&1) else {
            panic!("a version")
        };
        let Some(Value::Uint(version)) = v.get(3) else {
            panic!("a sequence")
        };
        let (kind, reason, _) = read(&f);
        (kind, reason, *version)
    };
    // The sky's first start wrote the world node after version 0: planned before it, the batch is stale.
    let (kind, _, now) = run(intent(1, 0, parameters(&storm)), 2);
    assert_eq!(kind, 2, "stale");
    let (kind, reason, now) = run(intent(2, now, parameters(&storm)), 4);
    assert_eq!(kind, 1, "the storm is set: {reason:?}");
    let (kind, reason, now) = run(intent(3, now, parameters_of(&Asked::Undo)), 6);
    assert_eq!(kind, 1, "the storm is undone: {reason:?}");
    let (kind, reason, now) = run(intent(4, now, parameters_of(&Asked::Redo)), 8);
    assert_eq!(kind, 1, "and redone: {reason:?}");
    let (kind, reason, _) = run(intent(5, now, parameters_of(&Asked::Undo)), 10);
    assert_eq!(kind, 1, "and undone again: {reason:?}");
    // Then the clock runs on past the weather's next change before the storm (read below from the log).
    let run_to = |tick: i64| {
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
    };
    run_to(12 * 3_600_000_000 / tick_us);
    world.stop();
    // The world node's fields and E6's weather timer: before the storm, after its undo, after the redo.
    let at = |live: &Replica| {
        let tree = live.tree();
        let f = tree.node(tree.root()).unwrap().fields().clone();
        let due: Vec<i64> = tree
            .timers()
            .iter()
            .filter(|(_, t)| t.name.as_str() == sky::T_WEATHER)
            .map(|(_, t)| t.due)
            .collect();
        (f, due)
    };
    let mut live = initial;
    let mut snaps = Vec::new();
    let mut log = Vec::new();
    for bytes in recover(&store.bytes()).unwrap().records {
        if recorder::is_input(&bytes) {
            continue;
        }
        let part = replica::effects::Part::read(&bytes).unwrap();
        let named: Vec<(Actor, String, i64)> =
            part.effects
                .iter()
                .flat_map(|e| {
                    e.events.iter().flatten().map(move |ev| {
                        (e.envelope.actor, ev.name.as_str().to_owned(), e.envelope.at)
                    })
                })
                .collect();
        // Snapshots just before the storm's part, the undo's and the redo's (each by the creator).
        if part
            .effects
            .first()
            .is_some_and(|e| e.envelope.actor == Actor::Creator(creator))
        {
            snaps.push(at(&live));
        }
        log.extend(named);
        live.apply(&part).unwrap();
    }
    snaps.push(at(&live));
    let [before, stormy, undone, redone, _] = &snaps[..] else {
        panic!(
            "the storm, its undo and its redo: {} snapshots",
            snaps.len()
        )
    };
    let weather = [
        sky::F_WEATHER,
        sky::F_CLOUD,
        sky::F_RAIN,
        sky::F_WIND,
        sky::F_WEATHER_NEXT,
    ];
    let of = |f: &BTreeMap<u64, Value>| weather.map(|k| f.get(&k).cloned());
    assert_ne!(
        of(&before.0),
        of(&stormy.0),
        "the storm changed the weather"
    );
    assert_eq!(
        of(&undone.0),
        of(&before.0),
        "the undo gives the weather before the storm back"
    );
    assert_eq!(before.0.get(&sky::F_WEATHER_UNTIL), None);
    assert_eq!(
        undone.0.get(&sky::F_WEATHER_UNTIL),
        Some(&Value::Uint(0)),
        "the creator's end reads as none"
    );
    assert_eq!(
        undone.0.get(&sky::F_STRIKE),
        Some(&Value::Array(Vec::new())),
        "no strike"
    );
    let mut same = undone.0.clone();
    same.remove(&sky::F_WEATHER_UNTIL);
    same.remove(&sky::F_STRIKE);
    assert_eq!(same, before.0, "nothing else on the world node moved");
    assert_eq!(undone.1, before.1, "E6's weather timer is due where it was");
    assert_eq!(
        of(&redone.0),
        of(&stormy.0),
        "the redo gives the storm back"
    );
    assert_eq!(redone.0.get(&sky::F_WEATHER_UNTIL), Some(&int(until)));
    assert_eq!(
        redone.1,
        [until],
        "the storm's timer is due at its end again"
    );
    let mine: Vec<&str> = log
        .iter()
        .filter(|(a, ..)| *a == Actor::Creator(creator))
        .map(|(_, n, _)| n.as_str())
        .collect();
    assert!(
        mine.contains(&sim::edit::undo::EV_UNDONE) && mine.contains(&sim::edit::undo::EV_REDONE),
        "the edit log names the undo and the redo: {mine:?}"
    );
    let first = |e: &str| mine.iter().position(|n| *n == e);
    assert!(
        first(sim::edit::undo::EV_UNDONE) < first(sim::edit::undo::EV_REDONE),
        "the undo before the redo: {mine:?}"
    );
    // Live, after the second undo: E6's table resumes at the next change it held before the storm, and nothing
    // fires at the storm's end.
    let next = sky::as_int(&before.0[&sky::F_WEATHER_NEXT]).unwrap();
    assert!(
        10 * tick_us < next && next < 12 * 3_600_000_000 && next < until,
        "the run passes the old next change {next} µs, before the storm's end"
    );
    let fires: Vec<i64> = log
        .iter()
        .filter(|(a, n, _)| *a == Actor::World && n == sky::EV_WEATHER)
        .map(|(.., at)| *at)
        .collect();
    assert!(
        fires.contains(&next),
        "the table resumes at {next}: {fires:?}"
    );
    assert!(
        !fires.contains(&until),
        "nothing at the storm's end: {fires:?}"
    );
    let (f, _) = snaps.last().expect("the end");
    assert_ne!(
        f.get(&sky::F_WEATHER),
        Some(&Value::Text(Name::new("souls:storm").unwrap())),
        "no storm"
    );
}

/// #5177's review: a second Undo after one that left an unset value. A god claims an area (an edit of the world
/// node, field 140 new), then sets a storm with Lightning (fields 65 and 69 new). Undo, Undo, Redo, Redo are each admitted,
/// as the page and the agent send them (`souls:edit` `{5: 1}` / `{5: 2}`): before, the second Undo was refused
/// `undo.conflict`, since the storm's undo left 65 at `0` and 69 at `[]`. The world node ends as the storm left it.
#[test]
fn undo_twice_and_redo_twice_across_a_weather_edit_and_a_claim() {
    use replica::edit::wire::{Asked, VERB, parameters, parameters_of};
    use replica::edit::{Op, Ref};
    use replica::sky::{self, int};
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 0, 0);
    let initial = w.replica.frozen();
    let root = w.replica.tree().node(w.replica.tree().root()).unwrap().id();
    let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.edits = Some(edit::World {
        creator,
        kinds: toggles::kinds(),
    });
    let cal = sky::Calendar {
        day_s: 86_400,
        origin: 0,
        offsets: vec![(0, 0)],
    };
    cfg.sky = Some(sim::daylight::Config::today(cal, 3695));
    let over = Arc::clone(&cfg.let_go);
    let over = || over.load(std::sync::atomic::Ordering::SeqCst);
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let set = |field, to| Op::Set {
        node: Ref::Node(root),
        field,
        to,
    };
    let claim = Value::Array(vec![Value::Array(vec![
        Value::Text(Name::new("c:a").unwrap()),
        Value::Text(Name::new("part:a").unwrap()),
        Value::Nint(9_999),
        Value::Nint(9_999),
        Value::Uint(10_000),
        Value::Uint(10_000),
    ])]);
    let claimed = vec![set(replica::edit::claims::F_CLAIMS, claim.clone())];
    let storm = vec![
        set(
            sky::F_WEATHER,
            Value::Text(Name::new("souls:storm").unwrap()),
        ),
        set(sky::F_CLOUD, int(100)),
        set(sky::F_RAIN, int(90)),
        set(sky::F_WIND, int(80)),
        set(sky::F_WEATHER_UNTIL, int(40 * 3_600_000_000)),
        set(
            sky::F_STRIKE,
            Value::Array(vec![int(1_000), int(2_000), int(0)]),
        ),
    ];
    let intent = |sequence: u64, planned: u64, parameters| Intent {
        actor: Actor::Creator(creator),
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters,
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: planned,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let mut tick = 0;
    let mut run = |i: Intent| {
        let rx = send(&world, &i);
        let (done, ran) = channel();
        tick += 2;
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        let f = answer(&rx);
        let Value::Map(m) = decode(&f).unwrap().value else {
            panic!("a frame")
        };
        let Some(Value::Array(v)) = m.get(&1) else {
            panic!("a version")
        };
        let Some(Value::Uint(version)) = v.get(3) else {
            panic!("a sequence")
        };
        let (kind, reason, _) = read(&f);
        (kind, reason, *version)
    };
    // The sky's first start wrote the world node after version 0: planned before it, the batch is stale.
    let (kind, _, now) = run(intent(1, 0, parameters(&claimed)));
    assert_eq!(kind, 2, "stale");
    let steps = [
        ("the area is claimed", parameters(&claimed)),
        ("the storm is set", parameters(&storm)),
        ("the storm is undone", parameters_of(&Asked::Undo)),
        (
            "the claim is undone, past the storm's unset values",
            parameters_of(&Asked::Undo),
        ),
        ("the claim is redone", parameters_of(&Asked::Redo)),
        ("the storm is redone", parameters_of(&Asked::Redo)),
    ];
    let (mut now, before) = (now, over());
    for (n, (what, p)) in steps.into_iter().enumerate() {
        let (kind, reason, v) = run(intent(2 + n as u64, now, p));
        assert_eq!(kind, 1, "{what}: {reason:?}");
        now = v;
    }
    assert_eq!(over() - before, 6, "each is dropped off the clock (#10197)");
    world.stop();
    let mut live = initial;
    let mut roots = Vec::new();
    for bytes in recover(&store.bytes()).unwrap().records {
        if recorder::is_input(&bytes) {
            continue;
        }
        let part = replica::effects::Part::read(&bytes).unwrap();
        live.apply(&part).unwrap();
        if part
            .effects
            .first()
            .is_some_and(|e| e.envelope.actor == Actor::Creator(creator))
        {
            let tree = live.tree();
            roots.push(tree.node(tree.root()).unwrap().fields().clone());
        }
    }
    // The claim, the storm, the two undos and the two redos.
    let [claimed, stormy, _, undone, reclaimed, redone] = &roots[..] else {
        panic!("six creator parts: {}", roots.len())
    };
    let weather = |f: &BTreeMap<u64, Value>| {
        [
            sky::F_WEATHER,
            sky::F_RAIN,
            sky::F_WEATHER_UNTIL,
            sky::F_STRIKE,
            replica::edit::claims::F_CLAIMS,
        ]
        .map(|k| f.get(&k).cloned())
    };
    assert_eq!(
        undone.get(&sky::F_WEATHER),
        claimed.get(&sky::F_WEATHER),
        "both undone: the weather before the storm"
    );
    assert_eq!(undone.get(&sky::F_STRIKE), Some(&Value::Array(Vec::new())));
    assert_eq!(
        undone.get(&replica::edit::claims::F_CLAIMS),
        Some(&Value::Array(Vec::new())),
        "both undone: no claim"
    );
    assert_eq!(
        reclaimed.get(&replica::edit::claims::F_CLAIMS),
        Some(&claim),
        "the claim is back"
    );
    assert_eq!(
        weather(redone),
        weather(stormy),
        "both redone: the storm and the claim are back"
    );
}

/// #9771: a creator claims an area, then sets a storm with Lightning that ends by itself, and the sky's timer writes
/// the world's own weather on the world node, where the claim is too. The undo of the storm's edit goes through, takes
/// the strike back, leaves the weather of now and says so in its receipt (8 and 11); the claim before it is undone
/// too, with a plain receipt. Before, the first undo was refused `undo.conflict`, and the claim was out of reach.
#[test]
fn i9771_a_storm_that_ended_is_undone_with_the_claim_before_it_and_its_weather_stays() {
    use replica::edit::claims::F_CLAIMS;
    use replica::edit::wire::{Asked, VERB, parameters, parameters_of};
    use replica::edit::{Op, Ref};
    use replica::sky::{self, int};
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 0, 0);
    let mut live = w.replica.frozen();
    let root = w.replica.tree().node(w.replica.tree().root()).unwrap().id();
    let creator = Id::new(Scope([0xc0; 16]), 1).unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.edits = Some(edit::World {
        creator,
        kinds: toggles::kinds(),
    });
    let cal = sky::Calendar {
        day_s: 86_400,
        origin: 0,
        offsets: vec![(0, 0)],
    };
    cfg.sky = Some(sim::daylight::Config::today(cal, 3695));
    // One-second ticks: the storm ends at 20 s, and the undos are asked from 30 s on.
    cfg.tick = Duration::from_secs(1);
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let set = |field, to| Op::Set {
        node: Ref::Node(root),
        field,
        to,
    };
    let part_of = |n: &str| Value::Text(Name::new(n).unwrap());
    let square = [int(-10_000), int(-10_000), int(10_000), int(10_000)];
    let claim = [part_of("c:a"), part_of("part:a")]
        .into_iter()
        .chain(square);
    let claim = Value::Array(vec![Value::Array(claim.collect())]);
    let storm = vec![
        set(sky::F_WEATHER, part_of("souls:storm")),
        set(sky::F_CLOUD, int(100)),
        set(sky::F_RAIN, int(90)),
        set(sky::F_WIND, int(80)),
        set(sky::F_WEATHER_UNTIL, int(20_000_000)),
        set(
            sky::F_STRIKE,
            Value::Array(vec![int(1_000), int(2_000), int(0)]),
        ),
    ];
    let mut sequence = 0;
    let mut run = |parameters, planned: u64, tick: i64| {
        sequence += 1;
        let i = Intent {
            actor: Actor::Creator(creator),
            verb: Name::new(VERB).unwrap(),
            target: None,
            parameters,
            sequence,
            basis: Version {
                lineage: LINEAGE,
                zone: Id::new(LINEAGE, 0).unwrap(),
                epoch: 1,
                sequence: planned,
            }
            .to_value(),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let rx = send(&world, &i);
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        let Value::Map(m) = decode(&answer(&rx)).unwrap().value else {
            panic!("a frame")
        };
        let (Some(Value::Array(v)), Some(Value::Map(a))) = (m.get(&1), m.get(&2)) else {
            panic!("a version and an answer")
        };
        let Some(Value::Uint(version)) = v.get(3) else {
            panic!("a sequence")
        };
        (a.clone(), *version)
    };
    let claims = vec![set(F_CLAIMS, claim)];
    // The sky's first start wrote the world node after version 0: planned before it, the batch is stale.
    let (a, now) = run(parameters(&claims), 0, 2);
    assert_eq!(a.get(&3), Some(&Value::Uint(2)), "stale");
    let (a, now) = run(parameters(&claims), now, 4);
    assert_eq!(a.get(&3), Some(&Value::Uint(1)), "the claim: {a:?}");
    // The answer comes at once; the run goes on past the storm's end.
    let (a, now) = run(parameters(&storm), now, 30);
    assert_eq!(a.get(&3), Some(&Value::Uint(1)), "the storm: {a:?}");
    let (a, now) = run(parameters_of(&Asked::Undo), now, 32);
    assert_eq!(a.get(&3), Some(&Value::Uint(1)), "the storm's undo: {a:?}");
    assert_eq!(
        (a.get(&8), a.get(&11)),
        (
            Some(&Value::Bytes(crate::undo::said::WEATHER_WORDS.into())),
            Some(&Value::Array(vec![part_of(crate::undo::said::WEATHER)]))
        ),
        "its receipt says that the weather stays"
    );
    let (a, _) = run(parameters_of(&Asked::Undo), now, 34);
    assert_eq!(a.get(&3), Some(&Value::Uint(1)), "the claim's undo: {a:?}");
    assert_eq!((a.get(&8), a.get(&11)), (None, None), "a plain receipt");
    world.stop();
    // The world node before the storm's undo and at the end.
    let mut before = BTreeMap::new();
    for bytes in recover(&store.bytes()).unwrap().records {
        if recorder::is_input(&bytes) {
            continue;
        }
        let part = replica::effects::Part::read(&bytes).unwrap();
        if part.effects.iter().any(|e| {
            (e.events.iter().flatten()).any(|ev| ev.name.as_str() == sim::edit::undo::EV_UNDONE)
        }) && before.is_empty()
        {
            let tree = live.tree();
            before = tree.node(tree.root()).unwrap().fields().clone();
        }
        live.apply(&part).unwrap();
    }
    let tree = live.tree();
    let end = tree.node(tree.root()).unwrap().fields();
    assert_ne!(
        before.get(&sky::F_WEATHER_NEXT),
        Some(&int(20_000_000)),
        "the timer had written the world's own weather"
    );
    for k in sky::F_WEATHER..=sky::F_WEATHER_NEXT {
        assert_eq!(
            end.get(&k),
            before.get(&k),
            "field {k} of the weather stays"
        );
    }
    let none = Some(Value::Array(Vec::new()));
    assert_eq!(end.get(&sky::F_STRIKE).cloned(), none, "no strike");
    assert_eq!(end.get(&F_CLAIMS).cloned(), none, "no claim");
}

/// S10c: the clock thread's queue to the edit checker dropped (the clock ended, for any reason, `run_due`'s error
/// among them) wakes a checker waiting for bodies with no deadline, as in lockstep: refused, never blocked.
#[test]
fn s10c_a_checker_waiting_with_no_deadline_wakes_when_the_clocks_queue_drops() {
    let walkers = Arc::new(buildsafe::Moving::default());
    let waiting = {
        let w = Arc::clone(&walkers);
        thread::spawn(move || w.fresh(5, None).is_err())
    };
    let (tx, _rx) = channel();
    let queue = EditQueue {
        tx,
        parts: BTreeMap::new(),
        walkers,
        offered: std::cell::Cell::new(0),
        running: Some(std::cell::Cell::new(5)),
        held: None,
        gone: std::cell::Cell::new(false),
        waiting: std::cell::Cell::new(EDITS_WAITING_MOST),
        turns: Default::default(),
    };
    // #8788: a full line is empty once the checker's thread is gone.
    assert!(queue.full());
    queue.gone();
    assert!(!queue.full(), "the next edit is refused for the checker");
    thread::sleep(Duration::from_millis(20));
    drop(queue);
    assert!(waiting.join().unwrap(), "woken and refused");
}

#[test]
fn g1b_edits_are_recorded_and_a_lockstep_run_logs_the_same_bytes() {
    let (a, kinds) = edits_log();
    let (b, _) = edits_log();
    assert_eq!(kinds, [1, 1, 2], "place, remove, a Soul's refused edit");
    let records = recover(&a).unwrap().records;
    let verbs: Vec<String> = recorder::inputs(&records)
        .unwrap()
        .into_iter()
        .flat_map(|(_, i)| i)
        .filter_map(|i| match i {
            Input::Intent { verb, .. } => Some(verb.as_str().to_owned()),
            _ => None,
        })
        .collect();
    println!("recorded inputs: {verbs:?}; log {} bytes", a.len());
    assert_eq!(
        verbs, ["souls:edit"; 3],
        "every edit is one of the recorder's inputs"
    );
    assert_eq!(
        replica::ids::sha256(&a),
        replica::ids::sha256(&b),
        "the same edits at the same ticks write the same log"
    );
}

/// #8271: a creator's edit marked check only is planned and judged as its edit is and answered as its commit
/// would answer it (a receipt with no entries and no names), and the log stays byte for byte as
/// it was: no part, no input record, no answer row. A Soul's check-only edit is refused as its edit is, and logs
/// nothing either. The same batch sent as an edit then commits, under its own receipt.
#[test]
fn a_check_only_edit_is_answered_as_its_commit_would_be_and_logs_nothing() {
    use replica::edit::wire::{VERB, parameters, with_check};
    use replica::edit::{Op, Ref, Spot};
    use replica::pose::{Quat, Support, Vec3};
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 0, 0);
    let tree = w.replica.tree();
    let room = tree
        .children(tree.root())
        .and_then(|c| c.first())
        .and_then(|h| tree.node(*h))
        .map(|n| n.id())
        .expect("a room");
    let kinds = toggles::kinds();
    let item = kinds
        .keys()
        .find(|k| k.starts_with("souls:item@"))
        .map(|k| Name::new(k).unwrap())
        .unwrap();
    let creator = Id::new(Scope([0xc8; 16]), 8271).unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.edits = Some(edit::World { creator, kinds });
    let over = Arc::clone(&cfg.let_go);
    let over = || over.load(std::sync::atomic::Ordering::SeqCst);
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let place = Op::Place {
        name: 1,
        kind: item,
        parent: Ref::Node(room),
        at: Spot {
            slot: None,
            position: Vec3::new(1_000_000, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let intent = |actor: Actor, sequence: u64, check: bool| Intent {
        actor,
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters: with_check(parameters(std::slice::from_ref(&place)), check),
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let run = |i: Intent, tick: i64| {
        let rx = send(&world, &i);
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick, done }).unwrap();
        ran.recv().unwrap();
        answer(&rx)
    };
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: 1, done }).unwrap();
    ran.recv().unwrap();
    let before = store.bytes();
    // Taken at one tick, judged at the next: the check's answer.
    let checked = run(intent(Actor::Creator(creator), 1, true), 3);
    let (kind, _, entries) = read(&checked);
    assert_eq!(
        kind, 1,
        "a check-only edit the world would take is a receipt"
    );
    assert!(entries.is_empty(), "a check writes no entry");
    assert_eq!(
        over(),
        1,
        "and what it was judged on is dropped off the clock"
    );
    let Value::Map(m) = decode(&checked).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer")
    };
    assert!(
        a.get(&6).is_none_or(|n| *n == Value::Map(BTreeMap::new())),
        "a check names no id: {a:?}"
    );
    let soul = Actor::Soul(Id::new(Scope([0xdd; 16]), 1).unwrap());
    let refused = run(intent(soul, 1, true), 5);
    assert_eq!(read(&refused).0, 2, "a Soul's check-only edit is refused");
    assert_eq!(
        read(&refused).1,
        Value::Text(Name::new("edit.not-the-creator").unwrap())
    );
    assert_eq!(
        replica::ids::sha256(&store.bytes()),
        replica::ids::sha256(&before),
        "a check-only edit, taken or refused, leaves the log byte for byte"
    );
    // The same batch as an edit: committed, under a receipt with its entries.
    let placed = run(intent(Actor::Creator(creator), 2, false), 7);
    let (kind, _, entries) = read(&placed);
    assert_eq!(kind, 1, "the edit commits");
    assert!(!entries.is_empty(), "the edit writes its entries");
    assert_eq!(over(), 2, "an edit's too");
    assert_ne!(store.bytes(), before, "the edit is logged");
    world.stop();
}

/// A lockstep world with one room and no Souls, whose creator places things and takes them back (#10197).
struct Placing {
    world: World,
    let_go: Arc<std::sync::atomic::AtomicUsize>,
    steps_held: Arc<std::sync::atomic::AtomicUsize>,
    creator: Id,
    root: Id,
    room: Id,
    item: Name,
    tick: i64,
}

impl Placing {
    fn new(n: u64) -> Placing {
        let w = toggles::World::build(1, 0, 0);
        let tree = w.replica.tree();
        let root = tree.node(tree.root()).unwrap().id();
        let room = tree.children(tree.root()).unwrap()[0];
        let room = tree.node(room).unwrap().id();
        let kinds = toggles::kinds();
        let item = kinds.keys().find(|k| k.starts_with("souls:item@"));
        let item = Name::new(item.unwrap()).unwrap();
        let creator = Id::new(Scope([0xc8; 16]), n).unwrap();
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.lockstep = true;
        cfg.measures = false;
        cfg.edits = Some(edit::World { creator, kinds });
        let let_go = Arc::clone(&cfg.let_go);
        let steps_held = Arc::clone(&cfg.steps_held);
        let store = Held::new(Vec::new());
        let mut p = Placing {
            world: start(w.replica, toggles::rules(), store, cfg).unwrap(),
            let_go,
            steps_held,
            creator,
            root,
            room,
            item,
            tick: 0,
        };
        p.ticks(2);
        p
    }

    fn ticks(&mut self, n: i64) {
        self.tick += n;
        let (done, ran) = channel();
        let to = Event::RunTo {
            tick: self.tick,
            done,
        };
        self.world.events.send(to).unwrap();
        ran.recv().unwrap();
    }

    /// The world time of the `n`th tick from now, µs.
    fn at(&self, n: i64) -> Micros {
        (self.tick + n) * Config::new(LINEAGE, 1).tick.as_micros() as Micros
    }

    /// One thing placed `x` m along the room.
    fn place(&self, x: i64) -> BTreeMap<u64, Value> {
        replica::edit::wire::parameters(&[replica::edit::Op::Place {
            name: 1,
            kind: self.item.clone(),
            parent: replica::edit::Ref::Node(self.room),
            at: replica::edit::Spot {
                slot: None,
                position: replica::pose::Vec3::new(x * 1_000_000, 0, 0),
                orientation: replica::pose::Quat::IDENTITY,
                support: replica::pose::Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }])
    }

    /// Sent by the creator, planned on the world at `planned`: its answer to come.
    fn send(
        &self,
        sequence: u64,
        planned: u64,
        expiry: Micros,
        parameters: BTreeMap<u64, Value>,
    ) -> Receiver<Vec<u8>> {
        let creator = Actor::Creator(self.creator);
        self.send_by(creator, sequence, planned, expiry, parameters)
    }

    /// The same, sent by `actor`.
    fn send_by(
        &self,
        actor: Actor,
        sequence: u64,
        planned: u64,
        expiry: Micros,
        parameters: BTreeMap<u64, Value>,
    ) -> Receiver<Vec<u8>> {
        send(
            &self.world,
            &Intent {
                actor,
                verb: Name::new(replica::edit::wire::VERB).unwrap(),
                target: None,
                parameters,
                sequence,
                basis: Version {
                    lineage: LINEAGE,
                    zone: Id::new(LINEAGE, 0).unwrap(),
                    epoch: 1,
                    sequence: planned,
                }
                .to_value(),
                expiry,
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: None,
                body: None,
                reflex: false,
            },
        )
    }

    fn let_go(&self) -> usize {
        self.let_go.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// The words an answer carries beside its name.
fn told(frame: &[u8]) -> Option<Value> {
    let Value::Map(m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer")
    };
    a.get(&8).cloned()
}

/// What an answer is by name, `receipt` for one, and the world's version it names.
fn named(frame: &[u8]) -> (String, u64) {
    let Value::Map(m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Array(v)) = m.get(&1) else {
        panic!("a version")
    };
    let Some(Value::Uint(version)) = v.get(3) else {
        panic!("a sequence")
    };
    let name = match read(frame) {
        (1, ..) => "receipt".to_owned(),
        _ => reason(frame),
    };
    (name, *version)
}

/// #10197: undos and redos wait in the checker's line as edits do (#5216): each counts as one ([`CheckJob::edits`]).
/// Of 20 undos at once 8 are checked: one takes the newest edit back, and the others find the world changed since, each
/// in its turn (#10418), one a tick. The other 12 are refused by the line's name with nothing of them kept: one sent
/// again once the line is empty takes the edit before that back.
#[test]
fn undos_past_the_checkers_line_are_refused_by_name_and_one_sent_again_is_taken() {
    use replica::edit::wire::{Asked, parameters_of};
    let mut p = Placing::new(1);
    let mut version = 0;
    for k in 1..=2 {
        let placed = p.send(k, version, Micros::MAX, p.place(k as i64));
        p.ticks(2);
        let (name, now) = named(&answer(&placed));
        assert_eq!(name, "receipt", "thing {k} is placed");
        version = now;
    }
    let undo = || parameters_of(&Asked::Undo);
    let sent: Vec<_> = (3..23)
        .map(|k| p.send(k, version, Micros::MAX, undo()))
        .collect();
    p.ticks(9);
    let mut ends: BTreeMap<String, usize> = BTreeMap::new();
    for rx in &sent {
        let (name, now) = named(&answer(rx));
        version = version.max(now);
        *ends.entry(name).or_default() += 1;
    }
    println!("20 undos at once: {ends:?}");
    assert_eq!(ends.get(EDIT_BUSY), Some(&12), "{ends:?}");
    assert_eq!(ends.get("receipt"), Some(&1), "{ends:?}");
    assert_eq!(ends.get("edit.stale"), Some(&7), "{ends:?}");
    assert_eq!(p.let_go(), 2 + 8, "what each was judged on is let go of");
    for (k, ends) in [(23, "receipt"), (24, "undo.nothing")] {
        let again = p.send(k, version, Micros::MAX, undo());
        p.ticks(2);
        let (name, now) = named(&answer(&again));
        assert_eq!(name, ends, "undo {k}");
        version = now;
    }
    p.world.stop();
}

/// #10418: the line of what makes the walkers a new map goes in the order it was asked in, but an edit is passed by
/// [`PASS_MOST`] others at most, and between two edits as many others go.
#[test]
fn an_edit_in_the_line_is_passed_by_so_many_and_no_more() {
    let id = |k| Id::new(Scope([0x18; 16]), k).unwrap();
    let other = |k| CheckJob::Held(Box::new((id(k), Vec::new(), 0)));
    let edit = |k| an_edit(id(k));
    let mut turns = Turns::default();
    turns
        .line
        .extend((1..=50).map(|k| in_line(other(k), false)));
    turns
        .line
        .extend([edit(101), edit(102)].map(|job| in_line(job, false)));
    turns.line.push_back(in_line(other(51), false));
    let mut went = Vec::new();
    while let Some(job) = turns.pick(&[], false) {
        went.push(match job.turn() {
            Some(Turn::Held(id) | Turn::Edit(id)) => id.counter(),
            _ => unreachable!(),
        });
    }
    let mut want: Vec<u64> = (1..=51).collect();
    want.insert(2 * PASS_MOST, 102);
    want.insert(PASS_MOST, 101);
    assert_eq!(
        went, want,
        "an edit after {PASS_MOST} others, and the next after as many"
    );
}

fn an_edit(id: Id) -> CheckJob {
    let edit = Edit {
        claim: None,
        intent: id,
        actor: Actor::Creator(id),
        planned: 0,
        ops: Vec::new(),
    };
    CheckJob::Edit(
        id,
        Arc::new(Sent {
            edit,
            stood: None,
            through: edit::Through::default(),
        }),
        Minter::new(id.scope()),
        0,
    )
}

fn in_line(job: CheckJob, ends: bool) -> InLine {
    InLine {
        job,
        ends,
        passed: 0,
    }
}

/// #10418: what ends something (a set-down, a part seated) goes before what begins something, in the order asked;
/// an edit waits for no more of them than of others, and nobody else is passed by more than [`PASS_MOST`] either.
#[test]
fn what_ends_something_goes_first_in_the_line_but_nobody_waits_for_ever() {
    let id = |k| Id::new(Scope([0x18; 16]), k).unwrap();
    let job = |k| CheckJob::Held(Box::new((id(k), Vec::new(), 0)));
    let edit = an_edit(id(200));
    let mut turns = Turns::default();
    turns.line.extend((1..=3).map(|k| in_line(job(k), false)));
    turns.line.push_back(in_line(edit, false));
    turns
        .line
        .extend((101..=112).map(|k| in_line(job(k), true)));
    let went = std::iter::from_fn(|| turns.pick(&[], false));
    let went: Vec<u64> = went.map(|j| j.turn().unwrap().act().counter()).collect();
    let want: Vec<u64> = (101..=110).chain([200, 1, 2, 3, 111, 112]).collect();
    assert_eq!(went, want);
}

/// #10418: set-downs and pick-ups that come one after another in the line share a map; an edit has its own, and its turn
/// comes after as many of them as before.
#[test]
fn those_that_share_a_map_are_picked_together_up_to_the_next_edit() {
    let id = |k| Id::new(Scope([0x18; 16]), k).unwrap();
    let job = |k| CheckJob::Held(Box::new((id(k), Vec::new(), 0)));
    let mut turns = Turns::default();
    turns.line.extend((1..=12).map(|k| in_line(job(k), k > 9)));
    turns.line.push_back(in_line(an_edit(id(200)), false));
    let mut together = || {
        let mut all: Vec<u64> = Vec::new();
        while let Some(job) = turns.pick(&[], !all.is_empty()) {
            all.push(job.turn().unwrap().act().counter());
            if !job.shares() {
                break;
            }
        }
        all
    };
    let first: Vec<u64> = (10..=12).chain(1..=7).collect();
    assert_eq!(together(), first, "what ends something first");
    assert_eq!(together(), [200], "the edit has its turn");
    assert_eq!(together(), [8, 9]);
    assert!(together().is_empty());
}

/// #10418: a take found beside a crew that raises a part is not tried again, and keeps nobody else waiting, until that
/// crew is done; also while the part it holds up waits in the line to be put in its place. Then it goes.
#[test]
fn a_take_beside_a_raise_stands_in_the_line_until_that_is_done() {
    use crate::assembly::{Ready, Step};
    let id = |k| Id::new(Scope([0x18; 16]), k).unwrap();
    let part = |k, step| {
        let r = Ready {
            by: None,
            activity: id(k),
            step,
            effects: Vec::new(),
            holders: Vec::new(),
        };
        let job = CheckJob::Part(Box::new((r, 0, check_times::Times::asked())));
        in_line(job, step.ends())
    };
    let mut turns = Turns::default();
    let next = |turns: &mut Turns, raising: &[Id]| {
        let job = turns.pick(raising, false)?;
        Some(job.turn().unwrap().act().counter())
    };
    turns.line.push_back(part(2, Step::Taken));
    turns.beside.insert(id(2), id(1));
    assert_eq!(next(&mut turns, &[id(1)]), None, "the other crew raises");
    turns.line.push_back(part(3, Step::Taken));
    assert_eq!(next(&mut turns, &[id(1)]), Some(3), "nobody waits for it");
    turns.line.push_back(part(1, Step::Seated));
    assert_eq!(next(&mut turns, &[]), Some(1), "the part held up first");
    assert_eq!(next(&mut turns, &[]), Some(2), "then it goes");
    assert!(turns.beside.is_empty() && turns.line.is_empty());
}

/// #10418: a stream of set-downs without end: one that begins something still has its turn after [`PASS_MOST`].
#[test]
fn a_stream_of_set_downs_keeps_nobody_waiting() {
    let id = |k| Id::new(Scope([0x18; 16]), k).unwrap();
    let job = |k| CheckJob::Held(Box::new((id(k), Vec::new(), 0)));
    let mut turns = Turns::default();
    turns.line.push_back(in_line(job(1), false));
    turns.line.push_back(in_line(job(2), true));
    let went = (3..).position(|k| {
        let one = turns.pick(&[], false).and_then(|j| j.turn());
        turns.line.push_back(in_line(job(k), true));
        one == Some(Turn::Held(id(1)))
    });
    assert_eq!(went, Some(PASS_MOST));
}

/// #10197: who asks is looked at before the line: a Soul's edits and undos are refused by name, the creator's edit
/// sent in the same tick is taken, and so is one of the creator's helper under its claim.
#[test]
fn only_a_creators_edits_and_its_helpers_wait_in_the_checkers_line() {
    use replica::edit::claims::F_CLAIMS;
    use replica::edit::wire::{Asked, parameters_of, with_claim};
    let mut p = Placing::new(3);
    let soul = Actor::Soul(Id::new(Scope([0xdd; 16]), 1).unwrap());
    let sent: Vec<_> = (1..=20)
        .map(|k| {
            let asked = match k % 2 {
                0 => parameters_of(&Asked::Undo),
                _ => p.place(k as i64),
            };
            p.send_by(soul, k, 0, Micros::MAX, asked)
        })
        .collect();
    let placed = p.send(1, 0, Micros::MAX, p.place(1));
    p.ticks(2);
    let (name, version) = named(&answer(&placed));
    assert_eq!(name, "receipt", "the creator's is taken");
    let refused: Vec<_> = sent.iter().map(answer).collect();
    for frame in &refused {
        assert_eq!(named(frame).0, "edit.not-the-creator");
    }
    // In the words the checker has for a creator's helper with no claim: of an edit, and of an undo.
    let by_helper = Actor::Creator(Id::new(Scope([0xc9; 16]), 7).unwrap());
    for (k, asked) in [p.place(2), parameters_of(&Asked::Undo)]
        .into_iter()
        .enumerate()
    {
        let sent = p.send_by(by_helper, k as u64 + 1, version, Micros::MAX, asked);
        p.ticks(2);
        let frame = answer(&sent);
        assert_eq!(named(&frame).0, "edit.not-the-creator");
        assert!(told(&frame).is_some(), "words");
        assert_eq!(told(&frame), told(&refused[k]), "the same words");
    }
    // The creator gives a helper an area, 20 m to 40 m along the room, and the helper places a thing there.
    let name = |n: &str| Name::new(n).unwrap();
    let int = replica::sky::int;
    let claim = Value::Array(vec![
        Value::Text(name("c:a")),
        Value::Text(name("part:a")),
        int(20_000),
        int(-20_000),
        int(40_000),
        int(20_000),
        Value::Text(name(&format!("helper:h{}-7", "c9".repeat(16)))),
    ]);
    let given = replica::edit::wire::parameters(&[replica::edit::Op::Set {
        node: replica::edit::Ref::Node(p.root),
        field: F_CLAIMS,
        to: Value::Array(vec![claim]),
    }]);
    let given = p.send(2, version, Micros::MAX, given);
    p.ticks(2);
    let (ends, version) = named(&answer(&given));
    assert_eq!(ends, "receipt", "the claim stands");
    let under = with_claim(p.place(30), Some(&name("c:a")));
    let built = p.send_by(by_helper, 3, version, Micros::MAX, under);
    p.ticks(2);
    assert_eq!(named(&answer(&built)).0, "receipt", "the helper's is taken");
    p.world.stop();
}

/// #10197: the step of a build an edit names is kept while the edit is open: one refused for a text that is no name,
/// one refused for who asks and one that is placed leave none.
#[test]
fn an_edit_that_has_ended_keeps_no_build_step() {
    let mut p = Placing::new(5);
    let soul = Actor::Soul(Id::new(Scope([0xdd; 16]), 1).unwrap());
    let creator = Actor::Creator(p.creator);
    let step = |mut asked: BTreeMap<u64, Value>| {
        asked.insert(3, Value::Bytes(b"a shed".to_vec()));
        asked.insert(4, Value::Bytes(b"its floor".to_vec()));
        asked
    };
    let no_name = step(replica::edit::wire::parameters(&[replica::edit::Op::Set {
        node: replica::edit::Ref::Node(p.room),
        field: 90,
        to: Value::Text(Name::new("no-name").unwrap()),
    }]));
    let ends = [
        (creator, 1, no_name.clone(), TEXT_NOT_A_NAME),
        (soul, 1, no_name, TEXT_NOT_A_NAME),
        (soul, 2, step(p.place(1)), "edit.not-the-creator"),
        (creator, 2, step(p.place(1)), "receipt"),
    ];
    for (actor, sequence, asked, name) in ends {
        let sent = p.send_by(actor, sequence, 0, Micros::MAX, asked);
        p.ticks(2);
        assert_eq!(named(&answer(&sent)).0, name);
        let held = p.steps_held.load(std::sync::atomic::Ordering::SeqCst);
        assert_eq!(held, 0, "a step is left of {name}");
    }
    p.world.stop();
}

/// #10197: an undo's check is contained like an edit's: answered by name, and the same undo sent again takes the
/// edit back.
#[test]
fn an_undo_whose_check_panics_is_answered_by_name_and_the_next_is_checked() {
    use replica::edit::wire::{Asked, parameters_of};
    let mut p = Placing::new(4);
    let undo = || parameters_of(&Asked::Undo);
    let mut version = 0;
    let mut ends = Vec::new();
    for (k, asked) in [p.place(1), undo(), undo(), p.place(2)]
        .into_iter()
        .enumerate()
    {
        if k == 1 {
            let mut breaks = BREAKS.lock().unwrap_or_else(|p| p.into_inner());
            breaks.insert(p.creator);
        }
        let sent = p.send(k as u64 + 1, version, Micros::MAX, asked);
        p.ticks(2);
        let (name, now) = named(&answer(&sent));
        version = version.max(now);
        ends.push(name);
    }
    assert_eq!(ends, ["receipt", EDIT_FAILED, "receipt", "receipt"]);
    p.world.stop();
}

/// #10197: an edit whose time ends while it is checked is refused, and what it was judged on is dropped off the
/// clock as a written one's is.
#[test]
fn an_edit_whose_time_ends_while_it_is_checked_is_let_go_of_off_the_clock() {
    let mut p = Placing::new(2);
    // Taken at the next tick, its check read at the one after: its time ends between the two.
    let late = p.send(1, 0, p.at(1) + 1, p.place(1));
    p.ticks(2);
    assert_eq!(named(&answer(&late)).0, TIMED_OUT);
    assert_eq!(p.let_go(), 1, "checked, and let go of");
    let placed = p.send(2, 0, Micros::MAX, p.place(1));
    p.ticks(2);
    assert_eq!(named(&answer(&placed)).0, "receipt", "nothing of it stood");
    assert_eq!(p.let_go(), 2);
    p.world.stop();
}

/// #8271: a check is not an input, so a world fed back its recorded inputs never sees it. A check, then an edit
/// that adds a thing: fed back the inputs the log recorded, the world writes the same effects and names the thing
/// by the same id; restarted from the log, it goes on from the same tree.
#[test]
fn a_check_then_an_edit_replays_and_restarts_to_the_same_ids_and_tree() {
    use replica::edit::wire::{VERB, parameters, with_check};
    use replica::edit::{Op, Ref, Spot};
    use replica::pose::{Quat, Support, Vec3};
    let fixture = toggles::World::build(1, 1, 0);
    let tree = fixture.replica.tree();
    let room = tree
        .node(tree.children(tree.root()).unwrap()[0])
        .unwrap()
        .id();
    let kinds = toggles::kinds();
    let item = Name::new(kinds.keys().find(|k| k.starts_with("souls:item@")).unwrap()).unwrap();
    let creator = Id::new(Scope([0xc3; 16]), 1).unwrap();
    let place = |sequence: u64, check: bool| {
        let op = Op::Place {
            name: 1,
            kind: item.clone(),
            parent: Ref::Node(room),
            at: Spot {
                slot: None,
                position: Vec3::new(sequence as i64 * 1_000_000, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let i = Intent {
            actor: Actor::Creator(creator),
            verb: Name::new(VERB).unwrap(),
            target: None,
            parameters: with_check(parameters(&[op]), check),
            sequence,
            basis: Version {
                lineage: LINEAGE,
                zone: Id::new(LINEAGE, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        encode(&i.to_value()).unwrap()
    };
    let cfg = || {
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.lockstep = true;
        cfg.measures = false;
        cfg.edits = Some(edit::World {
            creator,
            kinds: kinds.clone(),
        });
        cfg
    };
    let execute = |store: Held, script: &[(i64, Vec<u8>)], to: i64| {
        let world = start(
            toggles::World::build(1, 1, 0).replica,
            toggles::rules(),
            store.clone(),
            cfg(),
        )
        .unwrap();
        let answers: Vec<_> = script
            .iter()
            .map(|(tick, bytes)| {
                let (reply, rx) = channel();
                world
                    .events
                    .send(Event::ArrivalAt {
                        tick: *tick,
                        bytes: bytes.clone(),
                        reply,
                    })
                    .unwrap();
                rx
            })
            .collect();
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick: to, done }).unwrap();
        ran.recv_timeout(Duration::from_secs(30)).unwrap();
        let frames: Vec<_> = answers.iter().map(answer).collect();
        world.stop();
        (store.bytes(), frames)
    };
    let placed = |frame: &[u8]| {
        let Value::Map(mut f) = decode(frame).unwrap().value else {
            panic!("frame")
        };
        let Value::Map(a) = f.remove(&2).unwrap() else {
            panic!("answer")
        };
        let Value::Map(names) = &a[&6] else {
            panic!("names: {a:?}")
        };
        replica::effects::read_id(&names[&1]).unwrap()
    };
    let tree_of = |log: &[u8]| {
        let mut t = toggles::World::build(1, 1, 0).replica.tree().frozen();
        let header = toggles::World::build(1, 1, 0).replica.header().clone();
        sim::checkpoint::replay(&mut t, &header, &recover(log).unwrap().records, 0).unwrap();
        t.to_state()
    };
    // Live: a check at one tick, the edit at a later one.
    let (live, frames) = execute(
        Held::new(Vec::new()),
        &[(1, place(1, true)), (3, place(2, false))],
        5,
    );
    assert_eq!(read(&frames[0]).0, 1, "the check is taken");
    assert_eq!(read(&frames[1]).0, 1, "the edit commits");
    let id = placed(&frames[1]);
    // Fed back what the log recorded: the intents its answer rows logged, at the ticks its inputs name.
    let records = recover(&live).unwrap().records;
    let mut logged = BTreeMap::new();
    for record in records.iter().filter(|r| !recorder::is_input(r)) {
        let part = Part::read(record).unwrap();
        let Some(Value::Array(rows)) = part.rest.get(&ANSWERED) else {
            continue;
        };
        for row in rows {
            let Value::Map(fields) = row else { continue };
            if let (Some(id), Some(input)) = (fields.get(&3), fields.get(&5)) {
                logged.insert(
                    replica::effects::read_id(id).unwrap(),
                    encode(input).unwrap(),
                );
            }
        }
    }
    let fed: Vec<_> = recorder::inputs(&records)
        .unwrap()
        .into_iter()
        .flat_map(|(tick, inputs)| {
            inputs
                .into_iter()
                .filter_map(|i| match i {
                    Input::Intent { id, .. } => Some((tick as i64, logged[&id].clone())),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(fed.len(), 1, "the log recorded the edit alone");
    let (again, refed) = execute(Held::new(Vec::new()), &fed, 5);
    assert_eq!(placed(&refed[0]), id, "fed back, the thing has its live id");
    assert_eq!(
        recorder::effect_hash(&records),
        recorder::effect_hash(&recover(&again).unwrap().records),
        "fed back, the same effects"
    );
    assert_eq!(tree_of(&again), tree_of(&live), "fed back, the same tree");
    // Restarted from the live log: the same tree, and the next edit's thing a new id.
    let (restarted, next) = execute(Held::new(live.clone()), &[(7, place(3, false))], 9);
    let (refed_on, refed_next) = execute(Held::new(again), &[(7, place(3, false))], 9);
    assert_eq!(
        placed(&next[0]),
        placed(&refed_next[0]),
        "after a restart, the same next id"
    );
    assert!(placed(&next[0]).counter() > id.counter());
    assert_eq!(
        tree_of(&restarted),
        tree_of(&refed_on),
        "after a restart, the same tree"
    );
}

/// #3699: a creator's edit may carry words (an event's): the world keeps them in its text store for everyone and
/// logs their reference, so the edit is taken and no byte of the words reaches the log.
#[test]
fn a_creators_edit_keeps_its_words_and_logs_their_reference() {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref, Spot};
    use replica::pose::{Quat, Support, Vec3};
    let store = Held::new(Vec::new());
    let w = toggles::World::build(1, 0, 0);
    let tree = w.replica.tree();
    let room = tree
        .children(tree.root())
        .and_then(|c| c.first())
        .and_then(|h| tree.node(*h))
        .map(|n| n.id())
        .expect("a room");
    let kinds = toggles::kinds();
    let item = Name::new(kinds.keys().find(|k| k.starts_with("souls:item@")).unwrap()).unwrap();
    let creator = Id::new(Scope([0xc2; 16]), 1).unwrap();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.edits = Some(edit::World { creator, kinds });
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    const SAID: &[u8] = b"market-on-the-green at nine";
    let place = Op::Place {
        name: 1,
        kind: item,
        parent: Ref::Node(room),
        at: Spot {
            slot: None,
            position: Vec3::new(1_000_000, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(
            30,
            Value::Map(BTreeMap::from([(
                words::WORDS,
                Value::Bytes(SAID.to_vec()),
            )])),
        )]),
    };
    let i = Intent {
        actor: Actor::Creator(creator),
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters: parameters(&[place]),
        sequence: 1,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let rx = send(&world, &i);
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: 2, done }).unwrap();
    ran.recv().unwrap();
    let f = answer(&rx);
    world.stop();
    assert_eq!(read(&f).0, 1, "taken: {:?}", decode(&f).unwrap().value);
    let log = store.bytes();
    assert!(
        !log.windows(SAID.len()).any(|w| w == SAID),
        "no byte of the words in the log"
    );
}

/// K18d reservations are taken by recorded intake, independent of checker completion. Interleaved normal
/// intents and refused edits never reuse those counters; replay and restart preserve published names.
#[test]
fn k18d_reservations_interleave_record_replay_and_recover_without_aliasing() {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref, Spot};
    use replica::pose::{Quat, Support, Vec3};
    let fixture = toggles::World::build(1, 1, 0);
    let room = fixture
        .replica
        .tree()
        .children(fixture.replica.tree().root())
        .unwrap()[0];
    let room = fixture.replica.tree().node(room).unwrap().id();
    let kinds = toggles::kinds();
    let item = Name::new(kinds.keys().find(|k| k.starts_with("souls:item@")).unwrap()).unwrap();
    let creator = Id::new(Scope([0xc1; 16]), 1).unwrap();
    let place = |actor, sequence| Intent {
        actor,
        verb: Name::new(VERB).unwrap(),
        target: None,
        parameters: parameters(&[Op::Place {
            name: 1,
            kind: item.clone(),
            parent: Ref::Node(room),
            at: Spot {
                slot: None,
                position: Vec3::new(sequence as i64 * 1_000_000, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }]),
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let cfg = || {
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.lockstep = true;
        cfg.measures = false;
        cfg.edits = Some(edit::World {
            creator,
            kinds: kinds.clone(),
        });
        cfg
    };
    let scripted: Vec<(i64, Vec<u8>)> = vec![
        (
            1,
            encode(&place(Actor::Creator(creator), 1).to_value()).unwrap(),
        ),
        (
            1,
            encode(&toggle(fixture.pairs[0].0, fixture.pairs[0].1, 1, i64::MAX).to_value())
                .unwrap(),
        ),
        (
            1,
            encode(&place(Actor::Creator(Id::new(Scope([0xc2; 16]), 1).unwrap()), 1).to_value())
                .unwrap(),
        ),
        (
            3,
            encode(&place(Actor::Creator(creator), 2).to_value()).unwrap(),
        ),
    ];
    let execute = |script: &[(i64, Vec<u8>)]| {
        let store = Held::new(Vec::new());
        let world = start(
            toggles::World::build(1, 1, 0).replica,
            toggles::rules(),
            store.clone(),
            cfg(),
        )
        .unwrap();
        let answers: Vec<_> = script
            .iter()
            .map(|(tick, bytes)| {
                let (reply, rx) = channel();
                world
                    .events
                    .send(Event::ArrivalAt {
                        tick: *tick,
                        bytes: bytes.clone(),
                        reply,
                    })
                    .unwrap();
                rx
            })
            .collect();
        let (done, ran) = channel();
        world.events.send(Event::RunTo { tick: 5, done }).unwrap();
        ran.recv_timeout(Duration::from_secs(30)).unwrap();
        let frames: Vec<_> = answers.iter().map(answer).collect();
        world.stop();
        (store.bytes(), frames)
    };
    let (logged, frames) = execute(&scripted);
    assert_eq!(
        frames.iter().map(|f| read(f).0).collect::<Vec<_>>(),
        [1, 1, 2, 1]
    );
    let answer_fields = |frame: &[u8]| {
        let Value::Map(mut frame) = decode(frame).unwrap().value else {
            panic!("frame")
        };
        let Value::Map(answer) = frame.remove(&2).unwrap() else {
            panic!("answer")
        };
        answer
    };
    let placed = |frame: &[u8]| {
        let fields = answer_fields(frame);
        let Value::Map(names) = &fields[&6] else {
            panic!("names")
        };
        replica::effects::read_id(&names[&1]).unwrap()
    };
    let first = placed(&frames[0]);
    let second = placed(&frames[3]);
    let normal = replica::effects::read_id(&answer_fields(&frames[1])[&4]).unwrap();
    assert_ne!(
        first, normal,
        "a normal intent cannot consume the in-flight edit's name"
    );
    assert!(
        second.counter() > normal.counter() + 2,
        "the refused edit's intent and reserved name leave distinct counters"
    );
    let records = recover(&logged).unwrap().records;
    let mut input_bytes = BTreeMap::new();
    for record in records.iter().filter(|r| !recorder::is_input(r)) {
        let part = Part::read(record).unwrap();
        let Some(Value::Array(rows)) = part.rest.get(&ANSWERED) else {
            continue;
        };
        for row in rows {
            let Value::Map(fields) = row else { continue };
            if let (Some(id), Some(input)) = (fields.get(&3), fields.get(&5)) {
                input_bytes.insert(
                    replica::effects::read_id(id).unwrap(),
                    encode(input).unwrap(),
                );
            }
        }
    }
    let replay: Vec<_> = recorder::inputs(&records)
        .unwrap()
        .into_iter()
        .flat_map(|(tick, inputs)| {
            inputs
                .into_iter()
                .filter_map(|input| match input {
                    Input::Intent { id, .. } => Some((tick as i64, input_bytes[&id].clone())),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(replay, scripted);
    let (again, replayed) = execute(&replay);
    assert_eq!(
        recorder::effect_hash(&records),
        recorder::effect_hash(&recover(&again).unwrap().records)
    );
    assert_eq!(placed(&replayed[0]), first);
    assert_eq!(placed(&replayed[3]), second);

    let store = Held::new(logged);
    let world = start(
        toggles::World::build(1, 1, 0).replica,
        toggles::rules(),
        store,
        cfg(),
    )
    .unwrap();
    let received = send(&world, &place(Actor::Creator(creator), 3));
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: 8, done }).unwrap();
    ran.recv_timeout(Duration::from_secs(30)).unwrap();
    let after = placed(&answer(&received));
    assert!(
        after.counter() > second.counter(),
        "recovery does not reuse a published name"
    );
    world.stop();
    // A doorway's published name is a link, and its retirement must not make that name reusable.
    let fixture = toggles::World::build(1, 1, 0);
    let root = fixture
        .replica
        .tree()
        .node(fixture.replica.tree().root())
        .unwrap()
        .id();
    let link = Id::new(LINEAGE, 9_000).unwrap();
    let store = Held::new(Vec::new());
    let (mut log, _) = sim::log::Log::open(store.clone(), 1).unwrap();
    let mut admitted = fixture.replica.tree().frozen();
    let admitted_rules = replica::tree::Rules {
        kinds: toggles::kinds(),
        ..Default::default()
    };
    for (k, change) in [
        Change::Link {
            link,
            ty: Name::new("souls:tied-to").unwrap(),
            ends: [root, room],
            owner: replica::world_model::End::First,
            audience: Audience::Everyone,
        },
        Change::Unlink { link },
    ]
    .into_iter()
    .enumerate()
    {
        let effect = Effect {
            envelope: Envelope {
                sequence: fixture.replica.version() + k as u64,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: root,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: BTreeMap::new(),
            }]),
            events: None,
            rest: BTreeMap::new(),
        };
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(fixture.replica.header().hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ])))
        .unwrap();
        // Same canonical T6 link type as the tree fixtures; real entry/kind/endpoint/ownership rules apply.
        admitted
            .commit(
                fixture.replica.header(),
                &Part::read(&bytes).unwrap(),
                &admitted_rules,
            )
            .unwrap();
        let record = log.append(bytes).unwrap();
        log.wait_durable(record).unwrap();
    }
    drop(log);
    let world = start(fixture.replica, toggles::rules(), store, cfg()).unwrap();
    let received = send(&world, &place(Actor::Creator(creator), 1));
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: 2, done }).unwrap();
    ran.recv_timeout(Duration::from_secs(30)).unwrap();
    assert!(
        placed(&answer(&received)).counter() > link.counter(),
        "a retired published link name is never minted again after recovery"
    );
    world.stop();
    println!("K18d: reserved place/normal/refusal/replay/restart IDs remain distinct");
}

/// `"<name>":{"items":n,"oldest_us":m}` in a health file: (n, m).
fn queue(health: &str, name: &str) -> (u64, u64) {
    let at = health
        .find(&format!("\"{name}\":{{\"items\":"))
        .expect(name);
    let rest = &health[at + name.len() + 12..];
    let num = |s: &str| {
        s.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
    };
    let items = num(rest);
    let rest = &rest[rest.find("\"oldest_us\":").unwrap() + 12..];
    (items.parse().unwrap(), num(rest).parse().unwrap())
}

/// `"written":n` in a health file: which write of the file it is.
fn written(health: &str) -> u64 {
    let at = health.find("\"written\":").expect("written") + 10;
    health[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap()
}

/// Reads the health file at `path` until `done` holds for it. The deadline only stops a hung test: the health
/// thread and this one may be starved for seconds on a loaded runner, so no bound here is a measure.
fn health_until(path: &std::path::Path, what: &str, mut done: impl FnMut(&str) -> bool) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let h = std::fs::read_to_string(path).unwrap_or_default();
        if !h.is_empty() && done(&h) {
            return h;
        }
        assert!(Instant::now() < deadline, "{what} within 30 s: {h}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn o4_a2_a4_health_shows_phases_and_queues_and_updates_with_the_clock_stuck() {
    let dir = std::env::temp_dir().join(format!("o4-health-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("health.json");
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.health = Some(path.clone());
    // #7594: an act's deadline is world time, and a held clock thread's catch-up runs world time on as fast as it
    // can tick: an act opened then, held longer than its deadline, ends `act.timed-out` unless its check comes
    // back within those few catch-up ticks, which a loaded machine's checker does not. Here an act may stay open
    // until its intent expires, so how long the hold lasts on this machine has no bearing on its answer.
    let open = 600_000_000;
    cfg.deadline = open;
    let world = start(w.replica, toggles::rules(), Held::new(Vec::new()), cfg).unwrap();
    let later = now() + open;
    for s in 1..=20 {
        answer(&send(&world, &toggle(pairs[0].0, pairs[0].1, s, later)));
    }
    // A2: each tick's phases against the budget, and every queue's oldest item, in the first write after the 20
    // answers (the file is written every 2 s; on a loaded runner, later).
    let h = health_until(&path, "a write after the 20 answers", |h| {
        measures::PARTS
            .iter()
            .all(|p| h.contains(&format!("\"{p}\":{{\"count\":20,")))
    });
    assert!(h.contains("\"budget_us\":50000"), "{h}");
    for p in measures::PHASES {
        assert!(h.contains(&format!("\"{p}\":")), "phase {p}: {h}");
    }
    for p in measures::PARTS {
        assert!(
            h.contains(&format!("\"{p}\":{{\"count\":20,")),
            "part {p}: {h}"
        );
    }
    for q in measures::QUEUES {
        assert_eq!(queue(&h, q).0, 0, "queue {q} is empty at rest: {h}");
    }

    // A4: the clock thread held until the test lets it go (#7594: by events, never a length of time, so no machine
    // is too slow for it); the health file keeps coming every 2 s, its arrival waiting and ageing. Stuck is read
    // from the file itself (the arrival still queued: only the clock thread takes it) and the writes are counted
    // by its own `written`, so a starved reader misses none of them and sees no false gap.
    let (held, is_held) = channel();
    let (release, until) = channel();
    world
        .events
        .send(Event::Hold {
            held,
            release: until,
        })
        .unwrap();
    is_held.recv().expect("the clock thread held");
    let rx = send(&world, &toggle(pairs[1].0, pairs[1].1, 1, later));
    // (write, arrivals oldest µs) of each health file read while the arrival waits: three of them, then let go.
    let mut seen: Vec<(u64, u64)> = Vec::new();
    health_until(&path, "three writes while the arrival waits", |h| {
        let (items, oldest) = queue(h, "arrivals");
        if items > 0 && seen.last().is_none_or(|s| s.0 != written(h)) {
            seen.push((written(h), oldest));
        }
        seen.len() >= 3
    });
    eprintln!(
        "o4 a4: health.json writes while the clock thread is held (write, arrivals oldest µs): {seen:?}"
    );
    let every = u64::try_from(measures::EVERY.as_micros()).unwrap();
    for pair in seen.windows(2) {
        assert!(
            pair[1].1 >= pair[0].1 + (pair[1].0 - pair[0].0) * every,
            "every 2 s, the arrival older each time: {seen:?}"
        );
    }
    assert!(seen[2].1 >= 2 * every, "{seen:?}");
    release.send(()).unwrap();
    let got = read(&answer(&rx));
    assert_eq!(got.0, 1, "answered once the clock thread is back: {got:?}");
    health_until(
        &path,
        "the arrival taken once the clock thread is back",
        |h| queue(h, "arrivals").0 == 0,
    );
    world.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

// --- E7b (#3516): the clock's mapping on the zone root. ----------------------------------------------------

/// The mapping the root record of a copy holds.
fn root_mapping(copy: &sync::Copy, place: Id) -> Option<Mapping> {
    let rec = copy.record(copy.roots().get(&place)?)?;
    let Value::Map(m) = decode(rec).ok()?.value else {
        return None;
    };
    let Some(Value::Map(f)) = m.get(&6) else {
        return None;
    };
    Mapping::from_fields(f)
}

/// A lockstep lamps world at `rate`, run to tick `to`, then its root's mapping as a Soul's copy syncs it.
fn clock_run(store: Held, rate: (i64, i64), to: i64) -> Option<Mapping> {
    let w = toggles::World::build(1, 4, 0);
    let place = w.replica.header().zone;
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.rate = Some(rate);
    let world = start(w.replica, toggles::rules(), store, cfg).expect("the world starts");
    let (done, ran) = channel();
    world.events.send(Event::RunTo { tick: to, done }).unwrap();
    ran.recv().unwrap();
    // A Soul's copy: the scope the world grants every actor is the place, the zone's root (`sync_by_frames`).
    let mut copy = sync::Copy::default();
    sync_by_frames(&world, &mut copy, place);
    world.stop();
    root_mapping(&copy, place)
}

#[test]
fn w3b_a_mapped_free_running_fork_ticks_answers_and_restarts_without_a_gap() {
    // A filtered fork retains a world clock far below its real-time anchor and has no logged tick yet.
    struct MappedPace {
        real: Micros,
        zero: std::sync::OnceLock<Instant>,
    }
    impl Pace for MappedPace {
        fn now(&mut self) -> Micros {
            self.real + self.zero.get_or_init(Instant::now).elapsed().as_micros() as Micros
        }
        fn sleep_until(&mut self, _: Micros) {}
    }
    let real = 1_000_000_000_000;
    let first_mapping = Mapping::new(0, real - 1_000_000, 1, 1).unwrap();
    let mapping = Mapping::new(1_000_000, real, 1, 1).unwrap();
    let mappings = [first_mapping, mapping].map(TimeEffect::Mapping);
    let mut seed = toggles::World::build(1, 1, 0);
    let pair = seed.pairs[0];
    let effect = Effect {
        envelope: Envelope {
            sequence: seed.replica.version(),
            at: mapping.world_us,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node: seed.replica.header().zone,
        },
        body: Body::Time(mappings.to_vec()),
        events: None,
        rest: Rest::new(),
    };
    let part = Part::read(
        &encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(seed.replica.header().hash().to_bytes())),
            (2, Value::Array(vec![effect.to_value()])),
        ])))
        .unwrap(),
    )
    .unwrap();
    seed.replica.apply(&part).unwrap();
    let store = Held::new(Vec::new());
    let mut last_logged = None;
    for restart in 0..2 {
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.measures = true;
        cfg.rate = Some((1, 1));
        // Every tick states, so none of the parts counted below is a stop's own (#11928).
        cfg.state_every = 0;
        cfg.clock = Some(Box::new(MappedPace {
            real: real + restart * 1_000_000,
            zero: std::sync::OnceLock::new(),
        }));
        let world = start(seed.replica.frozen(), toggles::rules(), store.clone(), cfg).unwrap();
        let response = answer(&send(
            &world,
            &toggle(pair.0, pair.1, restart as u64 + 1, 60_000_000),
        ));
        let beat = Arc::clone(&world.beat);
        let measured = Arc::clone(world.measures.as_ref().unwrap());
        world.stop();
        // Joined clock: measures and heartbeat now describe exactly the same completed ticks.
        let beat = beat.read();
        let health = replica::rules::json::parse(&measured.health(0)).unwrap();
        let Some(replica::rules::json::Value::Int(count)) =
            health.get("ticks").and_then(|t| t.get("count"))
        else {
            panic!("actual completed tick count: {health:?}");
        };
        let first = last_logged.map_or(20, |tick| tick + 1);
        assert_eq!(
            *count,
            i128::from(beat.0 - first + 1),
            "every due tick runs, including idle catch-up"
        );
        assert_eq!(read(&response).0, 1, "mapped free-running act is admitted");
        assert!(beat.0 >= 20, "the mapped clock advances: {beat:?}");
        assert!(
            beat.0 <= mapping.world_at(beat.1).unwrap().div_euclid(50_000),
            "heartbeat never precedes its start on the preserved world line: {beat:?}"
        );
        last_logged = recover(&store.bytes())
            .unwrap()
            .records
            .iter()
            .filter(|bytes| !recorder::is_input(bytes))
            .filter_map(|bytes| match Part::read(bytes).unwrap().rest.get(&TICK) {
                Some(Value::Uint(tick)) => Some(*tick as i64),
                _ => None,
            })
            .next_back();
        assert!(last_logged.is_some(), "receipt's actual logged tick");
    }
    let mut replay = seed.replica.frozen();
    let mut ticks = Vec::new();
    for bytes in recover(&store.bytes()).unwrap().records {
        if recorder::is_input(&bytes) {
            continue;
        }
        let part = Part::read(&bytes).unwrap();
        if let Some(Value::Uint(tick)) = part.rest.get(&TICK) {
            ticks.push(*tick);
        }
        replay.apply(&part).unwrap();
    }
    assert_eq!(
        ticks.first(),
        Some(&20),
        "first tick is due on the preserved world line"
    );
    assert!(
        ticks.windows(2).all(|w| w[1] > w[0]),
        "persisted ticks increase; idle ticks need no record: {ticks:?}"
    );
    assert_eq!(replay.tree().time(), &mappings);
    let tree = replay.tree();
    assert_eq!(
        Mapping::from_fields(tree.node(tree.root()).unwrap().fields()),
        Some(mapping)
    );
}

#[test]
fn e7b_a1_a3_the_mapping_is_on_the_root_with_its_effect_and_a_replay_gives_the_same() {
    let store = Held::new(Vec::new());
    let first = clock_run(store.clone(), (1, 1), 3);
    assert_eq!(first, Mapping::new(0, 0, 1, 1).ok(), "A1: a first start's");
    // A restart at another rate applies a new mapping, continuous with the last; one at the same rate writes none.
    let store = Held::new(store.bytes());
    let second = clock_run(store.clone(), (2, 1), 6).expect("A1: the new mapping");
    assert_eq!(second.rate(), Mapping::new(0, 0, 2, 1).unwrap().rate());
    let store = Held::new(store.bytes());
    assert_eq!(
        clock_run(store.clone(), (2, 1), 9),
        Some(second),
        "A1: kept"
    );
    let log = store.bytes();
    let parts: Vec<Part> = recover(&log)
        .unwrap()
        .records
        .iter()
        .filter(|r| !recorder::is_input(r))
        .map(|r| Part::read(r).unwrap())
        .collect();
    // A1: each mapping's time effect and the root's fields are in one part.
    let mut written = Vec::new();
    for p in &parts {
        let time: Vec<TimeEffect> = p
            .effects
            .iter()
            .filter_map(|e| match &e.body {
                Body::Time(t) => Some(t.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        if time.is_empty() {
            continue;
        }
        let sets = p.effects.iter().any(|e| match &e.body {
            Body::Changes(c) => c.iter().any(|c| {
                matches!(c.change, Change::Set { field, .. } if field == replica::time::F_CLOCK_WORLD)
            }),
            _ => false,
        });
        assert!(sets, "A1: the fields in the effect's part");
        written.extend(time);
    }
    let want = [first.unwrap(), second].map(TimeEffect::Mapping);
    println!("E7b A1: mappings written {written:?}");
    assert_eq!(written, want, "A1: one effect for each mapping applied");
    // A3: the log replayed onto the world as built gives the same root fields.
    let mut replayed = toggles::World::build(1, 4, 0).replica;
    for p in &parts {
        replayed.apply(p).unwrap();
    }
    let tree = replayed.tree();
    let root = tree.node(tree.root()).unwrap();
    assert_eq!(
        Mapping::from_fields(root.fields()),
        Some(second),
        "A3: the same on replay"
    );
}

/// #5619 A4: `walk.stopped-short`'s next reaches the Soul whole (an answer carries at most
/// [`replica::intents::DETAIL_MOST`] bytes of it), for a stop up to a kilometre short, and names a step that changes
/// something.
#[test]
fn a5619_a4_a_stopped_short_walks_next_is_whole_in_its_answer() {
    for by in [HeldOff::Wall, HeldOff::Ground] {
        let words = stopped_short_detail(999_999, by, None);
        let whole = replica::intents::answer_detail(&words);
        assert_eq!(whole.as_deref(), Some(words.as_str()), "not cut");
    }
    let words = stopped_short_detail(999_999, HeldOff::Ground, None);
    assert_eq!(
        replica::intents::answer_detail(&words).as_deref(),
        Some(words.as_str()),
        "not cut"
    );
    assert!(
        words.ends_with("next: walk to another point first, or choose another point"),
        "{words}"
    );
}

/// A disk whose every sync takes `delay` (slower than a tick, or shared with heavy writers), which a test can
/// also hold as [`Held`]'s.
#[derive(Clone)]
struct Slow {
    disk: Held,
    delay: Duration,
}

impl Storage for Slow {
    fn append(&mut self, bytes: &[u8]) -> R<()> {
        self.disk.append(bytes)
    }
    fn sync(&mut self) -> R<()> {
        thread::sleep(self.delay);
        self.disk.sync()
    }
    fn read(&mut self) -> R<Vec<u8>> {
        self.disk.read()
    }
    fn truncate(&mut self, len: u64) -> R<()> {
        self.disk.truncate(len)
    }
}

/// The log record each checkpoint on the disk in `dir` holds up to (its name, `ckpt-<record>`), in order.
fn checkpointed(dir: &std::path::Path) -> Vec<u64> {
    let mut records: Vec<u64> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            e.ok()?
                .file_name()
                .to_str()?
                .strip_prefix("ckpt-")?
                .parse()
                .ok()
        })
        .collect();
    records.sort_unstable();
    records
}

/// The checkpoints' writer of a world that takes them and is measured.
fn writer_of(w: &World) -> checkpoint::Progress {
    let m = w.measures.as_ref().expect("measured");
    m.checkpoints.get().expect("takes checkpoints").clone()
}

/// The parts a log holds: the ticks a world under load ran, as a tick with no change logs none, so this is at
/// most the ticks run.
fn logged_parts(bytes: &[u8]) -> u64 {
    let records = recover(bytes).unwrap().records;
    records.iter().filter(|r| !recorder::is_input(r)).count() as u64
}

/// #8770: a world that owes a checkpoint on every tick that logs anything, its start's written. `load` is given
/// the checkpoints' writer, the log's store and what sends the world one toggle and waits 5 ms. Returns the world,
/// the store and the checkpoints' folder.
#[cfg(debug_assertions)]
fn owing(
    tag: &str,
    load: impl FnOnce(&checkpoint::Progress, &Held, &mut dyn FnMut()),
) -> (World, Held, PathBuf) {
    let dir = std::env::temp_dir().join(format!("souls-8770-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Held::new(Vec::new());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.tick = Duration::from_millis(10);
    cfg.checkpoints = Some((dir.clone(), 1));
    cfg.measures = true;
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let world = start(w.replica, toggles::rules(), store.clone(), cfg).unwrap();
    let writer = writer_of(&world);
    writer.wait().expect("the start's checkpoint is written");
    let expiry = now() + 60_000_000;
    let (mut sent, mut answers) = (0, Vec::new());
    load(&writer, &store, &mut || {
        let (body, thing) = pairs[sent % pairs.len()];
        let sequence = (sent / pairs.len()) as u64 + 1;
        answers.push(send(&world, &toggle(body, thing, sequence, expiry)));
        sent += 1;
        thread::sleep(Duration::from_millis(5));
    });
    (world, store, dir)
}

/// #8770: a checkpoint's write that outlasts every interval of log leaves one checkpoint waiting, never a queue:
/// the writer held, the world goes on logging ticks and takes no second one; let go, the next one taken holds
/// every record logged by then (the interval is one byte). Handed over all the same, they queued without limit,
/// and the one on the disk fell further behind the world for as long as the load lasted.
#[test]
#[cfg(debug_assertions)]
fn w8770_a_world_whose_checkpoint_is_still_being_written_takes_no_second_one() {
    let mut logged = 0;
    let (world, store, dir) = owing("writer", |writer, store, toggle| {
        writer.hold_writer(true);
        let parts = logged_parts(&store.bytes());
        // By ticks logged, not by time: 100 of them, each owing a checkpoint.
        while logged_parts(&store.bytes()) < parts + 100 {
            toggle();
            let s = writer.stats();
            assert!(s.taken - s.written <= 1, "one waits: {s:?}");
        }
        let s = writer.stats();
        assert_eq!(s.taken - s.written, 1, "one is being written: {s:?}");
        assert!(s.held_busy > 0, "and the next waited for it: {s:?}");
        logged = recover(&store.bytes()).unwrap().records.len() as u64;
        writer.hold_writer(false);
        // The next one is owed already: the clock takes it once that write ends, with no more load.
        while writer.stats().taken == s.taken {
            thread::yield_now();
        }
        writer.wait().expect("written");
    });
    let newest = checkpointed(&dir).last().copied().unwrap_or(0);
    world.stop();
    let total = recover(&store.bytes()).unwrap().records.len();
    println!(
        "#8770: {logged} records logged at the release, checkpoint {newest} next, {total} in all"
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        newest >= logged,
        "the checkpoint on the disk, {newest}, is behind the {logged} records logged at the release"
    );
}

/// #8770: the floor of [`a5739_a_busy_world_on_a_slow_disk_takes_checkpoints`] is missed when the clock never
/// hands a checkpoint over: none is taken, and none waits for the writer either.
#[test]
#[cfg(debug_assertions)]
fn w8770_a_world_that_never_hands_a_checkpoint_over_misses_the_floor() {
    let (world, _, dir) = owing("hand", |writer, store, toggle| {
        writer.hold_hand(true);
        let (before, parts) = (writer.stats(), logged_parts(&store.bytes()));
        while logged_parts(&store.bytes()) < parts + 100 {
            toggle();
        }
        let (s, ticks) = (writer.stats(), logged_parts(&store.bytes()) - parts);
        let counted = s.taken - before.taken + s.held_busy - before.held_busy;
        println!("#8770: the hand held, {counted} counted in {ticks} ticks");
        assert!(counted < (ticks / 20).max(1), "{counted} in {ticks} ticks");
    });
    world.stop();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// #5739: under steady load on a disk whose sync is slower than a tick, the log is behind at the start of every
/// tick. A1: checkpoints are still taken, at least one per interval and one sync, or the last is still being written
/// (#8770: how long that takes is the speed of the machine's own disk). A2: none holds a change the log lacks:
/// with the sync held, every checkpoint on the disk is within the synced log. Prints the measure (A3): checkpoints
/// taken under the load, and how many records a restart then reads.
#[test]
fn a5739_a_busy_world_on_a_slow_disk_takes_checkpoints() {
    let store = Slow {
        disk: Held::new(Vec::new()),
        delay: Duration::from_millis(30),
    };
    let dir = std::env::temp_dir().join(format!("souls-5739-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let config = |dir: &PathBuf| {
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.tick = Duration::from_millis(10);
        cfg.checkpoints = Some((dir.clone(), 1));
        cfg.measures = true;
        cfg
    };
    let w = toggles::World::build(1, 4, 0);
    let pairs = w.pairs.clone();
    let world =
        start(w.replica, toggles::rules(), store.clone(), config(&dir)).expect("the world starts");
    let writer = writer_of(&world);
    // An open loop, as many agents are: a toggle every 5 ms, each body in turn, none waiting for its answer.
    let expiry = now() + 60_000_000;
    let mut sequence = 0;
    let mut answers = Vec::new();
    let mut load = |secs: f64| {
        let from = Instant::now();
        while from.elapsed() < Duration::from_secs_f64(secs) {
            sequence += 1;
            for &(body, thing) in &pairs {
                answers.push(send(&world, &toggle(body, thing, sequence, expiry)));
                thread::sleep(Duration::from_millis(5));
            }
        }
    };
    let before = writer.wait().expect("the start's checkpoint is written");
    let first = checkpointed(&dir).last().copied().unwrap_or(0);
    let parts_before = logged_parts(&store.disk.bytes());
    load(3.0);
    let ticks = logged_parts(&store.disk.bytes()) - parts_before;
    let after = writer.stats();
    let taken = after.taken - before.taken;
    let held_busy = after.held_busy - before.held_busy;

    // A2: the sync held under the same load, every checkpoint on the disk is within what the log has synced.
    store.disk.hold(true);
    load(0.5);
    let synced = {
        let d = store.disk.mem.0.lock().unwrap();
        recover(&d.bytes[..d.durable]).unwrap().records.len() as u64
    };
    let held = checkpointed(&dir);
    store.disk.hold(false);
    load(0.3);
    world.stop();
    let log = store.disk.bytes();
    let recovered = recover(&log).unwrap().records;
    let total = recovered.len() as u64;
    // The state hash the log's last part holds.
    let last = recovered
        .iter()
        .filter(|r| !recorder::is_input(r))
        .filter_map(|r| match Part::read(r).unwrap().rest.get(&STATE) {
            Some(Value::Bytes(b)) => Some(b.clone()),
            _ => None,
        })
        .next_back()
        .expect("a part with a state");
    // A restart from a checkpoint whose log place is before its own record (sealed while the log was behind):
    // in lockstep, so nothing ticks before its state is read.
    let w = toggles::World::build(1, 4, 0);
    let mut cfg = config(&dir);
    cfg.lockstep = true;
    let again =
        start(w.replica, toggles::rules(), Mem::with(log), cfg).expect("the world starts again");
    let (done, ran) = channel();
    again.events.send(Event::RunTo { tick: 0, done }).unwrap();
    let restarted = ran.recv().unwrap();
    let restart = again.restart.clone();
    println!(
        "#5739: {taken} checkpoints taken in 3 s of load, {held_busy} times one waited for the last to be written, \
         {ticks} ticks logged (a 30 ms sync, a 10 ms tick, one every byte); \
         {total} log records; restart {restart:?}; state hash restarted at tick {} matches the last logged: {}",
        restarted.tick,
        restarted.state.to_vec() == last
    );
    again.stop();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        held.iter().all(|&r| r <= synced),
        "a checkpoint past the synced log ({synced} records): {held:?}"
    );
    // A1's floor comes from the ticks the world ran, not the machine's speed (a fixed 40 failed on a slower CI
    // runner with 26). A 30 ms sync is 3 ticks of 10 ms; a checkpoint sealed at a tick's start waits at most two
    // syncs for the log to cover it and is handed at the next tick's start: about 7 ticks. One per 20 ticks
    // leaves room for a loaded machine's late syncs. A tick that found one due and the last still being written
    // counts too (#8770). Before #5739's fix: none.
    let floor = (ticks / 20).max(1);
    assert!(
        taken + held_busy >= floor,
        "{taken} checkpoints, {held_busy} waits for the writer, in {ticks} logged ticks of load (at least {floor})"
    );
    assert!(taken > 0, "a checkpoint is taken under the load");
    let from = restart
        .checkpoint
        .expect("the restart starts from a checkpoint");
    assert!(
        from > first,
        "the restart starts from a checkpoint taken under the load, not checkpoint {first}"
    );
    assert_eq!(
        restart.read,
        total - from,
        "only the records after the checkpoint's own are read"
    );
    assert_eq!(
        restarted.state.to_vec(),
        last,
        "the restarted state hash is the last logged state"
    );
}
