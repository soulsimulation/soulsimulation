//! Intents and the protocol (Engine v2 T10, #2664; `v2/docs/intents.md`). The WASM build gives the same goldens in the
//! `intents-goldens` step of `v2/tools/ci.sh`.

use replica::effects::fixture_bytes;
use replica::encode::{Value, decode, encode, to_hex};
use replica::intents::{
    Checker, FIXTURES, Hello, INTENT_MOST, Intent, Kind, PROTOCOL, answer_hello, build_hash,
    intents_goldens,
};

const GOLDENS: &str = include_str!("../fixtures/intents/goldens.txt");

fn intent(name: &str) -> (Vec<u8>, Intent) {
    let (_, text) = FIXTURES
        .iter()
        .find(|(n, _)| *n == name)
        .expect("a fixture");
    let bytes = fixture_bytes(text).expect("bytes");
    let i = Intent::read(&bytes).expect("an intent");
    (bytes, i)
}

#[test]
fn a1_golden_envelopes_for_every_kind_of_intent() {
    let want = [
        ("act", Kind::Act),
        ("move", Kind::Move),
        ("fallbacks", Kind::Act),
        ("hold", Kind::Order),
        ("follow", Kind::Order),
        ("queue", Kind::Order),
        ("cancel", Kind::Cancel),
        ("replace", Kind::Act),
        ("edit", Kind::Edit),
        ("reflex", Kind::Act),
    ];
    for (name, kind) in want {
        let (bytes, i) = intent(name);
        let again = encode(&i.to_value()).expect("bytes");
        println!(
            "{name:<9} {kind:?}: {} bytes, fallbacks {}, replaces {:?}, re-encodes to its bytes: {}",
            bytes.len(),
            i.fallbacks.len(),
            i.replaces,
            again == bytes
        );
        assert_eq!(i.kind(), Ok(kind));
        assert_eq!(again, bytes);
    }
    let got = intents_goldens();
    if std::env::var_os("INTENTS_WRITE_GOLDENS").is_some() {
        std::fs::write("fixtures/intents/goldens.txt", &got).expect("written");
    }
    assert_eq!(
        got, GOLDENS,
        "the natively built goldens differ from fixtures/intents/goldens.txt"
    );
    println!(
        "native: equal to fixtures/intents/goldens.txt ({} lines)",
        got.lines().count()
    );
}

#[test]
fn a2_an_old_client_reads_a_version_refusal_naming_both_versions() {
    let build = build_hash(b"a world's pinned build");
    let old = Hello {
        protocol: PROTOCOL,
        build: build.clone(),
        refused: None,
        other: None,
    }
    .to_bytes()
    .expect("bytes");
    let reply = answer_hello(&old, PROTOCOL + 1, &build).expect("an answer");
    // The client's own reader: the first frame never changes, so the same code reads any later world's.
    let read = Hello::read(&reply).expect("decodes");
    println!(
        "a client on {PROTOCOL} meets a world on {}: {} -> refused {:?}",
        PROTOCOL + 1,
        to_hex(&reply),
        read.refused
    );
    assert_eq!(read.refused, Some((PROTOCOL, PROTOCOL + 1)));
    assert_eq!(read.build, build);
    let same =
        Hello::read(&answer_hello(&old, PROTOCOL, &build).expect("an answer")).expect("decodes");
    assert_eq!(same.refused, None);
    // A refusal of another kind, from a later world, is read by its name.
    let later = Hello {
        protocol: PROTOCOL + 1,
        build: build.clone(),
        refused: None,
        other: Some(replica::encode::Name::new("souls:world-asleep").expect("a name")),
    }
    .to_bytes()
    .expect("bytes");
    let read = Hello::read(&later).expect("decodes");
    assert_eq!(
        read.other.as_ref().map(|n| n.as_str()),
        Some("souls:world-asleep")
    );
}

#[test]
fn a3_a_checker_loads_only_when_its_bytes_match_the_build_asked_for() {
    // The smallest WASM module: the header and nothing else, so no imports.
    let module = b"\0asm\x01\0\0\0".to_vec();
    let want = build_hash(&module);
    let ok = Checker::load(&module, &want).map(|c| to_hex(&c.build));
    println!("asked {}: {ok:?}", to_hex(&want));
    assert!(ok.is_ok());
    let other = build_hash(b"another build");
    let r = Checker::load(&module, &other).map_err(|r| r.name);
    println!("asked another build: {r:?}");
    assert_eq!(r, Err("checker-not-the-build"));
    // A module that imports anything (section 2, one import of `env.f`, a function of type 0) is refused.
    let mut importing = module.clone();
    importing.extend([2, 7, 1, 3, b'e', b'n', b'v', 1, b'f']);
    importing.extend([0, 0]);
    importing[9] = 9;
    let r = Checker::load(&importing, &build_hash(&importing)).map_err(|r| r.name);
    println!("a module with an import: {r:?}");
    assert_eq!(r, Err("checker-has-imports"));
    let r = Checker::load(b"not wasm", &build_hash(b"not wasm")).map_err(|r| r.name);
    assert_eq!(r, Err("checker-not-wasm"));
}

#[test]
fn a4_an_order_outside_the_list_and_an_oversized_intent_are_refused_by_name() {
    let (bytes, _) = intent("hold");
    let Value::Map(mut m) = decode(&bytes).expect("decodes").value else {
        panic!("a map")
    };
    m.insert(
        2,
        Value::Text(replica::encode::Name::new("souls:wait").expect("a name")),
    );
    let wait = encode(&Value::Map(m.clone())).expect("bytes");
    let r = Intent::read(&wait).map_err(|r| (r.name, r.detail));
    println!("souls:wait: {r:?}");
    assert_eq!(r.map_err(|r| r.0), Err("order-unknown"));
    // A start time or a condition has no field.
    let mut later = m.clone();
    later.insert(
        2,
        Value::Text(replica::encode::Name::new("souls:hold").expect("a name")),
    );
    later.insert(12, Value::Uint(1_000_000));
    let r = Intent::read(&encode(&Value::Map(later)).expect("bytes")).map_err(|r| r.name);
    assert_eq!(r, Err("intent-not-a-record"));
    // Over the limit, refused before parsing: these bytes are not even CBOR.
    let big = vec![0xff_u8; usize::try_from(INTENT_MOST).expect("small") + 1];
    let r = Intent::read(&big).map_err(|r| (r.name, r.detail));
    println!("{} bytes of 0xff: {r:?}", big.len());
    assert_eq!(r.map_err(|r| r.0), Err("intent-too-large"));
    // Each refusal of the kinds' shapes, by name.
    let with = |name: &str, k: u64, v: Value| {
        let (bytes, _) = intent(name);
        let Value::Map(mut m) = decode(&bytes).expect("decodes").value else {
            panic!("a map")
        };
        m.insert(k, v);
        Intent::read(&encode(&Value::Map(m)).expect("bytes")).map_err(|r| r.name)
    };
    let verb = |t: &str| Value::Text(replica::encode::Name::new(t).expect("a name"));
    let fb = |t: &str| Value::Array(vec![Value::Map([(2, verb(t))].into())]);
    for (what, got, want) in [
        (
            "an order as a fallback",
            with("act", 9, fb("souls:wait")),
            "fallback-not-an-act",
        ),
        (
            "a hold as a fallback",
            with("act", 9, fb("souls:hold")),
            "fallback-not-an-act",
        ),
        (
            "fallbacks on an order",
            with("hold", 9, fb("eden:sit")),
            "fallbacks-not-on-an-act",
        ),
        (
            "a cancel with a target",
            with(
                "cancel",
                3,
                Value::Array(vec![Value::Bytes(vec![0xee; 16]), Value::Uint(8)]),
            ),
            "cancel-not-bare",
        ),
        (
            "a Soul naming a body",
            with(
                "act",
                11,
                Value::Array(vec![Value::Bytes(vec![0xee; 16]), Value::Uint(40)]),
            ),
            "body-not-a-creators",
        ),
        (
            "a basis that is not a version",
            with(
                "act",
                6,
                Value::Array(vec![
                    Value::Uint(1),
                    Value::Uint(2),
                    Value::Uint(3),
                    Value::Uint(4),
                ]),
            ),
            "intent-not-a-record",
        ),
    ] {
        println!("{what}: {got:?}");
        assert_eq!(got, Err(want), "{what}");
    }
    let (bytes, _) = intent("follow");
    let Value::Map(mut m) = decode(&bytes).expect("decodes").value else {
        panic!("a map")
    };
    m.remove(&11);
    let r = Intent::read(&encode(&Value::Map(m)).expect("bytes")).map_err(|r| r.name);
    assert_eq!(r, Err("creator-without-body"));
    let (bytes, _) = intent("queue");
    let Value::Map(mut m) = decode(&bytes).expect("decodes").value else {
        panic!("a map")
    };
    m.remove(&3);
    let r = Intent::read(&encode(&Value::Map(m)).expect("bytes")).map_err(|r| r.name);
    assert_eq!(r, Err("order-without-target"));
    // Five fallbacks are more than the bound.
    let (bytes, _) = intent("fallbacks");
    let Value::Map(mut f) = decode(&bytes).expect("decodes").value else {
        panic!("a map")
    };
    let Some(Value::Array(a)) = f.get(&9).cloned() else {
        panic!("fallbacks")
    };
    f.insert(9, Value::Array(a.iter().cycle().take(5).cloned().collect()));
    let r = Intent::read(&encode(&Value::Map(f)).expect("bytes")).map_err(|r| r.name);
    assert_eq!(r, Err("fallbacks-too-many"));
}

/// G1b (#3362), rule 15: the edit golden reads to its batch of four operations, its basis as the planned version, and
/// writes back to the same parameters; answers to every other kind keep their bytes (fields 6 and 7 left out).
#[test]
fn g1b_an_edit_reads_to_its_batch_and_other_answers_keep_their_bytes() {
    use replica::edit::Op;
    use replica::edit::wire::{edit_of, parameters};
    use replica::effects::Actor;
    use replica::ids::{Id, Scope};
    use replica::intents::Answer;
    let (_, i) = intent("edit");
    let id = Id::new(Scope([9; 16]), 1).expect("an id");
    let e = edit_of(&i, id).expect("an edit");
    let kinds: Vec<&str> = e
        .ops
        .iter()
        .map(|o| match o {
            Op::Place { .. } => "place",
            Op::Move { .. } => "move",
            Op::Set { .. } => "set",
            Op::Remove { .. } => "remove",
            Op::Doorway { .. } => "doorway",
            Op::Link { .. } => "link",
            Op::Rows { .. } => "rows",
            Op::RowsOut { .. } => "rows-out",
            Op::LinkOut { .. } => "link-out",
        })
        .collect();
    println!(
        "edit: actor {:?}, planned {}, ops {kinds:?}",
        e.actor, e.planned
    );
    assert_eq!(kinds, ["place", "move", "set", "remove"]);
    assert_eq!((e.planned, e.intent), (42, id));
    assert!(matches!(e.actor, Actor::Creator(_)));
    assert!(
        matches!(&e.ops[0], Op::Place { kind, .. } if kind.as_str().starts_with("souls:crate@1220"))
    );
    assert_eq!(parameters(&e.ops), i.parameters);
    // A Soul's edit reads too: the world, not the decoder, refuses it (`edit.not-the-creator`).
    let mut soul = i.clone();
    soul.actor = Actor::Soul(Id::new(Scope([0xdd; 16]), 100).expect("an id"));
    let bytes = encode(&soul.to_value()).expect("bytes");
    assert_eq!(Intent::read(&bytes).map(|s| s.kind()), Ok(Ok(Kind::Edit)));
    // A receipt without names and a refusal without an operation are the answers they were.
    let keys = |a: &Answer| match a.to_value() {
        Value::Map(m) => m.keys().copied().collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let receipt = Answer::Receipt {
        actor: e.actor,
        sequence: 1,
        intent: id,
        entries: vec![3],
        names: Default::default(),
    };
    let refused = Answer::Refused {
        actor: e.actor,
        sequence: 1,
        reason: replica::encode::Name::new("act.refused").expect("a name"),
        now: i.basis.clone(),
        changed: Vec::new(),
        op: None,
        detail: None,
        stand: None,
        next: None,
        said: None,
    };
    assert_eq!(keys(&receipt), [1, 2, 3, 4, 5]);
    assert_eq!(keys(&refused), [1, 2, 3, 4, 5]);
}

#[test]
fn g1f_doorway_wire_roundtrip_keeps_owned_geometry_under_strict_i2() {
    use replica::edit::wire::{parameters, read};
    use replica::edit::{Op, Ref};
    use replica::ids::{Id, Scope};
    let node = |n| Ref::Node(Id::new(Scope([0xdd; 16]), n).unwrap());
    let row = |n| Value::Array(vec![Value::Uint(n); 9]);
    let ops = vec![Op::Doorway {
        name: 7,
        door: node(1),
        from: node(2),
        to: node(3),
        at: [-500, 0],
        yaw: 90000,
        width: 1200,
        height: 2100,
        wall: node(4),
        closed: vec![row(1)],
        open: vec![row(2), row(3)],
    }];
    let (_, mut i) = intent("edit");
    i.parameters = parameters(&ops);
    let bytes = encode(&i.to_value()).unwrap();
    let decoded = replica::intent_decode::decode(&bytes).unwrap();
    assert_eq!(read(&decoded.parameters).unwrap(), ops);
    let Value::Array(batch) = i.parameters.get_mut(&1).unwrap() else {
        panic!("batch")
    };
    let Value::Map(op) = &mut batch[0] else {
        panic!("operation")
    };
    op.insert(11, Value::Uint(0));
    assert!(replica::intent_decode::decode(&encode(&i.to_value()).unwrap()).is_err());
}

#[test]
fn link_wire_roundtrip_keeps_its_row_owner_and_door_under_strict_i2() {
    use replica::edit::wire::{parameters, read};
    use replica::edit::{Op, Ref};
    use replica::ids::{Id, Scope};
    use replica::world_model::End;
    let node = |n| Ref::Node(Id::new(Scope([0xdd; 16]), n).unwrap());
    // A stair's row: its kind, then numbers, then its line's points (3 deep inside the operation).
    let row = vec![
        Value::Text(replica::encode::Name::new("eden:stairs").unwrap()),
        Value::Uint(1),
        Value::Array(vec![Value::Array(vec![Value::Uint(5), Value::Nint(4)])]),
    ];
    for (owner, door) in [(End::First, Some(Ref::New(3))), (End::Second, None)] {
        let ops = vec![Op::Link {
            name: 7,
            ty: replica::encode::Name::new("eden:stairs").unwrap(),
            ends: [node(1), node(2)],
            owner,
            field: 21,
            row: row.clone(),
            door,
            bare: false,
        }];
        let (_, mut i) = intent("edit");
        i.parameters = parameters(&ops);
        let decoded = replica::intent_decode::decode(&encode(&i.to_value()).unwrap()).unwrap();
        assert_eq!(read(&decoded.parameters).unwrap(), ops);
    }
    // A bare link (racks lane C, a creator's joint): its mark is key 9, read back as written.
    let bare = vec![Op::Link {
        name: 7,
        ty: replica::encode::Name::new("mars:joint").unwrap(),
        ends: [node(1), node(2)],
        owner: End::First,
        field: 0,
        row: Vec::new(),
        door: None,
        bare: true,
    }];
    let (_, mut i) = intent("edit");
    i.parameters = parameters(&bare);
    let decoded = replica::intent_decode::decode(&encode(&i.to_value()).unwrap()).unwrap();
    assert_eq!(read(&decoded.parameters).unwrap(), bare);
}

/// #12248: a district plan's road travels with its points in its own row; in a list of their own they are one level too
/// deep for any intent.
#[test]
fn i12248_a_plan_with_a_road_fits_an_intent() {
    use replica::edit::claims::F_DISTRICTS;
    use replica::edit::wire::{parameters, read};
    use replica::edit::{Op, Ref};
    use replica::ids::{Id, Scope};
    let text = |t: &str| Value::Text(replica::encode::Name::new(t).unwrap());
    let points = vec![Value::Uint(5_000); 4];
    let plan = |own: Vec<Value>| {
        let mut road = vec![text("road:main"), Value::Uint(6_000)];
        road.extend(own);
        let mut plot = vec![text("p:a")];
        plot.extend(vec![Value::Uint(2_000); 5]);
        vec![Op::Set {
            node: Ref::Node(Id::new(Scope([0xdd; 16]), 1).unwrap()),
            field: F_DISTRICTS,
            to: Value::Array(vec![Value::Array(vec![
                text("d:market"),
                text("title:market"),
                Value::Array(vec![Value::Array(plot)]),
                Value::Array(vec![Value::Array(road)]),
                Value::Array(vec![Value::Array(vec![text("p:a")])]),
            ])]),
        }]
    };
    let sent = |ops: &[Op]| {
        let (_, mut i) = intent("edit");
        i.parameters = parameters(ops);
        replica::intent_decode::decode(&encode(&i.to_value()).unwrap())
    };
    let ops = plan(points.clone());
    assert_eq!(read(&sent(&ops).unwrap().parameters).unwrap(), ops);
    let before = sent(&plan(vec![Value::Array(points)])).unwrap_err();
    assert_eq!(before.name, "intent.too-deep", "{}", before.detail);
}

/// #3728: a rows operation (a land edit's changed tiles) keeps its node, field and rows on the wire, and merges each
/// row over the one with its first two values, adding the rest after.
#[test]
fn rows_wire_roundtrip_and_merge_by_first_two_values() {
    use replica::edit::wire::{parameters, read};
    use replica::edit::{Op, Ref, merged_rows};
    use replica::ids::{Id, Scope};
    let tile = |x: u64, z: u64, h: u8| {
        Value::Array(vec![
            Value::Uint(x),
            Value::Uint(z),
            Value::Bytes(vec![h; 4]),
            Value::Bytes(vec![0]),
        ])
    };
    let ops = vec![Op::Rows {
        node: Ref::Node(Id::new(Scope([0xdd; 16]), 1).unwrap()),
        field: 25,
        rows: vec![tile(1, 0, 9), tile(2, 0, 9)],
    }];
    let (_, mut i) = intent("edit");
    i.parameters = parameters(&ops);
    let decoded = replica::intent_decode::decode(&encode(&i.to_value()).unwrap()).unwrap();
    assert_eq!(read(&decoded.parameters).unwrap(), ops);
    let now = Value::Array(vec![tile(0, 0, 1), tile(1, 0, 1)]);
    assert_eq!(
        merged_rows(Some(&now), &[tile(1, 0, 9), tile(2, 0, 9)]),
        Some(Value::Array(vec![
            tile(0, 0, 1),
            tile(1, 0, 9),
            tile(2, 0, 9)
        ]))
    );
    assert_eq!(
        merged_rows(Some(&Value::Uint(3)), &[tile(1, 0, 9)]),
        None,
        "not a field of rows"
    );
    assert_eq!(
        merged_rows(Some(&now), &[Value::Array(vec![Value::Uint(1)])]),
        None,
        "a row of one value"
    );
    assert_eq!(merged_rows(None, &[tile(1, 0, 9)]), None, "no field");
}

/// The checker artifact itself (rule 13): when CI has built it (`CHECKER_WASM`, the `checker-artifact` step of
/// `v2/tools/ci.sh`), it loads by its own hash. Without the variable this test says so and checks nothing.
#[test]
fn the_built_checker_artifact_loads_by_its_hash() {
    let Some(path) = std::env::var_os("CHECKER_WASM") else {
        println!("CHECKER_WASM is not set: the checker-artifact step of v2/tools/ci.sh runs this");
        return;
    };
    let bytes = std::fs::read(&path).expect("the checker artifact");
    let want = build_hash(&bytes);
    let r = Checker::load(&bytes, &want).map(|c| to_hex(&c.build));
    println!("{} bytes: {r:?}", bytes.len());
    assert!(r.is_ok(), "{r:?}");
}

/// #3764: a reflex is marked (field 12 is 1) and an agent's act is not; a reflex is not its agent acting, and a
/// marker other than 1 is refused.
#[test]
fn reflex_a1_a_reflex_is_marked_and_an_agents_act_is_not() {
    let (act_bytes, act) = intent("act");
    let (reflex_bytes, reflex) = intent("reflex");
    assert!(!act.reflex && act.agent_act(), "an agent's act: unmarked");
    assert!(reflex.reflex && !reflex.agent_act(), "a reflex: marked");
    // The same act but for the marker, which is the envelope's last field: `12: 1`, two bytes, and one more field.
    assert_eq!(reflex_bytes[0], act_bytes[0] + 1);
    assert_eq!(&reflex_bytes[1..reflex_bytes.len() - 2], &act_bytes[1..]);
    assert_eq!(&reflex_bytes[reflex_bytes.len() - 2..], &[0x0c, 0x01]);
    let mut unmarked = reflex.clone();
    unmarked.reflex = false;
    assert_eq!(unmarked, act);
    // Only `1` marks a reflex: `12: 0` and `12: 2` are not records.
    for bad in [0x00, 0x02] {
        let mut b = reflex_bytes.clone();
        *b.last_mut().expect("a byte") = bad;
        let r = Intent::read(&b).expect_err("refused");
        assert_eq!(r.name, "intent-not-a-record", "12: {bad}");
    }
    println!(
        "reflex: {} (an agent's act: {})",
        to_hex(&reflex_bytes),
        to_hex(&act_bytes)
    );
}

/// #3695: over the frame limit, only a creator's edit is read (a landform's ground tiles), up to `BULK_MOST`; the same
/// bytes from a Soul, or a creator's edit over `BULK_MOST`, are `intent-too-large`.
#[test]
fn a_creators_bulk_edit_is_read_over_the_frame_limit_and_nothing_else_is() {
    use replica::edit::wire::{VERB, parameters};
    use replica::edit::{Op, Ref};
    use replica::effects::Actor;
    use replica::encode::Name;
    use replica::ids::{Id, Scope, Version};
    use replica::intents::BULK_MOST;
    let ground = Id::new(Scope([0x0a; 16]), 3).expect("an id");
    let edit = |actor: Actor, bytes: usize| {
        let ops = [Op::Set {
            node: Ref::Node(ground),
            field: 25,
            to: Value::Array(vec![Value::Bytes(vec![7; bytes])]),
        }];
        let i = Intent {
            actor,
            verb: Name::new(VERB).expect("a name"),
            target: None,
            parameters: parameters(&ops),
            sequence: 1,
            basis: Version {
                lineage: Scope([0x0a; 16]),
                zone: Id::new(Scope([0x0a; 16]), 0).expect("an id"),
                epoch: 1,
                sequence: 1,
            }
            .to_value(),
            expiry: i64::MAX,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        encode(&i.to_value()).expect("bytes")
    };
    let creator = Actor::Creator(Id::new(Scope([0xc0; 16]), 1).expect("an id"));
    let soul = Actor::Soul(Id::new(Scope([0x50; 16]), 1).expect("an id"));
    let tiles = edit(creator, 64 << 10);
    assert!(tiles.len() as u64 > INTENT_MOST);
    let read = Intent::read(&tiles).expect("a creator's bulk edit is read");
    assert_eq!(read.actor, creator);
    let r = Intent::read(&edit(soul, 64 << 10)).map_err(|r| r.name);
    assert_eq!(r.err(), Some("intent-too-large"), "a Soul's is not");
    let over = edit(creator, usize::try_from(BULK_MOST).expect("small"));
    assert_eq!(
        Intent::read(&over).map_err(|r| r.name).err(),
        Some("intent-too-large")
    );
    // The gateway's creator route reads it the same way; its socket keeps the frame limit.
    assert!(replica::intent_decode::decode_bulk(&tiles).is_ok());
    assert_eq!(
        replica::intent_decode::decode(&tiles)
            .map_err(|r| r.name)
            .err(),
        Some("intent.too-large")
    );
}

/// #9085: words over the cap keep their next step whole. The part before `; next: ` is cut at a word and marked; only
/// a step over the cap alone is cut, at a word, with the mark.
#[test]
fn i9085_a_cut_answer_keeps_its_next_step_whole() {
    use replica::intents::{CUT_MARK, DETAIL_MOST, answer_detail};
    // Under the cap: as said.
    let short = "too far: 12500 mm; next: walk to (1, 2) mm";
    assert_eq!(answer_detail(short).as_deref(), Some(short));
    // Over, with a step: the why cut at a word and marked, the step whole.
    let step = "; next: stand at (-1250000, 3000) mm and ask again";
    let why = "the kind's own words, ".repeat(20);
    let said = answer_detail(&format!("{why}{step}")).unwrap();
    assert!(said.len() <= DETAIL_MOST, "{said}");
    assert!(said.ends_with(&format!("{CUT_MARK}{step}")), "{said}");
    let before = said.strip_suffix(&format!("{CUT_MARK}{step}")).unwrap();
    assert!(
        why.starts_with(before) && why[before.len()..].starts_with([' ', ',']),
        "cut at a word: {before:?}"
    );
    // The step alone over: the words before it left out, the step cut at a word and marked.
    let long_step = format!("; next: {}", "walk around the yard ".repeat(15));
    let said = answer_detail(&format!("why{long_step}")).unwrap();
    assert!(said.len() <= DETAIL_MOST, "{said}");
    assert!(
        said.starts_with("next: walk around") && said.ends_with(&format!("yard{CUT_MARK}")),
        "{said}"
    );
    // A step with no room for the mark before it, `next: <step>` exactly 240 bytes: said alone, whole (R97).
    let fits = format!("next: {}", "a".repeat(DETAIL_MOST - "next: ".len()));
    assert_eq!(fits.len(), DETAIL_MOST);
    assert_eq!(
        answer_detail(&format!("why; {fits}")).as_deref(),
        Some(fits.as_str())
    );
    // A multi-byte character where the words before a step are cut: left out whole, the step kept.
    let step = "; next: walk";
    let room = DETAIL_MOST - step.len() - CUT_MARK.len();
    let said = answer_detail(&format!("{}µm more{step}", "a".repeat(room - 1))).unwrap();
    assert!(said.len() <= DETAIL_MOST, "{said}");
    assert_eq!(said, format!("{}{CUT_MARK}{step}", "a".repeat(room - 1)));
    // No step: cut at a word, marked.
    let said = answer_detail(&"one two three ".repeat(30)).unwrap();
    assert!(
        said.len() <= DETAIL_MOST && said.ends_with(&format!("three{CUT_MARK}")),
        "{said}"
    );
}

/// A refusal in its parts: the detail says them in one, its own step whole when it is cut, and field 13
/// says each apart.
#[test]
fn a_refusals_own_step_and_the_kinds_words_are_apart() {
    use replica::intents::{CUT_MARK, DETAIL_MOST, Said};
    let own = "the old bell is worn; next: stand by the old door";
    let said = |own: String, step: Option<&str>| Said {
        what: "its rung is yes; it must be no".into(),
        own: Some(own),
        then: "; its rung becomes no in 90 s, by the world's fade".into(),
        step: step.map(str::to_owned),
        ..Said::default()
    };
    let short = said(own.into(), Some("stop"));
    assert_eq!(
        short.detail().as_deref(),
        Some(
            "its rung is yes; it must be no: the old bell is worn; next: stand by the old door; its rung becomes no in \
             90 s, by the world's fade; next: stop"
        )
    );
    assert_eq!(short.detail(), Some(short.words()));
    // #11558: words of somebody else's stand in quotes there, and bare apart.
    let theirs = Said {
        what: "this world's own rule one_each says no".into(),
        own: Some("One each.".into()),
        quoted: true,
        step: Some("ask again later".into()),
        ..Said::default()
    };
    let words = "this world's own rule one_each says no: \"One each.\"; next: ask again later";
    assert_eq!(theirs.detail().as_deref(), Some(words));
    let Value::Map(apart) = theirs.to_value() else {
        panic!("a map")
    };
    assert_eq!(apart.get(&2), Some(&Value::Bytes(b"One each.".to_vec())));
    assert_eq!(Said::of(Some(&short), &short.words()), Some(&short));
    assert_eq!(Said::of(Some(&short), "other words"), None);
    // Cut: the step is the world's own, or none.
    let long = format!("{}{own}", "worn and old, ".repeat(20));
    let cut = said(long.clone(), Some("stop")).detail().unwrap();
    assert!(
        cut.len() <= DETAIL_MOST && cut.ends_with(&format!("{CUT_MARK}; next: stop")),
        "{cut}"
    );
    let none = said(long.clone(), None).detail().unwrap();
    assert!(
        none.len() <= DETAIL_MOST && none.ends_with(CUT_MARK),
        "{none}"
    );
    assert!(!none.contains("next:"), "{none}");
    // Field 13: each part at most the detail's most, on one line, an empty one left out.
    let Value::Map(m) = said(long, Some("stop\nnow")).to_value() else {
        panic!("a map")
    };
    let text = |n: u64| match m.get(&n) {
        Some(Value::Bytes(b)) => Some(String::from_utf8(b.clone()).unwrap()),
        _ => None,
    };
    assert_eq!(text(1).as_deref(), Some("its rung is yes; it must be no"));
    assert!(text(2).is_some_and(|s| s.len() <= DETAIL_MOST && s.ends_with(CUT_MARK)));
    assert_eq!(text(4).as_deref(), Some("stop now"));
    let Value::Map(bare) = Said::default().to_value() else {
        panic!("a map")
    };
    assert!(bare.is_empty());
}

#[test]
fn a_refusals_detail_is_printable_one_line_and_at_most_240_bytes_cut_with_a_mark() {
    use replica::intents::{Answer, DETAIL_MOST, answer_detail};
    assert_eq!(answer_detail(""), None);
    assert_eq!(answer_detail(" \n\t "), None, "nothing printable left");
    assert_eq!(
        answer_detail("too far:\nwalk\tup\u{7}first").as_deref(),
        Some("too far: walk up first"),
        "control characters are spaces"
    );
    // 239 ASCII bytes and a two-byte µ, one word: cut at a character, the mark (3 bytes) in the last 3 of the 240.
    let cut = answer_detail(&format!("{}µm", "a".repeat(DETAIL_MOST - 1))).unwrap();
    assert_eq!(cut, format!("{}…", "a".repeat(DETAIL_MOST - 3)));
    // 238 bytes and a µ fit exactly.
    let fits = answer_detail(&format!("{}µ", "a".repeat(DETAIL_MOST - 2))).unwrap();
    assert_eq!(fits.len(), DETAIL_MOST);
    // A refusal with one carries it as field 8, bytes; without one, no field 8.
    let fields = |detail| match (Answer::Refused {
        actor: replica::effects::Actor::World,
        sequence: 1,
        reason: replica::encode::Name::new("together.too-far").unwrap(),
        now: Value::Uint(0),
        changed: Vec::new(),
        op: None,
        detail,
        stand: None,
        next: None,
        said: None,
    })
    .to_value()
    {
        Value::Map(m) => m,
        _ => panic!("a map"),
    };
    assert_eq!(
        fields(answer_detail("2 m apart")).get(&8),
        Some(&Value::Bytes(b"2 m apart".to_vec()))
    );
    assert!(!fields(None).contains_key(&8));
}

/// #9480: a refusal's next step is the answer's field 10: an act with the thing it is done on and its arguments (left out
/// when it takes none), or a wait in seconds; with none the refusal has no field 10, so the bytes it had before.
#[test]
fn i9480_a_refusals_next_step_is_field_10() {
    use replica::encode::Name;
    use replica::ids::{Id, Scope};
    use replica::intents::{Answer, NextStep, StepArg};
    let id = |n| Id::new(Scope([0x94; 16]), n).unwrap();
    let name = |t: &str| Name::new(t).unwrap();
    let text = |t: &str| Value::Text(name(t));
    let field = |next: Option<NextStep>| {
        let answer = Answer::Refused {
            actor: replica::effects::Actor::World,
            sequence: 1,
            reason: name("field_differs"),
            now: Value::Uint(0),
            changed: Vec::new(),
            op: None,
            detail: None,
            stand: None,
            next: next.map(Box::new),
            said: None,
        };
        match decode(&encode(&answer.to_value()).unwrap()).unwrap().value {
            Value::Map(m) => m.get(&10).cloned(),
            _ => panic!("a map"),
        }
    };
    let act = |args: Vec<(&str, StepArg)>| NextStep::Act {
        act: name("stow"),
        this: id(1),
        args: args.into_iter().map(|(k, v)| (name(k), v)).collect(),
    };
    assert_eq!(field(None), None);
    let bare = [(1, text("stow")), (2, id(1).to_value())];
    assert_eq!(
        field(Some(act(vec![]))),
        Some(Value::Map(bare.clone().into()))
    );
    let args = vec![
        ("thing", StepArg::Thing(id(2))),
        ("bay", StepArg::Name(name("bay_middle"))),
        ("count", StepArg::Int(2)),
    ];
    let pair = |k: &str, v| Value::Array(vec![text(k), v]);
    let told = Value::Array(vec![
        pair("bay", text("bay_middle")),
        pair("count", Value::Uint(2)),
        pair("thing", id(2).to_value()),
    ]);
    let mut full = std::collections::BTreeMap::from(bare);
    full.insert(3, told);
    assert_eq!(field(Some(act(args))), Some(Value::Map(full)));
    let wait = Value::Map([(4, Value::Uint(5))].into());
    assert_eq!(field(Some(NextStep::Wait { s: 5 })), Some(wait));
}

/// #10067: what to look for first is field 10 too, by two keys no other step has: the kinds that would do, in the order
/// the code that refused gave them, and where the act takes one from. It names no id, so nothing of it is kept from anybody.
#[test]
fn i10067_a_thing_to_look_for_is_told_by_its_kinds_and_its_set() {
    use replica::encode::Name;
    use replica::intents::{FindIn, NextStep};
    let name = |t: &str| Name::new(t).unwrap();
    for (set, said) in [
        (FindIn::Held, "held"),
        (FindIn::Here, "here"),
        (FindIn::This, "this"),
    ] {
        let step = NextStep::find(["eden:tap", "eden:sink"], set).expect("two kinds");
        assert_eq!(step.ids().count(), 0);
        let kinds = ["eden:tap", "eden:sink"].map(|k| Value::Text(name(k)));
        let wire = Value::Map(
            [
                (5, Value::Array(kinds.into())),
                (6, Value::Text(name(said))),
            ]
            .into(),
        );
        assert_eq!(step.to_value(), wire);
        assert_eq!(decode(&encode(&wire).unwrap()).unwrap().value, wire);
        assert_eq!(NextStep::find([], set), None);
    }
}

/// #8833: a refusal's place to stand is the answer's field 9, read back as it was written, with its height and with
/// a point on the far side of an axis; left out, the refusal has the bytes it had before the field was known (the
/// hex below is main's, from before it), so a client that never heard of the field sees nothing new. Words cut at 240
/// bytes leave the field whole, and words and fact come from the one value.
#[test]
fn i8833_a_refusals_place_to_stand_is_field_9_and_without_one_the_bytes_are_as_before() {
    use replica::effects::Actor;
    use replica::ids::{Id, Scope};
    use replica::intents::{Answer, DETAIL_MOST, Stand, answer_detail, stand_words};
    let node = Id::new(Scope([0x5a; 16]), 7).unwrap();
    let refused_by = |reason: &str, detail: Option<String>, stand| Answer::Refused {
        actor: Actor::Soul(Id::new(Scope([0x11; 16]), 3).unwrap()),
        sequence: 9,
        reason: replica::encode::Name::new(reason).unwrap(),
        now: Value::Uint(4),
        changed: Vec::new(),
        op: None,
        detail,
        stand,
        next: None,
        said: None,
    };
    let refused = |detail, stand| refused_by("out-of-reach", detail, stand);
    let words = answer_detail("12500 mm to where it would be put down, reach 1500 mm");
    let bare = encode(&refused(words.clone(), None).to_value()).unwrap();
    // The frames `{1: version, 2: answer}` of fixtures/intents/stand.txt: the first is the refusal as main framed it
    // before the field, the second the same with a place. The kit reads both (ci.sh `stand-frames`). The third and
    // fourth are a rider's (#8988): a real `setdown.frame`, its words and its fact as the world gave them to a Soul in
    // a big wheel's gondola under way (worldd's `setdown` test `i8827_a_rider_sets_a_thing_down_only_at_the_stops_
    // where_one_gets_off`), the fact once with key 4 alone (carried there) and once, as it was, with keys 3 and 4.
    let frame = |reason: &str, words: &Option<String>, stand| {
        let answer = refused_by(reason, words.clone(), stand).to_value();
        let f = Value::Map([(1, Value::Uint(4)), (2, answer)].into());
        to_hex(&encode(&f).unwrap())
    };
    let told = Stand {
        on: node,
        at: [1_250_000, 0, -14_000_000],
        again: true,
        carried: false,
    };
    let wheel = Id::new(Scope([0x7d; 16]), 22).unwrap();
    let rider_words = answer_detail(
        "7d:22 is under way with you on it; next: get off at its next stop, by (-41000, 36400) mm, then ask again",
    );
    let carried = |again| Stand {
        on: wheel,
        at: [-2_000_000, 0, 2_400_000],
        again,
        carried: true,
    };
    let stands = [None, Some(told), Some(carried(false)), Some(carried(true))];
    let frames: String = stands
        .iter()
        .enumerate()
        .map(|(i, s)| match i {
            0 | 1 => frame("out-of-reach", &words, *s),
            _ => frame("setdown.frame", &rider_words, *s),
        } + "\n")
        .collect();
    println!("#8833 frames:\n{frames}");
    let fixture = include_str!("../fixtures/intents/stand.txt");
    assert_eq!(frames, fixture);
    // Read back from the fixture's own bytes: each line's field 9, its keys, and the words beside it.
    let lines: Vec<&str> = fixture.lines().collect();
    assert_eq!(lines.len(), stands.len());
    for (line, want) in lines.iter().zip(stands) {
        let bytes = replica::encode::from_hex(line).unwrap();
        let Value::Map(f) = decode(&bytes).unwrap().value else {
            panic!("a frame")
        };
        let Some(Value::Map(a)) = f.get(&2) else {
            panic!("an answer")
        };
        assert_eq!(a.get(&9).and_then(Stand::from_value), want, "{line}");
        let Some(Value::Map(nine)) = a.get(&9) else {
            assert!(want.is_none());
            continue;
        };
        let keys: Vec<u64> = nine.keys().copied().collect();
        let want = want.unwrap();
        let mut expect = vec![1, 2];
        expect.extend(want.again.then_some(3));
        expect.extend(want.carried.then_some(4));
        assert_eq!(keys, expect, "{line}");
        if want.carried {
            let (Some(Value::Text(name)), Some(Value::Bytes(said))) = (a.get(&4), a.get(&8)) else {
                panic!("a refusal's name and words: {a:?}")
            };
            assert_eq!(name.as_str(), "setdown.frame");
            assert!(String::from_utf8_lossy(said).contains("get off at its next stop"));
        }
    }
    for (at, again, carried) in [
        ([1_250_000, 0, -14_000_000], true, false),
        ([-3, 1_600_000, 0], false, false),
        ([-1, -1, -1], false, false),
        // A rider's: its seat carries it there, so it is no walk target (4), and it asks again (3).
        ([0, 0, -4_700_000], true, true),
    ] {
        let stand = Stand {
            on: node,
            at,
            again,
            carried,
        };
        let Value::Map(m) = refused(words.clone(), Some(stand)).to_value() else {
            panic!("a map")
        };
        assert_eq!(Stand::from_value(&m[&9]), Some(stand), "read back");
        let Value::Map(nine) = &m[&9] else {
            panic!("a map")
        };
        assert_eq!(nine.contains_key(&3), again, "3 only to ask again");
        assert_eq!(nine.contains_key(&4), carried, "4 only when carried there");
        assert_eq!(nine.len(), 2 + usize::from(again) + usize::from(carried));
        // The same answer but for field 9.
        let mut rest = m.clone();
        rest.remove(&9);
        assert_eq!(encode(&Value::Map(rest)).unwrap(), bare);
    }
    assert_eq!(Stand::from_value(&Value::Uint(1)), None);
    // The words: the plan alone on the open ground; the height and the node on any other.
    let stand = Stand {
        on: node,
        at: [1_250_999, 1_600_000, -14_000_000],
        again: true,
        carried: false,
    };
    assert_eq!(stand.clause(true), "stand at (1250, -14000) mm");
    assert_eq!(stand.clause(true), stand_words(stand.at, None));
    assert_eq!(
        stand.clause(false),
        format!(
            "stand at (1250, 1600, -14000) mm on {}",
            replica::world_model::show(node)
        )
    );
    // Words past 240 bytes are cut before their next step, which is kept whole (#9085); the fact is whole too.
    let long = format!(
        "{}; next: {}",
        "a ".repeat(DETAIL_MOST / 2),
        stand.clause(true)
    );
    let Value::Map(m) = refused(answer_detail(&long), Some(stand)).to_value() else {
        panic!("a map")
    };
    let Some(Value::Bytes(said)) = m.get(&8) else {
        panic!("its words")
    };
    let said = String::from_utf8_lossy(said);
    assert!(said.len() <= DETAIL_MOST, "{said}");
    assert!(
        said.ends_with(&format!("…; next: {}", stand.clause(true))),
        "{said}"
    );
    assert_eq!(Stand::from_value(&m[&9]), Some(stand));
}

/// #11587: the free spot of an edit's operation is field 10 too, by three keys no other step has, its parent left out on
/// the open ground; and what went with what an edit took away is field 14 of its receipt, each part left out when it says
/// nothing.
#[test]
fn i11587_a_free_spot_and_what_went_along_are_told_as_facts() {
    use replica::effects::Actor;
    use replica::encode::Name;
    use replica::ids::{Id, Scope};
    use replica::intents::{Answer, NextStep, WentWith};
    let id = |n| Id::new(Scope([0x94; 16]), n).unwrap();
    let map = |m: Vec<(u64, Value)>| Value::Map(m.into_iter().collect());
    let spot = |parent| NextStep::Put {
        op: 3,
        parent,
        at: [2_700_000, 0, -2_000_000],
        turn: None,
        meant: None,
    };
    let at = Value::Array(vec![
        Value::Uint(2_700_000),
        Value::Uint(0),
        Value::Nint(1_999_999),
    ]);
    let room = (8, id(4).to_value());
    let (op, at) = ((7, Value::Uint(3)), (9, at));
    assert_eq!(spot(None).to_value(), map(vec![op.clone(), at.clone()]));
    assert_eq!(spot(Some(id(4))).to_value(), map(vec![op, room, at]));
    assert_eq!(spot(Some(id(4))).ids().collect::<Vec<_>>(), [id(4)]);
    let receipt = |went| Answer::ReceiptLeft {
        actor: Actor::World,
        sequence: 1,
        intent: id(1),
        entries: Vec::new(),
        names: Default::default(),
        left: vec![Name::new("souls:went-with").unwrap()],
        words: "with it went 40 things".into(),
        stays: Vec::new(),
        went,
        next: None,
    };
    let field = |went| match receipt(went).to_value() {
        Value::Map(m) => m.get(&14).cloned(),
        other => panic!("{other:?}"),
    };
    assert_eq!(field(None), None);
    let went = |souls: Vec<_>, souls_in_all| {
        field(Some(WentWith {
            things: 40,
            souls,
            souls_in_all,
        }))
    };
    let things = (1, Value::Uint(40));
    assert_eq!(went(Vec::new(), 0), Some(map(vec![things.clone()])));
    let row = Value::Array(vec![id(2).to_value(), id(3).to_value()]);
    let rows = (2, Value::Array(vec![row]));
    let one = map(vec![things.clone(), rows.clone()]);
    assert_eq!(went(vec![(id(2), id(3))], 1), Some(one));
    let more = map(vec![things, rows, (3, Value::Uint(35))]);
    assert_eq!(went(vec![(id(2), id(3))], 35), Some(more));
}

/// #11654: that an edit's operation may put its thing through others on purpose is field 10 by a key of its own, alone or
/// beside the free spot; and how the thing is turned stands beside where it is in a node that it was not put in.
#[test]
fn i11654_what_is_meant_and_a_place_in_another_node_are_told_as_facts() {
    use replica::ids::{Id, Scope};
    use replica::intents::NextStep;
    use replica::pose::Quat;
    let map = |m: Vec<(u64, Value)>| Value::Map(m.into_iter().collect());
    let house = Id::new(Scope([0x94; 16]), 4).unwrap();
    let (op, meant) = ((7, Value::Uint(3)), (11, Value::Uint(3)));
    let alone = NextStep::Meant { op: 3 };
    assert_eq!(alone.to_value(), map(vec![meant.clone()]));
    assert_eq!(alone.ids().count(), 0);
    let put = |parent, turn, meant| NextStep::Put {
        op: 3,
        parent,
        at: [1, 0, -2],
        turn,
        meant,
    };
    let at = Value::Array(vec![Value::Uint(1), Value::Uint(0), Value::Nint(1)]);
    let at = (9, at);
    let spot = put(None, None, Some(3));
    assert_eq!(spot.to_value(), map(vec![op.clone(), at.clone(), meant]));
    let [w, x, y, z] = Quat::IDENTITY.parts();
    let turn = [w, x, y, z].map(|n| Value::Uint(n as u64)).to_vec();
    let there = put(Some(house), Some(Quat::IDENTITY), None);
    let turned = (10, Value::Array(turn));
    let its = vec![op, (8, house.to_value()), at, turned];
    assert_eq!(there.to_value(), map(its));
    assert_eq!(there.ids().collect::<Vec<_>>(), [house]);
}
