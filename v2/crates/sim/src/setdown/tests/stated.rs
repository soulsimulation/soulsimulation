//! #10175: a thing whose entry states its tops (`geometry.tops`) has things set down on those, at the height they are
//! drawn, whatever its boxes know. On N2's small built world, with made-up furniture.
use super::sized::{apart, lying, on, puts, spot, world};
use super::*;
use replica::tree::{F_BORROWS, F_SCALE, Sizes};
use replica::world_model::plain;

/// Four legs 60 mm square, 700 mm high: all the boxes a table with a thin top has.
const LEGS: [[i64; 7]; 4] = [
    [-520, -320, 30, 30, 0, 0, 700],
    [520, -320, 30, 30, 0, 0, 700],
    [-520, 320, 30, 30, 0, 0, 700],
    [520, 320, 30, 30, 0, 0, 700],
];
const TABLE: &str = r#"[{"top_mm": 750, "size_mm": [1160, 760]}]"#;

/// A holder on the ground and, 3 m east, a thing of the boxes `rows` whose kind's entry states the tops `tops`, at
/// `scale`.
fn furniture(e: &mut Eden, at: Vec3, rows: &[[i64; 7]], tops: &str, scale: u64) -> (Id, Id) {
    let int = |n: i64| match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    };
    let entry = format!(r#"{{"geometry": {{"tops": {tops}}}}}"#);
    let entry = Sizes::of(&replica::rules::json::parse(&entry).unwrap());
    let kind = e.names[3].clone();
    let name = plain(kind.as_str()).to_owned();
    e.town.doors.rules.sizes.insert(name, entry);
    let rows = rows.iter().map(|r| Value::Array(r.map(int).to_vec()));
    let solids = Value::Array(rows.collect());
    let mut fields = BTreeMap::from([(crate::ground::scene::F_SOLIDS, solids)]);
    if scale != 1_000_000 {
        fields.insert(F_SCALE, Value::Uint(scale));
    }
    let holder = e.on_ground(at);
    let g = e.ground;
    let to = Vec3::new(at.x + 3_000_000, 0, at.z);
    (holder, e.create_with(kind, g, to, g, fields))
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
    let (holder, table) = furniture(&mut e, spot(), &LEGS, TABLE, 1_000_000);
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
    let (holder, table) = furniture(&mut e, spot(), &LEGS, "[]", 1_000_000);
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
    let (holder, bench) = furniture(&mut e, spot(), &[outer, vice], top, 1_000_000);
    let mugs = filled(&mut e, holder, bench);
    assert!(mugs.len() >= 20, "{mugs:?}");
    assert_eq!(mugs[0], [0, 920, 50]);
    for [x, y, _] in &mugs {
        assert_eq!(*y, 920);
        assert!((x - 600).abs() >= 135, "in the vice: {x}");
    }
    let mut e = world();
    let (holder, bench) = furniture(&mut e, spot(), &[outer], "[]", 1_000_000);
    assert_eq!(on(&mut e, holder, "mug", bench).y, 1_500_000);
}

/// Of two stated tops the highest that holds the thing is taken, then the next when it is full; what is too large for the
/// high one goes on the low one.
#[test]
fn the_highest_stated_top_that_holds_it_is_taken() {
    let tops = r#"[{"top_mm": 760, "size_mm": [1200, 600]},
        {"top_mm": 1000, "size_mm": [300, 200], "at_mm": [-400, 0]}]"#;
    let shelf = [-400, 0, 150, 100, 0, 760, 1000];
    let mut e = world();
    let (holder, desk) = furniture(&mut e, spot(), &[shelf], tops, 1_000_000);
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
    let (holder, table) = furniture(&mut e, spot(), &half, TABLE, 500_000);
    let mugs = filled(&mut e, holder, table);
    assert_eq!(mugs[0], [0, 375, 0]);
    assert!(
        mugs.iter()
            .all(|m| m[0].abs() <= 290 - 45 && m[2].abs() <= 190 - 45),
        "{mugs:?}"
    );
    let mut e = world();
    let (holder, table) = furniture(&mut e, spot(), &LEGS, TABLE, 1_000_000);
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
    let entry = Sizes::of(&replica::rules::json::parse(entry).unwrap());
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
