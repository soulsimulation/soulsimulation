//! #7636: a transfer lands in a timed field of a kind the creator defines. The creator defines a basin whose `water`
//! (field 28, grams) dries at a gram a second, and places one beside a pitcher holding 500 g. A Soul takes the pitcher
//! and pours 200 g into the basin: the basin holds 200 g from the pour's tick, drying on from then, and the pitcher
//! 300 g. On main the pour was refused `bad_input` (its `enough` need found `no_such_field`): the needs check and the
//! transfer read timed fields only from the world's entries.
use super::*;

/// The creator's batch `ops`, sent again on `edit.stale`.
pub(super) fn edit(
    w: &Seeded,
    world: &mut UnixStream,
    actor: Actor,
    sequence: &mut u64,
    planned: &mut u64,
    ops: Vec<Op>,
) -> Got {
    loop {
        *sequence += 1;
        let bytes = edit_batch_intent(w, actor, *sequence, *planned, ops.clone());
        world
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        world.write_all(&bytes).unwrap();
        let got = socket_answer(world);
        *planned = (*planned).max(got.version);
        if got.reason != "edit.stale" {
            return got;
        }
    }
}

/// A thing on the open ground at `(x, z)`, in mm.
pub(super) fn on_ground(
    w: &Seeded,
    name: u64,
    kind: &str,
    x: i64,
    z: i64,
    fields: BTreeMap<u64, Value>,
) -> Op {
    Op::Place {
        name,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(w.ground),
        at: Spot {
            slot: None,
            position: v3(x * 1000, 0, z * 1000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields,
    }
}

#[test]
fn i7636_a_pour_lands_in_a_creators_kinds_timed_field() {
    use replica::kinds::defined;
    use replica::timed::Timed;
    let f = testworld::generate(1, 0).unwrap().text;
    let d = scratch("i7636");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/water/pitcher.json"),
        entries.join("pitcher.json"),
    )
    .unwrap();
    let w = seed_entries(&d, &f, 1, (-40, 30), Some(&entries));
    let (id, actor) = creator(0xc7);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pitcher_kind = rules
        .kinds
        .keys()
        .find(|k| k.starts_with("eden:pitcher@"))
        .expect("the pitcher's kind")
        .clone();
    let mut world = connect_socket(&socket);
    let (mut sequence, mut planned) = (0, 0);
    let record = r#"{"format":"souls-entry/1","kind":"garden:basin","owner":"thing","state":{"water":{"n":28,"type":"timed","unit":"g","default":{"value":0,"per_s":-1,"set_us":0},"min":0,"max":5000,"audience":{"rule":"everyone"}}},"geometry":{"bounds_mm":[600,300,600]},"text":{"name":"basin"}}"#;
    let basin_kind = defined::read(record.as_bytes(), &|_| false).unwrap().full;
    let define = Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
    };
    let got = edit(
        &w,
        &mut world,
        actor,
        &mut sequence,
        &mut planned,
        vec![define],
    );
    assert_eq!(got.kind, 1, "the basin's definition commits: {got:?}");
    let got = edit(
        &w,
        &mut world,
        actor,
        &mut sequence,
        &mut planned,
        vec![
            on_ground(
                &w,
                1,
                &pitcher_kind,
                -38_000,
                30_000,
                BTreeMap::from([(28, Value::Uint(500))]),
            ),
            on_ground(&w, 2, &basin_kind, -37_300, 30_000, BTreeMap::new()),
        ],
    );
    assert_eq!(got.kind, 1, "the pitcher and the basin are placed: {got:?}");
    let (pitcher, basin) = (got.names[&1], got.names[&2]);
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(-38_000_000, 0, 29_300_000));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "the Soul is born and walks to them: {got:?}");
    let got = hand.act("eden:take", pitcher, BTreeMap::new());
    assert_eq!(got.kind, 1, "the Soul takes the pitcher: {got:?}");
    let pour = BTreeMap::from([(
        1,
        Value::Array(vec![
            Value::Array(vec![Value::Bytes(b"into".to_vec()), basin.to_value()]),
            Value::Array(vec![Value::Bytes(b"amount".to_vec()), Value::Uint(200)]),
        ]),
    )]);
    let before = answers::now();
    let got = hand.act("eden:pour", pitcher, pour);
    let after = answers::now();
    println!("the Soul pours into the basin: {got:?}");
    assert_eq!(got.kind, 1, "poured: {got:?}");
    let (copy, _) = served_copy(&w);
    let t = copy.tree();
    let field = |n: Id| {
        t.node(t.handle(n).unwrap())
            .unwrap()
            .fields()
            .get(&28)
            .cloned()
    };
    assert_eq!(
        field(pitcher),
        Some(Value::Uint(300)),
        "the pitcher, 200 g lighter"
    );
    let water =
        Timed::from_value(&field(basin).expect("the basin's water")).expect("three numbers");
    println!("the basin's water {water:?}");
    assert_eq!((water.value, water.per_s), (200, -1), "200 g, drying on");
    assert!(
        (before - 1_000_000..=after).contains(&water.set_us),
        "from the pour's tick, {} not in {before}..{after}",
        water.set_us
    );
    drop(s);
}

/// #9836: the same with a plain whole number. The basin holds at most 300 g, a form of its own adds 50 g, another moves
/// some back into the pitcher. Every act is done before any is judged, so a run shows all that are refused.
#[test]
fn i9836_an_amount_moves_in_and_out_of_a_creators_kinds_whole_number() {
    use replica::kinds::defined;
    let f = testworld::generate(1, 0).unwrap().text;
    let d = scratch("i9836");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/water/pitcher.json"),
        entries.join("pitcher.json"),
    )
    .unwrap();
    let w = seed_entries(&d, &f, 1, (-40, 30), Some(&entries));
    let (id, actor) = creator(0xc7);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = rules.kinds.keys().find(|k| k.starts_with("eden:pitcher@"));
    let pitcher_kind = pinned.expect("the pitcher's kind").clone();
    let mut world = connect_socket(&socket);
    let (mut sequence, mut planned) = (0, 0);
    let record = r#"{"format":"souls-entry/1","kind":"garden:basin","owner":"thing","state":{"water":{"n":28,"type":"int","unit":"g","default":0,"min":0,"max":300,"audience":{"rule":"everyone"}}},"geometry":{"bounds_mm":[600,300,600]},"text":{"name":"basin"},"forms":{"top_up":{"who":"anyone","starts":"act","needs":[],"steps":[],"effects":[{"change":"set","field":"water","by":50,"event":"topped_up"}]},"drain":{"who":"anyone","starts":"act","takes":{"into":{"type":"thing","select":{"of":"things","has":"water","in":"here","anchor":"me","order":"nearest","rank":1}},"amount":{"type":"count"}},"needs":[],"steps":[],"effects":[{"change":"transfer","field":"water","from":"this","into":{"arg":"into"},"amount":{"arg":"amount"},"event":"drained"}]}}}"#;
    let basin_kind = defined::read(record.as_bytes(), &|_| false).unwrap().full;
    let define = Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))]),
    };
    let full = BTreeMap::from([(28, Value::Uint(500))]);
    let things = vec![
        on_ground(&w, 1, &pitcher_kind, -38_000, 30_000, full),
        on_ground(&w, 2, &basin_kind, -37_300, 30_000, BTreeMap::new()),
    ];
    let mut placed = None;
    for ops in [vec![define], things] {
        let got = edit(&w, &mut world, actor, &mut sequence, &mut planned, ops);
        assert_eq!(got.kind, 1, "defined, then placed: {got:?}");
        placed = Some(got);
    }
    let names = placed.unwrap().names;
    let (pitcher, basin) = (names[&1], names[&2]);
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(-38_000_000, 0, 29_300_000));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "the Soul is born and walks to them: {got:?}");
    let got = hand.act("eden:take", pitcher, BTreeMap::new());
    assert_eq!(got.kind, 1, "the Soul takes the pitcher: {got:?}");

    let row = |key: &str, v: Value| Value::Array(vec![Value::Bytes(key.as_bytes().to_vec()), v]);
    let some = |into: Id, amount: u64| {
        let rows = vec![
            row("into", into.to_value()),
            row("amount", Value::Uint(amount)),
        ];
        BTreeMap::from([(1, Value::Array(rows))])
    };
    let holds = |n: Id| {
        let copy = served_copy(&w).0;
        let node = copy.tree().node(copy.tree().handle(n).unwrap()).unwrap();
        match node.fields().get(&28) {
            Some(Value::Uint(g)) => *g,
            None => 0,
            v => panic!("no whole number: {v:?}"),
        }
    };
    let acts = [
        ("eden:pour", pitcher, some(basin, 200)),
        ("garden:top_up", basin, BTreeMap::new()),
        ("eden:pour", pitcher, some(basin, 100)),
        ("garden:drain", basin, some(pitcher, 120)),
    ];
    let mut seen = Vec::new();
    for (verb, on, asked) in acts {
        let got = hand.act(verb, on, asked);
        let now = (got.kind == 1, holds(pitcher), holds(basin));
        println!("i9836: {verb}: {now:?} {:?} {:?}", got.reason, got.detail);
        seen.push(now);
    }
    assert_eq!(
        seen,
        [
            (true, 300, 200),
            (true, 300, 250),
            // (50 g of room for 100 g: refused, and nothing moves)
            (false, 300, 250),
            (true, 420, 130),
        ],
        "each act: whether it was done, and what the pitcher and the basin hold then"
    );
    drop(s);
}

#[path = "named_seat.rs"]
mod named_seat;

#[path = "own_slot.rs"]
mod own_slot;
