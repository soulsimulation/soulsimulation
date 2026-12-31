use super::*;

/// A building of two floors 3 m apart; upstairs a stand with one slot 0.9 m up, and a part seated in it.
pub(super) const FACTS: &str = r#"{
      "format": "souls/import-eden/1",
      "kinds": [{"ref": "core-hall@1", "hash": "aa", "name": "core:hall", "form": "point"},
                {"ref": "core-stand@1", "hash": "ab", "name": "core:stand", "form": "point"},
                {"ref": "core-part@1", "hash": "ac", "name": "core:part", "form": "point"}],
      "things": [
        {"id": "e_hall", "def": "core-hall@1", "ref": "core-hall@1", "parent": null, "pose": [0, 0, 0, 0],
         "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-hall",
         "floors": [{"level": 0, "y": 0, "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]},
                    {"level": 1, "y": 3000, "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}],
         "rooms": [{"id": "low", "name": "Low", "floor": 0, "pose": [0, 0, 0, 0], "height": 2400,
                    "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]},
                   {"id": "high", "name": "High", "floor": 1, "pose": [0, 3000, 0, 0], "height": 2400,
                    "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}]},
        {"id": "e_stand", "def": "core-stand@1", "ref": "core-stand@1", "parent": "e_hall",
         "pose": [3000, 0, 3000, 0], "world": [3000, 3000, 3000, 0], "scale_ppm": 1000000,
         "slot": {"room": "high"}, "name": "stand", "slots": [{"n": 1, "at": [0, 900, 0], "yaw": 0}]},
        {"id": "e_part", "def": "core-part@1", "ref": "core-part@1", "parent": "e_stand",
         "pose": [0, 900, 0, 0], "world": [3000, 3900, 3000, 0], "scale_ppm": 1000000,
         "slot": {"n": 1}, "name": "part"}
      ],
      "doors": [],
      "places": [],
      "bake": {"things": 3},
      "byRef": {"core-hall@1": 1, "core-stand@1": 1, "core-part@1": 1}
    }"#;

/// #8766: a part seated on an upper floor is as high as it is over that floor (0.85 to 0.95 m), where a carried
/// load meets it, and is read from another height of its building with the floor's own boxes. Measured from the
/// building's origin, as it was (no level given), it stood 3.85 m up and no load upstairs met it.
#[test]
fn a_part_seated_upstairs_is_as_high_as_it_is_over_its_own_floor() {
    const UP: i64 = 3_000_000;
    let im = import_eden::load(FACTS).unwrap();
    let (tree, upper) = (&im.tree, im.nodes["e_hall/floor-1"]);
    let part = tree.node(tree.handle(im.nodes["e_part"]).unwrap()).unwrap();
    let kind = part.kind();
    let load = Load {
        half: Vec3::new(1_000_000, 50_000, 50_000),
        ..Load::board()
    };
    let loads = BTreeMap::from([(plain(kind.as_str()).to_owned(), load)]);
    let before = seated(tree, &loads, upper, None).unwrap();
    assert_eq!(before.fixed.heights, vec![[UP + 850_000, UP + 950_000]]);
    let (fixed, now) = fixed_seated(tree, &loads, upper).unwrap();
    assert_eq!(fixed.level(), Some(UP));
    assert_eq!(now.fixed.heights, vec![[850_000, 950_000]]);
    assert_eq!(now.parts[0].2, [UP + 850_000, UP + 950_000]);
    assert!(fixed.heights.contains(&[850_000, 950_000]));
    assert!(
        fixed
            .seen_from(0)
            .heights
            .contains(&[UP + 850_000, UP + 950_000])
    );
}

/// #9142: what goes into a build may not meet the build's own boxes, nor those of what stands in it, of whatever
/// kind: they stay in the way where nothing of it moves. What moves is not in its own way.
#[test]
fn i9142_a_build_is_in_the_way_of_what_goes_into_it() {
    let w = testworld::generate(1, 40).expect("a world");
    let im = import_eden::load(&w.text).expect("the world loads");
    let (tree, ground) = (&im.tree, im.nodes["ground"]);
    let all = Fixed::of(tree, ground).unwrap();
    let own = |id: Id| {
        let others = all.without(tree, ground, id).unwrap();
        all.quads.len() - others.quads.len()
    };
    let kids = tree.children(tree.handle(ground).unwrap()).unwrap().iter();
    let things = kids.map(|h| tree.node(*h).unwrap().id());
    let things: Vec<Id> = things.filter(|id| own(*id) > 0).take(2).collect();
    let [bay, other] = things[..] else {
        panic!("two things with boxes of their own: {things:?}");
    };
    let met = |but: Id| {
        let fixed = bay_fixed(tree, &BTreeMap::new(), ground, bay, but, 0).unwrap();
        fixed.quads.len()
    };
    assert_eq!(met(bay), all.quads.len(), "nothing of it moves");
    assert_eq!(met(other), all.quads.len() - own(other), "one that moves");
}

/// #8550: a part joined to its holder is met by a carrier's body whatever box it records: its kind's bounds, those
/// its kind had before it changed size, a creator's own, or none. It is met where its own box is. One that records
/// an empty list has no box, and of one of several boxes a tall one is left to the walkers' ground.
#[test]
fn a_seated_part_whose_recorded_box_is_not_its_kinds_is_still_met_by_a_carriers_body() {
    let met = |solids: Option<&str>| {
        let with = solids.map(|s| format!(r#""solids": {s}, "name": "part""#));
        let facts = FACTS.replace(
            r#""name": "part""#,
            &with.unwrap_or(r#""name": "part""#.into()),
        );
        let im = import_eden::load(&facts).unwrap();
        let (tree, upper) = (&im.tree, im.nodes["e_hall/floor-1"]);
        let part = im.nodes["e_part"];
        // Its holder is the topmost thing on the floor that holds it: the stand's room.
        let up = |n: Id| {
            tree.node(tree.handle(n).unwrap())
                .unwrap()
                .parent()
                .unwrap()
        };
        let room = up(im.nodes["e_stand"]);
        assert_eq!(up(room), upper);
        let node = tree.node(tree.handle(part).unwrap()).unwrap();
        let kind = node.kind();
        let load = Load {
            half: Vec3::new(1_000_000, 50_000, 50_000),
            ..Load::board()
        };
        let loads = BTreeMap::from([(plain(kind.as_str()).to_owned(), load)]);
        let s = fixed_seated(tree, &loads, upper).unwrap().1;
        // A body of radius 0.25 m walks at the part's middle, and at a point 0.8 m along it, from a metre south.
        [3_000_000, 3_800_000].map(|x| {
            let got = s.met([x, 2_000_000], [x, 2_800_000], 250_000);
            assert!(got.is_none_or(|g| g == (part, room)), "{got:?}");
            got.is_some()
        })
    };
    assert_eq!(
        met(None),
        [true, true],
        "no box recorded: its kind's bounds"
    );
    assert_eq!(
        met(Some("[[0, 0, 1000, 50, 0, 0, 100]]")),
        [true, true],
        "its kind's"
    );
    assert_eq!(
        met(Some("[[0, 0, 961, 50, 0, 0, 100]]")),
        [true, true],
        "its kind's before"
    );
    assert_eq!(
        met(Some("[[0, 0, 300, 50, 0, 0, 100]]")),
        [true, false],
        "a creator's own"
    );
    assert_eq!(met(Some("[]")), [false, false], "none");
    let two = "[[0, 0, 300, 50, 0, 0, 100], [800, 0, 50, 50, 0, 0, 900]]";
    assert_eq!(met(Some(two)), [true, false], "a low box and a tall one");
}
