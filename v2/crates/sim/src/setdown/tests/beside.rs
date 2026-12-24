//! #10338: what is put down beside a thing that stands on a table goes on that table, clear of what is there, or is
//! refused with what to do instead; it never goes down on the floor unsaid. On N2's small built world.
use super::sized::{apart, lying, puts, spot, world};
use super::*;

/// Two boards 600 by 400 mm, at 500 and 1000 mm: a shelf's.
const BOARDS: [[u64; 7]; 2] = [
    [0, 0, 300, 200, 0, 480, 500],
    [0, 0, 300, 200, 0, 980, 1000],
];

/// A `name` standing at `at` in `top`'s frame, on `top`.
fn standing_on(e: &mut Eden, name: &str, top: Id, at: Vec3) -> Id {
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
                let fields = BTreeMap::from([(crate::ground::scene::F_SOLIDS, solids)]);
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
/// there is nothing beside it: refused, and never down on the floor.
#[test]
fn beside_a_mug_in_a_place_of_the_table() {
    for (inside, top) in [(false, 760), (true, 1200)] {
        let mut e = world();
        let rows = [[0, 0, 600, 900, 0, 0, top]];
        let (holder, table) = tiered(&mut e, spot(), &rows, 760);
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
