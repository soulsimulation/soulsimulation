//! A try: what the world answers when a thing is named to a form that takes one from its own place.
use super::closed_public::entries;
use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_thing_named_to_a_form() {
    let d = scratch("in-this");
    let facts = testworld::generate(1, 0).unwrap().text;
    let shipped = entries(&d);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for file in ["storage/chest.json", "containers/swap_shelf.json"] {
        let to = shipped.join(Path::new(file).file_name().unwrap());
        std::fs::copy(root.join(file), to).unwrap();
    }
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&shipped));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (chest, shelf, mug) = ("eden:chest", "eden:swap_shelf", "eden:coffee_mug");
    let inside = *rules.kinds[pinned(chest).as_str()]
        .slots
        .keys()
        .next()
        .unwrap();
    let place = |kind: &str, on: Id, at: Option<(i64, i64)>| Op::Place {
        name: 1,
        kind: pinned(kind),
        parent: Ref::Node(on),
        at: Spot {
            slot: at.is_none().then_some(inside),
            position: at.map_or(Vec3::ZERO, |(x, z)| v3(x * M, 0, z * M)),
            orientation: Quat::IDENTITY,
            support: match at {
                None => Support::Slot,
                Some(_) => Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let mut made: Vec<Id> = Vec::new();
    let mut version = 0;
    let g = w.ground;
    // 0 the open chest, 1 the shut one, 2 the shelf; then a mug of each case, one for each container asked.
    for (n, (kind, x, z)) in [
        (chest, -30, 27),
        (chest, -26, 27),
        (shelf, -34, 27),
        (mug, -30, 46),
        (mug, -31, 46),
        (mug, 0, 0),
        (mug, 1, 0),
        (mug, -28, 31),
        (mug, -29, 31),
        (mug, -31, 31),
    ]
    .into_iter()
    .enumerate()
    {
        let shut = kind == mug && z == 0;
        let op = if shut {
            place(kind, made[1], None)
        } else {
            place(kind, g, Some((x, z)))
        };
        let (got, _) = send(&mut ws, edit_intent(&w, god, n as u64 + 1, version, op)).await;
        assert_eq!(got.kind, 1, "{n} {kind} placed: {got:?}");
        version = got.version;
        made.push(got.names[&1]);
    }
    let (open, shut, shelf) = (made[0], made[1], made[2]);
    let (mut ada, mut bo) = (
        Hand::new(&socket, &w, w.souls[0]),
        Hand::new(&socket, &w, w.souls[1]),
    );
    for (hand, x, z) in [(&mut ada, -30, 29), (&mut bo, -28, 30)] {
        hand.walk_to(g, v3(x * M, 0, z * M));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }
    let thing = |t: Id| {
        let row = Value::Array(vec![Value::Bytes(b"thing".to_vec()), t.to_value()]);
        BTreeMap::from([(1, Value::Array(vec![row]))])
    };
    let lies = |t: Id| {
        let r = served_copy(&w).0;
        let tree = r.tree();
        let on = tree.node(tree.handle(t).unwrap()).unwrap().parent();
        let named = [
            (open, "the open chest"),
            (shut, "the shut chest"),
            (shelf, "the shelf"),
            (g, "the ground"),
            (body_of(&w, w.souls[0]), "the asker's hand"),
            (body_of(&w, w.souls[1]), "the other's hand"),
        ];
        named
            .iter()
            .find(|(n, _)| Some(*n) == on)
            .map_or("elsewhere", |(_, s)| *s)
    };
    let done = |got: Got, what: &str| {
        println!("in-this: {what}: {} {}", got.kind, got.reason);
        got.kind == 1
    };
    assert!(done(ada.act("eden:open", open, BTreeMap::new()), "opens"));
    // One mug on the shelf, and one in the open chest, each to be named at the other.
    for (m, verb, at) in [
        (made[8], "eden:put_in", open),
        (made[9], "eden:leave", shelf),
    ] {
        assert!(done(ada.act("eden:take", m, BTreeMap::new()), "takes"));
        assert!(done(ada.act(verb, at, thing(m)), verb));
    }
    assert!(done(
        bo.act("eden:take", made[7], BTreeMap::new()),
        "the other takes"
    ));
    for (what, verb, at, back, asked) in [
        (
            "chest",
            "eden:take_out",
            open,
            "eden:put_in",
            [
                ("its own", made[8]),
                ("far", made[3]),
                ("shut away", made[5]),
                ("in a hand", made[7]),
                ("beside", made[9]),
                ("a chest", shut),
            ],
        ),
        (
            "shelf",
            "eden:take",
            shelf,
            "eden:leave",
            [
                ("beside", made[8]),
                ("far", made[4]),
                ("shut away", made[6]),
                ("in a hand", made[7]),
                ("on the ground", made[3]),
                ("a chest", open),
            ],
        ),
    ] {
        for (case, t) in asked {
            let from = lies(t);
            let got = ada.act(verb, at, thing(t));
            let to = lies(t);
            println!(
                "in-this: RESULT {what}, {case}: from {from} to {to}; answer {} {} {}",
                got.kind, got.reason, got.detail
            );
            if to == "the asker's hand" {
                let got = ada.act(back, at, thing(t));
                println!(
                    "in-this: RESULT   then {back}: {} {} {}; it lies in {}",
                    got.kind,
                    got.reason,
                    got.detail,
                    lies(t)
                );
                if got.kind != 1 {
                    done(
                        ada.act("hands:set-down", t, BTreeMap::new()),
                        "puts it down",
                    );
                }
            }
        }
    }
}
