//! #9963: a crew puts parts in on a building's first floor, 3 m over the ground: how high a place is, is counted from
//! where the crew stands, and no more from the building's foot. A shelf (not a rack): two sides and the board on top.
//! The same shelf goes up on the building's ground floor and on open ground.
use super::*;

/// What this shelf's kinds are called, and the shipped kinds whose entries they are made of.
const KINDS: [(&str, &str); 3] = [
    ("mars:shade_site", "atelier:shelf"),
    ("mars:timber_bent", "atelier:shelf_side"),
    ("mars:timber_rail", "atelier:shelf_board"),
];
/// Where a shelf is put up: the node it stands on, how high that is and where the shelf's middle is in its frame, mm,
/// and where the Souls start, m.
struct On {
    node: &'static str,
    up: i64,
    at: (i64, i64),
    from: (i64, i64),
}
/// In the building's south room above.
const FIRST_FLOOR: On = On {
    node: "building/floor-1",
    up: 3_000,
    at: (3_000, -3_300),
    from: (-48, -14),
};
/// In its east room.
const GROUND_FLOOR: On = On {
    node: "building/floor-0",
    up: 0,
    at: (5_500, 0),
    from: (-48, -14),
};
const OPEN_GROUND: On = On {
    node: "ground",
    up: 0,
    at: (testworld::SITE_X, testworld::YARD_Z),
    from: (testworld::SITE_X / 1_000 - 4, testworld::YARD_Z / 1_000 - 5),
};

fn named(text: String) -> String {
    KINDS.iter().fold(text, |t, (a, b)| t.replace(a, b))
}

/// The thing `id` of the facts `things`, stood at `dx`, `dz` mm from the shelf's middle on `on`.
fn stood(things: &mut [json::Value], on: &On, id: &str, (dx, dz): (i64, i64)) {
    let named = |t: &&mut json::Value| t.get("id").and_then(json::Value::str) == Some(id);
    let thing = things.iter_mut().find(named).expect("a thing of the facts");
    let json::Value::Obj(fields) = thing else {
        panic!("a thing")
    };
    let pose = [on.at.0 + dx, on.up, on.at.1 + dz, 0].map(|v| json::Value::Int(i128::from(v)));
    for (k, v) in fields {
        match k.as_str() {
            // A thing of no parent is on the open ground.
            "parent" if on.node != OPEN_GROUND.node => *v = json::Value::s(on.node),
            "pose" => *v = json::Value::Arr(pose.to_vec()),
            _ => {}
        }
    }
}

#[test]
fn i9963_a_shelf_is_put_up_on_the_first_floor() {
    shelf_is_put_up("k9963-first", &FIRST_FLOOR);
}

#[test]
fn i9963_a_shelf_is_put_up_on_the_ground_floor() {
    shelf_is_put_up("k9963-ground", &GROUND_FLOOR);
}

#[test]
fn i9963_a_shelf_is_put_up_on_open_ground() {
    shelf_is_put_up("k9963-open", &OPEN_GROUND);
}

fn shelf_is_put_up(tag: &str, on: &On) {
    let d = scratch(tag);
    let (facts, slots) = crate::shade::shade_world(&d, false);
    let entries = d.join("entries");
    for f in std::fs::read_dir(&entries).unwrap() {
        let p = f.unwrap().path();
        std::fs::write(&p, named(std::fs::read_to_string(&p).unwrap())).unwrap();
    }
    let mut facts = json::parse(&named(facts)).unwrap();
    let json::Value::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let json::Value::Arr(things) = &mut top.iter_mut().find(|(k, _)| k == "things").unwrap().1
    else {
        panic!("things")
    };
    let gone = ["shade-cloth", "timber-rail-2"];
    things.retain(|t| !gone.contains(&t.get("id").and_then(json::Value::str).unwrap_or("")));
    stood(things, on, "shade-site", (0, 0));
    stood(things, on, "timber-bent-1", (0, -1_500));
    stood(things, on, "timber-bent-2", (0, 1_500));
    stood(things, on, "timber-rail-1", (-1_750, 0));
    let facts = facts.to_json();
    let nodes = served_nodes(&d, &facts);
    let w = seed_entries(&d, &facts, 4, on.from, Some(&entries));
    let socket = d.join("s");
    let served = serve_clocked(&w, &socket);
    served.line("listening ", 180);
    let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let mut y = Yard {
        w,
        _s: served,
        hands,
        slots,
        nodes,
        x: on.at.0,
        z: on.at.1,
    };
    let [floor, shelf, side_a, side_b, board] = [
        on.node,
        "shade-site",
        "timber-bent-1",
        "timber-bent-2",
        "timber-rail-1",
    ]
    .map(|n| y.id(n));
    // Two Souls at a time to their places, mm from the shelf's middle on its floor: the stair is 1 m wide.
    let go = |y: &mut Yard, to: [(usize, (i64, i64)); 2]| {
        for (k, (dx, dz)) in to {
            let p = y.at(dx, dz);
            y.hands[k].walk_to(floor, p);
        }
        for (k, _) in to {
            let got = socket_end(&mut y.hands[k].s);
            assert_eq!(got.kind, 1, "Soul {} on the floor: {got:?}", k + 1);
        }
    };
    let into = |y: &Yard, slot: &str| {
        BTreeMap::from([(1, shelf.to_value()), (2, Value::Uint(y.slots[slot]))])
    };
    // Each side by two, one of whom stays and holds it.
    go(&mut y, [(0, (1_350, -1_500)), (1, (-1_080, -1_050))]);
    let first = y.crew(0, &[1]);
    y.ok(
        0,
        "part:take",
        first,
        Yard::part(side_a),
        "the first side taken",
    );
    let place = into(&y, "bent_a");
    y.ok(0, "part:put", first, place, "the first side put in");
    y.leave(0, first);
    go(&mut y, [(0, (1_350, 1_500)), (2, (-1_080, 1_050))]);
    let second = y.crew(0, &[2]);
    y.ok(
        0,
        "part:take",
        second,
        Yard::part(side_b),
        "the second side taken",
    );
    let place = into(&y, "bent_b");
    y.ok(0, "part:put", second, place, "the second side put in");
    y.leave(0, second);
    // The board onto both, 1.9 m over the floor. A place 2.5 m over it is too high for them there; the first floor is
    // at 3 m in its building's frame.
    go(&mut y, [(0, (-1_850, -2_000)), (3, (-1_850, 2_000))]);
    let third = y.crew(0, &[3]);
    y.ok(0, "part:take", third, Yard::part(board), "the board taken");
    pass(&y.w, Duration::from_secs(2));
    let p = y.at(-1_750, 0);
    let high = BTreeMap::from([
        (1, floor.to_value()),
        (
            3,
            Value::Array(vec![int(p.x), int(on.up * 1_000 + 2_500_000), int(p.z)]),
        ),
    ]);
    let got = y.act(0, "part:put", third, high, "2.5 m over the floor");
    let why = (got.kind, got.reason.as_str());
    assert_eq!(
        why,
        (2, "part.grip-out-of-reach"),
        "too high for them: {got:?}"
    );
    assert!(
        got.detail.contains("mm below it"),
        "for its height: {got:?}"
    );
    assert_eq!(where_is(&y.w, board).0, Some(third), "still in their hands");
    let place = into(&y, "rail_l");
    y.ok(0, "part:put", third, place, "the board put on");
    for (part, slot) in [(side_a, "bent_a"), (side_b, "bent_b"), (board, "rail_l")] {
        let (on, at, _) = where_is(&y.w, part);
        assert_eq!((on, at), (Some(shelf), Some(y.slots[slot])), "{slot}");
    }
    assert_eq!(joints_at(&y.w, board), 2, "the board rests on both sides");
}
