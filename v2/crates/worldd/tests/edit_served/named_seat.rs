//! #11233: a Soul names the seat it wants in a thing whose kind the world defined, as it does in one of the library's. A
//! creator defines a bench with two seats and places it beside the library's sailboat. The Soul stands nearest to the
//! first seat of each and names the second: it sits there. Before, the bench's was refused `bad_input` ("no such slot"):
//! the needs check looked the seat's name up among the release's kinds only. A seat that neither has is refused the same
//! way on both, and nobody sits down.
use super::*;

const BENCH: &str = r#"{"format":"souls-entry/1","kind":"garden:pair_bench","owner":"thing",
  "points":{"by_left":{"role":"stand","at_mm":[-450,0,-800]},"by_right":{"role":"stand","at_mm":[450,0,-800]}},
  "slots":{"left":{"admits":"body","posture":"sit","most":1,"at_mm":[-450,450,0],"stand":"by_left"},
    "right":{"admits":"body","posture":"sit","most":1,"at_mm":[450,450,0],"stand":"by_right"}},
  "geometry":{"bounds_mm":[1800,900,600]},
  "forms":{"board":{"who":"anyone","starts":"act",
    "takes":{"seat":{"type":"slot","select":{"of":"free_slots","in":"this","anchor":"me","order":"nearest","rank":1}}},
    "needs":[{"need":"slot_free","slot":{"arg":"seat"}}],
    "steps":[{"step":"walk_to","point":{"arg":"seat"}},{"step":"sit","slot":{"arg":"seat"}}],
    "effects":[{"change":"reparent","what":"actor","into":{"arg":"seat"},"event":"boarded"}]}}}"#;

/// The act's `seat`, given as `v`.
fn seat(v: Value) -> BTreeMap<u64, Value> {
    let pair = Value::Array(vec![Value::Bytes(b"seat".to_vec()), v]);
    BTreeMap::from([(1, Value::Array(vec![pair]))])
}

#[test]
fn i11233_a_named_seat_is_taken_in_a_kind_the_world_defined_as_in_the_librarys() {
    use replica::kinds::defined;
    let d = scratch("i11233");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds/vehicles/sailboat.json"),
        entries.join("sailboat.json"),
    )
    .unwrap();
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&entries));
    let (id, actor) = creator(0xc7);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = rules.kinds.keys().find(|k| k.starts_with("eden:sailboat@"));
    let sailboat = pinned.expect("the library's sailboat").clone();
    let bench = defined::read(BENCH.as_bytes(), &|_| false).unwrap().full;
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
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(BENCH.as_bytes().to_vec()))]),
    };
    let things = vec![
        on_ground(&w, 1, &bench, -38_000, 30_000, BTreeMap::new()),
        on_ground(&w, 2, &sailboat, -30_000, 27_000, BTreeMap::new()),
    ];
    let mut world = connect_socket(&socket);
    let (mut sequence, mut planned) = (0, 0);
    let mut names = BTreeMap::new();
    for ops in [vec![define], things] {
        let got = edit(&w, &mut world, actor, &mut sequence, &mut planned, ops);
        assert_eq!(got.kind, 1, "defined, then placed: {got:?}");
        names = got.names;
    }
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    let mut seen = Vec::new();
    // Each with where the Soul stands before it, nearest to its first seat, and how many seats it has.
    for (what, on, [x, z], seats) in [
        ("the bench", names[&1], [-39_000, 28_500], 2),
        ("the sailboat", names[&2], [-33_500, 27_000], 4),
    ] {
        hand.walk_to(w.ground, v3(x * 1_000, 0, z * 1_000));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "the Soul walks to {what}: {got:?}");
        let body = body_of(&w, hand.soul);
        let of = |n: u64| Value::Array(vec![on.to_value(), Value::Uint(n)]);
        let mut all = Vec::new();
        for asked in [of(seats + 1), Value::Bytes(b"roof".to_vec()), of(2)] {
            let got = hand.act("eden:board", on, seat(asked));
            println!("i11233: {what}: {} {} {}", got.kind, got.reason, got.detail);
            let copy = served_copy(&w).0;
            let node = copy.tree().node(copy.tree().handle(body).unwrap());
            let node = node.unwrap();
            let sits = (node.parent() == Some(on)).then(|| node.slot());
            all.push((got.kind, got.reason, sits));
        }
        hand.send_to("eden:rise", None, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        println!("i11233: {what}: up again: {} {}", got.kind, got.reason);
        seen.push((what, all));
    }
    drop(s);
    let no = |reason: &str| (2, reason.to_owned(), None);
    let wanted = [
        no("slot-unknown"),
        no("bad_input"),
        (1, String::new(), Some(Some(2))),
    ];
    for (what, all) in seen {
        assert_eq!(
            all, wanted,
            "{what}: a number and a name it has no seat for, then its second seat"
        );
    }
}
