//! Which of a slot's places a thing goes to where some have a thing lying loose in the way: the loose things over a
//! holder are collected once per choice, and the choice is the one made when they were looked for anew at each place. On
//! N2's small built world, with the library's own slots of places.
use super::sized::{lying, spot, world};
use super::*;
use crate::compare::{BOXES_MOST, Boxes, COMPARED, PAIRS_MOST, Pairs, few};
use crate::edit::safety::through;
use crate::forms::amounts::{Around, Asks, SHAPES, View, boxes, place_blocked, spot_now};
use crate::ground::scene::{
    F_SLOTS, F_SOLIDS, PLACES_MOST, SLOT_PLACES_MOST, slot_places, slot_point, slot_spot,
    slot_spots, xform_to,
};
use replica::kinds::defined::slots_of;
use replica::kinds::solid;
use replica::rules::json::Value as Json;
use replica::tree::{F_BORROWS, Rules};

/// Whether `thing` would stand in something loose on `into` at `at` turned `turn`, all of it looked for at this one place.
fn meets(tree: &Tree, rules: &Rules, thing: Id, into: Id, (at, turn): (Vec3, Quat)) -> bool {
    let view = View { tree, out: &[] };
    let holder = tree.handle(into).unwrap();
    let goes = tree.node(tree.handle(thing).unwrap()).unwrap();
    let mut up = Some(holder);
    while let Some(frame) = up {
        let n = tree.node(frame).unwrap();
        up = n.parent().and_then(|p| tree.handle(p));
        for c in tree.children(frame).unwrap() {
            let other = tree.node(*c).unwrap();
            let Some(p) = other.place() else { continue };
            let rests = matches!(p.support, Support::Surface { surface, .. } if surface == into);
            if !rests || other.id() == thing || other.slot().is_some() {
                continue;
            }
            let (id, of) = (Some(other.id()), other.kind());
            let theirs = boxes(&view, rules, id, of, p.position, p.orientation);
            let x = xform_to(tree, holder, frame).unwrap();
            let (at, turn) = (x.point(at).unwrap(), x.rot.then(turn).unwrap());
            let own = boxes(&view, rules, Some(thing), goes.kind(), at, turn);
            let through = |a| theirs.iter().any(|b| through(a, b).is_some());
            if own.iter().any(through) {
                return true;
            }
        }
    }
    false
}

/// The place `thing` goes to in slot `slot` of `into`, which holds nothing yet, by [`meets`] at each place in turn: the
/// first clear one, else the first.
fn each_in_turn(tree: &Tree, rules: &Rules, thing: Id, into: Id, slot: u64) -> Vec3 {
    let h = tree.handle(into).unwrap();
    let slots = tree.node(h).unwrap().fields()[&F_SLOTS].clone();
    let (spots, turn) = slot_spots(&slots, slot).unwrap();
    let point = slot_point(tree, h, slot).unwrap();
    let clear = |o: &Vec3| !meets(tree, rules, thing, into, (point.plus(*o).unwrap(), turn));
    spots.iter().copied().find(clear).unwrap_or(spots[0])
}

/// A thing on the ground at [`spot`], turned `yaw` millidegrees, with the slots `slots` of its entry.
fn holder(e: &mut Eden, slots: Value, yaw: i64) -> Id {
    let (kind, g) = (e.names[3].clone(), e.ground);
    let turn = Quat::from_yaw_mdeg(yaw).unwrap();
    let fields = BTreeMap::from([(F_SLOTS, slots)]);
    e.create_turned(kind, g, (spot(), turn), g, fields)
}

/// A `name` lying loose on `on` at `at` in its frame, turned as it is: a child of the ground, or of `on` itself.
fn loose(e: &mut Eden, name: &str, on: Id, at: Vec3, within: bool) {
    let entry = Value::Text(Name::new(&format!("test:{name}")).unwrap());
    let parent = if within { on } else { e.ground };
    let t = &e.town.tree;
    let (from, to) = (t.handle(on).unwrap(), t.handle(parent).unwrap());
    let x = xform_to(t, from, to).unwrap();
    let place = (x.point(at).unwrap(), x.rot);
    let kind = e.names[4].clone();
    let fields = BTreeMap::from([(F_BORROWS, entry)]);
    e.create_turned(kind, parent, place, on, fields);
}

/// The library's entries with a slot of several places, each with its slots' numbers.
fn with_places() -> Vec<(String, Json, Vec<u64>)> {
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
            if !text.contains("\"places_mm\"") {
                continue;
            }
            let entry = parse(&text).expect("an entry");
            let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
            let of_places = (1..)
                .zip(slots)
                .filter(|(_, (_, s))| s.get("places_mm").is_some())
                .map(|(n, _)| n)
                .collect();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            out.push((name, entry, of_places));
        }
    }
    out
}

/// Every slot of places of the library, its thing turned: with a mug lying in one place more each time, at the place or
/// a little beside it, on the ground or in the thing, the choice is the one each place looked at in turn gives.
#[test]
fn one_look_around_chooses_as_a_look_at_each_place_did() {
    let all = with_places();
    assert!(all.len() >= 19, "{} entries have places", all.len());
    let (mut asked, mut further) = (0, 0);
    for (name, entry, of_places) in all {
        let slots = slots_of(&entry).expect("its slots");
        for slot in of_places {
            let mut e = world();
            let on = holder(&mut e, slots.clone(), 30_000);
            let mug = lying(&mut e, "mug", Vec3::new(spot().x + 3_000_000, 0, spot().z));
            let (spots, _) = slot_spots(&slots, slot).expect("its places");
            let h = e.town.tree.handle(on).unwrap();
            let point = slot_point(&e.town.tree, h, slot).expect("its point");
            for k in 0..=spots.len() {
                let (tree, rules) = (&e.town.tree, &e.town.doors.rules);
                let once = spot_now(tree, rules, mug, on, slot).expect("a place");
                let each = each_in_turn(tree, rules, mug, on, slot);
                assert_eq!(once, each, "{name}, slot {slot}, {k} mugs lie there");
                asked += 1;
                further += usize::from(once != spots[0]);
                if let Some(o) = spots.get(k) {
                    let aside = Vec3::new([0, 40_000][k % 2], 0, 0);
                    let at = point.plus(*o).unwrap().plus(aside).unwrap();
                    loose(&mut e, "mug", on, at, k % 3 == 1);
                }
            }
        }
    }
    assert!(asked >= 190, "{asked} choices compared");
    assert!(further >= 60, "{further} went past the first place");
}

/// A slot of 300 places with something lying across them all, so each is compared: the choice reads no more of the world
/// than one among three places does.
#[test]
fn a_choice_among_hundreds_of_places_looks_around_once() {
    let reads = |places: i64| {
        let rows: Vec<String> = (0..places)
            .map(|k| format!("[{}, 700, {}]", k % 20 * 40 - 380, k / 20 * 40 - 280))
            .collect();
        let text = format!(
            r#"{{"slots": {{"top": {{"admits": "thing", "most": {places}, "at_mm": [0, 700, 0], "places_mm": [{}]}}}}}}"#,
            rows.join(", ")
        );
        let mut e = world();
        let slots = slots_of(&parse(&text).unwrap()).unwrap();
        let on = holder(&mut e, slots, 0);
        let mug = lying(&mut e, "mug", Vec3::new(spot().x + 3_000_000, 0, spot().z));
        loose(&mut e, "rug", on, Vec3::new(0, 700_000, 0), false);
        let (tree, rules) = (&e.town.tree, &e.town.doors.rules);
        let count = |choose: &dyn Fn() -> Vec3| {
            tree.reset_reads();
            let at = choose();
            (at, tree.reads().0)
        };
        let once = count(&|| spot_now(tree, rules, mug, on, 1).expect("a place"));
        let each = count(&|| each_in_turn(tree, rules, mug, on, 1));
        assert_eq!(once.0, each.0, "{places} places");
        (once.1, each.1)
    };
    let (few, many) = (reads(3), reads(300));
    assert!(few.0 > 0, "the reads are counted");
    assert_eq!(few.0, many.0, "reads among 3 places and among 300");
    assert!(many.1 > 50 * many.0, "looked for at each place: {many:?}");
}

/// Rows of a thing's box field, each `[cx, cz, hx, hz, yaw, y0, y1]`, mm.
fn rows(all: impl Iterator<Item = [i64; 7]>) -> Value {
    let row = |r: [i64; 7]| Value::Array(r.map(replica::sky::int).to_vec());
    Value::Array(all.map(row).collect())
}

/// `n` upright boards of 10 mm, 40 mm from one to the next, a metre deep: two of these set 20 mm aside of each other stand
/// with the one's boards in the other's gaps, whatever `n` and however far they are moved along the boards.
fn comb(n: i64) -> Value {
    rows((0..n).map(|k| [k * 40, 0, 5, 500, 0, 0, 100]))
}

/// A thing with the boxes `all` on `on`, at `at` in its frame, a child of the ground.
fn boxed(e: &mut Eden, all: Value, on: Id, at: Vec3) -> Id {
    let t = &e.town.tree;
    let x = xform_to(t, t.handle(on).unwrap(), t.handle(e.ground).unwrap()).unwrap();
    let place = (x.point(at).unwrap(), x.rot);
    let (kind, g) = (e.names[4].clone(), e.ground);
    e.create_turned(kind, g, place, on, BTreeMap::from([(F_SOLIDS, all)]))
}

/// The slots field of a thing whose slots name each so many places, `at(k)` mm from the middle of its top.
fn of_places(each: &[i64], at: impl Fn(i64) -> [i64; 2]) -> Value {
    let row = |(n, places): (i64, &i64)| {
        let mut r = vec![n, 0, 700, 0, 0, *places, 0, 0];
        for k in 0..*places {
            let [x, z] = at(k);
            r.extend([x, 700, z]);
        }
        Value::Array(r.into_iter().map(replica::sky::int).collect())
    };
    Value::Array((1..).zip(each).map(row).collect())
}

/// A thing standing in slot `slot` of `on`, `x` mm along from the slot's point.
fn stands_in(e: &mut Eden, on: Id, slot: u64, x: i64) {
    let kind = e.names[4].clone();
    let node = e.mint.mint().unwrap();
    let pose = Pose {
        frame: Frame {
            node: on,
            slot: Some(slot),
        },
        position: Vec3::new(x * 1000, 0, 0),
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let change = replica::effects::Change::Create {
        node,
        kind,
        pose,
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let rest = replica::effects::Rest::new();
    let made = vec![replica::effects::ChangeRec { change, rest }];
    let body = replica::effects::Body::Changes(made);
    let p = e.world_part(vec![(on, Audience::Everyone, body)]);
    e.commit(p);
}

/// Where `thing` goes in the first slot of `on`, mm, and how many comparisons that took.
fn chosen(e: &Eden, thing: Id, on: Id) -> ([i64; 2], usize) {
    COMPARED.set(0);
    let o = spot_now(&e.town.tree, &e.town.doors.rules, thing, on, 1).expect("a place");
    ([o.x / 1000, o.z / 1000], COMPARED.get())
}

/// However many boxes a thing has, places a slot and things lie there, a choice holds each thing against each place it
/// looks at once, and [`PAIRS_MOST`] pairs of boxes at most; so does the look at the one place chosen.
#[test]
fn a_choice_of_place_compares_so_much_and_no_more() {
    for (own, places, lie, theirs) in [
        (100, 3, 1, 100),
        (1, 300, 2, 1),
        (64, 64, 20, 64),
        (2_000, 2_000, 100, 65),
        (64, 2_000, 100, 64),
    ] {
        let mut e = world();
        let slots = of_places(&[places], |k| [0, k % 100 + k / 100 * 1_000]);
        let on = holder(&mut e, slots, 0);
        let g = e.ground;
        let thing = boxed(&mut e, comb(own), g, Vec3::new(9_000_000, 0, 0));
        for _ in 0..lie {
            boxed(&mut e, comb(theirs), on, Vec3::new(20_000, 700_000, 0));
        }
        let what = format!("{own} boxes, {places} places, {lie} things of {theirs}");
        let looked = usize::try_from(places).unwrap().min(SLOT_PLACES_MOST);
        let lie = usize::try_from(lie).unwrap();
        let (_, compared) = chosen(&e, thing, on);
        println!("choices: {what}: {compared} compared");
        assert!(compared > 0, "{what}: the comparisons are counted");
        assert!(compared <= looked * lie + PAIRS_MOST, "{what}: {compared}");
        COMPARED.set(0);
        let by = Asks { hands: 2, soul: g };
        place_blocked(&e.town.tree, &e.town.doors.rules, by, thing, on, 1);
        let again = COMPARED.get() - compared;
        assert!(again <= lie + PAIRS_MOST, "{what}, once chosen: {again}");
    }
    // What lies aside is held against the first place once, none of its boxes.
    let mut e = world();
    let on = holder(&mut e, of_places(&[20], |k| [0, k * 100]), 0);
    let g = e.ground;
    let thing = boxed(&mut e, comb(64), g, Vec3::new(9_000_000, 0, 0));
    for _ in 0..100 {
        boxed(&mut e, comb(64), on, Vec3::new(-6_000_000, 700_000, 0));
    }
    assert_eq!(chosen(&e, thing, on), ([0, 0], 100));
}

/// A choice among many slots looks round their holder once: the boxes of what goes there and of each thing that
/// lies there are read once, however many slots are asked of and how often, and each slot is answered as when it is asked
/// of alone. Another holder is looked round once more.
#[test]
fn a_choice_among_many_slots_looks_around_once() {
    let mut e = world();
    let g = e.ground;
    let small = e.names[4].as_str().to_owned();
    let kinds = &mut e.town.doors.rules.kinds;
    kinds.get_mut(&small).expect("the small thing").hands = Some(1);
    let slots = of_places(&[1; 40], |_| [0, 0]);
    let on = holder(&mut e, slots.clone(), 0);
    let other = holder(&mut e, slots, 0);
    // Wider than two things may touch.
    let boards = |n: i64| rows((0..n).map(|k| [k * 40, 0, 12, 500, 0, 0, 100]));
    let thing = boxed(&mut e, boards(3), g, Vec3::new(9_000_000, 0, 0));
    for _ in 0..25 {
        boxed(&mut e, boards(7), on, Vec3::new(0, 700_000, 0));
    }
    let (tree, rules) = (&e.town.tree, &e.town.doors.rules);
    let by = Asks { hands: 2, soul: g };
    let around = Around::thing(tree, rules, thing).expect("a thing");
    let asked = |on| {
        let mut read = 0;
        for slot in (1..=40).chain(1..=40) {
            let alone = place_blocked(tree, rules, by, thing, on, slot);
            SHAPES.set(0);
            assert_eq!(around.blocked(by, on, slot), alone, "slot {slot}");
            read += SHAPES.get();
            assert_eq!(alone.is_some(), on != other, "slot {slot}");
        }
        read
    };
    assert_eq!(asked(on), 26, "what goes there, and 25 that lie there");
    assert_eq!(asked(other), 0, "nothing lies on it");
}

/// Of a slot of more places than are looked at, with those taken, none is free, as a put finds it; another slot's are,
/// until it holds as many things as it has places, though they stand beside these.
#[test]
fn i10498_a_slot_whose_first_places_are_taken_is_full() {
    let most = i64::try_from(SLOT_PLACES_MOST).unwrap();
    let mut e = world();
    let weight = e.names[3].as_str().to_owned();
    let kinds = &mut e.town.doors.rules.kinds;
    let holds = &mut kinds.get_mut(&weight).expect("the weight").slots;
    for slot in [1, 2] {
        holds.entry(slot).or_default().insert("thing".to_owned());
    }
    let on = holder(&mut e, of_places(&[100, 2], |k| [k * 40, 0]), 0);
    let g = e.ground;
    let thing = boxed(&mut e, comb(1), g, Vec3::new(9_000_000, 0, 0));
    let full = |e: &Eden| {
        let around = Around::thing(&e.town.tree, &e.town.doors.rules, thing).unwrap();
        [1, 2].map(|slot| around.full(on, slot))
    };
    for k in 0..most {
        assert_eq!(full(&e), [false, false], "{k} stand there");
        stands_in(&mut e, on, 1, k * 40);
    }
    assert_eq!(full(&e), [true, false], "{most} of 100 stand there");
    let (tree, rules) = (&e.town.tree, &e.town.doors.rules);
    assert_eq!(spot_now(tree, rules, thing, on, 1), None);
    assert!(spot_now(tree, rules, thing, on, 2).is_some());
    stands_in(&mut e, on, 2, 15);
    assert_eq!(full(&e), [true, false], "one beside the two places");
    stands_in(&mut e, on, 2, 25);
    assert_eq!(full(&e), [true, true], "two beside the two places");
}

/// A place in the gap between a thing's boxes is clear while its boxes are compared one by one, and counts as taken where
/// they are more than that: then the next place is chosen.
#[test]
fn a_thing_of_very_many_boxes_counts_as_the_one_round_them() {
    let most = i64::try_from(BOXES_MOST).unwrap();
    for (boxes, wants) in [(7, 0), (most, 0), (most + 1, -520)] {
        let mut e = world();
        let slots = of_places(&[2], |k| [k * -520, 0]);
        let on = holder(&mut e, slots, 0);
        let g = e.ground;
        // Wider than two things may touch, narrower than the gap.
        let board = rows([[0, 0, 12, 500, 0, 0, 100]].into_iter());
        let thing = boxed(&mut e, board, g, Vec3::new(9_000_000, 0, 0));
        boxed(&mut e, comb(boxes), on, Vec3::new(-20_000, 700_000, 0));
        assert_eq!(chosen(&e, thing, on).0, [wants, 0], "{boxes} boxes");
    }
}

/// Of a slot of many places the first [`SLOT_PLACES_MOST`] are looked at: with all but the last of these taken up by
/// something loose the thing goes there, with that one taken up too to the first, where the put is refused by what lies
/// there.
#[test]
fn the_first_places_of_a_slot_are_looked_at() {
    let most = i64::try_from(SLOT_PLACES_MOST).unwrap();
    for (over, wants) in [(0, 0), (3, 3), (most - 1, most - 1), (most, 0)] {
        let mut e = world();
        let small = e.names[4].as_str().to_owned();
        let kinds = &mut e.town.doors.rules.kinds;
        kinds.get_mut(&small).expect("the small thing").hands = Some(1);
        let slots = of_places(&[2 * most], |k| [k * 40, 0]);
        let on = holder(&mut e, slots, 0);
        let g = e.ground;
        let small = rows([[0, 0, 10, 10, 0, 0, 100]].into_iter());
        let thing = boxed(&mut e, small, g, Vec3::new(9_000_000, 0, 0));
        if over > 0 {
            let half = over * 20;
            let long = rows([[half - 20, 0, half, 100, 0, 0, 100]].into_iter());
            boxed(&mut e, long, on, Vec3::new(0, 700_000, 0));
        }
        let what = format!("{over} places taken up");
        assert_eq!(chosen(&e, thing, on).0, [wants * 40, 0], "{what}");
        let by = Asks { hands: 2, soul: g };
        let (tree, rules) = (&e.town.tree, &e.town.doors.rules);
        let refused = place_blocked(tree, rules, by, thing, on, 1).map(|r| r.name);
        let blocked = (over == most).then_some("place-blocked");
        assert_eq!(refused, blocked, "{what}");
    }
}

/// The places given of a thing's slots: all of an ordinary one's, the first of very many, and one of every slot.
#[test]
fn a_thing_gives_so_many_of_its_places() {
    let given = |each: &[i64]| {
        let slots = of_places(each, |k| [k * 40, 0]);
        let of = |n: u64| {
            let (spots, _) = slot_spots(&slots, n).expect("its places");
            let last = i64::try_from(spots.len()).unwrap() - 1;
            assert_eq!(spots.last().unwrap().x, last * 40_000, "the first ones");
            assert_eq!(slot_places(&slots, n), each[n as usize - 1].max(1) as usize);
            spots.len()
        };
        (1..=each.len() as u64).map(of).collect::<Vec<_>>()
    };
    assert_eq!(given(&[20, 0, 7, 16]), [20, 1, 7, 16]);
    assert_eq!(given(&[64, 65, 10_000]), [64, 64, 64]);
    assert_eq!(
        given(&[64, 60, 70, 60, 20, 5, 0]),
        [64, 60, 64, 60, 8, 1, 1]
    );
    assert_eq!((SLOT_PLACES_MOST, PLACES_MOST), (64, 256));
    // The next free one is looked for among those, whatever stands there.
    let slots = of_places(&[10_000], |k| [k * 40, 0]);
    let taken: Vec<Vec3> = (0..1_000).map(|k| Vec3::new(k * 40_000, 0, 0)).collect();
    COMPARED.set(0);
    assert_eq!(slot_spot(&slots, 1, &taken), None, "the first 64 are taken");
    assert!((1..=64_000).contains(&COMPARED.get()));
}

/// What came to where a set-down goes is compared in as few steps: each thing once and [`PAIRS_MOST`] pairs at most.
#[test]
fn what_came_beside_a_set_down_is_compared_so_much_and_no_more() {
    let mut e = world();
    let g = e.ground;
    let things: Vec<Id> = (0..100)
        .map(|_| boxed(&mut e, comb(64), g, Vec3::ZERO))
        .collect();
    let board = |k: i64| {
        let (x0, x1) = (k * 40_000 + 15_000, k * 40_000 + 25_000);
        [[x0, -9_000], [x1, -9_000], [x1, 9_000], [x0, 9_000]]
    };
    let (tree, rules) = (&e.town.tree, &e.town.doors.rules);
    let met = |boards: i64, things: &[Id]| {
        COMPARED.set(0);
        let own = Boxes::outlines((0..boards).map(board).collect()).unwrap();
        let pairs = Pairs::default();
        let meets = |t: &&Id| crate::setdown::meets(rules, tree, **t, g, (&own, &pairs));
        let met = things.iter().filter(meets).count();
        (met, COMPARED.get())
    };
    assert_eq!(met(7, &things[..1]), (0, 1 + 7 * 64), "in its gaps");
    assert_eq!(met(65, &things[..1]).0, 1, "as the one round them");
    let (_, compared) = met(64, &things);
    assert!(compared <= things.len() + PAIRS_MOST, "{compared}");
}

/// The one row round many covers them all, turned ones and ones below nought too, by less than two millimetres more.
#[test]
fn the_one_row_round_many_covers_them() {
    let of = |n: i64| rows((0..n).map(|k| [k * 7 - 300, -k, 11, 3, k * 5_000, -k, 40 + k]));
    let read = |v: Value| {
        let fields = BTreeMap::from([(F_SOLIDS, v)]);
        solid::now(&fields, Vec3::ZERO, Quat::IDENTITY).unwrap()
    };
    assert_eq!(few(of(64)), Some(of(64)), "as they are");
    let all = read(of(65));
    let one = read(few(of(65)).unwrap());
    assert_eq!(one.len(), 1);
    // The least and the greatest of `of`'s corners along side `k` of the plan.
    let span = |of: &[solid::Solid], k: usize| {
        let at = || of.iter().flat_map(|b| b.ring.iter().map(|p| p[k]));
        (at().min().unwrap(), at().max().unwrap())
    };
    for k in 0..2 {
        let ((lo, hi), (all_lo, all_hi)) = (span(&one, k), span(&all, k));
        assert!((0..2_000).contains(&(all_lo - lo)), "{lo} for {all_lo}");
        assert!((0..2_000).contains(&(hi - all_hi)), "{hi} for {all_hi}");
    }
    assert_eq!((one[0].y0, one[0].y1), (-64_000, 104_000));
    // As far as a row may reach, 1,000 km, and no farther: a row that can be read.
    let far = 1_000_000_000;
    let ends = |k| [if k == 0 { -far } else { far }, 0, far, 1, 0, 0, 1];
    let one = read(few(rows((0..65).map(ends))).unwrap());
    let um = far * 1000;
    assert_eq!((one[0].ring[0][0], one[0].ring[1][0]), (-um, um));
    let bad = rows([[i64::MAX, 0, 1, 1, 0, 0, 1]; 65].into_iter());
    assert_eq!(few(bad), None, "rows that can't be read");
}
