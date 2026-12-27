//! A helper builds in the part of a running world that its owner gave it: what it sets going there stays in that part all
//! the way, and it furnishes what is all inside.

use super::*;
use replica::edit::claims::F_CLAIMS;
use replica::edit::wire::parameters_under;
use replica::schedule::F_COURSE;
use replica::schedule::course::{Course, Going, Shape, Station};

/// There and back along x, in tenths of a metre of the ground, on z 30 m.
fn way(from: i64, to: i64) -> Value {
    let station = |x: i64| Station {
        at: Vec3::new(x * M / 10, 0, 30 * M),
        dwell: 1_000_000,
    };
    Course {
        stations: vec![station(from), station(to)],
        shape: Shape::ThereAndBack,
        speed: 1_000_000,
        t0: 0,
        within: 1_000_000_000,
        going: Going {
            ways: Vec::new(),
            clock: None,
        },
    }
    .to_value()
}

#[test]
fn a_helper_sets_things_going_and_furnishes_in_its_area_of_a_running_world() {
    let d = scratch("helper-area");
    let w = seed(&d, &testworld::generate(1, 0).unwrap().text, 1, (-60, 30));
    let (id, creator) = creator(0xc4);
    static_creator(&w, id);
    let helper = Id::new(Scope([0xc0; 16]), (1 << 44) + 7).unwrap();
    let hand = Actor::Creator(helper);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 60);
    let mut world = connect_socket(&socket);
    world
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();

    // A box `half` mm each way and `high`, at `x` tenths of a metre of what it stands on.
    let boxed = |n: u64, on: Ref, (x, z): (i64, i64), half: i64, high: i64| {
        let Op::Place {
            mut fields,
            mut at,
            kind,
            audience,
            ..
        } = wall(&w, 0, 0)
        else {
            unreachable!()
        };
        let solid = [0, 0, half, half, 0, 0, high, 0, 0];
        let solid = solid.iter().map(|&v| int(v)).collect();
        fields.insert(
            import_eden::F_SOLIDS,
            Value::Array(vec![Value::Array(solid)]),
        );
        at.position = Vec3::new(x * M / 10, 0, z * M / 10);
        Op::Place {
            name: n,
            kind,
            parent: on,
            at,
            audience,
            fields,
        }
    };
    let cart = |n: u64, from: i64, to: i64| {
        let mut op = boxed(n, Ref::Node(w.ground), (from, 300), 500, 1_000);
        if let Op::Place { fields, .. } = &mut op {
            fields.insert(F_COURSE, way(from, to));
        }
        op
    };
    let claim = Name::new("c:house").unwrap();
    let (mut sequence, mut planned) = (0, 0);
    let mut ask = |actor: Actor, under: bool, ops: Vec<Op>| -> Got {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            sequence += 1;
            let i = Intent {
                actor,
                verb: Name::new(VERB).unwrap(),
                target: None,
                parameters: parameters_under(&ops, under.then_some(&claim)),
                sequence,
                basis: basis(w.root.scope(), planned),
                expiry: i64::MAX,
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: None,
                body: None,
                reflex: false,
            };
            let bytes = encode(&i.to_value()).unwrap();
            let length = u32::try_from(bytes.len()).unwrap();
            world.write_all(&length.to_be_bytes()).unwrap();
            world.write_all(&bytes).unwrap();
            let got = socket_answer(&mut world);
            planned = planned.max(got.version);
            // The world has not read its creator, or has gone on since the basis: asked again, as a client does.
            let again = ["edit.stale", "edit.creator-not-read-yet"];
            if again.contains(&got.reason.as_str()) && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            return got;
        }
    };
    let done = |what: &str, got: Got| {
        assert_eq!(got.kind, 1, "{what}: {} {}", got.reason, got.detail);
        got.names
    };
    let refused = |what: &str, got: Got, why: &str| {
        assert_ne!(got.kind, 1, "{what}: accepted");
        assert_eq!(got.reason, why, "{what}: {}", got.detail);
    };
    const OUTSIDE: &str = "edit.outside-claim";

    // The owner lays a stage where the area will be, and one across its edge; then gives the area, x -36 to -26 m.
    let stage = |x: i64| boxed(1, Ref::Node(w.ground), (x, 280), 1_500, 100);
    let [held, over] =
        [-320, -265].map(|x| done("a stage", ask(creator, false, vec![stage(x)]))[&1]);
    let text = |t: &str| Value::Text(Name::new(t).unwrap());
    let who = format!(
        "helper:h{}-{}",
        replica::encode::to_hex(&helper.scope().0),
        helper.counter()
    );
    let mut row = vec![text("c:house"), text("part:house")];
    row.extend([-36_000, 25_000, -26_000, 35_000].map(int));
    row.push(text(&who));
    let area = Op::Set {
        node: Ref::Node(w.root),
        field: F_CLAIMS,
        to: Value::Array(vec![Value::Array(row)]),
    };
    done("the area", ask(creator, false, vec![area]));

    // A cart goes to and fro inside; one whose way leads out is refused, and so is a new way that does.
    let mine = done("a cart inside", ask(hand, true, vec![cart(1, -340, -290)]))[&1];
    let led = |to: i64| Op::Set {
        node: Ref::Node(mine),
        field: F_COURSE,
        to: way(-340, to),
    };
    refused("out", ask(hand, true, vec![cart(1, -300, -150)]), OUTSIDE);
    refused("led out", ask(hand, true, vec![led(-150)]), OUTSIDE);
    done("another way inside", ask(hand, true, vec![led(-310)]));
    // An edit is one: with one of its two led out, neither stands.
    let two = vec![cart(1, -310, -290), cart(2, -300, -150)];
    refused("one of two out", ask(hand, true, two), OUTSIDE);

    // It furnishes the stage that is all inside, not the one that reaches out, even where that one is inside.
    let table = |on: Id, x: i64| vec![boxed(1, Ref::Node(on), (x, 0), 200, 700)];
    let set = done("a table inside", ask(hand, true, table(held, 0)))[&1];
    refused("a table there", ask(hand, true, table(over, -8)), OUTSIDE);
    refused(
        "a cart, no area",
        ask(hand, false, vec![cart(1, -330, -320)]),
        "edit.not-the-creator",
    );

    // The owner takes away what crosses the edge, and what the helper set, under the area's name.
    let gone = |id: Id| {
        vec![Op::Remove {
            node: Ref::Node(id),
        }]
    };
    refused("no name", ask(creator, false, gone(over)), "edit.claimed");
    done("across the edge", ask(creator, true, gone(over)));
    done("the stage and its table", ask(creator, true, gone(held)));

    // What the world wrote says the same.
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let live = served_copy(&w).0;
        let tree = live.tree();
        let there = |id: Id| tree.handle(id).is_some();
        let on = tree.handle(mine).and_then(|h| tree.node(h));
        let to = on
            .and_then(|n| Course::read(n.fields().get(&F_COURSE)?))
            .map(|c| c.stations[1].at.x);
        if !there(held) && !there(over) && !there(set) {
            assert_eq!(to, Some(-31 * M), "the cart keeps its last way");
            break;
        }
        assert!(Instant::now() < end, "the log has the last edit");
        std::thread::sleep(Duration::from_millis(200));
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&d);
}
