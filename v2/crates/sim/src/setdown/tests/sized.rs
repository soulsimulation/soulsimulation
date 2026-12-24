//! #9948: a thing carried in the hand that has no boxes counts as large as its entry says when things are set down: a
//! second mug goes beside the first. On N2's small built world, with made-up things and tops.
use super::*;
use replica::tree::{F_BORROWS, F_SCALE, Sizes};

pub(super) fn spot() -> Vec3 {
    Vec3::new(-39_000_000, 0, 30_000_000)
}

/// Things as their entries state them: width, height and depth, mm, whether a hand carries it, and what it is lain on.
const THINGS: [(&str, [i64; 3], &str); 11] = [
    ("mug", [130, 100, 90], ""),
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
    ("chair", [440, 915, 418], ""),
    ("kettle", [560, 260, 200], ""),
];

/// The built world whose set-downs know the sizes of [`THINGS`], as a running world's do.
pub(super) fn world() -> Eden {
    let mut e = built();
    e.live = true;
    // One of the weight's kind, as each table here is, may have a thing standing in it.
    let weight = e.names[3].as_str().to_owned();
    let kinds = &mut e.town.doors.rules.kinds;
    let children = &mut kinds.get_mut(&weight).expect("the weight").children;
    children.insert("thing".to_owned());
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
pub(super) fn lying(e: &mut Eden, name: &str, at: Vec3) -> Id {
    let entry = Value::Text(Name::new(&format!("test:{name}")).unwrap());
    let (kind, g) = (e.names[4].clone(), e.ground);
    e.create_with(kind, g, at, g, BTreeMap::from([(F_BORROWS, entry)]))
}

/// Holder `body` sets a new `name` down by `word`: its id and where it is in the world, µm.
pub(super) fn puts(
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

pub(super) fn on(e: &mut Eden, body: Id, name: &str, top: Id) -> Vec3 {
    puts(e, body, name, Word::On, Some(top))
        .unwrap_or_else(|r| panic!("{name}: {}: {}", r.name, r.detail))
        .1
}

/// How far apart two are on the plan, along x and z, µm.
pub(super) fn apart(a: Vec3, b: Vec3) -> [i64; 2] {
    [(a.x - b.x).abs(), (a.z - b.z).abs()]
}

/// Mugs set on one table one after the other stand beside one another, each wholly on the top; before, every one stood
/// on the first one's spot. The first stands in the middle as it did.
#[test]
fn a_second_mug_stands_beside_the_first() {
    let mut e = world();
    let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
    let middle = e.pos(table);
    let mugs: Vec<Vec3> = (0..5).map(|_| on(&mut e, holder, "mug", table)).collect();
    assert_eq!(apart(mugs[0], middle), [0, 0], "the first in the middle");
    for (n, a) in mugs.iter().enumerate() {
        assert_eq!(a.y, 760_000, "mug {n} on the top");
        for b in &mugs[n + 1..] {
            let [x, z] = apart(*a, *b);
            assert!(x >= 90_000 || z >= 90_000, "{mugs:?}");
        }
    }
    // With no sizes known they all go where the first went.
    e.town.doors.rules.sizes.clear();
    let (holder, table) = {
        let far = spot().plus(Vec3::new(0, 0, 8_000_000)).unwrap();
        tiered(&mut e, far, &[LOW_TOP], 760)
    };
    let two = [0; 2].map(|_| on(&mut e, holder, "mug", table));
    assert_eq!(two[0], two[1]);
}

/// Flat things keep nothing off, and are kept off by nothing flat: a mug goes on the middle where a saucer, a tray or a
/// book lies, a book where a book lies; and on the ground a mug goes down on a rug, a cushion or a mat it is by.
#[test]
fn flat_things_and_things_to_lie_on_keep_nothing_off() {
    for under in ["saucer", "tray", "book"] {
        let mut e = world();
        let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
        let first = on(&mut e, holder, under, table);
        let second = if under == "book" { "book" } else { "mug" };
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
            let got = puts(&mut e, holder, "mug", Word::Here, None);
            got.unwrap_or_else(|r| panic!("{under}: {}: {}", r.name, r.detail))
                .1
        };
        assert_eq!(place(true), place(false), "a mug by a {under}");
    }
}

/// A mug goes on a crate that stands on the ground, though the crate stands there; and beside a crate that has no boxes.
#[test]
fn a_mug_goes_on_a_crate_and_not_into_one() {
    let mut e = world();
    let (holder, crate_) = tiered(&mut e, spot(), &[[0, 0, 285, 235, 0, 0, 570]], 570);
    assert_eq!(on(&mut e, holder, "mug", crate_).y, 570_000);
    let by = spot().plus(Vec3::new(700_000, 0, 0)).unwrap();
    let loose = lying(&mut e, "crate", by);
    let (_, mug) = puts(&mut e, holder, "mug", Word::NextTo, Some(loose))
        .unwrap_or_else(|r| panic!("{}: {}", r.name, r.detail));
    let [x, z] = apart(mug, by);
    assert!(x >= 285_000 || z >= 235_000, "in the crate: ({x}, {z})");
}

/// A small top fills up; then the refusal says where to go on: another top near with room, else down where one stands.
/// What is larger than the top goes on it as before, while nothing stands there.
#[test]
fn a_full_top_refuses_and_says_where_there_is_room() {
    let mut e = world();
    let small = [0, 0, 230, 100, 0, 0, 700];
    let (holder, stand) = tiered(&mut e, spot(), &[small], 700);
    let mut mugs = 0;
    let full = loop {
        match puts(&mut e, holder, "mug", Word::On, Some(stand)) {
            Ok(_) => mugs += 1,
            Err(r) => break r,
        }
        assert!(mugs < 9, "it fills");
    };
    assert!(mugs >= 2, "{mugs}");
    assert_eq!(full.name, "setdown.no-room");
    assert!(
        full.detail
            .ends_with("; next: set it down where you stand (`here`)"),
        "{}",
        full.detail
    );
    // The mug refused is still in the hand: another table comes near.
    let near = spot().plus(Vec3::new(0, 0, 2_000_000)).unwrap();
    let (other, table) = tiered(&mut e, near, &[LOW_TOP], 760);
    let r = puts(&mut e, other, "mug", Word::On, Some(stand)).expect_err("full");
    let next = format!(
        "; next: set it on {}, or down where you stand (`here`)",
        show(table)
    );
    assert!(r.detail.ends_with(&next), "{}", r.detail);
    // Not one its Soul cannot see; nor what stands in the full thing itself, however much room that has.
    e.unseen.insert(table);
    let (kind, at) = (e.names[3].clone(), Vec3::new(0, 0, 600_000));
    let row = LOW_TOP.map(Value::Uint).to_vec();
    let solids = Value::Array(vec![Value::Array(row)]);
    let fields = BTreeMap::from([(crate::ground::scene::F_SOLIDS, solids)]);
    let within = e.create_with(kind, stand, at, stand, fields);
    let r = puts(&mut e, other, "mug", Word::On, Some(stand)).expect_err("full");
    assert!(
        r.detail
            .ends_with("; next: set it down where you stand (`here`)"),
        "{}, {} stands in it",
        r.detail,
        show(within)
    );
    let mut e = world();
    let (holder, stand) = tiered(&mut e, spot(), &[small], 700);
    let tub = on(&mut e, holder, "tub", stand);
    assert_eq!(apart(tub, e.pos(stand)), [0, 0], "a tub on a small stand");
    let r = puts(&mut e, holder, "mug", Word::On, Some(stand)).expect_err("under the tub");
    assert_eq!(r.name, "setdown.no-room");
}

/// Where a table's boxes know only its leg (Eden's round tables stand so), a thing that fills that top keeps nothing off
/// it: the next goes on as it did before, on the spot of the first.
#[test]
fn a_top_too_small_for_one_thing_is_never_full() {
    let mut e = world();
    let (holder, table) = tiered(&mut e, spot(), &[[0, 0, 45, 45, 0, 0, 720]], 720);
    let first = on(&mut e, holder, "tub", table);
    for next in ["mug", "book", "tub", "saucer"] {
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

/// What the world itself puts down always comes down: a thing left behind amid mugs that leave no place goes where it
/// went before, and with a place free it goes beside them.
#[test]
fn what_is_left_behind_comes_down_amid_mugs() {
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
        let mug = lying(
            &mut e,
            "mug",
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
                unseen: &|_| false,
                header: &hd,
                mint,
            };
            super::super::plan_left(&mut w, mug, g, spot(), &[])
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

/// A thing placed at a scale past counting (the most a record holds is `i64::MAX`) has no size: it keeps nothing off, and
/// it is set down as one of no size is.
#[test]
fn a_size_too_large_to_count_is_no_size() {
    for scale in [i64::MAX as u64, 1_000_000_000_000_000, 20_000_000_000] {
        let mut e = world();
        let (holder, table) = tiered(&mut e, spot(), &[LOW_TOP], 760);
        let first = on(&mut e, holder, "mug", table);
        let (kind, g) = (e.names[4].clone(), e.ground);
        let entry = Value::Text(Name::new("test:tub").unwrap());
        let fields = BTreeMap::from([(F_BORROWS, entry), (F_SCALE, Value::Uint(scale))]);
        let vast = e.create_with(kind, g, e.pos(holder), g, fields);
        let beside = on(&mut e, holder, "mug", table);
        assert_eq!(beside.y, 760_000, "{scale}");
        assert_ne!(beside, first, "{scale}");
        e.take(holder, vast);
        e.set_down(holder, What::Held(vast), Word::Here, None, Facing::AsItWas)
            .unwrap_or_else(|r| panic!("{scale}: {}: {}", r.name, r.detail));
    }
}

/// Sets mugs on `stand` until one is refused: that mug, still in the hand of `body`, and what the refusal says.
fn fill(e: &mut Eden, body: Id, stand: Id) -> (Id, String) {
    for _ in 0..9 {
        let at = e.pos(body);
        let mug = lying(e, "mug", Vec3::new(at.x, 0, at.z));
        e.take(body, mug);
        if let Some(said) = refused(e, body, mug, stand) {
            return (mug, said);
        }
    }
    panic!("it fills");
}

/// What the refusal says of `mug` in the hand of `body` on the full `stand`; none when it went on.
fn refused(e: &mut Eden, body: Id, mug: Id, stand: Id) -> Option<String> {
    let what = What::Held(mug);
    let r = e.set_down(body, what, Word::On, Some(stand), Facing::AsItWas);
    r.err().map(|r| {
        assert_eq!(r.name, "setdown.no-room", "{}", r.detail);
        r.detail
    })
}

/// Another top near and `here` are named only where the thing fits: with the floor taken all round, the refusal of a full
/// top sends its Soul to neither, and names the free table alone once there is one.
#[test]
fn a_full_top_offers_the_floor_only_where_there_is_room() {
    let mut e = world();
    let small = [0, 0, 230, 100, 0, 0, 700];
    let (holder, stand) = tiered(&mut e, spot(), &[small], 700);
    let (mug, said) = fill(&mut e, holder, stand);
    let floor = "; next: set it down where you stand (`here`)";
    assert!(said.ends_with(floor), "{said}");
    for n in -5..=5 {
        for k in -5..=5 {
            let at = Vec3::new(spot().x + n * 700_000, 0, spot().z + k * 650_000);
            lying(&mut e, "tub", at);
        }
    }
    let r = e.set_down(holder, What::Held(mug), Word::Here, None, Facing::AsItWas);
    assert!(r.is_err(), "the floor is taken");
    let said = refused(&mut e, holder, mug, stand).expect("full");
    let on = "; next: walk to where there is room, and set it down there (`here`)";
    assert!(said.ends_with(on), "{said}");
    let near = spot().plus(Vec3::new(0, 0, 2_000_000)).unwrap();
    let (_, table) = tiered(&mut e, near, &[LOW_TOP], 760);
    let said = refused(&mut e, holder, mug, stand).expect("full");
    let on = format!("; next: set it on {}", show(table));
    assert!(said.ends_with(&on), "{said}");
}

/// A thing at a place too far to count is no neighbour: nothing is kept off by it, and it is never a table near.
#[test]
fn a_place_too_far_to_count_is_no_neighbour() {
    let place = |lies: Option<(usize, i64)>| {
        let mut e = world();
        let small = [0, 0, 230, 100, 0, 0, 700];
        let (holder, stand) = tiered(&mut e, spot(), &[small], 700);
        if let Some((way, end)) = lies {
            let mut at = [spot().x + 3_000_000, 0, spot().z];
            at[way] = end;
            let at = Vec3::new(at[0], at[1], at[2]);
            lying(&mut e, "mug", at);
            // One that states boxes, as a table does, and has none: over the ground these stand on, as it cuts the ground.
            if way == 1 {
                let (kind, g) = (e.names[3].clone(), e.ground);
                let none = Value::Array(Vec::new());
                let fields = BTreeMap::from([(crate::ground::scene::F_SOLIDS, none)]);
                e.create_with(kind, g, at, g, fields);
            }
        }
        let first = on(&mut e, holder, "mug", stand);
        let second = on(&mut e, holder, "mug", stand);
        let (mug, said) = fill(&mut e, holder, stand);
        let next = said.split("; next: ").nth(1).map(str::to_owned);
        e.set_down(holder, What::Held(mug), Word::Here, None, Facing::AsItWas)
            .unwrap_or_else(|r| panic!("{lies:?}: {}: {}", r.name, r.detail));
        (first, second, next, e.pos(mug))
    };
    let alone = place(None);
    for way in 0..3 {
        for end in [i64::MAX, i64::MIN] {
            assert_eq!(place(Some((way, end))), alone, "{way} {end}");
        }
    }
}
