//! #9440: the open ground's fixed geometry is kept between a carry's readings ([`Fixed::of`]) and is always what a
//! reading afresh gives ([`Fixed::afresh`]), box for box and in its order: on the test world with raised floors, stairs and
//! a thing whose origin is 60 m from its box, after things come, go, move, are carried and set down, change their boxes
//! or are built on, on two copies of one world read in turn. And a reading with nothing changed reads each node about
//! once.
//! With `EDEN_FACTS` (Eden's exported facts file), the same on Eden, with what each reading took:
//! `cargo test -p sim --release --test carry_whole -- --ignored --nocapture`.
#![allow(clippy::disallowed_methods)] // The times are printed, never judged.

use import_eden::{FLOOR, Import};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Rest, schema_hash,
};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Minter, Purpose, Scope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::rules::json::parse;
use replica::tree::{Handle, Rules, Tree};
use replica::world_model::{Audience, Kind, plain};
use sim::activity::carry::{Carry, Fixed, Load, Quad, Reading};
use sim::ground::scene::{
    F_SLOTS, F_SOLIDS, F_SURFACES, F_WHILE_JOINED, Scene, solids_under, xform_to,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

const M: i64 = 1_000_000;

/// Added to the test world: a platform with treads on its open edges, a stage with a flight of steps, and a thing whose
/// one box stands by the platform while its origin is 60 m off.
const MORE: &str = r#"[
  {"id": "x_low", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [90000, 0, 0, 0],
   "world": [90000, 0, 0, 0], "scale_ppm": 1000000, "name": "x-low",
   "floors": [{"level": 1, "y": 400, "polygon": [[-1500, -1000], [1500, -1000], [1500, 1000], [-1500, 1000]]}]},
  {"id": "x_stage", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [100000, 0, 0, 0],
   "world": [100000, 0, 0, 0], "scale_ppm": 1000000, "name": "x-stage",
   "solids": [[0, -2400, 4000, 50, 0, 940, 2400, 0, 0]],
   "floors": [{"level": 1, "y": 940, "polygon": [[-4020, -2470], [4020, -2470], [4020, 2470], [-4020, 2470]]}],
   "stairs": [{"id": "steps", "kind": "stairs", "from": 0, "to": 1, "path": [[0, 4300], [0, 2470]], "width": 1200,
               "y0": 0, "y1": 940}]},
  {"id": "x_far", "def": "x-far@1", "ref": "x-far@1", "parent": null, "pose": [90000, 0, 60000, 30000],
   "world": [90000, 0, 60000, 30000], "scale_ppm": 1000000, "name": "x-far",
   "solids": [[0, -60000, 400, 400, 0, 0, 1200, 0, 0]]},
  {"id": "x_porch", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [110000, 0, 0, 0],
   "world": [110000, 0, 0, 0], "scale_ppm": 1000000, "name": "x-porch",
   "solids": [[0, 0, 1000, 500, 0, 0, 380, 0, 0], [-1600, 0, 50, 1100, 0, 0, 2000, 0, 0],
              [1600, 0, 50, 1100, 0, 0, 2000, 0, 0], [0, -1100, 1700, 50, 0, 0, 2000, 0, 0]],
   "floors": [{"level": 1, "y": 400, "polygon": [[-1500, -1000], [1500, -1000], [1500, 1000], [-1500, 1000]]}]},
  {"id": "x_ledge", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [110000, 0, 3700, 0],
   "world": [110000, 0, 3700, 0], "scale_ppm": 1000000, "name": "x-ledge",
   "floors": [{"level": 1, "y": 900, "polygon": [[-2500, -1500], [2500, -1500], [2500, 1500], [-2500, 1500]]}]}
]"#;

/// The test world with [`MORE`] and `extra` plain boxes in a far field.
fn town(extra: usize) -> Import {
    town_with(extra, "")
}

/// [`town`] with the things of `site` too, each with a comma after it.
fn town_with(extra: usize, site: &str) -> Import {
    let text = testworld::generate(1, 200).expect("the test world").text;
    let more = MORE.trim().trim_start_matches('[').trim_end_matches(']');
    let field: String = (0..extra)
        .map(|k| {
            let (x, z) = (-400_000 - 3_000 * (k as i64 % 40), 3_000 * (k as i64 / 40));
            format!(
                r#",{{"id": "x_f{k}", "def": "x-far@1", "ref": "x-far@1", "parent": null, "pose": [{x}, 0, {z}, 0],
                "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "x-f{k}",
                "solids": [[0, 0, 400, 400, 0, 0, 1200, 0, 0]]}}"#
            )
        })
        .collect();
    let kinds = r#"{"ref": "x-deck@1", "hash": "aa", "name": "core:platform", "form": "point"},
        {"ref": "x-far@1", "hash": "bb", "name": "core:frame", "form": "point"},"#;
    let put = |text: String, key: &str, what: &str| {
        let at = text.find(key).expect("the list") + key.len();
        format!("{}{what}{}", &text[..at], &text[at..])
    };
    let text = put(text, "\"things\":[", &format!("{site}{more}{field},"));
    let text = put(text, "\"kinds\":[", kinds);
    import_eden::load(&text).expect("the test world loads")
}

/// Two rack parts and a load that is no rack part.
fn loads() -> Vec<Load> {
    [
        "construction/two_by_four.json",
        "construction/plywood_sheet.json",
        "furniture/picnic_table.json",
    ]
    .iter()
    .map(|k| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/");
        let text = std::fs::read_to_string(format!("{path}{k}")).expect("its entry");
        Load::of(&parse(&text).unwrap()).unwrap_or_else(|e| panic!("{k}: {e}"))
    })
    .collect()
}

fn header(root: Id, kinds: &[Name]) -> Header {
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"souls/carry-whole/1").to_bytes()),
        ),
        (2, Value::Bytes(schema_hash().to_bytes())),
        (3, Value::Bytes(root.scope().0.to_vec())),
        (4, root.to_value()),
        (5, Value::Uint(0)),
        (
            6,
            Value::Array(kinds.iter().cloned().map(Value::Text).collect()),
        ),
        (7, Value::Array(Vec::new())),
    ]));
    Header::read(&encode(&v).unwrap()).unwrap()
}

/// Where loads are tried: about every box's corners and middle and every floor's edges and middle (on a tread, at an
/// edge, under it), each on the open ground's plan; one in every `step`.
fn places(t: &Tree, ground: Id, step: usize) -> Vec<Vec3> {
    let gh = t.handle(ground).unwrap();
    let mut out = Vec::new();
    let mut stack: Vec<Handle> = t.children(gh).unwrap().to_vec();
    while let Some(h) = stack.pop() {
        for s in solids_under(t, h, gh).unwrap_or_default() {
            let r = s.ring;
            let mid = [0, 1].map(|k| r[0][k].midpoint(r[2][k]));
            out.extend([mid, r[0], r[2]].map(|p| Vec3::new(p[0], s.y0.max(0), p[1])));
        }
        let mut floors = vec![h];
        while let Some(f) = floors.pop() {
            floors.extend(t.children(f).unwrap());
            let n = t.node(f).unwrap();
            if plain(n.kind().as_str()) != FLOOR {
                continue;
            }
            let x = xform_to(t, t.handle(n.parent().unwrap()).unwrap(), gh).unwrap();
            let Some(Value::Array(rows)) = n.fields().get(&F_SURFACES) else {
                continue;
            };
            for r in rows {
                let Value::Array(r) = r else { continue };
                let int = |v: &Value| match v {
                    Value::Uint(n) => *n as i64 * 1000,
                    Value::Nint(n) => (-1 - *n as i64) * 1000,
                    _ => 0,
                };
                let Value::Array(ring) = &r[1] else { continue };
                let ps: Vec<[i64; 2]> = ring
                    .iter()
                    .filter_map(|p| match p {
                        Value::Array(p) => Some([int(&p[0]), int(&p[1])]),
                        _ => None,
                    })
                    .collect();
                for k in 0..ps.len() {
                    let (a, b) = (ps[k], ps[(k + 1) % ps.len()]);
                    let mid = [a[0].midpoint(b[0]), a[1].midpoint(b[1])];
                    for p in [a, mid] {
                        out.push(x.point(Vec3::new(p[0], int(&r[0]), p[1])).unwrap());
                    }
                }
            }
        }
    }
    out.into_iter().step_by(step).collect()
}

/// A box standing at `at`, `half` wide and deep, `high` tall, as a node's solids.
fn a_box(at: [i64; 2], half: i64, high: i64) -> Value {
    let n = |v: i64| match u64::try_from(v) {
        Ok(v) => Value::Uint(v),
        Err(_) => Value::Nint((-1 - v) as u64),
    };
    Value::Array(vec![Value::Array(
        [at[0], at[1], half, half, 0, 0, high].map(n).to_vec(),
    )])
}

/// A turn of `mdeg` about the z axis: a quarter turn about x undone after a yaw.
fn tilted(mdeg: i64) -> Quat {
    let a = 759_250_125;
    let (x, back) = (
        Quat::new(a, a, 0, 0).unwrap(),
        Quat::new(a, -a, 0, 0).unwrap(),
    );
    let yaw = Quat::from_yaw_mdeg(mdeg).unwrap();
    back.then(yaw).unwrap().then(x).unwrap()
}

/// One world being changed: its header, its rules and what the test has put in it.
struct World {
    header: Header,
    rules: Rules,
    ground: Id,
    root: Id,
    kind: Name,
    mint: Minter,
    put: Vec<Id>,
    /// Pseudo-random, the same every run.
    seed: u64,
}

impl World {
    fn any(&mut self, n: u64) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) % n
    }

    fn pose(&self, x: i64, z: i64, yaw: i64) -> Pose {
        self.pose_at([x, 0, z], yaw)
    }

    fn pose_at(&self, [x, y, z]: [i64; 3], yaw: i64) -> Pose {
        Pose {
            frame: Frame {
                node: self.ground,
                slot: None,
            },
            position: Vec3::new(x, y, z),
            orientation: Quat::from_yaw_mdeg(yaw).unwrap(),
            support: Support::Surface {
                surface: self.ground,
                height: y,
            },
        }
    }

    fn commit(&self, tree: &mut Tree, change: Change) {
        // An entry writes its own node, and makes nodes under it.
        let own = match &change {
            Change::Remove { node } | Change::Set { node, .. } | Change::Reparent { node, .. } => {
                *node
            }
            Change::Create { pose, .. } => pose.frame.node,
            _ => self.ground,
        };
        let e = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: own,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let v = Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.header.hash().to_bytes())),
            (2, Value::Array(vec![e.to_value()])),
        ]));
        let part = Part::read(&encode(&v).unwrap()).unwrap();
        tree.commit(&self.header, &part, &self.rules).unwrap();
    }

    /// A thing comes, goes, or has its boxes changed, among the platforms and in the building.
    fn change(&mut self, tree: &mut Tree) {
        // Where its box goes: about one of the raised floors, or anywhere from them to the square, on the ground or as
        // high as a floor.
        let mm = |v: u64, half: i64| (v as i64 - half) * 1_000;
        let [x, z] = [self.any(130_000), self.any(12_000)];
        let by = [90 * M, 100 * M, 110 * M]
            .get(self.any(4) as usize)
            .copied();
        let to = Vec3::new(
            by.map_or(mm(x, 15_000), |by| by + mm(x % 10_000, 5_000)),
            [0, 0, 400_000, 900_000][self.any(4) as usize],
            mm(z, 6_000),
        );
        let (half, high) = (100 + self.any(900) as i64, 20 + self.any(2_000) as i64);
        match self.any(4) {
            0 | 1 => {
                // Up to 60 m from where the thing itself is, whatever way it is turned; one in three is tilted.
                let mut q = Quat::from_yaw_mdeg(self.any(360_000) as i64).unwrap();
                if self.any(3) == 0 {
                    q = q.then(tilted(self.any(360_000) as i64)).unwrap();
                }
                let far = self.any(3) as i64 * 30_000;
                let off = q.rotate(Vec3::new(far * 1_000, 0, 0)).unwrap();
                let mut pose = self.pose_at([to.x - off.x, to.y - off.y, to.z - off.z], 0);
                pose.orientation = q;
                pose.support = Support::None;
                let node = self.mint.mint().unwrap();
                self.put.push(node);
                let c = Change::Create {
                    node,
                    kind: self.kind.clone(),
                    pose,
                    audience: Audience::Everyone,
                    fields: BTreeMap::from([(F_SOLIDS, a_box([far, 0], half, high))]),
                };
                self.commit(tree, c);
            }
            2 if !self.put.is_empty() => {
                let k = self.any(self.put.len() as u64) as usize;
                let node = self.put.swap_remove(k);
                self.commit(tree, Change::Remove { node });
            }
            _ if !self.put.is_empty() => {
                let k = self.any(self.put.len() as u64) as usize;
                let node = self.put[k];
                let to = a_box([0, 0], half, high);
                self.commit(
                    tree,
                    Change::Set {
                        node,
                        field: F_SOLIDS,
                        to,
                        by: None,
                    },
                );
            }
            _ => {}
        }
    }
}

fn world(im: &Import) -> World {
    let (ground, root) = (im.nodes["ground"], im.nodes["world"]);
    let kind = |id: Id| {
        im.tree
            .node(im.tree.handle(id).unwrap())
            .unwrap()
            .kind()
            .clone()
    };
    // A thing already on this ground: its kind may stand there.
    let gh = im.tree.handle(ground).unwrap();
    let thing = (im
        .tree
        .children(gh)
        .unwrap()
        .iter()
        .filter_map(|&h| im.tree.node(h)))
    .find(|n| n.fields().contains_key(&F_SOLIDS) && n.slot().is_none())
    .unwrap()
    .id();
    World {
        header: header(root, &[kind(thing), kind(ground)]),
        rules: im.rules.clone(),
        ground,
        root,
        kind: kind(thing),
        mint: Minter::new(Scope([0x71; 16])),
        put: Vec::new(),
        seed: 9440,
    }
}

/// `tree`'s ground as it is kept, held to a reading afresh; its boxes' number.
fn held(tree: &Tree, ground: Id, after: &str) -> usize {
    let (kept, fresh) = (
        Fixed::of(tree, ground).unwrap(),
        Fixed::afresh(tree, ground).unwrap(),
    );
    assert!(
        kept == fresh,
        "{after}: {} boxes kept, {} afresh",
        kept.quads.len(),
        fresh.quads.len()
    );
    kept.quads.len()
}

#[test]
fn the_ground_kept_is_the_ground_after_every_change() {
    let mut im = town(0);
    let mut w = world(&im);
    let mut counts = BTreeSet::new();
    for k in 0..300 {
        w.change(&mut im.tree);
        counts.insert(held(&im.tree, w.ground, &format!("change {k}")));
    }
    assert!(counts.len() > 20, "the changes change it");
}

/// #10083: while a tree is only read, its ground is read once and is the ground; a copy that is changed meanwhile is read
/// for itself, and what is read afterwards is the ground as it then is.
#[test]
fn i10083_a_ground_is_read_once_at_one_time() {
    let mut im = town(0);
    let mut w = world(&im);
    let ground = w.ground;
    let (mut other, mut after) = (0, 0);
    for k in 0..100 {
        w.change(&mut im.tree);
        let tree = &im.tree;
        let was = Fixed::of(tree, ground).unwrap();
        let nodes = |t: &Tree, n: usize| {
            t.reset_reads();
            (0..n).for_each(|_| drop(Fixed::of(t, ground).unwrap()));
            t.reads().0
        };
        let one = nodes(tree, 1);
        assert_eq!(nodes(tree, 3), 3 * one, "change {k}: each reads it");
        let mut copy = tree.frozen();
        Fixed::at_one_time(tree, || {
            // A debug build reads a copy of the tree to compare, which counts nothing here.
            assert_eq!(nodes(tree, 3), one, "change {k}: the first reads it");
            let x = 90 + w.any(20) as i64;
            let c = Change::Create {
                node: w.mint.mint().unwrap(),
                kind: w.kind.clone(),
                pose: w.pose(x * M, 0, 0),
                audience: Audience::Everyone,
                fields: BTreeMap::from([(F_SOLIDS, a_box([0, 0], 300, 600))]),
            };
            w.commit(&mut copy, c);
            held(&copy, ground, &format!("change {k}, the copy"));
            other += usize::from(Fixed::of(&copy, ground).unwrap() != was);
            // A time within it, for the copy, leaves this one as it was.
            Fixed::at_one_time(&copy, || {
                held(&copy, ground, &format!("change {k}, within"))
            });
            assert_eq!(nodes(tree, 3), 0, "change {k}: still read");
            held(tree, ground, &format!("change {k}, the tree"));
        });
        w.change(&mut im.tree);
        held(&im.tree, ground, &format!("change {k}, afterwards"));
        after += usize::from(Fixed::of(&im.tree, ground).unwrap() != was);
    }
    println!("{other} copies and {after} trees had another ground");
    assert!(other > 20 && after > 20, "{other} copies, {after} trees");
}

/// #9812: a reading handed to somebody else says of a square whether it is still as it was read. After every change
/// that shows there it says no, treads that a thing beside them takes or gives back too; it says yes of most others.
#[test]
fn i9812_a_reading_handed_over_misses_no_change() {
    let mut im = town(0);
    let mut w = world(&im);
    let nobody = w.mint.mint().unwrap();
    let (mut still, mut shown, mut needless) = (0, 0, 0);
    for k in 0..200 {
        let read = Reading::of(&im.tree, w.ground).expect("the ground reads");
        for _ in 0..=w.any(2) {
            w.change(&mut im.tree);
        }
        let now = Fixed::afresh(&im.tree, w.ground).unwrap();
        for _ in 0..20 {
            let mid = [90 * M, 100 * M, 110 * M][w.any(3) as usize];
            let (x, z) = (w.any(12_000) as i64, w.any(12_000) as i64);
            let (x, z) = (mid + (x - 6_000) * 1_000, (z - 6_000) * 1_000);
            let r = (500 + w.any(3_000) as i64) * 1_000;
            let square = [x - r, z - r, x + r, z + r];
            let same = read.fixed().boxes_in(square) == now.boxes_in(square);
            match read.still(&im.tree, w.ground, nobody, square, 0) {
                true => {
                    assert!(same, "change {k}: not the same in {square:?}");
                    still += 1;
                }
                false if same => needless += 1,
                false => shown += 1,
            }
        }
    }
    println!("{still} squares still so, {shown} changed, {needless} only near a change");
    assert!(
        still > 1_000 && shown > 100,
        "{still} still, {shown} changed"
    );
}

/// #9812: what is asked of a reading of the ground without one load on it. The load itself, somebody with no box and
/// what changes far off are nothing to it. A box that comes or goes near is, and so is a thing with no box of its own
/// that is moved in the place it is set in, or taken out of it.
#[test]
fn i9812_a_reading_is_asked_about_what_is_near() {
    let mut im = town(0);
    let mut w = world(&im);
    let own = plain(w.kind.as_str()).to_owned();
    let rule = w.rules.kinds.get_mut(w.kind.as_str()).unwrap();
    rule.slots.insert(1, BTreeSet::from([own]));
    let put = |w: &mut World, tree: &mut Tree, pose: Pose, fields: BTreeMap<u64, Value>| {
        let node = w.mint.mint().unwrap();
        let c = Change::Create {
            node,
            kind: w.kind.clone(),
            pose,
            audience: Audience::Everyone,
            fields,
        };
        w.commit(tree, c);
        node
    };
    let boxed = || BTreeMap::from([(F_SOLIDS, a_box([0, 0], 300, 600))]);
    let slots = [1, 0, 900, 0].map(Value::Uint).to_vec();
    let slots = BTreeMap::from([(F_SLOTS, Value::Array(vec![Value::Array(slots)]))]);
    let at = |w: &World, x: i64| w.pose(x * M, 0, 0);
    let mut poses = [200, 215, 230].map(|x| at(&w, x)).into_iter();
    let tree = &mut im.tree;
    let load = put(&mut w, tree, poses.next().unwrap(), boxed());
    let holder = put(&mut w, tree, poses.next().unwrap(), slots);
    let old = put(&mut w, tree, poses.next().unwrap(), boxed());
    let set = |off: i64| Pose {
        frame: Frame {
            node: holder,
            slot: Some(1),
        },
        position: Vec3::new(off, 0, 0),
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let part = put(&mut w, tree, set(0), BTreeMap::new());
    let mut bare = tree.frozen();
    w.commit(&mut bare, Change::Remove { node: load });
    let read = Reading::of(&bare, w.ground).expect("the ground reads");
    // Of the squares about the load, the holder and the old box: which are still as they were read.
    let ground = w.ground;
    let still = |t: &Tree| {
        [200, 215, 230].map(|x| {
            let square = [(x - 3) * M, -3 * M, (x + 3) * M, 3 * M];
            read.still(t, ground, load, square, M)
        })
    };
    assert_eq!(still(tree), [true; 3], "only the load is there too");
    let after = |change: Change| {
        let mut t = tree.frozen();
        w.commit(&mut t, change);
        still(&t)
    };
    let moved = |node: Id, from: Frame, pose: Pose| Change::Reparent { node, from, pose };
    let on = at(&w, 0).frame;
    let mut up = at(&w, 215);
    up.position.y = 2 * M;
    assert_eq!(after(moved(load, on, up)), [true; 3], "the load itself");
    let gone = |node: Id| Change::Remove { node };
    assert_eq!(after(gone(old)), [true, true, false], "a box taken away");
    let there = at(&w, 201);
    let come = after(moved(old, on, there));
    assert_eq!(
        come,
        [false, true, false],
        "a box moved from one to the other"
    );
    let part_moved = after(moved(part, set(0).frame, set(100_000)));
    assert_eq!(part_moved, [true, false, true], "a part moved in its place");
    assert_eq!(after(gone(part)), [true, false, true], "a part taken out");
    let mut t = tree.frozen();
    let there = at(&w, 199);
    put(&mut w, &mut t, there, BTreeMap::new());
    assert_eq!(still(&t), [true; 3], "somebody with no box");
}

/// A crate set down on a floor 900 mm up reaches over its edge, before the only free edge of the porch next to it: the
/// porch loses its tread there, and the low box on it has nothing to be measured from. Nothing of the porch changed, and
/// the crate stands higher than any square of the ground is cut. Taken up again, the porch is as it was. The crate is
/// the ground's child, then the ledge's.
#[test]
fn a_crate_on_a_raised_floor_changes_the_porch_beside_it() {
    let mut im = town(0);
    let mut w = world(&im);
    let ledge = im.nodes["x_ledge"];
    let deck = im.tree.node(im.tree.handle(ledge).unwrap()).unwrap();
    let deck = deck.kind().as_str().to_owned();
    let crate_kind = plain(w.kind.as_str()).to_owned();
    (w.rules.kinds.get_mut(&deck).unwrap().children).insert(crate_kind);
    let lies = held(&im.tree, w.ground, "before");
    let before = Fixed::of(&im.tree, w.ground).unwrap();
    // The porch's low box: 2 m wide, 1 m deep, its top 380 mm up.
    // Over the ground, and over its floor's levels.
    let low = |f: &Fixed| -> Vec<[i64; 2]> {
        let own = |q: &Quad| {
            q.iter()
                .all(|p| (p[0] - 110 * M).abs() == M && p[1].abs() == M / 2)
        };
        (f.quads.iter().zip(&f.heights))
            .filter(|(q, _)| own(q))
            .map(|(_, h)| *h)
            .collect()
    };
    let (ground, tread) = ([0, 380_000], [-200_000, 180_000]);
    assert_eq!(low(&before), [ground, tread]);
    for on in [w.ground, ledge] {
        let node = w.mint.mint().unwrap();
        let mut pose = w.pose_at([110 * M, 900_000, 2_600_000], 0);
        if on == ledge {
            pose.frame.node = ledge;
            pose.position = Vec3::new(0, 900_000, -1_100_000);
            pose.support = Support::Surface {
                surface: ledge,
                height: 900_000,
            };
        }
        let put = Change::Create {
            node,
            kind: w.kind.clone(),
            pose,
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_SOLIDS, a_box([0, 0], 1_600, 600))]),
        };
        w.commit(&mut im.tree, put);
        held(&im.tree, w.ground, "a crate on the ledge");
        nothing_out_of_reach_matters(&im.tree, "a crate on the ledge");
        assert_eq!(low(&Fixed::of(&im.tree, w.ground).unwrap()), [ground]);
        w.commit(&mut im.tree, Change::Remove { node });
        assert_eq!(held(&im.tree, w.ground, "taken up"), lies);
        assert!(Fixed::of(&im.tree, w.ground).unwrap() == before);
    }
}

/// Every floor's scene of `tree`, its treads with it, read with what is out of reach passed over and with every thing
/// on the ground looked at; how many floors, and what they are.
fn nothing_out_of_reach_matters(tree: &Tree, after: &str) -> (usize, String) {
    let (mut floors, mut all_of_them) = (0, String::new());
    let mut stack = vec![tree.root()];
    while let Some(h) = stack.pop() {
        stack.extend(tree.children(h).unwrap());
        let n = tree.node(h).unwrap();
        if plain(n.kind().as_str()) != FLOOR {
            continue;
        }
        let (near, all) = (
            Scene::of(tree, n.id()),
            Scene::of_looking_everywhere(tree, n.id()),
        );
        let near = format!("{near:?}");
        assert_eq!(near, format!("{all:?}"), "{after}: {:?}", n.id());
        floors += 1;
        all_of_them.push_str(&near);
    }
    (floors, all_of_them)
}

/// What a floor's treads pass over as out of their reach never changes them. Both the kept ground and one read afresh
/// pass it over, so only this can tell. The same under a box whose thing stands 60 m off, tilted ones, and a crate on a
/// raised floor.
#[test]
fn what_is_out_of_a_floors_reach_changes_no_tread() {
    let mut im = town(0);
    let mut w = world(&im);
    let mut seen = BTreeSet::new();
    for k in 0..400 {
        w.change(&mut im.tree);
        if k % 3 == 0 {
            seen.insert(nothing_out_of_reach_matters(
                &im.tree,
                &format!("change {k}"),
            ));
        }
    }
    let n = seen.len();
    println!("{n} ways the floors stood");
    assert!(n > 10, "the changes take treads and give them: {n} ways");
}

/// The same on Eden, as it is and with things put about its floors.
#[test]
#[ignore = "needs Eden's exported facts file (EDEN_FACTS)"]
fn what_is_out_of_a_floors_reach_changes_no_tread_on_eden() {
    let path = std::env::var("EDEN_FACTS").expect("EDEN_FACTS");
    let im = import_eden::load(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (floors, _) = nothing_out_of_reach_matters(&im.tree, "Eden");
    println!("{floors} floors alike");
    assert!(floors > 100);
}

/// Two copies of one world go their own ways and are read in turn on one thread, as the engine's tick reads its tree
/// and a copy of it with an act tried on it.
#[test]
fn two_copies_of_a_world_never_answer_for_each_other() {
    let im = town(0);
    let mut w = world(&im);
    let (mut a, mut b) = (im.tree.frozen(), im.tree.frozen());
    let mut other = Vec::new();
    for k in 0..60 {
        w.change(&mut a);
        std::mem::swap(&mut w.put, &mut other);
        w.change(&mut b);
        std::mem::swap(&mut w.put, &mut other);
        held(&a, w.ground, &format!("copy a, {k}"));
        held(&b, w.ground, &format!("copy b, {k}"));
    }
}

/// Loads lifted, carried and set down among the platforms and in the building: a rack part, a sheet and a table. A load
/// in its crew's hands is nowhere on the ground, and one set down is where it lies.
#[test]
fn a_load_leaves_the_ground_as_it_is_lifted_and_is_on_it_again_set_down() {
    const CREW: &str =
        "test:crew@1220aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let im = town(0);
    let mut w = world(&im);
    let mut tree = im.tree.frozen();
    let name = |s: &str| Name::new(s).unwrap();
    let ground = tree
        .node(tree.handle(w.ground).unwrap())
        .unwrap()
        .kind()
        .as_str()
        .to_owned();
    (w.rules.kinds.get_mut(&ground).unwrap().children).insert("test:crew".into());
    let crew = Kind {
        owner: "activity".into(),
        children: Default::default(),
        slots: BTreeMap::from([(
            sim::activity::carry::SLOT,
            BTreeSet::from(["thing".to_owned()]),
        )]),
        hands: None,
        fields: Default::default(),
    };
    w.rules.kinds.insert(CREW.into(), crew);
    w.header = header(w.root, &[w.kind.clone(), name(&ground), name(CREW)]);
    for (k, load) in loads().into_iter().enumerate() {
        for at in [[86 * M, 0], [3 * M, 40 * M]] {
            let (part, activity) = (w.mint.mint().unwrap(), w.mint.mint().unwrap());
            let fields = BTreeMap::from([(F_SOLIDS, a_box([0, 0], 300, 90))]);
            for (node, kind, fields) in [
                (part, w.kind.clone(), fields),
                (activity, name(CREW), BTreeMap::new()),
            ] {
                let c = Change::Create {
                    node,
                    kind,
                    pose: w.pose(at[0], at[1], 0),
                    audience: Audience::Everyone,
                    fields,
                };
                w.commit(&mut tree, c);
            }
            let lies = held(&tree, w.ground, "it lies there");
            let mut carry = Carry::new(
                activity,
                part,
                w.ground,
                Audience::Everyone,
                w.header.clone(),
                w.rules.clone(),
            );
            carry.load = load;
            let feet = |x: i64| [1, -1].map(|s| Vec3::new(at[0] + x + s * 1_500_000, 0, at[1]));
            let [f, b] = feet(0);
            let lay = (Vec3::new(at[0], 0, at[1]), Quat::IDENTITY);
            carry
                .lift(&mut tree, 0, f, b, lay, w.mint.mint().unwrap())
                .unwrap();
            assert_eq!(held(&tree, w.ground, "it is lifted"), lies - 1, "load {k}");
            let [f, b] = feet(M / 10);
            carry
                .step(&mut tree, 9_000_000, f, b, &Fixed::new(Vec::new()))
                .unwrap();
            assert_eq!(held(&tree, w.ground, "it is carried"), lies - 1);
            let down = w.mint.mint().unwrap();
            carry
                .set_down_here(&mut tree, 9_050_000, w.ground, None, down)
                .unwrap();
            assert_eq!(held(&tree, w.ground, "it is set down"), lies);
        }
    }
}

/// Every answer a carry broken off about the ground takes from it, kept and afresh, after a change beside each.
fn same_answers(im: &mut Import, step: usize) {
    let mut w = world(im);
    let tree = &mut im.tree;
    let clock = Instant::now();
    let whole = Fixed::of(tree, w.ground).unwrap();
    println!(
        "{} boxes, first read in {:?}",
        whole.quads.len(),
        clock.elapsed()
    );
    let turns = [0, 37_000, 90_000].map(|y| Quat::from_yaw_mdeg(y).unwrap());
    let (loads, places) = (loads(), places(tree, w.ground, step));
    let (mut asked, mut borne, mut found) = (0, 0, 0);
    let (mut same, mut changed) = (Vec::new(), Vec::new());
    for (k, p) in places.iter().enumerate() {
        let (load, q) = (loads[k % loads.len()], turns[k % 3]);
        // One more box beside it, so each reading is after a change.
        let node = w.mint.mint().unwrap();
        let c = Change::Create {
            node,
            kind: w.kind.clone(),
            pose: w.pose(p.x + 900_000, p.z, 0),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_SOLIDS, a_box([0, 0], 200, 700))]),
        };
        w.commit(tree, c);
        let clock = Instant::now();
        Fixed::of(tree, w.ground).unwrap();
        changed.push(clock.elapsed());
        let clock = Instant::now();
        let kept = Fixed::of(tree, w.ground).unwrap();
        same.push(clock.elapsed());
        let fresh = Fixed::afresh(tree, w.ground).unwrap();
        assert!(kept == fresh, "{p:?}");
        let mut carry = Carry::new(
            w.root,
            node,
            w.ground,
            Audience::Everyone,
            w.header.clone(),
            w.rules.clone(),
        );
        carry.load = load;
        let c = Vec3::new(p.x, p.y + load.carried, p.z);
        carry.track.push((0, c, q));
        let answers = |f: &Fixed| {
            let none = |_: &_| BTreeSet::new();
            (
                carry.release_borne(f, None),
                carry.clear_asides(None, f, none, |_, _| true, 40),
                carry.near_asides(f, none, |_, _| true, 40),
                sim::activity::carry::rest_top(f, &load, (c, q), &[]),
            )
        };
        let (a, b) = (answers(&kept), answers(&fresh));
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{p:?}");
        asked += 1;
        borne += usize::from(a.0);
        found += a.1.map_or(0, |v| v.len());
    }
    for (what, mut t) in [("nothing changed", same), ("one thing more", changed)] {
        t.sort();
        println!(
            "{what}: median {:?}, most {:?}",
            t[t.len() / 2],
            t[t.len() - 1]
        );
    }
    println!("{asked} loads: {borne} balance, {found} places beside");
    assert!(
        asked > 100 && borne > 0 && borne < asked && found > 0,
        "both answers met"
    );
}

#[test]
fn a_load_is_answered_alike_from_the_ground_kept_and_afresh() {
    same_answers(&mut town(0), 5);
}

#[test]
#[ignore = "needs Eden's exported facts file (EDEN_FACTS)"]
fn a_load_is_answered_alike_on_eden() {
    let path = std::env::var("EDEN_FACTS").expect("EDEN_FACTS");
    let mut im = import_eden::load(&std::fs::read_to_string(path).unwrap()).unwrap();
    same_answers(&mut im, 211);
}

/// Once kept, a reading looks at each node to see that it is as it was, and works nothing out again.
#[test]
fn a_reading_with_nothing_changed_reads_no_geometry() {
    let count = |more: usize| {
        let im = town(more);
        let (t, g) = (&im.tree, im.nodes["ground"]);
        Fixed::of(t, g).unwrap();
        t.reset_reads();
        Fixed::of(t, g).unwrap();
        t.reads().0
    };
    let (few, many) = (count(0), count(2_000));
    println!("nodes read: {few}, with 2,000 more things {many}");
    assert!(many - few <= 2_000 * 2, "{few} to {many}");
}

/// A site of `n` platforms, 5 m apart in a row, all in one child of the ground: each has treads, and all but the first
/// stand further from the first than its treads reach.
fn site(n: usize) -> Import {
    let row: String = (0..n)
        .map(|k| {
            let (x, wx) = (5_000 * k, 130_000 + 5_000 * k);
            format!(
                r#"{{"id": "x_s{k}", "def": "x-deck@1", "ref": "x-deck@1", "parent": "x_site", "pose": [{x}, 0, 0, 0],
                "world": [{wx}, 0, 0, 0], "scale_ppm": 1000000, "name": "x-s{k}",
                "floors": [{{"level": 1, "y": 400, "polygon": [[-1500, -1000], [1500, -1000], [1500, 1000], [-1500, 1000]]}}]}},"#
            )
        })
        .collect();
    let of = r#"{"id": "x_site", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [130000, 0, 0, 0],
        "world": [130000, 0, 0, 0], "scale_ppm": 1000000, "name": "x-site"},"#;
    town_with(0, &format!("{of}{row}"))
}

/// A box put down by one platform of a site has that platform's treads read again, and not every other platform's: what
/// it takes does not grow with the site, but for looking at its nodes.
#[test]
fn i9440_a_box_by_one_floor_has_only_that_floor_read_again() {
    let read = |n: usize| {
        let mut im = site(n);
        let mut w = world(&im);
        held(&im.tree, w.ground, "a site");
        let before = Fixed::of(&im.tree, w.ground).unwrap().quads.len();
        let node = w.mint.mint().unwrap();
        let put = Change::Create {
            node,
            kind: w.kind.clone(),
            pose: w.pose(130 * M, 1_300_000, 0),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_SOLIDS, a_box([0, 0], 200, 700))]),
        };
        w.commit(&mut im.tree, put);
        im.tree.reset_reads();
        let after = Fixed::of(&im.tree, w.ground).unwrap().quads.len();
        let reads = im.tree.reads().0;
        assert_eq!(after, before + 1);
        held(&im.tree, w.ground, "a box by its first floor");
        reads
    };
    let (few, many) = (read(10), read(60));
    println!("nodes read after one box: {few} with 10 floors, {many} with 60");
    // Listing one platform more takes about 23 reads. Read again, its treads with it, it takes over a thousand.
    assert!(many - few <= 50 * 40, "{few} to {many}");
}

/// A porch as the test world's (a low box on it, walls on three sides, its fourth edge free), its middle at x, z mm.
fn porch(id: &str, x: i64, z: i64) -> String {
    format!(
        r#"{{"id": "{id}", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [{x}, 0, {z}, 0],
        "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "{id}",
        "solids": [[0, 0, 1000, 500, 0, 0, 380, 0, 0], [-1600, 0, 50, 1100, 0, 0, 2000, 0, 0],
                   [1600, 0, 50, 1100, 0, 0, 2000, 0, 0], [0, -1100, 1700, 50, 0, 0, 2000, 0, 0]],
        "floors": [{{"level": 1, "y": 400, "polygon": [[-1500, -1000], [1500, -1000], [1500, 1000], [-1500, 1000]]}}]}},"#
    )
}

/// The span over its floor of the low box of the porch in the middle of x, z (µm), as [`porch`] has it: from its tread
/// while it has one, else from the ground alone.
fn low_box(tree: &Tree, ground: Id, x: i64, z: i64) -> Vec<[i64; 2]> {
    let f = Fixed::of(tree, ground).unwrap();
    let own = |q: &Quad| {
        q.iter()
            .all(|p| (p[0] - x).abs() == M && (p[1] - z).abs() == M / 2)
    };
    (f.quads.iter().zip(&f.heights))
        .filter(|(q, _)| own(q))
        .map(|(_, h)| *h)
        .collect()
}

/// A porch's one free edge is closed but for half a metre, and a small box is put before that, nearer and further, and
/// taken up: at some of those places it takes the porch's last tread although it is out of reach of the porch itself.
/// Only the box the porch asked its neighbours about tells of it.
#[test]
fn i9440_a_box_before_a_porch_is_seen_at_every_distance() {
    let mut im = town_with(0, &porch("x_alone", 150_000, 0));
    let mut w = world(&im);
    let put = |w: &mut World, tree: &mut Tree, at: [i64; 3], half: i64, high: i64| {
        let node = w.mint.mint().unwrap();
        let mut pose = w.pose_at([150 * M + at[0], at[1], at[2]], 0);
        pose.support = Support::None;
        let c = Change::Create {
            node,
            kind: w.kind.clone(),
            pose,
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_SOLIDS, a_box([0, 0], half, high))]),
        };
        w.commit(tree, c);
        node
    };
    for x in [-950_000, 950_000] {
        put(&mut w, &mut im.tree, [x, 0, 1_700_000], 700, 1_200);
    }
    held(&im.tree, w.ground, "half a metre free");
    let free = low_box(&im.tree, w.ground, 150 * M, 0);
    // #9812: a reading of before the box, asked about the porch alone.
    let (read, porch) = (
        Reading::of(&im.tree, w.ground).unwrap(),
        [149 * M, -M, 151 * M, M / 2],
    );
    let (mut taken, mut unmet) = (0, 0);
    for gap in (0..1_500_000).step_by(50_000) {
        let z = M + gap + 250_000;
        let node = put(&mut w, &mut im.tree, [0, 600_000, z], 250, 100);
        held(&im.tree, w.ground, &format!("a box {gap} um before it"));
        if low_box(&im.tree, w.ground, 150 * M, 0) != free {
            taken += 1;
            // How far a box of this size may reach from its middle, whatever way it is turned: under 1.08 m.
            unmet += usize::from(z - 1_080_000 > M);
            let still = read.still(&im.tree, w.ground, w.ground, porch, 0);
            assert!(!still, "the porch has lost its tread, {gap} um");
        }
        w.commit(&mut im.tree, Change::Remove { node });
        held(&im.tree, w.ground, &format!("no box {gap} um before it"));
        assert_eq!(low_box(&im.tree, w.ground, 150 * M, 0), free);
    }
    assert!(taken >= 5 && unmet >= 2, "{taken} took it, {unmet} unmet");
}

/// A sheet lying on the ground that is a floor only while nothing lies over it stands before a porch's free edge and
/// takes its tread. A crate over the sheet's far end, well out of the porch's reach, makes it no floor: the porch has
/// its tread again, though neither the porch nor the sheet changed.
#[test]
fn i9440_a_crate_over_a_sheet_changes_the_porch_beside_the_sheet() {
    let sheet = r#"{"id": "x_sheet", "def": "x-deck@1", "ref": "x-deck@1", "parent": null, "pose": [150000, 0, 7500, 0],
        "world": [150000, 0, 7500, 0], "scale_ppm": 1000000, "name": "x-sheet",
        "floors": [{"level": 1, "y": 900, "polygon": [[-2000, -6000], [2000, -6000], [2000, 6000], [-2000, 6000]]}]},"#;
    let mut im = town_with(0, &format!("{}{sheet}", porch("x_alone", 150_000, 0)));
    let mut w = world(&im);
    let ground = im.tree.node(im.tree.handle(w.ground).unwrap()).unwrap();
    let ground = ground.kind().as_str().to_owned();
    let part = plain(w.kind.as_str()).to_owned();
    (w.rules.kinds.get_mut(&ground).unwrap().slots).insert(1, BTreeSet::from([part]));
    let low = |t: &Tree, g: Id| low_box(t, g, 150 * M, 0);
    let under = held(&im.tree, w.ground, "a plain sheet before the porch");
    let covered = low(&im.tree, w.ground);
    // The sheet's floor is one only while a part seated beside it bears it: none yet.
    let top = im.tree.handle(im.nodes["x_sheet"]).unwrap();
    let floor = im
        .tree
        .node(im.tree.children(top).unwrap()[0])
        .unwrap()
        .id();
    let set = |node: Id, field: u64, to: Value| Change::Set {
        node,
        field,
        to,
        by: None,
    };
    w.commit(&mut im.tree, set(floor, F_WHILE_JOINED, Value::Uint(1)));
    held(&im.tree, w.ground, "a sheet nothing bears");
    let free = low(&im.tree, w.ground);
    assert_ne!(free, covered, "the porch has its tread back");
    // The part that bears it, in a place of the ground's under its middle.
    let row = [1, 150_000, 0, 7_500].map(Value::Uint).to_vec();
    let slots = Value::Array(vec![Value::Array(row)]);
    w.commit(&mut im.tree, set(w.ground, F_SLOTS, slots));
    let mut pose = w.pose(0, 0, 0);
    pose.frame.slot = Some(1);
    pose.support = Support::Slot;
    let post = Change::Create {
        node: w.mint.mint().unwrap(),
        kind: w.kind.clone(),
        pose,
        audience: Audience::Everyone,
        fields: BTreeMap::from([(F_SOLIDS, a_box([0, 0], 300, 900))]),
    };
    w.commit(&mut im.tree, post);
    held(&im.tree, w.ground, "a sheet a part bears");
    assert_eq!(low(&im.tree, w.ground), covered);
    // #9812: a reading of before the crate, asked about the porch alone, is not so while the crate lies there.
    let (read, ground) = (Reading::of(&im.tree, w.ground).unwrap(), w.ground);
    let porch = [149 * M, -M, 151 * M, M / 2];
    let still = |t: &Tree| read.still(t, ground, ground, porch, 0);
    assert!(still(&im.tree));
    for k in 0..2 {
        let node = w.mint.mint().unwrap();
        let mut over = Change::Create {
            node,
            kind: w.kind.clone(),
            pose: w.pose_at([150 * M, 1_500_000, 12 * M], 0),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_SOLIDS, a_box([0, 0], 200, 300))]),
        };
        if let Change::Create { pose, .. } = &mut over {
            pose.support = Support::None;
        }
        w.commit(&mut im.tree, over);
        held(&im.tree, w.ground, &format!("a crate over the sheet, {k}"));
        assert_eq!(low(&im.tree, w.ground), free);
        assert!(!still(&im.tree), "the porch has another tread, {k}");
        w.commit(&mut im.tree, Change::Remove { node });
        held(&im.tree, w.ground, &format!("the crate gone, {k}"));
        assert_eq!(low(&im.tree, w.ground), covered);
        assert!(still(&im.tree), "all is as it was read, {k}");
    }
    assert!(under > 0);
}
