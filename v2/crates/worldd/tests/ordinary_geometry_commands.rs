//! #5521: legacy tilt-changing loads through the real command and recovery boundaries.
//! Each lifecycle trace is pinned whole, entry hash first. Take/Put separately pins the approved projection-derived
//! advice. An ordinary lift and landing are written through `Engine::assembled`, as an assembly's commits are (#7128).
//! No geometry projections are included: all effects and the final stored state are retained unchanged.
//! Lifecycle carriers are stationary; Take/Put steps carriers on the fixture surface.
//! Controller trajectories and daemon/client behavior are not traced.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use replica::activity::ActivityKind;
use replica::bodies::{Class, Family, Resource};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Rest, schema_hash,
};
use replica::encode::{Name, Value, encode, to_hex};
use replica::ids::{Hash, Id, Purpose, Scope, Version, sha256};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::tree::{Rules, Tree};
use replica::world_model::{Audience, Kind};
use sim::activity::carry::Load;
use sim::checkpoint::{Blobs, Checkpoints, replay, restore};
use sim::controller::Controller;
use sim::slots::Slots;
use sim::walk::town::Town;
use worldd::answers::LiftHistory;
use worldd::engine::{Act, Engine, Verb};

const ENTRY: &str = include_str!("../../../../content/kinds/construction/rack_upright.json");
const BEAM: &str = include_str!("../../../../content/kinds/construction/rack_beam.json");
const RAIL: &str = include_str!("../../../../content/kinds/carpentry/timber_rail.json");
// #9006 added each a `crew` section, beside the meaning (in no pin); #9070 moved the frame's `hold_mm` into its plane.
const BEAM_SHA: &str = "6ad4bca38a90bd8aac3801280d165656513f467e0785094bd316810efe9ef5c2";
const ENTRY_SHA: &str = "6ded9673efef6d151356c39d622386f8d7cebc0740e3d2170b619db3054c83f0";
// Pinned on main with the entries as they are (#7126). Main 30a18b27 recorded these traces with the 29 Nov entries
// (rack_upright and rack_upright_12ft at b0e51597, timber_bent at 0bf31d8f): today's code, given those entries, still
// writes them byte for byte (e0eb061b, 73c8a3b7, 61da40e4, 8de68166). With today's entries only the entry hash at the
// trace's head differs (31 or 32 bytes from byte 4). This pins emitted command/recovery output, not ground
// projections or served-client behavior.
// #7128 moves every trace: a lift is prepared for the tick after its act and written then, with the walkers' maps, and
// a landing is written as its own part; times move by that tick and entries' sequences change. The physical checks
// above (tracks, release, final state) are unchanged and pass. Before it: 912de397 (rack_upright), 9d0addec (12ft),
// 61da40e4 (6m), c6825535 (timber_bent).
// #7755 moves the uprights' traces: their grips name both hands' offsets (`hand_offsets_mm`), so the entry hash and
// the hands each carrier is said to hold change. #7792 adds the load's origin to a lift or take from rest, and keeps
// to the take/put trace's assembly facts. The combined pins retain every physical/contact assertion. Without those
// origin/keeps writes, the traces match main's pins: 1f33da75 (rack_upright), 4e8244b4 (12ft), a603cccc (6m),
// 960a2957 (timber_bent), dabe0885 (take/put).
// #5583 adds the web to each recorded pair of posts and changes the two entry digests.
// The two lift traces grow by 96 bytes each, the take/put by 24. All other bytes match.
// #9006: only the upright's entry hash at the trace's head moves (its 32 bytes from byte 4; main's bc9c7ea8).
// #9070: the same 32 bytes only, for the upright and the 12 ft upright: today's code with their #9006 entries still
// writes 4bf16b0a and 6d96a63d.
// #9354: only the interrupted leave changes. One carry-grips effect before activity-left removes body 5.
// The following effects and final sequence advance by one. The released event, its field and the stored
// crew each keep only the remaining hands. Undoing those changes restores all four previous traces byte
// for byte. The other three cases and Take/Put stay identical.
// Before #9354: d18d2bd0700814b9ecffcdf5e329208fbb0f25d932ea2dc25362fa7ee281b54c
// #9359 changes only the two restart cases. A lift interrupted during the turn
// returns along that turn to the pickup pose. The log and checkpoint runs now
// record cancellation and the shorter reverse leg. The normal set-down, leave
// and take/put cases are byte-identical to the previous build (fc012c23,
// 4bccdab7, 6c603f82 and e6cde01e for the four combined lift traces).
const MAIN_TRACE_SHA: &str = "8be686c3acf03f3301ab54db794eddca35e93736b2b1ef8c83161a8d6ec454bf";

struct Entry {
    label: &'static str,
    bytes: &'static str,
    sha: &'static str,
    expected_trace_sha: &'static str,
}
const UPRIGHT: Entry = Entry {
    label: "rack_upright",
    bytes: ENTRY,
    sha: ENTRY_SHA,
    expected_trace_sha: MAIN_TRACE_SHA,
};
// The 29 Nov main hashes remain below as provenance; no physical expectation changed.
const REMAINING: [Entry; 3] = [
    Entry {
        label: "rack_upright_12ft",
        bytes: include_str!("../../../../content/kinds/construction/rack_upright_12ft.json"),
        sha: "1ca0b8db1470c4b475b192ff935f6ad1029bd773dfa61d57771475cc60b07db7",
        // Main trace with the 29 Nov entry: 73c8a3b764576afbacc6ccc294b1d0cb0fed1d461eab3be079b856a3b5e8a249
        // #7765 adds member_stand_mm. Only the entry digest changed (was 4141ae8c, trace 74221b4a).
        // #8141 adds member_raise_foot_mm (was 586208b1, trace 5bf3de84).
        // #6496 changes hold_crew and the card. Only the 32-byte entry digest differs from trace 6d488374.
        // #9070 retires member_stand_mm for its `crew` section, its places on its own y (entry was d27e85c2).
        // #5563 adds the thin bars and `holds_mm`. Only the 32-byte entry digest differs (entry was 6abf0341, trace
        // 45f6d21d).
        // Before #9354: c2007f7152fc62d37bb8a16f5aa2359029c3090631970e967ca30f8295368305
        expected_trace_sha: "761537a68fc7310145fbe486cf01525bdd788f6069c6db2b1826a33ece40c234",
    },
    Entry {
        label: "rack_upright_6m",
        bytes: include_str!("../../../../content/kinds/construction/rack_upright_6m.json"),
        sha: "a220769fd6c90c9ffe162262f8636021f25778b8932dfd20508e4e97f42890b7",
        // Main trace with the 29 Nov entry: 61da40e475f9dfad67878ac572013a6f88a429a961c258c2c04c12812f983642.
        // #9133 adds its foot and raise_crew. Only the 32-byte entry digest differs (entry was 4a6812ff, trace
        // 8601895f).
        // #9142 adds the tall frame's beam seats, ladders and drawn rungs (entry ef743bb3, trace 7079b414 before).
        // Eight post-and-web solids replace bounding boxes. The declared holds change only the entry digest
        // from the first two-storey trace (9e894960).
        // #9142 makes it the same after half a turn, ladders with it (entry ff71fad2, trace 1a735de4 before).
        // Before #9354: ae65bd791d4e2af56051eca42bc9cc747a32fc03092ae9be38710029263f240a
        expected_trace_sha: "c0b32fe01ccd0773f82a153fcf123a852faf27758c72f5e954152a08c094070a",
    },
    Entry {
        label: "timber_bent",
        bytes: include_str!("../../../../content/kinds/carpentry/timber_bent.json"),
        sha: "fa03782760b4f84880228f3b42af30d873b8539a3fd03bcac1df5f0c06c9ba2c",
        // Main trace with the 29 Nov entry: 8de681667d1796c5865465a5b6379d19d723b487de2af3eb907e15e8d66eece4
        // Before #9354: 30f3df5169c76199a795c64121604893b44299f1e0e5d0bbe9ccb1d7a24e3801
        expected_trace_sha: "fb31069fefb18fe6440fa86d1d43d3eb8fe42cddf44bde6a1aa9e1b132c9cdd1",
    },
];

fn roles(crew: u64) -> Vec<String> {
    assert!(crew >= 2);
    let mut roles = vec!["test:front".into(), "test:back".into()];
    roles.extend((2..crew).map(|n| format!("test:side-{}", n - 1)));
    roles
}

fn places(load: &Load) -> Vec<Vec3> {
    let [back, front] = load.places();
    let mut places = vec![Vec3::new(front, 0, 0), Vec3::new(back, 0, 0)];
    places.extend(
        load.side_places()
            .into_iter()
            .take(load.crew as usize - 2)
            .map(|[x, z]| Vec3::new(x, 0, z)),
    );
    assert_eq!(
        places.len(),
        load.crew as usize,
        "every required carrier has a real Load place"
    );
    places
}

fn id(n: u64) -> Id {
    Id::new(Scope([0x65; 16]), n).unwrap()
}
fn name(s: &str) -> Name {
    Name::new(s).unwrap()
}
fn full(s: &str) -> Name {
    name(&format!("{s}@1220{}", "65".repeat(32)))
}
fn label(s: &str) -> Value {
    // Refusal details can contain spaces or Unicode; retain their exact UTF-8 bytes.
    Name::new(s)
        .map(Value::Text)
        .unwrap_or_else(|| Value::Bytes(s.as_bytes().to_vec()))
}

fn crew_kind(crew: u64, kind: &str) -> ActivityKind {
    let role = |r: &str| {
        Value::Map(BTreeMap::from([
            (1, label(r)),
            (2, label(&format!("{r}-place"))),
            (
                3,
                Value::Array(vec![Value::Map(BTreeMap::from([
                    (1, Value::Uint(1)),
                    (2, Value::Uint(2)),
                ]))]),
            ),
        ]))
    };
    ActivityKind::from_value(&Value::Map(BTreeMap::from([
        (1, Value::Text(full(kind))),
        (2, Value::Uint(1)),
        (
            3,
            Value::Array(roles(crew).iter().map(|r| role(r)).collect()),
        ),
        (4, Value::Uint(600_000_000)),
        (5, Value::Uint(400_000)),
    ])))
    .unwrap()
}

fn surface() -> sim::mover::Surface {
    let corners = vec![
        [-10000, 0, -10000],
        [10000, 0, -10000],
        [10000, 0, 10000],
        [-10000, 0, 10000],
    ];
    sim::mover::Surface::new(
        id(1),
        vec![sim::ground::Piece {
            outline: vec![corners.clone()],
            vertices: corners,
            triangles: vec![[0, 2, 1], [0, 3, 2]],
            ground: sim::gaits::Ground::Dry,
        }],
    )
}

fn controller(load: &Load, walking: bool) -> Controller {
    let surface = surface();
    let mut family = Family {
        name: full("test:walker"),
        resources: vec![
            Resource {
                name: name("test:left"),
                class: Class::Manipulator,
                slot: Some(1),
            },
            Resource {
                name: name("test:right"),
                class: Class::Manipulator,
                slot: Some(2),
            },
        ],
    };
    if walking {
        family.resources.push(Resource {
            name: name("test:legs"),
            class: Class::Locomotion,
            slot: None,
        });
    }
    let mut c = Controller::new();
    for (who, place) in places(load).into_iter().enumerate() {
        let body = id(4 + who as u64);
        c.add(
            family.clone(),
            surface
                .place(
                    body,
                    Frame {
                        node: id(1),
                        slot: None,
                    },
                    place,
                    Quat::IDENTITY,
                )
                .unwrap(),
        )
        .unwrap();
    }
    c
}

struct World {
    blobs: Blobs,
    lifts: LiftHistory,
    record_lifts: bool,
    restarts: u8,
    lift_write: Option<i64>,
    tree: Tree,
    header: Header,
    rules: Rules,
    engine: Engine,
    controller: Controller,
    slots: Slots,
    town: Town,
    crew: Id,
    serial: u64,
    now: i64,
    entries: Arc<Json>,
    load: Load,
    trace: Vec<Value>,
    records: Vec<Vec<u8>>,
    assembly: bool,
    crew_name: &'static str,
    pending: Vec<Act>,
    submitted: BTreeMap<Id, Value>,
    replayed: Vec<(Id, Option<String>)>,
}
impl World {
    fn new(spec: &Entry) -> Self {
        Self::configured(spec, false)
    }
    fn configured(spec: &Entry, assembly: bool) -> Self {
        Self::setup(spec, assembly, false)
    }
    fn setup(spec: &Entry, assembly: bool, joined: bool) -> Self {
        let crew_name = if assembly {
            "mars:carry_activity"
        } else {
            "test:crew"
        };
        assert_eq!(
            to_hex(&sha256(spec.bytes.as_bytes())),
            spec.sha,
            "the exact unmodified library revision"
        );
        let entry = json::parse(spec.bytes).unwrap();
        let kind = entry.get("kind").and_then(Json::str).unwrap();
        assert!(entry.get("geometry").unwrap().get("held_mm").is_none());
        let load = Load::of(&entry).unwrap();
        assert_ne!(
            load.turn.rotate(Vec3::new(0, 1_000_000, 0)).unwrap().y,
            1_000_000,
            "this legacy lift changes tilt"
        );
        let mut entries = vec![("upright".into(), entry.clone())];
        if assembly {
            assert_eq!(to_hex(&sha256(BEAM.as_bytes())), BEAM_SHA);
            // What rests on it: with nothing that does, no kind is read as a part that stands.
            let (rests, text) = match spec.label {
                "timber_bent" => ("mars:timber_rail", RAIL),
                _ => ("mars:rack_beam", BEAM),
            };
            entries.push(("beam".into(), json::parse(text).unwrap()));
            let site = r#"{
                "format":"souls-entry/1", "kind":"test:site", "owner":"thing",
                "slots": {
                    "upright":{"n":1,"admits":"thing","kinds":["mars:rack_upright"],"most":1,"at_mm":[0,0,0]},
                    "beam":{"n":2,"admits":"thing","kinds":["mars:rack_beam"],"most":1,"at_mm":[0,0,0]}
                }
            }"#;
            let site = site
                .replace("mars:rack_upright", kind)
                .replace("mars:rack_beam", rests);
            entries.push(("site".into(), json::parse(&site).unwrap()));
        }
        if joined {
            entries.push((
                "mars:carry".into(),
                json::parse(r#"{"state":{"member_steps":{"default":"assembly"}}}"#).unwrap(),
            ));
        }
        let entries = Arc::new(Json::Obj(entries));
        let mut header_kinds = vec!["eden:ground", crew_name, kind, "test:walker"];
        if assembly {
            header_kinds.push("test:site");
        }
        let header = Header::read(
            &encode(&Value::Map(BTreeMap::from([
                (
                    1,
                    Value::Bytes(Hash::of(Purpose::Fixture, b"legacy-tilt-5521/1").to_bytes()),
                ),
                (2, Value::Bytes(schema_hash().to_bytes())),
                (3, Value::Bytes(id(1).scope().0.to_vec())),
                (4, id(1).to_value()),
                (5, Value::Uint(0)),
                (
                    6,
                    Value::Array(
                        header_kinds
                            .into_iter()
                            .map(|s| Value::Text(full(s)))
                            .collect(),
                    ),
                ),
                (7, Value::Array(vec![])),
            ])))
            .unwrap(),
        )
        .unwrap();
        let mut rules = Rules {
            souls: (0..load.crew).map(|who| id(10 + who)).collect(),
            kinds: BTreeMap::from([
                (
                    full("eden:ground").as_str().into(),
                    Kind {
                        owner: "place".into(),
                        children: [crew_name.into(), "thing".into(), "body".into()].into(),
                        ..Kind::default()
                    },
                ),
                (
                    full(crew_name).as_str().into(),
                    Kind {
                        owner: "activity".into(),
                        slots: BTreeMap::from([(1, ["thing".into()].into())]),
                        ..Kind::default()
                    },
                ),
                (
                    full("test:walker").as_str().into(),
                    Kind {
                        owner: "family".into(),
                        ..Kind::default()
                    },
                ),
                (
                    full(kind).as_str().into(),
                    Kind {
                        owner: "thing".into(),
                        ..Kind::default()
                    },
                ),
            ]),
            ..Rules::default()
        };
        if assembly {
            rules
                .kinds
                .get_mut(full(kind).as_str())
                .unwrap()
                .children
                .insert(crew_name.into());
            rules.kinds.insert(
                full("test:site").as_str().into(),
                Kind {
                    owner: "thing".into(),
                    slots: BTreeMap::from([
                        (1, ["thing".into()].into()),
                        (2, ["thing".into()].into()),
                    ]),
                    ..Kind::default()
                },
            );
            if joined {
                let site = rules.kinds.get_mut(full("test:site").as_str()).unwrap();
                site.children.insert(crew_name.into());
                site.slots.get_mut(&1).unwrap().insert(kind.into());
            }
            let structure = sim::structure::Structure::from_entries(&entries);
            assert!(
                structure.is_bay("test:site")
                    && structure.is_part(kind)
                    && structure.is_crew(crew_name)
            );
        }
        let mut tree = Tree::start(id(1), full("eden:ground"));
        let mut nodes = vec![(id(3), kind, Vec3::ZERO)];
        nodes.extend(
            places(&load)
                .into_iter()
                .enumerate()
                .map(|(who, place)| (id(4 + who as u64), "test:walker", place)),
        );
        let lying = load.resting(Vec3::ZERO, Quat::IDENTITY).unwrap();
        if assembly {
            nodes.push((id(20), "test:site", Vec3::ZERO));
            nodes.push((
                id(21),
                "test:site",
                Vec3::new(lying.0.x + 250_000, lying.0.y, lying.0.z),
            ));
        }
        let seed = Part::of_effects(
            header.hash().to_bytes(),
            vec![Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: id(1),
                },
                body: Body::Changes(
                    nodes
                        .into_iter()
                        .map(|(node, kind, position)| ChangeRec {
                            change: Change::Create {
                                node,
                                kind: full(kind),
                                pose: Pose {
                                    frame: Frame {
                                        node: id(1),
                                        slot: None,
                                    },
                                    position: if assembly && node == id(3) {
                                        lying.0
                                    } else {
                                        position
                                    },
                                    orientation: if assembly && (node == id(3) || node == id(21)) {
                                        lying.1
                                    } else {
                                        Quat::IDENTITY
                                    },
                                    support: Support::Surface {
                                        surface: id(1),
                                        height: 0,
                                    },
                                },
                                audience: Audience::Everyone,
                                fields: if node == id(3) {
                                    BTreeMap::from([(
                                        12,
                                        replica::kinds::defined::solids_of(&entry).unwrap(),
                                    )])
                                } else if node == id(20) || node == id(21) {
                                    BTreeMap::from([(
                                        13,
                                        Value::Array(vec![
                                            Value::Array(vec![
                                                Value::Uint(1),
                                                Value::Uint(0),
                                                Value::Uint(0),
                                                Value::Uint(0),
                                            ]),
                                            Value::Array(vec![
                                                Value::Uint(2),
                                                Value::Uint(0),
                                                Value::Uint(0),
                                                Value::Uint(0),
                                            ]),
                                        ]),
                                    )])
                                } else {
                                    BTreeMap::new()
                                },
                            },
                            rest: Rest::new(),
                        })
                        .collect(),
                ),
                events: None,
                rest: Rest::new(),
            }],
        )
        .unwrap();
        tree.commit(&header, &seed, &rules).unwrap();
        let town = Town::new(
            tree.frozen(),
            id(1),
            sim::links::Doors::new(header.clone(), rules.clone(), tree.next()),
        )
        .unwrap();
        let mut engine = Engine::new(
            header.clone(),
            rules.clone(),
            vec![crew_kind(load.crew, crew_name)],
            Scope([0x66; 16]),
        )
        .with_loads(&entries);
        if assembly {
            engine = engine.with_structure(&entries);
        }
        let mut w = Self {
            tree,
            header,
            rules,
            engine,
            controller: controller(&load, joined),
            slots: Slots::new(),
            town,
            crew: id(99),
            serial: 100,
            now: 0,
            entries,
            load,
            trace: vec![label("seed"), seed.to_value()],
            records: vec![],
            assembly,
            crew_name,
            blobs: Blobs::default(),
            lifts: LiftHistory::default(),
            record_lifts: false,
            restarts: 0,
            lift_write: None,
            pending: vec![],
            submitted: BTreeMap::new(),
            replayed: vec![],
        };
        w.act(
            0,
            Verb::Propose,
            if joined { id(20) } else { id(1) },
            BTreeMap::from([(1, Value::Text(full(crew_name)))]),
            "propose",
        )
        .unwrap();
        w.crew = w
            .tree
            .to_state()
            .nodes
            .iter()
            .find(|(_, n)| n.kind == full(crew_name))
            .map(|(id, _)| *id)
            .unwrap();
        for (who, role) in roles(w.load.crew).iter().enumerate() {
            w.act(
                who as u64,
                Verb::Join,
                w.crew,
                BTreeMap::from([(1, label(role)), (2, Value::Uint(1))]),
                "join",
            )
            .unwrap();
        }
        if joined {
            return w;
        }
        w.act(0, Verb::Start, w.crew, BTreeMap::new(), "start")
            .unwrap();
        w
    }
    fn flush(&mut self) {
        self.drain();
        for _ in 0..20 {
            let (ready, refused) = self.engine.assembled();
            assert!(refused.is_empty(), "assembly commit refused: {refused:?}");
            if ready.is_empty() {
                return;
            }
            for mut r in ready {
                if r.step == worldd::assembly::Step::GenericLift
                    && let Some(now) = self.lift_write.take()
                {
                    assert!(now > self.now);
                    self.now = now;
                    self.serial = now as u64 / 1000;
                    Engine::lift_from(&mut r.effects, now);
                }
                if r.step == worldd::assembly::Step::GenericLanding {
                    assert!(
                        !self.engine.landing_changed(
                            &self.tree,
                            &r,
                            Some((&self.controller, &self.slots))
                        ),
                        "the actual landing callback must accept this unchanged rest"
                    );
                }
                self.engine.ready_current(&r).unwrap();
                // Assembly keeps its existing support check; an ordinary lift and landing are written with the
                // walkers' maps as an assembly's commits are (#7128).
                if self.assembly {
                    sim::structure::Structure::from_entries(&self.entries)
                        .check(&self.tree, &r.effects)
                        .unwrap();
                } else {
                    assert!(
                        matches!(
                            r.step,
                            worldd::assembly::Step::GenericLift
                                | worldd::assembly::Step::GenericLanding
                        ),
                        "{:?}",
                        r.step
                    );
                }
                let mut effects = r.effects.clone();
                if self.record_lifts
                    && effects
                        .first()
                        .is_some_and(|e| e.envelope.sequence != self.tree.next())
                {
                    // A prior fixture edit can advance the tree while a part
                    // waits. Use the commit sequence as Clock::crews_parts does.
                    for (i, e) in effects.iter_mut().enumerate() {
                        e.envelope.sequence = self.tree.next() + i as u64;
                        e.envelope.at = self.now;
                    }
                }
                let part = Part::of_effects(self.header.hash().to_bytes(), effects).unwrap();
                if self.record_lifts {
                    self.lifts.replay(&self.tree, &part);
                }
                self.tree.commit(&self.header, &part, &self.rules).unwrap();
                self.trace.push(part.to_value());
                self.records.push(encode(&part.to_value()).unwrap());
                self.engine.part_written(&r, true, self.now, &self.tree);
                self.drain();
            }
        }
        panic!("assembly callback did not quiesce");
    }
    fn drain(&mut self) {
        let out = self.engine.out();
        if !out.is_empty() {
            let part = Part::of_effects(self.header.hash().to_bytes(), out).unwrap();
            if self.record_lifts {
                self.lifts.replay(&self.tree, &part);
            }
            self.tree.commit(&self.header, &part, &self.rules).unwrap();
            self.trace.push(part.to_value());
            self.records.push(encode(&part.to_value()).unwrap());
        }
        let answered = self.engine.answered();
        if !answered.is_empty() {
            self.trace.push(Value::Array(vec![
                label("answered"),
                Value::Array(answered.into_iter().map(|id| id.to_value()).collect()),
            ]));
        }
        let reruns = self.engine.reruns();
        if self.assembly {
            self.pending.extend(reruns);
        } else {
            assert!(
                reruns.is_empty(),
                "this fixture has no deferred command to replay"
            );
        }
    }
    fn act(
        &mut self,
        who: u64,
        verb: Verb,
        target: Id,
        params: BTreeMap<u64, Value>,
        what: &str,
    ) -> Result<(), replica::effects::Refusal> {
        self.serial += 1;
        let at = self.serial as i64 * 1000;
        assert!(at > self.now, "command time must advance");
        self.now = at;
        let act = Act {
            id: id(self.serial),
            soul: id(10 + who),
            body: id(4 + who),
            verb,
            target: Some(target),
            params,
        };
        self.submitted.insert(act.id, act_value(&act));
        let got = self.engine.act(
            &self.tree,
            &mut self.controller,
            &mut self.slots,
            &self.town,
            &act,
            at,
        );
        self.trace.push(Value::Array(vec![
            label(what),
            match &got {
                Ok(()) => label("ok"),
                Err(r) => Value::Array(vec![label(r.name), label(&r.detail)]),
            },
        ]));
        self.flush();
        got
    }
    fn tick(&mut self, at: i64) {
        assert!(at > self.now, "tick time must advance");
        let elapsed = at - self.now;
        self.now = at;
        if self.assembly {
            let stepped = self
                .controller
                .step(&BTreeMap::from([(id(1), surface())]), elapsed, at);
            assert!(
                stepped.refused.is_empty(),
                "controller step refused: {:?}",
                stepped.refused
            );
        }
        self.serial = at as u64 / 1000;
        for act in std::mem::take(&mut self.pending) {
            let value = act_value(&act);
            assert_eq!(
                self.submitted.get(&act.id),
                Some(&value),
                "deferred act retains identity, authority, verb and parameters"
            );
            self.trace.push(Value::Array(vec![label("rerun"), value]));
            let got = self.engine.act(
                &self.tree,
                &mut self.controller,
                &mut self.slots,
                &self.town,
                &act,
                at,
            );
            self.trace.push(Value::Array(vec![
                label("rerun-result"),
                match &got {
                    Ok(()) => label("ok"),
                    Err(r) => Value::Array(vec![label(r.name), label(&r.detail)]),
                },
            ]));
            self.replayed
                .push((act.id, got.err().map(|r| r.name.to_owned())));
            self.flush();
        }
        self.engine.tick(
            &self.tree,
            &mut self.controller,
            &mut self.slots,
            &self.town,
            at,
        );
        self.flush();
    }
    fn fixture_change(&mut self, change: Change) {
        let w = self;
        let actor = match &change {
            Change::Create { pose, .. } => pose.frame.node,
            Change::Remove { node } | Change::Set { node, .. } | Change::Reparent { node, .. } => {
                *node
            }
            _ => unreachable!(),
        };
        let part = Part::of_effects(
            w.header.hash().to_bytes(),
            vec![Effect {
                envelope: Envelope {
                    sequence: w.tree.next(),
                    at: w.now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: actor,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }],
        )
        .unwrap();
        w.tree.commit(&w.header, &part, &w.rules).unwrap();
        w.records.push(encode(&part.to_value()).unwrap());
    }
    fn checkpoint(&mut self, dir: &Path) {
        let mut cps = Checkpoints::open(dir, 1, self.blobs.clone()).unwrap();
        let version = Version {
            lineage: id(1).scope(),
            zone: id(1),
            epoch: 1,
            sequence: self.tree.next(),
        };
        let seed = if self.record_lifts {
            self.lifts.seed()
        } else {
            b"fixed-test-seed".to_vec()
        };
        cps.take(&mut self.tree, version, self.records.len() as u64, &seed)
            .unwrap();
        cps.wait().unwrap();
    }
    fn restart(&mut self, dir: &Path, log_from: Option<usize>) {
        let original = self.tree.to_state();
        let restored = if self.record_lifts {
            worldd::answers::restore(dir)
        } else {
            restore(dir)
        }
        .unwrap()
        .unwrap();
        assert!(restored.rejected.is_empty());
        let expected_lifts = self.lifts.clone();
        self.lifts = LiftHistory::read(&restored.root.seed).unwrap();
        self.blobs = restored.blobs;
        self.tree = restored.tree;
        if let Some(from) = log_from {
            // Reopen the real disk log, validating its record framing/hash chain before replay.
            let log_path = dir.join("world.log");
            let (mut log, initial) =
                sim::log::Log::open(sim::log::FileStore::open(&log_path).unwrap(), 1).unwrap();
            assert!(initial.records.is_empty());
            let mut last = 0;
            for bytes in &self.records {
                last = log.append(bytes.clone()).unwrap();
            }
            log.wait_durable(last + 1).unwrap();
            drop(log.close());
            let (log, recovered) =
                sim::log::Log::open(sim::log::FileStore::open(&log_path).unwrap(), 1).unwrap();
            assert_eq!(
                recovered.records, self.records,
                "durable log records survive reopening byte for byte"
            );
            if self.record_lifts {
                let mut before = self.tree.frozen();
                for record in &recovered.records[from..] {
                    let part = Part::read(record).unwrap();
                    self.lifts.replay(&before, &part);
                    before.apply(&self.header, &part).unwrap();
                }
            }
            let count = replay(
                &mut self.tree,
                &self.header,
                &recovered.records,
                from as u64,
            )
            .unwrap();
            drop(log.close());
            assert!(
                count > 0,
                "the lift and samples must actually replay from the log"
            );
        }
        assert_eq!(
            self.tree.to_state(),
            original,
            "recovery preserves the entire stored world"
        );
        self.controller = controller(&self.load, false);
        self.slots = Slots::new();
        // A fixed fresh allocation scope after restart; identical on both builds, with no ID normalization.
        let mut engine = Engine::new(
            self.header.clone(),
            self.rules.clone(),
            vec![crew_kind(self.load.crew, self.crew_name)],
            Scope([0x67 + self.restarts; 16]),
        )
        .with_loads(&self.entries);
        if self.assembly {
            engine = engine.with_structure(&self.entries);
        }
        assert_eq!(self.lifts, expected_lifts);
        self.lifts.install(&mut engine);
        self.restarts += 1;
        self.engine = engine;
        self.engine
            .restore(&self.tree, &mut self.controller, &mut self.slots)
            .unwrap();
        self.flush();
    }
    fn finish(&mut self) {
        // Keep the accepted upright's schedule, advancing the window for longer tracks.
        let start = (self.now / 1_000_000 + 1) * 1_000_000;
        for at in (start..=start + 4_000_000).step_by(50_000) {
            self.tick(at);
        }
        let n = self.tree.node(self.tree.handle(id(3)).unwrap()).unwrap();
        assert_eq!(
            (n.parent(), n.slot()),
            (Some(id(1)), None),
            "released to ordinary ground"
        );
        assert!(
            matches!(n.place().unwrap().support, Support::Surface { surface, .. } if surface == id(1))
        );
        assert!(!n.fields().contains_key(&152));
        assert!(
            !self
                .tree
                .to_state()
                .nodes
                .values()
                .any(|n| n.fields.contains_key(&153))
        );
        self.trace.push(label("final-state"));
        self.trace.push(self.tree.to_state().to_value());
    }
}

#[test]
fn one_legacy_upright_matches_main_through_commands_and_recovery() {
    compare(&UPRIGHT);
}

#[test]
fn remaining_legacy_tilt_loads_match_main_through_commands_and_recovery() {
    for spec in &REMAINING {
        compare(spec);
    }
}

#[test]
fn legacy_upright_take_put_keeps_the_approved_projected_ground_advice() {
    let mut w = World::configured(&UPRIGHT, true);
    let before = w.tree.to_state();
    let refusal = w
        .act(
            0,
            Verb::Put,
            w.crew,
            BTreeMap::from([(1, id(20).to_value()), (2, Value::Uint(1))]),
            "put-before-take",
        )
        .unwrap_err();
    assert_eq!(refusal.name, "part.not-held");
    assert_eq!(w.tree.to_state(), before);
    w.act(
        0,
        Verb::Take,
        w.crew,
        BTreeMap::from([(1, id(3).to_value())]),
        "take",
    )
    .unwrap();
    w.act(
        0,
        Verb::Put,
        w.crew,
        BTreeMap::from([(1, id(20).to_value()), (2, Value::Uint(1))]),
        "put-during-take",
    )
    .unwrap();
    for at in (200_000..=2_000_000).step_by(50_000) {
        w.tick(at);
    }
    assert_eq!(w.replayed.len(), 1);
    assert_eq!(w.replayed[0].1.as_deref(), Some("part.grip-out-of-reach"));
    // The approved field12 projection makes the lying upright 0..76 mm high, rather than the old
    // planar 38..2476 mm band. Existing admission advice can therefore find this nearby ground place. #7755: the
    // upright authors its pair of hands, so the refusal names the farther one (100 mm beyond the grip's middle).
    let expected_refusal = Value::Array(vec![
        label("rerun-result"),
        Value::Array(vec![
            label("part.grip-out-of-reach"),
            label(
                "65:4 would stand 1659 mm from its grip, 2307 mm below it; at most 700 mm and 2060 mm; admitted with the crew's node at x=-50 z=-50 mm",
            ),
        ]),
    ]);
    assert_eq!(
        w.trace
            .iter()
            .filter(|v| matches!(v, Value::Array(a) if a.first() == Some(&label("rerun-result"))))
            .collect::<Vec<_>>(),
        vec![&expected_refusal],
    );
    w.act(
        0,
        Verb::Put,
        w.crew,
        BTreeMap::from([(1, id(21).to_value()), (2, Value::Uint(1))]),
        "put-to-lying-place",
    )
    .unwrap();
    for at in (2_050_000..=10_000_000).step_by(50_000) {
        w.tick(at);
    }
    let n = w.tree.node(w.tree.handle(id(3)).unwrap()).unwrap();
    assert_eq!((n.parent(), n.slot()), (Some(id(21)), Some(1)));
    assert!(w.pending.is_empty());
    assert_eq!(n.place().unwrap().support, Support::Slot);
    assert_eq!(
        w.tree
            .node(w.tree.handle(w.crew).unwrap())
            .unwrap()
            .parent(),
        Some(id(3)),
        "the real crew remains supporting the seated load"
    );
    let phases: Vec<_> = w
        .records
        .iter()
        .flat_map(|b| Part::read(b).unwrap().effects)
        .flat_map(|e| e.events.unwrap_or_default())
        .filter(|e| e.name.as_str() == "souls:carry-track")
        .filter_map(|e| e.fields.get(&3).cloned())
        .collect();
    assert!(
        phases.contains(&label("souls:fit")) && phases.contains(&label("souls:fitted")),
        "a real completed set-in track: {phases:?}"
    );
    w.trace.push(w.tree.to_state().to_value());
    let bytes = encode(&Value::Array(w.trace)).unwrap();
    check_trace(
        &Entry {
            label: "rack_upright_take_put",
            bytes: ENTRY,
            sha: ENTRY_SHA,
            // Main before the approved projection: 651a910b7aba304f2a1e8e4986d18197fc473ffff7cfc3fa0f35b92cfc7550c1.
            // #7755 names the farther hand (1659 mm); the advised place is unchanged. #7792 adds origin and keeps.
            // No output is normalized; the physical and advice assertions above are unchanged.
            expected_trace_sha: "60ea300c6659569f7ece4efb9dd4f60268e9b2cf6e5f9808f0d7a665f4253b27",
        },
        bytes,
    );
}

fn working_crew() -> (World, Id) {
    working_crew_of(&UPRIGHT)
}

fn working_crew_of(spec: &Entry) -> (World, Id) {
    let mut w = World::setup(spec, true, true);
    let mut b = worldd::bodies::Bodies::new(w.town.copy().unwrap(), 50_000).unwrap();
    std::mem::swap(&mut b.runner.controller, &mut w.controller);
    let mut walks = vec![];
    w.engine.member_builds(
        &w.tree,
        &[],
        &mut b,
        w.now,
        &mut walks,
        &mut BTreeMap::new(),
        |_, _| false,
        &Default::default(),
    );
    std::mem::swap(&mut b.runner.controller, &mut w.controller);
    w.flush();
    assert!(walks.is_empty(), "{walks:?}");
    let parent = w.crew;
    let state = w.tree.to_state();
    let field = worldd::engine::steps::F_MEMBER_ACTIVITY;
    w.crew = *state
        .nodes
        .iter()
        .find(|(_, n)| n.fields.get(&field) == Some(&parent.to_value()))
        .unwrap()
        .0;
    (w, parent)
}

/// #11082: one of the two who hold a part is not free, and no check has words for it. The build gets nothing done and says
/// nothing for a minute. Then it says once which part is held, by whom, and whom it waits for.
#[test]
fn i11082_a_build_in_which_nothing_gets_done_says_what_it_waits_for() {
    // A part that is no rack's: a shade's timber bent.
    let bent = REMAINING.iter().find(|e| e.label == "timber_bent").unwrap();
    let (mut w, parent) = working_crew_of(bent);
    let part = BTreeMap::from([(1, id(3).to_value())]);
    w.act(0, Verb::Take, w.crew, part, "take").unwrap();
    for at in (200_000..=2_000_000).step_by(50_000) {
        w.tick(at);
    }
    let mut b = worldd::bodies::Bodies::new(w.town.copy().unwrap(), 50_000).unwrap();
    let (one, two) = (id(4), id(5));
    let (from, mut said) = (w.records.len(), Vec::new());
    for s in 3..=120 {
        let now = s * 1_000_000;
        (w.now, w.serial) = (now, now as u64 / 1000);
        std::mem::swap(&mut b.runner.controller, &mut w.controller);
        w.engine.member_builds(
            &w.tree,
            &[],
            &mut b,
            now,
            &mut vec![],
            &mut BTreeMap::new(),
            |_, body| body == two,
            &Default::default(),
        );
        std::mem::swap(&mut b.runner.controller, &mut w.controller);
        w.flush();
        for record in w.records.drain(from..) {
            let effects = Part::read(&record).unwrap().effects.into_iter();
            let events = effects.flat_map(|e| e.events.unwrap_or_default());
            said.extend(
                events
                    .filter(|v| v.name.as_str() == "souls:member-waiting")
                    .filter(|v| v.fields[&1] == parent.to_value())
                    .map(|v| (s, v.fields)),
            );
        }
    }
    let [(at, words)] = said.as_slice() else {
        panic!("said once: {said:?}");
    };
    let text = |k: u64| match &words[&k] {
        Value::Bytes(b) => String::from_utf8(b.clone()).unwrap(),
        v => panic!("{v:?}"),
    };
    let (name, words) = (text(2), text(3));
    println!("#11082 at {at} s: {name}: {words}");
    assert!(
        (63..=65).contains(at),
        "a minute after it was seen first: {at}"
    );
    assert_eq!(name, "member.nothing-done");
    let show = replica::world_model::show;
    for who in [one, two, id(3)] {
        assert!(words.contains(&show(who)), "{words}");
    }
    let whom = format!("waits for {} to be done", show(two));
    assert!(words.contains(&whom), "{words}");
}

/// #11485: while one of the two who hold a part is at something of its own, the build that gets nothing done carries the
/// part nowhere. The time counts from when both are free.
#[test]
fn i11485_no_part_is_carried_off_while_one_who_holds_it_is_at_something_of_its_own() {
    let bent = REMAINING.iter().find(|e| e.label == "timber_bent").unwrap();
    let (mut w, parent) = working_crew_of(bent);
    let part = BTreeMap::from([(1, id(3).to_value())]);
    w.act(0, Verb::Take, w.crew, part, "take").unwrap();
    for at in (200_000..=2_000_000).step_by(50_000) {
        w.tick(at);
    }
    let mut b = worldd::bodies::Bodies::new(w.town.copy().unwrap(), 50_000).unwrap();
    let (from, mut out) = (w.records.len(), Vec::new());
    for s in 3..=200 {
        let now = s * 1_000_000;
        (w.now, w.serial) = (now, now as u64 / 1000);
        std::mem::swap(&mut b.runner.controller, &mut w.controller);
        w.engine.member_builds(
            &w.tree,
            &[],
            &mut b,
            now,
            &mut vec![],
            &mut BTreeMap::new(),
            |_, body| body == id(5) && s <= 100,
            &Default::default(),
        );
        std::mem::swap(&mut b.runner.controller, &mut w.controller);
        w.flush();
        for record in w.records.drain(from..) {
            for e in Part::read(&record).unwrap().effects {
                for v in e.events.unwrap_or_default() {
                    eprintln!("DBG {s} s event {} {:?}", v.name.as_str(), v.fields.get(&3));
                }
            }
            let effects = Part::read(&record).unwrap().effects.into_iter();
            let events = effects.flat_map(|e| e.events.unwrap_or_default());
            let backs_out = Value::Bytes(b"member.backs-out".to_vec());
            out.extend(
                events
                    .filter(|v| v.name.as_str() == "souls:member-waiting")
                    .filter(|v| v.fields[&1] == parent.to_value() && v.fields[&2] == backs_out)
                    .map(|_| s),
            );
        }
    }
    println!("#11485 out at {out:?} s, busy until 100 s");
    assert!(
        out.first().is_some_and(|s| (188..=192).contains(s)),
        "90 s after both are free: {out:?}"
    );
}

fn track(point: Vec3, hold: bool) -> sim::controller::Track {
    sim::controller::Track {
        link: None,
        line: vec![point],
        to: id(1),
        arrive: None,
        speed: 2_000_000,
        hold,
    }
}

#[test]
fn working_crew_releases_an_idle_member_even_if_a_partner_has_an_unrelated_track() {
    let (mut w, parent) = working_crew();
    w.controller
        .carry_on(id(5), track(Vec3::ZERO, true))
        .unwrap();
    w.act(0, Verb::Leave, parent, BTreeMap::new(), "leave")
        .unwrap();
    assert!(w.controller.carried(id(5)));
    assert!(!w.engine.waits(id(w.serial)));
    for a in [w.crew, parent] {
        let n = w.tree.node(w.tree.handle(a).unwrap()).unwrap();
        let m = replica::activity::Node::from_fields(n.fields()).unwrap();
        assert_eq!(m.members.len(), 1);
        assert_eq!(m.members[0].body, id(5));
    }
}

fn act_value(act: &Act) -> Value {
    Value::Array(vec![
        act.id.to_value(),
        act.soul.to_value(),
        act.body.to_value(),
        label(&format!("{:?}", act.verb)),
        act.target
            .map(|v| v.to_value())
            .unwrap_or(Value::Array(vec![])),
        Value::Map(act.params.clone()),
    ])
}

fn artifact(base: std::ffi::OsString, spec: &Entry) -> std::path::PathBuf {
    if spec.label == UPRIGHT.label {
        base.into()
    } else {
        let mut path = base;
        path.push(format!(".{}", spec.label));
        path.into()
    }
}

#[test]
fn i9351_an_interrupted_lift_keeps_its_return_time_through_the_landing_callback() {
    for spec in std::iter::once(&UPRIGHT).chain(REMAINING.iter()) {
        for quarter in 1..=3 {
            let mut w = World::new(spec);
            w.act(
                0,
                Verb::Lift,
                w.crew,
                BTreeMap::from([(1, id(3).to_value())]),
                "lift",
            )
            .unwrap();
            let track = |w: &World, phase| {
                w.records
                    .iter()
                    .flat_map(|bytes| Part::read(bytes).unwrap().effects)
                    .flat_map(|e| e.events.unwrap_or_default())
                    .find_map(|e| {
                        if e.name.as_str() != "souls:carry-track"
                            || e.fields.get(&3) != Some(&label(phase))
                        {
                            return None;
                        }
                        match (e.fields.get(&4), e.fields.get(&5)) {
                            (Some(Value::Uint(a)), Some(Value::Uint(b))) => {
                                Some((*a as i64, *b as i64))
                            }
                            _ => None,
                        }
                    })
                    .unwrap()
            };
            let (start, end) = track(&w, "souls:lift");
            for k in 1..=quarter {
                w.tick(start + (end - start) * k / 4);
            }
            w.act(1, Verb::Leave, w.crew, BTreeMap::new(), "leave")
                .unwrap();
            let (_, due) = track(&w, "souls:set-down");
            let first = (w.now / 1_000_000 + 1) * 1_000_000;
            w.finish();
            let written =
                w.records
                    .iter()
                    .flat_map(|r| Part::read(r).unwrap().effects)
                    .filter_map(|e| match e.body {
                        Body::Transfer(replica::effects::TransferRec::Leave {
                            node, pose, ..
                        }) if node == id(3) && pose.frame.node == id(1) => Some(e.envelope.at),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
            assert_eq!(
                written,
                [first.max(due)],
                "{} at quarter {quarter}",
                spec.label
            );
        }
    }
}

fn compare(spec: &Entry) {
    let scratch = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local")
        .join(format!(
            "legacy-tilt-5521-{}-{}",
            std::process::id(),
            spec.label
        ));
    // The repository's `.local` may not exist yet (a fresh CI checkout); the run's own folder must be new.
    std::fs::create_dir_all(scratch.parent().unwrap()).unwrap();
    std::fs::create_dir(&scratch).unwrap();
    let mut traces = vec![Value::Bytes(sha256(spec.bytes.as_bytes()).to_vec())];
    for case in ["set-down", "leave", "checkpoint-restart", "log-restart"] {
        let mut w = World::new(spec);
        let dir = scratch.join(case);
        let from = w.records.len();
        if case == "log-restart" {
            w.checkpoint(&dir);
        }
        w.act(
            0,
            Verb::Lift,
            w.crew,
            BTreeMap::from([(1, id(3).to_value())]),
            "lift",
        )
        .unwrap();
        let (t0, t1) = w
            .records
            .iter()
            .flat_map(|bytes| Part::read(bytes).unwrap().effects)
            .flat_map(|effect| effect.events.unwrap_or_default())
            .find_map(|event| {
                if event.name.as_str() != "souls:carry-track"
                    || event.fields.get(&3) != Some(&label("souls:lift"))
                {
                    return None;
                }
                match (event.fields.get(&4), event.fields.get(&5)) {
                    (Some(Value::Uint(t0)), Some(Value::Uint(t1))) => {
                        Some((*t0 as i64, *t1 as i64))
                    }
                    _ => None,
                }
            })
            .expect("the admitted lift publishes its real track interval");
        assert!(t1 > t0 + 4_000, "a real lift interval");
        if case == "set-down" {
            println!(
                "{} crew={} lift={t0}..{t1} places={:?}",
                spec.label,
                w.load.crew,
                places(&w.load)
            );
        }
        // #7128: the lift is prepared for the tick after its act, when the world writes it with the walkers' maps.
        if spec.label == UPRIGHT.label {
            assert_eq!((t0, t1), (155_000, 755_000));
        }
        for at in [t0 + (t1 - t0) / 4, t0 + (t1 - t0) / 2] {
            w.tick(at);
        }
        assert_eq!(
            w.tree.node(w.tree.handle(id(3)).unwrap()).unwrap().parent(),
            Some(w.crew)
        );
        // Carry slots deliberately have no fixed ground point. Compose the recorded crew and rider turns,
        // exactly as the existing served hoist fixture does, without asking the ground projection reader.
        let crew_turn = w
            .tree
            .node(w.tree.handle(w.crew).unwrap())
            .unwrap()
            .place()
            .unwrap()
            .orientation;
        let held_turn = w
            .tree
            .node(w.tree.handle(id(3)).unwrap())
            .unwrap()
            .place()
            .unwrap()
            .orientation;
        let turn = crew_turn.then(held_turn).unwrap();
        assert_ne!(
            turn.rotate(Vec3::new(0, 1_000_000, 0)).unwrap().y,
            1_000_000,
            "{case}: observed a real tilt change before interruption"
        );
        let before_refusal = w.tree.to_state();
        let refused = w
            .act(
                0,
                Verb::Lift,
                w.crew,
                BTreeMap::from([(1, id(99).to_value())]),
                "lift-another-load",
            )
            .expect_err("a crew already carrying cannot lift another load");
        assert_eq!(refused.name, "carry-lifted");
        assert_eq!(
            w.tree.to_state(),
            before_refusal,
            "refused second lift changes no stored fact"
        );
        match case {
            "set-down" => {
                for at in (t0 + (t1 - t0) / 2 + 50_000..=t1 + 200_000).step_by(50_000) {
                    w.tick(at);
                }
                w.act(0, Verb::SetDown, w.crew, BTreeMap::new(), "set-down")
                    .unwrap();
            }
            "leave" => {
                w.act(1, Verb::Leave, w.crew, BTreeMap::new(), "leave")
                    .unwrap();
            }
            "checkpoint-restart" => {
                w.checkpoint(&dir);
                w.restart(&dir, None);
            }
            "log-restart" => {
                w.restart(&dir, Some(from));
            }
            _ => unreachable!(),
        }
        w.finish();
        let events: Vec<_> = w
            .records
            .iter()
            .flat_map(|bytes| Part::read(bytes).unwrap().effects)
            .flat_map(|effect| effect.events.unwrap_or_default())
            .filter(|event| {
                event.name.as_str() == "souls:carry-track"
                    && event.fields.get(&1) == Some(&w.crew.to_value())
            })
            .collect();
        let phase = |name: &str| {
            events
                .iter()
                .any(|event| event.fields.get(&3) == Some(&label(name)))
        };
        assert!(
            phase("souls:lift") && phase("souls:released"),
            "{case}: a real lift and completed release"
        );
        assert_eq!(
            phase("souls:lifted"),
            case == "set-down",
            "interrupted tracks never finish lifting"
        );
        if case != "set-down" {
            let why = if case == "leave" {
                "souls:partner-left"
            } else {
                "souls:world-restarted"
            };
            assert!(
                events.iter().any(
                    |event| event.fields.get(&3) == Some(&label("souls:set-down"))
                        && event.fields.get(&6) == Some(&label(why))
                ),
                "{case}: actual named release cause"
            );
        }
        traces.push(Value::Array(vec![label(case), Value::Array(w.trace)]));
    }
    check_trace(spec, encode(&Value::Array(traces)).unwrap());
    std::fs::remove_dir_all(scratch).unwrap();
}

fn check_trace(spec: &Entry, bytes: Vec<u8>) {
    if let Some(path) = std::env::var_os("LEGACY_TRACE_OUT") {
        use std::io::Write;
        let mut out = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(artifact(path, spec))
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    let digest = to_hex(&sha256(&bytes));
    if let Some(expected) = std::env::var_os("LEGACY_EXPECTED_TRACE") {
        let expected = std::fs::read(artifact(expected, spec)).unwrap();
        assert!(
            bytes == expected,
            "canonical trace differs: candidate {digest}, baseline {}; first different byte {:?}",
            to_hex(&sha256(&expected)),
            bytes.iter().zip(&expected).position(|(a, b)| a != b)
        );
    }
    assert_eq!(
        digest, spec.expected_trace_sha,
        "canonical command/recovery trace matches its documented expected bytes"
    );
    println!(
        "legacy-tilt-5521 {} trace={} bytes={} entry={}",
        spec.label,
        to_hex(&sha256(&bytes)),
        bytes.len(),
        spec.sha
    );
}
#[test]
fn working_crew_admits_only_the_joined_walk_at_the_supported_approach() {
    approach(Verb::Goal);
    approach(Verb::Leave);
}

fn approach(verb: Verb) {
    use replica::intents::{Intent, Target};
    use skills::close::FollowArrival::{Exact, Ordinary};
    let (mut w, parent) = working_crew();
    let part = BTreeMap::from([(1, id(3).to_value())]);
    w.act(0, Verb::Take, w.crew, part, "take").unwrap();
    for at in (200_000..=2_000_000).step_by(50_000) {
        w.tick(at);
    }
    let destination = |site| BTreeMap::from([(1, id(site).to_value()), (2, Value::Uint(1))]);
    let answer = w
        .act(0, Verb::Put, w.crew, destination(20), "put")
        .unwrap_err();
    assert!(answer.detail.contains("x=-50 z=-50 mm"), "{answer:?}");
    let first = id(4);
    let crew = w.tree.node(w.tree.handle(w.crew).unwrap()).unwrap();
    let pos = crew.place().unwrap().position;
    let front = w.controller.body(first).unwrap().pose.position;
    let goal = Vec3::new(front.x - 50_000 - pos.x, 0, front.z - 50_000 - pos.z);
    let join = id(102); // The first join in the fixture, immediately after the proposal.
    w.engine.walked(
        &w.tree,
        &mut w.controller,
        first,
        join,
        w.now,
        true,
        Some((id(1), goal)),
        None,
    );
    let k = w.engine.carry_follows()[0];
    let exact = |w: &mut World, k| {
        w.engine
            .member_follow_arrival(&w.tree, &w.controller, &mut w.town, &k, w.now)
    };
    assert!(!exact(&mut w, k));
    w.controller.carry_on(first, track(goal, false)).unwrap();
    for i in 1..=5 {
        w.controller.step(
            &BTreeMap::from([(id(1), surface())]),
            50_000,
            w.now + i * 50_000,
        );
    }
    assert_eq!(w.controller.body(first).unwrap().pose.position, goal);
    assert!(exact(&mut w, k));
    let mut other = k;
    other.led.walk = id(334);
    assert!(!exact(&mut w, other));
    let mut b = worldd::bodies::Bodies::new(w.town.copy().unwrap(), 50_000).unwrap();
    std::mem::swap(&mut b.runner.controller, &mut w.controller);
    let mut i = Intent {
        actor: Actor::Soul(k.soul),
        verb: name("souls:follow"),
        target: Some(Target::Node(first)),
        parameters: BTreeMap::from([(
            4,
            Value::Array(vec![Value::Nint(1_399_999), Value::Uint(0)]),
        )]),
        sequence: 0,
        basis: Value::Uint(0),
        expiry: 12_000_000,
        resources: vec![],
        fallbacks: vec![],
        replaces: None,
        body: None,
        reflex: false,
    };
    worldd::orders::accept(&mut b, &i, k.walker, id(900), w.now).unwrap();
    i.replaces = Some(0);
    worldd::orders::accept_with_arrival(&mut b, &i, k.walker, id(901), w.now, true).unwrap();
    assert_eq!(b.orders.follow_arrival(k.walker), Exact { tick: 50_000 });
    std::mem::swap(&mut b.runner.controller, &mut w.controller);
    // A stranger stands in the cut. The parent leave is held in this tick's
    // outbox. No committed row or change of grip can explain the downgrade.
    let frame = w.controller.body(first).unwrap().pose.frame;
    let intruder = surface()
        .place(id(80), frame, Vec3::ZERO, Quat::IDENTITY)
        .unwrap();
    let family = Family {
        name: full("test:walker"),
        resources: vec![],
    };
    w.controller.add(family, intruder).unwrap();
    let (target, params) = if verb == Verb::Goal {
        (w.crew, destination(21))
    } else {
        (parent, BTreeMap::new())
    };
    let change = Act {
        id: id(999),
        soul: id(10),
        body: first,
        verb,
        target: Some(target),
        params,
    };
    assert!(exact(&mut w, k));
    let c = &mut w.controller;
    w.engine
        .act(&w.tree, c, &mut w.slots, &w.town, &change, w.now)
        .unwrap();
    assert_eq!(w.engine.waits(change.id), verb == Verb::Leave);
    assert_eq!(w.engine.carry_follows(), [k]);
    assert!(!exact(&mut w, k));
    // Both a changed goal and an outstanding parent departure stop exact
    // approach. Neither changes who owns the existing follower's input.
    assert_eq!(
        w.engine.follower_join(&w.tree, k.walker, k.soul),
        Some((w.crew, id(103)))
    );
    assert_eq!(w.engine.follower_join(&w.tree, k.walker, change.soul), None);
    std::mem::swap(&mut b.runner.controller, &mut w.controller);
    worldd::orders::accept(&mut b, &i, k.walker, id(902), w.now).unwrap();
    assert_eq!(b.orders.follow_arrival(k.walker), Ordinary);
}

#[test]
fn working_crew_stops_only_the_joined_walk_and_names_the_obstruction() {
    let (mut w, parent) = working_crew();
    w.act(
        0,
        Verb::Take,
        w.crew,
        BTreeMap::from([(1, id(3).to_value())]),
        "take",
    )
    .unwrap();
    for at in (200_000..=2_000_000).step_by(50_000) {
        w.tick(at);
    }
    let mut b = worldd::bodies::Bodies::new(w.town.copy().unwrap(), 50_000).unwrap();
    std::mem::swap(&mut b.runner.controller, &mut w.controller);
    let (crew, front, join) = (w.crew, id(4), id(102));
    let key = (crew, front);
    let goal = Vec3::new(3_000_000, 0, 0);
    let walk = [(crew, front, id(10), id(1), goal, Quat::IDENTITY)];
    let start = |b: &mut worldd::bodies::Bodies, intent| {
        assert_eq!(
            b.take_places_by(&walk, &BTreeMap::from([(key, intent)])).1,
            [key]
        );
        assert_eq!(b.moving(front), Some(intent));
    };
    start(&mut b, join);
    w.engine.walked(
        &w.tree,
        &mut b.runner.controller,
        front,
        join,
        w.now,
        true,
        Some((id(1), goal)),
        Some([0, 1_000_000]),
    );
    let walking = b.place_walks();
    let (mut todo, mut joins) = (vec![], BTreeMap::new());
    w.engine.member_builds(
        &w.tree,
        &[],
        &mut b,
        w.now,
        &mut todo,
        &mut joins,
        |_, _| false,
        &walking,
    );
    let face = sim::activity::carry::yaw_toward([0, 1_000_000]).unwrap();
    assert_eq!(todo, [(crew, front, id(10), id(1), goal, face)]);
    b.runner.overflow.insert(front);
    assert_eq!(b.take_places_by(&todo, &joins).1, [key], "retry");
    b.runner.overflow.remove(&front);
    let why = replica::effects::Refusal {
        name: worldd::answers::CREW_HELD_UP,
        detail: "blocked at the post".into(),
    };
    for (other, walk) in [(parent, join), (crew, id(333))] {
        w.engine
            .stop_member_walk(&w.tree, &mut b, other, walk, why.clone(), w.now);
        assert_eq!(b.moving(front), Some(join));
        assert_eq!(w.engine.carry_follows().len(), 1);
        assert!(w.engine.out().is_empty());
    }
    w.engine
        .stop_member_walk(&w.tree, &mut b, crew, join, why.clone(), w.now);
    assert_eq!(b.moving(front), None);
    assert!(b.place_walks().is_empty());
    assert!(w.engine.carry_follows().is_empty());
    let effects = w.engine.out();
    let waits: Vec<_> = effects
        .iter()
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:member-waiting")
        .collect();
    assert_eq!(waits.len(), 1);
    assert_eq!(waits[0].fields[&1], crew.to_value());
    assert_eq!(
        waits[0].fields[&2],
        Value::Bytes(why.name.as_bytes().to_vec())
    );
    assert_eq!(
        waits[0].fields[&3],
        Value::Bytes(why.detail.as_bytes().to_vec())
    );
    start(&mut b, id(334));
    w.engine
        .stop_member_walk(&w.tree, &mut b, crew, join, why, w.now);
    assert_eq!(b.moving(front), Some(id(334)));
    assert!(w.engine.out().is_empty());
}

#[test]
fn i9359_legacy_interrupted_lifts_return_to_their_original_lay() {
    for spec in std::iter::once(&UPRIGHT).chain(REMAINING.iter()) {
        let mut reference = BTreeMap::new();
        for (q, mode) in (1..=3).flat_map(|q| (0..=3).map(move |mode| (q, mode))) {
            let mut w = World::new(spec);
            let before = w
                .tree
                .node(w.tree.handle(id(3)).unwrap())
                .unwrap()
                .place()
                .unwrap();
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../.local")
                .join(format!("i9359-{}-{}-{q}", std::process::id(), spec.label));
            std::fs::create_dir_all(&dir).unwrap();
            w.record_lifts = mode != 0;
            let from = w.records.len();
            if mode == 2 {
                w.checkpoint(&dir);
            }
            w.act(
                0,
                Verb::Lift,
                w.crew,
                BTreeMap::from([(1, id(3).to_value())]),
                "lift",
            )
            .unwrap();
            let (t0, t1) = w
                .records
                .iter()
                .flat_map(|bytes| Part::read(bytes).unwrap().effects)
                .flat_map(|effect| effect.events.unwrap_or_default())
                .find_map(|event| {
                    if event.name.as_str() != "souls:carry-track"
                        || event.fields.get(&3) != Some(&label("souls:lift"))
                    {
                        return None;
                    }
                    match (event.fields.get(&4), event.fields.get(&5)) {
                        (Some(Value::Uint(t0)), Some(Value::Uint(t1))) => {
                            Some((*t0 as i64, *t1 as i64))
                        }
                        _ => None,
                    }
                })
                .expect("the admitted lift publishes its real track interval");
            assert!(t1 > t0 + 4_000, "a real lift interval");

            w.tick(t0 + (t1 - t0) * q / 4);
            if mode != 0 {
                assert_ne!(w.lifts, LiftHistory::default());
            }
            if mode != 2 {
                w.checkpoint(&dir);
            }
            let count = w.records.len();
            w.restart(&dir, (mode == 2).then_some(from));
            if mode == 3 {
                for step in 1..=4 {
                    w.tick(t0 + (t1 - t0) * q / 4 + step * 50_000);
                }
                let again = dir.join("again");
                w.checkpoint(&again);
                assert_ne!(w.lifts, LiftHistory::default());
                w.restart(&again, None);
            }
            w.finish();
            if mode == 0 {
                reference.insert(q, (w.records[count..].to_vec(), w.tree.to_state()));
            } else if mode <= 2 {
                let (expected, end) = &reference[&q];
                assert!(
                    expected == &w.records[count..],
                    "{} at {q}/4 mode {mode} motion",
                    spec.label
                );
                assert_eq!(*end, w.tree.to_state());
            }
            assert_eq!(w.lifts, LiftHistory::default());
            let after = w
                .tree
                .node(w.tree.handle(id(3)).unwrap())
                .unwrap()
                .place()
                .unwrap();
            assert_eq!(
                (after.position, after.orientation),
                (before.position, before.orientation),
                "{} at {q}/4",
                spec.label
            );
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

#[test]
fn i9359_a_stale_interrupted_turn_never_moves_the_load() {
    for returning in [false, true] {
        for fault in 0..if returning { 8 } else { 7 } {
            let mut w = World::new(&UPRIGHT);
            w.record_lifts = true;
            let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../.local")
                .join(format!(
                    "i9359-stale-{}-{returning}-{fault}",
                    std::process::id()
                ));
            w.act(
                0,
                Verb::Lift,
                w.crew,
                BTreeMap::from([(1, id(3).to_value())]),
                "lift",
            )
            .unwrap();
            w.tick(455_000);
            if returning {
                let cut = dir.join("cut");
                w.checkpoint(&cut);
                w.restart(&cut, None);
                for _ in 0..4 {
                    w.tick(w.now + 50_000);
                }
            }
            let Value::Map(mut fields) = replica::encode::decode(&w.lifts.seed()).unwrap().value
            else {
                panic!()
            };
            let Value::Array(ext) = fields.get_mut(&11).unwrap() else {
                panic!()
            };
            let Value::Array(rows) = &mut ext[1] else {
                panic!()
            };
            let Value::Array(row) = &mut rows[0] else {
                panic!()
            };
            let shift = |v: &mut Value| {
                let mut p = Pose::from_value(v).unwrap();
                p.position.x += 1;
                *v = p.to_value();
            };
            match fault {
                0 => row[2] = id(99).to_value(),
                1 => {
                    let Value::Map(g) = &mut row[11] else {
                        panic!()
                    };
                    g.insert(3, label("souls:released"));
                }
                2 => shift(&mut row[5]),
                3 => row[7] = row[9].clone(),
                4 => shift(&mut row[9]),
                5 => {
                    let mut p = Pose::from_value(&row[9]).unwrap();
                    p.support = Support::Surface {
                        surface: id(1),
                        height: 1,
                    };
                    row[9] = p.to_value();
                }
                6 => {
                    let Value::Uint(t) = row[8] else { panic!() };
                    row[8] = Value::Uint(t + 1);
                }
                _ => {
                    let Value::Array(leg) = &mut row[12] else {
                        panic!()
                    };
                    shift(&mut leg[1]);
                }
            }
            let got = LiftHistory::read(&encode(&Value::Map(fields)).unwrap());
            if fault < 2 {
                assert!(got.is_err());
                continue;
            }
            w.lifts = got.unwrap();
            let count = w.records.len();
            let place = |w: &World, key| {
                w.tree
                    .node(w.tree.handle(key).unwrap())
                    .unwrap()
                    .place()
                    .unwrap()
            };
            let poses = (place(&w, w.crew), place(&w, id(3)));
            for n in 0..2 {
                let path = dir.join(n.to_string());
                w.checkpoint(&path);
                w.restart(&path, None);
                for _ in 0..20 {
                    w.tick(w.now + 50_000);
                    assert_eq!(
                        poses,
                        (place(&w, w.crew), place(&w, id(3))),
                        "fault {fault} returning {returning}"
                    );
                }
                let waits = w.records[count..]
                    .iter()
                    .flat_map(|bytes| Part::read(bytes).unwrap().effects)
                    .flat_map(|e| e.events.unwrap_or_default())
                    .filter(|ev| {
                        ev.name.as_str() == "souls:set-down-waiting"
                            && ev.fields.get(&3)
                                == Some(&Value::Bytes(b"carry.lift-source-missing".to_vec()))
                    })
                    .count();
                assert_eq!(waits, 1, "fault {fault} returning {returning} restart {n}");
            }
        }
    }
}

#[test]
fn i9359_gone_during_a_restart_with_a_stale_source_leaves_the_load_with_one_who_held_it() {
    for before_first_tick in [false, true] {
        let mut w = World::new(&UPRIGHT);
        w.record_lifts = true;
        w.act(
            0,
            Verb::Lift,
            w.crew,
            BTreeMap::from([(1, id(3).to_value())]),
            "lift",
        )
        .unwrap();
        w.tick(455_000);
        let Value::Map(mut fields) = replica::encode::decode(&w.lifts.seed()).unwrap().value else {
            panic!()
        };
        let Value::Array(ext) = fields.get_mut(&11).unwrap() else {
            panic!()
        };
        let Value::Array(rows) = &mut ext[1] else {
            panic!()
        };
        let Value::Array(row) = &mut rows[0] else {
            panic!()
        };
        let mut source = Pose::from_value(&row[5]).unwrap();
        source.position.x += 1;
        row[5] = source.to_value();
        w.lifts = LiftHistory::read(&encode(&Value::Map(fields)).unwrap()).unwrap();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local")
            .join(format!(
                "i9359-gone-{}-{before_first_tick}",
                std::process::id()
            ));
        let holds = |w: &World| -> Vec<_> {
            let h = worldd::engine::holds_on(&w.tree, w.crew).expect("the crew's grips");
            h.holds.iter().map(|x| (x.body, x.hands)).collect()
        };
        let held_at_the_stop = holds(&w);
        w.checkpoint(&dir);
        w.restart(&dir, None);
        let place = |w: &World, key| {
            w.tree
                .node(w.tree.handle(key).unwrap())
                .unwrap()
                .place()
                .unwrap()
        };
        let poses = (place(&w, w.crew), place(&w, id(3)));
        if !before_first_tick {
            w.tick(w.now + 50_000);
        }
        let gone = (0..w.load.crew)
            .map(|i| (id(10 + i), w.now - 1))
            .collect::<Vec<_>>();
        let later = w.engine.gone(&w.tree, &mut w.controller, &gone, w.now);
        w.flush();
        // #9493: the way back is unknown, so no place takes the load, and it is not left in the air with nobody: the last
        // lost client's body holds on, asked again only once something has changed.
        assert!(later.is_empty(), "before first tick {before_first_tick}");
        for _ in 0..10 {
            w.tick(w.now + 50_000);
            assert_eq!((place(&w, w.crew), place(&w, id(3))), poses);
            assert!(w.engine.kept_changed().is_empty());
        }
        let n = w.tree.node(w.tree.handle(id(3)).unwrap()).unwrap();
        assert_eq!(n.parent(), Some(w.crew));
        let crew = w.tree.node(w.tree.handle(w.crew).unwrap()).unwrap();
        let Some(Value::Array(members)) = crew.fields().get(&replica::activity::F_MEMBERS) else {
            panic!("the crew's members")
        };
        assert_eq!(members.len(), 1);
        // The one who holds on is one who really held at the stop, by the same grip: the start made nobody a holder.
        let Value::Array(one) = &members[0] else {
            panic!("a member")
        };
        let body = replica::effects::read_id(&one[1]).unwrap();
        let now = holds(&w);
        assert_eq!(now.len(), 1);
        assert_eq!(now[0].0, body);
        assert!(
            held_at_the_stop.contains(&now[0]),
            "{held_at_the_stop:?} {now:?}"
        );
    }
}

#[test]
fn i9359_an_older_origin_cannot_authorize_the_next_lay() {
    for mode in ["compacted", "current", "replayed"] {
        let mut w = World::new(&UPRIGHT);
        w.record_lifts = true;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local")
            .join(format!("i9359-next-{}-{mode}", std::process::id()));
        // A previous pickup at another rest left the first origin in place.
        // The next lift deliberately preserves that field.
        let place = |w: &World, key| {
            w.tree
                .node(w.tree.handle(key).unwrap())
                .unwrap()
                .place()
                .unwrap()
        };
        let lay = place(&w, id(3));
        let mut older = Pose {
            position: lay.position,
            orientation: lay.orientation,
            support: lay.support,
            frame: Frame {
                node: id(1),
                slot: None,
            },
        };
        older.position.x += 150_000;
        let set = Change::Set {
            node: id(3),
            field: sim::activity::carry::F_ORIGIN,
            to: Value::Array(vec![older.to_value()]),
            by: None,
        };
        let part = Part::of_effects(
            w.header.hash().to_bytes(),
            vec![Effect {
                envelope: Envelope {
                    sequence: w.tree.next(),
                    at: w.now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: id(3),
                },
                body: Body::Changes(vec![ChangeRec {
                    change: set,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }],
        )
        .unwrap();
        w.tree.commit(&w.header, &part, &w.rules).unwrap();
        w.records.push(encode(&part.to_value()).unwrap());
        let from = w.records.len();
        if mode == "replayed" {
            w.checkpoint(&dir);
        }
        w.act(
            0,
            Verb::Lift,
            w.crew,
            BTreeMap::from([(1, id(3).to_value())]),
            "lift",
        )
        .unwrap();
        w.tick(455_000);
        assert_eq!(sim::activity::carry::origin(&w.tree, id(3)), Some(older));
        if mode == "compacted" {
            w.lifts = LiftHistory::default();
        }
        if mode != "replayed" {
            w.checkpoint(&dir);
        }
        w.restart(&dir, (mode == "replayed").then_some(from));
        if mode == "compacted" {
            let poses = (place(&w, w.crew), place(&w, id(3)));
            let count = w.records.len();
            for n in 0..2 {
                for _ in 0..20 {
                    w.tick(w.now + 50_000);
                    assert_eq!(poses, (place(&w, w.crew), place(&w, id(3))));
                }
                let path = dir.join(n.to_string());
                w.checkpoint(&path);
                w.restart(&path, None);
            }
            assert_eq!(
                w.records[count..]
                    .iter()
                    .flat_map(|bytes| Part::read(bytes).unwrap().effects)
                    .flat_map(|e| e.events.unwrap_or_default())
                    .filter(|ev| ev.name.as_str() == "souls:set-down-waiting"
                        && ev.fields.get(&3)
                            == Some(&Value::Bytes(b"carry.lift-source-missing".to_vec())))
                    .count(),
                1
            );
        } else {
            w.finish();
            assert_eq!(place(&w, id(3)), lay);
            assert_eq!(w.lifts, LiftHistory::default());
        }
    }
}

#[test]
fn i9359_a_tree_only_bystander_in_the_turn_pauses_across_restart() {
    for custom in [false, true] {
        let mut w = World::new(&UPRIGHT);
        w.record_lifts = true;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local")
            .join(format!("i9359-beside-{custom}-{}", std::process::id()));
        let place = |w: &World, key| {
            w.tree
                .node(w.tree.handle(key).unwrap())
                .unwrap()
                .place()
                .unwrap()
        };
        let lay = place(&w, id(3));
        w.act(
            0,
            Verb::Lift,
            w.crew,
            BTreeMap::from([(1, id(3).to_value())]),
            "lift",
        )
        .unwrap();
        w.tick(455_000);
        // A floating onlooker immediately beside the upper end midway through the turn.
        let half = w.load.half;
        let sample = place(&w, w.crew);
        let turn = sample.orientation.then(w.load.turn).unwrap();
        let tip = sample
            .position
            .plus(turn.rotate(Vec3::new(0, half.y - 10_000, 0)).unwrap())
            .unwrap();
        let mut at = tip;
        at.x += at.x.signum() * 160_000;
        assert!(
            at.x.abs() > half.x + 280_000 || at.z.abs() > half.z + 280_000,
            "at {at:?}"
        );
        w.tick(740_000);
        let from = place(&w, w.crew);
        let first = from.orientation.then(w.load.turn).unwrap();
        let top = from.position.y
            + [
                Vec3::new(half.x, 0, 0),
                Vec3::new(0, half.y, 0),
                Vec3::new(0, 0, half.z),
            ]
            .into_iter()
            .map(|v| first.rotate(v).unwrap().y.abs())
            .sum::<i64>();
        assert!(at.y > top, "at {at:?} top {top}");
        let visitor = id(40);
        w.fixture_change(Change::Create {
            node: visitor,
            kind: full("test:walker"),
            pose: Pose {
                frame: Frame {
                    node: id(1),
                    slot: None,
                },
                position: at,
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: id(1),
                    height: at.y,
                },
            },
            audience: Audience::Everyone,
            fields: if custom {
                BTreeMap::from([(skills::wear::BODY, Value::Bytes(vec![55; 32]))])
            } else {
                BTreeMap::new()
            },
        });
        let restart = |w: &mut World, label: &str| {
            let path = dir.join(label);
            w.checkpoint(&path);
            w.restart(&path, None);
        };
        restart(&mut w, "cut");
        assert!(w.controller.body(visitor).is_none());
        let count = w.records.len();
        let why = if custom {
            "carry.return-body-unknown"
        } else {
            "carry-load-blocked"
        };
        let waits = |w: &World| {
            w.records[count..]
                .iter()
                .flat_map(|bytes| Part::read(bytes).unwrap().effects)
                .flat_map(|e| e.events.unwrap_or_default())
                .filter(|ev| {
                    ev.name.as_str() == "souls:set-down-waiting"
                        && ev.fields.get(&3) == Some(&Value::Bytes(why.as_bytes().to_vec()))
                })
                .count()
        };
        for _ in 0..20 {
            w.tick(w.now + 50_000);
            if waits(&w) > 0 {
                break;
            }
        }
        assert_eq!(waits(&w), 1);
        let held = place(&w, w.crew);
        restart(&mut w, "waiting");
        for _ in 0..4 {
            w.tick(w.now + 50_000);
            assert_eq!(held, place(&w, w.crew));
        }
        if custom {
            w.fixture_change(Change::Remove { node: visitor });
        } else {
            let frame = Frame {
                node: id(1),
                slot: None,
            };
            w.fixture_change(Change::Reparent {
                node: visitor,
                from: frame,
                pose: Pose {
                    frame,
                    position: Vec3::new(8_000_000, at.y, 0),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: id(1),
                        height: at.y,
                    },
                },
            });
        }
        w.tick(w.now + 50_000);
        assert_ne!(held, place(&w, w.crew));
        assert_eq!(
            w.tree.node(w.tree.handle(id(3)).unwrap()).unwrap().parent(),
            Some(w.crew)
        );
        restart(&mut w, "moving");
        w.finish();
        assert_eq!(place(&w, id(3)), lay);
        assert_eq!(w.lifts, LiftHistory::default());
    }
}

#[test]
fn i9359_a_late_map_starts_the_turn_at_transfer() {
    let mut result = None;
    for replayed in [false, true] {
        let mut w = World::new(&UPRIGHT);
        w.record_lifts = true;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local")
            .join(format!("i9359-shift-{}-{replayed}", std::process::id()));
        let lay = |w: &World| {
            w.tree
                .node(w.tree.handle(id(3)).unwrap())
                .unwrap()
                .place()
                .unwrap()
        };
        let before = lay(&w);
        let from = w.records.len();
        if replayed {
            w.checkpoint(&dir);
        }
        w.lift_write = Some(1_200_000);
        w.act(
            0,
            Verb::Lift,
            w.crew,
            BTreeMap::from([(1, id(3).to_value())]),
            "lift",
        )
        .unwrap();
        assert_eq!(w.now, 1_200_000);
        w.tick(1_500_000);
        let count = w.records.len();
        if !replayed {
            w.checkpoint(&dir);
        }
        w.restart(&dir, replayed.then_some(from));
        w.finish();
        assert_eq!(lay(&w), before);
        assert_eq!(w.lifts, LiftHistory::default());
        if let Some(expected) = &result {
            assert!(expected == &w.records[count..]);
        } else {
            result = Some(w.records[count..].to_vec());
        }
    }
}

#[test]
fn i9359_each_interrupted_pickup_returns_to_its_own_start() {
    let mut w = World::new(&UPRIGHT);
    w.record_lifts = true;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.local")
        .join(format!("i9359-again-{}", std::process::id()));
    let place = |w: &World| {
        w.tree
            .node(w.tree.handle(id(3)).unwrap())
            .unwrap()
            .place()
            .unwrap()
    };
    let original = place(&w);
    for n in 0..2 {
        if n == 1 {
            let frame = Frame {
                node: id(1),
                slot: None,
            };
            w.fixture_change(Change::Reparent {
                node: id(3),
                from: frame,
                pose: Pose {
                    frame,
                    position: Vec3::new(0, 0, 20_000),
                    orientation: original.orientation,
                    support: original.support,
                },
            });
            assert_ne!(place(&w), original);
        }
        let start = place(&w);
        w.act(
            0,
            Verb::Lift,
            w.crew,
            BTreeMap::from([(1, id(3).to_value())]),
            "lift",
        )
        .unwrap();
        w.tick(w.now + 350_000);
        assert_ne!(w.lifts, LiftHistory::default());
        let path = dir.join(n.to_string());
        w.checkpoint(&path);
        w.restart(&path, None);
        w.finish();
        assert_eq!(place(&w), start);
        assert_eq!(w.lifts, LiftHistory::default());
    }
}

#[test]
fn i9359_one_hand_can_leave_during_the_same_return_across_restarts() {
    let mut control = None;
    for log in [false, true] {
        let mut w = World::new(&UPRIGHT);
        w.record_lifts = true;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local")
            .join(format!("i9359-one-{}-{log}", std::process::id()));
        let lay = w
            .tree
            .node(w.tree.handle(id(3)).unwrap())
            .unwrap()
            .place()
            .unwrap();
        w.act(
            0,
            Verb::Lift,
            w.crew,
            BTreeMap::from([(1, id(3).to_value())]),
            "lift",
        )
        .unwrap();
        let Value::Map(fields) = replica::encode::decode(&w.lifts.seed()).unwrap().value else {
            panic!()
        };
        let Value::Array(ext) = &fields[&11] else {
            panic!()
        };
        let Value::Array(rows) = &ext[1] else {
            panic!()
        };
        let Value::Array(turn) = &rows[0] else {
            panic!()
        };
        let (Value::Uint(start), Value::Uint(end)) = (&turn[3], &turn[4]) else {
            panic!()
        };
        let t1 = *end as i64;
        w.tick(t1 - 250_000);
        assert!(w.now > *start as i64);
        let cut = dir.join("cut");
        w.checkpoint(&cut);
        w.restart(&cut, None);
        let first = w.records.len();
        // Each subsequent checkpoint shares unchanged blobs with its
        // predecessor. Replay instead uses the original pickup checkpoint.
        let reopen = |w: &mut World, name: &str| {
            if log {
                w.restart(&cut, Some(first));
                std::fs::rename(cut.join("world.log"), dir.join(format!("{name}.log"))).unwrap();
            } else {
                w.checkpoint(&cut);
                w.restart(&cut, None);
            }
        };
        w.tick(w.now + 50_000);
        w.tick(w.now + 50_000);
        let gone = id(10);
        let before = worldd::engine::holds_on(&w.tree, w.crew).unwrap();
        assert!(
            w.engine
                .gone(&w.tree, &mut w.controller, &[(gone, w.now - 1)], w.now)
                .is_empty()
        );
        w.flush();
        let after = worldd::engine::holds_on(&w.tree, w.crew).unwrap();
        assert_eq!(after.holds.len() + 1, before.holds.len());
        assert!(after.holds.iter().all(|h| before.of(h.body) == Some(h)));
        assert!(w.now < t1);
        reopen(&mut w, "early");
        while w.now <= t1 {
            w.tick(w.now + 50_000);
        }
        assert_eq!(worldd::engine::holds_on(&w.tree, w.crew).unwrap(), after);
        // A pause can move the return interval past the lift end,
        // but never move the actual cut into a completed lift.
        let Value::Map(mut stale) = replica::encode::decode(&w.lifts.seed()).unwrap().value else {
            panic!()
        };
        let Value::Array(ext) = stale.get_mut(&11).unwrap() else {
            panic!()
        };
        let Value::Array(rows) = &mut ext[1] else {
            panic!()
        };
        let Value::Array(record) = &mut rows[0] else {
            panic!()
        };
        let Value::Array(back) = &mut record[12] else {
            panic!()
        };
        let (Value::Uint(start), Value::Uint(end)) = (&back[2], &back[3]) else {
            panic!()
        };
        let duration = end - start;
        back[0] = Value::Uint(t1 as u64);
        back[2] = Value::Uint(t1 as u64);
        back[3] = Value::Uint(t1 as u64 + duration);
        assert!(LiftHistory::read(&encode(&Value::Map(stale)).unwrap()).is_err());
        reopen(&mut w, "late");
        for _ in 0..2 {
            w.tick(w.now + 50_000);
        }
        reopen(&mut w, "again");
        w.finish();
        assert_eq!(
            w.tree
                .node(w.tree.handle(id(3)).unwrap())
                .unwrap()
                .place()
                .unwrap(),
            lay
        );
        let records = &w.records[first..];
        let cancelled = records
            .iter()
            .flat_map(|b| Part::read(b).unwrap().effects)
            .flat_map(|e| e.events.unwrap_or_default())
            .filter(|ev| {
                ev.name.as_str() == "souls:carry-track"
                    && ev.fields.get(&3) == Some(&label("souls:lift-cancelled"))
            })
            .count();
        assert_eq!(cancelled, 1, "only the actual interruption cancels a lift");
        if let Some(expected) = &control {
            assert!(expected == records);
        } else {
            control = Some(records.to_vec());
        }
    }
}
