use super::*;

#[test]
fn another_leg_of_the_same_join_refreshes_the_follow() {
    let leg = engine::Led {
        front: Id::new(Scope([0x73; 16]), 1).unwrap(),
        walk: Id::new(Scope([0x73; 16]), 2).unwrap(),
        turn: None,
        from: 0,
        goal: Some(Vec3::ZERO),
        out: 0,
        out_from: 0,
    };
    assert!(keep_leg(leg, leg, false, true));
    assert!(keep_leg(leg, leg, false, false));
    let farther = engine::Led {
        goal: Some(Vec3::new(1_000_000, 0, 0)),
        ..leg
    };
    assert!(!keep_leg(leg, farther, false, true));
    let turned = engine::Led {
        turn: Some(([0, 0], [1, 0])),
        ..leg
    };
    assert!(!keep_leg(leg, turned, false, true));
    assert!(keep_leg(turned, turned, true, true));
    assert!(!keep_leg(turned, turned, true, false));
}

fn effect(intent: Id, ended: bool) -> Effect {
    Effect {
        envelope: Envelope {
            sequence: 0,
            at: 1,
            cause: Cause::Intent(intent),
            actor: Actor::Soul(intent),
            audience: Audience::Everyone,
            node: intent,
        },
        body: Body::Changes(Vec::new()),
        events: Some(vec![replica::effects::Event {
            name: name(if ended {
                "souls:order-ended"
            } else {
                "souls:order"
            }),
            fields: BTreeMap::from([
                (1, intent.to_value()),
                (
                    2,
                    Value::Text(name(if ended {
                        "souls:order-cancelled"
                    } else {
                        "souls:hold"
                    })),
                ),
            ]),
            changes: Vec::new(),
            rest: Rest::new(),
        }]),
        rest: Rest::new(),
    }
}

#[test]
/// S6: the wind-down's state rides in the carry and reads back as the same records; reduced to each body's last
/// record, each Soul's last act and the last thing done in what a body takes part in, the log's
/// records rebuild the same rule as all of them.
fn s6_the_carry_holds_the_wind_down_and_its_reduction_rebuilds_the_same_rule() {
    use skills::wind_down::{KNOBS, Order, Phase, State, WindDown, part_taken, record};
    let id = |n| Id::new(Scope([0x56; 16]), n).unwrap();
    let (a, b, soul_b) = (id(1), id(2), id(3));
    let rec = |body, phase, last: i64, wander: Option<i64>, at: i64| {
        let s = State {
            last,
            part: None,
            wander,
            zombie: None,
            slept: false,
            spot: None,
        };
        record(
            &Order {
                body,
                phase,
                what: Vec::new(),
            },
            &s,
            at,
            0,
        )
    };
    let act = |soul, at| {
        let mut e = rec(soul, Phase::Woken, at, None, at);
        e.envelope.actor = replica::effects::Actor::Soul(soul);
        e.events = None;
        e
    };
    let log = vec![
        rec(a, Phase::Woken, 5, None, 5),
        act(soul_b, 6),
        rec(a, Phase::Wander, 5, Some(3_600_000_005), 3_600_000_005),
        act(soul_b, 9),
        rec(b, Phase::Woken, 7, None, 7),
        part_taken(b, 8),
        act(soul_b, 12),
        part_taken(b, 15),
    ];
    let body_of = |s: Id| (s == soul_b).then_some(b);
    let rebuilt = |effects: &[Effect]| {
        let mut w = WindDown::new(KNOBS);
        w.resume(effects, body_of, [a, b], 20);
        ([a, b].map(|x| w.state(x).copied()), w.next())
    };
    let reduced = wind_carry(&log);
    assert_eq!(
        reduced.len(),
        4,
        "a's and b's last records, b's Soul's last act, the last done in what b is in"
    );
    assert_eq!(rebuilt(&reduced), rebuilt(&log));
    let mut carry = Carry::of(&Sequences::default(), 1, Placed::new(), 0, &[], &reduced);
    assert_eq!(read_carry(&carry.to_bytes()).wind_since, None);
    carry.wind_since = Some(1_795_000_000_000_000);
    let back = read_carry(&carry.to_bytes());
    assert_eq!(back.wind, carry.wind);
    assert_eq!(
        back.wind_since,
        Some(1_795_000_000_000_000),
        "field 7 round-trips"
    );
    let mut w = WindDown::new(KNOBS);
    w.resume(&log, body_of, [a, b], 20);
    let header = crate::checkers::toggles::World::build(1, 1, 0)
        .replica
        .header()
        .clone();
    let carried = carried_effects(
        &header,
        Carry::of(
            &Sequences::default(),
            1,
            Placed::new(),
            0,
            &[],
            &w.carried(),
        )
        .wind,
    )
    .unwrap();
    assert_eq!(rebuilt(&carried), rebuilt(&log));
}

#[test]
fn carry_preserves_fifo_ignores_overlap_and_forgets_ended_orders() {
    let a = Id::new(Scope([0x73; 16]), 1).unwrap();
    let b = Id::new(Scope([0x73; 16]), 2).unwrap();
    let mut active = Vec::new();
    remember_orders(&mut active, &[effect(a, false), effect(b, false)]);
    remember_orders(&mut active, &[effect(a, false)]); // checkpoint/tail overlap is idempotent.
    assert_eq!(
        active.iter().map(|e| e.envelope.node).collect::<Vec<_>>(),
        vec![a, b]
    );
    let carry = Carry::of(&Sequences::default(), 1, Placed::new(), 0, &active, &[]);
    let bytes = carry.to_bytes();
    assert_eq!(read_carry(&bytes).orders, carry.orders);
    let Value::Map(mut old) = decode(&bytes).unwrap().value else {
        panic!("carry")
    };
    old.remove(&5);
    assert!(
        read_carry(&encode(&Value::Map(old)).unwrap())
            .orders
            .is_empty(),
        "older carry reads without orders"
    );
    remember_orders(&mut active, &[effect(a, true)]);
    assert_eq!(
        active.iter().map(|e| e.envelope.node).collect::<Vec<_>>(),
        vec![b],
        "cancelled order cannot restart"
    );
}

/// A carry is read whole or refused by name, as a node's record is (#5211): a build put back after a newer one
/// never restarts a world from part of a carry and checkpoints it again without the rest.
#[test]
fn a_carry_with_a_key_or_a_row_this_build_does_not_read_is_refused() {
    let body = Id::new(Scope([0x73; 16]), 3).unwrap();
    let pose = Pose {
        frame: Frame {
            node: body,
            slot: None,
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::None,
    };
    let mut placed = Placed::new();
    placed.insert(body, (pose, None));
    // #7265: a body moving over, seated, with the place it moves from.
    let over = Id::new(Scope([0xd1; 16]), 2).unwrap();
    placed.insert(over, (pose, Some(sim::controller::Stance::Sit)));
    let carry = Carry {
        sequences: vec![(b"actor".to_vec(), 4, vec![(4, b"frame".to_vec())])],
        next_intent: 9,
        placed,
        held: HeldFrom::from([(over, 2)]),
        tick: 12,
        orders: Vec::new(),
        wind: Vec::new(),
        wind_since: Some(7),
        away: Some(crate::away::Away::default().to_value()),
        pending_setdowns: Vec::new(),
        pending_unread: Vec::new(),
        turns: LiftHistory::default(),
        opened: vec![Reopened {
            id: Id::new(Scope([7; 16]), 8).unwrap(),
            key: b"actor".to_vec(),
            sequence: 5,
            expiry: 90,
            digest: [3; 32],
        }],
    };
    let bytes = carry.to_bytes();
    assert_eq!(
        read_carry(&bytes).to_bytes(),
        bytes,
        "what this build writes it reads back whole, byte for byte"
    );
    assert_eq!(
        read_carry(&bytes).held,
        HeldFrom::from([(over, 2)]),
        "the place a body moving over moves from (#7265)"
    );
    assert_eq!(
        read_carry(&bytes).opened,
        carry.opened,
        "the acts open at the checkpoint (#8311)"
    );
    let with = |change: &dyn Fn(&mut BTreeMap<u64, Value>)| {
        let Value::Map(mut m) = decode(&bytes).unwrap().value else {
            panic!("carry")
        };
        change(&mut m);
        Carry::read(&encode(&Value::Map(m)).unwrap())
    };
    let refused = |read: R<Option<Carry>>, what: &str| {
        let e = read.err().unwrap_or_else(|| panic!("{what} is refused"));
        assert_eq!(e.name, "checkpoint-carry", "{what}");
        e.detail
    };
    let row = |m: &mut BTreeMap<u64, Value>, field: u64, more: Value| {
        let Some(Value::Array(rows)) = m.get_mut(&field) else {
            panic!("rows")
        };
        let Value::Array(r) = &mut rows[0] else {
            panic!("a row")
        };
        r.push(more);
    };
    for field in [
        Value::Array(vec![]),
        Value::Array(vec![Value::Uint(2), Value::Array(vec![])]),
        Value::Array(vec![Value::Uint(1), Value::Array(vec![Value::Uint(1)])]),
    ] {
        refused(
            with(&|m| {
                m.insert(11, field.clone());
            }),
            "a missing or unknown tilt version or malformed record",
        );
    }
    let later_key = with(&|m| {
        // Field 11 is the active tilt record (#9359). 12 is the first key no build reads.
        m.insert(12, Value::Uint(1));
    });
    assert!(refused(later_key, "a later build's key").contains("key 12"));
    refused(
        with(&|m| {
            m.insert(2, Value::Bytes(vec![1]));
        }),
        "a counter of another type",
    );
    refused(
        with(&|m| {
            m.insert(5, Value::Uint(1));
        }),
        "orders of another type",
    );
    refused(
        with(&|m| row(m, 3, Value::Uint(4))),
        "a body's row with a stance this build does not know",
    );
    refused(
        with(&|m| row(m, 1, Value::Uint(0))),
        "a kept answers row of another shape",
    );
    // Not a carry at all: an empty seed (before K18c) and a fork's random seed.
    assert!(Carry::read(b"").unwrap().is_none());
    assert!(Carry::read(&[0xf3; 32]).unwrap().is_none());
}

/// [`restore`] passes a checkpoint over for its carry, as for a record it does not read whole, and gives the one
/// before: every reader of a served world's checkpoints starts from it.
#[test]
fn a_checkpoint_whose_carry_this_build_does_not_read_is_passed_over_for_the_one_before() {
    let zone = Id::new(Scope([0x73; 16]), 0).unwrap();
    let mut tree = replica::tree::Tree::start(zone, name("souls:place"));
    let dir = std::env::temp_dir().join(format!("souls-carry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let version = Version {
        lineage: Scope([0x73; 16]),
        zone,
        epoch: 1,
        sequence: 1,
    };
    let old = Carry::of(&Sequences::default(), 5, Placed::new(), 3, &[], &[]).to_bytes();
    let Value::Map(mut later) = decode(&old).unwrap().value else {
        panic!("carry")
    };
    later.insert(8, Value::Uint(1));
    let later = encode(&Value::Map(later)).unwrap();
    let mut taken = Checkpoints::open(&dir, 1, Blobs::default()).unwrap();
    taken.take(&mut tree, version, 1, &old).unwrap();
    taken.take(&mut tree, version, 2, &later).unwrap();
    taken.wait().unwrap();
    drop(taken);
    let r = restore(&dir).unwrap().expect("the one before");
    assert_eq!(r.root.record, 1);
    assert_eq!(r.rejected.len(), 1);
    assert_eq!(r.rejected[0].1.name, "checkpoint-carry");
    assert_eq!(read_carry(&r.root.seed).next_intent, 5);
    assert_eq!(
        checkpoint::restore(&dir).unwrap().unwrap().root.record,
        2,
        "read without the carry's check, the newest"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

fn read_carry(bytes: &[u8]) -> Carry {
    Carry::read(bytes).unwrap().expect("a carry")
}
