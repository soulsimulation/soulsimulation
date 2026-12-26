//! Served: an undo of land that an edit shaped asks what an edit of it is asked, of what stands there by now (#10541). It
//! raises no ground through a building in a pit and takes none from under a thing on a hill: that ground stays, named with
//! what stands there, and so does what the edit had lifted with it.
use super::undo_after::{Yard, does, walks};
use super::*;
use sim::ground::scene::F_TILES;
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
