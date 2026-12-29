//! Served: an undo of land that an edit shaped asks what an edit of it is asked, of what stands there by now (#10541). It
//! raises no ground through a building in a pit and takes none from under a thing on a hill: that ground stays, named with
//! what stands there, and so does what the edit had lifted with it. Nor does an undo put a thing back into a hill that a
//! newer edit made where it stood, or over a pit.
use super::undo_after::{Yard, does, walks};
use super::*;
use sim::ground::scene::{F_OUTLINE, F_TILES};
use std::collections::BTreeSet;

/// The middle of the land that is shaped, m: open ground far from what the test world has.
const HERE: [i64; 2] = [45, -90];
/// How far from there it goes, m.
const WIDE: i64 = 9;

/// What an undo left: the thing, its fact, the fact's field, why, and who or what.
type Said<'a> = (Id, &'a str, Option<u64>, &'a str, Option<Id>);

fn said(got: &Got) -> BTreeSet<Said<'_>> {
    let all = got.left.iter();
    all.map(|(id, fact, field, why, by)| (*id, &**fact, *field, &**why, *by))
        .collect()
}

/// The test world on flat ground: tiles of 16 m, a sample each metre, 128 m to each side. Its Soul stands near the land
/// that is shaped.
fn yard(tag: &str) -> Yard {
    let (heights, classes) = ("A".repeat(1_540) + "AA==", "A".repeat(340) + "AA==");
    let tile = |(tx, tz): (i64, i64)| {
        format!(r#"{{"tx": {tx}, "tz": {tz}, "heights": "{heights}", "classes": "{classes}"}}"#)
    };
    let tiles = (-8..8).flat_map(|tz| (-8..8).map(move |tx| tile((tx, tz))));
    let tiles = tiles.collect::<Vec<_>>().join(", ");
    let ground = format!(r#"{{"tileM": 16, "tiles": [{tiles}]}}"#);
    let mut facts = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut facts else {
        panic!("facts")
    };
    top.retain(|(k, _)| k != "ground");
    top.push(("ground".into(), json::parse(&ground).unwrap()));
    Yard::on(tag, &facts.to_json(), (HERE[0] - WIDE - 3, HERE[1]))
}

impl Yard {
    /// The creator shapes the land, `h` mm high in the middle, as their client asks for it: the landform's place, the tiles,
    /// and each thing there lifted with its ground. The edit's number, and that place.
    fn shapes(&self, h: i64) -> (u64, Id) {
        self.shapes_at(HERE, WIDE, h)
    }

    /// The same round `at`, as far as `wide`, m.
    fn shapes_at(&self, at: [i64; 2], wide: i64, h: i64) -> (u64, Id) {
        let (copy, _) = served_copy(&self.w);
        let (ops, _) = slow_edit::land_ops(&copy, self.w.ground, at.into(), wide, h, None);
        let got = self.ask(&Asked::Batch(ops, None));
        assert_eq!(got.kind, 1, "{got:?}");
        (got.entries[0], got.names[&1])
    }

    fn tiles(&self) -> Value {
        let (copy, _) = served_copy(&self.w);
        let tree = copy.tree();
        let ground = tree.node(tree.handle(self.w.ground).unwrap()).unwrap();
        ground.fields()[&F_TILES].clone()
    }

    /// Its undo, in which nothing stays.
    fn undone(&self, asked: &Asked) {
        let got = self.ask(asked);
        assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    }
}

/// A pit, and a hut that the creator builds in it. The undo that names the pit leaves the ground as it is, for the hut
/// stands there, and the pit's own place with it: all of it stays, so it can be named again. The hut gone, the same undo
/// brings the old ground back to the bit.
#[test]
fn an_undo_by_name_raises_no_pit_through_the_hut_in_it() {
    let y = yard("undo-pit");
    let flat = y.tiles();
    let (pit, place) = y.shapes(-700);
    let dug = y.tiles();
    assert!(dug != flat);

    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let node = |id: &Id| im.tree.node(im.tree.handle(*id).unwrap()).unwrap();
    let building = im.nodes.values().map(node).find(|n| {
        let kind = &im.rules.kinds[n.kind().as_str()];
        kind.children.contains(import_eden::FLOOR)
            && n.fields().contains_key(&import_eden::F_SOLIDS)
    });
    let building = building.expect("a kind of building").kind().clone();
    let mut ops = k18d::room_batch(&y.w, &im, &building, HERE[0] - 8, HERE[1] - 4);
    let Op::Place { at, .. } = &mut ops[0] else {
        panic!("the building is placed first")
    };
    at.position.y = -700_000;
    let built = y.ask(&Asked::Batch(ops, None));
    assert_eq!(built.kind, 1, "{built:?}");
    let (hut, ground) = (built.names[&1], y.w.ground);

    let got = y.ask(&Asked::UndoOf(pit));
    println!("SHAPED pit under a hut: {got:?}");
    assert!(y.tiles() == dug, "the ground stays: {got:?}");
    let left = [
        (ground, "field", Some(F_TILES), "taken", Some(hut)),
        (place, "there", None, "with", Some(ground)),
    ];
    assert_eq!((got.kind, said(&got)), (1, left.into()));

    y.undone(&Asked::UndoOf(built.entries[0]));
    y.undone(&Asked::UndoOf(pit));
    assert!(y.tiles() == flat, "the old ground, to the bit");
    drop(y.served);
}

/// A hill, and what a Soul set down on it. The creator's next undo, that names no edit, leaves the hill as it is, with
/// what the edit had lifted; once the Soul has taken its thing away and nobody stands there, the hill goes, and what was
/// lifted stands on the old ground. While the Soul stands there it is refused, by the name an edit has for it.
#[test]
fn an_undo_takes_no_hill_from_under_what_a_soul_set_down_on_it() {
    let y = yard("undo-hill");
    let [x, z] = HERE.map(|v| v * 1000);
    let away = [x - (WIDE + 4) * 1000, z];
    let pitcher = y.place("eden:pitcher", [away[0], z - 700]);
    let lifted = y.place("eden:stool", [x + 3_000, z]);
    let flat = y.tiles();
    let (_, place) = y.shapes(600);
    let (hill, ground) = (y.tiles(), y.w.ground);
    let high = |id| where_is(&y.w, id).2.y;
    let up = high(lifted);
    assert!(hill != flat && up > 100_000, "lifted {up} µm");

    let mut soul = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    walks(&y, &mut soul, away);
    does(&mut soul, "eden:take", pitcher);
    walks(&y, &mut soul, [x, z]);
    let here = Value::Text(Name::new("place:here").unwrap());
    let got = soul.act("hands:set-down", pitcher, BTreeMap::from([(1, here)]));
    assert_eq!(got.kind, 1, "it is set down: {got:?}");
    assert!(high(pitcher) > 100_000, "on the hill");
    walks(&y, &mut soul, away);

    let got = y.ask(&Asked::Undo);
    println!("SHAPED hill under a Soul's thing: {got:?}");
    assert!(y.tiles() == hill, "the ground stays: {got:?}");
    assert_eq!(high(lifted), up, "and what was lifted with it");
    let left = [
        (ground, "field", Some(F_TILES), "taken", Some(pitcher)),
        (place, "there", None, "with", Some(ground)),
        (lifted, "place", None, "with", Some(ground)),
    ];
    assert_eq!((got.kind, said(&got)), (1, left.into()));

    walks(&y, &mut soul, [x, z]);
    does(&mut soul, "eden:take", pitcher);
    y.undone(&Asked::Redo);
    let got = y.ask(&Asked::Undo);
    println!("SHAPED hill under a Soul: {got:?}");
    let refused = (2, sim::edit::terrain::UNDER_SOUL);
    assert_eq!((got.kind, got.reason.as_str()), refused, "{got:?}");
    assert!(y.tiles() == hill, "she stands on");
    walks(&y, &mut soul, away);
    y.undone(&Asked::Undo);
    assert!(y.tiles() == flat, "the old ground, to the bit");
    assert_eq!(high(lifted), 0, "and it stands on it");
    drop(y.served);
}

/// Two hills on one tile, a thing lifted with the first. The undo that names the first leaves the ground, which is the
/// newer edit's by now, and so the thing where it stands, not in the hill. The newer hill gone, the same undo takes both back.
#[test]
fn an_undo_by_name_sinks_nothing_into_land_that_a_newer_edit_shaped() {
    let y = yard("undo-hills");
    let [x, z] = HERE.map(|v| v * 1000);
    let lifted = y.place("eden:stool", [x + 3_000, z]);
    let flat = y.tiles();
    let (first, place) = y.shapes(600);
    let high = || where_is(&y.w, lifted).2.y;
    let (up, ground) = (high(), y.w.ground);
    let (second, _) = y.shapes_at([HERE[0] + 13, HERE[1]], 5, 400);
    let both = y.tiles();
    assert_eq!(high(), up, "the second is not under it");

    let got = y.ask(&Asked::UndoOf(first));
    println!("SHAPED first of two hills: {got:?}");
    assert!(y.tiles() == both && high() == up, "all stands: {got:?}");
    let left = [
        (ground, "field", Some(F_TILES), "changed", None),
        (place, "there", None, "with", Some(ground)),
        (lifted, "place", None, "with", Some(ground)),
    ];
    assert_eq!((got.kind, said(&got)), (1, left.into()));

    y.undone(&Asked::UndoOf(second));
    y.undone(&Asked::UndoOf(first));
    assert!(y.tiles() == flat, "the old ground, to the bit");
    assert_eq!(high(), 0, "and it stands on it");
    drop(y.served);
}

/// Two stools, one moved off and one taken away; then a hill where they stood. The undos that name the older edits leave
/// both as they are, named with the ground: neither is in the hill. The hill gone, the same undos put them back.
#[test]
fn an_undo_by_name_puts_nothing_back_into_a_newer_hill() {
    let y = yard("undo-into-hill");
    let [x, z] = HERE.map(|v| v * 1000);
    let [moved, taken] = [3_000, -3_000].map(|dx| y.place("eden:stool", [x + dx, z]));
    let flat = y.tiles();
    let one = |op: Op| {
        let got = y.ask(&Asked::Batch(vec![op], None));
        assert_eq!(got.kind, 1, "{got:?}");
        got.entries[0]
    };
    let was = where_is(&y.w, moved).2;
    let away = v3(was.x, 0, was.z + (WIDE + 4) * 1_000_000);
    let at = Spot {
        slot: None,
        position: away,
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: y.w.ground,
            height: 0,
        },
    };
    let node = Ref::Node(moved);
    let moves = one(Op::Move { node, at });
    let node = Ref::Node(taken);
    let takes = one(Op::Remove { node });
    let (hill, _) = y.shapes(600);
    let high = y.tiles();
    assert!(high != flat);

    let ground = y.w.ground;
    for (edit, left, words) in [
        (
            moves,
            (moved, "place", None, "with", Some(ground)),
            "the ground there stays as it is by now",
        ),
        (
            takes,
            (taken, "there", None, "with", Some(ground)),
            "the ground there was shaped since",
        ),
    ] {
        let got = y.ask(&Asked::UndoOf(edit));
        println!("SHAPED back into a hill: {got:?}");
        assert_eq!((got.kind, said(&got)), (1, [left].into()));
        assert!(got.detail.contains(words), "{words}: {got:?}");
    }
    assert!(y.tiles() == high && where_is(&y.w, moved).2 == away);
    y.undone(&Asked::UndoOf(hill));
    assert!(y.tiles() == flat, "the old ground, to the bit");
    y.undone(&Asked::UndoOf(moves));
    y.undone(&Asked::UndoOf(takes));
    assert_eq!(where_is(&y.w, moved).2, was);
    assert_eq!(where_is(&y.w, taken).2.y, 0, "both stand on it");
    drop(y.served);
}

/// An edit of a landform that is there already: its land, and its place's outline. A newer hill on that land keeps the
/// land, and so the outline, which says what the land is, stays too; the hill gone, both go back.
#[test]
fn a_places_shape_stays_with_the_ground_it_was_changed_with() {
    let y = yard("undo-outline");
    let (_, place) = y.shapes(300);
    let outline = || {
        let (copy, _) = served_copy(&y.w);
        let tree = copy.tree();
        let n = tree.node(tree.handle(place).unwrap()).unwrap();
        n.fields()[&F_OUTLINE].clone()
    };
    let (first, narrow) = (y.tiles(), outline());
    let (copy, _) = served_copy(&y.w);
    let (ops, _) = slow_edit::land_ops(&copy, y.w.ground, HERE.into(), WIDE, 300, None);
    let mut ops: Vec<Op> = ops.into_iter().skip(1).collect();
    let Value::Array(mut wide) = narrow.clone() else {
        panic!("corners")
    };
    let Value::Array(corner) = &mut wide[0] else {
        panic!("a corner")
    };
    corner[0] = Value::Uint(((HERE[0] - WIDE - 2) * 1000) as u64);
    ops.push(Op::Set {
        node: Ref::Node(place),
        field: F_OUTLINE,
        to: Value::Array(wide.clone()),
    });
    let got = y.ask(&Asked::Batch(ops, None));
    assert_eq!(got.kind, 1, "{got:?}");
    let grown = got.entries[0];
    let (hill, _) = y.shapes_at([HERE[0] + 13, HERE[1]], 5, 400);

    let got = y.ask(&Asked::UndoOf(grown));
    println!("SHAPED a place's outline with its ground: {got:?}");
    let ground = y.w.ground;
    let left = [
        (ground, "field", Some(F_TILES), "changed", None),
        (place, "field", Some(F_OUTLINE), "with", Some(ground)),
    ];
    assert_eq!((got.kind, said(&got)), (1, left.into()));
    assert!(outline() == Value::Array(wide), "it says what is there");
    y.undone(&Asked::UndoOf(hill));
    y.undone(&Asked::UndoOf(grown));
    assert!(y.tiles() == first && outline() == narrow);
    drop(y.served);
}

/// A hill where a Soul stands (#11642): refused by the name that says so, with the Soul, and never as a thing that the edit
/// forgot to lift. Once the Soul is away the same edit is taken.
#[test]
fn i11642_a_hill_under_a_soul_is_refused_for_the_soul() {
    let y = yard("hill-under-soul");
    let [x, z] = HERE.map(|v| v * 1000);
    let mut soul = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    walks(&y, &mut soul, [x, z]);
    let flat = y.tiles();
    let hill = || {
        let (copy, _) = served_copy(&y.w);
        let (mut ops, _) = slow_edit::land_ops(&copy, y.w.ground, HERE.into(), WIDE, 600, None);
        // As a client asks for it: it moves no Soul.
        let body = body_of(&y.w, y.w.souls[0]);
        ops.retain(|op| !matches!(op, Op::Move { node, .. } if *node == Ref::Node(body)));
        Asked::Batch(ops, None)
    };
    let got = y.ask(&hill());
    println!("#11642: a hill under a Soul: {got:?}");
    let refused = (2, sim::edit::terrain::UNDER_SOUL);
    assert_eq!((got.kind, got.reason.as_str()), refused, "{got:?}");
    assert!(y.tiles() == flat, "nothing was done");
    walks(&y, &mut soul, [x - (WIDE + 4) * 1000, z]);
    let got = y.ask(&hill());
    assert_eq!(got.kind, 1, "she is away: {got:?}");
    drop(y.served);
}
