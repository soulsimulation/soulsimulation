//! A path or area thing placed along its line or over its outline (`god place eden:footpath --path …`) gets no walk box
//! from its kind's bounds (#6732): its node stands at the frame's origin and its shape is its line or outline in the
//! world's frame, so a bounds box stood at the world's origin and buried a Soul standing there, however far away the
//! path ran (`edit.would-bury`). The same kind placed at a point keeps its box, so it still buries what it lands on
//! (`buildsafe::stand_as_kinds`). So does one of a creator's own kind (#11116), whose box the edit's check adds
//! (`replica::edit::check`).

use std::collections::{BTreeMap, BTreeSet};

use replica::apply::Replica;
use replica::edit::{self, Edit, Op, Ref, Refused, Spot, World};
use replica::effects::Actor;
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter, Scope};
use replica::kinds::defined;
use replica::pose::{Frame, Quat, Support, Vec3};
use replica::rules::json;
use replica::world_model::Audience;
use sim::ground::scene::{F_LINE, F_LINE_WIDTH, F_OUTLINE, F_SOLIDS};
use sim::links::Doors;
use sim::walk::World as _;
use sim::walk::town::Town;

/// A path's kind as its record has it: a place 4 m by 4 m, 100 mm high (`content/kinds/places/footpath.json`'s
/// bounds), and a thing kind with bounds (a hedge's).
const PATH: &str = r#"{"format": "souls-entry/1", "kind": "h6732:path", "owner": "place",
    "geometry": {"bounds_mm": [4000, 100, 4000]}}"#;
const HEDGE: &str = r#"{"format": "souls-entry/1", "kind": "h6732:path", "owner": "thing",
    "geometry": {"bounds_mm": [3000, 1200, 800]}}"#;

/// The fields a thing of `record` placed at the origin with `fields` is given.
fn placed(record: &str, fields: BTreeMap<u64, Value>) -> BTreeMap<u64, Value> {
    let entries = json::parse(&format!(r#"{{"h6732:path": {record}}}"#)).unwrap();
    let id = Id::new(Scope([0x67; 16]), 1).unwrap();
    let mut edit = Edit {
        intent: id,
        actor: Actor::Creator(id),
        planned: 0,
        ops: vec![Op::Place {
            name: 1,
            kind: Name::new("h6732:path").unwrap(),
            parent: Ref::Node(id),
            at: Spot {
                slot: None,
                position: Vec3::new(0, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields,
        }],
        claim: None,
    };
    worldd::buildsafe::stand_as_kinds(
        &mut edit,
        &entries,
        &sim::structure::Structure::default(),
        &BTreeSet::new(),
    )
    .unwrap();
    match edit.ops.remove(0) {
        Op::Place { fields, .. } => fields,
        _ => unreachable!(),
    }
}

/// Points, whole mm, as the client writes a line or an outline.
fn ring(points: &[[i64; 2]]) -> Value {
    Value::Array(
        points
            .iter()
            .map(|p| Value::Array(p.iter().map(|&v| int(v)).collect()))
            .collect(),
    )
}

fn int(v: i64) -> Value {
    if v < 0 {
        Value::Nint((-1 - v) as u64)
    } else {
        Value::Uint(v as u64)
    }
}

#[test]
fn a_path_along_its_line_gets_no_box_at_the_origin() {
    // `god place eden:footpath --path '[[100,100],[130,100]]' --width 2`: 100 m from the origin, where a Soul stands.
    let line = BTreeMap::from([
        (F_LINE, ring(&[[100_000, 100_000], [130_000, 100_000]])),
        (F_LINE_WIDTH, Value::Uint(2_000)),
        (
            F_OUTLINE,
            ring(&[
                [100_000, 99_000],
                [130_000, 99_000],
                [130_000, 101_000],
                [100_000, 101_000],
            ]),
        ),
    ]);
    for record in [PATH, HEDGE] {
        assert!(
            !placed(record, line.clone()).contains_key(&F_SOLIDS),
            "{record}"
        );
    }
    // An area (`--rect`, `--area`): its outline alone.
    let area = BTreeMap::from([(
        F_OUTLINE,
        ring(&[[100_000, 100_000], [106_000, 100_000], [106_000, 106_000]]),
    )]);
    assert!(!placed(HEDGE, area).contains_key(&F_SOLIDS));
}

#[test]
fn the_same_kind_placed_at_a_point_keeps_its_box() {
    // A thing at a point is its bounds where it stands: a Soul there is still buried (`edit.would-bury`).
    assert!(placed(HEDGE, BTreeMap::new()).contains_key(&F_SOLIDS));
}

/// #11240: a hill, a lake or a rock field set down at a point is the land's: it closes no ground. Nor does a copy of one that
/// had none. What is low, what lists its own boxes and a thing keep theirs.
#[test]
fn a_place_of_the_land_set_down_at_a_point_is_no_block() {
    let hill = |high: i64, more: &str| {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "h6732:path", "owner": "place",
    "geometry": {{"bounds_mm": [200000, {high}, 200000]{more}}}, "looks": {{"shape": {{"shapes": [{{"kind": "box", "at": [0, 30, 0], "size": [200000, 60, 200000]}}]}}}}}}"#
        )
    };
    let boxes = |record: &str, had: BTreeMap<u64, Value>| {
        let fields = placed(record, had);
        match fields.get(&F_SOLIDS) {
            Some(Value::Array(rows)) => Some(rows.len()),
            _ => None,
        }
    };
    let none = BTreeMap::new;
    assert_eq!(boxes(&hill(40_000, ""), none()), Some(0));
    let empty = BTreeMap::from([(F_SOLIDS, Value::Array(Vec::new()))]);
    assert_eq!(boxes(&hill(40_000, ""), empty), Some(0));
    assert_eq!(boxes(&hill(100, ""), none()), Some(1));
    let own = r#", "solids_mm": [[0, 0, 100, 100, 0, 0, 900]]"#;
    assert_eq!(boxes(&hill(40_000, own), none()), Some(1));
    assert_eq!(boxes(HEDGE, none()), Some(1));
}

/// N2's test world with a creator's own kind of hedge defined in it.
struct Own {
    live: Replica,
    world: World,
    rules: replica::tree::Rules,
    ground: Id,
    ids: Minter,
    kind: String,
}

impl Own {
    fn new() -> Own {
        let facts = testworld::generate(1, 0).unwrap().text;
        let im = import_eden::load(&facts).expect("the world loads");
        let root = im.nodes["world"];
        let header = import_eden::header(root, &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let record = HEDGE.replace("h6732:path", "way:hedge");
        let read = defined::read(record.as_bytes(), &|_| false).expect("a creator's record");
        let mut own = Own {
            ground: im.nodes["ground"],
            live: Replica::restored(header, im.tree, next),
            world: World {
                creator: Id::new(Scope([0xc0; 16]), 1).unwrap(),
                kinds: im.rules.kinds.clone(),
            },
            rules: im.rules,
            ids: Minter::new(Scope([0x95; 16])),
            kind: read.full.clone(),
        };
        let fields = BTreeMap::from([
            (defined::NAME, Value::Text(Name::new(&read.full).unwrap())),
            (defined::ENTRY, Value::Bytes(read.bytes)),
        ]);
        let kind = &defined::kind().0;
        own.place((kind, root), Vec3::ZERO, fields)
            .expect("defined");
        own
    }

    /// A creator's edit that places one thing: checked, planned with the safety rule, and committed.
    fn place(
        &mut self,
        (kind, on): (&str, Id),
        position: Vec3,
        fields: BTreeMap<u64, Value>,
    ) -> Result<Id, Refused> {
        let edit = Edit {
            intent: Id::new(Scope([0x11; 16]), self.live.version() + 1).unwrap(),
            actor: Actor::Creator(self.world.creator),
            planned: self.live.version(),
            ops: vec![Op::Place {
                name: 1,
                kind: Name::new(kind).unwrap(),
                parent: Ref::Node(on),
                at: Spot {
                    slot: None,
                    position,
                    orientation: Quat::IDENTITY,
                    support: Support::None,
                },
                audience: Audience::Everyone,
                fields,
            }],
            claim: None,
        };
        let copy = self.live.frozen();
        let checked = edit::check(edit, &copy, &self.world)?;
        let planned = sim::edit::plan(checked, &copy, Some(self.ground))?;
        let c = sim::edit::commit(&mut self.live, &mut self.ids, &planned, &[], 7)?;
        Ok(c.names[&1])
    }

    fn lay(&mut self, position: Vec3, fields: BTreeMap<u64, Value>) -> Result<Id, Refused> {
        let kind = self.kind.clone();
        self.place((&kind, self.ground), position, fields)
    }

    fn boxed(&self, id: Id) -> bool {
        let tree = self.live.tree();
        let n = tree.node(tree.handle(id).unwrap()).unwrap();
        n.fields().contains_key(&F_SOLIDS)
    }

    /// Whether a body 6 m off may walk to the middle of the ground.
    fn reaches_the_middle(&self) -> bool {
        let doors = Doors::new(
            self.live.header().clone(),
            self.rules.clone(),
            self.live.version(),
        );
        let mut town = Town::new(self.live.tree().frozen(), self.ground, doors).expect("a town");
        let soul = Id::new(Scope([0x5e; 16]), 1).unwrap();
        let frame = Frame {
            node: self.ground,
            slot: None,
        };
        let from = Vec3::new(-6_000_000, 0, 0);
        let body = town.surfaces[&self.ground].place(soul, frame, from, Quat::IDENTITY);
        let body = body.expect("a body stands 6 m off");
        town.plan(&body, self.ground, Vec3::ZERO).is_ok()
    }
}

/// #11116: a creator's own kind, laid along a line or over an outline, leaves nothing at the middle of the ground, where
/// its node stands: a Soul walks there, and a second one goes in. At a point it keeps its box.
#[test]
fn a_path_of_an_own_kind_leaves_the_middle_of_the_ground_free() {
    let line = |z: i64| {
        BTreeMap::from([
            (F_LINE, ring(&[[60_000, z], [72_000, z]])),
            (F_LINE_WIDTH, Value::Uint(1_000)),
        ])
    };
    let area = |z: i64| {
        let ring = ring(&[[60_000, z], [66_000, z], [66_000, z + 6_000]]);
        BTreeMap::from([(F_OUTLINE, ring)])
    };
    let mut own = Own::new();
    assert!(own.reaches_the_middle(), "free before");
    for fields in [line(60_000), line(66_000), area(72_000), area(82_000)] {
        let laid = own.lay(Vec3::ZERO, fields).expect("it goes in");
        assert!(!own.boxed(laid) && own.reaches_the_middle());
    }
    let there = own
        .lay(Vec3::ZERO, BTreeMap::new())
        .expect("one at a point");
    assert!(own.boxed(there) && !own.reaches_the_middle());
}
