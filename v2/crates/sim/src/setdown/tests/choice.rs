//! Which of a slot's places a thing goes to where some have a thing lying loose in the way: the loose things over a
//! holder are collected once per choice, and the choice is the one made when they were looked for anew at each place. On
//! N2's small built world, with the library's own slots of places.
use super::sized::{lying, spot, world};
use super::*;
use crate::edit::safety::through;
use crate::forms::amounts::{View, boxes, spot_now};
use crate::ground::scene::{F_SLOTS, slot_point, slot_spots, xform_to};
use replica::kinds::defined::slots_of;
use replica::rules::json::Value as Json;
use replica::tree::{F_BORROWS, Rules};

/// Whether `thing` would stand in something loose on `into` at `at` turned `turn`, all of it looked for at this one place.
fn meets(tree: &Tree, rules: &Rules, thing: Id, into: Id, (at, turn): (Vec3, Quat)) -> bool {
    let view = View { tree, out: &[] };
    let holder = tree.handle(into).unwrap();
    let kind = tree.node(tree.handle(thing).unwrap()).unwrap().kind();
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
            let own = boxes(&view, rules, Some(thing), kind, at, turn);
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
