//! #11587: what stands on a floor of its building goes through no wall of it, and what belongs in a wall stays there. In
//! the test world's building (`crates/testworld`: walls 200 mm thick, storeys 3 m high), whose east room on the ground
//! floor is 4.8 m by 11.8 m with its origin in the middle: the outer wall's inner face is 2.4 m from it.

use super::*;
use crate::edit::safety::overlaps_of_edit;

/// A sofa's boxes as the library's has them (`core-sofa`): its back, 425 mm over its foot, and an arm.
const SOFA: [&[i64]; 2] = [
    &[0, -330, 915, 85, 0, 425, 895],
    &[-620, -180, 180, 60, 0, 530, 830],
];
/// Half its length, mm.
const HALF: i64 = 915;
/// How far the outer wall's inner face is from the middle of the east room, mm.
const FACE: i64 = 2_400;

pub(super) struct House {
    pub(super) copy: Replica,
    pub(super) ground: Id,
    pub(super) kind: Name,
    nodes: BTreeMap<String, Id>,
}

pub(super) fn house() -> House {
    let im = import_eden::load(&testworld::generate(1, 0).unwrap().text).unwrap();
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    House {
        ground: im.nodes["ground"],
        kind: Name::new(&im.kinds["testworld-box@1"]).unwrap(),
        copy: Replica::restored(header, im.tree, next),
        nodes: im.nodes.into_iter().collect(),
    }
}

impl House {
    pub(super) fn id(&self, name: &str) -> Id {
        self.nodes[name]
    }

    /// A thing of `solids` in `parent`, as op `n` places it.
    pub(super) fn thing(&self, n: u64, parent: &str, at: [i64; 3], solids: &[&[i64]]) -> Op {
        let parent = Ref::Node(self.id(parent));
        place(n, &self.kind, parent, None, at, fields(solids, &[]))
    }

    fn edit(&mut self, ops: Vec<Op>) -> Result<BTreeMap<u64, Id>, Refused> {
        planned(&mut self.copy, self.ground, ops)
    }

    /// The first pair the edit of `ops` would be refused for.
    fn finds(&self, ops: Vec<Op>) -> Option<Overlap> {
        let p = plan(checked(ops), &self.copy, Some(self.ground)).expect("a plan");
        p.overlaps.into_iter().next()
    }

    /// Refused, naming the building's wall, with a spot in `parent` that is free: where that is, mm.
    fn told(&mut self, thing: impl Fn([i64; 3]) -> Op, at: [i64; 3], parent: &str) -> [i64; 3] {
        let building = show(self.id("building"));
        let found = self.finds(vec![thing(at)]).expect("through the wall");
        assert!(found.inside, "a wall of its own building: {found:?}");
        let free = found.free.expect("a free spot");
        assert_eq!(free.parent, Some(self.id(parent)), "in the same place");
        let r = self.edit(vec![thing(at)]).expect_err("refused");
        assert_eq!((r.name, r.op), (OVERLAPS, Some(0)));
        let words = format!(
            "the edit's place 1 would stand through a wall of {building}, which it is in, at "
        );
        assert!(r.detail.starts_with(&words), "{}", r.detail);
        let opening = "; if it belongs in the wall, cut its opening in the same edit";
        assert!(r.detail.ends_with(opening), "{}", r.detail);
        assert!(r.detail.contains("; free spot: ("), "{}", r.detail);
        assert!(
            r.detail.len() <= replica::intents::DETAIL_MOST,
            "{}",
            r.detail
        );
        let spot = free.at.map(|v| v / 1000);
        self.edit(vec![thing(spot)])
            .unwrap_or_else(|r| panic!("the spot it names is free: {}", r.detail));
        spot
    }

    fn placed(&mut self, what: &str, ops: Vec<Op>) -> BTreeMap<u64, Id> {
        self.edit(ops)
            .unwrap_or_else(|r| panic!("{what}: {}: {}", r.name, r.detail))
    }

    /// The building's boxes with the outer wall of the east room open 1 m about `z` (mm) on the ground floor.
    fn opened(&self, z: i64) -> Op {
        let building = self.id("building");
        let tree = self.copy.tree();
        let n = tree.node(tree.handle(building).unwrap()).unwrap();
        let Some(Value::Array(rows)) = n.fields().get(&F_SOLIDS) else {
            panic!("the building's boxes")
        };
        let int = |v: &Value| match v {
            Value::Uint(n) => *n as i64,
            Value::Nint(n) => -(*n as i64) - 1,
            _ => panic!("a whole number"),
        };
        let mut out = Vec::new();
        for r in rows {
            let Value::Array(r) = r else { panic!("a row") };
            let at: Vec<i64> = r.iter().map(int).collect();
            let (from, to) = (at[1] - at[3], at[1] + at[3]);
            if at[0] != 8_000 || at[5] != 0 || z < from || z > to {
                out.push(at);
                continue;
            }
            for (a, b) in [(from, z - 500), (z + 500, to)] {
                let mut part = at.clone();
                (part[1], part[3]) = ((a + b) / 2, (b - a) / 2);
                out.push(part);
            }
        }
        assert_eq!(out.len(), rows.len() + 1, "one wall in two");
        let out: Vec<&[i64]> = out.iter().map(|r| &r[..]).collect();
        Op::Set {
            node: Ref::Node(building),
            field: F_SOLIDS,
            to: super::rows(&out),
        }
    }
}

/// A sofa half in the outer wall is told of, with a spot on its own side of it; so on the upper storey, by the wall
/// there.
#[test]
fn i11587_a_sofa_half_in_the_wall_of_its_room_is_told_a_spot_inside() {
    for (room, z) in [("building/r0d", 2_500), ("building/r1d", 1_000)] {
        let mut h = house();
        let (kind, node) = (h.kind.clone(), Ref::Node(h.id(room)));
        let sofa = move |at| place(1, &kind, node, None, at, fields(&SOFA, &[]));
        // The east room above is wider: its middle is 3.15 m from the wall.
        let face = if room.ends_with("r0d") { FACE } else { 3_150 };
        let [x, y, to] = h.told(sofa, [face - 400, 0, z], room);
        assert!(x + HALF <= face + 10, "{room}: clear of the wall: {x}");
        assert!(y == 0 && (to - z).abs() <= 1_000, "{room}: {y}, {to}");
    }
}

/// With the floor or the building itself for its parent there is no room's outline to go by: the spot is on the floor it
/// is on, also where most of the sofa is outside.
#[test]
fn i11587_the_spot_is_in_the_house_whatever_holds_the_sofa() {
    for parent in ["building/floor-0", "building"] {
        for x in [7_600, 8_300] {
            let mut h = house();
            let (kind, node) = (h.kind.clone(), Ref::Node(h.id(parent)));
            let sofa = move |at| place(1, &kind, node, None, at, fields(&SOFA, &[]));
            let [x, ..] = h.told(sofa, [x, 0, 2_500], parent);
            assert!(x + HALF <= 7_910, "{parent}: inside: {x}");
        }
    }
}

/// A sofa through an inner wall stays on the side its middle is on, also where a spot on the other side is nearer.
#[test]
fn i11587_a_sofa_through_an_inner_wall_stays_on_its_side() {
    let floor = "building/floor-0";
    // The last has something beside it: over the wall it is 1.75 m to a free spot, on its own side 2 m.
    for (x, z, side, crowded) in [
        (3_500, 1_500, 1, false),
        (2_500, 1_500, -1, false),
        (3_500, 5_500, 1, true),
    ] {
        let mut h = house();
        if crowded {
            let beside = [0, 0, 1_700, 1_175, 0, 0, 1_000];
            let beside = h.thing(9, floor, [6_150, 0, 4_675], &[&beside]);
            h.placed("beside it", vec![beside]);
        }
        let (kind, node) = (h.kind.clone(), Ref::Node(h.id(floor)));
        let sofa = move |at| place(1, &kind, node, None, at, fields(&SOFA, &[]));
        let [to, ..] = h.told(sofa, [x, 0, z], floor);
        // It may stand in the doorway there, the most of it on its side.
        let least = if crowded { 0 } else { HALF + 90 };
        assert!((to - 3_000) * side >= least, "from {x}, {z}: to {to}");
    }
}

/// The top of a table counts: its legs stand on either side of the wall and go through nothing.
#[test]
fn i11587_a_table_with_the_wall_between_its_legs_is_told() {
    let h = house();
    let leg = |x: i64, z: i64| [x, z, 30, 30, 0, 0, 750];
    let legs = [(-600, -400), (600, -400), (-600, 400), (600, 400)].map(|(x, z)| leg(x, z));
    let legs: Vec<&[i64]> = legs.iter().map(|l| &l[..]).collect();
    let at = |x| h.thing(1, "building/floor-0", [x, 0, 1_500], &legs);
    let found = h.finds(vec![at(3_000)]).expect("through the wall");
    assert!(found.inside && found.other == h.id("building"), "{found:?}");
    assert_eq!(h.finds(vec![at(4_000)]), None, "beside it");
}

/// What belongs in a wall, or is no solid there, is placed as before: a lamp on it, a shelf let into it, a rug under it, a
/// thing in a slot, and a post that reaches into the wall of the storey above.
#[test]
fn i11587_what_belongs_in_a_wall_stays_right() {
    let mut h = house();
    let room = "building/r0d";
    let ops = vec![
        h.thing(1, room, [FACE, 1_500, 2_000], &[&[0, 0, 80, 80, 0, 0, 300]]),
        h.thing(
            2,
            room,
            [FACE, 900, 3_000],
            &[&[0, 0, 150, 400, 0, 0, 1_200]],
        ),
        h.thing(3, room, [FACE, 0, 4_000], &[&[0, 0, 600, 400, 0, 0, 20]]),
        // Its origin stands 0.55 m off the middle, where the wall of the corridor above runs.
        h.thing(4, room, [-500, 0, 550], &[&[0, 0, 60, 60, 0, 0, 3_200]]),
    ];
    h.placed("in the wall, under it and up into the next storey", ops);
    // A stand on the floor beside the wall with a slot, and in that a box that reaches into the wall.
    let stand = fields(&[&[0, 0, 200, 200, 0, 0, 100]], &[&[1, 0, 0, 0]]);
    let (kind, in_room) = (h.kind.clone(), Ref::Node(h.id(room)));
    let wide = fields(&[&[0, 0, 700, 100, 0, 200, 500]], &[]);
    let ops = vec![
        place(1, &kind, in_room, None, [FACE - 300, 0, -3_000], stand),
        place(2, &kind, Ref::New(1), Some(1), [0, 0, 0], wide),
    ];
    h.placed("in a slot", ops);
}

/// The walls judged are those that stood there before the edit: what is put into an opening cut in the same edit is
/// placed, and what goes into another wall meanwhile is told.
#[test]
fn i11587_an_opening_cut_in_the_same_edit_lets_its_door_in_and_nothing_else() {
    let mut h = house();
    let frame: [&[i64]; 1] = [&[0, 0, 120, 495, 0, 0, 2_100]];
    let door = |h: &House, z| h.thing(1, "building/r0d", [FACE + 100, 0, z], &frame);
    let uncut = h.finds(vec![door(&h, 3_000)]).expect("no opening for it");
    assert!(uncut.inside, "{uncut:?}");
    let other = h.finds(vec![door(&h, -3_000), h.opened(3_000)]);
    assert!(other.is_some_and(|o| o.inside), "through another wall");
    let ops = vec![door(&h, 3_000), h.opened(3_000)];
    h.placed("a door in its opening", ops);
}

/// A door that misses its opening is told as anything is, but the spot in front of the wall is no fact for it: nobody means
/// it to stand there. A window is taken there, as one that opens nothing (#11801).
#[test]
fn i11587_a_door_beside_its_opening_is_given_no_spot_as_a_fact() {
    let mut h = house();
    let tree = h.copy.tree().frozen();
    let (mut header, version) = (h.copy.header().clone(), h.copy.version());
    let window = |k: &&Name| plain(k.as_str()) == crate::ground::scene::WINDOW;
    let window = header.kinds.iter().find(window).cloned().unwrap();
    let hash = h.kind.as_str().split_once('@').unwrap().1;
    let door = Name::new(&format!("eden:door@{hash}")).unwrap();
    header.kinds.push(door.clone());
    h.copy = Replica::restored(header, tree, version);
    let frame = fields(&[&[0, 0, 120, 495, 0, 0, 2_100]], &[]);
    let room = Ref::Node(h.id("building/r0d"));
    let at = [FACE + 100, 0, 3_000];
    let of = |kind: &Name| vec![place(1, kind, room, None, at, frame.clone())];
    h.placed("a window at a shut wall", of(&window));
    for (kind, a_fact) in [(&h.kind, true), (&door, false)] {
        let ops = of(kind);
        let p = plan(checked(ops), &h.copy, Some(h.ground)).expect("a plan");
        let words = p.overlaps[0].text();
        assert!(words.contains("; free spot: ("), "{kind:?}: {words}");
        let fact = p.instead(&crate::structure::Structure::default());
        assert_eq!(fact.is_some(), a_fact, "{kind:?}: {fact:?}");
    }
}

/// A building moved in the edit brings its walls along: what is set into it in the same edit is not judged against them.
#[test]
fn i11587_a_building_moved_in_the_edit_brings_its_own_walls() {
    let mut h = house();
    let sofa = h.thing(1, "building/r0d", [FACE - 400, 0, 2_500], &SOFA);
    let building = h.id("building");
    let tree = h.copy.tree();
    let at = tree
        .node(tree.handle(building).unwrap())
        .unwrap()
        .place()
        .unwrap();
    let away = Op::Move {
        node: Ref::Node(building),
        at: Spot {
            slot: None,
            position: Vec3::new(at.position.x - 3 * M, at.position.y, at.position.z),
            orientation: at.orientation,
            support: at.support,
        },
    };
    h.placed("with its building", vec![away, sofa]);
}

/// Things that stand through a wall from before (an imported world's): the sofa may be moved, a set-down is judged as
/// before, and an undo knows how the sofa stood, and nothing of a lamp that is on the wall.
#[test]
fn i11587_what_stood_through_a_wall_before_is_nobodys_fault() {
    let mut h = house();
    let (room, building) = (h.id("building/r0d"), h.id("building"));
    let made = |n| Id::new(Scope([0xc9; 16]), n).unwrap();
    let (sofa, light) = (made(1), made(2));
    let pose = |at: [i64; 3]| Pose {
        frame: Frame {
            node: room,
            slot: None,
        },
        position: Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000),
        orientation: Quat::IDENTITY,
        support: Support::None,
    };
    let create = |node, at, solids: &[&[i64]]| Change::Create {
        node,
        kind: h.kind.clone(),
        pose: pose(at),
        audience: Audience::Everyone,
        fields: fields(solids, &[]),
    };
    let on_the_wall: [&[i64]; 1] = [&[0, 0, 80, 80, 0, 0, 300]];
    let both = vec![
        create(sofa, [FACE - 400, 0, 2_500], &SOFA),
        create(light, [FACE, 1_500, 0], &on_the_wall),
    ];
    let part = part_of(&h.copy, h.ground, both);
    type Judge = fn(&Tree, &Header, Id, &Part) -> Result<Vec<Overlap>, String>;
    let judged = |f: Judge| {
        let found = f(h.copy.tree(), h.copy.header(), h.ground, &part);
        found.unwrap().iter().map(|o| o.thing).collect::<Vec<_>>()
    };
    assert_eq!(judged(overlaps_of_edit), [sofa], "in an edit");
    assert_eq!(judged(overlaps), [], "set down");
    assert_eq!(judged(overlaps_only), [sofa], "by an undo");
    h.copy.apply(&part).expect("as it was imported");
    for id in [sofa, light] {
        let away = part_of(&h.copy, h.ground, vec![Change::Remove { node: id }]);
        let stood = stood(h.copy.tree(), h.ground, &away);
        let again = stood.again(h.copy.tree(), id, building);
        assert_eq!(again, id == sofa, "{}", show(id));
    }
    let along = moved(sofa, [FACE - 300, 0, 2_600]);
    h.placed("moved along the wall", vec![along]);
}
