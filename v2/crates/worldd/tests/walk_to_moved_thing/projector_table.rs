//! #8497, #8503: a cup set on Chiba's projector table stands on the runner or on the cloth, never in the air over them
//! and never in the projector or the laptop that stand there. Before, the table was one box as high as the laptop's
//! display (975 mm), and a cup set on it stood 193 mm above the runner.
//!
//! The served Mars template, its table where it stands today and where it stood before #8413. An ordinary Soul carries
//! cups from Mimos into Chiba, sets them on the table, takes one of them back, sets it on an unrelated table and brings
//! it again; then the world is served again from its log. Every place is read from that log.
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
/// The coffee table in Mimos, the four cups on it, and two more on the table beside.
const COFFEE_TABLE: &str = "e_4950aafd";
const CUPS: [&str; 6] = [
    "e_8a30978b",
    "e_8228d55b",
    "e_edbbc6a7",
    "e_503a2c3b",
    "e_134ed3f4",
    "e_91aaa4b2",
];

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

/// The facts `text` with the table at `to`, and what stands on it with it.
fn table_at(text: &str, to: [i64; 4]) -> String {
    let mut f = json::parse(text).unwrap();
    let Json::Obj(top) = &mut f else {
        panic!("an object")
    };
    let things = top.iter_mut().find(|(k, _)| k == "things").unwrap();
    let Json::Arr(things) = &mut things.1 else {
        panic!("a list")
    };
    let turn = Quat::from_yaw_mdeg(to[3]).unwrap();
    for t in things {
        let on_it = t.get("parent").and_then(Json::str) == Some(TABLE);
        if id_of(t) != TABLE && !on_it {
            continue;
        }
        let world = if on_it {
            let [x, y, z, yaw] = pose(t, "pose");
            let at = turn
                .rotate(Vec3::new(x * 1000, y * 1000, z * 1000))
                .unwrap();
            [
                to[0] + at.x / 1000,
                to[1] + at.y / 1000,
                to[2] + at.z / 1000,
                (to[3] + yaw).rem_euclid(360_000),
            ]
        } else {
            to
        };
        let Json::Obj(entries) = t else {
            panic!("an object")
        };
        for (k, v) in entries {
            if k == "world" || (k == "pose" && !on_it) {
                *v = Json::Arr(world.iter().map(|n| Json::Int((*n).into())).collect());
            }
        }
    }
    f.to_json()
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

/// The whole check with the table at `to` (the facts' own place when none).
fn cups_on_the_table(name: &str, to: Option<[i64; 4]>) {
    let facts = std::env::var("MARS_FACTS").unwrap_or_else(|_| {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
        format!("{root}/.local/import-eden/mars-two.facts.json")
    });
    let mut text = std::fs::read_to_string(&facts).expect("the Mars facts file");
    if let Some(to) = to {
        text = table_at(&text, to);
    }
    let mut r = Run::of(name, &text, "-6.0,-30.0");
    let (table, coffee) = (r.id(TABLE), r.id(COFFEE_TABLE));
    let cups = CUPS.map(|c| r.id(c));

    // Two cups a trip, one in each hand.
    let mut set = Vec::new();
    for pair in cups.chunks(2) {
        for cup in pair {
            r.a.done("eden:walk", *cup, BTreeMap::new());
            r.a.done("eden:take", *cup, BTreeMap::new());
        }
        r.a.done("eden:walk", table, BTreeMap::new());
        for cup in pair {
            r.a.done("hands:set-down", *cup, on(table));
            // The first stands before the outlines are read, so a wrong height is what fails first.
            if set.is_empty() {
                stands(&r, &format!("{name}, cup 1"), *cup, &[]);
            }
            set.push(*cup);
        }
    }
    let clear = equipment(&text);
    let spots: Vec<Vec3> = set
        .iter()
        .enumerate()
        .map(|(n, c)| stands(&r, &format!("{name}, cup {}", n + 1), *c, &clear))
        .collect();
    for (n, a) in spots.iter().enumerate() {
        for b in &spots[n + 1..] {
            let apart = (a.x - b.x).abs().max((a.z - b.z).abs());
            assert!(apart >= CUP_HALF, "two cups in one place: {a:?}, {b:?}");
        }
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
    let before = stands(&r, &format!("{name}, brought again"), cup, &clear);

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
    stands(&r, &format!("{name}, after the reopen"), cup, &clear);
}

#[test]
#[ignore = "needs the Mars template's facts file and a built worldd (see the module doc)"]
fn i8497_a_cup_stands_on_chibas_projector_table() {
    cups_on_the_table("today", None);
}

/// Where the table stood before #8413, by the foot of the stair up the audience tiers.
#[test]
#[ignore = "needs the Mars template's facts file and a built worldd (see the module doc)"]
fn i8497_a_cup_stands_on_the_projector_table_where_it_stood_before() {
    cups_on_the_table("before", Some([-13_445, 373, -18_459, 278_010]));
}
