//! #9948: a thing carried in the hand that has no boxes counts as large as its entry says when things are set down: a
//! second cup goes beside the first. On N2's small built world, with made-up things and tops.
use super::*;
use replica::tree::{F_BORROWS, Sizes};

fn spot() -> Vec3 {
    Vec3::new(-39_000_000, 0, 30_000_000)
}

/// Things as their entries state them: width, height and depth, mm, whether a hand carries it, and what it is lain on.
const THINGS: [(&str, [i64; 3], &str); 9] = [
    ("cup", [130, 100, 90], ""),
    ("saucer", [150, 15, 150], ""),
    ("tray", [400, 40, 300], ""),
    ("book", [172, 50, 240], ""),
    (
        "rug",
        [2000, 50, 1400],
        r#", "areas": {"top": {"allows": {"sit": "on", "lie": "on"}}}"#,
    ),
    (
        "cushion",
        [600, 200, 600],
        r#", "areas": {"top": {"allows": {"sit": "on"}}}"#,
    ),
    (
        "mat",
        [820, 150, 2000],
        r#", "slots": {"mat": {"admits": "body", "posture": "lie"}}"#,
    ),
    ("tub", [760, 360, 700], ""),
    ("crate", [570, 570, 470], ""),
];

/// The built world whose set-downs know the sizes of [`THINGS`], as a running world's do.
fn world() -> Eden {
    let mut e = built();
    e.live = true;
    for (name, size, on) in THINGS {
        let text = format!(
            r#"{{"motion": {{"how": "one_hand"}}, "geometry": {{"bounds_mm": {size:?}}}{on}}}"#
        );
        let entry = replica::rules::json::parse(&text).unwrap();
        e.town
            .doors
            .rules
            .sizes
            .insert(format!("test:{name}"), Sizes::of(&entry));
    }
    e
}

/// A `name` with no boxes of its own, on the ground at `at`.
fn lying(e: &mut Eden, name: &str, at: Vec3) -> Id {
    let entry = Value::Text(Name::new(&format!("test:{name}")).unwrap());
    let (kind, g) = (e.names[4].clone(), e.ground);
    e.create_with(kind, g, at, g, BTreeMap::from([(F_BORROWS, entry)]))
}

/// Holder `body` sets a new `name` down by `word`: its id and where it is in the world, µm.
fn puts(
    e: &mut Eden,
    body: Id,
    name: &str,
    word: Word,
    on: Option<Id>,
) -> Result<(Id, Vec3), Refusal> {
    let at = e.pos(body);
    let thing = lying(e, name, Vec3::new(at.x, 0, at.z));
    e.take(body, thing);
    e.set_down(body, What::Held(thing), word, on, Facing::AsItWas)?;
    Ok((thing, e.pos(thing)))
}

fn on(e: &mut Eden, body: Id, name: &str, top: Id) -> Vec3 {
    puts(e, body, name, Word::On, Some(top))
        .unwrap_or_else(|r| panic!("{name}: {}: {}", r.name, r.detail))
        .1
}

/// How far apart two are on the plan, along x and z, µm.
fn apart(a: Vec3, b: Vec3) -> [i64; 2] {
    [(a.x - b.x).abs(), (a.z - b.z).abs()]
}

/// Cups set on one table one after the other stand beside one another, each wholly on the top; before, every one stood
/// on the first one's spot. The first stands in the middle as it did.
#[test]
fn a_second_cup_stands_beside_the_first() {
    let mut e = world();
    let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
    let middle = e.pos(table);
    let cups: Vec<Vec3> = (0..5).map(|_| on(&mut e, holder, "cup", table)).collect();
    assert_eq!(apart(cups[0], middle), [0, 0], "the first in the middle");
    for (n, a) in cups.iter().enumerate() {
        assert_eq!(a.y, 760_000, "cup {n} on the top");
        for b in &cups[n + 1..] {
            let [x, z] = apart(*a, *b);
            assert!(x >= 90_000 || z >= 90_000, "{cups:?}");
        }
    }
    // With no sizes known they all go where the first went.
    e.town.doors.rules.sizes.clear();
    let (holder, table) = {
        let far = spot().plus(Vec3::new(0, 0, 8_000_000)).unwrap();
        tiered(&mut e, far, &[LOW_TOP], 760)
    };
    let two = [0; 2].map(|_| on(&mut e, holder, "cup", table));
    assert_eq!(two[0], two[1]);
}

/// Flat things keep nothing off, and are kept off by nothing flat: a cup goes on the middle where a saucer, a tray or a
/// book lies, a book where a book lies; and on the ground a cup goes down on a rug, a cushion or a mat it is by.
#[test]
fn flat_things_and_things_to_lie_on_keep_nothing_off() {
    for under in ["saucer", "tray", "book"] {
        let mut e = world();
        let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
        let first = on(&mut e, holder, under, table);
        let second = if under == "book" { "book" } else { "cup" };
        assert_eq!(
            on(&mut e, holder, second, table),
            first,
            "{second} on {under}"
        );
    }
    for under in ["rug", "cushion", "mat"] {
        let place = |lies: bool| {
            let mut e = world();
            let holder = e.on_ground(spot());
            if lies {
                lying(
                    &mut e,
                    under,
                    spot().plus(Vec3::new(500_000, 0, 0)).unwrap(),
                );
            }
            let got = puts(&mut e, holder, "cup", Word::Here, None);
            got.unwrap_or_else(|r| panic!("{under}: {}: {}", r.name, r.detail))
                .1
        };
        assert_eq!(place(true), place(false), "a cup by a {under}");
    }
}

/// A cup goes on a crate that stands on the ground, though the crate stands there; and beside a crate that has no boxes.
#[test]
fn a_cup_goes_on_a_crate_and_not_into_one() {
    let mut e = world();
    let (holder, crate_) = tiered(&mut e, spot(), &[[0, 0, 285, 235, 0, 0, 570]], 570);
    assert_eq!(on(&mut e, holder, "cup", crate_).y, 570_000);
    let by = spot().plus(Vec3::new(700_000, 0, 0)).unwrap();
    let loose = lying(&mut e, "crate", by);
    let (_, cup) = puts(&mut e, holder, "cup", Word::NextTo, Some(loose))
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    let [x, z] = apart(cup, by);
    assert!(x >= 285_000 || z >= 235_000, "in the crate: ({x}, {z})");
}

/// A small top fills up; then the refusal says where to go on: another top near with room, else down where one stands.
/// What is larger than the top goes on it as before, while nothing stands there.
#[test]
fn a_full_top_refuses_and_says_where_there_is_room() {
    let mut e = world();
    let small = [0, 0, 230, 100, 0, 0, 700];
    let (holder, stand) = tiered(&mut e, spot(), &[small], 700);
    let mut cups = 0;
    let full = loop {
        match puts(&mut e, holder, "cup", Word::On, Some(stand)) {
            Ok(_) => cups += 1,
            Err(r) => break r,
        }
        assert!(cups < 9, "it fills");
    };
    assert!(cups >= 2, "{cups}");
    assert_eq!(full.name, "setdown.no-room");
    assert!(
        full.detail
            .ends_with("; next: set it down where you stand (`here`)"),
        "{}",
        full.detail
    );
    // The cup refused is still in the hand: another table comes near.
    let near = spot().plus(Vec3::new(0, 0, 2_000_000)).unwrap();
    let (other, table) = tiered(&mut e, near, &[LOW_TOP], 760);
    let r = puts(&mut e, other, "cup", Word::On, Some(stand)).expect_err("full");
    let next = format!(
        "; next: set it on {}, or down where you stand (`here`)",
        show(table)
    );
    assert!(r.detail.ends_with(&next), "{}", r.detail);
    let mut e = world();
    let (holder, stand) = tiered(&mut e, spot(), &[small], 700);
    let tub = on(&mut e, holder, "tub", stand);
    assert_eq!(apart(tub, e.pos(stand)), [0, 0], "a tub on a small stand");
    let r = puts(&mut e, holder, "cup", Word::On, Some(stand)).expect_err("under the tub");
    assert_eq!(r.name, "setdown.no-room");
}

/// Where a table's boxes know only its leg (Eden's round tables stand so), a thing that fills that top keeps nothing off
/// it: the next goes on as it did before, on the spot of the first.
#[test]
fn a_top_too_small_for_one_thing_is_never_full() {
    let mut e = world();
    let (holder, table) = tiered(&mut e, spot(), &[[0, 0, 45, 45, 0, 0, 720]], 720);
    let first = on(&mut e, holder, "tub", table);
    for next in ["cup", "book", "tub", "saucer"] {
        assert_eq!(on(&mut e, holder, next, table), first, "{next}");
    }
    // A door's edge under a lintel 60 mm above it: a tub goes there as it did.
    let far = spot().plus(Vec3::new(0, 0, 8_000_000)).unwrap();
    let (holder, edge) = tiered(&mut e, far, &[[0, 0, 400, 20, 0, 0, 720]], 720);
    let row = [0, 0, 600, 60, 0, 780, 1000].map(Value::Uint).to_vec();
    let lintel = Value::Array(vec![Value::Array(row)]);
    let (kind, g, at) = (e.names[3].clone(), e.ground, e.pos(edge));
    let lintel = BTreeMap::from([(crate::ground::scene::F_SOLIDS, lintel)]);
    e.create_with(kind, g, at, g, lintel);
    assert_eq!(on(&mut e, holder, "tub", edge).y, 720_000);
}

/// What the world itself puts down always comes down: a thing left behind amid cups that leave no place goes where it
/// went before, and with a place free it goes beside them.
#[test]
fn what_is_left_behind_comes_down_amid_cups() {
    for step in [0, 150_000] {
        let mut e = world();
        let first = lying(&mut e, "tub", spot());
        if step > 0 {
            // Tubs over all of the 3 m a place is looked for in.
            for n in -5..=5 {
                for k in -5..=5 {
                    let at = Vec3::new(spot().x + n * 700_000, 0, spot().z + k * 650_000);
                    lying(&mut e, "tub", at);
                }
            }
        }
        let cup = lying(
            &mut e,
            "cup",
            spot().plus(Vec3::new(9_000_000, 0, 1_000_000)).unwrap(),
        );
        let hd = e.header();
        let rules = e.town.doors.rules.clone();
        let (mint, g) = (&mut e.mint, e.ground);
        let none = |_: &Name| None;
        let sd = e.town.with_ground(|tree, ground| {
            let mut w = World {
                tree,
                rules: &rules,
                ground,
                sized: None,
                outlines: &none,
                header: &hd,
                mint,
            };
            super::super::plan_left(&mut w, cup, g, spot(), &[])
        });
        let at = sd
            .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail))
            .chosen
            .pose
            .position;
        let [x, z] = apart(at, e.pos(first));
        let beside = x >= 380_000 || z >= 350_000;
        assert_eq!(beside, step == 0, "({x}, {z}), all taken: {}", step > 0);
    }
}
