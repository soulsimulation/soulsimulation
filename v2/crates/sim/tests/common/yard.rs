//! Hand-made things on open ground, for the tests of the whole-body room check (#9126, #8498): lofts, houses and roofs
//! with flights between them, posts beside a flight, read as one map or as a running town a god edits.

use super::{dist, id};
use import_eden::{F_SOLIDS, Import};
use replica::effects::{
    Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Part, Rest, TransferRec,
};
use replica::encode::{Value, encode};
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::tree::Tree;
use replica::world_model::Audience;
use sim::ground::OpenGround;
use sim::ground::scene::Scene;
use sim::links::{Building, Doors, Kind, Link};
use sim::routes::{ALL, Map};
use sim::walk::town::{Fresh, Rebuilt, Town};
use sim::walk::water::WALKER;
use std::collections::BTreeMap;

/// A flight of a [`Thing`]: its name here, its kind, the levels it joins, its path and width, and its two heights, mm.
#[derive(Clone)]
pub struct Way {
    pub name: &'static str,
    pub kind: &'static str,
    pub levels: [i64; 2],
    pub path: Vec<[i64; 2]>,
    pub width: i64,
    pub y: [i64; 2],
}

pub fn stairs(name: &'static str, levels: [i64; 2], path: [[i64; 2]; 2], y: [i64; 2]) -> Way {
    Way {
        name,
        kind: "stairs",
        levels,
        path: path.to_vec(),
        width: 1100,
        y,
    }
}

/// A thing on the yard: where it stands (x, z), its floors (level, height, x and z spans), its ways, its solids
/// (`[x, z, half x, half z, yaw, y0, y1]`) and the points of its slots, from slot 1, mm.
#[derive(Clone, Default)]
pub struct Thing {
    pub name: &'static str,
    pub at: [i64; 2],
    pub floors: Vec<(i64, i64, [i64; 2], [i64; 2])>,
    pub ways: Vec<Way>,
    pub solids: Vec<&'static str>,
    pub slots: Vec<[i64; 3]>,
}

/// `things`, in this order, on 80 m of flat open ground.
pub fn yard(things: &[Thing]) -> Import {
    let square = "[[-40000, -40000], [40000, -40000], [40000, 40000], [-40000, 40000]]";
    let hash = "ab".repeat(32);
    let mut rows = vec![format!(
        r#"{{"id": "yard", "def": "yard@1", "ref": "yard@1", "parent": null, "pose": [0, 0, 0, 0],
            "scale_ppm": 1000000, "name": "yard", "shape": {{"area": {square}}}}}"#
    )];
    for t in things {
        let floors: Vec<String> = (t.floors.iter())
            .map(|(l, y, [x0, x1], [z0, z1])| {
                format!(
                    r#"{{"level": {l}, "y": {y}, "polygon": [[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]}}"#
                )
            })
            .collect();
        let ways: Vec<String> = (t.ways.iter())
            .map(|w| {
                format!(
                    r#"{{"id": "{}", "kind": "{}", "from": {}, "to": {}, "path": {:?}, "width": {}, "y0": {}, "y1": {}}}"#,
                    w.name, w.kind, w.levels[0], w.levels[1], w.path, w.width, w.y[0], w.y[1]
                )
            })
            .collect();
        let slot = |(k, at): (usize, &[i64; 3])| {
            let n = k + 1;
            format!(r#"{{"n": {n}, "at": {at:?}, "yaw": 0, "capacity": 1}}"#)
        };
        let slots: Vec<String> = t.slots.iter().enumerate().map(slot).collect();
        let slots = match slots.is_empty() {
            true => String::new(),
            false => format!(r#", "slots": [{}]"#, slots.join(", ")),
        };
        rows.push(format!(
            r#"{{"id": "{n}", "def": "house@1", "ref": "house@1", "parent": null, "pose": [{}, 0, {}, 0],
                "scale_ppm": 1000000, "name": "{n}", "floors": [{}], "stairs": [{}], "solids": [{}]{slots}}}"#,
            t.at[0],
            t.at[1],
            floors.join(", "),
            ways.join(", "),
            t.solids.join(", "),
            n = t.name,
        ));
    }
    let text = format!(
        r#"{{"format": "souls/import-eden/1", "world": "last-way",
            "kinds": [{{"ref": "yard@1", "hash": "{hash}", "name": "test:yard", "form": "area"}},
                      {{"ref": "house@1", "hash": "{hash}", "name": "test:house", "form": "point"}}],
            "things": [{}], "doors": [],
            "places": [{{"id": "yard.area", "of": "area", "kind": "square", "name": "the yard", "polygon": {square}}}],
            "bake": {{}}, "byRef": {{}}}}"#,
        rows.join(", ")
    );
    import_eden::load(&text).expect("the yard loads")
}

/// A world's route map and buildings for a body of `size`, read with the room check (`room`) or by the crossings' ends,
/// the flights that land on a neighbour's floor joined to it.
pub fn read(im: &Import, size: Size, room: bool) -> (Map, Vec<Building>) {
    read_in(&im.tree, im.nodes["ground"], size, room)
}

/// [`read`], of a tree as it stands.
pub fn read_in(tree: &Tree, ground: Id, size: Size, room: bool) -> (Map, Vec<Building>) {
    let scene = Scene::of(tree, ground).expect("the open ground");
    let tops = (scene.terrain.as_ref())
        .map(|t| t.with_tops(&[&scene.covers[..], &scene.tops[..]].concat()));
    let mut open = OpenGround::prepare(&scene, size.radius_mm()).expect("prepared");
    if let Some(t) = scene.terrain {
        open = open.on(t);
    }
    let cuts = open.cut_all(4);
    let (map, mut bs, joins) = Map::build_cut(
        tree,
        ground,
        size,
        &|_| 0,
        &open,
        tops.as_ref(),
        &cuts,
        4,
        room,
    )
    .expect("the map");
    for (i, l) in joins {
        bs[i].join(l);
    }
    (map, bs)
}

/// How a crossing is read: `open`, `kept`, or why it is refused.
pub fn told(l: &Link) -> &'static str {
    match (l.blocked, l.kept) {
        (Some(why), None) => why,
        (None, None) => "open",
        (None, Some(_)) => "kept",
        (Some(_), Some(_)) => panic!("refused and kept: {l:?}"),
    }
}

/// The link that way `w` of the building `b` is, offered.
fn flight<'a>(b: &'a Building, w: &Way) -> &'a Link {
    // By its foot, which the line starts at or was carried out from along the flight.
    let foot = Vec3::new(w.path[0][0] * 1000, w.y[0] * 1000, w.path[0][1] * 1000);
    let far = |l: &&Link| l.line.first().map_or(i64::MAX, |p| dist(*p, foot));
    let walked = (b.links.iter())
        .filter(|l| matches!(l.kind, Kind::Stairs | Kind::Ladder) && l.blocked.is_none());
    let l = walked.min_by_key(far).expect("offered by its ends");
    assert!(far(&l) < 1_200_000, "{}: {:?}", w.name, l.line);
    l
}

/// Each way of `things` by name as a body of `size` reads it with room, every one of them offered by its ends. Holds
/// that nothing is cut off: the map's parts are the same, piece for piece, in both readings.
pub fn ways(things: &[Thing], size: Size) -> BTreeMap<&'static str, &'static str> {
    let im = yard(things);
    let (ends, by_ends) = read(&im, size, false);
    let (room, with_room) = read(&im, size, true);
    for has in [ALL, WALKER] {
        assert_eq!(ends.parts(has), room.parts(has), "nothing is cut off");
    }
    let mut out = BTreeMap::new();
    for t in things.iter().filter(|t| !t.ways.is_empty()) {
        let thing = im.nodes[t.name];
        let of = |bs: &[Building]| -> Building {
            bs.iter().find(|b| b.thing == thing).expect("read").clone()
        };
        let (a, b) = (of(&by_ends), of(&with_room));
        for w in &t.ways {
            let l = flight(&a, w);
            let now = b.link(l.id).expect("the same crossings");
            match told(now) {
                "link-no-room" => assert!(now.line.is_empty(), "nothing walks a refused way"),
                _ => assert_eq!(
                    (&now.line, now.ends),
                    (&l.line, l.ends),
                    "on its whole line"
                ),
            }
            assert!(out.insert(w.name, told(now)).is_none(), "one way a name");
        }
    }
    out
}

/// A loft 3 m up and 4 m long, with a flight up from the ground on its left, `a`.
pub fn loft() -> Thing {
    Thing {
        name: "loft",
        floors: vec![(1, 3000, [0, 4000], [-1500, 1500])],
        ways: vec![stairs("a", [0, 1], [[-4000, 0], [0, 0]], [0, 3000])],
        ..Thing::default()
    }
}

/// A flight up the loft's right side, `b`.
pub fn right() -> Way {
    stairs("b", [0, 1], [[8000, 0], [4000, 0]], [0, 3000])
}

/// A post beside `a`'s middle, its near face 278 mm from the line: 2 mm inside a standard body's 280.
pub const POST_A: &str = "[-2000, 328, 50, 50, 0, 0, 3500]";
/// The same beside `b`'s.
pub const POST_B: &str = "[6000, 328, 50, 50, 0, 0, 3500]";

/// A house whose flight `up` leads from its floor, 3 m up, to no floor of its own: it lands on the roof of the one
/// beside it, 6 m up. A post stands beside the house's own flight from the ground and one beside `up`.
pub fn house_and_roof() -> [Thing; 2] {
    let mut house = Thing {
        name: "house",
        ..loft()
    };
    let up = stairs("up", [1, 2], [[1000, 0], [4000, 0]], [3000, 6000]);
    house.ways.push(up);
    house.solids = vec![POST_A, POST_UP];
    let roof = Thing {
        name: "roof",
        at: [4000, 0],
        floors: vec![(1, 6000, [0, 4000], [-1500, 1500])],
        ..Thing::default()
    };
    [house, roof]
}

/// A post beside the middle of [`house_and_roof`]'s `up`.
pub const POST_UP: &str = "[2500, 328, 50, 50, 0, 3000, 6500]";

/// `bodies`' effects, each on its node, as one part a god commits.
pub fn part_of(t: &Town, bodies: Vec<(Id, EffectBody)>) -> Part {
    let effect = |(k, (node, body)): (usize, (Id, EffectBody))| Effect {
        envelope: Envelope {
            sequence: t.doors.next + k as u64,
            at: 0,
            cause: Cause::Intent(id(9_000)),
            actor: Actor::Creator(id(9_001)),
            audience: Audience::Everyone,
            node,
        },
        body,
        events: None,
        rest: Rest::new(),
    };
    let effects = bodies.into_iter().enumerate().map(effect);
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(t.doors.header.hash().to_bytes())),
        (2, Value::Array(effects.map(|e| e.to_value()).collect())),
    ])))
    .unwrap();
    Part::read(&bytes).unwrap()
}

/// One change to `node`.
pub fn change(node: Id, change: Change) -> (Id, EffectBody) {
    let rec = ChangeRec {
        change,
        rest: Rest::new(),
    };
    (node, EffectBody::Changes(vec![rec]))
}

/// Boxes as a node holds them, each `[x, z, half x, half z, yaw, y0, y1]`, none negative.
fn boxes(rows: &[[u64; 7]]) -> Value {
    let row = |r: &[u64; 7]| {
        let own = r.iter().chain(&[5, 0]);
        Value::Array(own.map(|&v| Value::Uint(v)).collect())
    };
    Value::Array(rows.iter().map(row).collect())
}

/// A god's edit as it commits: `node`'s solids set to `rows` ([`boxes`]).
pub fn set_solids(t: &Town, node: Id, rows: &[[u64; 7]]) -> Part {
    let set = Change::Set {
        node,
        field: F_SOLIDS,
        to: boxes(rows),
        by: None,
    };
    part_of(t, vec![change(node, set)])
}

/// Where a thing stands: on the surface `on`, at `at` mm in its frame.
pub fn standing(on: Id, at: [i64; 3]) -> Pose {
    let position = Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000);
    Pose {
        frame: Frame {
            node: on,
            slot: None,
        },
        position,
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: on,
            height: 0,
        },
    }
}

/// In slot `slot` of `on`: at its point, or carried where `on` gives it none.
pub fn seated(on: Id, slot: u64) -> Pose {
    Pose {
        frame: Frame {
            node: on,
            slot: Some(slot),
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    }
}

/// `node` moved to `pose`, within its frame or onto another thing.
pub fn moved(t: &Town, node: Id, pose: Pose) -> Part {
    moved_all(t, &[(node, pose)])
}

/// Each of `to` moved in one commit, in this order.
pub fn moved_all(t: &Town, to: &[(Id, Pose)]) -> Part {
    let h = &t.doors.header;
    let one = |(k, &(node, pose)): (usize, &(Id, Pose))| {
        let transfer = id(20_000 + t.doors.next + k as u64);
        let leave = TransferRec::Leave {
            transfer,
            node,
            lineage: h.lineage,
            zone: h.zone,
            pose,
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        };
        [
            (node, EffectBody::Transfer(leave)),
            (pose.frame.node, EffectBody::Transfer(arrive)),
        ]
    };
    part_of(t, to.iter().enumerate().flat_map(one).collect())
}

/// `node` gone, and in its place in the same commit, if any, a new thing of its kind: its id, where it stands and its
/// boxes ([`boxes`]).
pub fn replaced(t: &Town, node: Id, by: Option<(Id, Pose, &[[u64; 7]])>) -> Part {
    let mut bodies = vec![change(node, Change::Remove { node })];
    bodies.extend(by.map(|(new, pose, rows)| {
        let of = t.tree.handle(node).and_then(|h| t.tree.node(h)).unwrap();
        let made = Change::Create {
            node: new,
            kind: of.kind().clone(),
            pose,
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_SOLIDS, boxes(rows))]),
        };
        // Written by what it stands on.
        (pose.frame.node, change(new, made).1)
    }));
    part_of(t, bodies)
}

/// The town started anew from the tree of `t`, as a restart starts it, read with room.
pub fn anew(t: &Town) -> Town {
    let d = &t.doors;
    let doors = Doors::new(d.header.clone(), d.rules.clone(), d.next);
    Town::new_reading(t.tree.frozen(), t.ground, doors, true).expect("anew")
}

/// The ground of `t` as `part` will leave it.
pub fn rebuilt(t: &Town, part: &Part) -> Rebuilt {
    let (base, header) = (t.tree.frozen(), t.doors.header.clone());
    let (versions, basis, ground) = (t.versions.clone(), t.basis(), t.ground);
    Town::rebuild(base, &header, ground, &versions, &basis, part).expect("the rebuild")
}

/// Commits `part` as an edit of a running world does: rebuilt off the clock, then installed. How many things were read
/// again for it, none when the whole ground was built.
pub fn edit(t: &mut Town, part: &Part) -> Option<usize> {
    let rebuilt = rebuilt(t, part);
    let read = match &rebuilt.fresh {
        Fresh::Whole(_) => None,
        Fresh::Squares(_, _, bs, _) | Fresh::Buildings(bs) => Some(bs.len()),
    };
    t.install(rebuilt, part)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    read
}

/// Every crossing of a town as it stands: whose, how it is read, its ends and its line.
pub fn crossings(t: &Town) -> BTreeMap<(Id, Id), String> {
    let of = |b: &Building| {
        let told = |l: &Link| format!("{} {:?} {:?} {:?}", told(l), l.kept, l.ends, l.line);
        let each = b.links.iter().map(|l| ((b.thing, l.id), told(l)));
        each.collect::<Vec<_>>()
    };
    t.buildings.iter().flat_map(of).collect()
}

/// A running town of `things`, read with room, and which link each of its ways is: every one is offered at the start.
pub struct Yard {
    pub town: Town,
    pub nodes: BTreeMap<String, Id>,
    ways: BTreeMap<&'static str, (Id, Id)>,
}

impl Yard {
    pub fn of(things: &[Thing], fixture: &[u8]) -> Yard {
        let (mut town, nodes) = super::town_reading(yard(things), fixture, true);
        // A new thing is of a kind the world has ([`replaced`]).
        let node = |t: &Thing| town.tree.node(town.tree.handle(nodes[t.name])?);
        let kinds = things.iter().filter_map(node).map(|n| n.kind().clone());
        town.doors.header.kinds = kinds.collect();
        let mut ways = BTreeMap::new();
        for t in things {
            let thing = nodes[t.name];
            for w in &t.ways {
                let b = town.buildings.iter().find(|b| b.thing == thing);
                ways.insert(w.name, (thing, flight(b.expect("read"), w).id));
            }
        }
        Yard { town, nodes, ways }
    }

    /// How each way is read now, by name ([`told`]).
    pub fn ways(&self) -> BTreeMap<&'static str, &'static str> {
        let of = |(thing, link): &(Id, Id)| {
            let b = self.town.buildings.iter().find(|b| b.thing == *thing);
            told(b.and_then(|b| b.link(*link)).expect("the same crossings"))
        };
        self.ways.iter().map(|(n, w)| (*n, of(w))).collect()
    }

    /// The floor of the thing `name` that is its first.
    pub fn floor(&self, name: &str) -> Id {
        let thing = self.nodes[name];
        let b = self.town.buildings.iter().find(|b| b.thing == thing);
        *b.expect("read").floors.keys().next().expect("a floor")
    }

    /// Commits `part` as a running world does, without building the whole ground. Every crossing then reads as in a town started anew from the same tree,
    /// what was prepared on the ground as it was is known for old, and the ways are as `want` says.
    pub fn edit(&mut self, part: &Part, want: &[(&str, &str)], what: &str) {
        let old = self.town.basis();
        let read = edit(&mut self.town, part);
        assert!(read.is_some(), "{what}: all built again");
        assert!(!old.same(&self.town.basis()), "{what}: another ground");
        let want: BTreeMap<&str, &str> = want.iter().copied().collect();
        assert_eq!(self.ways(), want, "{what}");
        assert_eq!(
            crossings(&self.town),
            crossings(&anew(&self.town)),
            "{what}"
        );
    }
}

/// Whether the point `at` (mm) of `thing`'s first floor and the yard, 20 m off, are in one part of the town's map.
pub fn reached(t: &Town, thing: Id, at: [i64; 3]) -> bool {
    let b = t.buildings.iter().find(|b| b.thing == thing);
    let floor = *b.expect("read").floors.keys().next().expect("a floor");
    let piece = |node: Id, [x, y, z]: [i64; 3]| {
        let p = Vec3::new(x * 1000, y * 1000, z * 1000);
        t.map.spot(node, p).expect("a place to stand").piece
    };
    let parts = t.map.parts(WALKER);
    parts[piece(floor, at) as usize] == parts[piece(t.ground, [-20_000, 0, 0]) as usize]
}
