//! #8497, #8503: a cup set on Chiba's projector table stands on the runner or on the cloth, never in the air over them
//! and never in the projector or the laptop that stand there. Before, the table was one box as high as the laptop's
//! display (975 mm), and a cup set on it stood 193 mm above the runner.
//!
//! The served Mars template. An ordinary Soul carries two cups from Mimos into Chiba, sets them on the table, takes one
//! back, sets it on an unrelated table and brings it again; then the world is served again from its log. Every place is
//! read from that log. The template's cups have no boxes and no outline, so the world gives both the same spot; cups
//! with a box, and the table where it stood before #8413 (no body comes within reach of it there, #8812), are `sim`'s:
//! `setdown::tests::i8497_things_set_on_the_projector_table_rest_on_its_runner_or_its_cloth`.
//!
//! Needs the Mars template's facts file (`tests/mars.rs` says how to export it; `MARS_FACTS` names another), then from
//! `v2/`: `cargo test --release -p worldd --test walk_to_moved_thing i8497 -- --ignored --nocapture`.

use std::collections::BTreeMap;

use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::rules::json::{self, Value as Json};
use sim::setdown::rest_on;

use super::{Run, connect, placed, serve};

/// The projector table, and what stands on it: the projector and the presenter's laptop.
const TABLE: &str = "e_d79f8ab5";
const ON_IT: [&str; 2] = ["e_ccc16c33", "e_2f141d09"];
/// The coffee table in Mimos, and two of the cups on it.
const COFFEE_TABLE: &str = "e_4950aafd";
const CUPS: [&str; 2] = ["e_8a30978b", "e_8228d55b"];

/// The table's tops, µm from its origin, as its model draws them: the cloth, and the runner across its middle.
const CLOTH: i64 = 766_000;
const RUNNER: i64 = 782_000;
/// The runner's half width along the table, µm.
const RUNNER_HALF: i64 = 175_000;
/// Half a cup's narrow side, µm (`content/kinds/kitchen/cup.json`: 90 by 84 mm).
const CUP_HALF: i64 = 42_000;
/// The coffee table's top, µm.
const COFFEE_TOP: i64 = 570_000;

fn whole(v: &Json) -> i64 {
    match v {
        Json::Int(n) => i64::try_from(*n).unwrap(),
        other => panic!("a whole number: {other:?}"),
    }
}

/// A pose as the facts write it (`[x, y, z]` mm and a yaw in thousandths of a degree).
fn pose(t: &Json, key: &str) -> [i64; 4] {
    let a = t.get(key).and_then(Json::arr).expect("a pose");
    [whole(&a[0]), whole(&a[1]), whole(&a[2]), whole(&a[3])]
}

fn id_of(t: &Json) -> &str {
    t.get("id").and_then(Json::str).unwrap_or_default()
}

/// The outlines of what stands on the table, in the table's frame, µm: `[x0, z0, x1, z1]`. None of it is turned.
fn equipment(text: &str) -> Vec<[i64; 4]> {
    let f = json::parse(text).unwrap();
    let things = f.get("things").and_then(Json::arr).unwrap();
    let mut out = Vec::new();
    for t in things.iter().filter(|t| ON_IT.contains(&id_of(t))) {
        assert_eq!(t.get("parent").and_then(Json::str), Some(TABLE));
        let [x, _, z, yaw] = pose(t, "pose");
        assert_eq!(yaw, 0, "not turned on the table");
        for b in t.get("solids").and_then(Json::arr).expect("its boxes") {
            let r: Vec<i64> = b.arr().unwrap().iter().map(|n| whole(n) * 1000).collect();
            let (cx, cz) = (x * 1000 + r[0], z * 1000 + r[1]);
            out.push([cx - r[2], cz - r[3], cx + r[2], cz + r[3]]);
        }
    }
    assert_eq!(out.len(), 4, "the projector's two boxes and the laptop's");
    out
}

fn on(table: Id) -> BTreeMap<u64, Value> {
    BTreeMap::from([
        (1, Value::Text(Name::new("place:on").unwrap())),
        (2, table.to_value()),
    ])
}

/// The cup stands on what is drawn under it: on the runner where it is over the runner, else on the cloth, and in none of
/// the outlines `clear`. Its place in the table's frame.
fn stands(r: &Run, what: &str, cup: Id, clear: &[[i64; 4]]) -> Vec3 {
    let (parent, at) = placed(&r.dir, cup);
    println!(
        "{what}: {} mm, {} mm, {} mm",
        at.x / 1000,
        at.y / 1000,
        at.z / 1000
    );
    assert_eq!(parent, r.id(TABLE), "{what}: on the projector table");
    let runner = at.z.abs() < RUNNER_HALF;
    let top = if runner { RUNNER } else { CLOTH };
    assert_eq!(at.y, top, "{what}: over the runner: {runner}; at {at:?}");
    for b in clear {
        assert!(
            at.x + CUP_HALF <= b[0]
                || b[2] <= at.x - CUP_HALF
                || at.z + CUP_HALF <= b[1]
                || b[3] <= at.z - CUP_HALF,
            "{what}: at {at:?}, in what stands at {b:?}"
        );
    }
    at
}

#[test]
#[ignore = "needs the Mars template's facts file and a built worldd (see the module doc)"]
fn i8497_a_cup_stands_on_chibas_projector_table() {
    let facts = std::env::var("MARS_FACTS").unwrap_or_else(|_| {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
        format!("{root}/.local/import-eden/mars-two.facts.json")
    });
    let text = std::fs::read_to_string(&facts).expect("the Mars facts file");
    let mut r = Run::of("projector-table", &text, "-6.0,-30.0");
    let (table, coffee) = (r.id(TABLE), r.id(COFFEE_TABLE));
    let cups = CUPS.map(|c| r.id(c));

    for cup in cups {
        r.a.done("eden:walk", cup, BTreeMap::new());
        r.a.done("eden:take", cup, BTreeMap::new());
    }
    r.a.done("eden:walk", table, BTreeMap::new());
    r.a.done("hands:set-down", cups[0], on(table));
    // Before the equipment is read, so that on a table without any a wrong height is what fails.
    stands(&r, "cup 1", cups[0], &[]);
    r.a.done("hands:set-down", cups[1], on(table));
    let clear = equipment(&text);
    for (n, cup) in cups.iter().enumerate() {
        stands(&r, &format!("cup {}", n + 1), *cup, &clear);
    }

    // The same cup taken back, carried off to a table with one top, and brought again.
    let cup = cups[0];
    r.a.done("eden:walk", cup, BTreeMap::new());
    r.a.done("eden:take", cup, BTreeMap::new());
    assert_eq!(placed(&r.dir, cup).0, r.me, "in the hand again");
    r.a.done("eden:walk", coffee, BTreeMap::new());
    r.a.done("hands:set-down", cup, on(coffee));
    let (parent, at) = placed(&r.dir, cup);
    assert_eq!((parent, at.y), (coffee, COFFEE_TOP), "on the coffee table");
    r.a.done("eden:take", cup, BTreeMap::new());
    r.a.done("eden:walk", table, BTreeMap::new());
    r.a.done("hands:set-down", cup, on(table));
    let before = stands(&r, "brought again", cup, &clear);

    // What a creator puts on the table with no height given rests at the same levels: clear cloth, then clear runner.
    let level = |x: i64, z: i64| rest_on(&r.im.tree, table, Vec3::new(x * 1000, 0, z * 1000));
    assert_eq!(level(250, 400), Some(CLOTH), "on the cloth");
    assert_eq!(level(-250, 0), Some(RUNNER), "on the runner");

    // Served again from its log.
    let Run {
        dir,
        im,
        a,
        b,
        me,
        other,
        _served,
    } = r;
    let (first, second, lineage) = (a.2, b.2, a.3);
    drop((a, b));
    drop(_served);
    let served = serve(&dir);
    let mut r = Run {
        a: connect(&dir, 1, first, lineage),
        b: connect(&dir, 2, second, lineage),
        dir,
        im,
        me,
        other,
        _served: served,
    };
    assert_eq!(placed(&r.dir, cup), (table, before), "kept over the reopen");
    r.a.done("eden:take", cup, BTreeMap::new());
    assert_eq!(placed(&r.dir, cup).0, r.me, "in the hand after the reopen");
    r.a.done("hands:set-down", cup, on(table));
    stands(&r, "after the reopen", cup, &clear);
}
