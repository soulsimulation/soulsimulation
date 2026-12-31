//! A creator's edits as effects (Engine v2 G1, #2746). Each batch is checked on a frozen copy (`replica::edit`),
//! committed on the clock thread (`sim::edit`) through the one write path, appended to K4's log on a disk in memory
//! and handed to R3's view tier, as the clock thread does with an act. Then all three views are compared: a replica
//! (a client's copy, applying the same bytes), the viewer's stream (R3's frames for the root's public `full` key) and
//! the archive (the log read back from the disk and applied from the start).
//!
//! A1 and A2: one test per operation. A3: a refused batch leaves the log's hash unchanged and names the operation. A4:
//! who, size and kind. A5: an edit planned against an older version.

use replica::apply::Replica;
use replica::edit::{
    Edit, NODES_MOST, OPS_MOST, OPS_WITH_PARTS_MOST, Op, Ref, Refused, Spot, WRITTEN_MOST, World,
    check,
};
use replica::effects::{
    Actor, Body, Cause, Effect, FIXTURE_HEADER, Header, Part, State, fixture_bytes,
};
use replica::encode::{Name, Value, decode};
use replica::hash::state_hash;
use replica::ids::{Hash, Id, Minter, Purpose, Scope};
use replica::pose::{Frame, Pose};
use replica::pose::{Quat, Support, Vec3};
use replica::views::{Key, Level, Redactions};
use replica::world_model::{Audience, Kind};
use sim::edit::safety::Who;
use sim::edit::{Committed, Planned, commit, plan};
use sim::log::{Log, Mem, recover};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use worldd::views::{Delivery, Subscriber, Tier};

const FIELD: u64 = 1;
/// A tick's room in the test of the write rule's room.
const ROOM: usize = 1 << 20;

fn spot(x: i64, slot: Option<u64>) -> Spot {
    Spot {
        slot,
        position: Vec3::new(x, 0, 0),
        orientation: Quat::IDENTITY,
        support: if slot.is_some() {
            Support::Slot
        } else {
            Support::None
        },
    }
}

/// The world: the live replica and its minter, K4's log on a disk in memory, R3's tier following it with one
/// subscriber on the root's public `full` key, and a client's replica.
struct W {
    header: Header,
    world: World,
    root: Id,
    live: Replica,
    minter: Minter,
    intents: Minter,
    disk: Mem,
    log: Log<Mem>,
    tier: Tier,
    sub: Subscriber,
    client: Replica,
    start: State,
    at: i64,
    /// Each committed edit's intent and the effects it wrote.
    committed: Vec<(Id, Vec<Effect>)>,
    /// The Souls' bodies as they stand on each commit tick, for the safety rule (#3280).
    bodies: Vec<Who>,
}

fn kind(header: &Header, plain: &str) -> Name {
    header
        .kinds
        .iter()
        .find(|k| k.as_str().split('@').next() == Some(plain))
        .expect("a pinned kind")
        .clone()
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

impl W {
    fn new() -> W {
        let bytes = fixture_bytes(FIXTURE_HEADER).expect("bytes");
        W::under(Header::read(&bytes).expect("a header"))
    }

    fn under(header: Header) -> W {
        let thing = |children: &[&str], slots: Vec<(u64, &[&str])>| Kind {
            owner: "thing".to_owned(),
            children: names(children),
            slots: slots.into_iter().map(|(s, l)| (s, names(l))).collect(),
            hands: None,
            fields: Default::default(),
        };
        let kinds = BTreeMap::from([
            (
                kind(&header, "souls:place").as_str().to_owned(),
                thing(&["souls:room"], vec![]),
            ),
            (
                kind(&header, "souls:room").as_str().to_owned(),
                thing(&["souls:crate", "souls:key"], vec![]),
            ),
            (
                kind(&header, "souls:crate").as_str().to_owned(),
                thing(&[], vec![(1, &["souls:key"])]),
            ),
            (
                kind(&header, "souls:key").as_str().to_owned(),
                thing(&[], vec![]),
            ),
        ]);
        let world = World {
            creator: Id::new(Scope([0xc0; 16]), 1).expect("an id"),
            kinds,
        };
        // The world's minter gave the zone's root its id first.
        let mut minter = Minter::new(header.lineage);
        let root = minter.mint().expect("an id");
        assert_eq!(root, header.zone);
        let start = State::start(root, kind(&header, "souls:place"));
        let disk = Mem::default();
        let (log, _) = Log::open(Mem(disk.0.clone()), 1).expect("a log");
        let tier = Tier::start(
            header.clone(),
            start.clone(),
            Redactions::default(),
            log.durable_mark(),
        )
        .expect("a tier");
        let key = Key {
            node: root,
            level: Level::Full,
            audience: Audience::Everyone,
        };
        let sub = tier.subscribe(vec![key], 100_000);
        W {
            live: Replica::start(header.stored()).expect("a replica"),
            client: Replica::start(header.stored()).expect("a replica"),
            header,
            world,
            root,
            minter,
            intents: Minter::new(Scope([0x11; 16])),
            disk,
            log,
            tier,
            sub,
            start,
            at: 0,
            committed: Vec::new(),
            bodies: Vec::new(),
        }
    }

    fn creator(&self) -> Actor {
        Actor::Creator(self.world.creator)
    }

    /// One edit, from `actor`, planned against `planned`: checked on a frozen copy, committed on the clock thread,
    /// appended to the log and handed to the tier, then applied by the client. Its three views are compared.
    fn edit(&mut self, actor: Actor, planned: u64, ops: Vec<Op>) -> Result<Committed, Refused> {
        self.edit_under(actor, planned, ops, None)
    }

    /// [`W::edit`], sent under a build claim (#3701).
    fn edit_under(
        &mut self,
        actor: Actor,
        planned: u64,
        ops: Vec<Op>,
        claim: Option<&str>,
    ) -> Result<Committed, Refused> {
        let intent = self.intents.mint().expect("an id");
        let copy = self.live.frozen();
        let checked = check(
            Edit {
                claim: claim.map(|c| Name::new(c).expect("a name")),
                intent,
                actor,
                planned,
                ops,
            },
            &copy,
            &self.world,
        )?;
        // The fixture's zone has no open ground: the safety rule judges what a body uses.
        let planned = plan(checked, &copy, None)?;
        self.commit(&planned)
    }

    fn commit(&mut self, planned: &Planned) -> Result<Committed, Refused> {
        self.at += 1_000;
        let checked = &planned.checked;
        let c = commit(
            &mut self.live,
            &mut self.minter,
            planned,
            &self.bodies,
            self.at,
        )?;
        let bytes = c.part.stored().to_vec();
        let n = self.log.append(bytes.clone()).expect("appended");
        self.tier.offer(n, bytes.clone());
        self.client
            .apply_bytes(&bytes)
            .expect("the client applies it");
        self.views(checked.edit.intent, checked.edit.actor, n, &c.part);
        Ok(c)
    }

    /// The batch as generic effects under one cause, its editor acting (the creator, or a claim's helper); the
    /// client's replica equal to the live one; the stream's frame for this record holding exactly the batch's effects.
    fn views(&mut self, intent: Id, actor: Actor, record: u64, part: &Part) {
        assert!(!part.effects.is_empty());
        for e in &part.effects {
            assert_eq!(e.envelope.cause, Cause::Intent(intent));
            assert_eq!(e.envelope.actor, actor);
            assert!(matches!(e.body, Body::Changes(_)), "generic changes");
        }
        assert_eq!(
            state_hash(self.client.tree()).expect("a hash"),
            state_hash(self.live.tree()).expect("a hash"),
            "the replica equals the live state"
        );
        let Some(Delivery::Frame {
            record: r, bytes, ..
        }) = self.sub.recv_timeout(Duration::from_secs(30))
        else {
            panic!("the tier sent no frame: {:?}", self.tier.stats().fault)
        };
        assert_eq!(r, record);
        let Value::Map(mut frame) = decode(&bytes).expect("a frame").value else {
            panic!("a frame is a map")
        };
        let records = frame.remove(&8).expect("its records");
        let want: Vec<Value> = part.effects.iter().map(Effect::to_value).collect();
        assert_eq!(
            records,
            Value::Array(want),
            "the stream carries the batch's effects"
        );
        self.committed.push((intent, part.effects.clone()));
    }

    fn log_hash(&self) -> Hash {
        Hash::of(
            Purpose::Fixture,
            &self.disk.0.lock().expect("the disk").bytes,
        )
    }

    /// Ends the tier and the log; the archive (the disk read back and applied from the start) equals the live state,
    /// and holds each edit's effects under its cause. Returns the archive: the world as a restart reads it back.
    fn close(self) -> Replica {
        let stats = self.tier.close();
        assert_eq!(stats.fault, None);
        let mut disk = self.log.close();
        let found = recover(&sim::log::Storage::read(&mut disk).expect("the disk"))
            .expect("the log reads back");
        let parts: Vec<Part> = found
            .records
            .iter()
            .map(|r| Part::read(r).expect("a part"))
            .collect();
        let mut archive = Replica::start(self.header.stored()).expect("a replica");
        let mut state = self.start.clone();
        for p in &parts {
            archive.apply(p).expect("the archive applies");
            state.apply(&self.header, p).expect("the reference apply");
        }
        assert_eq!(
            state_hash(archive.tree()).expect("a hash"),
            state_hash(self.live.tree()).expect("a hash"),
            "the archive equals the live state"
        );
        assert_eq!(state.next, self.live.version());
        for (intent, effects) in &self.committed {
            let got: Vec<&Effect> = parts
                .iter()
                .flat_map(|p| &p.effects)
                .filter(|e| e.envelope.cause == Cause::Intent(*intent))
                .collect();
            assert_eq!(
                got,
                effects.iter().collect::<Vec<_>>(),
                "the archive holds the batch"
            );
        }
        println!(
            "{} edits, {} entries: replica, stream and archive agree",
            self.committed.len(),
            state.next
        );
        archive
    }

    /// A room under the root with a crate in it and a key in the crate's slot: the batch's minted ids.
    fn furnish(&mut self) -> (Id, Id, Id) {
        let h = self.header.clone();
        let c = self
            .edit(
                self.creator(),
                self.live.version(),
                vec![
                    place(
                        0,
                        &kind(&h, "souls:room"),
                        Ref::Node(self.root),
                        spot(0, None),
                    ),
                    place(1, &kind(&h, "souls:crate"), Ref::New(0), spot(2, None)),
                    place(2, &kind(&h, "souls:key"), Ref::New(1), spot(0, Some(1))),
                ],
            )
            .expect("committed");
        (c.names[&0], c.names[&1], c.names[&2])
    }
}

fn place(name: u64, kind: &Name, parent: Ref, at: Spot) -> Op {
    Op::Place {
        name,
        kind: kind.clone(),
        parent,
        at,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}

fn node(live: &Replica, id: Id) -> Option<Value> {
    live.node(id)
}

// --- A1 and A2: one test per operation ------------------------------------------------------------------------------

#[test]
fn a1_a2_place_commits_one_batch_seen_in_all_three_views() {
    let mut w = W::new();
    let (room, cr, key) = w.furnish();
    // Three places, written by their parents: the root, the room, the crate. Ids minted by the engine.
    let (_, effects) = w.committed.last().expect("one").clone();
    assert_eq!(effects.len(), 3);
    assert_eq!(
        effects.iter().map(|e| e.envelope.node).collect::<Vec<_>>(),
        vec![w.root, room, cr]
    );
    assert!(node(&w.live, key).is_some());
    w.close();
}

#[test]
fn a1_a2_move_commits_one_batch_seen_in_all_three_views() {
    let mut w = W::new();
    let (_, cr, key) = w.furnish();
    let v = w.live.version();
    let c = w
        .edit(
            w.creator(),
            v,
            vec![
                Op::Move {
                    node: Ref::Node(cr),
                    at: spot(7, None),
                },
                Op::Move {
                    node: Ref::Node(key),
                    at: spot(1, Some(1)),
                },
            ],
        )
        .expect("committed");
    assert_eq!(c.part.effects.len(), 2, "each node writes its own move");
    w.close();
}

#[test]
fn a1_a2_set_commits_one_batch_seen_in_all_three_views() {
    let mut w = W::new();
    let (room, cr, _) = w.furnish();
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![
            Op::Set {
                node: Ref::Node(cr),
                field: FIELD,
                to: Value::Uint(3),
            },
            Op::Set {
                node: Ref::Node(cr),
                field: FIELD + 1,
                to: Value::Text(Name::new("souls:open").expect("a name")),
            },
            Op::Set {
                node: Ref::Node(room),
                field: FIELD,
                to: Value::Uint(9),
            },
        ],
    )
    .expect("committed");
    let Some(Value::Map(n)) = node(&w.live, cr) else {
        panic!("the crate")
    };
    let Some(Value::Map(fields)) = n.get(&6) else {
        panic!("its fields: {n:?}")
    };
    assert_eq!(fields.get(&FIELD), Some(&Value::Uint(3)));
    w.close();
}

#[test]
fn a1_a2_remove_commits_one_batch_seen_in_all_three_views() {
    let mut w = W::new();
    let (room, cr, key) = w.furnish();
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Remove {
            node: Ref::Node(cr),
        }],
    )
    .expect("committed");
    assert!(
        node(&w.live, cr).is_none() && node(&w.live, key).is_none(),
        "the subtree is gone"
    );
    assert!(node(&w.live, room).is_some());
    w.close();
}

// --- A3: a refused batch changes nothing and names its operation ---------------------------------------------------

#[test]
fn a3_a_refused_batch_leaves_the_log_hash_unchanged_and_names_the_operation() {
    let mut w = W::new();
    let (room, cr, _) = w.furnish();
    let (log, state, version) = (
        w.log_hash(),
        state_hash(w.live.tree()).expect("a hash"),
        w.live.version(),
    );
    let h = w.header.clone();
    // The second operation puts a room inside a crate, which a crate does not admit.
    let r = w
        .edit(
            w.creator(),
            version,
            vec![
                Op::Set {
                    node: Ref::Node(room),
                    field: FIELD,
                    to: Value::Uint(1),
                },
                place(0, &kind(&h, "souls:room"), Ref::Node(cr), spot(0, None)),
            ],
        )
        .expect_err("refused");
    assert_eq!(
        (r.op, r.name),
        (Some(1), "edit.child-not-admitted"),
        "{r:?}"
    );
    assert_eq!(w.log_hash(), log);
    assert_eq!(state_hash(w.live.tree()).expect("a hash"), state);
    assert_eq!(w.live.version(), version);
    w.close();
}

// --- A4: who, size and kind ----------------------------------------------------------------------------------------

#[test]
fn a4_another_actor_an_oversized_batch_and_an_unknown_kind_are_refused_by_name() {
    let mut w = W::new();
    let (room, cr, _) = w.furnish();
    let log = w.log_hash();
    let v = w.live.version();
    let set = Op::Set {
        node: Ref::Node(cr),
        field: FIELD,
        to: Value::Uint(1),
    };
    let other = Id::new(Scope([0xc0; 16]), 2).expect("an id");
    for actor in [Actor::Creator(other), Actor::Soul(other), Actor::World] {
        let r = w.edit(actor, v, vec![set.clone()]).expect_err("refused");
        assert_eq!(r.name, "edit.not-the-creator", "{actor:?}");
    }
    let r = w
        .edit(w.creator(), v, vec![set.clone(); OPS_WITH_PARTS_MOST + 1])
        .expect_err("refused");
    assert_eq!(r.name, "edit.too-many-operations");
    // A known plain name with another hash is not a pinned kind.
    let h = w.header.clone();
    let unpinned = Name::new(&format!("souls:key@1220{}", "00".repeat(32))).expect("a name");
    let r = w
        .edit(
            w.creator(),
            v,
            vec![
                set.clone(),
                place(0, &unpinned, Ref::Node(room), spot(0, None)),
            ],
        )
        .expect_err("refused");
    assert_eq!((r.op, r.name), (Some(1), "edit.kind-unknown"));
    assert_eq!(w.log_hash(), log, "nothing refused reached the log");
    // A room of NODES_MOST keys and the room itself: removing it changes one node too many.
    let full = w
        .edit(
            w.creator(),
            w.live.version(),
            vec![place(
                0,
                &kind(&h, "souls:room"),
                Ref::Node(w.root),
                spot(0, None),
            )],
        )
        .expect("committed")
        .names[&0];
    for _ in 0..NODES_MOST / OPS_MOST {
        let ops = (0..OPS_MOST as u64)
            .map(|n| place(n, &kind(&h, "souls:key"), Ref::Node(full), spot(0, None)))
            .collect();
        w.edit(w.creator(), w.live.version(), ops)
            .expect("committed");
    }
    let log = w.log_hash();
    let r = w
        .edit(
            w.creator(),
            w.live.version(),
            vec![Op::Remove {
                node: Ref::Node(full),
            }],
        )
        .expect_err("refused");
    assert_eq!((r.op, r.name), (Some(0), "edit.too-many-nodes"));
    assert_eq!(w.log_hash(), log);
    w.close();
}

// --- #3956: no batch outgrows a log record -------------------------------------------------------------------------

/// A set over the batch limit, and rows that would grow a field past it, are refused `edit.too-large`; a rows
/// operation with no rows is refused `edit.rows`. Nothing refused reaches the log.
#[test]
fn a_batch_writing_more_than_a_record_holds_and_empty_rows_are_refused_by_name() {
    let mut w = W::new();
    let (room, cr, _) = w.furnish();
    let log = w.log_hash();
    let v = w.live.version();
    let big = Value::Bytes(vec![1; WRITTEN_MOST + 1]);
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Set {
                node: Ref::Node(cr),
                field: FIELD,
                to: big,
            }],
        )
        .expect_err("refused");
    assert_eq!((r.op, r.name), (Some(0), "edit.too-large"), "{r:?}");
    // Two halves, each under the limit, over it together; and rows merged into a field already near it.
    let half = || Value::Bytes(vec![2; WRITTEN_MOST / 2 + 1]);
    let r = w
        .edit(
            w.creator(),
            v,
            vec![
                Op::Set {
                    node: Ref::Node(cr),
                    field: FIELD,
                    to: half(),
                },
                Op::Set {
                    node: Ref::Node(room),
                    field: FIELD,
                    to: half(),
                },
            ],
        )
        .expect_err("refused");
    assert_eq!((r.op, r.name), (Some(1), "edit.too-large"), "{r:?}");
    let row = |k: u64, len: usize| {
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Bytes(vec![3; len]),
        ])
    };
    let rows = |rows: Vec<Value>| Op::Rows {
        node: Ref::Node(cr),
        field: FIELD,
        rows,
    };
    let r = w
        .edit(
            w.creator(),
            v,
            vec![
                Op::Set {
                    node: Ref::Node(cr),
                    field: FIELD,
                    to: Value::Array(Vec::new()),
                },
                rows(Vec::new()),
            ],
        )
        .expect_err("refused");
    assert_eq!((r.op, r.name), (Some(1), "edit.rows"), "{r:?}");
    let r = w
        .edit(
            w.creator(),
            v,
            vec![
                Op::Set {
                    node: Ref::Node(cr),
                    field: FIELD,
                    to: Value::Array(vec![row(0, WRITTEN_MOST / 2)]),
                },
                rows(vec![row(1, WRITTEN_MOST / 2)]),
            ],
        )
        .expect_err("refused");
    assert_eq!((r.op, r.name), (Some(1), "edit.too-large"), "{r:?}");
    assert_eq!(w.log_hash(), log, "nothing refused reached the log");
    w.close();
}

/// #10197: a rows operation counts the rows it writes where the world keeps the field in blocks, and only a batch's
/// first into the field: each next one counts the field whole, as what it was is held until the batch is in. In a world
/// from before blocks every one counts whole, since the field goes on as one record and one message to who joins.
#[test]
fn i10197_rows_count_the_field_whole_where_it_is_kept_whole_and_from_a_batchs_second_on() {
    let bytes = fixture_bytes(FIXTURE_HEADER).expect("bytes");
    let before = Header::read(&bytes).expect("a header");
    let since = before.beginning(1).expect("a header that says blocks");
    let row = |k: u64, len: usize| {
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Bytes(vec![k as u8; len]),
        ])
    };
    for (header, blocks) in [(before, false), (since, true)] {
        let mut w = W::under(header);
        let (_, cr, _) = w.furnish();
        let rows = |k: u64, len: usize| Op::Rows {
            node: Ref::Node(cr),
            field: FIELD,
            rows: vec![row(k, len)],
        };
        let v = w.live.version();
        w.edit(
            w.creator(),
            v,
            vec![Op::Set {
                node: Ref::Node(cr),
                field: FIELD,
                to: Value::Array(vec![row(0, 8 << 20), row(1, 7 << 20)]),
            }],
        )
        .expect("a field of 15 MiB");
        let v = w.live.version();
        let grown = w.edit(w.creator(), v, vec![rows(2, 2 << 20)]);
        if !blocks {
            let r = grown.expect_err("17 MiB in one record");
            assert_eq!((r.op, r.name), (Some(0), "edit.too-large"), "{r:?}");
            w.close();
            continue;
        }
        grown.expect("2 MiB more in blocks");
        let v = w.live.version();
        w.edit(w.creator(), v, vec![rows(3, 64)]).expect("one more");
        let v = w.live.version();
        let r = w
            .edit(w.creator(), v, vec![rows(4, 64), rows(5, 64)])
            .expect_err("the second counts 17 MiB");
        assert_eq!((r.op, r.name), (Some(1), "edit.too-large"), "{r:?}");
        w.close();
    }
}

/// Defence in depth: a tick's writes that together would outgrow its one log record are refused `part.too-large` on
/// the write path, before they reach the live world, even when each batch passed its check; the next tick's room
/// takes the same batch. A small room stands in for a record's (`sim::commit::TICK_PARTS_MOST`), as the rule is the
/// same.
#[test]
fn writes_past_a_ticks_record_are_refused_before_the_live_world() {
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    sim::commit::open_room(ROOM);
    let set = |n: u8| Op::Set {
        node: Ref::Node(cr),
        field: FIELD,
        to: Value::Bytes(vec![n; ROOM / 3]),
    };
    let mut n = 0u8;
    let (r, before) = loop {
        n += 1;
        let before = (
            w.log_hash(),
            state_hash(w.live.tree()).expect("a hash"),
            w.live.version(),
        );
        match w.edit(w.creator(), w.live.version(), vec![set(n)]) {
            Ok(_) => assert!(n < 8, "a tick's room is bounded"),
            Err(r) => break (r, before),
        }
    };
    assert_eq!(r.name, "part.too-large", "{r:?}");
    assert!(n > 1, "the first batch fits");
    let after = (
        w.log_hash(),
        state_hash(w.live.tree()).expect("a hash"),
        w.live.version(),
    );
    assert_eq!(after, before, "nothing reached the log or the live world");
    sim::commit::open_room(ROOM);
    w.edit(w.creator(), w.live.version(), vec![set(n)])
        .expect("the next tick takes it");
    w.close();
}

// --- A5: planned against an older version ---------------------------------------------------------------------------

#[test]
fn a5_an_older_plan_commits_unless_a_node_it_touches_changed() {
    let mut w = W::new();
    let (room, cr, key) = w.furnish();
    let planned = w.live.version();
    let set = |n: Id, to: u64| Op::Set {
        node: Ref::Node(n),
        field: FIELD,
        to: Value::Uint(to),
    };
    // Both checked on the copy at `planned`; then the crate changes.
    let copy = w.live.frozen();
    let checked = |ops: Vec<Op>, w: &mut W| {
        check(
            Edit {
                claim: None,
                intent: w.intents.mint().expect("an id"),
                actor: w.creator(),
                planned,
                ops,
            },
            &copy,
            &w.world,
        )
        .and_then(|c| plan(c, &copy, None))
        .expect("checked")
    };
    let untouched = checked(
        vec![
            set(room, 1),
            place(
                0,
                &kind(&w.header.clone(), "souls:key"),
                Ref::Node(room),
                spot(1, None),
            ),
        ],
        &mut w,
    );
    let beside = checked(vec![set(key, 2)], &mut w);
    w.edit(w.creator(), planned, vec![set(cr, 5)])
        .expect("committed");
    assert!(w.live.version() > planned);
    // Planned against the older version, touching nothing that changed since: committed.
    w.commit(&untouched).expect("committed");
    // The key sits in the crate, but only the crate changed: the key is untouched, so this commits too.
    w.commit(&beside).expect("committed");
    // Planned at `planned` again, now touching the crate, which changed after it: refused at commit. A place's parent
    // (the room, changed since) need only still be there.
    let log = w.log_hash();
    let h = w.header.clone();
    let stale = checked(
        vec![
            place(1, &kind(&h, "souls:key"), Ref::Node(room), spot(2, None)),
            set(cr, 3),
        ],
        &mut w,
    );
    let r = w.commit(&stale).expect_err("refused");
    assert_eq!((r.op, r.name), (Some(1), "edit.stale"), "{r:?}");
    assert_eq!(w.log_hash(), log);
    // And refused the same way when checked on a newer copy.
    let r = w
        .edit(w.creator(), planned, vec![set(cr, 4)])
        .expect_err("refused");
    assert_eq!((r.op, r.name), (Some(0), "edit.stale"));
    w.close();
}

// --- #3280: the safety rule through the edit path ------------------------------------------------------------------

#[test]
fn an_edit_unsafe_for_a_soul_on_its_commit_tick_is_refused_by_name_with_nothing_written() {
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let (log, state, version) = (
        w.log_hash(),
        state_hash(w.live.tree()).expect("a hash"),
        w.live.version(),
    );
    // A Soul sits in the crate's slot 1 when the removal's tick comes: refused by name, nothing written.
    let soul = Id::new(Scope([0x50; 16]), 1).expect("an id");
    w.bodies = vec![Who {
        soul,
        body: Id::new(Scope([0x50; 16]), 2).expect("an id"),
        pose: Pose {
            frame: Frame {
                node: cr,
                slot: Some(1),
            },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        },
        has: 0,
        crossing: None,
        rise: None,
        held_at: None,
    }];
    let remove = vec![Op::Remove {
        node: Ref::Node(cr),
    }];
    let r = w
        .edit(w.creator(), version, remove.clone())
        .expect_err("refused");
    println!("{}: {}", r.name, r.detail);
    assert_eq!((r.op, r.name), (None, "edit.in-use"), "{r:?}");
    assert!(r.detail.contains("Soul 50:1 is in"), "{}", r.detail);
    assert_eq!(w.log_hash(), log);
    assert_eq!(state_hash(w.live.tree()).expect("a hash"), state);
    assert_eq!(w.live.version(), version);
    // Once the Soul has got up, the same edit commits.
    w.bodies.clear();
    w.edit(w.creator(), version, remove).expect("committed");
    w.close();
}

// --- #3701: district plans and build claims --------------------------------------------------------------------------

fn text(t: &str) -> Value {
    Value::Text(Name::new(t).expect("a name"))
}

fn mm(n: i64) -> Value {
    if n >= 0 {
        Value::Uint(n.unsigned_abs())
    } else {
        Value::Nint(n.unsigned_abs() - 1)
    }
}

fn claim_row(id: &str, part: &str, area: [i64; 4]) -> Value {
    let mut row = vec![text(id), text(part)];
    row.extend(area.map(mm));
    Value::Array(row)
}

fn set_root(root: Id, field: u64, to: Value) -> Op {
    Op::Set {
        node: Ref::Node(root),
        field,
        to,
    }
}

#[test]
fn a2_an_edit_under_a_claim_stays_inside_it_and_others_stay_out() {
    use replica::edit::claims::F_CLAIMS;
    let mut w = W::new();
    let room = w
        .live
        .header()
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:room@"))
        .cloned()
        .expect("room");
    // The lead claims x 0..10 mm, z -10..10 mm for the house; a room inside it is placed under the claim.
    let v = w.live.version();
    let claims = Value::Array(vec![claim_row("c:house", "part:house", [0, -10, 10, 10])]);
    w.edit(w.creator(), v, vec![set_root(w.root, F_CLAIMS, claims)])
        .expect("claimed");
    let v = w.live.version();
    let inside = w
        .edit_under(
            w.creator(),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(5_000, None))],
            Some("c:house"),
        )
        .expect("inside the claim");
    let built = inside.names[&1];
    // Under the claim, outside its area: refused by name, the operation and the claim named.
    let v = w.live.version();
    let log = w.log_hash();
    let r = w
        .edit_under(
            w.creator(),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(20_000, None))],
            Some("c:house"),
        )
        .expect_err("outside");
    assert_eq!((r.op, r.name), (Some(0), "edit.outside-claim"), "{r:?}");
    assert!(r.detail.contains("c:house (part:house)"), "{}", r.detail);
    // Moving the claimed room out, and writing the world's own fields, are outside too.
    let r = w
        .edit_under(
            w.creator(),
            v,
            vec![Op::Move {
                node: Ref::Node(built),
                at: spot(20_000, None),
            }],
            Some("c:house"),
        )
        .expect_err("moved out");
    assert_eq!(r.name, "edit.outside-claim");
    let r = w
        .edit_under(
            w.creator(),
            v,
            vec![set_root(w.root, F_CLAIMS, Value::Array(vec![]))],
            Some("c:house"),
        )
        .expect_err("the root");
    assert_eq!(r.name, "edit.outside-claim");
    // Under no claim, inside one: refused; a claim that is not live: refused.
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Remove {
                node: Ref::Node(built),
            }],
        )
        .expect_err("claimed");
    assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    let r = w
        .edit(
            w.creator(),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(9_000, None))],
        )
        .expect_err("placed into a claim");
    assert_eq!(r.name, "edit.claimed");
    let r = w
        .edit_under(
            w.creator(),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(5_000, None))],
            Some("c:gone"),
        )
        .expect_err("unknown");
    assert_eq!((r.op, r.name), (None, "edit.claim-unknown"));
    assert_eq!(w.log_hash(), log, "refusals write nothing");
    // Outside every claim the lead edits freely; once released, inside too.
    w.edit(
        w.creator(),
        v,
        vec![place(1, &room, Ref::Node(w.root), spot(30_000, None))],
    )
    .expect("outside");
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![set_root(w.root, F_CLAIMS, Value::Array(vec![]))],
    )
    .expect("released");
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Remove {
            node: Ref::Node(built),
        }],
    )
    .expect("released, so free");
    // Another actor is still nobody, claim or not.
    let other = Actor::Creator(Id::new(Scope([0xd0; 16]), 1).expect("an id"));
    let r = w
        .edit_under(
            other,
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(5_000, None))],
            Some("c:house"),
        )
        .expect_err("not the creator");
    assert_eq!(r.name, "edit.not-the-creator");
    w.close();
}

#[test]
fn a2_a_move_carries_every_node_below_it_and_a_late_claim_still_binds() {
    use replica::edit::claims::F_CLAIMS;
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let crate_ = kind(&w.header, "souls:crate");
    // A room at x -30 mm with a crate 20 mm along it: the crate stands inside the claim's x 0..10 mm once the room
    // moves to x -15 mm, though the room's own origin stays outside.
    let v = w.live.version();
    let built = w
        .edit(
            w.creator(),
            v,
            vec![
                place(1, &room, Ref::Node(w.root), spot(-30_000, None)),
                place(2, &crate_, Ref::New(1), spot(20_000, None)),
            ],
        )
        .expect("built");
    let (room_id, crate_id) = (built.names[&1], built.names[&2]);
    let v = w.live.version();
    let claims = Value::Array(vec![claim_row("c:house", "part:house", [0, -10, 10, 10])]);
    w.edit(w.creator(), v, vec![set_root(w.root, F_CLAIMS, claims)])
        .expect("claimed");
    let v = w.live.version();
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Move {
                node: Ref::Node(room_id),
                at: spot(-15_000, None),
            }],
        )
        .expect_err("the crate moves into the claim");
    assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    // Under the claim, the same move takes the room's own origin, outside it, along.
    let r = w
        .edit_under(
            w.creator(),
            v,
            vec![Op::Move {
                node: Ref::Node(room_id),
                at: spot(-15_000, None),
            }],
            Some("c:house"),
        )
        .expect_err("the room stays outside");
    assert_eq!(r.name, "edit.outside-claim");
    // A move that keeps everything outside passes.
    w.edit(
        w.creator(),
        v,
        vec![Op::Move {
            node: Ref::Node(room_id),
            at: spot(-40_000, None),
        }],
    )
    .expect("all outside");
    // An edit checked before a claim commits, committed after it: the claim binds at commit.
    let v = w.live.version();
    let copy = w.live.frozen();
    let checked = check(
        Edit {
            claim: None,
            intent: w.intents.mint().expect("an id"),
            actor: w.creator(),
            planned: v,
            ops: vec![Op::Remove {
                node: Ref::Node(crate_id),
            }],
        },
        &copy,
        &w.world,
    )
    .expect("checked before the claim");
    let planned = plan(checked, &copy, None).expect("planned");
    let claims = Value::Array(vec![claim_row("c:yard", "part:yard", [-100, -10, -1, 10])]);
    w.edit(w.creator(), v, vec![set_root(w.root, F_CLAIMS, claims)])
        .expect("claimed since");
    let r = w.commit(&planned).expect_err("the late claim binds");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    w.close();
}

#[test]
fn a3727_a_helper_builds_only_under_its_own_claim_and_an_undo_stays_out_of_claims() {
    use replica::edit::claims::{F_CLAIMS, judge_effects};
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let helper = Id::new(Scope([0xc0; 16]), (1 << 44) + 7).expect("an id");
    let stranger = Id::new(Scope([0xc0; 16]), (1 << 44) + 8).expect("an id");
    let name = |h: Id| {
        text(&format!(
            "helper:h{}-{}",
            replica::encode::to_hex(&h.scope().0),
            h.counter()
        ))
    };
    // A room the lead places at x 5 mm, before any claim: its creation is what a redo would write again.
    let v = w.live.version();
    let lead = w
        .edit(
            w.creator(),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(5_000, None))],
        )
        .expect("the lead's room");
    let mut row = match claim_row("c:house", "part:house", [0, -10, 10, 10]) {
        Value::Array(r) => r,
        _ => unreachable!(),
    };
    row.push(name(helper));
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![set_root(
            w.root,
            F_CLAIMS,
            Value::Array(vec![Value::Array(row)]),
        )],
    )
    .expect("claimed with a helper");
    let v = w.live.version();
    let as_ = |h: Id| Actor::Creator(h);
    // The helper, under its claim, inside: built.
    w.edit_under(
        as_(helper),
        v,
        vec![place(1, &room, Ref::Node(w.root), spot(6_000, None))],
        Some("c:house"),
    )
    .expect("the helper builds inside its claim");
    let v = w.live.version();
    // Outside its area: refused by the claim check; with no claim, or as a stranger: not an editor at all.
    let r = w
        .edit_under(
            as_(helper),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(20_000, None))],
            Some("c:house"),
        )
        .expect_err("outside");
    assert_eq!(r.name, "edit.outside-claim", "{r:?}");
    let r = w
        .edit(
            as_(helper),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(30_000, None))],
        )
        .expect_err("no claim");
    assert_eq!(r.name, "edit.not-the-creator", "{r:?}");
    let r = w
        .edit_under(
            as_(stranger),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(6_000, None))],
            Some("c:house"),
        )
        .expect_err("another helper");
    assert_eq!(r.name, "edit.not-the-creator", "{r:?}");
    // The lead's undo or redo may not write inside a live claim: the room's creation again, at x 5 mm, is refused.
    let r = judge_effects(&w.live, &lead.part.effects).expect_err("inside a claim");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    // Malformed helpers are refused with the claim list.
    let mut bad = match claim_row("c:yard", "part:yard", [20, -10, 30, 10]) {
        Value::Array(r) => r,
        _ => unreachable!(),
    };
    bad.push(text("helper:hnot-hex"));
    let r = w
        .edit(
            w.creator(),
            v,
            vec![set_root(
                w.root,
                F_CLAIMS,
                Value::Array(vec![Value::Array(bad)]),
            )],
        )
        .expect_err("a bad helper");
    assert_eq!(r.name, "edit.claim-malformed");
    w.close();
}

fn points(list: &[[i64; 2]]) -> Value {
    Value::Array(
        list.iter()
            .map(|p| Value::Array(vec![mm(p[0]), mm(p[1])]))
            .collect(),
    )
}

/// A road at its parent's origin, as the creator's `place --path` lays one (#3962): its line (field 16) and the
/// ribbon outline (field 11) of a line along x, `width` mm wide, all in mm.
fn road(name: u64, kind: &Name, parent: Ref, line: &[[i64; 2]], width: i64) -> Op {
    let h = width / 2;
    let left = line.iter().map(|p| [p[0], p[1] + h]);
    let right = line.iter().rev().map(|p| [p[0], p[1] - h]);
    Op::Place {
        name,
        kind: kind.clone(),
        parent,
        at: spot(0, None),
        audience: Audience::Everyone,
        fields: BTreeMap::from([
            (11, points(&left.chain(right).collect::<Vec<_>>())),
            (16, points(line)),
        ]),
    }
}

/// A thing at x mm on the root with one box, its middle at the thing's origin, `half` mm to each side.
fn boxed(name: u64, kind: &Name, root: Id, x: i64, half: i64) -> Op {
    let mut op = place(name, kind, Ref::Node(root), spot(x * 1000, None));
    if let Op::Place { fields, .. } = &mut op {
        fields.insert(12, box_of(half));
    }
    op
}

/// One box (field 12), its middle at the origin of its thing, `half` mm to each side.
fn box_of(half: i64) -> Value {
    let row = [0, 0, half, half, 0, 0, 2000, 0, 0].map(mm);
    Value::Array(vec![Value::Array(row.to_vec())])
}

/// A claim's row with the helper that builds under it (#3727).
fn helpers_row(id: &str, part: &str, area: [i64; 4], helper: Id) -> Value {
    let Value::Array(mut row) = claim_row(id, part, area) else {
        unreachable!("a claim is a row")
    };
    let scope = replica::encode::to_hex(&helper.scope().0);
    row.push(text(&format!("helper:h{scope}-{}", helper.counter())));
    Value::Array(row)
}

/// The `n`th helper of a world's creator.
fn helper_id(n: u64) -> Id {
    Id::new(Scope([0xc0; 16]), (1 << 44) + n).expect("an id")
}

#[test]
fn a_helpers_boxes_and_floors_stay_inside_its_area_and_what_stood_before_is_let_be() {
    use replica::edit::claims::F_CLAIMS;
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let helper = Id::new(Scope([0xc0; 16]), (1 << 44) + 7).expect("an id");
    let (as_helper, lead, root) = (Actor::Creator(helper), w.creator(), w.root);
    // The helper's house: x 0..10, z -5..5 m.
    let house = [0, -5_000, 10_000, 5_000];
    let v = w.live.version();
    let claims = Value::Array(vec![helpers_row("c:house", "part:house", house, helper)]);
    w.edit(lead, v, vec![set_root(root, F_CLAIMS, claims)])
        .expect("claimed");
    let by = |w: &mut W, actor: Actor, ops: Vec<Op>| {
        let v = w.live.version();
        w.edit_under(actor, v, ops, Some("c:house"))
    };
    let outside = |r: Result<Committed, Refused>, op: usize, words: &str| {
        let r = r.map(|_| ()).expect_err(words);
        assert_eq!((r.op, r.name), (Some(op), "edit.outside-claim"), "{r:?}");
        assert!(r.detail.starts_with(words), "{}", r.detail);
        assert!(r.detail.contains("c:house (part:house)"), "{}", r.detail);
    };
    let reaches = |what: &str, over: i64| format!("{what} reaches {over} mm over the edge of");

    // A box up to the edge is built, and up to 100 mm past it (half a wall drawn along the edge); one that reaches
    // farther is refused, by its row and by how much, though the thing itself stands inside.
    for x in [8_000, 8_100] {
        by(&mut w, as_helper, vec![boxed(1, &room, root, x, 2_000)]).expect("up to the edge");
    }
    let r = by(&mut w, as_helper, vec![boxed(1, &room, root, 8_101, 2_000)]);
    outside(r, 0, &reaches("box 0 of name 1", 101));
    let r = by(&mut w, as_helper, vec![boxed(1, &room, root, 5_000, 5_700)]);
    outside(r, 0, &reaches("box 0 of name 1", 700));
    // A floor counts as a box does.
    let floor = |x: i64| {
        let ring = points(&[[-500, -500], [x, -500], [x, 500], [-500, 500]]);
        Value::Array(vec![Value::Array(vec![mm(0), ring])])
    };
    let floored = |x: i64| {
        let mut op = place(1, &room, Ref::Node(root), spot(5_000_000, None));
        if let Op::Place { fields, .. } = &mut op {
            fields.insert(14, floor(x));
        }
        op
    };
    by(&mut w, as_helper, vec![floored(5_100)]).expect("a floor up to the edge");
    let r = by(&mut w, as_helper, vec![floored(6_200)]);
    outside(r, 0, &reaches("floor 0 of name 1", 1_200));

    // The world's creator is not bound by it, under the same claim or none: these two reach a metre over.
    let built = by(&mut w, lead, vec![boxed(1, &room, root, 9_000, 2_000)]).expect("the lead's");
    let old = built.names[&1];
    let built = by(&mut w, lead, vec![boxed(1, &room, root, 9_000, 2_000)]).expect("the lead's");
    let gone = built.names[&1];
    let set = |node: Id, field: u64, to: Value| Op::Set {
        node: Ref::Node(node),
        field,
        to,
    };
    let shift = |node: Id, x: i64| Op::Move {
        node: Ref::Node(node),
        at: spot(x * 1000, None),
    };
    let named = |id: Id| format!("box 0 of {}", replica::world_model::show(id));
    // What stands is let be: the helper may change it otherwise, and write its box as it is.
    by(&mut w, as_helper, vec![set(old, FIELD, mm(3))]).expect("changed otherwise");
    by(&mut w, as_helper, vec![set(old, 12, box_of(2_000))]).expect("the same box");
    // It may not be moved or made larger so that it reaches over anew.
    let r = by(&mut w, as_helper, vec![shift(old, 9_500)]);
    outside(r, 0, &reaches(&named(old), 1_500));
    let r = by(&mut w, as_helper, vec![set(old, 12, box_of(2_500))]);
    outside(r, 0, &reaches(&named(old), 1_500));
    // Moving it back inside passes, and so does removing one.
    by(&mut w, as_helper, vec![shift(old, 8_000)]).expect("back inside");
    // A box put on it reaches over; one that the same edit takes off again does not.
    let wing = Value::Array([2_500, 0, 500, 500, 0, 0, 2_000, 0, 0].map(mm).to_vec());
    let hash = replica::edit::row_hash(&wing).expect("a box's hash");
    let name = vec![mm(2_500), mm(0), Value::Bytes(hash.to_vec())];
    let (node, field) = (Ref::Node(old), 12);
    let put = Op::Rows {
        node,
        field,
        rows: vec![wing],
    };
    let out = Op::RowsOut {
        node,
        field,
        rows: vec![Value::Array(name)],
    };
    by(&mut w, as_helper, vec![put.clone(), out]).expect("put on and taken off");
    let r = by(&mut w, as_helper, vec![put]);
    let wing = format!("box 1 of {}", replica::world_model::show(old));
    outside(r, 0, &reaches(&wing, 1_000));
    let remove = Op::Remove {
        node: Ref::Node(gone),
    };
    by(&mut w, as_helper, vec![remove]).expect("removed");

    // An edit is judged as it leaves things: each half of this one is inside alone, and both together are not.
    let both = |half: i64, x: i64| vec![set(old, 12, box_of(half)), shift(old, x)];
    by(&mut w, as_helper, both(1_000, 8_000)).expect("smaller, where it is");
    by(&mut w, as_helper, vec![set(old, 12, box_of(2_000))]).expect("as large as before");
    by(&mut w, as_helper, both(1_000, 9_000)).expect("smaller, and moved to the edge");
    let r = by(&mut w, as_helper, both(3_000, 8_000));
    outside(r, 1, &reaches(&named(old), 1_000));
    // A thing on one that is moved goes along: its box counts too.
    let under = by(&mut w, as_helper, vec![boxed(1, &room, root, 4_000, 2_000)]).expect("a house");
    let under = under.names[&1];
    let mut roof = boxed(1, &kind(&w.header, "souls:crate"), root, 1_000, 3_000);
    if let Op::Place { parent, .. } = &mut roof {
        *parent = Ref::Node(under);
    }
    by(&mut w, as_helper, vec![roof]).expect("its roof, up to 8 m");
    let r = by(&mut w, as_helper, vec![shift(under, 6_500)]);
    let r = r.map(|_| ()).expect_err("the roof would reach over");
    assert_eq!((r.op, r.name), (Some(0), "edit.outside-claim"), "{r:?}");
    assert!(r.detail.contains("reaches 500 mm over"), "{}", r.detail);

    // What stands in a slot goes along when the slot is written elsewhere.
    let slots = |x: i64| Value::Array(vec![Value::Array([1, x, 0, 0, 0].map(mm).to_vec())]);
    let mut table = place(
        1,
        &kind(&w.header, "souls:crate"),
        Ref::New(2),
        spot(0, None),
    );
    if let Op::Place { fields, .. } = &mut table {
        fields.insert(13, slots(0));
    }
    let hall = place(2, &room, Ref::Node(root), spot(5_000_000, None));
    let table = by(&mut w, as_helper, vec![hall, table])
        .expect("a table")
        .names[&1];
    let mut dish = boxed(1, &kind(&w.header, "souls:key"), root, 0, 200);
    if let Op::Place { parent, at, .. } = &mut dish {
        (*parent, *at) = (Ref::Node(table), spot(0, Some(1)));
    }
    let dish = by(&mut w, as_helper, vec![dish])
        .expect("in its slot")
        .names[&1];
    by(&mut w, as_helper, vec![set(table, 13, slots(4_000))]).expect("the slot, still inside");
    let r = by(&mut w, as_helper, vec![set(table, 13, slots(6_000))]);
    outside(
        r,
        0,
        &reaches(
            &format!("place 0 of {}", replica::world_model::show(dish)),
            1_000,
        ),
    );
    w.close();
}

/// The refusal of an edit under a claim whose words say `words`, of the operation `op`.
fn stays_inside(r: Result<Committed, Refused>, op: usize, words: &str) {
    let r = r.map(|_| ()).expect_err(words);
    assert_eq!((r.op, r.name), (Some(op), "edit.outside-claim"), "{r:?}");
    assert!(r.detail.contains(words), "{words}: {}", r.detail);
}

/// `op`, a place, with the fields `own` beside its own, its thing turned by `yaw` millidegrees.
fn with(mut op: Op, yaw: i64, own: Vec<(u64, Value)>) -> Op {
    if let Op::Place { fields, at, .. } = &mut op {
        at.orientation = Quat::from_yaw_mdeg(yaw).expect("a turn");
        fields.extend(own);
    }
    op
}

/// Rows of whole numbers.
fn numbers(rows: &[&[i64]]) -> Value {
    let row = |r: &&[i64]| Value::Array(r.iter().copied().map(mm).collect());
    Value::Array(rows.iter().map(row).collect())
}

#[test]
fn neighbouring_helpers_each_build_inside_their_own_area_however_a_thing_is_turned_or_held() {
    use replica::edit::claims::F_CLAIMS;
    let mut w = W::new();
    let [room, cr, key] = ["souls:room", "souls:crate", "souls:key"].map(|k| kind(&w.header, k));
    let (lead, root) = (w.creator(), w.root);
    let [house, shed] = [helper_id(7), helper_id(8)].map(Actor::Creator);
    // Two areas side by side 3 km from the middle: x 0..10 and 10..20 m from there, z -3..3 m.
    const FAR: i64 = 3_000_000;
    let area = |x: i64| [FAR + x, -3_000, FAR + x + 10_000, 3_000];
    let claims = Value::Array(vec![
        helpers_row("c:house", "part:house", area(0), helper_id(7)),
        helpers_row("c:shed", "part:shed", area(10_000), helper_id(8)),
    ]);
    let v = w.live.version();
    w.edit(lead, v, vec![set_root(root, F_CLAIMS, claims)])
        .expect("claimed");
    let by = |w: &mut W, actor: Actor, claim: &str, ops: Vec<Op>| {
        let v = w.live.version();
        w.edit_under(actor, v, ops, Some(claim))
    };
    let at = |x: i64| spot((FAR + x) * 1000, None);
    let on_root = |name: u64, x: i64| place(name, &room, Ref::Node(root), at(x));

    // Each up to the edge between them, and neither over it; past the outer edge is nobody's area, and not theirs.
    let wall = |x: i64| boxed(1, &room, root, FAR + x, 2_000);
    by(&mut w, house, "c:house", vec![wall(8_000)]).expect("up to the neighbour's");
    by(&mut w, shed, "c:shed", vec![wall(12_000)]).expect("from the edge on");
    let r = by(&mut w, house, "c:house", vec![wall(9_000)]);
    stays_inside(
        r,
        0,
        "box 0 of name 1 reaches 1000 mm over the edge of claim c:house",
    );
    let r = by(&mut w, shed, "c:shed", vec![wall(11_000)]);
    stays_inside(
        r,
        0,
        "box 0 of name 1 reaches 1000 mm over the edge of claim c:shed",
    );
    let r = by(&mut w, shed, "c:shed", vec![wall(19_000)]);
    stays_inside(r, 0, "box 0 of name 1 reaches 1000 mm over");
    // A helper sends under its own claim alone.
    let r = by(&mut w, shed, "c:house", vec![wall(5_000)]).expect_err("the other's claim");
    assert_eq!(r.name, "edit.not-the-creator", "{r:?}");

    // A long box fits along the area and not across it, whether it is turned itself, or what it is in is.
    let long = || (12, numbers(&[&[0, 0, 4_000, 500, 0, 0, 2_000, 0, 0]]));
    let hall = |yaw: i64| with(on_root(1, 5_000), yaw, vec![long()]);
    by(&mut w, house, "c:house", vec![hall(0)]).expect("along");
    let r = by(&mut w, house, "c:house", vec![hall(90_000)]);
    stays_inside(r, 0, "box 0 of name 1 reaches 1000 mm over");
    let shelf = || with(place(2, &cr, Ref::New(1), spot(0, None)), 0, vec![long()]);
    let r = by(
        &mut w,
        house,
        "c:house",
        vec![with(on_root(1, 5_000), 90_000, vec![]), shelf()],
    );
    stays_inside(r, 1, "box 0 of name 2 reaches 1000 mm over");
    // What has no box is where it stands: 4 m along from the middle of a thing, and that thing turned.
    let lamp = || place(2, &cr, Ref::New(1), spot(4_000_000, None));
    by(&mut w, house, "c:house", vec![on_root(1, 5_000), lamp()]).expect("4 m along");
    let r = by(
        &mut w,
        house,
        "c:house",
        vec![with(on_root(1, 5_000), 90_000, vec![]), lamp()],
    );
    stays_inside(r, 1, "place 0 of name 2 reaches 1000 mm over");
    // Turning the thing later turns what is in it along.
    let built = by(&mut w, house, "c:house", vec![on_root(1, 5_000), shelf()]).expect("along");
    let mut turned = at(5_000);
    turned.orientation = Quat::from_yaw_mdeg(90_000).expect("a turn");
    let turn = Op::Move {
        node: Ref::Node(built.names[&1]),
        at: turned,
    };
    let r = by(&mut w, house, "c:house", vec![turn]);
    stays_inside(r, 0, "box 0 of ee:");
    // What stands in a slot stands at the slot's point.
    let held = |x: i64| {
        let slots = vec![(13, numbers(&[&[1, x, 0, 0, 0]]))];
        vec![
            on_root(1, 8_000),
            with(place(2, &cr, Ref::New(1), spot(0, None)), 0, slots),
            place(3, &key, Ref::New(2), spot(0, Some(1))),
        ]
    };
    by(&mut w, house, "c:house", held(1_000)).expect("a slot inside");
    let r = by(&mut w, house, "c:house", held(4_000));
    stays_inside(r, 2, "place 0 of name 3 reaches 2000 mm over");
    // A link's row is no slot of it, whatever number is free: 1 m from a slot with no point is 1 m from the thing, and
    // inside, where 1 m from the row's 3 m is not.
    let first = numbers(&[&[0, 0, 0, 0, 0]]);
    let Value::Array(rows) = first.clone() else {
        unreachable!("rows")
    };
    let ops = vec![
        on_root(1, 8_000),
        with(
            place(2, &cr, Ref::New(1), spot(0, None)),
            0,
            vec![(13, first)],
        ),
        place(3, &key, Ref::New(2), spot(1_000_000, Some(1))),
        Op::Link {
            name: 4,
            ty: Name::new("eden:follows").expect("a name"),
            ends: [Ref::New(2), Ref::New(1)],
            owner: replica::world_model::End::First,
            field: 13,
            row: [3_000, 0, 0, 0].map(mm).to_vec(),
            door: None,
            bare: false,
        },
        Op::Rows {
            node: Ref::New(2),
            field: 13,
            rows,
        },
    ];
    by(&mut w, house, "c:house", ops).expect("a link's row beside a slot's");
    w.close();
}

/// The test world with its kinds, a helper's area on its open ground, and a lead that is not bound by it.
struct Grounds {
    w: Doorways,
    ground: Id,
    lead: Actor,
    helper: Actor,
}

impl Grounds {
    fn new(area: [i64; 4]) -> Grounds {
        let mut w = Doorways::new();
        let im = import_eden::load(&testworld::generate(1, 0).expect("the test world").text)
            .expect("the test world loads");
        w.world.kinds = im.rules.kinds.clone();
        let mut g = Grounds {
            ground: im.nodes["ground"],
            lead: Actor::Creator(w.world.creator),
            helper: Actor::Creator(helper_id(7)),
            w,
        };
        g.areas(vec![helpers_row(
            "c:house",
            "part:house",
            area,
            helper_id(7),
        )]);
        g
    }

    /// The lead's areas are these from now on.
    fn areas(&mut self, rows: Vec<Value>) {
        let field = replica::edit::claims::F_CLAIMS;
        let set = set_root(self.w.root, field, Value::Array(rows));
        self.edit(self.lead, None, vec![set]).expect("areas");
    }

    fn kind(&self, plain: &str) -> Name {
        let mut kinds = self.w.world.kinds.keys();
        let full = kinds.find(|k| k.split('@').next() == Some(plain));
        Name::new(full.expect("a kind of the test world")).expect("a name")
    }

    fn edit(
        &mut self,
        actor: Actor,
        claim: Option<&str>,
        ops: Vec<Op>,
    ) -> Result<Committed, Refused> {
        let copy = self.w.live.frozen();
        let edit = Edit {
            claim: claim.map(|c| Name::new(c).expect("a name")),
            intent: self.w.intents.mint().expect("an id"),
            actor,
            planned: self.w.live.version(),
            ops,
        };
        let planned = plan(check(edit, &copy, &self.w.world)?, &copy, None)?;
        self.w.at += 1_000;
        commit(
            &mut self.w.live,
            &mut self.w.minter,
            &planned,
            &[],
            self.w.at,
        )
    }

    fn help(&mut self, ops: Vec<Op>) -> Result<Committed, Refused> {
        self.edit(self.helper, Some("c:house"), ops)
    }
}

#[test]
fn what_a_helper_draws_on_the_ground_lies_in_its_area_as_wide_as_it_is() {
    const FAR: i64 = 3_000_000;
    let mut g = Grounds::new([FAR, -5_000, FAR + 10_000, 5_000]);
    let (thing, ground) = (g.kind("testworld:box"), Ref::Node(g.ground));
    let along = |z: i64, by: i64| points(&[[FAR + by + 1_000, z], [FAR + by + 9_000, z]]);
    let drawn = |x: i64, own: Vec<(u64, Value)>| {
        vec![with(place(1, &thing, ground, spot(x * 1000, None)), 0, own)]
    };
    // A path along the edge: 2 m wide it ends there, and wider it reaches over.
    let path = |width: i64| drawn(0, vec![(16, along(4_000, 0)), (17, mm(width))]);
    let laid = g.help(path(2_000)).expect("a path up to the edge").names[&1];
    stays_inside(
        g.help(path(2_600)),
        0,
        "line 0 of name 1 reaches 300 mm over",
    );
    let widen = |width: i64| Op::Set {
        node: Ref::Node(laid),
        field: 17,
        to: mm(width),
    };
    g.help(vec![widen(1_000)]).expect("narrower");
    stays_inside(g.help(vec![widen(9_000)]), 0, "line 0 of 77:");
    // Its line and its boxes are where the ground is, wherever the thing itself stands.
    let r = g.help(drawn(-20_000, vec![(16, along(0, 20_000))]));
    stays_inside(r, 0, "line 0 of name 1 reaches 19000 mm over");
    let fence = |x: i64| {
        let post = numbers(&[&[FAR + x, 0, 500, 100, 0, 0, 1_000, 0, 0]]);
        drawn(0, vec![(16, along(0, 0)), (12, post)])
    };
    g.help(fence(9_500)).expect("a post at the edge");
    stays_inside(
        g.help(fence(12_000)),
        0,
        "box 0 of name 1 reaches 2500 mm over",
    );

    // A declared floor's surfaces, its stairs and a room's doorways are where the thing they are of has them.
    let (house, floor, room) = (
        g.kind("testworld:building"),
        g.kind("eden:floor"),
        g.kind("eden:room"),
    );
    let deck = |x: i64, own: Vec<(u64, Value)>| {
        let on = place(1, &house, ground, spot((FAR + 5_000) * 1000, None));
        let floor = place(2, &floor, Ref::New(1), spot(x * 1000, None));
        vec![on, with(floor, 0, own)]
    };
    let sheet = |x: i64| {
        let ring = points(&[[x, 0], [x + 2_000, 0], [x + 2_000, 2_000], [x, 2_000]]);
        vec![(14, Value::Array(vec![Value::Array(vec![mm(0), ring])]))]
    };
    g.help(deck(0, sheet(3_000)))
        .expect("a deck up to the edge");
    let r = g.help(deck(0, sheet(6_000)));
    stays_inside(r, 1, "floor 0 of name 2 reaches 3000 mm over");
    let r = g.help(deck(-3_000, sheet(6_000)));
    stays_inside(r, 1, "floor 0 of name 2 reaches 3000 mm over");
    let stair = |width: i64| {
        let line = points(&[[0, 4_000], [3_000, 4_000]]);
        let row = [
            mm(0),
            text("eden:stairs"),
            mm(0),
            mm(width),
            mm(0),
            mm(3_000),
        ];
        let row = row.into_iter().chain([line]).collect();
        vec![(21, Value::Array(vec![Value::Array(row)]))]
    };
    let r = g.help(deck(0, stair(4_000)));
    stays_inside(r, 1, "stair 0 of name 2 reaches 1000 mm over");
    let mut rooms = deck(0, vec![]);
    let gate = [
        mm(0),
        text("eden:door"),
        mm(8_000),
        mm(0),
        mm(0),
        mm(900),
        mm(2_100),
    ];
    let gate = Value::Array(vec![Value::Array(gate.to_vec())]);
    let hall = place(3, &room, Ref::New(2), spot(-4_000_000, None));
    rooms.push(with(hall, 0, vec![(22, gate)]));
    stays_inside(g.help(rooms), 2, "doorway 0 of name 3 reaches 3450 mm over");
}

/// The open ground's tile (`x`, `z`), 16 cells of 1 m a side, flat and of one paint but for `heights` (a sample's x and
/// z on it, mm) and `paint` (a cell's x and z, its class).
fn land(x: i64, z: i64, heights: &[(usize, usize, i32)], paint: &[(usize, usize, u8)]) -> Value {
    let (mut h, mut c) = (vec![0u8; 17 * 17 * 4], vec![0u8; 16 * 16]);
    for (x, z, to) in heights {
        let k = 4 * (17 * z + x);
        h[k..k + 4].copy_from_slice(&to.to_le_bytes());
    }
    for (x, z, to) in paint {
        c[16 * z + x] = *to;
    }
    Value::Array(vec![mm(x), mm(z), Value::Bytes(h), Value::Bytes(c)])
}

#[test]
fn a_helper_shapes_and_paints_the_land_of_its_own_area_and_the_ground_itself_is_the_leads() {
    // The helper's area is the 16 m about the middle, on four tiles of 16 m.
    let mut g = Grounds::new([-8_000, -8_000, 8_000, 8_000]);
    let ground = Ref::Node(g.ground);
    let set = |field: u64, to: Value| Op::Set {
        node: ground,
        field,
        to,
    };
    let rows = |row: Value| Op::Rows {
        node: ground,
        field: 25,
        rows: vec![row],
    };
    let flat = |(x, z): (i64, i64)| land(x, z, &[], &[]);
    let tiles = [(-1, -1), (0, -1), (-1, 0), (0, 0)].map(flat).to_vec();
    let laid = vec![set(24, mm(16_000)), set(25, Value::Array(tiles.clone()))];
    g.edit(g.lead, Some("c:house"), laid)
        .expect("the lead's land");

    // A height counts for the cells that it is a corner of, and a paint for its cell.
    let hill = |x: usize| rows(land(0, 0, &[(x, 3, 500)], &[]));
    g.help(vec![hill(7)]).expect("a hill that ends at the edge");
    let over = "the land it changes on tile 0 0 reaches 1000 mm over";
    stays_inside(g.help(vec![hill(8)]), 0, over);
    g.help(vec![rows(flat((0, 0)))]).expect("flat again");
    let painted = |x: usize| rows(land(0, 0, &[], &[(x, 0, 3)]));
    g.help(vec![painted(7)]).expect("the last cell inside");
    stays_inside(g.help(vec![painted(8)]), 0, over);
    // Written as the cells that change, too, and as the edit's second row of one tile.
    let Value::Array(now) = land(0, 0, &[], &[(7, 0, 3)]) else {
        unreachable!("a tile is a row")
    };
    let cells = |x: usize| {
        let Value::Array(to) = land(0, 0, &[(x, 3, 500)], &[(7, 0, 3)]) else {
            unreachable!("a tile is a row")
        };
        rows(replica::edit::cells::write(&now, &to).expect("a cells row"))
    };
    stays_inside(g.help(vec![cells(12)]), 0, "reaches 5000 mm over");
    g.help(vec![cells(5)]).expect("cells inside");
    let r = g.help(vec![hill(5), hill(12)]);
    stays_inside(r, 1, "reaches 5000 mm over");
    // What the lead has shaped outside stays as it is, and is no reason to refuse a change inside.
    let ridge = |inside: i32| land(0, 0, &[(3, 3, inside), (14, 14, 900)], &[]);
    g.edit(g.lead, Some("c:house"), vec![rows(ridge(0))])
        .expect("the lead's ridge");
    g.help(vec![rows(ridge(200))]).expect("beside the ridge");
    // A tile added, or one left out of the whole, is changed all over.
    let r = g.help(vec![rows(flat((1, 0)))]);
    stays_inside(r, 0, "tile 1 0 reaches 24000 mm over");
    let r = g.help(vec![set(25, Value::Array(tiles[..3].to_vec()))]);
    stays_inside(r, 0, "tile 0 0 reaches 8000 mm over");
    // So is one taken out by its name; in an area that holds all of it, it goes and may be laid again.
    let out = |x: i64, z: i64, row: &Value| {
        let hash = replica::edit::row_hash(row).expect("a tile's hash");
        let name = vec![mm(x), mm(z), Value::Bytes(hash.to_vec())];
        Op::RowsOut {
            node: ground,
            field: 25,
            rows: vec![Value::Array(name)],
        }
    };
    let r = g.help(vec![out(0, 0, &ridge(200))]);
    stays_inside(r, 0, "tile 0 0 reaches 8000 mm over");
    let corner = flat((-1, -1));
    let area = |to: i64| {
        vec![helpers_row(
            "c:house",
            "part:house",
            [-to, -to, to, to],
            helper_id(7),
        )]
    };
    g.areas(area(16_000));
    let r = g.help(vec![
        rows(corner.clone()),
        out(-1, -1, &corner),
        rows(flat((-2, 0))),
    ]);
    stays_inside(r, 2, "tile -2 0 reaches 16000 mm over");
    g.help(vec![out(-1, -1, &corner)])
        .expect("a tile inside goes");
    g.help(vec![rows(corner)]).expect("and is laid again");
    g.areas(area(8_000));

    // The rest of the ground is the whole world's.
    let whole = "the open ground is the whole world's";
    let thing = g.kind("eden:ground");
    let ops = [
        set(24, mm(8_000)),
        set(FIELD, mm(3)),
        Op::Move {
            node: ground,
            at: spot(1_000_000, None),
        },
        Op::Remove { node: ground },
        place(1, &thing, Ref::Node(g.w.root), spot(0, None)),
    ];
    for op in ops {
        stays_inside(g.help(vec![op]), 0, whole);
    }
    // Water is a place on the ground, as any other thing drawn there.
    let (pond, on) = (g.kind("eden:place"), ground);
    let pool = |half: i64| {
        let ring = points(&[[-half, -half], [half, -half], [half, half], [-half, half]]);
        let own = vec![(11, ring), (18, mm(0)), (20, text("eden:water"))];
        vec![with(place(1, &pond, on, spot(0, None)), 0, own)]
    };
    g.help(pool(7_000)).expect("a pond inside");
    stays_inside(g.help(pool(9_000)), 0, "outside claim c:house");
}

#[test]
fn a_wall_closed_again_where_a_door_was_stays_in_a_helpers_area() {
    const FAR: i64 = 3_000_000;
    let mut g = Grounds::new([FAR, -5_000, FAR + 10_000, 5_000]);
    let [house, floor, room, door] = [
        "testworld:building",
        "eden:floor",
        "eden:room",
        "testworld:door",
    ]
    .map(|k| g.kind(k));
    let row = |x: i64, half: i64| numbers(&[&[x, 0, half, 100, 0, 0, 2_000, 0, 0]]);
    let one = |v: Value| match v {
        Value::Array(rows) => rows,
        _ => unreachable!("rows"),
    };
    // A wall from 3 to 5 m of the house's middle, and 3 to 4 m with the doorway in it.
    let (closed, open) = (one(row(4_000, 1_000)), one(row(3_500, 500)));
    let home = |x: i64| spot((FAR + x) * 1000, None);
    let at = place(1, &house, Ref::Node(g.ground), home(5_000));
    let build = |at: Op, yaw: i64, door_at: i64, width: i64| {
        vec![
            with(at, yaw, vec![(12, Value::Array(closed.clone()))]),
            place(2, &floor, Ref::New(1), spot(0, None)),
            place(3, &room, Ref::New(2), spot(0, None)),
            place(4, &room, Ref::New(2), spot(0, None)),
            place(5, &door, Ref::New(3), spot(0, None)),
            Op::Doorway {
                name: 6,
                door: Ref::New(5),
                from: Ref::New(3),
                to: Ref::New(4),
                at: [door_at, 0],
                yaw: 0,
                width,
                height: 2_000,
                wall: Ref::New(1),
                closed: closed.clone(),
                open: open.clone(),
            },
        ]
    };
    // A doorway is where the turned house has it.
    let turned = place(1, &house, Ref::Node(g.ground), home(9_000));
    let r = g.help(build(turned, 180_000, -8_000, 900));
    stays_inside(r, 5, "doorway 0 of name 3 reaches 7450 mm over");
    // As wide as it is, from end to end.
    let r = g.help(build(at.clone(), 0, 4_500, 3_000));
    stays_inside(r, 5, "doorway 0 of name 3 reaches 1000 mm over");
    let built = g
        .help(build(at, 0, 4_500, 900))
        .expect("a house with a door");
    let (house, door) = (built.names[&1], built.names[&5]);
    // Moved on by 140 mm the wall with its doorway still ends inside; closed again it would reach over.
    let shift = |x: i64| Op::Move {
        node: Ref::Node(house),
        at: home(x),
    };
    let remove = Op::Remove {
        node: Ref::Node(door),
    };
    g.help(vec![shift(5_140)]).expect("moved on");
    let r = g.help(vec![remove.clone()]);
    stays_inside(r, 0, "box 0 of 77:");
    g.help(vec![shift(5_000), remove])
        .expect("back, and closed");
}

#[test]
fn a_water_line_is_as_wide_past_its_ends_and_a_paths_ends_are_flat() {
    const FAR: i64 = 3_000_000;
    let mut g = Grounds::new([FAR, -5_000, FAR + 10_000, 5_000]);
    let (spring, ground) = (g.kind("eden:place"), Ref::Node(g.ground));
    let line = |from: i64, to: i64| points(&[[FAR + from, 0], [FAR + to, 0]]);
    let drawn = |from: i64, to: i64, width: i64| {
        let own = vec![(16, line(from, to)), (17, mm(width))];
        vec![with(place(1, &spring, ground, spot(0, None)), 0, own)]
    };
    let water = |from: i64, to: i64, width: i64| {
        let mut ops = drawn(from, to, width);
        if let Some(Op::Place { fields, .. }) = ops.first_mut() {
            fields.extend([(18, mm(0)), (20, text("eden:water"))]);
        }
        ops
    };
    // A stream half its width from every edge, and a round spring; the same beside an edge, or wider.
    g.help(water(2_000, 8_000, 4_000)).expect("a stream inside");
    g.help(water(5_000, 5_000, 10_000))
        .expect("a spring inside");
    let r = g.help(water(9_000, 9_900, 9_000));
    stays_inside(r, 0, "line 0 of name 1 reaches 3500 mm over");
    let r = g.help(water(5_000, 5_000, 30_000));
    stays_inside(r, 0, "line 0 of name 1 reaches 10000 mm over");
    // A path ends flat, so it may lead up to the edge; one of no length is as wide all round.
    let path = g.help(drawn(0, 9_999, 4_000)).expect("a path across");
    let r = g.help(drawn(5_000, 5_000, 30_000));
    stays_inside(r, 0, "line 0 of name 1 reaches 10000 mm over");
    // And water it does not become there.
    let flood = Op::Set {
        node: Ref::Node(path.names[&1]),
        field: 20,
        to: text("eden:water"),
    };
    stays_inside(g.help(vec![flood]), 0, "reaches 2000 mm over");
    // Numbers of any size are answered.
    for v in [i64::MAX, i64::MIN] {
        g.help(drawn(1_000, 9_000, v)).expect_err("a width");
        let mut far = drawn(1_000, 9_000, 1_000);
        if let Some(Op::Place { fields, .. }) = far.first_mut() {
            fields.insert(16, points(&[[FAR + 1_000, 0], [v, v]]));
        }
        g.help(far).expect_err("a line");
    }
}

#[test]
fn a_doorway_lies_in_a_helpers_area_from_end_to_end_and_its_doors_are_of_doorways_there() {
    use replica::world_model::End;
    const F_DOOR_LINK: u64 = 7;
    // The area holds the middle of the open ground.
    let area = [-5_000, -5_000, 5_000, 5_000];
    let mut g = Grounds::new(area);
    let ground = g.ground;
    let [house, floor, room, door] = [
        "testworld:building",
        "eden:floor",
        "eden:room",
        "testworld:door",
    ]
    .map(|k| g.kind(k));
    // A house at `x` m with a doorway out, `width` mm wide, at `at` of the house and turned by `yaw`; its row is the
    // room's, or the ground's.
    let build = |x: i64, at: [i64; 2], yaw: i64, width: i64, rooms: bool| {
        let row = [at[0], at[1], yaw, width, 2_100].map(mm);
        // Its row is its first end's.
        let mut ends = [Ref::New(3), Ref::Node(ground)];
        if !rooms {
            ends.reverse();
        }
        vec![
            place(1, &house, Ref::Node(ground), spot(x * 1_000_000, None)),
            place(2, &floor, Ref::New(1), spot(0, None)),
            place(3, &room, Ref::New(2), spot(0, None)),
            place(4, &door, Ref::New(1), spot(0, None)),
            Op::Link {
                name: 5,
                ty: Name::new("eden:doorway").expect("a name"),
                ends,
                owner: End::First,
                field: 22,
                row: std::iter::once(text("eden:door")).chain(row).collect(),
                door: Some(Ref::New(4)),
                bare: false,
            },
        ]
    };
    // Along the house, and turned across it: up to the edge, and over it.
    g.help(build(0, [4_000, 0], 0, 2_000, true))
        .expect("up to the edge");
    let r = g.help(build(0, [4_000, 0], 0, 8_000, true));
    stays_inside(r, 4, "doorway 0 of name 3 reaches 3000 mm over");
    g.help(build(0, [4_000, 0], 90_000, 8_000, true))
        .expect("across");
    let r = g.help(build(0, [0, 4_000], 90_000, 8_000, true));
    stays_inside(r, 4, "doorway 0 of name 3 reaches 3000 mm over");

    // A helper's door is of a doorway in its area: its own, not one of the lead's 30 m off, whoever has its row.
    let link_of = |g: &Grounds, c: &Committed| {
        let tree = g.w.live.tree();
        let leaf = tree.node(tree.handle(c.names[&4]).expect("a door"));
        leaf.expect("a door").fields()[&F_DOOR_LINK].clone()
    };
    let own = g.help(build(0, [0, 1_000], 0, 900, true)).expect("a house");
    let (own_link, own_door) = (link_of(&g, &own), own.names[&4]);
    let another = |link: &Value| {
        let to = vec![(F_DOOR_LINK, link.clone())];
        vec![with(
            place(1, &door, Ref::Node(ground), spot(0, None)),
            0,
            to,
        )]
    };
    let aim = |node: Id, link: &Value| {
        vec![Op::Set {
            node: Ref::Node(node),
            field: F_DOOR_LINK,
            to: link.clone(),
        }]
    };
    g.help(another(&own_link)).expect("a door of its own");
    g.help(aim(own_door, &own_link)).expect("the same again");
    // The lead's were there before the area: a room's doorway, in the frame of its house, a gate of the ground, and a
    // doorway in the area of a room that is not.
    g.areas(vec![]);
    let far = [
        (30, [0, 1_000], true),
        (30, [30_000, 1_000], false),
        (8, [-4_000, 0], true),
    ];
    let far = far.map(|(x, at, rooms)| {
        let built = g.edit(g.lead, None, build(x, at, 0, 900, rooms));
        (x, link_of(&g, &built.expect("the lead's house")))
    });
    g.areas(vec![helpers_row(
        "c:house",
        "part:house",
        area,
        helper_id(7),
    )]);
    for (x, far) in far {
        let past = &format!("x {} z ", x * 1000);
        stays_inside(g.help(another(&far)), 0, past);
        stays_inside(g.help(aim(own_door, &far)), 0, past);
        // Nor does it take the lead's door from its doorway.
        let leads = g.edit(g.lead, Some("c:house"), another(&far));
        let leads = leads.expect("the lead's door").names[&1];
        stays_inside(g.help(aim(leads, &own_link)), 0, past);
    }
}

/// Rows are told apart by their first two values, and a link's row begins with the link's id: whatever rows a helper
/// lays beside it in one edit, or takes out again, the link's own is judged.
#[test]
fn a_links_row_is_judged_whatever_rows_a_helper_lays_beside_it() {
    use replica::world_model::End;
    let mut g = Grounds::new([-5_000, -5_000, 5_000, 5_000]);
    let [house, floor, room, door] = [
        "testworld:building",
        "eden:floor",
        "eden:room",
        "testworld:door",
    ]
    .map(|k| g.kind(k));
    let ground = Ref::Node(g.ground);
    let row = |x: i64, half: i64| {
        let row = [x, 0, half, 100, 0, 0, 2_000, 0, 0].map(mm);
        vec![Value::Array(row.to_vec())]
    };
    // A wall from 3 to 5 m of the house's middle, and 3 to 4 m with the doorway in it.
    let (closed, open) = (row(4_000, 1_000), row(3_500, 500));
    // The house, whose floor and first room each have a row of their own, then `ops`.
    let build = |ops: Vec<Op>| {
        let (at, own) = (spot(0, None), numbers(&[&[1, 1]]));
        let wall = vec![(12, Value::Array(closed.clone()))];
        let mut all = vec![
            with(place(1, &house, ground, at), 0, wall),
            with(
                place(2, &floor, Ref::New(1), at),
                0,
                vec![(21, own.clone())],
            ),
            with(place(3, &room, Ref::New(2), at), 0, vec![(22, own)]),
            place(4, &room, Ref::New(2), at),
            place(5, &door, Ref::New(3), at),
        ];
        all.extend(ops);
        all
    };
    let beside = |node: u64, field: u64, first: &Value, second: Value| Op::Rows {
        node: Ref::New(node),
        field,
        rows: vec![Value::Array(vec![first.clone(), second])],
    };
    let id = |n: u64| Id::new(Scope([0; 16]), n).expect("an id").to_value();
    let firsts = [mm(0), id(0), id(1)];
    // What was not refused for reaching out, all of it at once.
    let mut missed = Vec::new();
    let mut out = |r: Result<Committed, Refused>, op: usize, words: &str, beside: &[Value]| {
        let says = r.map(|_| ()).map_err(|r| (r.op, r.name, r.detail));
        let refused = matches!(&says, Err((at, name, why))
            if *at == Some(op) && *name == "edit.outside-claim" && why.contains(words));
        if !refused {
            missed.push(format!(
                "{words}, operation {op}, beside {beside:?}: {says:?}"
            ));
        }
    };

    // A doorway, its middle half a metre from the edge.
    let doorway = |width: i64| Op::Doorway {
        name: 6,
        door: Ref::New(5),
        from: Ref::New(3),
        to: Ref::New(4),
        at: [4_500, 0],
        yaw: 0,
        width,
        height: 2_000,
        wall: Ref::New(1),
        closed: closed.clone(),
        open: open.clone(),
    };
    let laid = |width: i64, firsts: &[Value]| {
        let rows = firsts.iter().map(|first| beside(3, 22, first, mm(0)));
        build(std::iter::once(doorway(width)).chain(rows).collect())
    };
    let words = "doorway 1 of name 3 reaches 1000 mm over";
    for first in firsts.chunks(1) {
        out(g.help(laid(3_000, first)), 6, words, first);
    }
    out(g.help(laid(3_000, &firsts)), 8, words, &firsts);
    g.help(laid(900, &firsts)).expect("a doorway inside");

    // A stair along the edge, 4 m wide.
    let line = points(&[[0, 4_000], [3_000, 4_000]]);
    let stairs = || text("eden:stairs");
    let flight = |width: i64| {
        let row = [stairs(), mm(0), mm(width), mm(0), mm(3_000)];
        let row = row.into_iter().chain([line.clone()]);
        row.collect::<Vec<Value>>()
    };
    let link = |ends: [Ref; 2], row: Vec<Value>| Op::Link {
        name: 6,
        ty: Name::new("eden:stairs").expect("a name"),
        ends,
        owner: End::First,
        field: 21,
        row,
        door: None,
        bare: false,
    };
    let new = [Ref::New(2), Ref::New(3)];
    let stair = link(new, flight(4_000));
    let words = "stair 1 of name 2 reaches 1000 mm over";
    for one in firsts.chunks(1) {
        let first = &one[0];
        let mut ops = vec![stair.clone(), beside(2, 21, first, stairs())];
        out(g.help(build(ops.clone())), 6, words, one);
        // And with the row beside it taken out again.
        let hash = replica::edit::row_hash(&Value::Array(vec![first.clone(), stairs()]));
        let hash = Value::Bytes(hash.expect("a row's hash").to_vec());
        ops.push(Op::RowsOut {
            node: Ref::New(2),
            field: 21,
            rows: vec![Value::Array(vec![first.clone(), stairs(), hash])],
        });
        out(g.help(build(ops)), 7, words, one);
    }
    // Beside a link's row too short to be told from others, what rows make cannot be read.
    let ops = vec![link(new, vec![]), beside(2, 21, &mm(2), stairs())];
    out(g.help(build(ops)), 6, "cannot be read", &[]);

    // A row of changed cells begins as the row that it changes: the floor has one that begins with an id, and a stair
    // inside. The next edit changes that row's cells and lays the stair over the edge, beside another link's.
    let grid = |first: u8| {
        let mut bytes = vec![0; 256];
        bytes[0] = first;
        vec![id(0), stairs(), Value::Bytes(bytes)]
    };
    let rows = |node: Ref, rows: Vec<Value>| Op::Rows {
        node,
        field: 21,
        rows,
    };
    let ops = vec![
        rows(new[0], vec![Value::Array(grid(0))]),
        link(new, flight(900)),
    ];
    let built = g.help(build(ops)).expect("a stair inside");
    let there = [2, 3].map(|n| Ref::Node(built.names[&n]));
    let cells = replica::edit::cells::write(&grid(0), &grid(2)).expect("a cells row");
    let mut wide = vec![built.names[&6].to_value()];
    wide.extend(flight(4_000));
    let ops = vec![
        link(there, flight(900)),
        rows(there[0], vec![cells, Value::Array(wide)]),
    ];
    out(g.help(ops), 1, "reaches 1000 mm over", &firsts[1..2]);
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
fn what_a_tilted_thing_has_high_up_lies_in_a_helpers_area_where_the_tilt_puts_it() {
    const FAR: i64 = 3_000_000;
    let mut g = Grounds::new([FAR, -5_000, FAR + 10_000, 5_000]);
    let [house, floor, room] = ["testworld:building", "eden:floor", "eden:room"].map(|k| g.kind(k));
    let ground = Ref::Node(g.ground);
    // On its side, a quarter turn about z: what is `y` high in it lies `y` to the left of it.
    let side = Quat::new(759_250_125, 0, 0, 759_250_125).expect("a turn");
    let build = |own: Vec<(u64, Value)>, down: i64, up: i64, rooms: Vec<(u64, Value)>| {
        let mut on = spot((FAR + 5_000) * 1000, None);
        on.orientation = side;
        let [mut low, mut high] = [spot(0, None), spot(0, None)];
        (low.position.y, high.position.y) = (-down * 1000, up * 1000);
        vec![
            place(1, &house, ground, on),
            with(place(2, &floor, Ref::New(1), low), 0, own),
            with(place(3, &room, Ref::New(2), high), 0, rooms),
        ]
    };
    let deck = |y: i64| {
        let ring = points(&[[0, 0], [2_000, 0], [2_000, 2_000], [0, 2_000]]);
        vec![(14, Value::Array(vec![Value::Array(vec![mm(y), ring])]))]
    };
    g.help(build(deck(4_000), 0, 0, vec![]))
        .expect("low enough");
    let r = g.help(build(deck(7_000), 0, 0, vec![]));
    stays_inside(r, 1, "floor 0 of name 2 reaches 2000 mm over");
    let stair = |to: i64| {
        let line = points(&[[0, 0], [3_000, 0]]);
        let row = [mm(0), text("eden:stairs"), mm(0), mm(900), mm(0), mm(to)];
        let row = row.into_iter().chain([line]).collect();
        vec![(21, Value::Array(vec![Value::Array(row)]))]
    };
    let r = g.help(build(stair(7_000), 0, 0, vec![]));
    stays_inside(r, 1, "stair 0 of name 2 reaches 2000 mm over");
    let gate = numbers(&[&[0, 0, 0, 0, 0, 900, 2_100]]);
    // A room 4 m high in it, whose doorway is read 8 m high: from the thing its floor is of.
    let r = g.help(build(vec![], 4_000, 8_000, vec![(22, gate)]));
    stays_inside(r, 2, "doorway 0 of name 3 reaches 3000 mm over");
}

/// #11569: a ground's own colours are taken on the open ground and on a thing with an outline that lies on it, placed so
/// or set later. A room has an outline too, in its own frame and on no ground: refused, placed or set.
#[test]
fn a_grounds_colours_lie_on_the_ground_and_never_on_a_room() {
    use replica::mood::{F_GROUND_COLOURS, MALFORMED};
    // The helper's area lies clear of the ground's own point, (0, 0), and of what is placed here.
    let mut g = Grounds::new([90_000, 90_000, 91_000, 91_000]);
    let [house, floor, room, thing] = [
        "testworld:building",
        "eden:floor",
        "eden:room",
        "testworld:box",
    ]
    .map(|k| g.kind(k));
    let (lead, ground) = (g.lead, Ref::Node(g.ground));
    let row = |rgb: u64| Value::Array(vec![text("ground:base"), Value::Uint(rgb)]);
    let red = || (F_GROUND_COLOURS, Value::Array(vec![row(0x9c_3b22)]));
    let outline = || {
        (
            11,
            points(&[[0, 0], [2_000, 0], [2_000, 2_000], [0, 2_000]]),
        )
    };
    let set = |node: Id| Op::Set {
        node: Ref::Node(node),
        field: F_GROUND_COLOURS,
        to: red().1,
    };
    let at = || spot(50_000_000, None);
    let house_with = |own: Vec<(u64, Value)>| {
        vec![
            place(1, &house, ground, at()),
            place(2, &floor, Ref::New(1), spot(0, None)),
            with(place(3, &room, Ref::New(2), spot(0, None)), 0, own),
        ]
    };
    let area = |own| vec![with(place(1, &thing, ground, at()), 0, own)];
    let refused = |r: Result<Committed, Refused>, op: usize| {
        let r = r.map(|_| ()).expect_err("refused");
        assert_eq!((r.op, r.name), (Some(op), MALFORMED), "{r:?}");
        assert!(r.detail.contains("lies on it"), "{}", r.detail);
    };
    refused(g.edit(lead, None, house_with(vec![outline(), red()])), 2);
    let built = g.edit(lead, None, house_with(vec![outline()]));
    let in_house = built.expect("a house with a room").names[&3];
    refused(g.edit(lead, None, vec![set(in_house)]), 0);
    refused(g.edit(lead, None, area(vec![red()])), 0);

    let laid = g.edit(lead, None, area(vec![outline(), red()]));
    laid.expect("placed with its colours");
    let laid = g.edit(lead, None, area(vec![outline()]));
    let later = laid.expect("an area").names[&1];
    for node in [later, g.ground] {
        g.edit(lead, None, vec![set(node)]).expect("set on it");
    }
}

/// A course (field 80) there and back through `stations` (mm, [x, z]), with a heading (millidegrees) at each when `yaws`
/// has them.
fn course_of(stations: &[[i64; 2]], yaws: &[i64]) -> replica::schedule::course::Course {
    use replica::schedule::course::{Course, Going, Shape, Station, Way};
    let station = |[x, z]: &[i64; 2]| Station {
        at: Vec3::new(x.saturating_mul(1_000), 0, z.saturating_mul(1_000)),
        dwell: 1_000_000,
    };
    let way = |yaw: &i64| Way {
        yaw: *yaw,
        pace: 1_000_000,
    };
    Course {
        stations: stations.iter().map(station).collect(),
        shape: Shape::ThereAndBack,
        speed: 1_000_000,
        t0: 0,
        within: 1_000_000_000,
        going: Going {
            ways: yaws.iter().map(way).collect(),
            clock: None,
        },
    }
}

#[test]
fn a_helper_furnishes_what_its_area_holds_and_the_lead_takes_anything_away() {
    const FAR: i64 = 3_000_000;
    let mut g = Grounds::new([FAR, -5_000, FAR + 10_000, 5_000]);
    let (thing, ground) = (g.kind("testworld:box"), Ref::Node(g.ground));
    // A box `half` each way about its spot, `x` mm along in what it is in.
    let built = |name: u64, on: Ref, x: i64, half: i64| {
        let boxes = numbers(&[&[0, 0, half, half, 0, 0, 1_000, 0, 0]]);
        with(
            place(name, &thing, on, spot(x * 1000, None)),
            0,
            vec![(12, boxes)],
        )
    };
    let mut wrong = Vec::new();
    // The lead's houses: one all inside the area, one 100 mm over its edge, one 101 mm, and a hall far over, with a
    // table in it that is inside.
    let mut house = |x: i64, half: i64| {
        let lay = built(1, ground, FAR + x, half);
        // One that stands in the area is laid under it.
        let under = (0..=10_000).contains(&x).then_some("c:house");
        g.edit(g.lead, under, vec![lay]).expect("a house").names[&1]
    };
    let [held, edge, over] =
        [(5_000, 4_000), (9_000, 1_100), (9_000, 1_101)].map(|(x, h)| house(x, h));
    let hall = house(14_000, 9_000);
    let lay = vec![built(1, Ref::Node(hall), -8_000, 500)];
    let table = g.edit(g.lead, Some("c:house"), lay).expect("a table").names[&1];
    for (what, on, x, fits) in [
        ("in a house it holds", held, 1_000, true),
        ("in one at its edge", edge, 0, true),
        ("in one over its edge", over, 0, false),
        ("in the hall", hall, -8_000, false),
        ("on a table in the hall", table, 0, false),
    ] {
        match g.help(vec![built(1, Ref::Node(on), x, 100)]) {
            Ok(_) if fits => {}
            Err(r)
                if !fits
                    && r.name == "edit.outside-claim"
                    && r.detail.contains("not all inside") =>
            {
                assert_eq!(r.op, Some(0), "{what}: {r:?}");
            }
            r => wrong.push(format!("{what}: {:?}", r.map(|_| ()))),
        }
    }
    // What it puts there in one edit is its own; and so is what stands on that, or in it.
    let own = |on: Ref| {
        let shelf = built(2, on, 100, 200);
        vec![shelf, built(3, Ref::New(2), 0, 50)]
    };
    g.help(own(Ref::Node(held))).expect("a shelf and a cup");
    let mut new = own(Ref::New(1));
    new.insert(0, built(1, ground, FAR + 2_000, 1_000));
    g.help(new).expect("a hut of its own, furnished");
    match g.help(own(Ref::Node(hall))) {
        Err(r) if r.name == "edit.outside-claim" => {}
        r => wrong.push(format!("a shelf in the hall: {:?}", r.map(|_| ()))),
    }
    // What the lead put in the hall it may still paint and take away: that stands in its area.
    let paint = Op::Set {
        node: Ref::Node(table),
        field: 12,
        to: numbers(&[&[0, 0, 400, 400, 0, 0, 900, 0, 0]]),
    };
    g.help(vec![paint]).expect("the table, smaller");

    // The lead takes the hall away, naming no area: it stands outside, whatever is in it. A helper cannot.
    let gone = |id: Id| {
        vec![Op::Remove {
            node: Ref::Node(id),
        }]
    };
    let r = g
        .help(gone(hall))
        .map(|_| ())
        .expect_err("not the helper's");
    assert_eq!(r.name, "edit.outside-claim", "{r:?}");
    let lead = g.lead;
    if let Err(r) = g.edit(lead, None, gone(hall)) {
        wrong.push(format!("the hall, by the lead: {r:?}"));
    }
    // One that stands in the area it takes away under it, though something in it stands outside.
    let lay = vec![built(1, Ref::Node(over), 2_000, 100)];
    g.edit(lead, None, lay).expect("a step outside");
    let r = g
        .edit(lead, None, gone(over))
        .map(|_| ())
        .expect_err("in the area");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    let r = g
        .help(gone(over))
        .map(|_| ())
        .expect_err("the step is outside");
    assert_eq!(r.name, "edit.outside-claim", "{r:?}");
    if let Err(r) = g.edit(lead, Some("c:house"), gone(over)) {
        wrong.push(format!("a house with a step outside: {r:?}"));
    }
    // And what crosses the edge itself: a path laid before there was an area.
    let areas = |g: &mut Grounds, some: bool| {
        let area = [FAR, -5_000, FAR + 10_000, 5_000];
        let row = helpers_row("c:house", "part:house", area, helper_id(7));
        g.areas(if some { vec![row] } else { vec![] });
    };
    areas(&mut g, false);
    let path = road(
        1,
        &thing,
        ground,
        &[[FAR - 9_000, 0], [FAR + 9_000, 0]],
        2_000,
    );
    let path = g.edit(lead, None, vec![path]).expect("a path").names[&1];
    areas(&mut g, true);
    let r = g
        .edit(lead, None, gone(path))
        .map(|_| ())
        .expect_err("in the area too");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    let r = g
        .help(gone(path))
        .map(|_| ())
        .expect_err("it goes on outside");
    assert_eq!(r.name, "edit.outside-claim", "{r:?}");
    if let Err(r) = g.edit(lead, Some("c:house"), gone(path)) {
        wrong.push(format!("a path across the edge: {r:?}"));
    }
    // A thing all outside is not taken away under the area.
    let far = g.edit(lead, None, vec![built(1, ground, FAR - 9_000, 500)]);
    let far = far.expect("a box far off").names[&1];
    let r = g
        .edit(lead, Some("c:house"), gone(far))
        .map(|_| ())
        .expect_err("outside");
    assert_eq!(r.name, "edit.outside-claim", "{r:?}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_thing_a_helper_sends_on_a_course_stays_in_its_area_all_the_way() {
    use replica::schedule::calls::{Call, Calls, F_CALLS};
    use replica::schedule::{F_COURSE, F_SEAT_COURSES, F_STEER, course::pose_at};
    const FAR: i64 = 3_000_000;
    let mut g = Grounds::new([FAR, -5_000, FAR + 10_000, 5_000]);
    let (thing, house, ground) = (
        g.kind("testworld:box"),
        g.kind("testworld:building"),
        Ref::Node(g.ground),
    );
    // Every case is asked before the test says which of them went wrong.
    let mut wrong: Vec<String> = Vec::new();
    let mut refused =
        |what: &str, r: Result<Committed, Refused>, op: usize, words: &str| match r.map(|_| ()) {
            Err(r) if (r.op, r.name) == (Some(op), "edit.outside-claim") => {
                if !r.detail.contains(words) {
                    wrong.push(format!("{what}: not \"{words}\" but {}", r.detail));
                }
            }
            r => wrong.push(format!("{what}: {r:?}")),
        };
    let on = |stations: &[[i64; 2]], yaws: &[i64]| course_of(stations, yaws).to_value();
    let along = |from: i64, to: i64| on(&[[FAR + from, 0], [FAR + to, 0]], &[]);
    let boxes = |hx: i64, hz: i64| numbers(&[&[0, 0, hx, hz, 0, 0, 1_000, 0, 0]]);
    let set = |node: Id, field: u64, to: Value| Op::Set {
        node: Ref::Node(node),
        field,
        to,
    };
    let at = |x: i64| spot((FAR + x) * 1_000, None);
    let cart = |x: i64, own: Vec<(u64, Value)>| {
        let own = std::iter::once((12, boxes(500, 500))).chain(own).collect();
        with(place(1, &thing, ground, at(x)), 0, own)
    };

    // A cart of a metre a side goes up and down inside, and as far past the edge as any piece may stand.
    let mine = g.help(vec![cart(5_000, vec![])]).expect("a cart").names[&1];
    for to in [9_000, 9_600] {
        g.help(vec![set(mine, F_COURSE, along(1_000, to))])
            .expect("a course inside");
    }
    let r = g.help(vec![set(mine, F_COURSE, along(1_000, 9_700))]);
    refused("a little over", r, 0, "course 0 of 77:");
    let r = g.help(vec![set(mine, F_COURSE, along(5_000, 40_000))]);
    refused("far out", r, 0, "reaches 30500 mm over");
    let r = g.help(vec![cart(5_000, vec![(F_COURSE, along(5_000, 40_000))])]);
    refused(
        "placed with it",
        r,
        0,
        "course 0 of name 1 reaches 30500 mm",
    );
    let across = on(&[[FAR + 5_000, 0], [FAR + 5_000, -9_000]], &[]);
    let r = g.help(vec![set(mine, F_COURSE, across)]);
    refused("across the other edge", r, 0, "reaches 4500 mm over");
    // Judged as the whole edit leaves it: a box too wide for the way there is refused, whichever is written first.
    let both = [
        set(mine, F_COURSE, along(1_000, 9_000)),
        set(mine, 12, boxes(1_500, 500)),
    ];
    let r = g.help(both.to_vec());
    refused("wider", r, 1, "reaches 500 mm over");
    let r = g.help(both.iter().rev().cloned().collect());
    refused("wider, the other way round", r, 1, "reaches 500 mm over");
    g.help(vec![set(mine, F_COURSE, along(1_000, 9_000))])
        .expect("as it was");

    // What is on it goes along, also what is put there later.
    let load = |half: i64| {
        let own = vec![(12, boxes(half, 200))];
        vec![with(
            place(1, &thing, Ref::Node(mine), spot(0, None)),
            0,
            own,
        )]
    };
    let board = g.help(load(900)).expect("a load").names[&1];
    let r = g.help(load(3_000));
    refused(
        "a load that reaches out on the way",
        r,
        0,
        "reaches 2000 mm over",
    );
    let r = g.help(vec![set(board, 12, boxes(3_000, 200))]);
    refused("a load made larger", r, 0, "reaches 2000 mm over");
    let r = g.help(vec![set(mine, F_COURSE, along(1_000, 9_600))]);
    refused(
        "sent where its load does not fit",
        r,
        0,
        "reaches 500 mm over",
    );
    // And what goes on a course of its own on one that goes: both ways together.
    let r = g.help(vec![set(board, F_COURSE, on(&[[0, 0], [2_000, 0]], &[]))]);
    refused("a course on a course", r, 0, "reaches 1900 mm over");
    g.help(vec![set(board, F_COURSE, on(&[[0, 0], [0, 2_000]], &[]))])
        .expect("across it");

    // A course is in the frame of what the thing is in: a house turned round has it the other way.
    let turned = |x: i64, to: i64| {
        let own = vec![
            (12, boxes(500, 500)),
            (F_COURSE, on(&[[0, 0], [to, 0]], &[])),
        ];
        vec![
            with(place(1, &house, ground, at(x)), 180_000, vec![]),
            with(place(2, &thing, Ref::New(1), spot(0, None)), 0, own),
        ]
    };
    let r = g.help(turned(8_000, -5_000));
    refused(
        "in a turned house",
        r,
        1,
        "course 0 of name 2 reaches 3500 mm",
    );
    let home = g.help(turned(8_000, 5_000)).expect("the other way").names[&1];
    let shift = Op::Move {
        node: Ref::Node(home),
        at: Spot {
            orientation: Quat::from_yaw_mdeg(180_000).expect("a turn"),
            ..at(4_000)
        },
    };
    refused(
        "moved with its house",
        g.help(vec![shift]),
        0,
        "reaches 1500 mm over",
    );

    // One that turns on its way takes the room it needs all round.
    let ways = |z: i64, yaws: &[i64]| on(&[[FAR + 4_000, z], [FAR + 6_000, z]], yaws);
    let long = |z: i64, own: Vec<(u64, Value)>| {
        let mut op = place(1, &thing, ground, at(4_000));
        if let Op::Place { at, .. } = &mut op {
            at.position.z = z * 1_000;
        }
        vec![with(op, 0, [vec![(12, boxes(2_000, 100))], own].concat())]
    };
    g.help(long(4_000, vec![(F_COURSE, ways(4_000, &[]))]))
        .expect("along the edge, never turned");
    let r = g.help(long(4_000, vec![(F_COURSE, ways(4_000, &[0, 90_000]))]));
    refused(
        "turned at the edge",
        r,
        0,
        "course 0 of name 1 reaches 1003 mm",
    );
    let turns = g
        .help(long(0, vec![(F_COURSE, ways(0, &[0, 90_000]))]))
        .expect("turned in the middle")
        .names[&1];

    // It stands upright as it turns, so of one laid on its side nobody knows from here how wide it is then.
    let mut lying = long(0, vec![(F_COURSE, ways(0, &[0, 90_000]))]);
    if let Some(Op::Place { at, .. }) = lying.first_mut() {
        at.orientation = Quat::new(759_250_125, 0, 0, 759_250_125).expect("a turn");
    }
    refused("on its side, turned", g.help(lying), 0, "cannot be read");

    // Where the world has each of those it took, at any time, is inside.
    for (id, [hx, hz]) in [(mine, [500, 500]), (turns, [2_000, 100])] {
        let tree = g.w.live.tree();
        let n = tree.node(tree.handle(id).expect("it stands")).expect("it");
        let stood = n.place().map(|p| (p.position, p.orientation));
        let mut seen = BTreeSet::new();
        for k in 0..400 {
            let (p, q) = pose_at(n.fields(), stood.expect("its place"), k * 100_000);
            seen.insert(p.x);
            for [x, z] in [[hx, hz], [-hx, hz], [hx, -hz], [-hx, -hz]] {
                let c = q
                    .rotate(Vec3::new(x * 1_000, 0, z * 1_000))
                    .expect("turned");
                let c = [p.x + c.x - FAR * 1_000, p.z + c.z];
                assert!((-100_000..=10_100_000).contains(&c[0]), "{c:?} at {k}");
                assert!((-5_100_000..=5_100_000).contains(&c[1]), "{c:?} at {k}");
            }
        }
        assert!(seen.len() > 20, "it goes");
    }

    // What the world writes of one under way is the world's: who drives it and where to, where its seats
    // run, and the stops it makes. That it does none of it anybody may say.
    let mut order = BTreeMap::from([(1, mine.to_value()), (6, Value::Uint(0))]);
    order.insert(
        5,
        Value::Array([FAR + 40_000, 0].map(|v| mm(v * 1_000)).to_vec()),
    );
    let order = Value::Map(order);
    let stop = |station: usize| Call {
        station,
        stop: home,
    };
    let calls = Calls {
        calls: vec![stop(0), stop(1)],
        next: Some(1),
        ..Calls::default()
    };
    let calls = calls.to_value();
    let seats = Value::Map(BTreeMap::from([(1, along(0, 1_000))]));
    for (field, to) in [
        (F_STEER, &order),
        (F_SEAT_COURSES, &seats),
        (F_CALLS, &calls),
    ] {
        let r = g.help(vec![set(mine, field, to.clone())]);
        refused("the world's own", r, 0, "is the world's own");
        let r = g.help(vec![cart(5_000, vec![(field, to.clone())])]);
        refused("the world's own, placed", r, 0, "is the world's own");
        g.help(vec![set(mine, field, Value::Map(BTreeMap::new()))])
            .expect("none");
    }

    // The lead is not bound; and what the lead's thing did before is let be, but no more than that.
    let ferry = vec![(F_COURSE, along(5_000, 40_000)), (F_STEER, order.clone())];
    let ferry = g
        .edit(g.lead, Some("c:house"), vec![cart(5_000, ferry)])
        .expect("the lead's ferry")
        .names[&1];
    g.help(vec![set(ferry, FIELD, mm(3))]).expect("painted");
    g.help(vec![set(ferry, F_COURSE, along(5_000, 40_000))])
        .expect("the same course");
    g.help(vec![set(ferry, F_STEER, order)])
        .expect("the same order");
    let r = g.help(vec![set(ferry, F_COURSE, along(5_000, 41_000))]);
    refused("farther than it went", r, 0, "reaches 31500 mm over");
    g.help(vec![set(ferry, F_COURSE, along(2_000, 8_000))])
        .expect("kept inside");

    // What is no course is not known to stay inside, and numbers of any size are answered.
    let r = g.help(vec![set(mine, F_COURSE, mm(1))]);
    refused("no course", r, 0, "cannot be read");
    for v in [i64::MAX, i64::MIN] {
        let r = g.help(vec![set(mine, F_COURSE, on(&[[FAR, 0], [v, v]], &[]))]);
        refused("any size", r, 0, "claim c:house");
        let r = g.help(vec![set(mine, F_COURSE, on(&[[FAR, 0], [v, v]], &[0, 1]))]);
        refused("any size, turned", r, 0, "claim c:house");
    }
    g.help(vec![set(mine, F_COURSE, Value::Map(BTreeMap::new()))])
        .expect("none any more");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a3962_a_shape_is_judged_by_its_outline_and_line_not_its_origin() {
    use replica::edit::claims::{F_CLAIMS, judge_effects};
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let helper = Id::new(Scope([0xc0; 16]), (1 << 44) + 7).expect("an id");
    let as_helper = Actor::Creator(helper);
    // Before any claim, the lead lays a road at the ground's origin, x 120..180 mm along z 30 mm.
    let v = w.live.version();
    let lead = w
        .edit(
            w.creator(),
            v,
            vec![road(
                1,
                &room,
                Ref::Node(w.root),
                &[[120, 30], [180, 30]],
                4,
            )],
        )
        .expect("the lead's road");
    let built = lead.names[&1];
    // The lead's yard (x 100..200, z -10..10 mm) and the helper's house (x 100..200, z 20..40 mm): neither holds the
    // origin, where every shape stands.
    let yard = claim_row("c:yard", "part:yard", [100, -10, 200, 10]);
    let mut house = match claim_row("c:house", "part:house", [100, 20, 200, 40]) {
        Value::Array(r) => r,
        _ => unreachable!(),
    };
    house.push(text(&format!(
        "helper:h{}-{}",
        replica::encode::to_hex(&helper.scope().0),
        helper.counter()
    )));
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![set_root(
            w.root,
            F_CLAIMS,
            Value::Array(vec![yard, Value::Array(house)]),
        )],
    )
    .expect("claimed");
    let v = w.live.version();
    // A road across the yard, under no claim: its middle point is inside, so it is refused.
    let r = w
        .edit(
            w.creator(),
            v,
            vec![road(
                1,
                &room,
                Ref::Node(w.root),
                &[[50, 0], [150, 0], [250, 0]],
                4,
            )],
        )
        .expect_err("across the yard");
    assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    // The helper's road inside its own claim is built; one that leaves it is not.
    w.edit_under(
        as_helper,
        v,
        vec![road(
            1,
            &room,
            Ref::Node(w.root),
            &[[110, 25], [190, 25]],
            4,
        )],
        Some("c:house"),
    )
    .expect("the helper's road inside its claim");
    let v = w.live.version();
    let r = w
        .edit_under(
            as_helper,
            v,
            vec![road(
                1,
                &room,
                Ref::Node(w.root),
                &[[150, 30], [250, 30]],
                4,
            )],
            Some("c:house"),
        )
        .expect_err("out of its claim");
    assert_eq!((r.op, r.name), (Some(0), "edit.outside-claim"), "{r:?}");
    // The lead's road now lies in the house claim: the lead may not move, remove or reshape it under no claim.
    for op in [
        Op::Move {
            node: Ref::Node(built),
            at: spot(5_000, None),
        },
        Op::Remove {
            node: Ref::Node(built),
        },
        Op::Set {
            node: Ref::Node(built),
            field: 16,
            to: points(&[[120, 30], [170, 30]]),
        },
    ] {
        let r = w.edit(w.creator(), v, vec![op]).expect_err("in the house");
        assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    }
    // An undo or redo that lays it again is refused too.
    let r = judge_effects(&w.live, &lead.part.effects).expect_err("in the house");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    // The helper moves it 10 mm along, inside; 60 mm takes its far end out (x 180..240 mm); then removes it.
    w.edit_under(
        as_helper,
        v,
        vec![Op::Move {
            node: Ref::Node(built),
            at: spot(10_000, None),
        }],
        Some("c:house"),
    )
    .expect("moved inside");
    let v = w.live.version();
    let r = w
        .edit_under(
            as_helper,
            v,
            vec![Op::Move {
                node: Ref::Node(built),
                at: spot(60_000, None),
            }],
            Some("c:house"),
        )
        .expect_err("moved out");
    assert_eq!((r.op, r.name), (Some(0), "edit.outside-claim"), "{r:?}");
    w.edit_under(
        as_helper,
        v,
        vec![Op::Remove {
            node: Ref::Node(built),
        }],
        Some("c:house"),
    )
    .expect("the helper removes it");
    w.close();
}

#[test]
fn a3728_a_link_is_judged_at_both_ends_and_its_door() {
    use replica::edit::claims::{F_CLAIMS, judge_effects};
    use replica::world_model::End;
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let helper = Id::new(Scope([0xc0; 16]), (1 << 44) + 9).expect("an id");
    let link = |name: u64, ends: [Id; 2], owner: End, door: Option<Id>| Op::Link {
        name,
        ty: Name::new("eden:stairs").expect("a name"),
        ends: ends.map(Ref::Node),
        owner,
        field: 21,
        row: vec![Value::Uint(1)],
        door: door.map(Ref::Node),
        bare: false,
    };
    // Two rooms at x 3 and 7 mm (inside the claim to come), two at x 30 and 40 mm (outside it), and a link the lead
    // makes from the first, before any claim: what an undo of it, or a redo, would write.
    let v = w.live.version();
    let built = w
        .edit(
            w.creator(),
            v,
            vec![
                place(1, &room, Ref::Node(w.root), spot(3_000, None)),
                place(2, &room, Ref::Node(w.root), spot(7_000, None)),
                place(3, &room, Ref::Node(w.root), spot(30_000, None)),
                place(4, &room, Ref::Node(w.root), spot(40_000, None)),
                place(5, &room, Ref::Node(w.root), spot(50_000, None)),
            ],
        )
        .expect("built");
    let [a, b, c, d, e] = [1, 2, 3, 4, 5].map(|n| built.names[&n]);
    let v = w.live.version();
    let lead = w
        .edit(w.creator(), v, vec![link(1, [a, c], End::First, None)])
        .expect("the lead's link, before the claim");
    let v = w.live.version();
    let far = w
        .edit(w.creator(), v, vec![link(1, [d, b], End::First, None)])
        .expect("the lead's link owned outside the claim to come, before it");
    let mut row = match claim_row("c:house", "part:house", [0, -10, 10, 10]) {
        Value::Array(r) => r,
        _ => unreachable!(),
    };
    row.push(text(&format!(
        "helper:h{}-{}",
        replica::encode::to_hex(&helper.scope().0),
        helper.counter()
    )));
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![set_root(
            w.root,
            F_CLAIMS,
            Value::Array(vec![Value::Array(row)]),
        )],
    )
    .expect("claimed with a helper");
    let v = w.live.version();
    let log = w.log_hash();
    // Under no claim: a link owned inside the claim, whose far end is inside it, or whose door is inside it, is
    // refused; one outside it is not.
    let r = w
        .edit(w.creator(), v, vec![link(1, [a, c], End::First, None)])
        .expect_err("owned inside the claim");
    assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    let r = w
        .edit(w.creator(), v, vec![link(1, [c, a], End::Second, None)])
        .expect_err("owned by its second end, inside the claim");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    let r = w
        .edit(w.creator(), v, vec![link(1, [c, a], End::First, None)])
        .expect_err("owned outside the claim, its far end inside it");
    assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    let r = w
        .edit(w.creator(), v, vec![link(1, [c, d], End::First, Some(b))])
        .expect_err("its door inside the claim");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    // Under the claim, by its helper: a link owned outside it, or with its door outside it, is refused.
    let as_helper = Actor::Creator(helper);
    let r = w
        .edit_under(
            as_helper,
            v,
            vec![link(1, [c, a], End::First, None)],
            Some("c:house"),
        )
        .expect_err("owned outside the claim");
    assert_eq!((r.op, r.name), (Some(0), "edit.outside-claim"), "{r:?}");
    let r = w
        .edit_under(
            as_helper,
            v,
            vec![link(1, [a, c], End::First, None)],
            Some("c:house"),
        )
        .expect_err("owned inside the claim, its far end outside it");
    assert_eq!((r.op, r.name), (Some(0), "edit.outside-claim"), "{r:?}");
    let r = w
        .edit_under(
            as_helper,
            v,
            vec![link(1, [a, b], End::First, Some(e))],
            Some("c:house"),
        )
        .expect_err("its door outside the claim");
    assert_eq!(r.name, "edit.outside-claim", "{r:?}");
    // A doorway link, or a link with a door, owned by its second end is refused: its row is read at its first end.
    let doorway = Op::Link {
        name: 1,
        ty: Name::new("eden:doorway").expect("a name"),
        ends: [c, d].map(Ref::Node),
        owner: End::Second,
        field: 22,
        row: vec![Value::Uint(1)],
        door: None,
        bare: false,
    };
    let r = w
        .edit(w.creator(), v, vec![doorway])
        .expect_err("a doorway owned by its second end");
    assert_eq!((r.op, r.name), (Some(0), "edit.link"), "{r:?}");
    let r = w
        .edit(w.creator(), v, vec![link(1, [c, d], End::Second, Some(e))])
        .expect_err("a link with a door, owned by its second end");
    assert_eq!((r.op, r.name), (Some(0), "edit.link"), "{r:?}");
    // A doorway link owned by its first end still writes a row of at least 5 values to field 22, where it is read.
    let first = |field: u64, row: Vec<Value>| Op::Link {
        name: 1,
        ty: Name::new("eden:doorway").expect("a name"),
        ends: [c, d].map(Ref::Node),
        owner: End::First,
        field,
        row,
        door: None,
        bare: false,
    };
    let r = w
        .edit(w.creator(), v, vec![first(21, vec![Value::Uint(1); 6])])
        .expect_err("a doorway's row in another field");
    assert_eq!((r.op, r.name), (Some(0), "edit.link"), "{r:?}");
    let r = w
        .edit(w.creator(), v, vec![first(22, vec![Value::Uint(1)])])
        .expect_err("a doorway's row too short to read");
    assert_eq!((r.op, r.name), (Some(0), "edit.link"), "{r:?}");
    assert_eq!(w.log_hash(), log, "refusals write nothing");
    // The lead links outside every claim, and the helper inside its own.
    w.edit(w.creator(), v, vec![link(1, [c, d], End::First, Some(e))])
        .expect("outside every claim");
    let v = w.live.version();
    w.edit_under(
        as_helper,
        v,
        vec![link(1, [a, b], End::First, None)],
        Some("c:house"),
    )
    .expect("the helper links inside its claim");
    // The lead's link written again (a redo) now lands inside the claim: refused, as an undo's would be.
    let r = judge_effects(&w.live, &lead.part.effects).expect_err("inside a claim");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    // So is one owned outside it whose far end is inside it.
    let r = judge_effects(&w.live, &far.part.effects).expect_err("its far end inside a claim");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    w.close();
}

#[test]
fn a3728_a_rows_edit_is_judged_as_a_set_of_its_field() {
    use replica::edit::claims::F_CLAIMS;
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let pair = |k: u64| Value::Array(vec![Value::Uint(k), Value::Uint(0)]);
    // A room at x 5 mm with a field of rows, then a claim over it.
    let v = w.live.version();
    let built = w
        .edit(
            w.creator(),
            v,
            vec![place(1, &room, Ref::Node(w.root), spot(5_000, None))],
        )
        .expect("built");
    let inside = built.names[&1];
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(inside),
            field: 90,
            to: Value::Array(vec![pair(1)]),
        }],
    )
    .expect("a field of rows");
    let v = w.live.version();
    let claims = Value::Array(vec![claim_row("c:house", "part:house", [0, -10, 10, 10])]);
    w.edit(w.creator(), v, vec![set_root(w.root, F_CLAIMS, claims)])
        .expect("claimed");
    let v = w.live.version();
    let log = w.log_hash();
    // Rows into a node inside the claim, under no claim: refused as its set would be.
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(inside),
                field: 90,
                rows: vec![pair(2)],
            }],
        )
        .expect_err("inside a claim");
    assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    // Rows into the claim list: what they would make is read as claims, so an overlap is refused by name.
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(w.root),
                field: F_CLAIMS,
                rows: vec![claim_row("c:yard", "part:yard", [5, -10, 20, 10])],
            }],
        )
        .expect_err("an overlapping claim");
    assert_eq!((r.op, r.name), (Some(0), "edit.claim-malformed"), "{r:?}");
    // Under the claim, rows into the world's own fields are the lead's.
    let r = w
        .edit_under(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(w.root),
                field: F_CLAIMS,
                rows: vec![claim_row("c:yard", "part:yard", [20, -10, 30, 10])],
            }],
            Some("c:house"),
        )
        .expect_err("the root under a claim");
    assert_eq!(r.name, "edit.outside-claim", "{r:?}");
    assert_eq!(w.log_hash(), log, "refusals write nothing");
    // A well-formed claim added as a row commits.
    w.edit(
        w.creator(),
        v,
        vec![Op::Rows {
            node: Ref::Node(w.root),
            field: F_CLAIMS,
            rows: vec![claim_row("c:yard", "part:yard", [20, -10, 30, 10])],
        }],
    )
    .expect("a second claim, as a row");
    w.close();
}

/// A link's row never goes into the world's own lists: not into its claims, plans or zones, whoever sends it, from either
/// end.
#[test]
fn a_links_row_never_goes_into_the_worlds_claims_plans_or_zones() {
    use replica::edit::claims::{F_CLAIMS, F_DISTRICTS, F_ZONES, live};
    use replica::world_model::End;
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let v = w.live.version();
    let built = w
        .edit(
            w.creator(),
            v,
            vec![
                place(1, &room, Ref::Node(w.root), spot(5_000, None)),
                place(2, &room, Ref::Node(w.root), spot(50_000, None)),
            ],
        )
        .expect("built");
    let (inside, outside) = (built.names[&1], built.names[&2]);
    let root = w.root;
    let link = |field: u64, first: bool, to: Id| Op::Link {
        name: 9,
        ty: Name::new("eden:follows").unwrap(),
        ends: match first {
            true => [Ref::Node(root), Ref::Node(to)],
            false => [Ref::Node(to), Ref::Node(root)],
        },
        owner: if first { End::First } else { End::Second },
        field,
        row: vec![Value::Uint(1)],
        door: None,
        bare: false,
    };
    // From either end, under a claim and under none.
    for (area, under, to) in [
        ([4, -10, 10, 10], None, outside),
        ([-10, -10, 10, 10], Some("c:house"), inside),
    ] {
        let claims = Value::Array(vec![claim_row("c:house", "part:house", area)]);
        let v = w.live.version();
        w.edit(w.creator(), v, vec![set_root(w.root, F_CLAIMS, claims)])
            .expect("claimed");
        for field in [F_CLAIMS, F_DISTRICTS, F_ZONES] {
            for first in [true, false] {
                let (v, log) = (w.live.version(), w.log_hash());
                let done = w.edit_under(w.creator(), v, vec![link(field, first, to)], under);
                let what = format!("field {field}, first {first}, under {under:?}");
                let Err(r) = done else {
                    panic!("{what}: written");
                };
                assert_eq!((r.op, r.name), (Some(0), "edit.link"), "{what}: {r:?}");
                assert_eq!(w.log_hash(), log, "refusals write nothing");
                assert_eq!(live(&w.live).len(), 1, "the claim stands");
            }
        }
    }
    w.close();
}

/// The world's own fields are the lead's, by a link's row as by a set, whichever list it is: a helper whose claim holds
/// the world's middle writes a link's row there only as a stair or a doorway, inside its area.
#[test]
fn a_helpers_link_writes_no_row_into_the_worlds_own_fields() {
    use replica::edit::claims::{F_CLAIMS, F_KIND_WORDS};
    use replica::world_model::End;
    use sim::ground::scene::F_DOORWAYS;
    use sim::links::F_STAIRS;
    let mut w = W::new();
    let room = kind(&w.header, "souls:room");
    let v = w.live.version();
    let built = w
        .edit(
            w.creator(),
            v,
            vec![
                place(1, &room, Ref::Node(w.root), spot(5_000, None)),
                set_root(
                    w.root,
                    F_CLAIMS,
                    Value::Array(vec![claim_row("c:house", "part:house", [-10, -10, 10, 10])]),
                ),
            ],
        )
        .expect("built and claimed");
    let (inside, root) = (built.names[&1], w.root);
    let link = |field: u64, first: bool, bare: bool| Op::Link {
        name: 9,
        ty: Name::new("eden:follows").unwrap(),
        ends: match first {
            true => [Ref::Node(root), Ref::Node(inside)],
            false => [Ref::Node(inside), Ref::Node(root)],
        },
        owner: if first { End::First } else { End::Second },
        field: if bare { 0 } else { field },
        row: match bare {
            true => Vec::new(),
            false => vec![Value::Uint(1)],
        },
        door: None,
        bare,
    };
    let own = [F_KIND_WORDS, 102, replica::sky::F_DAY_S, 130, 4_000];
    for field in own {
        for first in [true, false] {
            let (v, log) = (w.live.version(), w.log_hash());
            let what = format!("field {field}, first {first}");
            let ops = vec![link(field, first, false)];
            let done = w.edit_under(w.creator(), v, ops, Some("c:house"));
            let Err(r) = done else {
                panic!("{what}: written");
            };
            let says = (r.op, r.name);
            assert_eq!(says, (Some(0), "edit.outside-claim"), "{what}: {r:?}");
            assert_eq!(w.log_hash(), log, "refusals write nothing");
        }
    }
    // What a link may have there: nothing of a field, or a stair's or a doorway's row.
    for (what, op) in [
        ("bare", link(0, true, true)),
        ("a stair", link(F_STAIRS, true, false)),
        ("a doorway", link(F_DOORWAYS, true, false)),
    ] {
        let v = w.live.version();
        let done = w.edit_under(w.creator(), v, vec![op], Some("c:house"));
        done.unwrap_or_else(|r| panic!("{what}: {r:?}"));
    }
    // And the lead, under no claim and with none at the link's ends, as before.
    let elsewhere = vec![claim_row("c:house", "part:house", [20, 20, 30, 30])];
    let v = w.live.version();
    let claims = set_root(root, F_CLAIMS, Value::Array(elsewhere));
    w.edit(w.creator(), v, vec![claims]).expect("moved");
    let v = w.live.version();
    w.edit(w.creator(), v, vec![link(4_000, true, false)])
        .expect("the lead's");
    w.close();
}

#[test]
fn a1_a2_plans_and_claims_are_checked_before_they_are_recorded() {
    use replica::edit::claims::{F_CLAIMS, F_DISTRICTS};
    let mut w = W::new();
    let v = w.live.version();
    let plot = |id: &str, x: i64| {
        Value::Array(vec![
            text(id),
            mm(x),
            mm(0),
            mm(20_000),
            mm(15_000),
            mm(0),
            text("use:bakery"),
        ])
    };
    let road = Value::Array(vec![
        text("road:main"),
        mm(6_000),
        Value::Array(vec![mm(-50_000), mm(-20_000), mm(50_000), mm(-20_000)]),
    ]);
    let plan = |plots: Vec<Value>, chapters: Vec<Value>| {
        Value::Array(vec![Value::Array(vec![
            text("d:market"),
            text("title:market-quarter"),
            Value::Array(plots),
            Value::Array(vec![road.clone()]),
            Value::Array(chapters),
        ])])
    };
    let good = plan(
        vec![plot("p:a", 0), plot("p:b", 30_000)],
        vec![
            Value::Array(vec![text("p:a")]),
            Value::Array(vec![text("p:b")]),
        ],
    );
    w.edit(w.creator(), v, vec![set_root(w.root, F_DISTRICTS, good)])
        .expect("recorded");
    let v = w.live.version();
    for (bad, why) in [
        (
            plan(vec![plot("p:a", 0), plot("p:a", 30_000)], vec![]),
            "twice",
        ),
        (plan(vec![], vec![]), "no plots"),
        (
            plan(vec![plot("p:a", 0)], vec![Value::Array(vec![text("p:z")])]),
            "unknown",
        ),
    ] {
        let r = w
            .edit(w.creator(), v, vec![set_root(w.root, F_DISTRICTS, bad)])
            .expect_err("malformed");
        assert_eq!(r.name, "edit.district-malformed", "{r:?}");
        assert!(r.detail.contains(why), "{}", r.detail);
    }
    let overlap = Value::Array(vec![
        claim_row("c:1", "part:north", [0, 0, 10, 10]),
        claim_row("c:2", "part:south", [5, 5, 20, 20]),
    ]);
    let r = w
        .edit(w.creator(), v, vec![set_root(w.root, F_CLAIMS, overlap)])
        .expect_err("overlap");
    assert_eq!((r.op, r.name), (Some(0), "edit.claim-malformed"), "{r:?}");
    let nine = Value::Array(
        (0..9)
            .map(|i| claim_row(&format!("c:n{i}"), "part:p", [i * 10, 0, i * 10 + 5, 5]))
            .collect(),
    );
    let r = w
        .edit(w.creator(), v, vec![set_root(w.root, F_CLAIMS, nine)])
        .expect_err("nine");
    assert_eq!(r.name, "edit.claim-malformed");
    w.close();
}

/// #12248: a road's points stand in its own row; a plan that holds them as one list, as before, stays beside it.
#[test]
fn i12248_a_plan_with_two_roads_is_recorded_beside_one_from_before() {
    use replica::edit::claims::{F_DISTRICTS, ROAD_POINTS_MOST};
    let mut w = W::new();
    let plan = |id: &str, roads: Vec<Value>| {
        Value::Array(vec![
            text(id),
            text("title:market-quarter"),
            Value::Array(vec![Value::Array(vec![
                text("p:a"),
                mm(0),
                mm(0),
                mm(20_000),
                mm(15_000),
                mm(0),
            ])]),
            Value::Array(roads),
            Value::Array(vec![]),
        ])
    };
    let points = |n: usize| -> Vec<Value> { (0..n).map(|_| mm(-7_000)).collect() };
    let road = |id: &str, own: Vec<Value>| {
        let mut row = vec![text(id), mm(6_000)];
        row.extend(own);
        Value::Array(row)
    };
    let before = plan(
        "d:before",
        vec![road("road:main", vec![Value::Array(points(4))])],
    );
    let v = w.live.version();
    let old = Value::Array(vec![before.clone()]);
    w.edit(w.creator(), v, vec![set_root(w.root, F_DISTRICTS, old)])
        .expect("a plan from before");
    let new = plan(
        "d:new",
        vec![
            road("road:north", points(4)),
            road("road:east", points(ROAD_POINTS_MOST * 2)),
        ],
    );
    let both = Value::Array(vec![before.clone(), new]);
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![set_root(w.root, F_DISTRICTS, both.clone())],
    )
    .expect("a plan with two roads");
    let tree = w.live.tree();
    let held = tree
        .node(tree.root())
        .and_then(|n| n.fields().get(&F_DISTRICTS).cloned());
    assert_eq!(held, Some(both), "both plans, each as it was written");
    let v = w.live.version();
    for (own, why) in [
        (vec![], "at least two"),
        (points(2), "at least two"),
        (points(5), "at least two"),
        (points(ROAD_POINTS_MOST * 2 + 2), "over 64"),
        (vec![Value::Array(points(4)); 4], "whole number of mm"),
    ] {
        let plans = vec![before.clone(), plan("d:bad", vec![road("road:main", own)])];
        let bad = Value::Array(plans);
        let r = w
            .edit(w.creator(), v, vec![set_root(w.root, F_DISTRICTS, bad)])
            .expect_err("malformed");
        assert_eq!(r.name, "edit.district-malformed", "{r:?}");
        assert!(r.detail.contains(why), "{}", r.detail);
    }
    w.close();
}

#[test]
fn the_worlds_own_lists_are_checked_as_one_edit_makes_them_step_by_step() {
    use replica::edit::claims::{F_CLAIMS, F_ZONES};
    let mut w = W::new();
    let (lead, root) = (w.creator(), w.root);
    let area = |id: &str, x: i64| claim_row(id, "part:north", [x, 0, x + 10, 10]);
    let zone = |usage: &str| {
        let ring = Value::Array([0, 0, 10, 0, 10, 10].map(mm).to_vec());
        Value::Array(vec![text("zone:one"), text(usage), ring])
    };
    let rows = |field: u64, row: Value| Op::Rows {
        node: Ref::Node(root),
        field,
        rows: vec![row],
    };
    let list = |field: u64, rows: Vec<Value>| set_root(root, field, Value::Array(rows));
    let ask = |w: &mut W, ops: Vec<Op>| {
        let v = w.live.version();
        w.edit(lead, v, ops)
    };
    let held = |w: &W, field: u64| {
        let tree = w.live.tree();
        let n = tree.node(tree.root()).expect("the root");
        n.fields().get(&field).cloned()
    };
    ask(&mut w, vec![list(F_CLAIMS, vec![area("c:old", 0)])]).expect("an area");
    // One laid beside the list that the same edit has just set, not beside the old one: over an area of the new list it
    // is refused, and where only the old one lay it is taken.
    let set = || list(F_CLAIMS, vec![area("c:new", 100)]);
    let mut wrong = Vec::new();
    match ask(&mut w, vec![set(), rows(F_CLAIMS, area("c:over", 105))]).map(|_| ()) {
        Err(r) if (r.op, r.name) == (Some(1), "edit.claim-malformed") => {}
        r => wrong.push(format!("two areas that overlap: {r:?}")),
    }
    ask(&mut w, vec![list(F_CLAIMS, vec![area("c:old", 0)])]).expect("as it was");
    match ask(&mut w, vec![set(), rows(F_CLAIMS, area("c:there", 5))]).map(|_| ()) {
        Ok(()) => {
            let both = Value::Array(vec![area("c:new", 100), area("c:there", 5)]);
            assert_eq!(held(&w, F_CLAIMS), Some(both));
        }
        r => wrong.push(format!("where only an area of before lay: {r:?}")),
    }
    // Two rows, one after the other; and another of the world's lists, one name twice in it.
    let ops = ["c:a", "c:b"].map(|id| rows(F_CLAIMS, area(id, 300)));
    match ask(&mut w, ops.to_vec()).map(|_| ()) {
        Err(r) if (r.op, r.name) == (Some(1), "edit.claim-malformed") => {}
        r => wrong.push(format!("two that overlap, row by row: {r:?}")),
    }
    let twice = vec![
        list(F_ZONES, vec![zone("use:civic")]),
        rows(F_ZONES, zone("use:wild")),
    ];
    match ask(&mut w, twice).map(|_| ()) {
        Err(r) if (r.op, r.name) == (Some(1), "edit.zone-malformed") => {}
        r => wrong.push(format!("a zone named twice: {r:?}")),
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    w.close();
}

// --- #3700: owner and access marks, and land-use zones ---------------------------------------------------------------

#[test]
fn a1_a_private_mark_is_its_owners_alone_and_passes_down_to_what_is_inside() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    let mut w = W::new();
    let (room, cr, _) = w.furnish();
    let owner = Id::new(Scope([0x50; 16]), 7).expect("an id");
    let other = Id::new(Scope([0x50; 16]), 8).expect("an id");
    let entry =
        replica::rules::json::parse(r#"{"forms": {"open": {"who": "anyone"}}}"#).expect("JSON");
    let may = |w: &W, body: Id, node: Id| {
        sim::forms::may(
            w.live.tree(),
            &BTreeMap::new(),
            &|_| None,
            body,
            node,
            &entry,
            "open",
        )
    };
    // Unmarked: anyone may, as before.
    assert!(may(&w, other, cr).is_ok());
    // The room is the owner's and private: the crate in it is too.
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![
            Op::Set {
                node: Ref::Node(room),
                field: F_OWNER,
                to: owner.to_value(),
            },
            Op::Set {
                node: Ref::Node(room),
                field: F_ACCESS,
                to: Value::Uint(2),
            },
        ],
    )
    .expect("marked");
    assert!(may(&w, owner, cr).is_ok(), "the owner may");
    let r = may(&w, other, cr).expect_err("private");
    assert_eq!(r.name, "object.private");
    assert!(r.detail.contains("private"), "{}", r.detail);
    // Its own public mark wins over the room's.
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(cr),
            field: F_ACCESS,
            to: Value::Uint(1),
        }],
    )
    .expect("public");
    assert!(may(&w, other, cr).is_ok());
    // The god's private thing refuses every Soul; a group has no members.
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![
            Op::Set {
                node: Ref::Node(cr),
                field: F_ACCESS,
                to: Value::Uint(2),
            },
            Op::Set {
                node: Ref::Node(cr),
                field: F_OWNER,
                to: text("owner:god"),
            },
        ],
    )
    .expect("the god's");
    assert_eq!(
        may(&w, owner, cr).expect_err("private").name,
        "object.private"
    );
    // Marks that do not read are refused, and nothing is written.
    let v = w.live.version();
    let log = w.log_hash();
    for (field, to) in [
        (F_ACCESS, Value::Uint(3)),
        (F_OWNER, text("souls:bob")),
        (F_OWNER, Value::Uint(4)),
    ] {
        let r = w
            .edit(
                w.creator(),
                v,
                vec![Op::Set {
                    node: Ref::Node(cr),
                    field,
                    to,
                }],
            )
            .expect_err("malformed");
        assert_eq!((r.op, r.name), (Some(0), "edit.owner-malformed"), "{r:?}");
    }
    assert_eq!(w.log_hash(), log);
    // None again: anyone may.
    w.edit(
        w.creator(),
        v,
        vec![
            Op::Set {
                node: Ref::Node(cr),
                field: F_ACCESS,
                to: Value::Uint(0),
            },
            Op::Set {
                node: Ref::Node(cr),
                field: F_OWNER,
                to: Value::Uint(0),
            },
            Op::Set {
                node: Ref::Node(room),
                field: F_ACCESS,
                to: Value::Uint(0),
            },
        ],
    )
    .expect("cleared");
    assert!(may(&w, other, cr).is_ok());
    w.close();
}

// --- 0.134 R4: a creator's tint ---------------------------------------------------------------------------------

/// A tint of rows `[part, rgb]`.
fn tint(rows: &[(&str, u64)]) -> Value {
    Value::Array(
        rows.iter()
            .map(|(p, c)| Value::Array(vec![text(p), Value::Uint(*c)]))
            .collect(),
    )
}

/// The tint a node holds, if any.
fn tint_of(live: &Replica, id: Id) -> Option<Value> {
    let Some(Value::Map(n)) = live.node(id) else {
        panic!("the node")
    };
    let Some(Value::Map(fields)) = n.get(&6) else {
        return None;
    };
    fields.get(&replica::tint::F_TINT).cloned()
}

/// #4932: a creator makes a thing a road and takes that back; what does not read is refused by name, set whole or as a
/// row, with nothing written.
#[test]
fn i4932_how_a_road_is_driven_is_set_whole_and_checked() {
    use replica::road::{F_ROAD, read};
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let says = |n: &[u64]| Value::Array(n.iter().map(|n| Value::Uint(*n)).collect());
    let set = |to: Value| {
        vec![Op::Set {
            node: Ref::Node(cr),
            field: F_ROAD,
            to,
        }]
    };
    for ok in [says(&[2]), says(&[1, 1]), says(&[])] {
        let v = w.live.version();
        w.edit(w.creator(), v, set(ok.clone())).expect("it reads");
        assert!(read(&ok).is_ok());
    }
    let (log, v) = (w.log_hash(), w.live.version());
    let row = vec![Op::Rows {
        node: Ref::Node(cr),
        field: F_ROAD,
        rows: vec![says(&[2, 1])],
    }];
    for bad in [
        set(Value::Uint(2)),
        set(says(&[3])),
        set(says(&[2, 2])),
        row,
    ] {
        let r = w.edit(w.creator(), v, bad).expect_err("malformed");
        assert_eq!((r.op, r.name), (Some(0), "edit.road-malformed"));
    }
    assert_eq!(w.log_hash(), log, "nothing refused reached the log");
}

/// #5006 review: the world's arrival is set whole and checked as a place; rows into it, or a link's row, would skip
/// that check, so each is refused `edit.arrival-unknown` by name, with nothing written.
#[test]
fn rows_or_a_link_into_the_worlds_arrival_are_refused_by_name() {
    use replica::arrival::{F_ARRIVAL, UNKNOWN};
    let mut w = W::new();
    let (room, _, _) = w.furnish();
    let log = w.log_hash();
    let v = w.live.version();
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(w.root),
                field: F_ARRIVAL,
                rows: vec![Value::Array(vec![Value::Uint(1), Value::Uint(2)])],
            }],
        )
        .expect_err("rows into the arrival");
    assert_eq!((r.op, r.name), (Some(0), UNKNOWN), "{r:?}");
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Link {
                name: 1,
                ty: Name::new("test:link").expect("a name"),
                ends: [Ref::Node(w.root), Ref::Node(room)],
                owner: replica::world_model::End::First,
                field: F_ARRIVAL,
                row: vec![Value::Uint(7)],
                door: None,
                bare: false,
            }],
        )
        .expect_err("a link into the arrival");
    assert_eq!((r.op, r.name), (Some(0), UNKNOWN), "{r:?}");
    assert_eq!(w.log_hash(), log, "nothing refused reached the log");
    w.close();
}

/// R4: the creator's recolour of a thing and of one part commits as one set each, seen by the client's replica, the
/// public stream and the log (`W::edit` compares all three); anyone else's is refused by name, and so is a tint that
/// does not read, with nothing written; the log read back from the disk, as a restart reads it, holds the tint.
#[test]
fn r4_a_recolour_is_the_creators_alone_logged_streamed_and_kept_across_a_restart() {
    use replica::tint::F_TINT;
    let mut w = W::new();
    let (room, cr, _) = w.furnish();
    assert_eq!(tint_of(&w.live, cr), None, "an old thing has no tint");
    let set = |to: Value| Op::Set {
        node: Ref::Node(cr),
        field: F_TINT,
        to,
    };
    let v = w.live.version();
    w.edit(w.creator(), v, vec![set(tint(&[("tint:whole", 0xff0000)]))])
        .expect("the creator recolours the crate");
    let seat = tint(&[("tint:whole", 0xff0000), ("part:seat", 0x0000ff)]);
    let v = w.live.version();
    w.edit(w.creator(), v, vec![set(seat.clone())])
        .expect("and its seat");
    assert_eq!(tint_of(&w.live, cr), Some(seat.clone()));
    assert_eq!(
        tint_of(&w.client, cr),
        Some(seat.clone()),
        "the client's copy"
    );

    let log = w.log_hash();
    let v = w.live.version();
    let other = Id::new(Scope([0xc0; 16]), 2).expect("an id");
    for actor in [Actor::Creator(other), Actor::Soul(other), Actor::World] {
        let r = w
            .edit(actor, v, vec![set(tint(&[("tint:whole", 0x00ff00)]))])
            .expect_err("not the creator");
        assert_eq!(r.name, "edit.not-the-creator", "{actor:?}");
    }
    for bad in [
        Value::Uint(0xff0000),
        tint(&[("tint:whole", 0x100_0000)]),
        tint(&[("part:seat", 1), ("part:seat", 2)]),
    ] {
        let r = w
            .edit(w.creator(), v, vec![set(bad.clone())])
            .expect_err("malformed");
        assert_eq!((r.op, r.name), (Some(0), "edit.tint-malformed"), "{bad:?}");
    }
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(cr),
                field: F_TINT,
                rows: vec![Value::Array(vec![text("part:seat"), Value::Uint(7)])],
            }],
        )
        .expect_err("a second seat row");
    assert_eq!(r.name, "edit.tint-malformed");
    // Nor a link's row (R4 review): its row would land in the owner's field 145 as `[link, ...]`.
    let r = w
        .edit(
            w.creator(),
            v,
            vec![Op::Link {
                name: 1,
                ty: Name::new("test:link").expect("a name"),
                ends: [Ref::Node(cr), Ref::Node(room)],
                owner: replica::world_model::End::First,
                field: F_TINT,
                row: vec![Value::Uint(7)],
                door: None,
                bare: false,
            }],
        )
        .expect_err("a link into the tint");
    assert_eq!((r.op, r.name), (Some(0), "edit.tint-malformed"));
    assert_eq!(w.log_hash(), log, "nothing refused reached the log");
    assert_eq!(tint_of(&w.live, cr), Some(seat.clone()));

    let reread = w.close();
    assert_eq!(tint_of(&reread, cr), Some(seat), "kept across a restart");
}

/// #11553: how worn and overgrown a thing looks is the creator's to set, streamed as it is written, refused by name
/// where it does not read, with nothing written, and kept over a restart.
#[test]
fn i11553_how_weathered_a_thing_is_is_streamed_refused_when_malformed_and_kept() {
    use replica::weathered::F_WORN;
    let mut w = W::new();
    let (room, cr, _) = w.furnish();
    let says = |v: &[u64]| Value::Array(v.iter().map(|n| Value::Uint(*n)).collect());
    let held = |live: &Replica| {
        let Some(Value::Map(n)) = live.node(cr) else {
            panic!("the node")
        };
        match n.get(&6) {
            Some(Value::Map(fields)) => fields.get(&F_WORN).cloned(),
            _ => None,
        }
    };
    let set = |to: Value| Op::Set {
        node: Ref::Node(cr),
        field: F_WORN,
        to,
    };
    let v = w.live.version();
    w.edit(w.creator(), v, vec![set(says(&[60, 20]))])
        .expect("worn and a little overgrown");
    assert_eq!(held(&w.live), Some(says(&[60, 20])));
    assert_eq!(held(&w.client), Some(says(&[60, 20])), "the client's copy");
    let (log, v) = (w.log_hash(), w.live.version());
    let link = Op::Link {
        name: 1,
        ty: Name::new("test:link").expect("a name"),
        ends: [Ref::Node(cr), Ref::Node(room)],
        owner: replica::world_model::End::First,
        field: F_WORN,
        row: vec![Value::Uint(7)],
        door: None,
        bare: false,
    };
    for op in [
        set(says(&[101, 0])),
        set(says(&[60])),
        set(Value::Uint(60)),
        link,
    ] {
        let r = w
            .edit(w.creator(), v, vec![op.clone()])
            .expect_err("malformed");
        assert_eq!(
            (r.op, r.name),
            (Some(0), "edit.weathered-malformed"),
            "{op:?}"
        );
    }
    assert_eq!(w.log_hash(), log, "nothing refused reached the log");
    let reread = w.close();
    assert_eq!(
        held(&reread),
        Some(says(&[60, 20])),
        "kept across a restart"
    );
}

/// #10471: a creator writes boxes and surfaces of up to 1 km each way on a thing; larger ones are refused by name, set
/// whole, in rows or on a new thing, with nothing written.
#[test]
fn i10471_a_box_or_a_surface_larger_than_a_kind_s_is_refused() {
    use replica::edit::reach::TOO_LARGE;
    use replica::select::{F_SOLIDS, F_SURFACES};
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let list = |v: &[i64]| Value::Array(v.iter().map(|n| mm(*n)).collect());
    let solids = |half: i64| Value::Array(vec![list(&[0, 0, half, half, 0, 0, 100, 5, 0])]);
    let ring = |far: i64| Value::Array(vec![list(&[0, 0]), list(&[far, 0]), list(&[0, far])]);
    let flat = |far: i64| Value::Array(vec![Value::Array(vec![mm(0), ring(far)])]);
    let set = |field: u64, to: Value| Op::Set {
        node: Ref::Node(cr),
        field,
        to,
    };
    for (field, to) in [(F_SOLIDS, solids(1_000_000)), (F_SURFACES, flat(1_000_000))] {
        let v = w.live.version();
        w.edit(w.creator(), v, vec![set(field, to)])
            .expect("a kilometre each way");
    }
    let (log, v) = (w.log_hash(), w.live.version());
    let Value::Array(rows) = solids(1_000_001) else {
        unreachable!()
    };
    let rows = Op::Rows {
        node: Ref::Node(cr),
        field: F_SOLIDS,
        rows,
    };
    for op in [
        set(F_SOLIDS, solids(1_000_001)),
        set(F_SURFACES, flat(-1_000_001)),
        rows,
    ] {
        let r = w.edit(w.creator(), v, vec![op]).expect_err("too large");
        assert_eq!((r.op, r.name), (Some(0), TOO_LARGE), "{r:?}");
    }
    assert_eq!(w.log_hash(), log, "nothing refused reached the log");
    w.close();
}

/// #10541: what is drawn along a line on the open ground has its boxes and floors in the ground's frame. A fence, a road
/// with a floor and a pier 2 km from the ground's middle are written, and so are more boxes of the fence; a box of 1.1 km
/// and a floor over 2 km across are refused by name wherever they lie, and so is anything 2 km from a thing that is not
/// drawn so.
#[test]
fn i10541_a_fence_a_road_and_a_pier_two_kilometres_out_are_written() {
    use replica::edit::reach::TOO_LARGE;
    use replica::select::{F_LINE, F_SOLIDS, F_SURFACES};
    let mut w = Doorways::new();
    let im = import_eden::load(&testworld::generate(1, 0).expect("the test world").text)
        .expect("the test world loads");
    w.world.kinds = im.rules.kinds.clone();
    let ground = im.nodes["ground"];
    let kind = |plain: &str| {
        let of = im.rules.kinds.keys().find(|k| k.starts_with(plain));
        Name::new(of.expect("a kind of the test world")).expect("a name")
    };
    let (thing, floor) = (kind("testworld:building@"), kind("eden:floor@"));
    let list = |v: &[i64]| Value::Array(v.iter().map(|n| mm(*n)).collect());
    let put = |name: u64, kind: &Name, parent: Ref, fields: Vec<(u64, Value)>| Op::Place {
        name,
        kind: kind.clone(),
        parent,
        at: spot(0, None),
        audience: Audience::Everyone,
        fields: fields.into_iter().collect(),
    };
    let line = |a: [i64; 2], b: [i64; 2]| (F_LINE, Value::Array(vec![list(&a), list(&b)]));
    let boxed =
        |x: i64, half: i64| Value::Array(vec![list(&[x, -1_900_000, half, 40, 0, 0, 1_200, 5, 0])]);
    let flat = |y: i64, x: [i64; 2], z: [i64; 2]| {
        let ring = [[x[0], z[0]], [x[1], z[0]], [x[1], z[1]], [x[0], z[1]]];
        let ring = ring.iter().map(|p| list(p)).collect();
        Value::Array(vec![Value::Array(vec![mm(y), Value::Array(ring)])])
    };
    let on = Ref::Node(ground);
    let fence = |half: i64| {
        let along = line([-2_000_000, -1_900_000], [-1_980_000, -1_900_000]);
        put(
            1,
            &thing,
            on,
            vec![along, (F_SOLIDS, boxed(-1_990_000, half))],
        )
    };
    let road = put(
        2,
        &thing,
        on,
        vec![line([-2_400_000, 900_000], [-500_000, 900_000])],
    );
    let deck = |to: i64| {
        let flat = flat(40, [-2_400_000, to], [897_000, 903_000]);
        put(3, &floor, Ref::New(2), vec![(F_SURFACES, flat)])
    };
    let pier = put(
        4,
        &thing,
        on,
        vec![line([-1_440_000, 1_640_000], [-1_440_000, 1_760_000])],
    );
    let boards = flat(150, [-1_441_500, -1_438_500], [1_640_000, 1_760_000]);
    let boards = put(5, &floor, Ref::New(4), vec![(F_SURFACES, boards)]);
    // Refused, with nothing written: longer ones there, and the same ones on a thing that is not drawn so.
    let version = w.live.version();
    let undrawn = put(1, &thing, on, vec![(F_SOLIDS, boxed(-1_990_000, 10_000))]);
    for (ops, at) in [
        (vec![fence(1_100_000)], 0),
        (vec![road.clone(), deck(-399_999)], 1),
        (vec![undrawn], 0),
        (vec![put(2, &thing, on, vec![]), deck(-500_000)], 1),
    ] {
        let r = w.edit(ops, None).expect_err("too large");
        assert_eq!((r.op, r.name), (Some(at), TOO_LARGE), "{r:?}");
    }
    assert_eq!(w.live.version(), version, "nothing refused was written");
    let c = w
        .edit(
            vec![fence(10_000), road, deck(-500_000), pier, boards],
            None,
        )
        .expect("a fence, a road with a floor and a pier, 2 km out");
    let fence = Ref::Node(c.names[&1]);
    let Value::Array(rows) = boxed(-1_995_000, 5_000) else {
        unreachable!()
    };
    let more = Op::Rows {
        node: fence,
        field: F_SOLIDS,
        rows,
    };
    w.edit(vec![more], None).expect("another box of the fence");
    let set = |half: i64| Op::Set {
        node: fence,
        field: F_SOLIDS,
        to: boxed(-1_990_000, half),
    };
    w.edit(vec![set(1_000_000)], None)
        .expect("the most a box may be");
    let r = w.edit(vec![set(1_100_000)], None).expect_err("too large");
    assert_eq!((r.op, r.name), (Some(0), TOO_LARGE), "{r:?}");
}

/// #10490: an outline or a line of 4,096 points is written; whatever way an edit writes it, one with more is refused by
/// name, with nothing written.
#[test]
fn i10490_an_outline_or_a_line_has_4096_points_at_most() {
    use replica::edit::reach::{POINTS_MOST, TOO_LARGE};
    use replica::select::{F_LINE, F_OUTLINE};
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let most = i64::try_from(POINTS_MOST).unwrap();
    let points = |from: i64, to: i64| -> Vec<Value> {
        (from..to)
            .map(|k| Value::Array(vec![mm(k), mm(0)]))
            .collect()
    };
    for field in [F_LINE, F_OUTLINE] {
        let set = |n: i64| Op::Set {
            node: Ref::Node(cr),
            field,
            to: Value::Array(points(0, n)),
        };
        let more = |from: i64, to: i64| Op::Rows {
            node: Ref::Node(cr),
            field,
            rows: points(from, to),
        };
        let v = w.live.version();
        w.edit(w.creator(), v, vec![set(most - 1), more(most - 1, most)])
            .expect("the most there may be");
        let (log, v) = (w.log_hash(), w.live.version());
        for (ops, at) in [
            (vec![set(most + 1)], 0),
            (vec![more(most, most + 1)], 0),
            (vec![more(0, 9), more(most, most + 1)], 1),
            (
                vec![set(most - 1), more(most - 1, most), more(most, most + 1)],
                2,
            ),
        ] {
            let r = w.edit(w.creator(), v, ops).expect_err("too many");
            assert_eq!((r.op, r.name), (Some(at), TOO_LARGE), "{r:?}");
        }
        assert_eq!(w.log_hash(), log, "nothing refused reached the log");
        w.edit(w.creator(), v, vec![more(0, 9), set(most - 5)])
            .expect("no more of them");
    }
    w.close();
}

#[test]
fn a2_zones_are_named_land_uses_with_an_outline() {
    use replica::edit::claims::F_ZONES;
    let mut w = W::new();
    let zone = |n: &str, u: &str, pts: &[i64]| {
        Value::Array(vec![
            text(n),
            text(u),
            Value::Array(pts.iter().map(|p| mm(*p)).collect()),
        ])
    };
    let square = [0, 0, 10_000, 0, 10_000, 10_000];
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![set_root(
            w.root,
            F_ZONES,
            Value::Array(vec![zone("zone:market", "use:commercial", &square)]),
        )],
    )
    .expect("zoned");
    let v = w.live.version();
    for bad in [
        zone("zone:market", "use:casino", &square),
        zone("market", "use:park", &square),
        zone("zone:park", "use:park", &[0, 0, 5, 5]),
    ] {
        let r = w
            .edit(
                w.creator(),
                v,
                vec![set_root(w.root, F_ZONES, Value::Array(vec![bad]))],
            )
            .expect_err("malformed");
        assert_eq!(r.name, "edit.zone-malformed", "{r:?}");
    }
    w.close();
}

// --- #3934 review: a removal's unlink rewrites a far owner, which the claim check judges too ------------------------

/// N2's test world as imported, on a copy that edits commit to: its doorways are real links.
struct Doorways {
    live: Replica,
    root: Id,
    /// The leaf of the test world's door to b.
    leaf: Id,
    world: World,
    minter: Minter,
    intents: Minter,
    at: i64,
}

impl Doorways {
    fn new() -> Doorways {
        let im = import_eden::load(&testworld::generate(1, 0).expect("the test world").text)
            .expect("the test world loads");
        let root = im.nodes["world"];
        let h = import_eden::header(root, &im.rules).expect("a header");
        let next = im.tree.to_state().next;
        let leaf = im.nodes["door-building-to-b"];
        Doorways {
            live: Replica::restored(h, im.tree, next),
            root,
            leaf,
            world: World {
                creator: Id::new(Scope([0xc0; 16]), 1).expect("an id"),
                kinds: BTreeMap::new(),
            },
            minter: Minter::new(Scope([0x77; 16])),
            intents: Minter::new(Scope([0x11; 16])),
            at: 0,
        }
    }

    fn planned(&mut self, ops: Vec<Op>, claim: Option<&str>) -> Result<Planned, Refused> {
        let copy = self.live.frozen();
        let checked = check(
            Edit {
                claim: claim.map(|c| Name::new(c).expect("a name")),
                intent: self.intents.mint().expect("an id"),
                actor: Actor::Creator(self.world.creator),
                planned: self.live.version(),
                ops,
            },
            &copy,
            &self.world,
        )?;
        plan(checked, &copy, None)
    }

    fn edit(&mut self, ops: Vec<Op>, claim: Option<&str>) -> Result<Committed, Refused> {
        let planned = self.planned(ops, claim)?;
        self.at += 1_000;
        commit(&mut self.live, &mut self.minter, &planned, &[], self.at)
    }

    /// Where `node`'s origin is on the root's ground (x, z mm), as the claim check reads it: an edit of it under the
    /// far-away probe claim is refused naming its point.
    fn probe(&mut self, node: Id) -> (i64, i64) {
        let r = self
            .planned(
                vec![Op::Set {
                    node: Ref::Node(node),
                    field: 200,
                    to: Value::Uint(1),
                }],
                Some("c:probe"),
            )
            .err()
            .expect("outside the probe");
        assert_eq!(r.name, "edit.outside-claim", "{r:?}");
        let n = |k: &str| -> i64 {
            let at = r.detail.find(k).expect("a coordinate") + k.len();
            r.detail[at..]
                .split(' ')
                .next()
                .and_then(|s| s.parse().ok())
                .expect("a number")
        };
        (n("x "), n("z "))
    }
}

#[test]
fn a3934_removing_a_node_that_names_a_claimed_doorway_is_judged_where_the_doorway_is() {
    use replica::edit::claims::{F_CLAIMS, judge_effects};
    const F_DOOR_LINK: u64 = 7;
    let mut w = Doorways::new();
    let root = w.root;
    // The doorway the test world's door to b opens, and its owning end, whose field 22 lists it.
    let tree = w.live.tree();
    let leaf = tree
        .node(tree.handle(w.leaf).expect("the leaf"))
        .expect("the leaf");
    let link_value = leaf.fields()[&F_DOOR_LINK].clone();
    let link = replica::effects::read_id(&link_value).expect("a link");
    let (_, [owner, _], ..) = tree.link(link).expect("the doorway");
    let probe = Value::Array(vec![claim_row(
        "c:probe",
        "part:probe",
        [900_000_000, 900_000_000, 900_000_001, 900_000_001],
    )]);
    w.edit(vec![set_root(root, F_CLAIMS, probe)], None)
        .expect("the probe claim");
    let (ox, oz) = w.probe(owner);
    // A childless node far from the owner, with no door of its own.
    let tree = w.live.tree();
    let mut candidates: Vec<Id> = Vec::new();
    let mut stack = vec![tree.root()];
    while let Some(h) = stack.pop() {
        let kids = tree.children(h).unwrap_or_default();
        if let Some(n) = tree.node(h)
            && kids.is_empty()
            && n.parent().is_some()
            && !n.fields().contains_key(&F_DOOR_LINK)
            && !n.fields().contains_key(&replica::edit::DOOR_GEOMETRY)
        {
            candidates.push(n.id());
        }
        stack.extend(kids.iter().copied());
    }
    candidates.sort();
    let (outside, (px, pz)) = candidates
        .into_iter()
        .find_map(|c| {
            let p = w.probe(c);
            ((p.0 - ox).abs() + (p.1 - oz).abs() > 5_000).then_some((c, p))
        })
        .expect("a node far from the doorway");
    let aim = |node: Id| Op::Set {
        node: Ref::Node(node),
        field: F_DOOR_LINK,
        to: link_value.clone(),
    };
    let remove = |node: Id| Op::Remove {
        node: Ref::Node(node),
    };
    // The same removal before the claim, on a copy: what a redo would write again.
    let mut scratch = Doorways {
        live: w.live.frozen(),
        root,
        leaf: w.leaf,
        world: w.world.clone(),
        minter: Minter::new(Scope([0x78; 16])),
        intents: Minter::new(Scope([0x12; 16])),
        at: w.at,
    };
    let unlinked = scratch
        .edit(vec![aim(outside), remove(outside)], None)
        .expect("unclaimed, the removal unlinks the doorway");
    assert!(scratch.live.tree().link(link).is_none(), "unlinked");
    // The lead claims the doorway's owner.
    let house = claim_row("c:house", "part:house", [ox - 1, oz - 1, ox + 1, oz + 1]);
    w.edit(
        vec![set_root(root, F_CLAIMS, Value::Array(vec![house.clone()]))],
        None,
    )
    .expect("claimed");
    // Under no claim: aiming and removing in one batch, or the removal after the aim, is refused where the doorway is.
    let r = w
        .edit(vec![aim(outside), remove(outside)], None)
        .expect_err("the removal unlinks a claimed doorway");
    assert_eq!((r.op, r.name), (Some(1), "edit.claimed"), "{r:?}");
    assert!(r.detail.contains("c:house"), "{}", r.detail);
    w.edit(vec![aim(outside)], None)
        .expect("aiming alone writes only the outside node");
    let r = w
        .edit(vec![remove(outside)], None)
        .expect_err("the removal unlinks a claimed doorway");
    assert_eq!((r.op, r.name), (Some(0), "edit.claimed"), "{r:?}");
    assert!(w.live.tree().link(link).is_some(), "the doorway stands");
    // An undo or a redo writing the same removal is refused too.
    let r = judge_effects(&w.live, &unlinked.part.effects).expect_err("inside a claim");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    // Under another claim holding the removed node: the doorway's owner is outside it.
    let yard = claim_row("c:yard", "part:yard", [px - 1, pz - 1, px + 1, pz + 1]);
    w.edit(
        vec![set_root(root, F_CLAIMS, Value::Array(vec![house, yard]))],
        None,
    )
    .expect("a second claim");
    let r = w
        .edit(vec![remove(outside)], Some("c:yard"))
        .expect_err("the owner is outside c:yard");
    assert_eq!((r.op, r.name), (Some(0), "edit.outside-claim"), "{r:?}");
    assert!(w.live.tree().link(link).is_some(), "the doorway stands");
}

/// #5006 (god mode audit, row 20): a building kind placed by a creator's edit brings its floor, rooms, windows and
/// doorways from its entry's `building` section, in the same edit, as a template's building has them; the floor's
/// scene reads every doorway; a place that brings its own solids (a clone's or an import's copy) is left as it is.
#[test]
fn a5006_a_building_placed_live_brings_its_rooms_and_doorways_in_one_edit() {
    let mut w = Doorways::new();
    let im = import_eden::load(&testworld::generate(1, 0).expect("the test world").text)
        .expect("the test world loads");
    w.world.kinds = im.rules.kinds.clone();
    let ground = im.nodes["ground"];
    let building = w
        .world
        .kinds
        .keys()
        .find(|k| k.starts_with("testworld:building@"))
        .expect("the test world's building kind")
        .clone();
    // The cottage's entry section, given to the test world's building kind.
    let cottage = replica::rules::json::parse(include_str!(
        "../../../../content/kinds/places/cottage.json"
    ))
    .expect("the cottage's entry");
    let entries = replica::rules::json::parse(&format!(
        r#"{{"testworld:building": {}}}"#,
        cottage.to_json()
    ))
    .expect("entries");
    let place = |name: u64, fields: BTreeMap<u64, Value>| Op::Place {
        name,
        kind: Name::new(&building).expect("a name"),
        parent: Ref::Node(ground),
        at: Spot {
            slot: None,
            position: Vec3::new(60_000_000, 0, 60_000_000),
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields,
    };
    let mut edit = Edit {
        claim: None,
        intent: w.intents.mint().expect("an id"),
        actor: Actor::Creator(w.world.creator),
        planned: w.live.version(),
        ops: vec![place(1, BTreeMap::new())],
    };
    let parts =
        worldd::buildsafe::with_buildings(&mut edit, &entries, &w.world.kinds, w.live.tree())
            .expect("expanded");
    assert_eq!(
        parts.len(),
        12,
        "the floor, rooms and windows are named as the building's parts"
    );
    let count = |p: &str| {
        edit.ops
            .iter()
            .filter(|o| matches!(o, Op::Place { kind, .. } if kind.as_str().starts_with(p)))
            .count()
    };
    let links = edit
        .ops
        .iter()
        .filter(|o| matches!(o, Op::Link { .. }))
        .count();
    assert_eq!(
        (
            count("eden:floor@"),
            count("eden:room@"),
            count("eden:window@"),
            links
        ),
        (1, 3, 8, 3),
        "one floor, the three rooms, eight windows and three doorways"
    );
    let Op::Place { fields, .. } = &edit.ops[0] else {
        panic!("the building's own place first")
    };
    assert!(
        fields.contains_key(&import_eden::F_SOLIDS) && fields.contains_key(&import_eden::F_SLOTS)
    );
    // One edit: checked, planned and committed whole.
    let copy = w.live.frozen();
    let checked = check(edit, &copy, &w.world).expect("checked");
    let planned = plan(checked, &copy, None).expect("planned");
    w.at += 1_000;
    let done = commit(&mut w.live, &mut w.minter, &planned, &[], w.at).expect("committed");
    let tree = w.live.tree();
    let id = done.names[&1];
    let h = tree.handle(id).expect("the building");
    let floors: Vec<Id> = tree
        .children(h)
        .unwrap_or_default()
        .iter()
        .filter_map(|c| tree.node(*c))
        .filter(|n| n.kind().as_str().starts_with("eden:floor@"))
        .map(|n| n.id())
        .collect();
    assert_eq!(floors.len(), 1, "a floor in the building");
    let fh = tree.handle(floors[0]).expect("the floor");
    assert_eq!(
        tree.children(fh).unwrap_or_default().len(),
        3,
        "three rooms on it"
    );
    // The doorways' rows on their rooms, each a link the floor's scene reads; the front door's leads outside.
    let mut ways = Vec::new();
    for r in tree.children(fh).unwrap_or_default() {
        if let Some(Value::Array(rows)) = tree.node(*r).and_then(|n| n.fields().get(&22).cloned()) {
            for row in rows {
                let Value::Array(row) = row else { continue };
                ways.push(replica::effects::read_id(&row[0]).expect("a doorway's link"));
            }
        }
    }
    assert_eq!(ways.len(), 3, "three doorways, each in its room's row");
    let scene = sim::ground::scene::Scene::of(tree, floors[0]).expect("the floor's scene");
    for l in &ways {
        assert!(
            scene.doorways.iter().any(|d| d.link == *l),
            "the floor reads doorway {l:?}"
        );
    }
    let outside = ways
        .iter()
        .filter(|l| {
            tree.link(**l)
                .is_some_and(|(_, ends, ..)| ends.contains(&ground))
        })
        .count();
    assert_eq!(outside, 1, "the front door leads to the open ground");

    // A copy that brings its own walls is left as it is.
    let own = BTreeMap::from([(import_eden::F_SOLIDS, Value::Array(Vec::new()))]);
    let mut copy_edit = Edit {
        claim: None,
        intent: w.intents.mint().expect("an id"),
        actor: Actor::Creator(w.world.creator),
        planned: w.live.version(),
        ops: vec![place(1, own)],
    };
    let none =
        worldd::buildsafe::with_buildings(&mut copy_edit, &entries, &w.world.kinds, w.live.tree())
            .expect("left");
    assert!(none.is_empty());
    assert_eq!(copy_edit.ops.len(), 1, "a copy's place gains nothing");
}

/// #8380: rows into a field of rows (a land edit's terrain tiles) go into the log and the stream as the rows they
/// change, never the whole field again; the client's copy, the stream's frame and the archive read back after a
/// restart all hold the field as a set of it would leave it.
#[test]
fn a_rows_edit_is_logged_and_streamed_as_the_rows_it_changes() {
    const ROWS: u64 = 90;
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let row = |k: u64, b: u8| {
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Bytes(vec![b; 4096]),
        ])
    };
    let whole = |b: &[u8]| Value::Array((0..64).map(|k| row(k, b[k as usize])).collect());
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: whole(&[1; 64]),
        }],
    )
    .expect("a field of 64 rows, 256 KB");
    let was = w.disk.0.lock().expect("the disk").bytes.len();
    let v = w.live.version();
    let c = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(cr),
                field: ROWS,
                rows: vec![row(3, 2)],
            }],
        )
        .expect("one row replaced");
    let logged = w.disk.0.lock().expect("the disk").bytes.len() - was;
    println!(
        "a 256 KB field, one row of 4 KB replaced: part {} bytes, log {logged} bytes",
        c.part.stored().len()
    );
    assert!(
        c.part.stored().len() < 16 << 10 && logged < 16 << 10,
        "the part carries the row, not the field: part {}, log {logged}",
        c.part.stored().len()
    );
    let mut want = [1; 64];
    want[3] = 2;
    let field = |live: &Replica| {
        node(live, cr).and_then(|_| {
            let t = live.tree();
            t.node(t.handle(cr)?)?.fields().get(&ROWS).cloned()
        })
    };
    assert_eq!(field(&w.live), Some(whole(&want)));
    assert_eq!(field(&w.client), Some(whole(&want)), "the client's copy");
    let reread = w.close();
    assert_eq!(field(&reread), Some(whole(&want)), "kept across a restart");
}

#[test]
/// #8380: an undo or a redo of a rows edit (`Change::Rows`, as the undo of one writes too) is judged at its node's
/// place, as a set is: once a later claim holds the thing, writing its rows again is refused `edit.claimed`.
fn an_undo_of_a_rows_edit_inside_a_later_claim_is_refused_claimed() {
    use replica::edit::claims::{F_CLAIMS, judge_effects};
    const ROWS: u64 = 90;
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let row = |k: u64, b: u8| {
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Uint(u64::from(b)),
        ])
    };
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: Value::Array((0..4).map(|k| row(k, 1)).collect()),
        }],
    )
    .expect("a field of four rows");
    let v = w.live.version();
    let c = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(cr),
                field: ROWS,
                rows: vec![row(2, 7)],
            }],
        )
        .expect("one row replaced");
    assert!(
        c.part.effects.iter().any(|e| matches!(&e.body, replica::effects::Body::Changes(cs) if cs.iter().any(|c| matches!(c.change, replica::effects::Change::Rows { .. })))),
        "written as rows"
    );
    assert_eq!(
        judge_effects(&w.live, &c.part.effects),
        Ok(()),
        "no claim yet"
    );
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![set_root(
            w.root,
            F_CLAIMS,
            Value::Array(vec![claim_row("c:crate", "part:crate", [-10, -10, 10, 10])]),
        )],
    )
    .expect("claimed since");
    let r = judge_effects(&w.live, &c.part.effects).expect_err("inside a claim");
    assert_eq!(r.name, "edit.claimed", "{r:?}");
    w.close();
}

/// A field of four rows on the crate, each `[k, 0, 1024 numbers]`, and the edit that sets it.
fn i8380_rows(w: &mut W, cr: Id, field: u64) -> impl Fn(u64, i32) -> Value + use<> {
    let row = |k: u64, n: i32| {
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Bytes((0..1024).flat_map(|i| (n + i % 7).to_le_bytes()).collect()),
        ])
    };
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(cr),
            field,
            to: Value::Array((0..4).map(|k| row(k, 100)).collect()),
        }],
    )
    .expect("a field of four rows");
    row
}

/// An edit checked and planned on the world as it is, not yet committed: the commit comes later, as the clock
/// thread's does.
fn i8380_planned(w: &mut W, planned: u64, ops: Vec<Op>) -> Result<Planned, Refused> {
    let intent = w.intents.mint().expect("an id");
    let copy = w.live.frozen();
    let checked = check(
        Edit {
            claim: None,
            intent,
            actor: w.creator(),
            planned,
            ops,
        },
        &copy,
        &w.world,
    )?;
    plan(checked, &copy, None)
}

/// #8380: rows that no longer go into their field when the edit commits are refused `edit.stale`. The commit once
/// put the field as it was in their place, so the operation wrote nothing, in silence, while the rest of its batch
/// committed.
#[test]
fn i8380_rows_that_no_longer_go_into_the_field_at_the_commit_are_refused_stale_never_a_silent_nothing()
 {
    const ROWS: u64 = 90;
    let mut w = W::new();
    let (_, cr, key) = w.furnish();
    let row = i8380_rows(&mut w, cr, ROWS);
    let v = w.live.version();
    // Checked while the field holds rows: one row replaced, and another thing's field set in the same batch.
    let mut a = i8380_planned(
        &mut w,
        v,
        vec![
            Op::Rows {
                node: Ref::Node(cr),
                field: ROWS,
                rows: vec![row(2, 500)],
            },
            Op::Set {
                node: Ref::Node(key),
                field: FIELD,
                to: Value::Uint(77),
            },
        ],
    )
    .expect("checked");
    // Before its commit the field stops being rows.
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: Value::Uint(3),
        }],
    )
    .expect("the field set to a number");
    // Planned on the version before that change, it is refused by the guard on what it read.
    let r = w.commit(&a).expect_err("the crate changed since");
    assert_eq!(r.name, "edit.stale", "{r:?}");
    // The version comes from the sender. Named as the world's own now, that guard passes, and the rows still do
    // not go into the field.
    a.checked.edit.planned = w.live.version();
    let hash = w.log_hash();
    let state = state_hash(w.live.tree()).expect("a hash");
    let r = w
        .commit(&a)
        .expect_err("rows that go into no field of rows commit nothing, by name");
    assert_eq!((r.name, r.op), ("edit.stale", Some(0)), "{r:?}");
    assert_eq!(w.log_hash(), hash, "nothing logged");
    assert_eq!(
        state_hash(w.live.tree()).expect("a hash"),
        state,
        "the rest of the batch did not commit either"
    );
    w.close();
}

/// #8380: the version an edit says it was planned on comes from its sender; one ahead of the world is refused by
/// name. It once passed every guard on what changed since, whatever had changed.
#[test]
fn i8380_an_edit_planned_on_a_version_ahead_of_the_world_is_refused_by_name() {
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let set = |to: u64| {
        vec![Op::Set {
            node: Ref::Node(cr),
            field: FIELD,
            to: Value::Uint(to),
        }]
    };
    let hash = w.log_hash();
    for ahead in [1, 1_000, u64::MAX - w.live.version()] {
        let r = w
            .edit(w.creator(), w.live.version() + ahead, set(5))
            .expect_err("planned ahead of the world");
        assert_eq!(r.name, "edit.planned-ahead", "{ahead} ahead: {r:?}");
    }
    assert_eq!(w.log_hash(), hash, "nothing logged");
    // What it let through: an edit checked before a change to what it read, saying it was planned far ahead.
    let v = w.live.version();
    let mut a = i8380_planned(&mut w, v, set(6)).expect("checked");
    w.edit(w.creator(), v, set(7)).expect("the crate changed");
    a.checked.edit.planned = u64::MAX;
    let r = w.commit(&a).expect_err("ahead of the world");
    assert_eq!(r.name, "edit.planned-ahead", "{r:?}");
    // On the world's own version it commits.
    let v = w.live.version();
    w.edit(w.creator(), v, set(8))
        .expect("planned on the world's version");
    w.close();
}

/// #8380: what a rows edit writes while the world writes whole rows: the part's bytes and the state after it, by
/// their hashes. Printed, so a run before a change and one after can be put side by side.
#[test]
fn i8380_a_rows_edit_writes_these_bytes() {
    const ROWS: u64 = 90;
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let row = i8380_rows(&mut w, cr, ROWS);
    let v = w.live.version();
    let c = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(cr),
                field: ROWS,
                rows: vec![row(2, 500)],
            }],
        )
        .expect("one row replaced");
    println!(
        "i8380 a rows edit: part {} bytes, part hash {}, state hash {:?}, log hash {:?}",
        c.part.stored().len(),
        replica::ids::sha256(c.part.stored())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        state_hash(w.live.tree()).expect("a hash"),
        w.log_hash(),
    );
    w.close();
}

/// #8380: a cells row (`replica::edit::cells`) in a rows operation is read whether or not the world writes them. One
/// whose row changed between the check and the commit is refused `edit.stale`, never added to bytes it was not made
/// on; one applied twice is refused the same way. A set of a whole field that holds an array shaped like a cells row
/// stays what it is.
#[test]
fn i8380_a_cells_row_is_added_once_on_the_bytes_it_was_made_on_or_refused_stale() {
    use replica::edit::cells;
    const ROWS: u64 = 90;
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let row = i8380_rows(&mut w, cr, ROWS);
    let arr = |v: Value| match v {
        Value::Array(a) => a,
        _ => panic!("a row"),
    };
    let field = |live: &Replica| {
        let t = live.tree();
        t.node(t.handle(cr).expect("the crate"))
            .expect("its node")
            .fields()[&ROWS]
            .clone()
    };
    let made = cells::write(&arr(row(2, 100)), &arr(row(2, 500))).expect("a cells row");
    let op = |rows: Vec<Value>| {
        vec![Op::Rows {
            node: Ref::Node(cr),
            field: ROWS,
            rows,
        }]
    };
    // Checked on the row as it is; the row changes before the commit; the sender names the world's version.
    let v = w.live.version();
    let mut a = i8380_planned(&mut w, v, op(vec![made.clone()])).expect("checked");
    w.edit(w.creator(), v, op(vec![row(2, 101)]))
        .expect("the row changed");
    a.checked.edit.planned = w.live.version();
    let before = field(&w.live);
    let r = w.commit(&a).expect_err("made on other bytes");
    assert_eq!(r.name, "edit.stale", "{r:?}");
    assert_eq!(field(&w.live), before, "nothing added");
    // The same at the check.
    let v = w.live.version();
    let r = w
        .edit(w.creator(), v, op(vec![made.clone()]))
        .expect_err("made on other bytes");
    assert_eq!(r.name, "edit.stale", "{r:?}");
    // On the bytes it was made on it is added once: the field is as the whole row would leave it.
    let made = cells::write(&arr(row(2, 101)), &arr(row(2, 500))).expect("a cells row");
    w.edit(w.creator(), v, op(vec![made.clone()]))
        .expect("added");
    let want = Value::Array(
        (0..4)
            .map(|k| row(k, if k == 2 { 500 } else { 100 }))
            .collect(),
    );
    assert_eq!(field(&w.live), want);
    assert_eq!(field(&w.client), want, "the client's copy");
    let v = w.live.version();
    let r = w
        .edit(w.creator(), v, op(vec![made.clone()]))
        .expect_err("a second time");
    assert_eq!(r.name, "edit.stale", "{r:?}");
    assert_eq!(field(&w.live), want, "never added twice");
    // A malformed one is refused as rows that go into no field.
    let Value::Map(mut m) = made.clone() else {
        panic!("a map")
    };
    m.insert(11, Value::Uint(0));
    let r = w
        .edit(w.creator(), v, op(vec![Value::Map(m.clone())]))
        .expect_err("an unknown key");
    assert_eq!(r.name, "edit.rows", "{r:?}");
    // An array with a cells row's values, set as a whole field's row, is that array.
    m.remove(&11);
    let shaped = Value::Array(vec![Value::Array(m.into_values().collect())]);
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: shaped.clone(),
        }],
    )
    .expect("a whole field");
    assert_eq!(field(&w.live), shaped);
    let reread = w.close();
    assert_eq!(field(&reread), shaped, "kept across a restart");
}

/// #8380: a land-sized rows edit, a hill on one tile of 65 by 65 heights sent as the whole tile. With the switch off
/// (`replica::edit::cells::writing`) the part holds the whole tile, as before; a run that turns it on by name
/// (`SOULS_CELLS_ROWS=write`) holds the changed cells, and the client's copy, the stream's frame and the archive
/// hold the same field either way.
#[test]
fn i8380_a_hill_on_a_tile_is_written_whole_or_as_cells_by_the_switch() {
    use replica::edit::cells;
    const ROWS: u64 = 90;
    let mut w = W::new();
    let (_, cr, _) = w.furnish();
    let tile = |k: u64, h: i32| {
        let mut heights = Vec::with_capacity(65 * 65 * 4);
        for j in 0..65i32 {
            for i in 0..65i32 {
                let d2 = (i - 30).pow(2) + (j - 20).pow(2);
                let ground = (i * 37 + j * 91) % 400;
                heights.extend_from_slice(&(ground + h * (400 - d2).max(0) / 400).to_le_bytes());
            }
        }
        Value::Array(vec![
            Value::Uint(k),
            Value::Uint(0),
            Value::Bytes(heights),
            Value::Bytes(vec![3; 64 * 64]),
        ])
    };
    let v = w.live.version();
    w.edit(
        w.creator(),
        v,
        vec![Op::Set {
            node: Ref::Node(cr),
            field: ROWS,
            to: Value::Array((0..4).map(|k| tile(k, 0)).collect()),
        }],
    )
    .expect("four flat tiles");
    let was = w.disk.0.lock().expect("the disk").bytes.len();
    let v = w.live.version();
    let c = w
        .edit(
            w.creator(),
            v,
            vec![Op::Rows {
                node: Ref::Node(cr),
                field: ROWS,
                rows: vec![tile(1, 6_000)],
            }],
        )
        .expect("a hill");
    let rows: Vec<&Value> = c
        .part
        .effects
        .iter()
        .filter_map(|e| match &e.body {
            Body::Changes(cs) => Some(cs),
            _ => None,
        })
        .flatten()
        .filter_map(|c| match &c.change {
            replica::effects::Change::Rows { rows, .. } => Some(rows),
            _ => None,
        })
        .flatten()
        .collect();
    let logged = w.disk.0.lock().expect("the disk").bytes.len() - was;
    println!(
        "i8380 a hill on one tile, cells rows written: {}: part {} bytes, log {logged} bytes",
        cells::writing(),
        c.part.stored().len()
    );
    assert_eq!(rows.len(), 1);
    if cells::writing() {
        assert!(cells::in_place(rows[0]), "the changed cells");
        assert!(c.part.stored().len() < 3_000, "{}", c.part.stored().len());
    } else {
        assert_eq!(*rows[0], tile(1, 6_000), "the whole tile, as before");
    }
    let field = |live: &Replica| {
        let t = live.tree();
        t.node(t.handle(cr).expect("the crate"))
            .expect("its node")
            .fields()[&ROWS]
            .clone()
    };
    let want = Value::Array(
        (0..4)
            .map(|k| tile(k, if k == 1 { 6_000 } else { 0 }))
            .collect(),
    );
    assert_eq!(field(&w.live), want);
    assert_eq!(field(&w.client), want, "the client's copy");
    let reread = w.close();
    assert_eq!(field(&reread), want, "kept across a restart");
}

/// #8380: rows that leave their field as it is write nothing: no set of the whole field, no effect at all. The edit
/// is done, with nothing changed; other operations of its batch commit as written.
#[test]
fn i8380_rows_that_change_nothing_write_nothing() {
    use replica::edit::cells;
    const ROWS: u64 = 90;
    let mut w = W::new();
    let (_, cr, key) = w.furnish();
    let row = i8380_rows(&mut w, cr, ROWS);
    let arr = |v: Value| match v {
        Value::Array(a) => a,
        _ => panic!("a row"),
    };
    // A cells row of no amounts: made for a change, its numbers then set to 0.
    let Value::Map(mut none) =
        cells::write(&arr(row(2, 100)), &arr(row(2, 500))).expect("a cells row")
    else {
        panic!("a map")
    };
    none.insert(9, Value::Bytes(vec![0; 32 * 32]));
    for (what, rows) in [
        ("a whole row the field holds", vec![row(2, 100)]),
        ("a cells row of no amounts", vec![Value::Map(none.clone())]),
    ] {
        let v = w.live.version();
        let state = state_hash(w.live.tree()).expect("a hash");
        let planned = i8380_planned(
            &mut w,
            v,
            vec![Op::Rows {
                node: Ref::Node(cr),
                field: ROWS,
                rows: rows.clone(),
            }],
        )
        .expect("checked");
        w.at += 1_000;
        let c = commit(&mut w.live, &mut w.minter, &planned, &w.bodies, w.at)
            .unwrap_or_else(|r| panic!("{what}: done, not refused: {r:?}"));
        println!(
            "i8380 {what}: part {} bytes, {} effects, version {v} to {}",
            c.part.stored().len(),
            c.part.effects.len(),
            w.live.version()
        );
        assert!(c.part.effects.is_empty(), "{what}: no effect");
        assert!(
            c.part.stored().len() < 100,
            "{what}: {} bytes",
            c.part.stored().len()
        );
        assert_eq!(state_hash(w.live.tree()).expect("a hash"), state, "{what}");
        // With another operation in the batch, that one commits and the rows add nothing to it.
        let c = w
            .edit(
                w.creator(),
                v,
                vec![
                    Op::Rows {
                        node: Ref::Node(cr),
                        field: ROWS,
                        rows,
                    },
                    Op::Set {
                        node: Ref::Node(key),
                        field: FIELD,
                        to: Value::Uint(v),
                    },
                ],
            )
            .unwrap_or_else(|r| panic!("{what}: the batch commits: {r:?}"));
        assert!(
            c.part.stored().len() < 1_000,
            "{what}: {} bytes",
            c.part.stored().len()
        );
    }
    w.close();
}
