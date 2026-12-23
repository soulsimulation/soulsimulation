use super::*;

/// The creator's batch `ops`, sent again on `edit.stale`.
fn edit(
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
fn on_ground(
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
fn trial_9535_a_world_with_an_old_kind_starts_and_its_act_still_works() {
    use replica::kinds::defined;
    let f = testworld::generate(1, 0).unwrap().text;
    let d = scratch("i9535");
    let w = seed(&d, &f, 1, (-40, 30));
    let (id, actor) = creator(0xc7);
    static_creator(&w, id);
    let socket = d.join("s");
    let old = std::env::var("OLD_WORLDD").expect("OLD_WORLDD");
    let s = serve_env(&w, &socket, None, &[("TRIAL_OLD", old.as_str())]);
    s.line("listening ", 120);
    let mut world = connect_socket(&socket);
    let (mut sequence, mut planned) = (0, 0);
    let record = |kind: &str, word: &str| {
        format!(
            r#"{{"format":"souls-entry/1","kind":"garden:{kind}","owner":"thing","state":{{"rung":{{"n":28,"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}}},"forms":{{"ring":{{"who":"anyone","starts":"act","steps":[],"needs":[],"effects":[{{"change":"set","field":"rung","to":true,"{word}":"rang"}}]}},"hush":{{"who":"anyone","starts":"act","steps":[],"needs":[],"effects":[{{"change":"set","field":"rung","to":false,"{word}":"hushed"}}]}}}},"geometry":{{"bounds_mm":[600,300,600]}},"text":{{"name":"{kind}"}}}}"#
        )
    };
    let define = |r: &str| Op::Place {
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
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(r.as_bytes().to_vec()))]),
    };
    let bell = record("bell", "evnt");
    let full = defined::read(bell.as_bytes(), &|_| false).unwrap().full;
    let got = edit(
        &w,
        &mut world,
        actor,
        &mut sequence,
        &mut planned,
        vec![define(&bell)],
    );
    println!("old program, define: {got:?}");
    assert_eq!(got.kind, 1, "the old program takes the definition");
    let got = edit(
        &w,
        &mut world,
        actor,
        &mut sequence,
        &mut planned,
        vec![on_ground(&w, 1, &full, -38_000, 30_000, BTreeMap::new())],
    );
    assert_eq!(got.kind, 1, "placed: {got:?}");
    let thing = got.names[&1];
    let rung = || {
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        t.node(t.handle(thing).unwrap())
            .unwrap()
            .fields()
            .get(&28)
            .cloned()
    };
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(-38_000_000, 0, 29_300_000));
    assert_eq!(socket_end(&mut hand.s).kind, 1, "the Soul walks there");
    let got = hand.act("garden:ring", thing, BTreeMap::new());
    println!("old program, ring: {got:?} -> {:?}", rung());
    assert_eq!((got.kind, rung()), (1, Some(Value::Uint(1))));
    drop(world);
    drop(hand);
    drop(s);
    // The same folder, this branch's program.
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    println!("new program: listening on the old world's folder");
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.sequence = 100;
    let got = hand.act("garden:hush", thing, BTreeMap::new());
    println!("new program, hush: {got:?} -> {:?}", rung());
    assert_eq!((got.kind, rung()), (1, Some(Value::Uint(0))));
    let mut world = connect_socket(&socket);
    // One more thing of the old kind is placed.
    let got = edit(
        &w,
        &mut world,
        actor,
        &mut sequence,
        &mut planned,
        vec![on_ground(&w, 1, &full, -36_000, 30_000, BTreeMap::new())],
    );
    println!("new program, another of the old kind: {got:?}");
    assert_eq!(got.kind, 1);
    // A new kind with the same word is refused by name; without it, taken.
    let got = edit(
        &w,
        &mut world,
        actor,
        &mut sequence,
        &mut planned,
        vec![define(&record("gong", "evnt"))],
    );
    println!("new program, define with the word: {got:?}");
    assert_ne!(got.kind, 1);
    assert_eq!(got.reason, "kind.effects");
    let got = edit(
        &w,
        &mut world,
        actor,
        &mut sequence,
        &mut planned,
        vec![define(&record("gong", "event"))],
    );
    println!("new program, define without it: {got:?}");
    assert_eq!(got.kind, 1);
    drop(s);
}
