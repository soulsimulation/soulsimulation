//! #10175: a thing whose entry states its tops (`geometry.tops`) has things set down on those, at the height they are
//! drawn, whatever its boxes know. On N2's small built world, with made-up furniture.
use super::sized::{apart, lying, on, puts, spot, world};
use super::*;
use crate::setdown::um;
use replica::rules::json::Value as Json;
use replica::tree::{F_BORROWS, F_SCALE, Sizes};
use replica::world_model::plain;

/// Four legs 60 mm square, 700 mm high: all the boxes a table with a thin top has.
pub(super) const LEGS: [[i64; 7]; 4] = [
    [-520, -320, 30, 30, 0, 0, 700],
    [520, -320, 30, 30, 0, 0, 700],
    [-520, 320, 30, 30, 0, 0, 700],
    [520, 320, 30, 30, 0, 0, 700],
];
pub(super) const TABLE: &str = r#"[{"top_mm": 750, "size_mm": [1160, 760]}]"#;

/// A thing's boxes, as its field 12 holds them.
pub(super) fn solids(rows: &[[i64; 7]]) -> Value {
    let int = |n: i64| match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    };
    let rows = rows.iter().map(|r| Value::Array(r.map(int).to_vec()));
    Value::Array(rows.collect())
}

/// A holder on the ground and, 3 m east and `up` µm, a thing turned by `turn` that has the boxes `solids` and whose
/// kind's entry is `entry`, at `scale`.
pub(super) fn stands(
    e: &mut Eden,
    entry: &Json,
    solids: Value,
    (turn, up): (Quat, i64),
    scale: u64,
) -> (Id, Id) {
    let kind = e.names[3].clone();
    let name = plain(kind.as_str()).to_owned();
    e.town.doors.rules.sizes.insert(name, Sizes::of(entry));
    let mut fields = BTreeMap::from([(crate::ground::scene::F_SOLIDS, solids)]);
    if scale != 1_000_000 {
        fields.insert(F_SCALE, Value::Uint(scale));
    }
    let holder = e.on_ground(spot());
    let g = e.ground;
    let to = Vec3::new(spot().x + 3_000_000, up, spot().z);
    (holder, e.create_turned(kind, g, (to, turn), g, fields))
}

/// An entry that states the tops `tops`.
pub(super) fn with_tops(tops: &str) -> Json {
    parse(&format!(r#"{{"geometry": {{"tops": {tops}}}}}"#)).unwrap()
}

/// A holder on the ground and, 3 m east, a thing of the boxes `rows` whose kind's entry states the tops `tops`, at
/// `scale`.
fn furniture(e: &mut Eden, rows: &[[i64; 7]], tops: &str, scale: u64) -> (Id, Id) {
    let level = (Quat::IDENTITY, 0);
    stands(e, &with_tops(tops), solids(rows), level, scale)
}

/// Mugs set on `top` until it is full: where each is from the middle of `top`, mm. No two are one in the other.
fn filled(e: &mut Eden, holder: Id, top: Id) -> Vec<[i64; 3]> {
    let middle = e.pos(top);
    let mut mugs: Vec<[i64; 3]> = Vec::new();
    loop {
        match puts(e, holder, "mug", Word::On, Some(top)) {
            Ok((_, p)) => {
                mugs.push([p.x - middle.x, p.y - middle.y, p.z - middle.z].map(|um| um / 1000));
            }
            Err(r) => {
                assert_eq!(r.name, "setdown.no-room", "{}", r.detail);
                break;
            }
        }
        assert!(mugs.len() < 200, "it fills");
    }
    for (n, a) in mugs.iter().enumerate() {
        for b in &mugs[n + 1..] {
            let [x, z] = [0, 2].map(|k| (a[k] - b[k]).abs());
            assert!(
                a[1] != b[1] || x >= 90 || z >= 90,
                "one in the other: {a:?} {b:?}"
            );
        }
    }
    mugs
}

/// A table that stores its legs alone: the mugs stand on the top its entry states, the first in the middle, each beside
/// the others and wholly on it, until it is full; none goes down on a leg. Where the entry says nothing all is as before:
/// each lands on the same leg, under the drawn top, one in the other.
#[test]
fn mugs_stand_side_by_side_on_a_top_the_boxes_do_not_know() {
    let mut e = world();
    let (holder, table) = furniture(&mut e, &LEGS, TABLE, 1_000_000);
    let mugs = filled(&mut e, holder, table);
    assert!(mugs.len() >= 20, "{mugs:?}");
    assert_eq!(mugs[0], [0, 750, 0]);
    for [x, y, z] in &mugs {
        assert_eq!(*y, 750);
        assert!(
            x.abs() <= 580 - 45 && z.abs() <= 380 - 45,
            "off the top: ({x}, {z})"
        );
    }
    let mut e = world();
    let (holder, table) = furniture(&mut e, &LEGS, "[]", 1_000_000);
    let two = [0; 2].map(|_| on(&mut e, holder, "mug", table));
    assert_eq!((two[0], two[0].y), (two[1], 700_000));
}

/// A bench with one box as high as the board on its back edge: mugs stand on the bench's top, though it lies inside that
/// box, and none in a box that does stand on it. Without the stated top they went on the highest box.
#[test]
fn a_box_as_high_as_what_stands_on_it_is_no_top() {
    let outer = [0, 0, 885, 398, 0, 0, 1500];
    let vice = [600, 0, 100, 398, 0, 920, 1100];
    let top = r#"[{"top_mm": 920, "size_mm": [1700, 640], "at_mm": [0, 50]}]"#;
    let mut e = world();
    let (holder, bench) = furniture(&mut e, &[outer, vice], top, 1_000_000);
    let mugs = filled(&mut e, holder, bench);
    assert!(mugs.len() >= 20, "{mugs:?}");
    assert_eq!(mugs[0], [0, 920, 50]);
    for [x, y, _] in &mugs {
        assert_eq!(*y, 920);
        assert!((x - 600).abs() >= 135, "in the vice: {x}");
    }
    let mut e = world();
    let (holder, bench) = furniture(&mut e, &[outer], "[]", 1_000_000);
    assert_eq!(on(&mut e, holder, "mug", bench).y, 1_500_000);
}

/// Of two stated tops the highest that holds the thing is taken, then the next when it is full; what is too large for the
/// high one goes on the low one.
#[test]
fn the_highest_stated_top_that_holds_it_is_taken() {
    let tops = r#"[{"top_mm": 760, "size_mm": [1200, 600]},
        {"top_mm": 1000, "size_mm": [400, 300], "at_mm": [-400, 0]}]"#;
    let shelf = [-400, 0, 200, 150, 0, 760, 1000];
    let mut e = world();
    let (holder, desk) = furniture(&mut e, &[shelf], tops, 1_000_000);
    let mugs = filled(&mut e, holder, desk);
    let high = mugs.iter().take_while(|m| m[1] == 1000).count();
    assert!(high >= 2, "{mugs:?}");
    assert!(mugs.len() > high + 5, "{mugs:?}");
    assert!(mugs[high..].iter().all(|m| m[1] == 760), "{mugs:?}");
}

/// A thing placed at half its size has its tops at half their height and size; a mug that stood in the drawn top from
/// before stays where it is and keeps the next one off.
#[test]
fn a_top_is_scaled_with_its_thing_and_an_old_mug_counts() {
    let mut e = world();
    let half = LEGS.map(|r| r.map(|n| n / 2));
    let (holder, table) = furniture(&mut e, &half, TABLE, 500_000);
    let mugs = filled(&mut e, holder, table);
    assert_eq!(mugs[0], [0, 375, 0]);
    assert!(
        mugs.iter()
            .all(|m| m[0].abs() <= 290 - 45 && m[2].abs() <= 190 - 45),
        "{mugs:?}"
    );
    let mut e = world();
    let (holder, table) = furniture(&mut e, &LEGS, TABLE, 1_000_000);
    let middle = e.pos(table);
    let sunk = Vec3::new(middle.x, 700_000, middle.z);
    let old = lying(&mut e, "mug", sunk);
    let new = on(&mut e, holder, "mug", table);
    let [x, z] = apart(new, sunk);
    assert_eq!((e.pos(old), new.y), (sunk, 750_000));
    assert!(x >= 90_000 || z >= 90_000, "({x}, {z})");
}

/// A thing that only borrows an entry (a table of another shape that goes by a table's words) is not drawn as that entry
/// is: the entry's tops are not its own, and its boxes are asked as before.
#[test]
fn a_borrowed_entrys_tops_are_not_the_things_own() {
    let mut e = world();
    let entry = r#"{"geometry": {"tops": [{"top_mm": 900, "size_mm": [1160, 760]}]}}"#;
    let entry = Sizes::of(&parse(entry).unwrap());
    let lent = "test:lent";
    e.town.doors.rules.sizes.insert(lent.to_owned(), entry);
    let holder = e.on_ground(spot());
    let row = Value::Array(LOW_TOP.map(Value::Uint).to_vec());
    let fields = BTreeMap::from([
        (crate::ground::scene::F_SOLIDS, Value::Array(vec![row])),
        (F_BORROWS, Value::Text(Name::new(lent).unwrap())),
    ]);
    let to = spot().plus(Vec3::new(3_000_000, 0, 0)).unwrap();
    let (kind, g) = (e.names[3].clone(), e.ground);
    let low = e.create_with(kind, g, to, g, fields);
    assert_eq!(on(&mut e, holder, "mug", low).y, 760_000);
}

/// Holder `body` sets a carry weight, which has a box of its own, down on `top`: how high it stands, µm. The overlap rule
/// judges it there ([`Eden::set_down`]).
fn weight_on(e: &mut Eden, body: Id, top: Id) -> i64 {
    let weight = e.weight_for(body);
    let what = What::Held(weight);
    e.set_down(body, what, Word::On, Some(top), Facing::AsItWas)
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    e.pos(weight).y
}

/// A thing with boxes is judged by the boxes of what it is set on, so where one of those covers the stated top and
/// reaches over it, the thing goes on the box as before; where the drawn top is the higher, it goes on that. A mug, which
/// has none, goes on the stated top of both.
#[test]
fn a_solid_thing_goes_where_the_overlap_rule_lets_it_stand() {
    let bench = r#"[{"top_mm": 920, "size_mm": [1700, 640], "at_mm": [0, 50]}]"#;
    let outer = [0, 0, 885, 398, 0, 0, 1500];
    let low = [0, 0, 580, 380, 0, 0, 735];
    for (rows, tops, weight, mug) in [
        (&[outer][..], bench, 1_500_000, 920_000),
        (&[low][..], TABLE, 750_000, 750_000),
        (&LEGS[..], TABLE, 750_000, 750_000),
    ] {
        let mut e = world();
        let (holder, thing) = furniture(&mut e, rows, tops, 1_000_000);
        assert_eq!(weight_on(&mut e, holder, thing), weight, "{rows:?}");
        let mut e = world();
        let (holder, thing) = furniture(&mut e, rows, tops, 1_000_000);
        assert_eq!(on(&mut e, holder, "mug", thing).y, mug, "{rows:?}");
    }
}

/// A tilted thing's stated tops slope with it: one with no boxes has no top then, as before.
#[test]
fn a_tilted_thing_has_no_stated_top() {
    let [w, _, y, _] = Quat::from_yaw_mdeg(30_000).unwrap().parts();
    let tilted = Quat::new(w, y, 0, 0).unwrap();
    let mut e = world();
    let none = || solids(&[]);
    let (holder, table) = stands(&mut e, &with_tops(TABLE), none(), (tilted, 0), 1_000_000);
    let r = puts(&mut e, holder, "mug", Word::On, Some(table)).expect_err("no top");
    assert_eq!(r.name, "setdown.no-surface", "{}", r.detail);
    let mut e = world();
    let level = (Quat::IDENTITY, 0);
    let (holder, table) = stands(&mut e, &with_tops(TABLE), none(), level, 1_000_000);
    assert_eq!(on(&mut e, holder, "mug", table).y, 750_000);
}

/// A top beside the middle of its thing turns with it: on a table turned a quarter the mugs stand where the top is drawn
/// then.
#[test]
fn a_top_beside_the_middle_turns_with_its_thing() {
    let tops = r#"[{"top_mm": 750, "size_mm": [600, 400], "at_mm": [300, -100]}]"#;
    let quarter = Quat::from_yaw_mdeg(90_000).unwrap();
    let mut e = world();
    let entry = with_tops(tops);
    let (holder, table) = stands(&mut e, &entry, solids(&LEGS), (quarter, 0), 1_000_000);
    let mugs = filled(&mut e, holder, table);
    assert_eq!(mugs[0], [-100, 750, -300]);
    assert!(mugs.len() >= 5, "{mugs:?}");
    for [x, y, z] in &mugs {
        assert_eq!(*y, 750);
        assert!(
            (x + 100).abs() <= 200 - 45 && (z + 300).abs() <= 300 - 45,
            "off the top: ({x}, {z})"
        );
    }
}

/// A thing placed at a scale past counting, in height or to a side, has no top that takes a thing, and the next set-down
/// goes as ever; a length too large to count in µm is none.
#[test]
fn a_top_too_large_to_count_takes_nothing() {
    let vast = r#"[{"top_mm": 1000, "size_mm": [1000, 700]}]"#;
    let most = i64::MAX as u64;
    let mut all = vec![
        (vast.to_owned(), most),
        (vast.to_owned(), 2_000_000_000_000_000_000),
    ];
    // One 4 m to the side of its thing's middle, low enough to be counted in height, scaled until the last place along
    // that axis a number holds is its middle.
    for (at, from) in [([1, 0], spot().x + 3_000_000), ([0, 1], spot().z)] {
        let at = at.map(|k| k * 4000 * if from < 0 { -1 } else { 1 });
        let [x, z] = at;
        all.push((
            format!(r#"[{{"top_mm": 1, "size_mm": [1000, 700], "at_mm": [{x}, {z}]}}]"#),
            ((i64::MAX - from.abs()) / 1000 * 250) as u64,
        ));
    }
    for (vast, scale) in &all {
        let mut e = world();
        let up = (Quat::IDENTITY, 1_000);
        let entry = with_tops(vast);
        let (holder, table) = stands(&mut e, &entry, solids(&LEGS), up, *scale);
        assert!(
            puts(&mut e, holder, "mug", Word::On, Some(table)).is_err(),
            "{scale}: {vast}"
        );
        let mug = lying(&mut e, "mug", spot());
        e.take(holder, mug);
        e.set_down(holder, What::Held(mug), Word::Here, None, Facing::AsItWas)
            .unwrap_or_else(|r| panic!("{scale}: {vast}: {}: {}", r.name, r.detail));
    }
    assert_eq!(um(&Value::Uint(5)), Some(5_000));
    assert_eq!(um(&Value::Nint(4)), Some(-5_000));
    for most in [Value::Uint(i64::MAX as u64), Value::Nint(i64::MAX as u64)] {
        assert_eq!(um(&most), None);
    }
}

/// The library's entries that state their tops, each with its file's name.
fn library() -> Vec<(String, Json)> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    let mut folders = vec![std::path::PathBuf::from(root)];
    let mut out = Vec::new();
    while let Some(folder) = folders.pop() {
        for f in std::fs::read_dir(folder).expect("a folder").flatten() {
            let path = f.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if text.contains("\"tops\"") {
                let name = path.file_stem().unwrap().to_string_lossy();
                out.push((name.into_owned(), parse(&text).expect("an entry")));
            }
        }
    }
    out
}

/// Every entry of the library that states its tops, placed as a creator places one, with the boxes its entry gives it:
/// two mugs stand on a stated top, one beside the other; and a thing with a box of its own, where there is room for it,
/// goes where the overlap rule lets it stand.
#[test]
fn every_library_top_takes_two_mugs() {
    let all = library();
    assert!(all.len() >= 16, "{} entries state tops", all.len());
    let level = (Quat::IDENTITY, 0);
    for (name, entry) in all {
        let own = replica::kinds::defined::solids_of(&entry).unwrap_or_else(|| solids(&[]));
        let stated = Sizes::of(&entry).tops;
        let mut e = world();
        let (holder, thing) = stands(&mut e, &entry, own.clone(), level, 1_000_000);
        let two = [0; 2].map(|_| on(&mut e, holder, "mug", thing));
        let [x, z] = apart(two[0], two[1]);
        let drawn = |m: &Vec3| stated.iter().any(|t| t.top * 1000 == m.y);
        assert!(two.iter().all(drawn), "{name}: {two:?}");
        assert!(x >= 90_000 || z >= 90_000, "{name}: {two:?}");
        let mut e = world();
        let (holder, thing) = stands(&mut e, &entry, own, level, 1_000_000);
        let what = What::Held(e.weight_for(holder));
        if let Err(r) = e.set_down(holder, what, Word::On, Some(thing), Facing::AsItWas) {
            assert_eq!(r.name, "setdown.no-room", "{name}: {}", r.detail);
        }
    }
}

/// Two footprints meet on the plan when they overlap by more than nothing: side by side they do not, nor does a turned
/// one whose bounds alone reach the other; a thing of no size meets the one it lies inside.
#[test]
fn footprints_meet_where_they_overlap() {
    let square = |x: i64, z: i64, r: i64| {
        [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(|[u, v]| [x + u * r, z + v * r])
    };
    let turned = |x: i64, z: i64, r: i64| [[x, z - r], [x + r, z], [x, z + r], [x - r, z]];
    let (one, meets) = (square(0, 0, 50), crate::setdown::overlap);
    assert!(meets(&one, &one));
    assert!(meets(&one, &square(99, 0, 50)));
    assert!(!meets(&one, &square(100, 0, 50)), "side by side");
    assert!(meets(&one, &turned(90, 90, 100)));
    assert!(!meets(&one, &turned(110, 110, 100)), "its bounds alone");
    assert!(meets(&square(0, 0, 0), &one), "a point inside");
    assert!(!meets(&square(50, 0, 0), &one), "a point on its side");
}
