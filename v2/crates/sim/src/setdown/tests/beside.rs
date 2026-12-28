//! #10338: what is put down beside a thing that stands on a table goes on that table, clear of what is there, or is
//! refused with what to do instead; it never goes down on the floor unsaid. On N2's small built world.
use super::sized::{apart, lying, puts, spot, world};
use super::stated::{LEGS, TABLE, solids, stands, with_tops};
use super::*;
use crate::ground::scene::F_SOLIDS;
use crate::setdown::keeps_clear;
use replica::tree::Sizes;
use replica::world_model::plain;

/// Two boards 600 by 400 mm, at 500 and 1000 mm: a shelf's.
const BOARDS: [[u64; 7]; 2] = [
    [0, 0, 300, 200, 0, 480, 500],
    [0, 0, 300, 200, 0, 980, 1000],
];

/// A `name` standing at `at` in `top`'s frame, on `top`.
pub(super) fn standing_on(e: &mut Eden, name: &str, top: Id, at: Vec3) -> Id {
    let entry = Value::Text(Name::new(&format!("test:{name}")).unwrap());
    let kind = e.names[4].clone();
    let fields = BTreeMap::from([(replica::tree::F_BORROWS, entry)]);
    e.create_with(kind, top, at, top, fields)
}

/// Holder `body` puts a new mug by `word` the thing `by`: where it is.
fn beside(e: &mut Eden, body: Id, word: Word, by: Id) -> Vec3 {
    puts(e, body, "mug", word, Some(by))
        .unwrap_or_else(|r| panic!("{}: {}: {}", word.name(), r.name, r.detail))
        .1
}

/// Next to a mug on a table is on the table, near it and not in it, by each of the words that say so; one after the
/// other they stand side by side.
#[test]
fn beside_a_mug_on_a_table_is_on_the_table() {
    for word in [Word::NextTo, Word::Against, Word::InFrontOf, Word::Behind] {
        let mut e = world();
        let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
        // A mug, or for the words that need a front a box as large.
        let on_top = Vec3::new(0, 760_000, 0);
        let first = match word {
            Word::NextTo | Word::Against => standing_on(&mut e, "mug", table, on_top),
            _ => {
                let solid = [0, 0, 65, 45, 0, 0, 100].map(Value::Uint).to_vec();
                let solids = Value::Array(vec![Value::Array(solid)]);
                let fields = BTreeMap::from([(F_SOLIDS, solids)]);
                let kind = e.names[4].clone();
                e.create_with(kind, table, on_top, table, fields)
            }
        };
        let mut mugs = vec![e.pos(first)];
        for _ in 0..4 {
            mugs.push(beside(&mut e, holder, word, first));
        }
        for (n, a) in mugs.iter().enumerate() {
            assert_eq!(a.y, 760_000, "{}: mug {n} of {mugs:?}", word.name());
            for b in &mugs[n + 1..] {
                let [x, z] = apart(*a, *b);
                assert!(x >= 90_000 || z >= 90_000, "{}: {mugs:?}", word.name());
            }
        }
        if word == Word::NextTo {
            let [x, z] = apart(mugs[0], mugs[1]);
            assert!(x <= 200_000 && z <= 200_000, "beside it: ({x}, {z})");
        }
    }
}

/// Beside a flat thing is clear of it too: a mug by a book does not go on the book, nor a book under a mug.
#[test]
fn beside_a_flat_thing_is_not_on_it() {
    for (there, comes) in [("book", "mug"), ("mug", "book"), ("book", "book")] {
        let mut e = world();
        let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
        let (first, at) = puts(&mut e, holder, there, Word::On, Some(table)).unwrap();
        let (_, by) = puts(&mut e, holder, comes, Word::NextTo, Some(first)).unwrap();
        let half = |name: &str| match name {
            "mug" => [65_000, 45_000],
            _ => [86_000, 120_000],
        };
        let ([x, z], a, b) = (apart(at, by), half(there), half(comes));
        assert_eq!(by.y, 760_000, "{comes} by {there}");
        assert!(
            x >= a[0] + b[0] || z >= a[1] + b[1],
            "{comes} by {there}: ({x}, {z})"
        );
    }
}

/// On a shelf it stays on the board the first stands on. When that board is full it is refused, the mug still in the
/// hand, and the next step is one that works: the shelf's other board.
#[test]
fn beside_on_a_shelf_is_on_the_same_board_and_a_full_board_refuses() {
    let mut e = world();
    let (holder, shelf) = tiered(&mut e, spot(), &BOARDS, 1000);
    let first = standing_on(&mut e, "mug", shelf, Vec3::new(0, 500_000, 0));
    let other = e.on_ground(spot().plus(Vec3::new(0, 0, 900_000)).unwrap());
    let mut mugs = 0;
    let full = loop {
        match puts(&mut e, holder, "mug", Word::NextTo, Some(first)) {
            Ok((_, p)) => assert_eq!(p.y, 500_000, "mug {mugs} on the same board"),
            Err(r) => break r,
        }
        mugs += 1;
        assert!(mugs < 40, "it fills");
    };
    assert!(mugs >= 6, "{mugs}");
    assert_eq!(full.name, "setdown.no-room", "{}", full.detail);
    let says = format!(
        "no room beside {} on {}; next: set it on {}, or down where you stand (`here`)",
        show(first),
        show(shelf),
        show(shelf)
    );
    assert_eq!(full.detail, says);
    // A shelf its Soul cannot see is not named, as the next step or otherwise.
    e.unseen.insert(shelf);
    let r = puts(&mut e, other, "mug", Word::NextTo, Some(first)).expect_err("full");
    let start = format!(
        "no room beside {} on what it stands on; next: ",
        show(first)
    );
    assert!(r.detail.starts_with(&start), "{}", r.detail);
    assert!(!r.detail.contains(&show(shelf)), "{}", r.detail);
    e.unseen.clear();
    // It is still in the hand, and the step named is taken.
    let t = &e.town.tree;
    let held: Vec<Id> = t
        .children(t.handle(holder).unwrap())
        .unwrap()
        .iter()
        .map(|c| t.node(*c).unwrap().id())
        .collect();
    let [held] = held[..] else {
        panic!("one mug in the hand: {held:?}")
    };
    let to = What::Held(held);
    e.set_down(holder, to, Word::On, Some(shelf), Facing::AsItWas)
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    assert_eq!(e.pos(held).y, 1_000_000);
}

/// A mug in a table's own place has others put beside it on the table. In a place that is on no top (a crate's inside)
/// there is nothing beside it: refused, and never down on the floor. In such a place made for it alone (one that states
/// no room for things in general) it has them put on the ground by the crate, as before.
#[test]
fn beside_a_mug_in_a_place_of_the_table() {
    for (inside, general, top) in [(false, false, 760), (true, true, 1200), (true, false, 1200)] {
        let mut e = world();
        if general {
            let entry = r#"{"slots": {"in": {"admits": "thing", "fits_mm": [400, 400, 400]}}}"#;
            let entry = Sizes::of(&replica::rules::json::parse(entry).unwrap());
            let name = plain(e.names[3].as_str()).to_owned();
            e.town.doors.rules.sizes.insert(name, entry);
        }
        let rows = [[0, 0, 600, 900, 0, 0, top]];
        let (holder, table) = tiered(&mut e, spot(), &rows, 760);
        let other = e.on_ground(spot().plus(Vec3::new(0, 0, 3_000_000)).unwrap());
        // The table's place takes a thing.
        let kind = e.names[3].as_str().to_owned();
        let slots = &mut e.town.doors.rules.kinds.get_mut(&kind).unwrap().slots;
        slots.entry(1).or_default().insert("thing".to_owned());
        let at = e.pos(table);
        let mug = lying(&mut e, "mug", Vec3::new(at.x, 0, at.z - 2_000_000));
        let (hd, id) = (e.header(), e.mint.mint().unwrap());
        let to = Frame {
            node: table,
            slot: Some(1),
        };
        let moved = transfer(&hd, mug, Audience::Everyone, to, id);
        let p = e.world_part(moved.to_vec());
        e.commit(p);
        assert_eq!(e.pos(mug), Vec3::new(at.x, 760_000, at.z), "in its place");
        let got = puts(&mut e, holder, "mug", Word::NextTo, Some(mug));
        if !inside {
            let (_, by) = got.unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
            let [x, z] = apart(by, e.pos(mug));
            assert_eq!(by.y, 760_000);
            assert!(x >= 90_000 || z >= 90_000, "({x}, {z})");
            continue;
        }
        if !general {
            let (_, by) = got.unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
            assert_eq!(by.y, 0, "by the crate");
            continue;
        }
        // What does not go into such a place as large as its entry says is no thing to put beside it there.
        let (_, rug) = puts(&mut e, other, "rug", Word::NextTo, Some(mug))
            .unwrap_or_else(|r| panic!("a rug: {}: {}", r.name, r.detail));
        assert_eq!(rug.y, 0, "a rug by the crate");
        let r = got.expect_err("no top beside it");
        assert_eq!(r.name, "setdown.no-room");
        let says = format!(
            "{} stands in {}, and there is no top beside it there; next: set it on {}",
            show(mug),
            show(table),
            show(table)
        );
        assert!(r.detail.starts_with(&says), "{}", r.detail);
    }
}

/// Beside what stands on the ground is on the ground, as it was: a table, a mug, a mug on a low step; and beside a mug
/// on a deck people walk on it is on the deck.
#[test]
fn beside_what_stands_on_the_ground_is_on_the_ground() {
    let mut e = world();
    let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
    let by_table = beside(&mut e, holder, Word::NextTo, table);
    assert_eq!(by_table.y, 0, "by a table");
    let loose = lying(
        &mut e,
        "mug",
        spot().plus(Vec3::new(0, 0, 3_000_000)).unwrap(),
    );
    assert_eq!(
        beside(&mut e, holder, Word::NextTo, loose).y,
        0,
        "by a mug on the ground"
    );
    let far = spot().plus(Vec3::new(0, 0, 8_000_000)).unwrap();
    let (other, step) = tiered(&mut e, far, &[[0, 0, 300, 300, 0, 0, 150]], 150);
    let (low, at) = puts(&mut e, other, "mug", Word::On, Some(step)).unwrap();
    assert_eq!(at.y, 150_000);
    assert_eq!(
        beside(&mut e, other, Word::NextTo, low).y,
        0,
        "by a mug on a low step"
    );

    let mut e = built_with_a_deck_with_no_way_down();
    let isle = e.nodes["isle/floor-0"];
    let body = e.body(isle, Vec3::new(1_000_000, 2_400_000, 0), isle);
    let small = e.names[4].clone();
    let there = e.create(small, isle, Vec3::new(0, 2_400_000, 1_000_000), isle);
    let w = e.weight_for(body);
    e.set_down(
        body,
        What::Held(w),
        Word::NextTo,
        Some(there),
        Facing::AsItWas,
    )
    .unwrap_or_else(|r| panic!("on a deck: {}: {}", r.name, r.detail));
    assert_eq!(e.pos(w).y, 2_400_000, "on the deck");
}

/// Out of reach it is refused with a point to stand at, and from there it goes beside the mug on the table.
#[test]
fn beside_a_mug_out_of_reach_names_a_point_it_is_reached_from() {
    let mut e = world();
    let (_, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
    let at = e.pos(table);
    let mug = standing_on(&mut e, "mug", table, Vec3::new(0, 760_000, 0));
    let start = far_from(&e, at);
    let far = e.on_ground(start);
    e.reach = true;
    let r = puts(&mut e, far, "mug", Word::NextTo, Some(mug)).expect_err("too far");
    assert_eq!(r.name, "out-of-reach", "{}", r.detail);
    let [x, z] = named_point(&r);
    let there = e.on_ground(Vec3::new(x, 0, z));
    let by = beside(&mut e, there, Word::NextTo, mug);
    assert_eq!(by.y, 760_000);
    let [x, z] = apart(by, at);
    assert!(
        (x >= 90_000 || z >= 90_000) && x <= 400_000 && z <= 400_000,
        "beside it: ({x}, {z})"
    );
}

/// A thing too high for a table, or too large for the top with nothing on it, goes on the ground by the table, as before;
/// a kettle goes on it.
#[test]
fn what_does_not_go_on_a_table_goes_on_the_ground_by_it() {
    for word in [Word::NextTo, Word::Against] {
        for (name, y) in [("chair", 0), ("rug", 0), ("crate", 0), ("kettle", 760_000)] {
            let mut e = world();
            let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
            let mug = standing_on(&mut e, "mug", table, Vec3::new(0, 760_000, 0));
            let (_, at) = puts(&mut e, holder, name, word, Some(mug))
                .unwrap_or_else(|r| panic!("{name}: {}: {}", r.name, r.detail));
            assert_eq!(at.y, y, "{name} {} a mug on a table", word.name());
        }
    }
    // A top too small for a tray with nothing on it: the tray goes on the ground. A mug would go on it alone, and is
    // told that beside the other there is no room.
    let small = [0, 0, 150, 100, 0, 0, 760];
    let mut e = world();
    let (holder, table) = tiered(&mut e, spot(), &[small], 760);
    let mug = standing_on(&mut e, "mug", table, Vec3::new(0, 760_000, 0));
    let (_, tray) = puts(&mut e, holder, "tray", Word::NextTo, Some(mug)).unwrap();
    assert_eq!(tray.y, 0);
    let r = puts(&mut e, holder, "mug", Word::NextTo, Some(mug)).expect_err("full");
    assert_eq!(r.name, "setdown.no-room", "{}", r.detail);
}

/// A table whose top is in two halves of one height, a gap between them: beside a mug is on the half the mug stands on.
#[test]
fn beside_on_a_top_of_two_halves_is_on_the_same_half() {
    let halves = [[0, 0, 150, 300, 0, 0, 760], [400, 0, 150, 300, 0, 0, 760]];
    // At the edge of each that looks at the other.
    for x in [80_000, 320_000] {
        let mut e = world();
        let (holder, table) = tiered(&mut e, spot(), &halves, 760);
        let mug = standing_on(&mut e, "mug", table, Vec3::new(x, 760_000, 0));
        let by = beside(&mut e, holder, Word::NextTo, mug);
        let [dx, dz] = apart(by, e.pos(mug));
        assert_eq!(by.y, 760_000);
        assert!(dx <= 160_000 && dz <= 200_000, "from {x}: ({dx}, {dz})");
    }
}

/// On a table turned an eighth and larger than its entry says, beside a mug is on the top as it is drawn.
#[test]
fn beside_on_a_turned_and_larger_table() {
    let turned = Quat::from_yaw_mdeg(45_000).unwrap();
    let mut e = world();
    let entry = with_tops(TABLE);
    let (holder, table) = stands(&mut e, &entry, solids(&LEGS), (turned, 0), 1_200_000);
    let (mug, at) = puts(&mut e, holder, "mug", Word::On, Some(table)).unwrap();
    assert_eq!(at.y, 900_000);
    let mut mugs = vec![at];
    for _ in 0..6 {
        mugs.push(beside(&mut e, holder, Word::NextTo, mug));
    }
    for (n, a) in mugs.iter().enumerate() {
        assert_eq!(a.y, 900_000, "{mugs:?}");
        for b in &mugs[n + 1..] {
            let far = a.apart(*b);
            assert!(far >= 90_000, "{mugs:?}");
        }
    }
}

/// Beside a mug on a table with somebody asleep on it, the thing keeps clear of the sleeper as it would on the ground.
#[test]
fn beside_on_a_top_somebody_lies_on_is_clear_of_them() {
    let table_and_mug = || {
        let mut e = world();
        let kind = e.names[3].as_str().to_owned();
        let kinds = &mut e.town.doors.rules.kinds;
        let body = kinds[e.holder.as_str()].owner.clone();
        kinds.get_mut(&kind).unwrap().children.insert(body);
        let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
        let mug = standing_on(&mut e, "mug", table, Vec3::new(0, 760_000, 0));
        (e, holder, table, mug)
    };
    let clear = |mug: Vec3, body: Vec3| {
        let lo = [mug.x - 65_000, mug.z - 45_000];
        keeps_clear(lo, [lo[0] + 130_000, lo[1] + 90_000], body, Size::Standard)
    };
    // With nobody there it goes to one side of the mug; then somebody lies there.
    let (mut e, holder, _, mug) = table_and_mug();
    let free = beside(&mut e, holder, Word::NextTo, mug);
    let [dx, dz] = [free.x - e.pos(mug).x, free.z - e.pos(mug).z].map(|d| d * 3);
    let (mut e, holder, table, mug) = table_and_mug();
    let sleeper = e.body(table, Vec3::new(dx, 760_000, dz), table);
    let sleeper = e.pos(sleeper);
    assert!(!clear(free, sleeper), "{free:?}, {sleeper:?}");
    let by = beside(&mut e, holder, Word::NextTo, mug);
    assert_eq!(by.y, 760_000);
    assert!(clear(by, sleeper), "{by:?}, {sleeper:?}");
}

/// Beside a mug on a thing that is under way, or on one that its Soul may not use, is on the ground, as before.
#[test]
fn beside_on_a_thing_under_way_or_not_ones_to_use_is_on_the_ground() {
    let to = Value::Array(vec![Value::Uint(0); 2]);
    let goes = BTreeMap::from([(5, to), (6, Value::Uint(1))]);
    let private = (replica::who_may::F_ACCESS, Value::Uint(2));
    let under_way = (replica::schedule::F_STEER, Value::Map(goes));
    for (field, value) in [private, under_way] {
        let mut e = world();
        let row = LOW_TOP.map(|n| n as i64);
        let fields = BTreeMap::from([(F_SOLIDS, solids(&[row])), (field, value)]);
        let holder = e.on_ground(spot());
        let (kind, g) = (e.names[3].clone(), e.ground);
        let at = spot().plus(Vec3::new(3_000_000, 0, 0)).unwrap();
        let table = e.create_with(kind, g, at, g, fields);
        let mug = standing_on(&mut e, "mug", table, Vec3::new(0, 760_000, 0));
        let by = beside(&mut e, holder, Word::NextTo, mug);
        assert_eq!(by.y, 0, "field {field}");
    }
}

/// A table is where the clock has it, not where it was at a tick the world still owes: one that has left on its course
/// by then has nothing put on it.
#[test]
fn beside_on_a_table_that_has_left_by_the_clock_is_on_the_ground() {
    use replica::schedule::course::{Course, Shape, Station};
    const S: Micros = 1_000_000;
    for (owed, y) in [(0, 760_000), (65 * S, 0)] {
        let mut e = world();
        let holder = e.on_ground(spot());
        let at = spot().plus(Vec3::new(3_000_000, 0, 0)).unwrap();
        let far = at.plus(Vec3::new(0, 0, 9_000_000)).unwrap();
        let stop = |at| Station { at, dwell: 60 * S };
        let course = Course {
            stations: vec![stop(at), stop(far)],
            shape: Shape::ThereAndBack,
            speed: 1_000_000,
            t0: e.at,
            within: 1_000 * S,
            going: Default::default(),
        };
        let fields = BTreeMap::from([
            (F_SOLIDS, solids(&[LOW_TOP.map(|n| n as i64)])),
            (replica::schedule::F_COURSE, course.to_value()),
        ]);
        let (kind, g) = (e.names[3].clone(), e.ground);
        let table = e.create_with(kind, g, at, g, fields);
        let mug = standing_on(&mut e, "mug", table, Vec3::new(0, 760_000, 0));
        e.owed = owed;
        let by = beside(&mut e, holder, Word::NextTo, mug);
        assert_eq!(by.y, y, "{owed} µs behind the clock");
    }
}

/// Asked to face the mug it is put beside, a thing does so from where it stands, whatever part of the table that is.
#[test]
fn beside_a_mug_and_facing_it() {
    for (x, z) in [(400_000, 0), (-400_000, 500_000), (0, 0)] {
        let mut e = world();
        let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
        let mug = standing_on(&mut e, "mug", table, Vec3::new(x, 760_000, z));
        let at = e.pos(holder);
        let new = lying(&mut e, "mug", Vec3::new(at.x, 0, at.z));
        e.take(holder, new);
        let to = Facing::Toward(mug);
        e.set_down(holder, What::Held(new), Word::NextTo, Some(mug), to)
            .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
        let frame = root_of(&e.town.tree, new).unwrap();
        let front = frame.rot.rotate(Vec3::new(0, 0, 1_000)).unwrap();
        let (dx, dz) = (e.pos(mug).x - frame.pos.x, e.pos(mug).z - frame.pos.z);
        // The nearest quarter turn: more along the way to the mug than across it.
        let (along, across) = (front.x * dx + front.z * dz, front.x * dz - front.z * dx);
        assert_eq!(frame.pos.y, 760_000);
        assert!(
            along > 0 && along >= across.abs(),
            "({x}, {z}): {front:?}, to ({dx}, {dz})"
        );
    }
}

/// Nothing is put `on` a thing that is private to someone else: the refusal says whose it is and what to do instead, the
/// thing stays in the hand, and each next step it names works. On one's own, and on another's public one, it goes.
#[test]
fn on_a_thing_that_is_private_to_another_is_refused_and_the_next_steps_work() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    for (own, access) in [(true, 2), (false, 1), (false, 2)] {
        let mut e = world();
        let holder = e.on_ground(spot());
        let other = e.on_ground(spot().plus(Vec3::new(0, 0, 1_500_000)).unwrap());
        let row = LOW_TOP.map(|n| n as i64);
        let owner = if own { holder } else { other };
        let fields = BTreeMap::from([
            (F_SOLIDS, solids(&[row])),
            (F_OWNER, e.souls[&owner].to_value()),
            (F_ACCESS, Value::Uint(access)),
        ]);
        let (kind, g) = (e.names[3].clone(), e.ground);
        let at = spot().plus(Vec3::new(3_000_000, 0, 0)).unwrap();
        let table = e.create_with(kind, g, at, g, fields);
        let got = puts(&mut e, holder, "mug", Word::On, Some(table));
        if own || access == 1 {
            assert_eq!(got.map(|(_, p)| p.y), Ok(760_000), "own {own}");
            continue;
        }
        let r = got.expect_err("another's private table");
        let says = format!(
            "who may: it is Soul {}'s and private; next: set it down beside it (`next_to`) or where you stand (`here`), \
             or ask its owner",
            replica::world_model::show(e.souls[&other])
        );
        assert_eq!((r.name, r.detail), ("object.private", says));
        for (word, by) in [(Word::NextTo, Some(table)), (Word::Here, None)] {
            let put = puts(&mut e, holder, "mug", word, by);
            assert_eq!(put.map(|(_, p)| p.y), Ok(0), "{}", word.name());
        }
    }
}
