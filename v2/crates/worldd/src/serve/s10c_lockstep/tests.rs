mod paces_tests;

use super::*;
use replica::edit::wire::{VERB, parameters};
use replica::edit::{Op, Ref, Spot};
use replica::effects::{Actor, Body as EffectBody, Change, Part};
use replica::ids::Version;
use replica::intents::{Intent, Target};
use replica::pose::{Quat, Support};

/// The most world time a step waits for its answers, in ticks.
const MOST_TICKS: i64 = 2_000;

/// N2's test world with a rack bay at its build site (as `tests/edit_served.rs`'s yard world), the construction
/// entries and the body's, a beam taken in a hand by a form. The facts, the entries and the bay's slots by name.
fn yard() -> (String, Vec<(String, Json)>, BTreeMap<String, u64>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root.join("construction"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .collect();
    paths.sort();
    paths.push(root.join("body/humanoid.json"));
    let mut entries = Vec::new();
    let mut bay = None;
    for p in paths {
        let mut e = json::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
        if p.ends_with("rack_beam.json") {
            let form = json::parse(
                r#"{"take": {"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true}],
                        "steps": [{"step": "take"}],
                        "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]}}"#,
            )
            .unwrap();
            if let Json::Obj(o) = &mut e {
                o.push(("forms".into(), form));
            }
        }
        if p.ends_with("rack_bay.json") {
            bay = Some(e.to_json());
        }
        let kind = e.get("kind").and_then(Json::str).unwrap().to_owned();
        entries.push((kind, e));
    }
    let kind = replica::kinds::entry::entry_to_kind(&bay.unwrap()).unwrap();
    let mut kinds = replica::kinds::Kinds::default();
    kinds.load(&[("rack_bay", kind.as_str())]);
    let def = kinds
        .admits()
        .into_keys()
        .find_map(|k| {
            kinds
                .get(&k)
                .filter(|d| d.name.as_str().starts_with("mars:rack_bay@"))
        })
        .expect("the bay's kind");
    let slots: Vec<(u64, String, [i64; 3])> = def
        .slots
        .iter()
        .map(|(n, s)| {
            (
                *n,
                s.name.as_ref().unwrap().as_str().to_owned(),
                s.at_mm.unwrap_or([0, 0, 0]),
            )
        })
        .collect();
    let numbers = slots.iter().map(|s| (s.1.clone(), s.0)).collect();
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("facts")
    };
    let num = |v: i64| Json::Int(i128::from(v));
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(
                json::parse(&format!(
                    r#"{{"ref": "testworld-rack-bay@1", "hash": "{}", "name": "mars:rack_bay", "form": "point"}}"#,
                    to_hex(&sha256(b"souls/testworld/testworld-rack-bay@1"))
                ))
                .unwrap(),
            ),
            ("things", Json::Arr(a)) => {
                let slots = slots
                    .iter()
                    .map(|(n, id, at)| {
                        Json::Obj(vec![
                            ("n".into(), num(*n as i64)),
                            ("id".into(), Json::s(id)),
                            ("kind".into(), Json::s("bay")),
                            ("at".into(), Json::Arr(at.iter().map(|&v| num(v)).collect())),
                            ("yaw".into(), num(0)),
                            ("capacity".into(), num(1)),
                        ])
                    })
                    .collect();
                a.push(Json::Obj(vec![
                    ("id".into(), Json::s("site-bay")),
                    ("def".into(), Json::s("testworld-rack-bay@1")),
                    ("ref".into(), Json::s("testworld-rack-bay@1")),
                    ("parent".into(), Json::Null),
                    (
                        "pose".into(),
                        Json::Arr([65_000, 0, -24_000, 0].iter().map(|&v| num(v)).collect()),
                    ),
                    ("scale_ppm".into(), num(1_000_000)),
                    ("name".into(), Json::s("the site's rack bay")),
                    ("slots".into(), Json::Arr(slots)),
                ]));
            }
            _ => {}
        }
    }
    (f.to_json(), entries, numbers)
}

fn int(v: i64) -> Value {
    u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
}

/// An act's final answer: its kind (1 a receipt, 2 a refusal), its reason (read in a failure's message) and its
/// entries.
#[derive(Debug)]
#[allow(dead_code)]
struct Got {
    kind: u64,
    reason: String,
    entries: Vec<u64>,
}

fn read(frame: &[u8]) -> Got {
    let Value::Map(m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer: {m:?}")
    };
    Got {
        kind: match a.get(&3) {
            Some(Value::Uint(k)) => *k,
            _ => 0,
        },
        reason: match a.get(&4) {
            Some(Value::Text(t)) => t.as_str().to_owned(),
            _ => String::new(),
        },
        entries: match a.get(&5) {
            Some(Value::Array(e)) => e
                .iter()
                .filter_map(|v| match v {
                    Value::Uint(n) => Some(*n),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        },
    }
}

/// The yard world served in lockstep in this process, as `serve` builds it: the engine, a static creator's edits,
/// births by the entry, and the bodies on the served town and planner.
struct Lock {
    world: answers::World,
    store: sim::log::Mem,
    initial: Replica,
    built: Built,
    tick: i64,
    /// How many ticks after the last run an intent sent now is taken.
    ahead: i64,
    sequences: BTreeMap<Id, u64>,
}

impl Lock {
    fn start(facts: &str, entries: &[(String, Json)], creator: Id) -> Lock {
        Lock::start_with(facts, entries, creator, |_| {})
    }

    /// [`Lock::start`] with its config as `more` leaves it.
    fn start_with(
        facts: &str,
        entries: &[(String, Json)],
        creator: Id,
        more: impl FnOnce(&mut Config),
    ) -> Lock {
        let mut kinds = entries.to_vec();
        let built = build(facts, &kinds).unwrap();
        replica::kinds::entry::family_forms(&mut kinds, plain(&built.body_kind));
        let initial = Replica::start(built.header.stored()).unwrap();
        let (mut log, _) = Log::open(sim::log::Mem::with(Vec::new()), EPOCH).unwrap();
        let n = log.append(built.part.clone()).unwrap();
        log.wait_durable(n + 1).unwrap();
        let store = log.close();
        let (mut town, planner) = recovered_towns(
            &built,
            &initial,
            std::slice::from_ref(&built.part),
            &[],
            &kinds,
        )
        .unwrap();
        let (places, ..) = worldd::places::register(&mut town, &kinds);
        let runs = worldd::places::runs(&town, &kinds, &places);
        let rules = Rules {
            kinds: Arc::new(Json::Obj(kinds)),
            moves: Json::Obj(Vec::new()),
        };
        let mut cfg = Config::new(built.header.lineage, EPOCH);
        cfg.lockstep = true;
        cfg.measures = false;
        cfg.engine = Some((built.rules.clone(), built.activities.clone()));
        cfg.edits = Some(Editing {
            creator,
            kinds: built.rules.kinds.clone(),
        });
        let ground = built.ground;
        let entry = Vec3::new(36_000_000, 0, -20_000_000);
        cfg.join = Some(Join {
            entry: (ground, entry),
            family: humanoid().unwrap(),
            kind: Name::new(&built.body_kind).unwrap(),
            per_tick: 8,
        });
        cfg.built_bodies = Some(Box::new(move |placed: &Placed, builds| {
            bodies(town, planner, ground, entry, placed, places, runs, builds)
        }));
        more(&mut cfg);
        let world = answers::start(initial.frozen(), rules, store.clone(), cfg).unwrap();
        Lock {
            world,
            store,
            initial,
            built,
            tick: 0,
            ahead: 1,
            sequences: BTreeMap::new(),
        }
    }

    fn records(&self) -> Vec<Vec<u8>> {
        let log = self.store.0.lock().unwrap().bytes.clone();
        sim::log::recover(&log).unwrap().records
    }

    /// The world as its log has it now.
    fn replay(&self) -> Replica {
        let mut r = self.initial.frozen();
        for rec in self.records() {
            if !recorder::is_input(&rec) {
                let p = Part::read(&rec).unwrap();
                if !p.effects.is_empty() {
                    r.apply(&p).unwrap();
                }
            }
        }
        r
    }

    /// `actor`'s intent (its id `who`), taken at the next tick; its answers on the receiver.
    fn send(
        &mut self,
        (actor, who): (Actor, Id),
        verb: &str,
        target: Option<Id>,
        parameters: BTreeMap<u64, Value>,
        planned: u64,
    ) -> Receiver<Vec<u8>> {
        let sequence = self.sequences.entry(who).or_insert(0);
        *sequence += 1;
        let lineage = self.built.header.lineage;
        let i = Intent {
            actor,
            verb: Name::new(verb).unwrap(),
            target: target.map(Target::Node),
            parameters,
            sequence: *sequence,
            basis: Version {
                lineage,
                zone: Id::new(lineage, 0).unwrap(),
                epoch: EPOCH,
                sequence: planned,
            }
            .to_value(),
            // Lockstep world time starts at 0: an expiry far ahead, the same in every run. A standing order has to
            // end within the hour: ten minutes from now.
            expiry: if replica::intents::ORDERS.contains(&verb) {
                (self.tick + self.ahead) * 50_000 + 600_000_000
            } else {
                i64::MAX
            },
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let (reply, rx) = channel();
        self.world
            .events
            .send(answers::Event::ArrivalAt {
                tick: self.tick + self.ahead,
                bytes: encode(&i.to_value()).unwrap(),
                reply,
            })
            .unwrap();
        rx
    }

    fn soul(
        &mut self,
        soul: Id,
        verb: &str,
        target: Option<Id>,
        p: BTreeMap<u64, Value>,
    ) -> Receiver<Vec<u8>> {
        self.send((Actor::Soul(soul), soul), verb, target, p, 0)
    }

    fn walk(&mut self, soul: Id, at: Vec3) -> Receiver<Vec<u8>> {
        let g = self.built.ground;
        self.soul(
            soul,
            "eden:walk",
            Some(g),
            BTreeMap::from([(1, Value::Array(vec![int(at.x), int(0), int(at.z)]))]),
        )
    }

    /// A loaded carrier's walk (#5373): it names its crew ([`worldd::engine::CREW_WALK`]) and leads the whole
    /// crew, the world keeping each other carrier in its place.
    fn crew_walk(&mut self, soul: Id, at: Vec3, crew: Id) -> Receiver<Vec<u8>> {
        let g = self.built.ground;
        self.soul(
            soul,
            "eden:walk",
            Some(g),
            BTreeMap::from([
                (1, Value::Array(vec![int(at.x), int(0), int(at.z)])),
                (worldd::engine::CREW_WALK, crew.to_value()),
            ]),
        )
    }

    /// Runs ticks until each of `rxs` has its final answer, in order.
    fn answers(&mut self, rxs: Vec<Receiver<Vec<u8>>>) -> Vec<Got> {
        let mut got: Vec<Option<Got>> = rxs.iter().map(|_| None).collect();
        let mut ran = 0;
        while got.iter().any(Option::is_none) {
            assert!(ran < MOST_TICKS, "no answer in {ran} ticks: {got:?}");
            self.tick += 10;
            ran += 10;
            let (done, rx) = channel();
            self.world
                .events
                .send(answers::Event::RunTo {
                    tick: self.tick,
                    done,
                })
                .unwrap();
            rx.recv().unwrap();
            for (rx, g) in rxs.iter().zip(got.iter_mut()) {
                for frame in rx.try_iter() {
                    if answers::progress_of(&frame).is_none() {
                        *g = Some(read(&frame));
                    }
                }
            }
        }
        got.into_iter().map(Option::unwrap).collect()
    }

    fn one(&mut self, rx: Receiver<Vec<u8>>) -> Got {
        self.answers(vec![rx]).pop().unwrap()
    }

    fn body_of(&self, soul: Id) -> Id {
        let r = self.replay();
        let t = r.tree();
        t.links_at(soul)
            .iter()
            .filter(|e| t.ty(e).as_str() == "souls:body-of")
            .find_map(|e| Some(t.link(e.link)?.1[0]))
            .expect("a body")
    }

    /// Where `id` is in the open ground's frame.
    fn at(&self, id: Id) -> Vec3 {
        let r = self.replay();
        let t = r.tree();
        sim::ground::scene::xform_to(
            t,
            t.handle(id).unwrap(),
            t.handle(self.built.ground).unwrap(),
        )
        .unwrap()
        .pos
    }

    /// The node of a kind starting `prefix` the entries numbered `entries` created.
    fn created(&self, entries: &[u64], prefix: &str) -> Id {
        for rec in self.records() {
            if recorder::is_input(&rec) {
                continue;
            }
            for e in Part::read(&rec).unwrap().effects {
                if !entries.contains(&e.envelope.sequence) {
                    continue;
                }
                if let EffectBody::Changes(cs) = e.body {
                    for c in cs {
                        if let Change::Create { node, kind, .. } = c.change
                            && kind.as_str().starts_with(prefix)
                        {
                            return node;
                        }
                    }
                }
            }
        }
        panic!("no {prefix} created by {entries:?}")
    }

    fn bytes(self) -> Vec<u8> {
        let b = self.store.0.lock().unwrap().bytes.clone();
        self.world.stop();
        b
    }
}

/// The activity kind named `plain_name` as the world pins it, as an intent names it.
fn built_activity(built: &Built, plain_name: &str) -> Value {
    let a = built
        .activities
        .iter()
        .find(|a| plain(a.name.as_str()) == plain_name)
        .unwrap_or_else(|| panic!("the world pins {plain_name}"));
    let hex = a.name.as_str().split_once('@').unwrap().1;
    Value::Array(vec![
        Value::Text(Name::new(plain_name).unwrap()),
        Value::Bytes(from_hex(hex).unwrap()),
    ])
}

/// One run: three Souls join; two take frame A off the yard's stand as a crew, carry it to the bay and seat it in
/// `upright_a` (a crew's seating, checked with the bodies); the third takes a beam in its hand and sets it down (a
/// set-down); the world's creator places an upright on the open ground (an edit). The log's bytes.
fn run(facts: &str, entries: &[(String, Json)], slots: &BTreeMap<String, u64>) -> Vec<u8> {
    let creator = Id::new(Scope([0x5c; 16]), 1).unwrap();
    let mut w = Lock::start(facts, entries, creator);
    let im = import_eden::load(facts).unwrap();
    let (bay, fa, b3) = (
        im.nodes["site-bay"],
        im.nodes["yard-frame-1"],
        im.nodes["yard-beam-3"],
    );
    let g = w.built.ground;
    let souls: Vec<Id> = (1..=3)
        .map(|k| Id::new(Scope([0x5d; 16]), k).unwrap())
        .collect();
    let joins = souls
        .iter()
        .map(|s| w.soul(*s, answers::JOIN, None, BTreeMap::new()))
        .collect();
    for got in w.answers(joins) {
        assert_eq!(got.kind, 1, "joined: {got:?}");
    }
    let v3 = |x, z| Vec3::new(x, 0, z);
    // A standing frame's carriers stand beside its edges, 0.98 m either side of its middle along x, each within
    // reach of its hold (#5067; `frame_ends` in tests/edit_served.rs).
    let ends = |at: Vec3| (v3(at.x + 980_000, at.z), v3(at.x - 980_000, at.z));
    // The crew to frame A's ends, the third Soul beside beam 3.
    let at_a = w.at(fa);
    let (p, q) = ends(at_a);
    let beam = w.at(b3);
    let walks = vec![
        w.walk(souls[0], p),
        w.walk(souls[1], q),
        w.walk(souls[2], v3(beam.x + 700_000, beam.z)),
    ];
    for got in w.answers(walks) {
        assert_eq!(got.kind, 1, "walked: {got:?}");
    }
    let carry = built_activity(&w.built, "mars:carry_activity");
    let second = w.body_of(souls[1]);
    let rx = w.soul(
        souls[0],
        "activity:offer",
        Some(g),
        BTreeMap::from([
            (1, carry),
            (2, Value::Text(Name::new("mars:front").unwrap())),
            (3, Value::Array(vec![second.to_value()])),
        ]),
    );
    let got = w.one(rx);
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let crew = w.created(&got.entries, "mars:carry_activity@");
    let rx = w.soul(souls[1], "activity:accept", Some(crew), BTreeMap::new());
    let got = w.one(rx);
    assert_eq!(got.kind, 1, "accepted: {got:?}");
    let take = w.soul(
        souls[0],
        "part:take",
        Some(crew),
        BTreeMap::from([(1, fa.to_value())]),
    );
    let hand = w.soul(souls[2], "mars:take", Some(b3), BTreeMap::new());
    for got in w.answers(vec![take, hand]) {
        assert_eq!(got.kind, 1, "taken: {got:?}");
    }
    // The crew carries frame A 2 m south first, clear of the stand and of beam 3 (#5067: they stand beside its
    // edges, in file along x, so straight east from the stand the load meets it). Its front leads it (#5373: a
    // loaded carrier's walk names its crew, and the world keeps the back in its place).
    let (p, _) = ends(v3(at_a.x, at_a.z - 2_000_000));
    let walks = vec![w.crew_walk(souls[0], p, crew)];
    for got in w.answers(walks) {
        assert_eq!(got.kind, 1, "carried clear: {got:?}");
    }
    // The crew to the slot; the beam set down; the creator's upright on the open ground.
    let ua = {
        let r = w.replay();
        let t = r.tree();
        sim::ground::scene::slot_points(t, t.handle(bay).unwrap(), t.handle(g).unwrap())
            .unwrap()
            .into_iter()
            .find(|(n, _)| *n == slots["upright_a"])
            .unwrap()
            .1
    };
    let (p, _) = ends(ua);
    let upright = w
        .built
        .rules
        .kinds
        .keys()
        .find(|k| k.starts_with("mars:rack_upright@"))
        .unwrap()
        .clone();
    let place = |x: i64| Op::Place {
        name: 1,
        kind: Name::new(&upright).unwrap(),
        parent: Ref::Node(g),
        at: Spot {
            slot: None,
            position: v3(x, -30_000_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: g,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let planned = w.replay().version();
    // Body-reading jobs in consecutive ticks (the set-down, then two edits): each reads its own tick's bodies.
    let mut rxs = vec![
        w.crew_walk(souls[0], p, crew),
        w.soul(
            souls[2],
            "hands:set-down",
            Some(b3),
            BTreeMap::from([(1, Value::Text(Name::new("place:here").unwrap()))]),
        ),
    ];
    for (k, x) in [50_000_000, 54_000_000].into_iter().enumerate() {
        w.ahead = 2 + k as i64;
        rxs.push(w.send(
            (Actor::Creator(creator), creator),
            VERB,
            None,
            parameters(&[place(x)]),
            planned,
        ));
    }
    w.ahead = 1;
    let got = w.answers(rxs);
    println!("S10c: walks, set-down, edits: {got:?}");
    for g in &got {
        assert_eq!(g.kind, 1, "done: {g:?}");
    }
    let rx = w.soul(
        souls[0],
        "part:put",
        Some(crew),
        BTreeMap::from([(1, bay.to_value()), (2, Value::Uint(slots["upright_a"]))]),
    );
    let got = w.one(rx);
    println!("S10c: seated: {got:?}");
    assert_eq!(got.kind, 1, "seated: {got:?}");
    w.bytes()
}

#[test]
fn s10c_a_lockstep_edit_set_down_and_seating_with_bodies_log_the_same_bytes_twice() {
    let (facts, entries, slots) = yard();
    let a = run(&facts, &entries, &slots);
    let b = run(&facts, &entries, &slots);
    println!("S10c: logs of {} and {} bytes", a.len(), b.len());
    assert_eq!(sha256(&a), sha256(&b), "the same inputs write the same log");
}

/// The place classes file of one of #8788's worlds, by its creator.
#[cfg(debug_assertions)]
fn judged_file(creator: Id) -> std::path::PathBuf {
    let (pid, n) = (std::process::id(), creator.counter());
    std::env::temp_dir().join(format!("i8788-{pid}-{n}.json"))
}

/// #8788's world: the lockstep yard with the place classes served (a fact that judges no class: what is tested is
/// when it is answered), `judged` called on the edit checker's thread before each answer.
#[cfg(debug_assertions)]
fn judging(creator: Id, judged: impl Fn() + Send + 'static) -> Lock {
    let (facts, entries, _) = yard();
    Lock::start_with(&facts, &entries, creator, |cfg| {
        cfg.place_classes = Some(worldd::place_classes::Served {
            fact: worldd::place_classes::PlaceClasses::default(),
            path: judged_file(creator),
            kinds: Vec::new(),
            dirty: false,
        });
        cfg.test_places_judged(judged);
    })
}

/// The creator's place of an upright on the yard's open ground, `x` µm along it.
#[cfg(debug_assertions)]
fn place_upright(w: &mut Lock, creator: Id, x: i64) -> Receiver<Vec<u8>> {
    let (g, planned) = (w.built.ground, w.replay().version());
    let kinds = &w.built.rules.kinds;
    let upright = kinds.keys().find(|k| k.starts_with("mars:rack_upright@"));
    let op = Op::Place {
        name: 1,
        kind: Name::new(upright.unwrap()).unwrap(),
        parent: Ref::Node(g),
        at: Spot {
            slot: None,
            position: Vec3::new(x, 0, -30_000_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: g,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let who = (Actor::Creator(creator), creator);
    w.send(who, VERB, None, parameters(&[op]), planned)
}

/// #8788: a lockstep clock waits for the place classes judged again after an edit, as for every job off it. The
/// checker is held between judging and answering: the clock does not report its ticks run until it is let go.
/// Before, the job was not counted: the ticks ran with the answer out, which was then taken at whatever tick the
/// threads' speed gave, a different one in each run.
#[test]
#[cfg(debug_assertions)]
fn i8788_a_lockstep_tick_waits_for_the_place_classes_judged_again() {
    let long = std::time::Duration::from_secs(120);
    let creator = Id::new(Scope([0x5c; 16]), 8788).unwrap();
    let (held, judged) = channel();
    let (go, release) = channel::<()>();
    let mut w = judging(creator, move || {
        let _ = held.send(());
        let _ = release.recv();
    });
    let edit = place_upright(&mut w, creator, 50_000_000);
    let (done, ran) = channel();
    w.tick += 20;
    let run = answers::Event::RunTo { tick: w.tick, done };
    w.world.events.send(run).unwrap();
    judged.recv_timeout(long).expect("the edit's places judged");
    let early = ran.recv_timeout(std::time::Duration::from_secs(1)).is_ok();
    // Let go, now and for good.
    drop(go);
    assert!(!early, "the ticks ran with the judging still out");
    ran.recv_timeout(long)
        .expect("the ticks run once it is back");
    assert_eq!(read(&edit.recv_timeout(long).unwrap()).kind, 1);
    w.bytes();
    let _ = std::fs::remove_file(judged_file(creator));
}

/// #8788: a checker's thread that panics with a job counted does not hold a lockstep clock for ever: what it had
/// is written off, the ticks run, and the next edit is refused by name.
#[test]
#[cfg(debug_assertions)]
fn i8788_a_checker_that_ends_with_a_job_holds_no_lockstep_tick() {
    let long = std::time::Duration::from_secs(120);
    let creator = Id::new(Scope([0x5c; 16]), 8789).unwrap();
    let mut w = judging(creator, || panic!("a test's panic in the edit checker"));
    let first = place_upright(&mut w, creator, 50_000_000);
    let run = |w: &mut Lock| {
        let (done, ran) = channel();
        w.tick += 20;
        let run = answers::Event::RunTo { tick: w.tick, done };
        w.world.events.send(run).unwrap();
        ran.recv_timeout(long).expect("the ticks run");
    };
    run(&mut w);
    assert_eq!(read(&first.recv_timeout(long).unwrap()).kind, 1);
    let next = place_upright(&mut w, creator, 54_000_000);
    run(&mut w);
    let got = read(&next.recv_timeout(long).unwrap());
    assert_eq!((got.kind, got.reason.as_str()), (2, "edit.no-checker"));
    w.bytes();
    let _ = std::fs::remove_file(judged_file(creator));
}

/// N2's test world built as `serve` builds it, with its building's floor and that floor's door end: the shape of
/// the hello-hamlet world whose saved state bricked on restart (a body logged on the cottage's floor 0.77 m past
/// the floor's door end, mid-crossing, so every restart refused every move).
fn door_world() -> (Town, Town, Id, Vec<PlaceAt>, Id, Vec3, Id) {
    let facts = testworld::generate(1, 0).unwrap();
    let imported = import_eden::load(&facts.text).unwrap();
    let floor = imported.nodes["building/floor-1"];
    let built = build(&facts.text, &[]).unwrap();
    let initial = Replica::start(built.header.stored()).unwrap();
    let (mut town, planner) = recovered_towns(
        &built,
        &initial,
        std::slice::from_ref(&built.part),
        &[],
        &[],
    )
    .unwrap();
    let (places, ..) = worldd::places::register(&mut town, &[]);
    let (link, door) = town
        .buildings
        .iter()
        .flat_map(|b| b.links.iter())
        .find_map(|l| {
            let e = l.ends.iter().flatten().find(|e| e.floor == floor)?;
            Some((l.id, e.middle()))
        })
        .expect("the building's floor has a door");
    let ground = built.ground;
    (town, planner, floor, places, link, door, ground)
}

/// A point 765 mm past the floor's door end (the saved row's offset), straight out of the floor: of the four ways
/// along the axes, the one farthest from any point the floor holds.
fn past_door(town: &Town, floor: Id, door: Vec3) -> Vec3 {
    let surface = &town
        .surfaces_for(replica::kinds::sizes::Size::Standard)
        .unwrap()[&floor];
    let off = |p: &Vec3| {
        let (_, n) = sim::ground::exits::nearest(surface.pieces(), *p).unwrap();
        (i128::from(n.x - p.x)).pow(2) + (i128::from(n.z - p.z)).pow(2)
    };
    let p = [(765_000, 0), (-765_000, 0), (0, 765_000), (0, -765_000)]
        .into_iter()
        .map(|(dx, dz)| Vec3::new(door.x + dx, door.y, door.z + dz))
        .max_by_key(off)
        .unwrap();
    let here = Frame {
        node: floor,
        slot: None,
    };
    let probe = Id::new(Scope([7; 16]), 99).unwrap();
    assert!(
        surface
            .place(probe, here, p, replica::pose::Quat::IDENTITY)
            .is_err_and(|r| r.name == "off-surface"),
        "a point past the door end, off the floor"
    );
    p
}

fn standing(node: Id, at: Vec3) -> replica::pose::Pose {
    replica::pose::Pose {
        frame: Frame { node, slot: None },
        position: at,
        orientation: replica::pose::Quat::IDENTITY,
        support: replica::pose::Support::Surface {
            surface: node,
            height: 0,
        },
    }
}

/// The minimised fixture of the bricked world's saved state: two bodies logged standing, one on the floor past its
/// door end (off its surface), one on the open ground, and a third with no recorded build. The restart starts the
/// first two (the first resumed by E11d's rule, the second where it stood) and leaves the third out by name: one
/// bad row never stops the others.
#[test]
fn a_body_logged_off_its_ground_is_restored_and_never_stops_the_others() {
    use replica::kinds::sizes::Build;
    let (town, planner, floor, places, _, door, ground) = door_world();
    let past = past_door(&town, floor, door);
    let off = Id::new(Scope([7; 16]), 1).unwrap();
    let fine = Id::new(Scope([7; 16]), 2).unwrap();
    let unknown = Id::new(Scope([7; 16]), 3).unwrap();
    let gone = Id::new(Scope([7; 16]), 4).unwrap();
    let on_ground = Vec3::new(-40_000_000, 0, 30_000_000);
    let no_floor = Id::new(Scope([7; 16]), 77).unwrap();
    let placed: Placed = BTreeMap::from([
        (off, (standing(floor, past), None)),
        (fine, (standing(ground, on_ground), None)),
        (unknown, (standing(ground, on_ground), None)),
        (gone, (standing(no_floor, past), None)),
    ]);
    let builds = BTreeMap::from([
        (off, Build::STANDARD),
        (fine, Build::STANDARD),
        (gone, Build::STANDARD),
    ]);
    let entry = Vec3::new(-38_000_000, 0, 30_000_000);
    let mut b = bodies(
        town,
        planner,
        ground,
        entry,
        &placed,
        places,
        Vec::new(),
        &builds,
    )
    .expect("the bodies start");
    // A body whose floor is gone stands at the world's entry, named, and an entry on it says so.
    let (enode, eat) = b.pose(gone).expect("a body whose floor is gone stands");
    assert_eq!(enode, ground, "on the ground");
    let ground_surface = &b
        .town
        .surfaces_for(replica::kinds::sizes::Size::Standard)
        .unwrap()[&ground];
    let probe = Id::new(Scope([7; 16]), 98).unwrap();
    assert!(
        ground_surface
            .place(
                probe,
                Frame {
                    node: ground,
                    slot: None
                },
                eat,
                replica::pose::Quat::IDENTITY
            )
            .is_ok(),
        "at a point it may stand on: {eat:?}"
    );
    assert!(
        b.resumed.contains(&(gone, "resume-entry")),
        "{:?}",
        b.resumed
    );
    b.begin(0);
    b.step(50_000);
    let said: Vec<_> = b
        .wind_log
        .iter()
        .filter(|e| e.envelope.node == gone)
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == worldd::unstick::RESTARTED)
        .collect();
    assert_eq!(said.len(), 1, "one entry on the body: {said:?}");
    let (node, _) = b.pose(off).expect("the body logged off its floor started");
    assert_eq!(node, floor, "on its own floor's frame");
    // E11d's resume: carried on to the floor's nearest legal point (a way out through the door), never refused.
    assert!(
        b.runner.controller.carried(off) || b.resumed.iter().any(|(i, _)| *i == off),
        "resumed by rule: {:?}",
        b.resumed
    );
    let (gnode, gat) = b.pose(fine).expect("the other body started");
    assert_eq!((gnode, gat.x, gat.z), (ground, on_ground.x, on_ground.z));
    assert!(
        b.pose(unknown).is_none(),
        "a body that cannot be placed is left out"
    );
}

/// The write path: a body carried across a link is written while it is carried with the link and how far along it
/// (FOR-FABLE 8), but its checkpoint keeps where it last stood (its pose then follows the line past its floor's
/// edge), so a kill mid-crossing restarts it there.
#[test]
fn a_body_crossing_a_link_is_logged_where_it_last_stood() {
    use replica::kinds::sizes::Build;
    let (town, planner, floor, places, link, door, ground) = door_world();
    let surface = &town
        .surfaces_for(replica::kinds::sizes::Size::Standard)
        .unwrap()[&floor];
    let body = Id::new(Scope([7; 16]), 1).unwrap();
    let (_, inside) = sim::ground::exits::nearest(surface.pieces(), door).unwrap();
    let recorded = surface
        .place_built(
            body,
            Frame {
                node: floor,
                slot: None,
            },
            inside,
            replica::pose::Quat::IDENTITY,
            Build::STANDARD,
        )
        .unwrap()
        .pose;
    let placed: Placed = BTreeMap::from([(body, (recorded, None))]);
    let builds = BTreeMap::from([(body, Build::STANDARD)]);
    let mut b = bodies(
        town,
        planner,
        ground,
        Vec3::ZERO,
        &placed,
        places,
        Vec::new(),
        &builds,
    )
    .unwrap();
    assert!(b.moved().is_empty());
    // Out through the door and on past its end, at 1 m/s: half a second in, it is still crossing.
    let past = past_door(&b.town, floor, door);
    let far = Vec3::new(past.x * 2 - door.x, past.y, past.z * 2 - door.z);
    b.runner
        .controller
        .carry(
            body,
            sim::controller::Track {
                link: Some(link),
                line: vec![door, past, far],
                speed: 1_000_000,
                to: ground,
                arrive: None,
                hold: false,
            },
        )
        .unwrap();
    b.begin(0);
    for n in 1..=10 {
        b.step(n * 50_000);
    }
    let now = b.runner.controller.body(body).unwrap().pose;
    assert_ne!(
        now.position, recorded.position,
        "the body moved along the carry"
    );
    assert!(b.runner.controller.carried(body), "still crossing");
    // FOR-FABLE 8: its row mid-crossing is its place on the link, naming the link and how far along it.
    let rows = b.moved();
    assert_eq!(rows.len(), 1, "one row mid-crossing: {rows:?}");
    assert_eq!(
        (rows[0].0, rows[0].1),
        (body, now),
        "where it is on the link"
    );
    let (on, along) = rows[0].3.expect("the link it is on");
    assert_eq!(on, link, "the link it crosses");
    assert!(along > 0 && along < 1_000_000, "part way along: {along}");
    let written = worldd::bodies::row_on(body, &now, (on, along));
    assert_eq!(
        worldd::bodies::read_link(&written),
        Some((on, along)),
        "read back"
    );
    assert_eq!(
        b.placed()[&body].0,
        recorded,
        "the checkpoint keeps where it last stood"
    );
}
