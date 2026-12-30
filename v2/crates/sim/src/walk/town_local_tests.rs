//! S13 (0.133): a creator's building edit, which touches the open ground and a new floor, cuts again only the open
//! ground's squares it touches and reads only its own building, and the town it leaves equals a town built whole from
//! the same tree: every square's pieces, every floor's surface, every building, `link_at`, the basis's `known`,
//! `reach` and `joined`, and routes between standing spots. With the medium, large and giant classes prepared, each class is
//! cut again on its own basis and equals its own whole build the same way (S13b).
//!
//! `cargo test -p sim --release --lib walk::town::local_tests -- --ignored --nocapture` times the rebuild of a building
//! edit, a small path edit, a single wall, and the building moved and removed, on Eden (the exported facts file, as
//! `tests/g3b.rs` reads it).

// Times its own runs: the wall-clock rule (K7) binds the engine, not this test.
#![allow(clippy::disallowed_methods)]

use super::*;
use crate::routes::{HANDS, Hop, Route};
use import_eden::{
    F_HEIGHT, F_LEVEL, F_LINE_WIDTH, F_OUTLINE, F_SOLIDS, F_STAIRS, F_SURFACES, FLOOR, ROOM,
};
use replica::effects::{Actor, Body as Changes, Cause, Change, ChangeRec, Effect, Envelope, Rest};
use replica::encode::{Name, Value, encode};
use replica::ids::Scope;
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::world_model::{Audience, plain};
use std::time::Instant;

const M: i64 = 1_000_000;

fn int(v: i64) -> Value {
    if v >= 0 {
        Value::Uint(v as u64)
    } else {
        Value::Nint((-1 - v) as u64)
    }
}

fn row(values: &[i64]) -> Value {
    Value::Array(values.iter().copied().map(int).collect())
}

fn polygon(x0: i64, x1: i64, z0: i64, z1: i64) -> Value {
    Value::Array(vec![
        row(&[x0, z0]),
        row(&[x1, z0]),
        row(&[x1, z1]),
        row(&[x0, z1]),
    ])
}

fn town_of(text: &str) -> Town {
    let im = import_eden::load(text).expect("the world loads");
    let root = im.nodes["world"];
    let ground = im.nodes["ground"];
    let header = import_eden::header(root, &im.rules).unwrap();
    let next = im.tree.to_state().next;
    Town::new(im.tree, ground, Doors::new(header, im.rules, next)).expect("the town")
}

/// The town built whole from `t`'s tree as it stands, with the room check as `t` was read (#8412), each of `t`'s prepared classes built whole with it.
fn whole_of(t: &Town) -> Town {
    let d = &t.doors;
    let mut w = Town::new_reading(
        t.tree.frozen(),
        t.ground,
        Doors::new(d.header.clone(), d.rules.clone(), d.next),
        t.basis.room,
    )
    .expect("the whole town");
    w.prepare_classes(t.classes.keys().copied())
        .expect("the whole classes");
    w
}

/// The body classes the released catalogue prepares besides the standard one (as `worldd serve` prepares them).
const CLASSES: [Size; 3] = [Size::Medium, Size::Large, Size::Giant];

/// `changes` as one effect on the open ground by a creator, numbered from the zone's next sequence.
fn part(t: &Town, changes: Vec<Change>) -> Part {
    part_on(t, t.ground, changes)
}

/// [`part`], the effect on `node`.
fn part_on(t: &Town, node: Id, changes: Vec<Change>) -> Part {
    part_at(t, t.doors.next, node, changes)
}

/// [`part_on`], numbered `sequence`.
fn part_at(t: &Town, sequence: u64, node: Id, changes: Vec<Change>) -> Part {
    let e = Effect {
        envelope: Envelope {
            sequence,
            at: 0,
            cause: Cause::Intent(Id::new(Scope([7; 16]), 9_000).unwrap()),
            actor: Actor::Creator(Id::new(Scope([7; 16]), 9_001).unwrap()),
            audience: Audience::Everyone,
            node,
        },
        body: Changes::Changes(
            changes
                .into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: Rest::new(),
                })
                .collect(),
        ),
        events: None,
        rest: Rest::new(),
    };
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(t.doors.header.hash().to_bytes())),
        (2, Value::Array(vec![e.to_value()])),
    ])))
    .unwrap();
    Part::read(&bytes).unwrap()
}

/// A new node's id in the world's scope.
fn new_id(t: &Town, n: u64) -> Id {
    Id::new(t.ground.scope(), 0x7000_0000 + n).unwrap()
}

fn on_ground(t: &Town, at: Vec3) -> Pose {
    Pose {
        frame: Frame {
            node: t.ground,
            slot: None,
        },
        position: at,
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: t.ground,
            height: 0,
        },
    }
}

fn under(parent: Id) -> Pose {
    Pose {
        frame: Frame {
            node: parent,
            slot: None,
        },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::None,
    }
}

/// The kinds of a building with rooms: a child of the open ground with boxes, its floor and a room on it.
fn building_kinds(t: &Town) -> (Name, Name, Name) {
    let tree = &t.tree;
    let gh = tree.handle(t.ground).unwrap();
    let kids = |h| {
        tree.children(h)
            .unwrap_or(&[])
            .iter()
            .filter_map(|&c| tree.node(c))
    };
    for b in kids(gh) {
        if !b.fields().contains_key(&F_SOLIDS) {
            continue;
        }
        for f in kids(tree.handle(b.id()).unwrap()) {
            if plain(f.kind().as_str()) != FLOOR {
                continue;
            }
            if let Some(r) =
                kids(tree.handle(f.id()).unwrap()).find(|r| plain(r.kind().as_str()) == ROOM)
            {
                return (b.kind().clone(), f.kind().clone(), r.kind().clone());
            }
        }
    }
    panic!("no building with rooms on the open ground")
}

/// Where a 26 m by 9 m row of the open ground is clear (as the K18d test finds one): its least x and z, m.
fn clear_row(t: &Town) -> (i64, i64) {
    let surface = &t.surfaces[&t.ground];
    let frame = Frame {
        node: t.ground,
        slot: None,
    };
    let who = Id::new(Scope([0x77; 16]), 1).unwrap();
    let ok = |x: i64, z: i64| {
        surface
            .place(who, frame, Vec3::new(x * M, 0, z * M), Quat::IDENTITY)
            .is_ok()
    };
    for r in 0..40 {
        for (dx, dz) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
        ] {
            let (x0, z0) = (dx * r * 10, dz * r * 10);
            if (0..=25).all(|k| (0..=8).all(|j| ok(x0 + 2 * k, z0 + j))) {
                return (x0, z0);
            }
        }
    }
    panic!("no clear row on the open ground");
}

/// The creator's building batch of K18d (`worldd/tests/edit_served/k18d.rs`): a building with three walls and a
/// partition, its floor and two rooms, at (x + 8, z + 4) m.
fn building(t: &Town, (x, z): (i64, i64)) -> Part {
    building_turned(t, Vec3::new((x + 8) * M, 0, (z + 4) * M), 0)
}

/// [`building`]'s building at `at` on the open ground (µm), turned `yaw` millidegrees about it.
fn building_turned(t: &Town, at: Vec3, yaw: i64) -> Part {
    let (bk, fk, rk) = building_kinds(t);
    let (b, f, r1, r2) = (new_id(t, 1), new_id(t, 2), new_id(t, 3), new_id(t, 4));
    let solids = vec![
        row(&[0, 0, 100, 2000, 0, 0, 2500, 1, 0]),
        row(&[4000, 0, 100, 2000, 0, 0, 2500, 1, 0]),
        row(&[2000, -2000, 2000, 100, 0, 0, 2500, 1, 0]),
        row(&[2000, 2000, 2000, 100, 0, 0, 2500, 1, 0]),
    ];
    let room = |node, kind: &Name, dx| Change::Create {
        node,
        kind: kind.clone(),
        pose: Pose {
            position: Vec3::new(dx * M, 0, 0),
            ..under(f)
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([
            (F_LEVEL, int(0)),
            (F_HEIGHT, int(2500)),
            (F_OUTLINE, polygon(-1900, 1900, -1900, 1900)),
        ]),
    };
    part(
        t,
        vec![
            Change::Create {
                node: b,
                kind: bk,
                pose: Pose {
                    orientation: Quat::from_yaw_mdeg(yaw).unwrap(),
                    ..on_ground(t, at)
                },
                audience: Audience::Everyone,
                fields: BTreeMap::from([(F_SOLIDS, Value::Array(solids))]),
            },
            Change::Create {
                node: f,
                kind: fk,
                pose: under(b),
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (F_LEVEL, int(0)),
                    (
                        F_SURFACES,
                        Value::Array(vec![Value::Array(vec![
                            int(0),
                            polygon(-4000, 4000, -2000, 2000),
                        ])]),
                    ),
                ]),
            },
            room(r1, &rk, -2),
            room(r2, &rk, 2),
        ],
    )
}

/// A single wall, 3 m by 0.2 m and 2.5 m tall, on the open ground at (x + 2, z + 4) m, half a metre before the open
/// side of [`building`]'s building: a new box of the kind of the first thing standing there with a box of its own.
fn wall(t: &Town, (x, z): (i64, i64)) -> Part {
    wall_at(t, Vec3::new((x + 2) * M, 0, (z + 4) * M))
}

/// The kind of the first thing standing on the open ground with a box of its own and nothing in it.
fn box_kind(t: &Town) -> Name {
    let tree = &t.tree;
    let gh = tree.handle(t.ground).unwrap();
    tree.children(gh)
        .unwrap()
        .iter()
        .filter_map(|&c| tree.node(c))
        .find(|n| {
            n.fields().contains_key(&F_SOLIDS)
                && tree
                    .children(tree.handle(n.id()).unwrap())
                    .is_some_and(|k| k.is_empty())
        })
        .expect("a thing with a box on the open ground")
        .kind()
        .clone()
}

/// [`wall`]'s wall, its middle at `at` on the open ground (µm).
fn wall_at(t: &Town, at: Vec3) -> Part {
    let kind = box_kind(t);
    part(
        t,
        vec![Change::Create {
            node: new_id(t, 10),
            kind,
            pose: on_ground(t, at),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                F_SOLIDS,
                Value::Array(vec![row(&[0, 0, 1500, 100, 0, 0, 2500, 1, 0])]),
            )]),
        }],
    )
}

/// [`building`]'s building moved 2 m along the row.
fn moved(t: &Town, (x, z): (i64, i64)) -> Part {
    let b = new_id(t, 1);
    part_on(
        t,
        b,
        vec![Change::Reparent {
            node: b,
            from: Frame {
                node: t.ground,
                slot: None,
            },
            pose: on_ground(t, Vec3::new((x + 10) * M, 0, (z + 4) * M)),
        }],
    )
}

/// [`building`]'s building removed.
fn removed(t: &Town) -> Part {
    let b = new_id(t, 1);
    part_on(t, b, vec![Change::Remove { node: b }])
}

/// A small path edit: the narrowest path on the open ground made 0.2 m wider, if the world has one.
fn path(t: &Town) -> Option<Part> {
    let tree = &t.tree;
    let gh = tree.handle(t.ground).unwrap();
    let (node, width) = tree
        .children(gh)
        .unwrap()
        .iter()
        .filter_map(|&c| tree.node(c))
        .filter_map(|n| match n.fields().get(&F_LINE_WIDTH) {
            Some(Value::Uint(w)) => Some((n.id(), *w as i64)),
            _ => None,
        })
        .min_by_key(|(_, w)| *w)?;
    Some(part_on(
        t,
        node,
        vec![Change::Set {
            node,
            field: F_LINE_WIDTH,
            to: int(width + 200),
            by: None,
        }],
    ))
}

/// An edit of the Eden timing test, made on the town as it stands, at the clear row.
type Edit = fn(&Town, (i64, i64)) -> Option<Part>;

/// The buildings on the open ground with a doorway onto it (a front door: the ground's own doorway, placed by the
/// building), with that many doorways, in id order.
fn with_front_doors(t: &Town) -> Vec<(Id, usize)> {
    let tree = &t.tree;
    let gh = tree.handle(t.ground).unwrap();
    let mut out = Vec::new();
    for &c in tree.children(gh).unwrap() {
        let thing = tree.node(c).unwrap().id();
        let mut doors = 0;
        let mut stack = vec![c];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            doors += tree
                .links_of(h)
                .unwrap_or(&[])
                .iter()
                .filter(|e| tree.ty(e).as_str() == crate::ground::scene::DOORWAY)
                .filter(|e| e.other == t.ground)
                .count();
        }
        if doors > 0 {
            out.push((thing, doors));
        }
    }
    out
}

/// Building `b` moved `dx` m along x from where it stands.
fn nudged(t: &Town, b: Id, dx: i64) -> Part {
    let n = t.tree.node(t.tree.handle(b).unwrap()).unwrap();
    let place = n.place().unwrap();
    let mut at = place.position;
    at.x += dx * M / 2;
    part_on(
        t,
        b,
        vec![Change::Reparent {
            node: b,
            from: Frame {
                node: t.ground,
                slot: n.slot(),
            },
            pose: Pose {
                frame: Frame {
                    node: t.ground,
                    slot: n.slot(),
                },
                position: at,
                orientation: place.orientation,
                support: place.support,
            },
        }],
    )
}

/// Building `b` placed again as it stands now, after it is removed: every node of it created (parents first) and
/// every link with an end in it made again, in one effect on the open ground.
fn placed_again(t: &Town, b: Id) -> Vec<Change> {
    let tree = &t.tree;
    let mut changes = Vec::new();
    let mut links = BTreeSet::new();
    let mut stack = vec![tree.handle(b).unwrap()];
    while let Some(h) = stack.pop() {
        let n = tree.node(h).unwrap();
        let place = n.place().unwrap();
        changes.push(Change::Create {
            node: n.id(),
            kind: n.kind().clone(),
            pose: Pose {
                frame: Frame {
                    node: n.parent().unwrap(),
                    slot: n.slot(),
                },
                position: place.position,
                orientation: place.orientation,
                support: place.support,
            },
            audience: n.audience(),
            fields: n.fields().clone(),
        });
        links.extend(tree.links_of(h).unwrap_or(&[]).iter().map(|e| e.link));
        let mut kids = tree.children(h).unwrap_or(&[]).to_vec();
        kids.reverse();
        stack.extend(kids);
    }
    for link in links {
        let (ty, ends, owner, audience) = tree.link(link).unwrap();
        changes.push(Change::Link {
            link,
            ty: ty.clone(),
            ends,
            owner,
            audience,
        });
    }
    changes
}

/// `p` rebuilt on `t`'s ground off the clock, timed (the tree copy is the caller's, as K8's spares are).
fn rebuilt(t: &Town, p: &Part) -> (Rebuilt, f64) {
    let (mut base, header, versions, basis) = (
        t.tree.frozen(),
        t.doors.header.clone(),
        t.versions.clone(),
        t.basis(),
    );
    let t0 = Instant::now();
    let r =
        Town::rebuild_on(&mut base, &header, t.ground, &versions, &basis, p).expect("the rebuild");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    drop(base);
    (r, ms)
}

/// Piece `p` of a map by its node, its square and its outline, never by its number.
fn piece_key(m: &Map, p: u32) -> String {
    let at = m.patch_of(p);
    format!("{:?} {:?} {:?}", at.node, at.square, m.piece(p).outline)
}

fn route_key(m: &Map, r: &Route) -> String {
    let hops: Vec<String> = r
        .hops
        .iter()
        .map(|h| match h {
            // A patch by its node and square: a town built whole numbers no versions (the local one bumps them).
            Hop::Patch { piece, .. } => piece_key(m, *piece),
            Hop::Link { id, kind } => format!("{id:?} {kind:?}"),
        })
        .collect();
    format!("{hops:?} {:?} {:?} {}", r.first_line, r.waypoints, r.length)
}

/// One class's geometry in a town, as [`differences`] compares it.
struct Class<'a> {
    tree: &'a Tree,
    ground: Id,
    basis: &'a Basis,
    map: &'a mut Map,
    surfaces: &'a BTreeMap<Id, Surface>,
    buildings: &'a [Building],
    link_at: &'a BTreeMap<Id, (usize, usize)>,
}

/// Class `size` of town `x`: the standard class's is the town's own.
fn class_of(x: &mut Town, size: Size) -> Class<'_> {
    if size == Size::Standard {
        return Class {
            tree: &x.tree,
            ground: x.ground,
            basis: &x.basis,
            map: &mut x.map,
            surfaces: &x.surfaces,
            buildings: &x.buildings,
            link_at: &x.link_at,
        };
    }
    let g = x.classes.get_mut(&size).expect("the class is prepared");
    Class {
        tree: &x.tree,
        ground: x.ground,
        basis: &g.basis,
        map: &mut g.map,
        surfaces: &g.surfaces,
        buildings: &g.buildings,
        link_at: &g.link_at,
    }
}

/// Each difference between the town `t` as installed and `w`, built whole from the same tree, in the standard class
/// and in each class `t` prepares (S13b); `routes` routes between standing spots of each whole map are compared too.
fn differences(t: &mut Town, w: &mut Town, routes: usize) -> Vec<String> {
    let mut out = Vec::new();
    let sizes: Vec<Size> = std::iter::once(Size::Standard)
        .chain(t.classes.keys().copied())
        .collect();
    assert!(
        t.classes.keys().eq(w.classes.keys()),
        "the same classes prepared"
    );
    for size in sizes {
        let d = class_differences(class_of(t, size), class_of(w, size), routes);
        out.extend(d.into_iter().map(|d| format!("{size:?}: {d}")));
    }
    out
}

/// Each difference between class geometry `t` as installed and `w`, built whole from the same tree.
fn class_differences(t: Class<'_>, w: Class<'_>, routes: usize) -> Vec<String> {
    fn parts<'a>(x: &Class<'a>) -> super::compared::Parts<'a> {
        super::compared::Parts {
            ground: x.ground,
            basis: x.basis,
            surfaces: x.surfaces,
            buildings: x.buildings,
        }
    }
    let mut out = super::compared::differ(&parts(&t), &parts(&w));
    let links: BTreeSet<Id> = t.link_at.keys().chain(w.link_at.keys()).copied().collect();
    for l in links {
        let of = |x: &Class<'_>| find_link(x.link_at, x.buildings, l).map(|k| format!("{k:?}"));
        if of(&t) != of(&w) {
            out.push(format!("link_at {l:?}"));
        }
    }
    // The links on the map itself, each with the pieces its ends lie on: what a route and the safety judge read.
    let on_map = |m: &Map| -> BTreeSet<String> {
        let rows = m.links().into_iter().zip(m.link_pieces());
        rows.map(|(l, pieces)| {
            let mut on: Vec<String> = pieces.iter().map(|&p| piece_key(m, p)).collect();
            on.sort();
            let (id, kind, door, blocked, ends) = (l.id, l.kind, l.door, l.blocked, l.ends);
            format!("{id:?} {kind:?} {door} {blocked:?} {ends:?} {on:?}")
        })
        .collect()
    };
    let (mt, mw) = (on_map(t.map), on_map(w.map));
    if let Some(l) = mt.symmetric_difference(&mw).next() {
        out.push(format!("the map's links; the first, {l}"));
    }
    let mut spots = Vec::new();
    for q in 0..w.map.counts().0 as u32 {
        let node = w.map.patch_of(q).node;
        for s in w.map.standing(q) {
            spots.push((node, Vec3::new(s[0] * 1000, s[1] * 1000, s[2] * 1000)));
        }
    }
    let go = |m: &mut Map, tree: &Tree, a: (Id, Vec3), b: (Id, Vec3)| {
        let (Some(from), Some(to)) = (m.spot(a.0, a.1), m.spot(b.0, b.1)) else {
            return "no spot".to_owned();
        };
        match m.route(tree, from, to, HANDS) {
            Ok(r) => route_key(m, &r),
            Err(e) => format!("{}: {}", e.name, e.detail),
        }
    };
    let mut seed = 0x5_13u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize
    };
    let (mut differ, mut first) = (0, None);
    for _ in 0..routes {
        let (a, b) = (spots[next() % spots.len()], spots[next() % spots.len()]);
        let (here, whole) = (go(&mut *t.map, t.tree, a, b), go(&mut *w.map, w.tree, a, b));
        if here != whole {
            differ += 1;
            first.get_or_insert(format!("{a:?} to {b:?}: {here} / whole {whole}"));
        }
    }
    if let Some(first) = first {
        out.push(format!("{differ} of {routes} routes; the first, {first}"));
    }
    out
}

/// Rebuilds and installs `p` on `t`; whether it was built whole in the standard class or any prepared one, why, and how
/// long the rebuild took.
fn apply(t: &mut Town, p: &Part) -> (bool, Option<&'static str>, f64) {
    let (r, ms) = rebuilt(t, p);
    let classes = r.whole_classes();
    let whole = r.whole() || !classes.is_empty();
    let why = r.why.or_else(|| classes.iter().find_map(|(_, w)| *w));
    t.install(r, p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    (whole, why, ms)
}

#[test]
fn a_building_edit_rebuilds_only_its_squares_and_building_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    // Each prepared class is cut again as the standard one is, and equals its whole build too (S13b).
    t.prepare_classes(CLASSES).unwrap();
    let at = clear_row(&t);
    let p = building(&t, at);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(
        !whole,
        "the building edit is rebuilt locally, not whole ({why:?})"
    );
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
    // The new building is known to the next edit: a wall beside it is cut alone and still equals the whole.
    let p = wall(&t, at);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the wall is rebuilt locally ({why:?})");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after a wall beside it, the town equals the whole: {d:?}"
    );
    // A small path edit: the narrowest path made wider, cut alone.
    let p = path(&t).expect("the test world has a path");
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the path edit is rebuilt locally ({why:?})");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after a path edit, the town equals the whole: {d:?}"
    );
    // The building moved 2 m along the row: its old squares and its new are cut again, and it is read again there.
    // Two walks planned beforehand: one across the square the building stands on, one on a square far from it, and
    // one on the building's floor. The ground changed under the first and the third: they are planned again
    // (`Town::stale`, which the ladder plans again); the second is left as it is.
    let b = new_id(&t, 1);
    let sq = |m: i64| (m * M).div_euclid(crate::ground::SQUARE * 1000) as i32;
    let under_it = (sq(at.0 + 8), sq(at.1 + 4));
    let gv = t.versions.of(t.ground);
    let fv = t.versions.of(new_id(&t, 2));
    let walker = |n| Id::new(Scope([0x55; 16]), n).unwrap();
    t.planned.insert(walker(1), vec![(t.ground, gv)]);
    t.planned_squares
        .insert(walker(1), vec![(under_it.0 - 3, under_it.1), under_it]);
    t.planned.insert(walker(2), vec![(t.ground, gv)]);
    t.planned_squares
        .insert(walker(2), vec![(under_it.0 + 40, under_it.1 + 40)]);
    t.planned.insert(walker(3), vec![(new_id(&t, 2), fv)]);
    let p = moved(&t, at);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the moved building is rebuilt locally ({why:?})");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after the building moved, the town equals the whole: {d:?}"
    );
    assert_eq!(
        t.stale.get(&walker(1)),
        Some(&1),
        "the walk across its square is planned again"
    );
    assert_eq!(
        t.stale.get(&walker(2)),
        None,
        "the walk far from it is left"
    );
    assert_eq!(
        t.stale.get(&walker(3)),
        Some(&0),
        "the walk on its floor is planned again"
    );
    // The building removed: its squares are cut again, and it leaves the map, the basis and the list.
    let p = removed(&t);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the removed building is rebuilt locally ({why:?})");
    assert!(
        t.buildings.iter().all(|x| x.thing != b),
        "the removed building is not listed"
    );
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after the building was removed, the town equals the whole: {d:?}"
    );
    // K18d's edit: each floor's stairs taken away in turn (those on the ground floor met the open ground), and after
    // each the town still equals the whole.
    let stairs: Vec<Id> = t
        .buildings
        .iter()
        .flat_map(|b| b.floors.keys().copied())
        .filter(|&f| {
            let n = t.tree.node(t.tree.handle(f).unwrap()).unwrap();
            matches!(n.fields().get(&F_STAIRS), Some(Value::Array(a)) if !a.is_empty())
        })
        .collect();
    assert!(!stairs.is_empty(), "the test world has stairs");
    let mut local = 0;
    for f in stairs {
        let change = Change::Set {
            node: f,
            field: F_STAIRS,
            to: Value::Array(Vec::new()),
            by: None,
        };
        let p = part_on(&t, f, vec![change]);
        let (whole, _, _) = apply(&mut t, &p);
        local += usize::from(!whole);
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 100);
        assert!(
            d.is_empty(),
            "after {f:?}'s stairs were taken away, the town equals the whole: {d:?}"
        );
    }
    println!("stairs taken away: {local} rebuilt locally");
}

/// A creator's building 2 m square inside its four walls, with its floor and one room, at (x + 8, z + 4) m: a giant
/// body (1.3 m) fits nowhere on its floor, a standard one does.
fn narrow_building(t: &Town, (x, z): (i64, i64)) -> Part {
    let (bk, fk, rk) = building_kinds(t);
    let (b, f, r) = (new_id(t, 1), new_id(t, 2), new_id(t, 3));
    let solids = vec![
        row(&[-1000, 0, 100, 1000, 0, 0, 2500, 1, 0]),
        row(&[1000, 0, 100, 1000, 0, 0, 2500, 1, 0]),
        row(&[0, -1000, 1000, 100, 0, 0, 2500, 1, 0]),
        row(&[0, 1000, 1000, 100, 0, 0, 2500, 1, 0]),
    ];
    part(
        t,
        vec![
            Change::Create {
                node: b,
                kind: bk,
                pose: on_ground(t, Vec3::new((x + 8) * M, 0, (z + 4) * M)),
                audience: Audience::Everyone,
                fields: BTreeMap::from([(F_SOLIDS, Value::Array(solids))]),
            },
            Change::Create {
                node: f,
                kind: fk,
                pose: under(b),
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (F_LEVEL, int(0)),
                    (
                        F_SURFACES,
                        Value::Array(vec![Value::Array(vec![
                            int(0),
                            polygon(-1000, 1000, -1000, 1000),
                        ])]),
                    ),
                ]),
            },
            Change::Create {
                node: r,
                kind: rk,
                pose: under(f),
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (F_LEVEL, int(0)),
                    (F_HEIGHT, int(2500)),
                    (F_OUTLINE, polygon(-900, 900, -900, 900)),
                ]),
            },
        ],
    )
}

/// #7076: a building a class has nothing to stand on in (`bare`) is read again alone, never a reason to build that
/// class's whole ground, and the town equals the whole after it is placed (its squares cut again) and after a change
/// under its floor alone (the building read again, no square cut).
#[test]
fn a_building_too_narrow_for_a_class_is_read_alone_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let at = clear_row(&t);
    let (b, room) = (new_id(&t, 1), new_id(&t, 3));
    let p = narrow_building(&t, at);
    let (r, _) = rebuilt(&t, &p);
    assert!(
        !r.whole() && r.whole_classes().is_empty(),
        "placed, it is cut again in every class, none built whole ({:?}, {:?})",
        r.why,
        r.whole_classes()
    );
    assert!(r.squares() > 0, "its squares are cut again");
    t.install(r, &p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    let of = |bs: &[Building]| bs.iter().find(|x| x.thing == b).cloned();
    let giant = of(&t.classes[&Size::Giant].buildings).expect("the giant class lists it");
    assert!(bare(&giant), "a giant body has nothing of it to stand on");
    assert!(reach(&giant).is_none(), "so it has no reach");
    let standard = of(&t.buildings).expect("the standard class lists it");
    assert!(!bare(&standard), "a standard body stands on its floor");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "placed, the town equals the whole: {d:?}");
    // Its room made narrower: a change under its floor alone, so no square is cut and the building is read again.
    let change = Change::Set {
        node: room,
        field: F_OUTLINE,
        to: polygon(-800, 800, -800, 800),
        by: None,
    };
    let p = part_on(&t, room, vec![change]);
    let (r, _) = rebuilt(&t, &p);
    assert!(
        !r.whole() && r.whole_classes().is_empty(),
        "its floor changed, it is read again in every class, none built whole ({:?}, {:?})",
        r.why,
        r.whole_classes()
    );
    assert_eq!(
        (r.squares(), r.buildings()),
        (0, 1),
        "no square cut, the one building read again"
    );
    t.install(r, &p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    let giant = of(&t.classes[&Size::Giant].buildings).expect("the giant class lists it");
    assert!(bare(&giant), "still nothing for a giant body to stand on");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "its floor changed, the town equals the whole: {d:?}"
    );
}

#[test]
fn a_building_with_front_doors_moved_removed_and_placed_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let doors = with_front_doors(&t);
    assert!(
        !doors.is_empty(),
        "the test world has buildings with front doors"
    );
    // Each moved half a metre: its doorways onto the ground move with it.
    let mut local = 0;
    for &(b, _) in &doors {
        let p = nudged(&t, b, 1);
        let (whole, _, _) = apply(&mut t, &p);
        local += usize::from(!whole);
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 300);
        assert!(
            d.is_empty(),
            "after {b:?} moved, the town equals the whole: {d:?}"
        );
    }
    println!(
        "{} buildings with front doors moved: {local} rebuilt locally",
        doors.len()
    );
    assert!(
        local > 0,
        "a building with front doors moved is rebuilt locally"
    );
    // The one with the most removed, then placed again as it was.
    let (b, _) = *doors.iter().max_by_key(|(_, n)| *n).unwrap();
    let again = placed_again(&t, b);
    let p = part_on(&t, b, vec![Change::Remove { node: b }]);
    let (whole, why, _) = apply(&mut t, &p);
    println!("removed: whole {whole}, why {why:?}");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after {b:?} was removed, the town equals the whole: {d:?}"
    );
    let p = part(&t, again);
    let (whole, why, _) = apply(&mut t, &p);
    println!("placed with its front doors: whole {whole}, why {why:?}");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after {b:?} was placed again, the town equals the whole: {d:?}"
    );
}

/// #8150: a new building whose front doors open onto the open ground (a creator's cottage) names the ground as an end of
/// each doorway link. That changes the ground's doorways, not the ground itself: its squares are cut again alone, it is
/// read on them with the gates, and the town equals a town built whole, in every prepared class.
#[test]
fn a_new_building_with_front_doors_cuts_only_its_squares_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (b, _) = *with_front_doors(&t)
        .iter()
        .max_by_key(|(_, n)| *n)
        .expect("the test world has a building with front doors");
    // Taken away from the open ground's edge, then placed new in its middle, its doorways with it.
    let mut again = placed_again(&t, b);
    let p = part_on(&t, b, vec![Change::Remove { node: b }]);
    apply(&mut t, &p);
    let Change::Create { pose, .. } = &mut again[0] else {
        panic!("the building's own create first")
    };
    pose.position = Vec3::new(8 * M, pose.position.y, 20 * M);
    assert!(
        again
            .iter()
            .any(|c| matches!(c, Change::Link { ends, .. } if ends.contains(&t.ground))),
        "a doorway link ends on the open ground"
    );
    let p = part(&t, again);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(
        !whole,
        "the new building is cut locally, not whole ({why:?})"
    );
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
}

/// The steps of `thing` onto the open ground, as `t` holds it.
fn steps_onto_ground(t: &Town, thing: Id) -> BTreeSet<Id> {
    let b = t
        .buildings
        .iter()
        .find(|b| b.thing == thing)
        .expect("the building");
    b.links
        .iter()
        .filter(|l| l.kind == Kind::Step && l.ends.iter().flatten().any(|e| e.floor == t.ground))
        .map(|l| l.id)
        .collect()
}

/// Boxes on the open ground, one thing each, numbered from `n`: each its middle (µm) and its half sizes along x and z
/// (mm), 2.5 m tall, of [`box_kind`].
fn boxes_at(t: &Town, n: u64, boxes: &[(Vec3, i64, i64)]) -> Part {
    let kind = box_kind(t);
    let changes = boxes
        .iter()
        .enumerate()
        .map(|(k, &(at, hx, hz))| Change::Create {
            node: new_id(t, n + k as u64),
            kind: kind.clone(),
            pose: on_ground(t, at),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                F_SOLIDS,
                Value::Array(vec![row(&[0, 0, hx, hz, 0, 0, 2500, 1, 0])]),
            )]),
        })
        .collect();
    part(t, changes)
}

/// #8213: a floor's outline step whose far side meets no open ground (a box stands there) is no link its building is
/// known with. A deck walled in on its four sides holds no step onto the open ground at all (no link's end there).
/// When one wall is removed, the steps on that side meet the open ground again: the deck is read again on the new
/// meets, found by each step's own id, and the town equals a town built whole, in every prepared class. Eden's
/// `cd:3610` is this shape: a shop whose removal opens a step off its neighbour's floor.
#[test]
fn a_step_a_box_closed_opens_when_the_box_is_removed_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let text = with_deck(&w.text, (x + 4, z + 3));
    let deck = import_eden::load(&text).expect("the world loads").nodes["fixture-deck"];
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let open = steps_onto_ground(&t, deck);
    assert!(!open.is_empty(), "the deck steps down onto the open ground");
    // Four walls 0.1 m out from the deck's edges (it spans 3 m by 2 m from the clear row's corner, 4 m and 3 m in).
    let at = |dx: i64, dz: i64| Vec3::new(x * M + dx * 1000, 0, z * M + dz * 1000);
    let walls = [
        (at(5_500, 5_100), 1_700, 100),
        (at(5_500, 2_900), 1_700, 100),
        (at(3_900, 4_000), 100, 1_200),
        (at(7_100, 4_000), 100, 1_200),
    ];
    let p = boxes_at(&t, 30, &walls);
    apply(&mut t, &p);
    // The removal alone is judged: it starts from the town built whole with the walls.
    let mut t = whole_of(&t);
    assert!(
        steps_onto_ground(&t, deck).is_empty(),
        "the walls close every step of the deck"
    );
    let wall = new_id(&t, 30);
    let p = part_on(&t, wall, vec![Change::Remove { node: wall }]);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the wall's removal is cut locally ({why:?})");
    let opened = steps_onto_ground(&t, deck);
    assert!(
        !opened.is_empty() && opened.is_subset(&open),
        "the deck's steps on that side open again"
    );
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after the wall was removed, the town equals the whole: {d:?}"
    );
}

/// The test world with a floor in its clear row that steps straight down onto the open ground: 3 m by 2 m, 200 mm up,
/// its middle 5.5 m and 4 m in from the row's corner, with a sheet 600 mm up west of it (all within a [`STEP`] of the
/// ground would be ground cover, and higher alone would get treads). Its thing, the row's corner, and the town.
fn with_low_floor() -> (Town, Id, (i64, i64)) {
    with_low_floor_at(200)
}

fn with_low_floor_at(height: i64) -> (Town, Id, (i64, i64)) {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let text = with_deck(&w.text, (x - 4, z + 3));
    let deck = import_eden::load(&text).expect("the world loads").nodes["fixture-deck"];
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let kind = t
        .tree
        .node(t.tree.handle(deck).unwrap())
        .unwrap()
        .kind()
        .clone();
    let at = Vec3::new(x * M + 5_500_000, 0, z * M + 4 * M);
    let mut p = platform(&t, &kind, at, (1500, 1000), height, 20);
    let sheet = |y: i64, x0: i64, x1: i64| Value::Array(vec![int(y), polygon(x0, x1, -1000, 1000)]);
    for e in &mut p.effects {
        let replica::effects::Body::Changes(cs) = &mut e.body else {
            continue;
        };
        for c in cs {
            if let Change::Create { fields, .. } = &mut c.change
                && fields.contains_key(&F_SURFACES)
            {
                let both = vec![sheet(height, -1500, 1500), sheet(600, -4500, -2000)];
                fields.insert(F_SURFACES, Value::Array(both));
            }
        }
    }
    apply(&mut t, &p);
    let floor = new_id(&t, 20);
    (t, floor, (x, z))
}

/// #8213: whether a step meets the open ground depends on the pieces under its meet, not on the meet alone. A floor's
/// one open side is a gap at the end of a wall; a cart outside stands before the gap. The ground beside the cart is
/// reached only past the gap, so the step's meet is the whole gap's width, as it is with the cart gone: its middle lies
/// on no ground with the cart there, and on the ground without it. With the cart removed the meets are the same and the
/// pieces are not: the floor is read again, and the town equals a town built whole, in every prepared class.
#[test]
fn a_step_whose_meets_stay_equal_opens_when_a_cart_is_removed_and_equals_the_whole() {
    let (mut t, thing, (x, z)) = with_low_floor();
    assert!(!steps_onto_ground(&t, thing).is_empty(), "it steps down");
    // Three sides are walled 0.1 m out; the fourth's wall stands on the edge and stops 1.6 m short of its end, and the
    // cart stands 0.5 m out from the gap.
    let at = |dx: i64, dz: i64| Vec3::new(x * M + dx * 1000, 0, z * M + dz * 1000);
    let boxes = [
        (at(6_600, 5_800), 600, 300),
        (at(5_500, 2_900), 1_700, 100),
        (at(3_900, 4_000), 100, 1_200),
        (at(7_100, 4_000), 100, 1_200),
        (at(4_500, 5_000), 900, 100),
    ];
    let p = boxes_at(&t, 30, &boxes);
    apply(&mut t, &p);
    // The removal alone is judged: it starts from the town built whole with the boxes.
    let mut t = whole_of(&t);
    assert!(
        steps_onto_ground(&t, thing).is_empty(),
        "the walls and the cart close every step of the floor"
    );
    let meets = t.basis.open.meets.clone();
    let cart = new_id(&t, 30);
    let p = part_on(&t, cart, vec![Change::Remove { node: cart }]);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the cart's removal is cut locally ({why:?})");
    assert_eq!(
        meets, t.basis.open.meets,
        "no meet of the open ground changed"
    );
    let mut w = whole_of(&t);
    assert!(
        !steps_onto_ground(&w, thing).is_empty(),
        "a town built whole has the step through the gap"
    );
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after the cart was removed, the town equals the whole: {d:?}"
    );
}

/// #8213: a floor's treads keep clear of what stands about it, so a crate taken from before a deck gives the deck a
/// tread back, whether or not the tread leads anywhere. A deck is fenced 1.1 m out on its four sides, past a tread's
/// depth, so no step of it ever meets the open ground, and a crate stands inside the fence. With the crate removed the
/// deck has the tread a whole build gives it, and the town equals a town built whole, in every prepared class.
#[test]
fn a_decks_tread_grown_back_inside_a_fence_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let text = with_deck(&w.text, (x + 4, z + 3));
    let deck = import_eden::load(&text).expect("the world loads").nodes["fixture-deck"];
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let at = |dx: i64, dz: i64| Vec3::new(x * M + dx * 1000, 0, z * M + dz * 1000);
    let boxes = [
        (at(5_500, 5_500), 300, 300),
        (at(5_500, 6_200), 2_800, 100),
        (at(5_500, 1_800), 2_800, 100),
        (at(2_800, 4_000), 100, 2_300),
        (at(8_200, 4_000), 100, 2_300),
    ];
    let p = boxes_at(&t, 30, &boxes);
    apply(&mut t, &p);
    let mut t = whole_of(&t);
    let floor = |t: &Town| {
        let b = t.buildings.iter().find(|b| b.thing == deck);
        let (_, patch) = b.unwrap().floors.values().next().unwrap();
        patch.pieces.clone()
    };
    let before = floor(&t);
    let crate_ = new_id(&t, 30);
    let p = part_on(&t, crate_, vec![Change::Remove { node: crate_ }]);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the crate's removal is cut locally ({why:?})");
    let mut w = whole_of(&t);
    assert!(floor(&w) != before, "a town built whole has the tread back");
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after the crate was removed, the town equals the whole: {d:?}"
    );
}

/// The effects of `parts` as one part, numbered in turn from the zone's next sequence.
fn together(t: &Town, parts: impl IntoIterator<Item = Part>) -> Part {
    let mut parts = parts.into_iter();
    let mut all = parts.next().expect("a part");
    all.effects.extend(parts.flat_map(|p| p.effects));
    for (k, e) in all.effects.iter_mut().enumerate() {
        e.envelope.sequence = t.doors.next + k as u64;
    }
    all
}

/// #8213: several things changed in one edit. A walled deck with a platform beyond one wall: two of its walls and the
/// platform are removed together, then one wall is removed while the platform is placed again before the side that
/// opened. Each edit is cut locally and the town equals a town built whole, in every prepared class.
#[test]
fn several_removed_in_one_edit_and_one_removed_as_another_is_placed_equal_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let text = with_deck(&w.text, (x + 4, z + 3));
    let deck = import_eden::load(&text).expect("the world loads").nodes["fixture-deck"];
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let at = |dx: i64, dz: i64| Vec3::new(x * M + dx * 1000, 0, z * M + dz * 1000);
    let walls = [
        (at(5_500, 5_100), 1_700, 100),
        (at(5_500, 2_900), 1_700, 100),
        (at(3_900, 4_000), 100, 1_200),
        (at(7_100, 4_000), 100, 1_200),
    ];
    let p = boxes_at(&t, 30, &walls);
    apply(&mut t, &p);
    let kind = t.tree.node(t.tree.handle(deck).unwrap()).unwrap();
    let kind = kind.kind().clone();
    let p = platform(&t, &kind, at(5_500, 6_900), (1000, 600), 400, 20);
    apply(&mut t, &p);
    let mut t = whole_of(&t);
    assert!(steps_onto_ground(&t, deck).is_empty(), "the walls close it");
    let gone = |t: &Town, n: u64| {
        let node = new_id(t, n);
        part_on(t, node, vec![Change::Remove { node }])
    };
    let judge = |t: &mut Town, what: &str, p: &Part| {
        let before = steps_onto_ground(t, deck);
        let (whole, why, _) = apply(t, p);
        assert!(!whole, "{what}: cut locally ({why:?})");
        assert_ne!(
            before,
            steps_onto_ground(t, deck),
            "{what}: its steps change"
        );
        let d = differences(t, &mut whole_of(t), 300);
        assert!(d.is_empty(), "{what}: the town equals the whole: {d:?}");
    };
    let p = together(&t, [gone(&t, 30), gone(&t, 32), gone(&t, 20)]);
    judge(&mut t, "two walls and the platform removed", &p);
    // The platform placed again (numbered anew), in front of the side that opened, as the wall across from it goes.
    let again = platform(&t, &kind, at(5_500, 6_900), (1000, 600), 400, 40);
    let p = together(&t, [gone(&t, 31), again]);
    judge(&mut t, "a wall removed as the platform is placed", &p);
}

/// #8213: an undo or a redo of a front door is an Unlink or a Link alone. The test world's front doors onto the open
/// ground are tried in turn until one's Unlink is cut locally; it is unlinked, then linked again as it was: each is
/// rebuilt on its own and the town equals a town built whole, in every prepared class.
#[test]
fn a_front_door_unlinked_and_linked_again_alone_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let doors: Vec<Id> = with_front_doors(&t)
        .iter()
        .filter_map(|(b, _)| t.buildings.iter().find(|x| x.thing == *b))
        .flat_map(|x| &x.links)
        .filter(|l| l.kind == Kind::Doorway && l.ends.iter().flatten().any(|e| e.floor == t.ground))
        .map(|l| l.id)
        .collect();
    let unlink = |t: &Town, link: Id| {
        let (_, ends, ..) = t.tree.link(link).expect("a link of the tree");
        part_on(t, ends[0], vec![Change::Unlink { link }])
    };
    let link = *doors
        .iter()
        .find(|&&l| !rebuilt(&t, &unlink(&t, l)).0.whole())
        .expect("a front door whose Unlink alone is cut locally");
    let (ty, ends, owner, audience) = t.tree.link(link).expect("a link of the tree");
    let again = Change::Link {
        link,
        ty: ty.clone(),
        ends,
        owner,
        audience,
    };
    for (what, change) in [
        ("unlinked", Change::Unlink { link }),
        ("linked again", again),
    ] {
        let p = part_on(&t, ends[0], vec![change]);
        let (whole, why, _) = apply(&mut t, &p);
        assert!(!whole, "the front door {what} is cut locally ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 300);
        assert!(
            d.is_empty(),
            "the front door {what}: the town equals the whole: {d:?}"
        );
    }
}

/// #8213: a door standing on the open ground (a thing of its own in a building's front doorway) is what the building's
/// link holds as its door. Placed alone, then removed alone, it is cut locally each time and the building's link holds
/// the door, then none, as a town built whole reads it, in every prepared class.
#[test]
fn a_door_on_the_open_ground_placed_and_removed_alone_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    // A front doorway onto the open ground, where its end on the ground stands, and the building's own door in it, which
    // is taken out first.
    let ground = t.ground;
    let (link, at, own) = t
        .buildings
        .iter()
        .filter(|b| b.thing != ground)
        .flat_map(|b| &b.links)
        .filter(|l| l.kind == Kind::Doorway)
        .find_map(|l| {
            let e = l.ends.iter().flatten().find(|e| e.floor == ground)?;
            Some((l.id, e.middle(), l.door?))
        })
        .expect("a front doorway with a door");
    let p = part_on(&t, own, vec![Change::Remove { node: own }]);
    apply(&mut t, &p);
    let mut t = whole_of(&t);
    let door = new_id(&t, 30);
    let place = Change::Create {
        node: door,
        kind: box_kind(&t),
        pose: on_ground(&t, at),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(crate::ground::scene::F_OPEN_DOOR_LINK, link.to_value())]),
    };
    let placed = part(&t, vec![place]);
    for (what, p, stands) in [("placed", Some(placed), true), ("removed", None, false)] {
        let p = p.unwrap_or_else(|| part_on(&t, door, vec![Change::Remove { node: door }]));
        let (whole, why, _) = apply(&mut t, &p);
        assert!(!whole, "the door {what} is cut locally ({why:?})");
        let mut w = whole_of(&t);
        let held = w.buildings.iter().flat_map(|b| &b.links);
        let held = held.filter(|l| l.id == link).all(|l| l.door.is_some());
        assert_eq!(held, stands, "the door {what}, as a whole build reads it");
        let d = differences(&mut t, &mut w, 300);
        assert!(
            d.is_empty(),
            "the door {what}: the town equals the whole: {d:?}"
        );
    }
}

/// #8213 on Eden: two removals a local cut once left differing from a town built whole. The shop
/// `old-town-south-arcade-1`, whose removal opens a step off its neighbour's floor onto the open ground; and the cabin
/// `lake-cabin-5`, whose removal reshapes the open ground's pieces where its neighbour's step lands, moving that step's
/// end by millimetres though its meets stay. Each is removed from Eden as it is, cut locally, and the town equals a
/// town built whole, in every prepared class. Each is found by its entity in Eden's template, not by a node id: node
/// ids follow the order the facts load in, and the ids first written here named each building's floor on the export.
#[test]
#[ignore = "needs the exported Eden facts file"]
fn eden_buildings_removed_beside_others_equal_the_whole() {
    let path_of = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap_or(path_of.into()))
        .expect("run v2/tools/import-eden/export/export.ts first");
    let nodes = import_eden::load(&text).expect("the world loads").nodes;
    let mut eden = town_of(&text);
    eden.prepare_classes(CLASSES).unwrap();
    let gh = eden.tree.handle(eden.ground).unwrap();
    let kids: Vec<Id> = eden
        .tree
        .children(gh)
        .unwrap()
        .iter()
        .map(|&c| eden.tree.node(c).unwrap().id())
        .collect();
    for (name, entity) in [
        ("old-town-south-arcade-1", "e_47f02c93"),
        ("lake-cabin-5", "e_05e1c5f6"),
    ] {
        let b = *nodes
            .get(entity)
            .unwrap_or_else(|| panic!("Eden's {name} ({entity}) is in the facts"));
        assert!(kids.contains(&b), "Eden's {name} stands on the open ground");
        let mut t = eden.copy().unwrap();
        let p = part_on(&t, b, vec![Change::Remove { node: b }]);
        let (whole, why, ms) = apply(&mut t, &p);
        println!("{name} removed: whole {whole} ({why:?}), rebuilt in {ms:.1} ms");
        assert!(!whole, "{name}'s removal is cut locally ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 300);
        assert!(
            d.is_empty(),
            "{name} removed: the town equals the whole: {d:?}"
        );
    }
}

/// The points a search round `p` asks: `rings` rings `pitch` (µm) apart, laid as [`View::standable_near`] lays them.
fn ringed(p: Vec3, pitch: i64, rings: i64) -> Vec<Vec3> {
    let on = |k: i64| {
        let n = (6_283 * k / 1_000).max(6);
        (0..n).map(move |j| {
            let q = Quat::from_yaw_mdeg(j * 360_000 / n).unwrap();
            let off = q.rotate(Vec3::new(0, 0, k * pitch)).unwrap();
            Vec3::new(p.x + off.x, 0, p.z + off.z)
        })
    };
    (1..=rings).flat_map(on).collect()
}

/// A search round a point for ground to stand on reads the floors that lie near it once, not every floor of the
/// world at every point it tries, and is told the same at each point as when it asked them all. Round every `every`th
/// floor of `t`: at its first standing place, and 3 m off it each way, for a walker on the open ground and one on that
/// floor. How many searches were made, how many floors the most crowded of them read and how many there are, and what
/// the searches took each way, µs.
fn near_floors_answer_as_all(t: &mut Town, every: usize) -> (usize, usize, usize, [u128; 2]) {
    let ground = t.ground;
    let who = Id::new(Scope([0x77; 16]), 1).unwrap();
    let spots = |m: &Map, n: Id| -> Option<(Vec3, Vec3)> {
        let q = (0..m.counts().0 as u32).find(|&q| m.patch_of(q).node == n)?;
        let at = *m.standing(q).first()?;
        let um = |v: [i64; 3]| Vec3::new(v[0] * 1000, v[1] * 1000, v[2] * 1000);
        Some((um(at), um(m.world(q, at))))
    };
    let floors: Vec<Id> = t.surfaces.keys().copied().collect();
    let on: Vec<(Id, Vec3, Vec3)> = (floors.iter().filter(|&&n| n != ground).step_by(every))
        .filter_map(|&n| spots(&t.map, n).map(|(at, w)| (n, at, w)))
        .collect();
    let (_, open) = spots(&t.map, ground).expect("open ground to stand on");
    let place = |t: &Town, n: Id, at: Vec3| {
        let f = Frame {
            node: n,
            slot: None,
        };
        t.surfaces[&n].place(who, f, at, Quat::IDENTITY)
    };
    let walkers = [(ground, open)]
        .into_iter()
        .chain(on.iter().map(|(n, at, _)| (*n, *at)));
    let bodies: Vec<_> = walkers.filter_map(|(n, at)| place(t, n, at).ok()).collect();
    let (all, view) = (t.surfaces.len() - 1, t.view_for(who).unwrap());
    let (mut searches, mut most, mut took) = (0, 0, [0; 2]);
    for (k, (_, _, w)) in on.iter().enumerate() {
        for (dx, dz) in [(0, 0), (3, 0), (-3, 0), (0, 3), (0, -3)] {
            let p = Vec3::new(w.x + dx * M, 0, w.z + dz * M);
            for (pitch, rings) in [(crate::spots::REACH_PITCH, 4), (crate::spots::PITCH, 10)] {
                let asked = ringed(p, pitch, rings);
                for body in [&bodies[0], &bodies[(k + 1) % bodies.len()]] {
                    let at = Instant::now();
                    let whole: Vec<_> = asked.iter().map(|&q| view.level_keyed(body, q)).collect();
                    took[0] += at.elapsed().as_micros();
                    let at = Instant::now();
                    let keyed = view.level_keyed_near(body, p, pitch * rings);
                    let near: Vec<_> = asked.iter().map(|&q| keyed(q)).collect();
                    took[1] += at.elapsed().as_micros();
                    assert_eq!(near, whole, "round {p:?}, {rings} rings {pitch} um apart");
                    searches += 1;
                }
                most = most.max(view.levels().floors_near(p, pitch * rings).len());
            }
        }
    }
    (searches, most, all, took)
}

#[test]
fn a_search_for_ground_reads_the_floors_near_it_and_answers_as_if_it_read_them_all() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (searches, most, all, took) = near_floors_answer_as_all(&mut town_of(&w.text), 1);
    println!("{searches} searches, {most} of {all} floors read at most, {took:?} us");
    assert!(searches >= 50, "{searches} searches");
    assert!(most > 0 && most < all, "{most} of {all} floors read");
}

#[test]
#[ignore = "needs an exported facts file (EDEN_FACTS names another world's)"]
fn a_search_for_ground_in_a_whole_world_reads_the_floors_near_it() {
    let path_of = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap_or(path_of.into()))
        .expect("run v2/tools/import-eden/export/export.ts first");
    let (searches, most, all, took) = near_floors_answer_as_all(&mut town_of(&text), 25);
    let mean = took.map(|t| t as f64 / searches as f64 / 1000.0);
    println!(
        "{searches} searches, {most} of {all} floors read at most: {:.2} ms each reading every floor, {:.3} ms now",
        mean[0], mean[1]
    );
    assert!(most < all, "{most} of {all} floors read");
}

/// S13b review: a wall whose far edge stops short of a square's edge by less than a larger body's clearance changes the
/// next square for that body: each class cuts it again with its own reach and equals its own whole build. The wall
/// stops 1.2 m short (inside a giant's clearance, past a standard body's), and exactly each class's clearance short.
#[test]
fn a_wall_near_a_square_edge_equals_the_whole_in_each_class() {
    let w = testworld::generate(1, 0).expect("the test world");
    let edge = crate::ground::SQUARE * 1000;
    let clearance = |s: Size| (s.radius_mm() + crate::ground::MARGIN + 1) * 1000;
    let gaps = std::iter::once(1_200_000).chain(
        [Size::Standard, Size::Large, Size::Giant]
            .into_iter()
            .map(clearance),
    );
    for gap in gaps {
        let mut t = town_of(&w.text);
        t.prepare_classes(CLASSES).unwrap();
        // The wall is 3 m along x: its far edge `gap` short of x = 16 m, in the middle of the square in z.
        let p = wall_at(&t, Vec3::new(edge - gap - 1_500_000, 0, edge / 2));
        let (whole, why, _) = apply(&mut t, &p);
        assert!(
            !whole,
            "the wall {gap} µm short of the edge is rebuilt locally ({why:?})"
        );
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 300);
        assert!(
            d.is_empty(),
            "a wall {gap} µm short of a square's edge: the town equals the whole: {d:?}"
        );
    }
}

/// #10418: the squares a change cuts again are kept with nobody on them too, for who comes there before it is written: one
/// beside the wall is placed on them as they stand, and one where the wall comes has no place, so nothing is written.
#[test]
fn i10418_who_comes_before_the_write_is_placed_on_the_ground_kept_or_has_no_place() {
    use replica::bodies::{Class, Family, Resource};
    use replica::kinds::sizes::Build;
    let w = testworld::generate(1, 0).expect("the test world");
    let t = town_of(&w.text);
    let (x, z) = clear_row(&t);
    let (r, _) = rebuilt(&t, &wall(&t, (x, z)));
    assert!(!r.whole(), "only its squares are cut again");
    let (kept, nobody) = r.prepare_rebind_surfaces(&[], t.ground).unwrap();
    assert!(nobody.is_empty());
    // The wall's middle is at (x + 2, z + 4) m.
    let stands = |z_m: i64| {
        let (who, at) = (new_id(&t, 11), Vec3::new((x + 2) * M, 0, (z + z_m) * M));
        let frame = on_ground(&t, at).frame;
        let body = t.surfaces[&t.ground]
            .place_built(who, frame, at, Quat::IDENTITY, Build::STANDARD)
            .unwrap();
        let family = Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![Resource {
                name: Name::new("souls:legs").unwrap(),
                class: Class::Locomotion,
                slot: None,
            }],
        };
        let mut c = crate::controller::Controller::new();
        c.add_built(family, body, Build::STANDARD).unwrap();
        let basis = c.build_basis(who).unwrap();
        assert!(r.affects(&basis, t.ground), "on a square cut again");
        basis
    };
    let beside = stands(6);
    let placed = kept.place(std::slice::from_ref(&beside)).unwrap();
    assert!(placed.len() == 1 && placed[0].before == beside);
    assert!(
        kept.place(&[stands(4)]).is_err(),
        "nobody is placed in a wall"
    );
}

/// #10490: a ground whose parts lie far apart is cut only near them, and what comes between them brings squares of its
/// own. A wall 40 km from either part is placed and removed: the squares come and go with it, and the town equals the
/// whole each time, in every prepared class. A wall on the far part is still rebuilt locally.
#[test]
fn i10490_between_parts_far_apart_a_wall_comes_and_goes_as_in_the_whole() {
    let tile = |x: i64| {
        format!(
            r#"{{"tx": {x}, "tz": {x}, "heights": "AAAAAAAAAAAAAAAAAAAAAA==", "classes": "AA=="}}"#
        )
    };
    let text = format!(
        r#"{{"format": "souls/import-eden/1",
          "kinds": [{{"ref": "core-block@1", "hash": "ab", "name": "core:block", "form": "point"}}],
          "things": [{{"id": "e_1", "def": "core-block@1", "ref": "core-block@1", "parent": null,
            "pose": [8000, 0, 8000, 0], "world": [8000, 0, 8000, 0], "scale_ppm": 1000000,
            "solids": [[0, 0, 500, 500, 0, 0, 900, 1, 0]]}}],
          "doors": [], "places": [], "bake": {{}}, "byRef": {{}},
          "ground": {{"tileM": 32, "tiles": [{}, {}]}}}}"#,
        tile(0),
        tile(2_500)
    );
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let squares = |t: &Town| t.basis().open.squares.len();
    let before = squares(&t);
    for (m, local) in [(40_008, false), (80_008, true)] {
        for there in [true, false] {
            let wall = new_id(&t, 10);
            let p = match there {
                true => wall_at(&t, Vec3::new(m * M, 0, m * M)),
                false => part_on(&t, wall, vec![Change::Remove { node: wall }]),
            };
            let (whole, why, _) = apply(&mut t, &p);
            assert_eq!(whole, !local, "at {m} m, there: {there}: {why:?}");
            let mut w = whole_of(&t);
            let d = differences(&mut t, &mut w, 0);
            assert!(d.is_empty(), "at {m} m, there: {there}: {d:?}");
            let beside = t.surfaces[&t.ground].holds([m * M, (m + 4) * M]);
            assert_eq!(beside, there || local, "at {m} m, there: {there}");
        }
        assert_eq!(squares(&t), before, "at {m} m: as before");
    }
}

/// The facts `text` with a deck as Eden's commons deck is exported (#5216): a thing of one floor with no room, 3 m by
/// 2 m from (x, z) m, 0.24 m up (above a step, so a floor of its own and no ground cover).
fn with_deck(text: &str, (x, z): (i64, i64)) -> String {
    with_deck_at(text, (x, z), 240)
}

/// [`with_deck`]'s deck, `y` mm up.
fn with_deck_at(text: &str, (x, z): (i64, i64), y: i64) -> String {
    use replica::rules::json::{Value as Json, parse};
    let (x0, z0, x1, z1) = (x * 1000, z * 1000, x * 1000 + 3000, z * 1000 + 2000);
    let area = format!("[[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]");
    let mut facts = parse(text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(
                parse(&format!(
                    r#"{{"ref": "core-deck@1", "hash": "{}", "name": "core:deck", "form": "area", "layer": "surface",
                        "door": false, "mesh": false, "slots": 0}}"#,
                    replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/core-deck@1"))
                ))
                .unwrap(),
            ),
            ("things", Json::Arr(a)) => a.push(
                parse(&format!(
                    r#"{{"id": "fixture-deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null,
                        "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "a deck",
                        "worldShape": true, "shape": {{"area": {area}}},
                        "floors": [{{"level": 0, "y": {y}, "polygon": {area}, "tag": "deck", "abs": true}}]}}"#
                ))
                .unwrap(),
            ),
            _ => {}
        }
    }
    facts.to_json()
}

/// #5963: a route search breaks ties between ways of one cost by where its portals are, never by their numbers. Each
/// square of the open ground is put back on its route map with the same pieces, as a local rebuild puts back the
/// squares it cuts again, which numbers those pieces and their portals anew. Every route sampled between standing
/// spots, and from each square's middle to each diagonal neighbour's (two ways of one cost, through either square
/// beside them, round the box on their corner), is the same as on the map as built: in a yard of 4 by 4 squares with
/// a box on each inner corner, and in two test worlds, in each class.
#[test]
fn a_map_whose_portals_are_numbered_again_chooses_the_same_routes() {
    // A box 4 m square and 2 m high on each inner corner of the yard's squares: a walk from a square's middle to its
    // diagonal neighbour's goes round it, either way at one cost.
    let boxes: Vec<String> = (-1..=1)
        .flat_map(|i| (-1..=1).map(move |j| (i * 16_000, j * 16_000)))
        .enumerate()
        .map(|(k, (x, z))| {
            format!(
                r#"{{"id": "box_{k}", "def": "core-thing@1", "ref": "core-thing@1", "parent": null,
                    "pose": [{x}, 0, {z}, 0], "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "box {k}",
                    "solids": [[0, 0, 2000, 2000, 0, 0, 2000]]}}"#
            )
        })
        .collect();
    let yard = format!(
        r#"{{"format": "souls/import-eden/1",
  "kinds": [{{"ref": "core-thing@1", "hash": "cc", "name": "core:thing", "form": "point"}}],
  "things": [{}], "doors": [],
  "places": [{{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[-32000, -32000], [32000, -32000], [32000, 32000], [-32000, 32000]]}}],
  "bake": {{"things": 9, "doors": 0, "rooms": 0, "floors": 0, "floor surfaces": 0, "solids": 9, "slots": 0,
           "windows": 0, "doorways": 0}},
  "byRef": {{"core-thing@1": 9}}
}}"#,
        boxes.join(", ")
    );
    let w = testworld::generate(1, 0).expect("the test world");
    // The same answers' world (`tests/same_answers.rs`), whose routes include ways of one cost.
    let w3 = testworld::generate(1, 3).expect("the test world, seed 3");
    for (what, text) in [
        ("the yard of boxes", yard),
        ("the test world", w.text),
        ("the test world, seed 3", w3.text),
    ] {
        let mut t = town_of(&text);
        t.prepare_classes(CLASSES).unwrap();
        let sizes: Vec<Size> = std::iter::once(Size::Standard)
            .chain(t.classes.keys().copied())
            .collect();
        for size in sizes {
            let c = class_of(&mut t, size);
            let (n, differ) = numbered_again(&c);
            assert!(
                differ.is_empty(),
                "{what}, {size:?}: {} of {n} routes differ; the first: {}",
                differ.len(),
                differ[0]
            );
        }
    }
}

/// Routes on class `c`'s map as built and on the same map with every square put back in turn: how many were compared,
/// and where they differ.
fn numbered_again(c: &Class<'_>) -> (usize, Vec<String>) {
    let mut built = c.map.clone();
    let mut again = c.map.clone();
    let link_of = |id: Id| find_link(c.link_at, c.buildings, id).cloned();
    // Column by column from the last: a square put back numbers its portals after those of the squares put back
    // before it, so the portals of two ways round a corner, through the square beside it on x and the one beside it
    // on z, swap their order. Row by row from the last keeps their order as built.
    let mut order: Vec<_> = c.basis.open.squares.iter().collect();
    order.sort_by_key(|((i, j), _)| std::cmp::Reverse((*j, *i)));
    for (sq, pieces) in order {
        // Its wet pieces too, as the map holds them (#5602).
        let wet = (0..built.counts().0 as u32)
            .filter(|&q| built.patch_of(q).square == Some(*sq))
            .filter_map(|q| Some((built.water_of(q)?, built.piece(q).clone())))
            .collect();
        again
            .replace_squares(
                c.ground,
                1,
                vec![(*sq, Ready::of((**pieces).clone(), wet))],
                &link_of,
            )
            .expect("the same pieces put back");
    }
    let mut spots = Vec::new();
    for q in 0..built.counts().0 as u32 {
        let node = built.patch_of(q).node;
        for s in built.standing(q) {
            spots.push((node, Vec3::new(s[0] * 1000, s[1] * 1000, s[2] * 1000)));
        }
    }
    let go = |m: &mut Map, a: (Id, Vec3), b: (Id, Vec3)| {
        let (Some(from), Some(to)) = (m.spot(a.0, a.1), m.spot(b.0, b.1)) else {
            return "no spot".to_owned();
        };
        match m.route(c.tree, from, to, HANDS) {
            Ok(r) => route_key(m, &r),
            Err(e) => format!("{}: {}", e.name, e.detail),
        }
    };
    let mut seed = 0x5_963u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize
    };
    let mut pairs: Vec<((Id, Vec3), (Id, Vec3))> = (0..1_000)
        .map(|_| (spots[next() % spots.len()], spots[next() % spots.len()]))
        .collect();
    let squares = &c.basis.open.squares;
    let middle = |(i, j): (i32, i32)| {
        let sq = crate::ground::SQUARE;
        let at = |k: i32| (i64::from(k) * sq + sq / 2) * 1000;
        (c.ground, Vec3::new(at(i), 0, at(j)))
    };
    for &(i, j) in squares.keys() {
        for d in [(1, 1), (1, -1)] {
            if squares.contains_key(&(i + d.0, j + d.1)) {
                pairs.push((middle((i, j)), middle((i + d.0, j + d.1))));
            }
        }
    }
    let mut differ = Vec::new();
    for &(a, b) in &pairs {
        let (one, two) = (go(&mut built, a, b), go(&mut again, a, b));
        if one != two {
            differ.push(format!("{a:?} to {b:?}: {one} / numbered again {two}"));
        }
    }
    (pairs.len(), differ)
}

/// #10130: a wall put up behind a building cuts the squares under it again, and nothing the building asked of the ground
/// there is answered otherwise, so it is not read again; one before its open side has it read again. The town equals
/// the whole after each.
#[test]
fn a_building_is_read_again_only_where_the_ground_it_asked_of_reads_otherwise() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let at = clear_row(&t);
    let p = building(&t, at);
    apply(&mut t, &p);
    let behind = Vec3::new((at.0 + 8) * M, 0, (at.1 + 7) * M);
    for (before, read) in [(false, 0), (true, 1)] {
        let mut t = t.duplicate();
        let p = if before {
            wall(&t, at)
        } else {
            wall_at(&t, behind)
        };
        let (r, _) = rebuilt(&t, &p);
        assert!(!r.whole() && r.squares() > 0, "cut alone ({:?})", r.why);
        assert_eq!(r.buildings(), read, "the buildings read again");
        t.install(r, &p).unwrap();
        let mut whole = whole_of(&t);
        let d = differences(&mut t, &mut whole, 300);
        assert!(d.is_empty(), "the town equals the whole: {d:?}");
    }
}

/// #5216: a deck's one floor removed (Eden's commons deck, 27 Nov) left a thing with no floor, which no rebuild read
/// alone, so the whole ground was built for it. A whole build lists such a thing as no building: it leaves the town
/// as a removed building does, its squares cut again alone, and the town equals the whole in each class.
#[test]
fn a_deck_whose_one_floor_is_removed_is_cut_alone_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let text = with_deck(&w.text, (x + 4, z + 3));
    let im = import_eden::load(&text).expect("the world loads");
    let (deck, floor) = (im.nodes["fixture-deck"], im.nodes["fixture-deck/floor-0"]);
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    assert!(
        t.surfaces.contains_key(&floor) && t.buildings.iter().any(|b| b.thing == deck),
        "the deck's floor is walked as a floor of its own"
    );
    let squares = t.basis().open.squares.len();
    let p = part_on(&t, floor, vec![Change::Remove { node: floor }]);
    let (r, _) = rebuilt(&t, &p);
    assert!(
        !r.whole() && r.whole_classes().is_empty(),
        "the floor's removal is rebuilt locally, not whole ({:?})",
        r.why
    );
    // The work is the deck's own squares (it lies within one or two, with its clearance), not the world's: the deck
    // read alone, and the gates, as the steps up onto it (#5906) were links the open ground held.
    assert!(
        (1..=4).contains(&r.squares()) && r.squares() < squares && r.buildings() == 2,
        "{} of {squares} squares cut again, {} buildings read",
        r.squares(),
        r.buildings()
    );
    t.install(r, &p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    assert!(
        !t.surfaces.contains_key(&floor) && !t.buildings.iter().any(|b| b.thing == deck),
        "the deck left the town's buildings with its floor"
    );
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
    // The next edit beside it is cut alone too, on what the town now holds.
    let p = wall_at(&t, Vec3::new((x + 9) * M, 0, (z + 4) * M));
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "a wall beside it is rebuilt locally ({why:?})");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "after the wall, the town equals the whole: {d:?}"
    );
}

/// A plaza deck 200 mm up on flat terrain (ground cover) with a stage 400 mm up standing on it: over the terrain, the
/// stage is more than a step up, a floor of its own with its treads, though only 200 mm over the deck's top.
const PLAZA: &str = r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "point"},
            {"ref": "core-stage@1", "hash": "bb", "name": "core:stage", "form": "point"}],
  "things": [
    {"id": "e_plaza", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-plaza",
     "floors": [{"level": 1, "y": 200, "polygon": [[-6000, -5000], [6000, -5000], [6000, 5000], [-6000, 5000]]}]},
    {"id": "e_stage", "def": "core-stage@1", "ref": "core-stage@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-stage",
     "floors": [{"level": 1, "y": 400, "polygon": [[-4000, -3000], [4000, -3000], [4000, 3000], [-4000, 3000]]}]}
  ],
  "doors": [],
  "places": [{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[-18000, -18000], [18000, -18000], [18000, 18000], [-18000, 18000]]}],
  "ground": {"tileM": 20, "tiles": [
    {"tx":-1,"tz":-1,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="},
    {"tx":-1,"tz":0,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="},
    {"tx":0,"tz":-1,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="},
    {"tx":0,"tz":0,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="}]},
  "bake": {"things": 2, "doors": 0, "rooms": 0, "floors": 2, "floor surfaces": 2, "solids": 0, "slots": 0, "windows": 0, "doorways": 0, "stairs:stairs": 0},
  "byRef": {"core-deck@1": 1, "core-stage@1": 1}
}"#;

/// #5906: the index of the open ground's children reads the terrain alone, as the whole build does, so a stage on a
/// plaza deck (ground cover) removed and placed again by a creator is still judged against the terrain: a floor of its
/// own 400 mm up, not cover 200 mm over the deck's top. The town equals the whole in each class.
#[test]
fn a_stage_on_a_plaza_deck_placed_again_is_judged_on_the_terrain_and_equals_the_whole() {
    let stage = import_eden::load(PLAZA).unwrap().nodes["e_stage"];
    let mut t = town_of(PLAZA);
    t.prepare_classes(CLASSES).unwrap();
    let raised = |t: &Town| t.buildings.iter().any(|b| b.thing == stage);
    assert!(raised(&t), "the stage is a floor of its own");
    let again = placed_again(&t, stage);
    let p = part_on(&t, stage, vec![Change::Remove { node: stage }]);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the removal is rebuilt locally ({why:?})");
    let p = part(&t, again);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(
        !whole,
        "the stage placed again is rebuilt locally ({why:?})"
    );
    assert!(raised(&t), "the stage placed again is a floor of its own");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
}

/// A creator's new platform: a thing of `kind` with one floor of no room, `half` (x, z) mm each side of `at` (µm, on
/// the open ground), its top `y` mm up; its nodes numbered from `n`.
fn platform(t: &Town, kind: &Name, at: Vec3, half: (i64, i64), y: i64, n: u64) -> Part {
    let (_, fk, _) = building_kinds(t);
    let (b, f) = (new_id(t, n), new_id(t, n + 1));
    part(
        t,
        vec![
            Change::Create {
                node: b,
                kind: kind.clone(),
                pose: on_ground(t, at),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            },
            Change::Create {
                node: f,
                kind: fk,
                pose: under(b),
                audience: Audience::Everyone,
                fields: BTreeMap::from([
                    (F_LEVEL, int(0)),
                    (
                        F_SURFACES,
                        Value::Array(vec![Value::Array(vec![
                            int(y),
                            polygon(-half.0, half.0, -half.1, half.1),
                        ])]),
                    ),
                ]),
            },
        ],
    )
}

/// The treads of floor `floor` (its surfaces below its top `y`, µm), in its thing's frame.
fn treads(t: &Town, floor: Id, y: i64) -> Vec<Vec<[i64; 2]>> {
    crate::ground::scene::Scene::of(&t.tree, floor)
        .expect("the floor's scene")
        .surfaces
        .into_iter()
        .filter(|s| s.y < y)
        .map(|s| s.ring)
        .collect()
}

/// #5906 review: a platform's treads keep clear of the things about it. A second platform set half a metre from a
/// 400 mm one takes away the tread along the edge they face (it would lie under its deck); the edit is cut alone,
/// the first platform read again with it, and the town equals the whole.
#[test]
fn a_platform_set_half_a_metre_from_another_cuts_its_treads_back_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let (x0, z0) = ((x + 4) * 1000, (z + 3) * 1000);
    let text = with_deck_at(&w.text, (x + 4, z + 3), 400);
    let im = import_eden::load(&text).expect("the world loads");
    let (deck, floor) = (im.nodes["fixture-deck"], im.nodes["fixture-deck/floor-0"]);
    // The standard class alone: a giant does not fit on a 3 m by 2 m deck, and a floor with no room for the body is
    // read whole.
    let mut t = town_of(&text);
    let east = |t: &Town| {
        treads(t, floor, 400_000)
            .iter()
            .flatten()
            .map(|p| p[0])
            .max()
            .unwrap()
    };
    assert_eq!(
        east(&t),
        (x0 + 3000 + 1020) * 1000,
        "a tread along its east edge"
    );
    let kind = t
        .tree
        .node(t.tree.handle(deck).unwrap())
        .unwrap()
        .kind()
        .clone();
    // 0.5 m east of it, the same size and height.
    let at = Vec3::new((x0 + 3000 + 500 + 1500) * 1000, 0, (z0 + 1000) * 1000);
    let p = platform(&t, &kind, at, (1500, 1000), 400, 20);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the platform is rebuilt locally ({why:?})");
    assert_eq!(
        east(&t),
        (x0 + 3000) * 1000,
        "no tread along its east edge, which would lie under the other's deck"
    );
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
}

/// #11070: land dug under one end of a floor that the world laid along a line, and brought back: the floor stays one of
/// its own along its whole length, the hollow's bottom is walked under it, and the town equals the whole each time.
#[test]
fn land_dug_under_one_end_of_a_floor_laid_along_a_line_equals_the_whole() {
    use crate::ground::scene::F_TILES;
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let mut t = town_of(&with_terrain(&w.text, &|_, _| 0));
    let (bk, fk, _) = building_kinds(&t);
    let (b, f) = (new_id(&t, 20), new_id(&t, 21));
    // 22 planks of a metre, 2 m wide, 120 mm over the ground.
    let plank = |k: i64| {
        let ring = polygon(k * 1000, (k + 1) * 1000, -1000, 1000);
        Value::Array(vec![int(120), ring])
    };
    let laid = vec![
        Change::Create {
            node: b,
            kind: bk,
            pose: on_ground(&t, Vec3::new((x + 2) * M, 0, (z + 4) * M)),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        },
        Change::Create {
            node: f,
            kind: fk,
            pose: under(b),
            audience: Audience::Everyone,
            fields: BTreeMap::from([
                (F_LEVEL, int(0)),
                (F_SURFACES, Value::Array((0..22).map(plank).collect())),
                (crate::decks::F_LAID, int(1)),
            ]),
        },
    ];
    let (side, rows) = tile_rows(&t);
    let hollow = |px: i64, pz: i64| {
        let there = ((x + 17) * 1000..=(x + 21) * 1000).contains(&px)
            && ((z + 1) * 1000..=(z + 7) * 1000).contains(&pz);
        if there { -3_000 } else { 0 }
    };
    let (dug, _) = bumped(side, &rows, &hollow);
    let tiles = |to: Value| Change::Set {
        node: t.ground,
        field: F_TILES,
        to,
        by: None,
    };
    let edits = [
        (laid, false),
        (vec![tiles(dug)], true),
        (vec![tiles(Value::Array(rows))], false),
    ];
    for (changes, free) in edits {
        let p = part(&t, changes);
        let (whole, why, _) = apply(&mut t, &p);
        assert!(!whole, "rebuilt locally ({why:?})");
        assert!(t.surfaces.contains_key(&f), "a floor of its own");
        let frame = Frame {
            node: t.ground,
            slot: None,
        };
        let who = Id::new(Scope([0x77; 16]), 1).unwrap();
        let under = Vec3::new((x + 19) * M, 0, (z + 4) * M);
        let stood = t.surfaces[&t.ground].place(who, frame, under, Quat::IDENTITY);
        assert_eq!(stood.is_ok(), free, "on the ground under it: {stood:?}");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 300);
        assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
    }
}

/// Whether the standard body comes from `a` to `b` on the open ground, both mm.
fn comes(t: &mut Town, a: [i64; 2], b: [i64; 2]) -> bool {
    let c = class_of(t, Size::Standard);
    let at = |[x, z]: [i64; 2]| Vec3::new(x * 1000, 0, z * 1000);
    let (from, to) = (c.map.spot(c.ground, at(a)), c.map.spot(c.ground, at(b)));
    match (from, to) {
        (Some(from), Some(to)) => c.map.route(c.tree, from, to, HANDS).is_ok(),
        _ => false,
    }
}

/// #11141: the boxes the world laid along a thing's line (a hedge in a ring) lie in the ground's frame, wherever the
/// thing's own place is. Laid, given an opening, shut, moved by its own place and taken away: each time the town equals
/// the whole, in every prepared class, and one comes to the ring's middle only through the opening.
#[test]
fn boxes_laid_along_a_line_cut_opened_shut_and_taken_away_equal_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let [x0, x1, z0, z1] = [x + 3, x + 9, z + 1, z + 7].map(|v| v * 1000);
    let (mx, mz) = ((x0 + x1) / 2, (z0 + z1) / 2);
    let hedge = new_id(&t, 40);
    let side = |x, z, half, yaw| row(&[x, z, half, 400, yaw, -300, 1200]);
    let ring = |open: bool| {
        let mut rows = vec![
            side(mx, z0, 3000, 0),
            side(mx, z1, 3000, 0),
            side(x0, mz, 3000, 90_000),
        ];
        match open {
            true => rows.extend([z0 + 1000, z1 - 1000].map(|z| side(x1, z, 1000, 90_000))),
            false => rows.push(side(x1, mz, 3000, 90_000)),
        }
        Value::Array(rows)
    };
    let line = [[x0, z0], [x1, z0], [x1, z1], [x0, z1], [x0, z0]].map(|p| row(&p));
    let place = |dx: i64| on_ground(&t, Vec3::new((x + dx) * M, 0, (z + 4) * M));
    let set = |to: Value| Change::Set {
        node: hedge,
        field: F_SOLIDS,
        to,
        by: None,
    };
    let laid = Change::Create {
        node: hedge,
        kind: box_kind(&t),
        pose: place(6),
        audience: Audience::Everyone,
        fields: BTreeMap::from([
            (crate::ground::scene::F_LINE, Value::Array(line.to_vec())),
            (F_LINE_WIDTH, int(1000)),
            (F_SOLIDS, ring(false)),
            (crate::decks::F_LAID, int(1)),
        ]),
    };
    let moved = Change::Reparent {
        node: hedge,
        from: Frame {
            node: t.ground,
            slot: None,
        },
        pose: place(20),
    };
    let edits = [
        (laid, false),
        (set(ring(true)), true),
        (set(ring(false)), false),
        (moved, false),
        (Change::Remove { node: hedge }, true),
    ];
    for (k, (change, open)) in edits.into_iter().enumerate() {
        let on = if k == 0 { t.ground } else { hedge };
        let p = part_on(&t, on, vec![change]);
        let (whole, why, _) = apply(&mut t, &p);
        assert!(!whole, "edit {k} is cut alone ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 300);
        assert!(
            d.is_empty(),
            "edit {k}: the local rebuild equals the whole: {d:?}"
        );
        let out = comes(&mut t, [mx, mz], [x1 + 3000, mz]);
        assert_eq!(out, open, "edit {k}: a way out of the ring");
    }
}

/// `text` with one more open place, an area like the test world's square over `[x0, z0, x1, z1]`, mm: open ground
/// cut with the rest.
fn with_yard(text: &str, [x0, z0, x1, z1]: [i64; 4]) -> String {
    use replica::rules::json::{Value as Json, parse};
    let area = format!("[[{x0}, {z0}], [{x1}, {z0}], [{x1}, {z1}], [{x0}, {z1}]]");
    let mut facts = parse(text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        if let ("places", Json::Arr(a)) = (k.as_str(), v) {
            a.push(
                parse(&format!(
                    r#"{{"id": "fixture.yard", "of": "area", "kind": "square", "name": "a yard",
                        "polygon": {area}}}"#
                ))
                .unwrap(),
            );
        }
    }
    facts.to_json()
}

/// The test world with a deck in its clear row (for its kind, a thing that holds a floor), open ground between the
/// square and the hall ([`with_yard`]: the hall's doors lie past the square's edge, where nothing was cut), a front
/// door, and a creator's 2 m square platform 400 mm up beside it (square to the world's axes, the door perhaps not):
/// its middle 1.5 m out from the wall and 1.5 m past the doorway's side, on clear ground that was cut, so it is cut
/// alone. `None` when the world has no such door.
fn beside_a_door() -> Option<(Town, crate::ground::scene::Doorway, [i64; 2], Part)> {
    use crate::ground::scene::Scene;
    let w = testworld::generate(1, 0).ok()?;
    let (x, z) = clear_row(&town_of(&w.text));
    let text = with_yard(&w.text, [-32_000, 24_000, 32_000, 96_000]);
    let text = with_deck_at(&text, (x + 4, z + 3), 400);
    let deck = import_eden::load(&text).ok()?.nodes["fixture-deck"];
    let t = town_of(&text);
    let gh = t.tree.handle(t.ground)?;
    let surface = &t.surfaces[&t.ground];
    let frame = Frame {
        node: t.ground,
        slot: None,
    };
    let who = Id::new(Scope([0x77; 16]), 1).unwrap();
    let clear = |p: [i64; 2]| {
        surface
            .place(who, frame, Vec3::new(p[0], 0, p[1]), Quat::IDENTITY)
            .is_ok()
    };
    let kind = t.tree.node(t.tree.handle(deck)?)?.kind().clone();
    let doors = Scene::ground_doorways(&t.tree, gh).ok()?;
    for d in doors {
        for (out, side) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let ac = [d.across[0] * out, d.across[1] * out];
            let u = side * (d.width / 2 + 1_500_000);
            let v = 1_500_000;
            let mid = [
                d.at[0] + (d.along[0] * u + ac[0] * v) / 1_000_000,
                d.at[1] + (d.along[1] * u + ac[1] * v) / 1_000_000,
            ];
            let h = 1_000_000;
            let corners = [
                [mid[0] - h, mid[1] - h],
                [mid[0] + h, mid[1] - h],
                [mid[0] - h, mid[1] + h],
                [mid[0] + h, mid[1] + h],
                mid,
            ];
            if !corners.iter().all(|&c| clear(c)) {
                continue;
            }
            let p = platform(
                &t,
                &kind,
                Vec3::new(mid[0], 0, mid[1]),
                (1000, 1000),
                400,
                20,
            );
            if !rebuilt(&t, &p).0.whole() {
                return Some((t, d, mid, p));
            }
        }
    }
    None
}

/// #5906 review: no tread lies on the landing before a building's door (its width, a tread's depth each side). A
/// 400 mm platform set beside a front door ([`beside_a_door`]) has its tread there cut back; it is cut alone, and the
/// town equals the whole.
#[test]
fn a_platform_beside_a_door_keeps_its_treads_off_the_landing_and_equals_the_whole() {
    const D: i64 = 1_020_000;
    let (mut t, door, at, p) =
        beside_a_door().expect("a front door with clear ground beside it, cut alone");
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the platform is rebuilt locally ({why:?})");
    let floor = new_id(&t, 21);
    let rings = treads(&t, floor, 400_000);
    assert!(!rings.is_empty(), "the platform has treads");
    // Each tread, in the doorway's terms: along its wall from its middle, and out through it.
    let w2 = door.width / 2;
    for r in &rings {
        let (u, v): (Vec<i64>, Vec<i64>) = r
            .iter()
            .map(|p| {
                let (dx, dz) = (
                    i128::from(p[0] + at[0] - door.at[0]),
                    i128::from(p[1] + at[1] - door.at[1]),
                );
                let f = |a: [i64; 2]| {
                    ((i128::from(a[0]) * dx + i128::from(a[1]) * dz) / 1_000_000) as i64
                };
                (f(door.along), f(door.across))
            })
            .unzip();
        let (u0, u1) = (*u.iter().min().unwrap(), *u.iter().max().unwrap());
        let (v0, v1) = (*v.iter().min().unwrap(), *v.iter().max().unwrap());
        // To the millimetre a tread's corners are rounded to.
        let mm = 1000;
        assert!(
            u0 >= w2 - mm || u1 <= -w2 + mm || v0 >= D - mm || v1 <= -D + mm,
            "a tread on the door's landing: along {u0}..{u1}, out {v0}..{v1} µm (the landing {w2} and {D})"
        );
    }
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
}

/// #5216: two changes far apart in one part (a creator's batch) are each cut about themselves, and the squares
/// between them are left as they are: the work is the changes', not the box that holds them both. The town equals
/// the whole in each class.
#[test]
fn two_walls_far_apart_in_one_part_cut_only_their_own_squares_and_equal_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    // The clear row is 50 m long: one wall near each end, 44 m apart (more than two squares of 16 m).
    let (a, b) = (
        Vec3::new((x + 3) * M, 0, (z + 4) * M),
        Vec3::new((x + 47) * M, 0, (z + 4) * M),
    );
    let both = |t: &Town| {
        let (Changes::Changes(one), Changes::Changes(two)) = (
            wall_at(t, a).effects[0].body.clone(),
            wall_at(t, b).effects[0].body.clone(),
        ) else {
            panic!("a wall is one effect of changes")
        };
        let mut changes: Vec<Change> = one.into_iter().map(|c| c.change).collect();
        for c in two {
            let Change::Create {
                kind,
                pose,
                audience,
                fields,
                ..
            } = c.change
            else {
                panic!("a wall is created")
            };
            changes.push(Change::Create {
                node: new_id(t, 11),
                kind,
                pose,
                audience,
                fields,
            });
        }
        part(t, changes)
    };
    // What each wall cuts again alone, on the same town.
    let alone: BTreeSet<(i32, i32)> = [a, b]
        .into_iter()
        .flat_map(|at| rebuilt(&t, &wall_at(&t, at)).0.cut_squares())
        .collect();
    let p = both(&t);
    let (r, _) = rebuilt(&t, &p);
    assert!(
        !r.whole() && r.whole_classes().is_empty(),
        "two walls are rebuilt locally ({:?})",
        r.why
    );
    let cut: BTreeSet<(i32, i32)> = r.cut_squares().into_iter().collect();
    assert_eq!(
        cut, alone,
        "the two walls together cut again what each cuts alone, and nothing between them"
    );
    let span = |f: fn(&(i32, i32)) -> i32| {
        let v: Vec<i32> = cut.iter().map(f).collect();
        (v.iter().max().unwrap() - v.iter().min().unwrap() + 1) as usize
    };
    assert!(
        cut.len() < span(|s| s.0) * span(|s| s.1),
        "fewer squares than the box that holds both walls: {cut:?}"
    );
    t.install(r, &p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
}

/// #8150 on Eden: eight of Eden's buildings with front doors, each taken away and placed again as new with its
/// doorways onto the open ground (a creator's cottage is placed so). Each placing is cut locally, and the town it
/// leaves equals a town built whole.
#[test]
#[ignore = "needs the exported Eden facts file"]
fn eden_buildings_with_front_doors_placed_new_equal_the_whole() {
    let path_of = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap_or(path_of.into()))
        .expect("run v2/tools/import-eden/export/export.ts first");
    let mut t = town_of(&text);
    let doors = with_front_doors(&t);
    let mut placed = 0;
    for &(b, _) in doors.iter().step_by((doors.len() / 8).max(1)).take(8) {
        let again = placed_again(&t, b);
        let p = part_on(&t, b, vec![Change::Remove { node: b }]);
        apply(&mut t, &p);
        // The placing alone is judged: it starts from the town built whole without the building.
        t = whole_of(&t);
        let p = part(&t, again);
        let (whole, why, ms) = apply(&mut t, &p);
        let b = replica::world_model::show(b);
        println!("{b} placed new: whole {whole} ({why:?}), rebuilt in {ms:.1} ms");
        assert!(!whole, "{b} placed new is cut locally ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 300);
        assert!(
            d.is_empty(),
            "{b} placed new: the town equals the whole: {d:?}"
        );
        placed += 1;
    }
    assert_eq!(placed, 8, "eight buildings with front doors placed new");
}

/// `things`, children of the open ground, placed again as they stand now after they are removed, each link among
/// them or to what stays made once ([`placed_again`]).
fn all_placed_again(t: &Town, things: &[Id]) -> Vec<Change> {
    let mut linked = BTreeSet::new();
    let (mut nodes, mut links) = (Vec::new(), Vec::new());
    for c in things.iter().flat_map(|&b| placed_again(t, b)) {
        match c {
            Change::Link { link, .. } if linked.insert(link) => links.push(c),
            Change::Link { .. } => {}
            c => nodes.push(c),
        }
    }
    nodes.extend(links);
    nodes
}

/// Bodies on `t`'s ground and floors: some spread over all of them, some that stand nearest to `by`.
fn standing_about(t: &Town, by: &[Vec3]) -> Vec<crate::edit::safety::Who> {
    let mut spots = Vec::new();
    for q in (0..t.map.counts().0 as u32).filter(|&q| t.map.water_of(q).is_none()) {
        let node = t.map.patch_of(q).node;
        spots.extend(t.map.standing(q).into_iter().map(|s| (node, s)));
    }
    let near = by.iter().filter_map(|p| {
        let off = |s: &[i64; 3]| (s[0] - p.x / 1000).pow(2) + (s[2] - p.z / 1000).pow(2);
        let on = spots.iter().filter(|(n, _)| *n == t.ground);
        on.min_by_key(|(_, s)| off(s)).copied()
    });
    let step = spots.len().div_ceil(60).max(1);
    let all: Vec<_> = near.chain(spots.iter().copied().step_by(step)).collect();
    let id = |n: usize| Id::new(Scope([0x33; 16]), 1 + n as u64).unwrap();
    let who = |(k, (node, s)): (usize, (Id, [i64; 3]))| crate::edit::safety::Who {
        soul: id(2 * k),
        body: id(2 * k + 1),
        pose: Pose {
            frame: Frame { node, slot: None },
            position: Vec3::new(s[0] * 1000, s[1] * 1000, s[2] * 1000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: node,
                height: 0,
            },
        },
        has: (k as u8) & crate::routes::ALL,
        crossing: None,
        rise: None,
        held_at: None,
    };
    all.into_iter().enumerate().map(who).collect()
}

/// Bodies 1.8, 2 and 3 m tall on `t` where each of `who` stands and there is room, and whether the edit `r` lets each
/// stand on as it is: one it doesn't touch stands on unasked, any other is placed again as the edit's commit places it.
fn stand_on(
    t: &Town,
    r: &Rebuilt,
    who: &[crate::edit::safety::Who],
) -> Vec<(crate::mover::Body, bool)> {
    use replica::kinds::sizes::Build;
    let mut out = Vec::new();
    for (w, height_mm) in who
        .iter()
        .flat_map(|w| [1_800, 2_000, 3_000].map(|h| (w, h)))
    {
        let build = Build {
            height_mm,
            ..Build::STANDARD
        };
        let (at, frame) = (w.pose.position, w.pose.frame);
        let on = &t.surfaces[&frame.node];
        let Ok(b) = on.place_built(w.body, frame, at, Quat::IDENTITY, build) else {
            continue;
        };
        let family = replica::bodies::Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: Vec::new(),
        };
        let mut ctl = crate::controller::Controller::new();
        ctl.add_built(family, b, build).unwrap();
        let basis = ctl.build_basis(b.id).unwrap();
        let stays = !r.affects(&basis, t.ground) || r.prepare_rebinds(&[basis], t.ground).is_ok();
        out.push((b, stays));
    }
    out
}

/// What came of an edit put on a town by [`judged_and_put_on`].
struct Judged {
    /// What differs from a ground built whole.
    wrong: Vec<String>,
    /// Whether every body size's ground was cut alone.
    local: bool,
    /// How many bodies the edit is refused for.
    refused: usize,
    said: String,
}

/// The edit `p` checked on `t`'s kept ground and put on it. What it stands through and the slots it fills are those
/// found with every thing read again; the guard judges bodies all over and by `at` as one on the ground built whole
/// does, in every size of `classes` and the standard one, and the commit lets those stand on who stand the same on that
/// ground ([`stand_on`]); then the town equals one built whole from the same tree.
fn judged_and_put_on(
    t: &mut Town,
    p: &Part,
    at: &[Vec3],
    classes: &[Size],
    routes: usize,
) -> Judged {
    use crate::edit::safety::{Known, filled_both, guard_for, guard_kept_classes, overlaps_read};
    let who = standing_about(t, at);
    let header = t.doors.header.clone();
    let mut wrong = Vec::new();
    let through = |skip| overlaps_read(&t.tree, &header, t.ground, p, (skip, false));
    if through(true) != through(false) {
        wrong.push("stands through otherwise".to_string());
    }
    let (part_of_it, all_of_it, _) = filled_both(&t.tree, &header, t.ground, p).expect("the slots");
    if part_of_it != all_of_it {
        wrong.push(format!("fills {part_of_it:?}, not {all_of_it:?}"));
    }
    let t0 = Instant::now();
    let (standard, mut kept, r) =
        guard_kept_classes(&t.tree, &header, p, &Known::of(t), classes.iter().copied())
            .expect("the guard");
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let cut = format!("{} squares, {} buildings", r.squares(), r.buildings());
    kept.insert(Size::Standard, standard);
    let mut unsafe_ = 0;
    // What the guard finds somebody unsafe on: the edit is refused, so nobody there is placed again.
    let mut refused = BTreeSet::new();
    for (&size, guard) in &kept {
        let whole = guard_for(&t.tree, &header, Some(t.ground), p, size);
        let v = guard.judge(&who);
        unsafe_ += v.len();
        refused.extend(v.iter().map(|u| u.node));
        if v != whole.expect("the whole guard").judge(&who) {
            wrong.push(format!("{size:?}: judged otherwise"));
        }
    }
    let why = r.why;
    let local = !r.whole() && r.whole_classes().is_empty();
    let stand = stand_on(t, &r, &who);
    t.install(r, p).expect("the ground is installed");
    let mut anew = whole_of(t);
    for (b, stays) in &stand {
        let on = b.pose.frame.node;
        if !t.surfaces.contains_key(&on) && refused.contains(&on) {
            continue;
        }
        // At their very place, on a floor at most a step higher or lower than theirs was (#11410).
        let same = |mut now: Pose| {
            let off = now.position.y - b.pose.position.y;
            now.position.y = b.pose.position.y;
            now == b.pose && crate::mover::within_a_step(off)
        };
        if *stays != anew.relocate(b).is_ok_and(|now| same(now.pose)) {
            let (at, tall) = (b.pose.position, b.height_mm);
            wrong.push(format!("{tall} mm at {at:?} stays {stays}"));
        }
    }
    let d = differences(t, &mut anew, routes);
    let said = format!(
        "{ms:.0} ms, {cut}, whole: {why:?}, {unsafe_} of {} unsafe, {} of {} can't stand on",
        who.len() * kept.len(),
        stand.iter().filter(|(_, stays)| !stays).count(),
        stand.len(),
    );
    wrong.extend(d);
    Judged {
        wrong,
        local,
        refused: unsafe_,
        said,
    }
}

/// #10130: many things of the world `text` in one edit, of every sort that stands on its open ground (buildings, roads,
/// fences, small things), all over it or about one place: taken away, then brought back, `rounds` times with `sizes`
/// things in turn. Before each the edit's guard, on the ground it kept, judges who stands about them as one on the
/// ground built whole does, and the commit lets those stand on who stand the same on that ground ([`stand_on`]); after
/// each the town equals one built whole from the same tree, in every body size. Gives what differs. No count of things
/// or buildings builds an edit's ground whole.
fn groups_away_and_back(
    (world, text): (&str, &str),
    (rounds, seed): (usize, u64),
    sizes: &[usize],
) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut t = town_of(text);
    let classes = [Size::Small, Size::Medium, Size::Large, Size::Giant];
    t.prepare_classes(classes).unwrap();
    let mut state = 0x10_130 ^ seed;
    let mut next = move |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n.max(1)
    };
    let mut local = 0;
    for round in 0..rounds {
        // What holds a water or says where a place lies is left: a change of those builds the whole ground.
        let gh = t.tree.handle(t.ground).unwrap();
        let terrain = t.basis.open.terrain.clone();
        let mut all: Vec<(Id, Vec3)> = Vec::new();
        for &c in t.tree.children(gh).unwrap() {
            let n = t.tree.node(c).unwrap();
            let scene = crate::ground::Scene::of_child(&t.tree, gh, c, terrain.as_deref());
            let plain = scene.is_ok_and(|s| s.waters.is_empty() && s.areas.is_empty());
            if let Some(p) = n.place().filter(|_| plain && n.slot().is_none()) {
                all.push((n.id(), p.position));
            }
        }
        // Most of a small world lies at its ground's edge, where an edit builds it whole: every other round none of that.
        if round % 2 == 1 && all.len() < 100 {
            all.retain(|&(node, _)| {
                let p = part_on(&t, node, vec![Change::Remove { node }]);
                !rebuilt(&t, &p).0.whole()
            });
        }
        let many = sizes[round % sizes.len()].min(all.len() / 2);
        let about = all[next(all.len())].1;
        let spread = next(2) == 0;
        let mut pick: BTreeMap<Id, Vec3> = BTreeMap::new();
        if spread {
            while pick.len() < many {
                pick.extend([all[next(all.len())]]);
            }
        } else {
            let off =
                |p: &Vec3| i128::from(p.x - about.x).pow(2) + i128::from(p.z - about.z).pow(2);
            all.sort_by_key(|(id, p)| (off(p), *id));
            pick.extend(all.iter().take(many).copied());
        }
        let (pick, at): (Vec<Id>, Vec<Vec3>) = pick.into_iter().unzip();
        let again = all_placed_again(&t, &pick);
        let gone = |&node: &Id| part_on(&t, node, vec![Change::Remove { node }]);
        let gone = together(&t, pick.iter().map(gone));
        for (what, p) in [("taken away", Some(gone)), ("brought back", None)] {
            let p = p.unwrap_or_else(|| part(&t, again.clone()));
            let j = judged_and_put_on(&mut t, &p, &at[..at.len().min(40)], &classes, 60);
            local += usize::from(j.local);
            println!(
                "{world} {round}: {many} {} {what} in {}, {} differences",
                if spread {
                    "all over"
                } else {
                    "about one place"
                },
                j.said,
                j.wrong.len()
            );
            let said = |d: String| format!("{world} {round} {what}: {d:.300}");
            wrong.extend(j.wrong.into_iter().take(3).map(said));
        }
    }
    assert!(local > 0, "{world}: some are cut locally");
    wrong
}

/// One thing of [`random_edits_of_many_things`]: where it stands, how it is turned (millidegrees), and its shape.
#[derive(Clone, Debug)]
struct Stands {
    at: Vec3,
    yaw: i64,
    shape: Shape,
}

#[derive(Clone, Debug)]
enum Shape {
    /// Its boxes, each `[cx, cz, hx, hz, yaw, y0, y1]` (mm).
    Boxes(Vec<[i64; 7]>),
    /// A floor of these half sides at this height (mm), with a room on it or without.
    Floor((i64, i64), i64, bool),
}

/// #10130: random edits in a row, each of up to a dozen things at once: small things, walls, gates, roofs hung low and
/// high, and floors that join a neighbour's, set down anywhere, beside another of them or beside what the world has
/// there, moved, turned and taken away, with some of the world's own things taken away and brought back beside them, and
/// some of the edits taken back. Each is judged and put on as on a ground built whole ([`judged_and_put_on`]).
/// With `land`, every other edit also raises or digs land, some of the world's own things (roads, buildings with their
/// front doors) are moved and turned in it, and roads are among what is set down.
/// `RANDOM_EDITS` and `RANDOM_SEED` make a longer run of it.
fn random_edits_of_many_things(seed: u64, edits: u64, land: bool) {
    let w = testworld::generate(1, 0).expect("the test world");
    let text = with_terrain(&w.text, &|x, z| 15 * ((x + 2 * z).rem_euclid(5) - 2));
    random_edits_in(&text, (seed, edits), land);
}

/// What the things on the open ground of a whole world are beside each other for: a few of each sort, drawn by `draw`,
/// each with a place of it (a corner of a road or a shore, where it stands else): rooms, roads, waters, small things.
fn some_of_each_sort(t: &Town, draw: &mut dyn FnMut(i64) -> i64) -> Vec<(Id, Vec3)> {
    const OF_EACH: usize = 9;
    let gh = t.tree.handle(t.ground).unwrap();
    let terrain = t.basis.open.terrain.clone();
    // Each thing with the corners it has (µm).
    type Cornered = (Id, Vec<[i64; 2]>);
    let mut sorts: BTreeMap<&str, Vec<Cornered>> = BTreeMap::new();
    for &c in t.tree.children(gh).unwrap() {
        let n = t.tree.node(c).unwrap();
        let Ok(s) = crate::ground::Scene::of_child(&t.tree, gh, c, terrain.as_deref()) else {
            continue;
        };
        let rings = |all: &[crate::ground::scene::Surface]| -> Vec<[i64; 2]> {
            all.iter().flat_map(|s| s.ring.clone()).collect()
        };
        let place = n.place().map(|p| [p.position.x, p.position.z]);
        let (sort, at) = if let Some(w) = s.waters.first() {
            ("water", [w.ring.clone(), w.line.clone()].concat())
        } else if !s.areas.is_empty() {
            continue;
        } else if !s.footprints.is_empty() {
            ("rooms", place.into_iter().collect())
        } else if !s.covers.is_empty() {
            ("road", rings(&s.covers))
        } else if !s.solids.is_empty() {
            ("thing", place.into_iter().collect())
        } else {
            continue;
        };
        if !at.is_empty() {
            sorts.entry(sort).or_default().push((n.id(), at));
        }
    }
    let mut some = Vec::new();
    for (sort, mut all) in sorts {
        let of = all.len();
        for _ in 0..OF_EACH.min(of) {
            let (id, at) = all.swap_remove(draw(all.len() as i64) as usize);
            let [x, z] = at[draw(at.len() as i64) as usize];
            some.push((id, Vec3::new(x, 0, z)));
        }
        println!("{sort}: {} of {of}", OF_EACH.min(of));
    }
    some
}

/// A box that comes and goes on a floor.
struct Boxed {
    floor: Id,
    /// Where on the floor (mm, in its frame), and where the floor's thing stands on the open ground.
    on: [i64; 3],
    at: Vec3,
    there: bool,
}

/// [`random_edits_of_many_things`] in the world `text`. In a whole one, with hundreds of things on its ground, they
/// stand beside a few of each sort of them ([`some_of_each_sort`]), which come and go too, and boxes come and go in rooms.
fn random_edits_in(text: &str, (seed, edits): (u64, u64), land: bool) {
    const THINGS: usize = 24;
    let number = |name: &str, or: u64| {
        let v = std::env::var(name).ok();
        v.map_or(or, |v| v.parse().expect("a number"))
    };
    let edits = number("RANDOM_EDITS", edits);
    let mut seed = number("RANDOM_SEED", seed);
    let mut draw = move |n: i64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as i64).rem_euclid(n)
    };
    let mut t = town_of(text);
    let classes = [Size::Small, Size::Medium, Size::Large, Size::Giant];
    t.prepare_classes(classes).unwrap();
    let row0 = clear_row(&t);
    let p = building(&t, row0);
    apply(&mut t, &p);
    // What an edit is cut alone beside: the world's own things off its ground's edge, and the building.
    let gh = t.tree.handle(t.ground).unwrap();
    let mut beside: Vec<Vec3> = Vec::new();
    // Those of them that go alone and come back, each with what brings it back, and whether it is away.
    let mut own: Vec<(Id, Vec3, Vec<Change>, bool)> = Vec::new();
    let kids = t.tree.children(gh).unwrap();
    let whole_world = kids.len() > 200;
    let some: Vec<(Id, Vec3)> = match whole_world {
        true => some_of_each_sort(&t, &mut draw),
        false => (kids.iter().map(|&c| t.tree.node(c).unwrap()))
            .filter_map(|n| Some((n.id(), n.place()?.position)))
            .collect(),
    };
    let mut boxes: Vec<Boxed> = Vec::new();
    if whole_world {
        let floors: Vec<(Id, [i64; 3])> = (0..t.map.counts().0 as u32)
            .filter(|&q| t.map.patch_of(q).node != t.ground)
            .filter_map(|q| Some((t.map.patch_of(q).node, *t.map.standing(q).first()?)))
            .collect();
        while !floors.is_empty() && boxes.len() < 9.min(floors.len()) {
            let (floor, on) = floors[draw(floors.len() as i64) as usize];
            let of = t.buildings.iter().find(|b| b.floors.contains_key(&floor));
            let thing = of.expect("the floor's building").thing;
            let place = t.tree.node(t.tree.handle(thing).unwrap()).unwrap().place();
            let at = place.expect("where it stands").position;
            boxes.push(Boxed {
                floor,
                on,
                at,
                there: false,
            });
        }
    }
    let roomed: BTreeSet<Id> = (t.buildings.iter())
        .filter(|b| boxes.iter().any(|x| b.floors.contains_key(&x.floor)))
        .map(|b| b.thing)
        .collect();
    for (node, at) in some {
        if rebuilt(&t, &boxes_at(&t, 900, &[(at, 100, 100)])).0.whole() {
            continue;
        }
        beside.push(at);
        let back = placed_again(&t, node);
        let made = |id: &Id| {
            let one = |c: &Change| matches!(c, Change::Create { node, .. } if node == id);
            *id == t.ground || back.iter().any(one)
        };
        let alone = (back.iter())
            .all(|c| !matches!(c, Change::Link { ends, .. } if !ends.iter().all(made)));
        let gone = part_on(&t, node, vec![Change::Remove { node }]);
        // The building stays: the floors' kinds are read from one that has rooms ([`building_kinds`]).
        let stays = node == new_id(&t, 1) || roomed.contains(&node);
        if alone && !stays && !rebuilt(&t, &gone).0.whole() {
            own.push((node, at, back, false));
        }
    }
    assert!(own.len() > 3, "things that go and come: {}", own.len());
    assert!(beside.len() > 3, "things to stand beside: {}", beside.len());
    let floor_kind = building_kinds(&t).0;
    let mut there: Vec<Option<Stands>> = vec![None; THINGS];
    let node = |t: &Town, k: usize| new_id(t, 2_000 + 10 * k as u64);
    let pose = |t: &Town, s: &Stands| Pose {
        orientation: Quat::from_yaw_mdeg(s.yaw).unwrap(),
        ..on_ground(t, s.at)
    };
    let place = |t: &Town, k: usize, s: &Stands| -> Part {
        let id = 2_000 + 10 * k as u64;
        let mut p = match &s.shape {
            Shape::Boxes(boxes) => {
                let solids = boxes.iter().map(|b| {
                    let [cx, cz, hx, hz, yaw, y0, y1] = *b;
                    row(&[cx, cz, hx, hz, yaw, y0, y1, 1, 0])
                });
                let make = Change::Create {
                    node: node(t, k),
                    kind: box_kind(t),
                    pose: pose(t, s),
                    audience: Audience::Everyone,
                    fields: BTreeMap::from([(F_SOLIDS, Value::Array(solids.collect()))]),
                };
                part(t, vec![make])
            }
            Shape::Floor(half, y, true) => low_platform(t, s.at, *half, *y, id),
            Shape::Floor(half, y, false) => platform(t, &floor_kind, s.at, *half, *y, id),
        };
        if let Changes::Changes(made) = &mut p.effects[0].body
            && let Change::Create { pose: at, .. } = &mut made[0].change
        {
            *at = pose(t, s);
        }
        p
    };
    // From how the thing `k` stands to how it is to stand: placed, taken away, or moved and turned.
    let step = |t: &Town, k: usize, from: &Option<Stands>, to: &Option<Stands>| -> Option<Part> {
        let id = node(t, k);
        match (from, to) {
            (None, None) => None,
            (None, Some(s)) => Some(place(t, k, s)),
            (Some(_), None) => Some(part_on(t, id, vec![Change::Remove { node: id }])),
            (Some(_), Some(s)) => {
                let from = Frame {
                    node: t.ground,
                    slot: None,
                };
                let pose = pose(t, s);
                let node = id;
                Some(part_on(t, id, vec![Change::Reparent { node, from, pose }]))
            }
        }
    };
    let (mut local, mut whole, mut refused) = (0, 0, 0);
    for n in 0..edits {
        let many = 1 + draw(12) as usize;
        let one_place = beside[draw(beside.len() as i64) as usize];
        let together_here = draw(3) == 0;
        let was = there.clone();
        let mut touched = BTreeSet::new();
        while touched.len() < many {
            touched.insert(draw(THINGS as i64) as usize);
        }
        for &k in &touched {
            // Beside what the world has there, beside another of them, or anywhere in the clear row.
            let other = there[draw(THINGS as i64) as usize].as_ref().map(|s| s.at);
            let about = match draw(3) {
                _ if together_here => one_place,
                0 => beside[draw(beside.len() as i64) as usize],
                1 => other.unwrap_or(one_place),
                _ => Vec3::new(
                    row0.0 * M + draw(250) * 100_000,
                    0,
                    row0.1 * M + draw(90) * 100_000,
                ),
            };
            let at = Vec3::new(
                about.x + (draw(61) - 30) * 100_000,
                0,
                about.z + (draw(61) - 30) * 100_000,
            );
            let yaw = [0, 0, 90_000, draw(360) * 1_000][draw(4) as usize];
            let standing = there[k].take();
            there[k] = match standing {
                Some(_) if draw(5) < 2 => None,
                Some(s) => Some(Stands { at, yaw, ..s }),
                // A road: a floor low enough to be ground cover.
                None if land && draw(3) == 0 => {
                    let half = (2_000 + draw(100) * 100, 400 + draw(12) * 100);
                    let shape = Shape::Floor(half, 40 + draw(4) * 50, false);
                    Some(Stands { at, yaw, shape })
                }
                None => Some(Stands {
                    at,
                    yaw,
                    shape: shape(&mut draw),
                }),
            };
        }
        let mut swapped = BTreeSet::new();
        for _ in 0..draw(4) {
            swapped.insert(draw(own.len() as i64) as usize);
        }
        // The world's own things moved, each with where it stood and is to stand; and the land's tiles, before and after.
        let mut moved: BTreeMap<Id, [Pose; 2]> = BTreeMap::new();
        let mut tiles: Option<([Vec<Value>; 2], Vec3)> = None;
        if land {
            for _ in 0..draw(3) {
                let k = draw(own.len() as i64) as usize;
                let (node, .., away) = &own[k];
                if *away || swapped.contains(&k) {
                    continue;
                }
                let from = stands_at(&t, *node);
                let mut to = from;
                to.position.x += (draw(41) - 20) * 100_000;
                to.position.z += (draw(41) - 20) * 100_000;
                if draw(3) == 0 {
                    to.orientation = Quat::from_yaw_mdeg(draw(360) * 1_000).unwrap();
                }
                moved.insert(*node, [from, to]);
            }
            if draw(2) == 0 {
                let at = beside[draw(beside.len() as i64) as usize];
                let (x, z) = (at.x / M + draw(41) - 20, at.z / M + draw(41) - 20);
                let high = (draw(2) * 2 - 1) * (50 + draw(12) * 100);
                let (side, before) = tile_rows(&t);
                let (after, n) = bumped(side, &before, &bump(x, z, 2 + draw(7), high));
                if let (Value::Array(after), 1..) = (after, n) {
                    tiles = Some(([before, after], Vec3::new(x * M, 0, z * M)));
                }
            }
        }
        let mut in_rooms = BTreeSet::new();
        if !boxes.is_empty() {
            for _ in 0..draw(4) {
                in_rooms.insert(draw(boxes.len() as i64) as usize);
            }
        }
        let back = draw(3) == 0;
        for undo in [false, true] {
            if undo && !back {
                continue;
            }
            let (from, to) = if undo { (&there, &was) } else { (&was, &there) };
            let mut parts: Vec<Part> = touched
                .iter()
                .filter_map(|&k| step(&t, k, &from[k], &to[k]))
                .collect();
            let mut at: Vec<Vec3> = (touched.iter())
                .flat_map(|&k| [&from[k], &to[k]])
                .flatten()
                .map(|s| s.at)
                .collect();
            for &k in &swapped {
                let (node, place, again, away) = &mut own[k];
                let node = *node;
                parts.push(match *away {
                    true => part(&t, again.clone()),
                    false => part_on(&t, node, vec![Change::Remove { node }]),
                });
                at.push(*place);
                *away = !*away;
            }
            for &k in &in_rooms {
                let node = new_id(&t, 3_000 + k as u64);
                let b = &mut boxes[k];
                let [x, y, z] = b.on;
                parts.push(match b.there {
                    true => part_on(&t, node, vec![Change::Remove { node }]),
                    false => crate_held(&t, node, b.floor, (x, y, z, 300)),
                });
                at.push(b.at);
                b.there = !b.there;
            }
            for (&node, poses) in &moved {
                at.extend(poses.iter().map(|p| p.position));
                parts.push(put_at(&t, node, poses[usize::from(!undo)]));
            }
            if let Some((rows, place)) = &tiles {
                at.push(*place);
                parts.push(land_as(&t, rows[usize::from(!undo)].clone()));
            }
            if parts.is_empty() {
                continue;
            }
            let p = together(&t, parts);
            let j = judged_and_put_on(&mut t, &p, &at, &classes, 40);
            println!(
                "edit {n} of {} things, land {}, undone {undo}: {}",
                touched.len() + swapped.len() + in_rooms.len() + moved.len(),
                tiles.is_some(),
                j.said
            );
            assert!(
                j.wrong.is_empty(),
                "edit {n} of {touched:?} and {swapped:?} (undone {undo}) is as on the whole: {:#?}; from {from:?} to {to:?}, {moved:?}, land at {:?}",
                j.wrong,
                tiles.as_ref().map(|(_, at)| at)
            );
            refused += j.refused;
            match j.local {
                true => local += 1,
                false => whole += 1,
            }
        }
        if back {
            there = was;
        }
    }
    if whole_world {
        let t0 = Instant::now();
        let kept = t.kept();
        let (taken, t0) = (t0.elapsed(), Instant::now());
        let found = kept.differences().expect("the ground built whole");
        let whole = t0.elapsed();
        println!("a running world's look: handed over in {taken:.1?}, compared in {whole:.1?}");
        assert!(found.is_empty(), "its look finds {found:#?}");
    }
    println!("{local} edits cut alone, {whole} built whole, {refused} bodies in the way");
    assert!(local > whole, "most are cut alone: {local} and {whole}");
    assert!(refused > 0, "some bodies are in the way");
}

/// A shape of [`random_edits_of_many_things`].
fn shape(draw: &mut dyn FnMut(i64) -> i64) -> Shape {
    let (a, b) = (100 + draw(5) * 100, 100 + draw(5) * 100);
    match draw(7) {
        0 | 1 => Shape::Boxes(vec![[0, 0, a, b, 0, 0, 150 + draw(12) * 100]]),
        2 => Shape::Boxes(vec![[0, 0, 500 + draw(12) * 100, 100, 0, 0, 2_500]]),
        // A gate: two posts and what lies over them.
        3 => {
            let (half, over) = (500 + draw(6) * 100, 1_700 + draw(8) * 100);
            let post = |x: i64| [x, 0, 100, 100, 0, 0, over];
            Shape::Boxes(vec![
                post(-half - 100),
                post(half + 100),
                [0, 0, half + 200, 150, 0, over, over + 200],
            ])
        }
        // A roof, over some heads or over all, on a post by its edge.
        4 => {
            let (half, under) = (800 + draw(20) * 100, 1_500 + draw(40) * 100);
            Shape::Boxes(vec![
                [half - 100, 0, 100, 100, 0, 0, under],
                [0, 0, half, half, 0, under, under + 200],
            ])
        }
        _ => {
            let half = (1_000 + draw(16) * 100, 1_000 + draw(16) * 100);
            Shape::Floor(half, 100 + draw(8) * 50, draw(2) == 0)
        }
    }
}

// Of 120 draws these three notice in the fewest edits each rule by which something is left as it is: with one of them
// taken out (what a building asked of the ground, a doorway's depth and posts, how far a grown box reaches, what meets
// a building, whose boxes the overlap check reads) at least one of them fails.
#[test]
fn random_edits_of_many_things_at_once_are_judged_and_put_on_as_on_a_whole_build() {
    random_edits_of_many_things(91, 14, false);
}

#[test]
fn other_random_edits_of_many_things_at_once_are_judged_and_put_on_as_on_a_whole_build() {
    random_edits_of_many_things(53, 7, false);
    random_edits_of_many_things(63, 7, false);
}

#[test]
fn random_edits_of_many_things_and_land_are_judged_and_put_on_as_on_a_whole_build() {
    random_edits_of_many_things(45, 10, true);
}

#[test]
fn groups_of_things_taken_away_and_brought_back_equal_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let wrong = groups_away_and_back(("the test world", &w.text), (4, 1), &[3, 8]);
    assert!(wrong.is_empty(), "the towns equal the whole: {wrong:#?}");
}

/// #10130: the random edits on whole worlds: beside their roads, rooms, waters and small things, which come and go too,
/// and in their rooms. `WORLD_FACTS` names the exported worlds, comma-separated (without it, the Eden the full checks
/// export); `RANDOM_EDITS` and `RANDOM_SEED` make a longer run of it. The daily run takes two edits: each is a minute.
#[test]
#[ignore = "needs exported facts files (WORLD_FACTS); release build"]
fn random_edits_of_many_things_in_whole_worlds_are_as_on_a_whole_build() {
    let var = |name: &str| std::env::var(name).ok();
    let files = var("WORLD_FACTS").or_else(|| var("EDEN_FACTS"));
    for path in files.expect("WORLD_FACTS names the files").split(',') {
        println!("{}", path.rsplit('/').next().unwrap_or(path));
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        random_edits_in(&text, (7, 2), true);
    }
}

/// #10130: what a running world looks at now and then ([`Town::kept`]): the same after an edit put on part by part, and
/// what differs once the tree holds what the ground was not cut for.
#[test]
fn a_part_not_renewed_shows_against_the_ground_built_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let before = t.tree.frozen();
    let row = clear_row(&t);
    let p = wall(&t, row);
    assert!(!apply(&mut t, &p).0, "cut alone");
    assert_eq!(t.kept().differences(), Ok(Vec::new()));
    t.tree = before;
    let found = t.kept().differences().expect("the ground");
    assert!(
        found.iter().any(|d| d.starts_with("Standard: square ")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|d| d.starts_with("Giant: square ")),
        "{found:?}"
    );
}

/// `WORLD_FACTS` names the exported worlds, comma-separated (without it, the Eden the full checks export: `EDEN_FACTS`,
/// v2/tools/ci.sh); `ROUNDS` and `SEED` say how many groups and which. The daily run takes one: a group is two minutes,
/// and its job is near its 45 without it.
#[test]
#[ignore = "needs exported facts files (WORLD_FACTS); release build"]
fn groups_of_a_whole_worlds_things_taken_away_and_brought_back_equal_the_whole() {
    let var = |name: &str| std::env::var(name).ok();
    let number = |name: &str, or: u64| var(name).map_or(or, |v| v.parse().expect("a number"));
    let rounds = (number("ROUNDS", 1) as usize, number("SEED", 1));
    let files = var("WORLD_FACTS").or_else(|| var("EDEN_FACTS"));
    let files = files.expect("WORLD_FACTS names the facts files");
    let mut wrong = Vec::new();
    for path in files.split(',') {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let world = path.rsplit('/').next().unwrap_or(path);
        wrong.extend(groups_away_and_back(
            (world, &text),
            rounds,
            &[50, 4, 150, 15],
        ));
    }
    assert!(wrong.is_empty(), "the towns equal the whole: {wrong:#?}");
}

#[test]
#[ignore = "needs the exported Eden facts file"]
fn eden_building_path_and_wall_rebuild_times() {
    let path_of = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap_or(path_of.into()))
        .expect("run v2/tools/import-eden/export/export.ts first");
    // The standard class alone, then with the released catalogue's large and giant classes prepared (as `worldd
    // serve` prepares them for Eden): each prepared class is cut again as the standard one is (S13b).
    for classes in [vec![], CLASSES.to_vec()] {
        let t0 = Instant::now();
        let mut t = town_of(&text);
        t.prepare_classes(classes.iter().copied()).unwrap();
        println!(
            "Eden, classes {classes:?}: built whole in {:.0} ms",
            t0.elapsed().as_secs_f64() * 1000.0
        );
        // The tops of the ground cover, made again from the whole index as each local edit makes them (#5906).
        if let Some(raw) = &t.basis.open.terrain {
            let mut times = Vec::new();
            let mut n = 0;
            for _ in 0..5 {
                let t1 = Instant::now();
                let covers = t.basis.index.tops();
                n = covers.len();
                std::hint::black_box(raw.with_tops(&covers));
                times.push(t1.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "  the tops of {n} covers made again: {:.2} ms (median of 5)",
                times[2]
            );
        }
        let at = clear_row(&t);
        let edits: [(&str, Edit); 5] = [
            ("a building edit", |t, at| Some(building(t, at))),
            ("a small path edit", |t, _| path(t)),
            ("a single wall", |t, at| Some(wall(t, at))),
            ("the building moved", |t, at| Some(moved(t, at))),
            ("the building removed", |t, _| Some(removed(t))),
        ];
        for (what, make) in edits {
            let Some(p) = make(&t, at) else {
                println!("  {what}: none in this world");
                continue;
            };
            let mut times = Vec::new();
            let mut kind = (false, None, Vec::new());
            for _ in 0..3 {
                let (r, ms) = rebuilt(&t, &p);
                kind = (r.whole(), r.why, r.whole_classes());
                times.push(ms);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "  {what}: rebuild {:.1} ms (median of 3; all {times:.1?}), whole {}, why {:?}, classes whole {:?}",
                times[1], kind.0, kind.1, kind.2
            );
            apply(&mut t, &p);
        }
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 500);
        assert!(d.is_empty(), "the local rebuilds equal the whole: {d:?}");
        println!("  the town after the five equals Eden built whole, each class (500 routes each)");
    }
}

/// A deck 530 mm up reached by an outside stair whose foot stands 4 m out, 100 mm up, past the deck's reach; and a
/// low box 120 mm tall (its top one a body stands on) far off (#6815 review).
const STAIR_FOOT: &str = r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "point"},
            {"ref": "core-path@1", "hash": "bb", "name": "core:path", "form": "point"}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck",
     "floors": [{"level": 1, "y": 530, "polygon": [[-2000, -2000], [2000, -2000], [2000, 2000], [-2000, 2000]]}],
     "stairs": [{"id": "steps", "kind": "stairs", "from": 0, "to": 1, "path": [[4000, 0], [2000, 0]], "width": 1200, "y0": 100, "y1": 530}]},
    {"id": "e_path", "def": "core-path@1", "ref": "core-path@1", "parent": null, "pose": [12000, 0, 10000, 0],
     "world": [12000, 0, 10000, 0], "scale_ppm": 1000000, "name": "test-path",
     "solids": [[0, 0, 500, 800, 0, 0, 120, 0, 0]]}
  ],
  "doors": [],
  "places": [{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[-18000, -18000], [18000, -18000], [18000, 18000], [-18000, 18000]]}],
  "ground": {"tileM": 20, "tiles": [
    {"tx":-1,"tz":-1,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="},
    {"tx":-1,"tz":0,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="},
    {"tx":0,"tz":-1,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="},
    {"tx":0,"tz":0,"heights":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA","classes":"AAAAAA=="}]},
  "bake": {"things": 2, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": 1, "solids": 1, "slots": 0, "windows": 0, "doorways": 0, "stairs:stairs": 1},
  "byRef": {"core-deck@1": 1, "core-path@1": 1}
}"#;

/// #6815: a local edit that changes the tops reads again each building with a link's end on the open ground where the
/// tops changed, though the end lies past the building's reach: the low box moved under the stair's foot, 4.4 m from
/// the deck's middle, lifts the foot onto its top as a whole build does, in each class.
#[test]
fn a_cover_moved_under_a_stair_foot_past_the_decks_reach_equals_the_whole() {
    let path = import_eden::load(STAIR_FOOT).unwrap().nodes["e_path"];
    let mut t = town_of(STAIR_FOOT);
    t.prepare_classes(CLASSES).unwrap();
    let to = Pose {
        position: Vec3::new(4_400_000, 0, 0),
        ..stands_at(&t, path)
    };
    let p = put_at(&t, path, to);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the box's move is rebuilt locally ({why:?})");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 100);
    assert!(d.is_empty(), "the local rebuild equals the whole: {d:?}");
}

/// #10130: the same with land raised far off in the same edit, and both taken back: the stair's foot follows the box,
/// though the terrain changed only elsewhere.
#[test]
fn a_cover_moved_under_a_stair_foot_while_land_changes_elsewhere_equals_the_whole() {
    // A ground of 80 m a side, so that the land that changes lies far from the deck and within the ground.
    let (head, rest) = STAIR_FOOT.split_once(r#""tiles": ["#).unwrap();
    let (tiles, tail) = rest.split_once("]},").unwrap();
    let flat = tiles.split_once(r#""tz":-1,"#).unwrap().1;
    let flat = flat.split_once('}').unwrap().0;
    let tile = |k: i64| format!(r#"{{"tx":{},"tz":{},{flat}}}"#, k / 4 - 2, k % 4 - 2);
    let tiles: Vec<String> = (0..16).map(tile).collect();
    let text = format!(r#"{head}"tiles": [{}]}},{tail}"#, tiles.join(","));
    let path = import_eden::load(&text).unwrap().nodes["e_path"];
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let from = stands_at(&t, path);
    let to = Pose {
        position: Vec3::new(4_400_000, 0, 0),
        ..from
    };
    let (side, flat) = tile_rows(&t);
    let hill = |x: i64, z: i64| i64::from((x, z) == (-30_000, -30_000)) * 300;
    let (Value::Array(raised), 1) = bumped(side, &flat, &hill) else {
        panic!("one tile changes")
    };
    for (what, pose, rows) in [("moved", to, raised), ("taken back", from, flat)] {
        let p = together(&t, [put_at(&t, path, pose), land_as(&t, rows)]);
        let (whole, why, _) = apply(&mut t, &p);
        assert!(!whole, "{what}: rebuilt locally ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 100);
        assert!(d.is_empty(), "{what}: equals the whole: {d:?}");
    }
}

/// Where the thing `node` stands.
fn stands_at(t: &Town, node: Id) -> Pose {
    let n = t.tree.node(t.tree.handle(node).unwrap()).unwrap();
    let p = n.place().unwrap();
    Pose {
        frame: Frame {
            node: n.parent().unwrap(),
            slot: n.slot(),
        },
        position: p.position,
        orientation: p.orientation,
        support: p.support,
    }
}

/// The thing `node` moved to `pose`.
fn put_at(t: &Town, node: Id, pose: Pose) -> Part {
    let from = stands_at(t, node).frame;
    part_on(t, node, vec![Change::Reparent { node, from, pose }])
}

/// The open ground's tiles set to `rows`.
fn land_as(t: &Town, rows: Vec<Value>) -> Part {
    let set = Change::Set {
        node: t.ground,
        field: crate::ground::scene::F_TILES,
        to: Value::Array(rows),
        by: None,
    };
    part(t, vec![set])
}

/// [`building`]'s building, its middle at (x, z) m on the open ground, its nodes numbered from `n` (the building, its
/// floor, its two rooms).
fn building_at(t: &Town, (x, z): (i64, i64), n: u64) -> Part {
    let p = building(t, (x - 8, z - 4));
    let renumber = |id: Id| {
        let k = (0..4).find(|k| new_id(t, 1 + k) == id);
        k.map_or(id, |k| new_id(t, n + k))
    };
    let mut changes = Vec::new();
    for e in &p.effects {
        let Changes::Changes(cs) = &e.body else {
            unreachable!()
        };
        for c in cs {
            let Change::Create {
                node,
                kind,
                pose,
                audience,
                fields,
            } = &c.change
            else {
                unreachable!()
            };
            let mut pose = *pose;
            pose.frame.node = renumber(pose.frame.node);
            changes.push(Change::Create {
                node: renumber(*node),
                kind: kind.clone(),
                pose,
                audience: *audience,
                fields: fields.clone(),
            });
        }
    }
    part(t, changes)
}

/// #7076: two buildings whose floors meet edge to edge share a step (#3227: each one's open edge steps onto the
/// other's floor). An edit of one reads the other again with it, never the whole ground, in each class: placing the
/// second beside the first (the squares cut again), a change under one's floor alone (its room's outline: no square
/// cut), and one moved along their shared edge. After each the town equals the whole.
#[test]
fn buildings_that_share_a_step_are_read_again_together_and_equal_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let (a, b) = (new_id(&t, 1), new_id(&t, 11));
    let p = building_at(&t, (x + 8, z + 2), 1);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the first building is rebuilt locally ({why:?})");
    // The second's south edge on the first's north edge: 4 m on, the floors 4 m deep.
    let p = building_at(&t, (x + 8, z + 6), 11);
    let (r, _) = rebuilt(&t, &p);
    assert!(
        !r.whole() && r.whole_classes().is_empty(),
        "the second, beside the first, is rebuilt locally in every class ({:?}, {:?})",
        r.why,
        r.whole_classes()
    );
    t.install(r, &p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    let shared: Vec<Size> = std::iter::once(Size::Standard)
        .chain(CLASSES)
        .filter(|s| {
            let j = if *s == Size::Standard {
                &t.basis.joined
            } else {
                &t.classes[s].basis.joined
            };
            j.contains(&a) && j.contains(&b)
        })
        .collect();
    println!("classes in which the two share a step: {shared:?}");
    assert!(
        shared.contains(&Size::Standard),
        "the two share a step in the standard class"
    );
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "placed beside it, the town equals the whole: {d:?}"
    );
    // The first's west room made narrower: a change under its floor alone.
    let room = new_id(&t, 3);
    let change = Change::Set {
        node: room,
        field: F_OUTLINE,
        to: polygon(-1800, 1800, -1800, 1800),
        by: None,
    };
    let p = part_on(&t, room, vec![change]);
    let (r, _) = rebuilt(&t, &p);
    assert!(
        !r.whole() && r.whole_classes().is_empty(),
        "its floor changed, it is read again with the other, none built whole ({:?}, {:?})",
        r.why,
        r.whole_classes()
    );
    assert_eq!(
        (r.squares(), r.buildings()),
        (0, 2),
        "no square cut, the two buildings read again"
    );
    t.install(r, &p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(
        d.is_empty(),
        "its floor changed, the town equals the whole: {d:?}"
    );
    // The second moved half a metre along their shared edge.
    let p = nudged(&t, b, 1);
    let (whole, why, _) = apply(&mut t, &p);
    assert!(!whole, "the second moved is rebuilt locally ({why:?})");
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 300);
    assert!(d.is_empty(), "moved, the town equals the whole: {d:?}");
}

/// #7076: a box set on a floor before its front door, its near face 0.8 m in: a larger body may no longer reach the
/// doorway from the floor, and the doorway is then the open ground's own (a gate), or the other way about. The edit is
/// under the floor alone: its building is read again, and the open ground's gates with it when a link joins or leaves
/// it, never the whole ground, in each class; the town equals the whole after each. The test world's front doors are
/// tried in turn, each from both sides, until one moves a link.
#[test]
fn a_box_set_before_a_front_door_reads_its_building_and_the_gates_again_and_equals_the_whole() {
    use crate::ground::scene::Scene;
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let gh = t.tree.handle(t.ground).unwrap();
    let kind = {
        let tree = &t.tree;
        tree.children(gh)
            .unwrap()
            .iter()
            .filter_map(|&c| tree.node(c))
            .find(|n| {
                n.fields().contains_key(&F_SOLIDS)
                    && tree
                        .children(tree.handle(n.id()).unwrap())
                        .is_some_and(|k| k.is_empty())
            })
            .expect("a thing with a box on the open ground")
            .kind()
            .clone()
    };
    let doors = Scene::ground_doorways(&t.tree, gh).expect("the ground's doorways");
    let (mut tried, mut gates, mut n) = (0, 0, 40);
    for d in doors {
        let Some(floor) = find_link(&t.link_at, &t.buildings, d.link).and_then(|l| {
            l.ends
                .iter()
                .flatten()
                .map(|e| e.floor)
                .find(|f| *f != t.ground)
        }) else {
            continue;
        };
        for side in [1, -1] {
            let fh = t.tree.handle(floor).unwrap();
            let xf = xform_to(&t.tree, fh, gh).unwrap();
            let h = d.width / 2 + 400_000;
            let depth = 800_000 + h;
            let at = Vec3::new(
                d.at[0] + d.across[0] * side * depth / 1_000_000,
                d.y,
                d.at[1] + d.across[1] * side * depth / 1_000_000,
            );
            let mut local = back(&xf, at).unwrap();
            local.y = 0;
            let hm = h / 1000;
            let p = part_on(
                &t,
                floor,
                vec![Change::Create {
                    node: new_id(&t, n),
                    kind: kind.clone(),
                    pose: Pose {
                        position: local,
                        ..under(floor)
                    },
                    audience: Audience::Everyone,
                    fields: BTreeMap::from([(
                        F_SOLIDS,
                        Value::Array(vec![row(&[0, 0, hm, hm, 0, 0, 2000, 1, 0])]),
                    )]),
                }],
            );
            n += 1;
            let (r, _) = rebuilt(&t, &p);
            let read_gates = |f: &Fresh| match f {
                Fresh::Buildings(bs) | Fresh::Squares(_, _, bs) => {
                    bs.iter().any(|(b, _)| b.thing == t.ground)
                }
                Fresh::Whole(_) => false,
            };
            let moved = std::iter::once(&r.fresh)
                .chain(CLASSES.iter().filter_map(|&s| r.class(s)))
                .any(read_gates);
            tried += 1;
            assert!(
                !r.whole() && r.whole_classes().is_empty(),
                "a box before a front door is rebuilt locally in every class ({:?}, {:?})",
                r.why,
                r.whole_classes()
            );
            t.install(r, &p)
                .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
            let mut w = whole_of(&t);
            let d = differences(&mut t, &mut w, 300);
            assert!(
                d.is_empty(),
                "after a box before a front door, the town equals the whole: {d:?}"
            );
            gates += usize::from(moved);
            if moved {
                break;
            }
        }
        if gates > 0 {
            break;
        }
    }
    println!("{tried} boxes set before front doors; the gates read again after {gates}");
    assert!(
        gates > 0,
        "a box before a front door moves a link between its building and the gates in some class"
    );
}

/// #7581: a creator's word set on a node the town does not hold (as a thing a Soul came to hold after the town was
/// built sits in a body the town never had) commits without the node being projected into the town: a thing's words
/// move, support and seat nothing, so their set never judges where the node sits by the parent-admits-child rule.
/// Here the node is a room straight on the open ground, which the world's rules do not admit there.
#[test]
fn i7581_a_word_set_on_a_node_the_town_lacks_is_not_projected() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    let (_, _, room) = building_kinds(&t);
    let node = new_id(&t, 1);
    let mut base = t.tree.frozen();
    let header = t.doors.header.clone();
    let made = part(
        &t,
        vec![Change::Create {
            node,
            kind: room,
            pose: on_ground(&t, Vec3::ZERO),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }],
    );
    base.apply(&header, &made)
        .expect("the canonical tree holds it");
    assert!(t.tree.handle(node).is_none(), "the town does not hold it");
    let named = |field| Change::Set {
        node,
        field,
        to: Value::Map(BTreeMap::from([(21, node.to_value())])),
        by: None,
    };
    let words = part_at(
        &t,
        t.doors.next + 1,
        node,
        replica::fields::WORDS.iter().map(|&f| named(f)).collect(),
    );
    let r = Town::rebuild_on(
        &mut base,
        &header,
        t.ground,
        &t.versions,
        &t.basis(),
        &words,
    )
    .expect("the rebuild");
    t.install(r, &words)
        .unwrap_or_else(|e| panic!("the word set is refused: {}: {}", e.name, e.detail));
    assert!(
        t.tree.handle(node).is_none(),
        "nothing was projected for words"
    );
}

/// #7607: any other set on a node the town does not hold copies the node in, with its ancestors, as the world holds and
/// admitted them: they are not judged again. Here the node is a room straight on the open ground, which the world's
/// rules do not admit there; a tint on it commits, and the town then holds it where the world has it.
#[test]
fn i7607_a_set_on_a_node_the_town_lacks_copies_it_as_the_world_has_it() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    let (_, _, room) = building_kinds(&t);
    let node = new_id(&t, 1);
    let mut base = t.tree.frozen();
    let header = t.doors.header.clone();
    let made = part(
        &t,
        vec![Change::Create {
            node,
            kind: room,
            pose: on_ground(&t, Vec3::ZERO),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }],
    );
    base.apply(&header, &made)
        .expect("the canonical tree holds it");
    assert!(t.tree.handle(node).is_none(), "the town does not hold it");
    let red = Value::Array(vec![Value::Array(vec![
        Value::Text(Name::new(replica::tint::WHOLE).unwrap()),
        Value::Uint(0xff0000),
    ])]);
    let tint = part_at(
        &t,
        t.doors.next + 1,
        node,
        vec![Change::Set {
            node,
            field: replica::tint::F_TINT,
            to: red.clone(),
            by: None,
        }],
    );
    let r = Town::rebuild_on(&mut base, &header, t.ground, &t.versions, &t.basis(), &tint)
        .expect("the rebuild");
    t.install(r, &tint)
        .unwrap_or_else(|e| panic!("the tint is refused: {}: {}", e.name, e.detail));
    let n = t
        .tree
        .handle(node)
        .and_then(|h| t.tree.node(h))
        .expect("the town holds the node the world has");
    assert_eq!(n.parent(), Some(t.ground), "where the world has it");
    assert_eq!(n.fields().get(&replica::tint::F_TINT), Some(&red), "tinted");
}

/// #7650: a start finds the steps from one thing's floor onto another's ([`crate::links::floor_joins_on`]) on its
/// threads, each thread a share of the buildings; the same joins, in the same order, as on one. Two buildings whose
/// floors meet edge to edge, as above, share a step.
#[test]
fn floor_joins_on_threads_are_the_joins_on_one() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    let (x, z) = clear_row(&t);
    for (at, n) in [((x + 8, z + 2), 1), ((x + 8, z + 6), 11)] {
        let p = building_at(&t, at, n);
        let (r, _) = rebuilt(&t, &p);
        t.install(r, &p)
            .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    }
    let bs: Vec<&Building> = t.buildings.iter().collect();
    let one = crate::links::floor_joins_on(&bs, 1);
    assert!(!one.is_empty(), "the two share a step");
    for threads in [2, 3, 8] {
        assert_eq!(
            format!("{one:?}"),
            format!("{:?}", crate::links::floor_joins_on(&bs, threads)),
            "on {threads} threads"
        );
    }
}

// ------------------------------------------------------------------------------------------------ #8366: land edits

/// The open ground's tiles in `t`: its tile side (mm) and each row [tx, tz, heights, classes] as the tree holds it.
fn tile_rows(t: &Town) -> (i64, Vec<Value>) {
    use crate::ground::scene::{F_TILE_SIZE, F_TILES};
    let g = t.tree.node(t.tree.handle(t.ground).unwrap()).unwrap();
    let side = match g.fields().get(&F_TILE_SIZE) {
        Some(Value::Uint(u)) => *u as i64,
        _ => panic!("the open ground has terrain"),
    };
    let Some(Value::Array(rows)) = g.fields().get(&F_TILES) else {
        panic!("the open ground has tiles")
    };
    (side, rows.clone())
}

/// The tiles `rows` with `dh(x, z)` (mm, at a sample's x and z, mm) added to each sample, and the rows it changed.
fn bumped(side: i64, rows: &[Value], dh: &dyn Fn(i64, i64) -> i64) -> (Value, usize) {
    let mut changed = 0;
    let out = rows
        .iter()
        .map(|r| {
            let Value::Array(r) = r else {
                panic!("a tile row")
            };
            let [
                Value::Uint(_) | Value::Nint(_),
                Value::Uint(_) | Value::Nint(_),
                Value::Bytes(h),
                Value::Bytes(c),
            ] = &r[..]
            else {
                panic!("a tile is [tx, tz, heights, classes]")
            };
            let at = |v: &Value| match v {
                Value::Uint(u) => *u as i64,
                Value::Nint(n) => -1 - *n as i64,
                _ => unreachable!(),
            };
            let (tx, tz) = (at(&r[0]), at(&r[1]));
            let n = c.len().isqrt();
            let mut heights = h.clone();
            for j in 0..=n {
                for i in 0..=n {
                    let k = (j * (n + 1) + i) * 4;
                    let x = tx * side + i as i64 * side / n as i64;
                    let z = tz * side + j as i64 * side / n as i64;
                    let d = dh(x, z) as i32;
                    if d != 0 {
                        let old = i32::from_le_bytes(heights[k..k + 4].try_into().unwrap());
                        heights[k..k + 4].copy_from_slice(&(old + d).to_le_bytes());
                    }
                }
            }
            if heights != *h {
                changed += 1;
            }
            Value::Array(vec![
                r[0].clone(),
                r[1].clone(),
                Value::Bytes(heights),
                r[3].clone(),
            ])
        })
        .collect();
    (Value::Array(out), changed)
}

/// A round bump of `h` mm and radius `r` m at (`cx`, `cz`) m: smooth to its rim, 0 past it.
fn bump(cx: i64, cz: i64, r: i64, h: i64) -> impl Fn(i64, i64) -> i64 {
    move |x, z| {
        let (dx, dz) = ((x - cx * 1000) as f64, (z - cz * 1000) as f64);
        let q = (dx * dx + dz * dz) / ((r * 1000) as f64).powi(2);
        if q >= 1.0 {
            0
        } else {
            (h as f64 * (1.0 - q) * (1.0 - q)).round() as i64
        }
    }
}

/// The world's place kind (`eden:place`), as a landform's node is placed with it.
fn place_kind(t: &Town) -> Name {
    let gh = t.tree.handle(t.ground).unwrap();
    t.tree
        .children(gh)
        .unwrap()
        .iter()
        .filter_map(|&c| t.tree.node(c))
        .find(|n| plain(n.kind().as_str()) == crate::ground::scene::PLACE)
        .map(|n| n.kind().clone())
        .expect("the world's place kind")
}

/// The creator's `land hill` (`water`: none) or `land pond` (`water`: its level, mm) batch at (`cx`, `cz`) m, radius
/// `r` m, as the client expands it (soul's `src/creator/terrain`): the landform's place with its outline, and the open
/// ground's tiles with the changed ones patched. → the part, and how many tiles it changes.
fn landform(
    t: &Town,
    n: u64,
    (cx, cz): (i64, i64),
    r: i64,
    h: i64,
    water: Option<i64>,
) -> (Part, usize) {
    use crate::ground::scene::{F_PLACE_OF, F_TILES, F_WATER_LEVEL};
    let (side, rows) = tile_rows(t);
    let (tiles, changed) = bumped(side, &rows, &bump(cx, cz, r, h));
    let mut fields = BTreeMap::from([
        (
            F_OUTLINE,
            polygon(
                (cx - r) * 1000,
                (cx + r) * 1000,
                (cz - r) * 1000,
                (cz + r) * 1000,
            ),
        ),
        (
            28,
            Value::Bytes(
                format!(
                    r#"{{"kind":"bump","c":[{cx},{cz}],"r":{r},"h":{}}}"#,
                    h / 1000
                )
                .into_bytes(),
            ),
        ),
    ]);
    match water {
        Some(level) => {
            fields.insert(F_PLACE_OF, Value::Text(Name::new("eden:water").unwrap()));
            fields.insert(F_WATER_LEVEL, int(level));
        }
        None => {
            fields.insert(F_PLACE_OF, Value::Text(Name::new("eden:landform").unwrap()));
        }
    }
    let node = new_id(t, n);
    let changes = vec![
        Change::Create {
            node,
            kind: place_kind(t),
            pose: under(t.ground),
            audience: Audience::Everyone,
            fields,
        },
        Change::Set {
            node: t.ground,
            field: F_TILES,
            to: tiles,
            by: None,
        },
    ];
    (part(t, changes), changed)
}

/// The undo of a landform batch: its place taken away, the tiles as they were.
fn unlandform(t: &Town, node: Id, rows: Vec<Value>) -> Part {
    use crate::ground::scene::F_TILES;
    together(
        t,
        [
            part_on(t, node, vec![Change::Remove { node }]),
            part(
                t,
                vec![Change::Set {
                    node: t.ground,
                    field: F_TILES,
                    to: Value::Array(rows),
                    by: None,
                }],
            ),
        ],
    )
}

/// Spots on Eden's open ground where a 20 m hill stands clear of buildings: a regular sample, in metres.
fn land_spots() -> Vec<(i64, i64)> {
    vec![(300, 60), (-150, 180), (120, -300), (-300, -60), (200, 200)]
}

/// Spots on Eden's open ground with buildings near, where #8366 measured its slowest land edits, in metres.
fn land_spots_by_buildings() -> Vec<(i64, i64)> {
    vec![(322, 38), (198, 202), (-283, -47), (-243, -67), (100, -280)]
}

#[test]
#[ignore = "a measure: needs the exported Eden facts file; release build"]
fn eden_land_hill_and_pond_rebuild_times() {
    let path_of = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap_or(path_of.into()))
        .expect("run v2/tools/import-eden/export/export.ts first");
    let mut eden = town_of(&text);
    eden.prepare_classes(CLASSES).unwrap();
    // #8366: what the basis keeps of the buildings' loose steps, in memory.
    for size in std::iter::once(Size::Standard).chain(CLASSES) {
        let steps = &class_of(&mut eden, size).basis.steps;
        let boxes: usize = steps.values().map(Vec::len).sum();
        let bytes = steps.len() * std::mem::size_of::<(Id, Vec<[i64; 4]>)>()
            + boxes * std::mem::size_of::<[i64; 4]>();
        println!(
            "{size:?}: {boxes} loose steps of {} buildings kept, {bytes} bytes",
            steps.len()
        );
    }
    let (mut hill, mut pond, mut undo) = (Vec::new(), Vec::new(), Vec::new());
    // #8713: the town equals a whole build at every spot, the ones with buildings near too, after the edit and
    // after its undo. Every spot is tried before any is judged, so one run names each that differs.
    let mut wrong = Vec::new();
    let clear = land_spots().len();
    let spots = land_spots().into_iter().chain(land_spots_by_buildings());
    for (k, at) in spots.enumerate() {
        for (what, water, out) in [("hill", None, &mut hill), ("pond", Some(-200), &mut pond)] {
            let mut t = eden.copy().unwrap();
            let (_, rows) = tile_rows(&t);
            let h = if water.is_some() { -1_200 } else { 12_000 };
            let (p, tiles) = landform(
                &t,
                10 + k as u64,
                at,
                if water.is_some() { 6 } else { 14 },
                h,
                water,
            );
            let (r, ms) = rebuilt(&t, &p);
            let whole = r.whole() || !r.whole_classes().is_empty();
            let why = r
                .why
                .or_else(|| r.whole_classes().iter().find_map(|(_, w)| *w));
            println!(
                "{what} at {at:?}: {tiles} tiles, whole {whole} ({why:?}), rebuilt in {ms:.1} ms"
            );
            if let Err(e) = t.install(r, &p) {
                println!("  not installed: {}: {}", e.name, e.detail);
                continue;
            }
            if k < clear {
                out.push(ms);
            }
            let mut wt = whole_of(&t);
            let d = differences(&mut t, &mut wt, 300);
            if !d.is_empty() {
                println!("  differs from the whole: {d:?}");
                wrong.push(format!("{what} at {at:?}: {d:?}"));
            }
            let u = unlandform(&t, new_id(&t, 10 + k as u64), rows);
            let (whole, why, ms) = apply(&mut t, &u);
            println!("  undone: whole {whole} ({why:?}), rebuilt in {ms:.1} ms");
            if k < clear {
                undo.push(ms);
            }
            let mut wt = whole_of(&t);
            let d = differences(&mut t, &mut wt, 300);
            if !d.is_empty() {
                println!("  undone, differs from the whole: {d:?}");
                wrong.push(format!("{what} at {at:?} undone: {d:?}"));
            }
        }
    }
    for (what, ms) in [
        ("hill", &mut hill),
        ("pond", &mut pond),
        ("undo", &mut undo),
    ] {
        ms.sort_by(f64::total_cmp);
        println!(
            "{what}: p50 {:.1} ms, most {:.1} ms",
            ms[ms.len() / 2],
            ms[ms.len() - 1]
        );
    }
    assert!(
        wrong.is_empty(),
        "the town equals the whole after every land edit and undo: {wrong:#?}"
    );
}

/// `text` (a facts file) with a terrain under its open ground (#8366): tiles of 16 m, 1 m samples, over x and z from
/// -128 m to 128 m, at `h(x, z)` mm (x and z in m).
fn with_terrain(text: &str, h: &dyn Fn(i64, i64) -> i64) -> String {
    use replica::rules::json::{Value as Json, parse};
    fn b64(bytes: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in bytes.chunks(3) {
            let n = (u32::from(c[0]) << 16)
                | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
                | u32::from(*c.get(2).unwrap_or(&0));
            for k in 0..4 {
                s.push(if k <= c.len() {
                    A[(n >> (18 - 6 * k) & 63) as usize] as char
                } else {
                    '='
                });
            }
        }
        s
    }
    const N: i64 = 16;
    let mut tiles = Vec::new();
    for tz in -8..8 {
        for tx in -8..8 {
            let mut heights = Vec::new();
            for j in 0..=N {
                for i in 0..=N {
                    heights.extend_from_slice(&(h(tx * N + i, tz * N + j) as i32).to_le_bytes());
                }
            }
            tiles.push(format!(
                r#"{{"tx": {tx}, "tz": {tz}, "heights": "{}", "classes": "{}"}}"#,
                b64(&heights),
                b64(&vec![0; (N * N) as usize])
            ));
        }
    }
    let ground = parse(&format!(
        r#"{{"tileM": {N}, "tiles": [{}]}}"#,
        tiles.join(", ")
    ))
    .unwrap();
    let mut facts = parse(text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    top.retain(|(k, _)| k != "ground");
    top.push(("ground".into(), ground));
    facts.to_json()
}

/// #8366: a land edit (a hill, a pond) and its undo, which set the open ground's tiles and place or take away the
/// landform's place, cut again only the squares where the tiles differ, and the town each leaves equals a town built
/// whole from the same tree: every square's pieces, every floor, every building, the links and 300 routes, in every
/// prepared class.
#[test]
fn a_land_edit_and_its_undo_cut_only_the_tiles_they_change_and_equal_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let text = with_terrain(&w.text, &|x, z| 40 * ((x + 2 * z).rem_euclid(9) - 4));
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    for (k, (what, at, r, h, water)) in [
        ("a hill", (x + 6, z + 4), 6, 2_500, None),
        ("a pond", (x + 20, z + 4), 3, -900, Some(-200)),
    ]
    .into_iter()
    .enumerate()
    {
        let (_, rows) = tile_rows(&t);
        let (p, tiles) = landform(&t, 50 + k as u64, at, r, h, water);
        assert!(tiles > 0, "{what} changes the tiles");
        let before: BTreeMap<_, _> = t.basis.open.squares.clone();
        let (whole, why, ms) = apply(&mut t, &p);
        println!("{what}: {tiles} tiles, whole {whole} ({why:?}), {ms:.1} ms");
        assert!(
            !whole,
            "{what} is cut where the tiles differ, not whole ({why:?})"
        );
        // Not a change the cut cannot see: squares under it read otherwise, and the open ground stands at its height.
        let reshaped = before
            .iter()
            .filter(|(sq, p)| t.basis.open.squares.get(sq) != Some(p))
            .count();
        assert!(reshaped > 0, "{what} reshapes the squares under it");
        if water.is_none() {
            let top = |t: &Town| {
                let s = &t.surfaces[&t.ground];
                let frame = Frame {
                    node: t.ground,
                    slot: None,
                };
                let who = Id::new(Scope([0x77; 16]), 2).unwrap();
                s.place(who, frame, Vec3::new(at.0 * M, 0, at.1 * M), Quat::IDENTITY)
                    .map(|b| b.pose.position.y)
                    .ok()
            };
            let (here, whole) = (top(&t), top(&whole_of(&t)));
            assert_eq!(
                here, whole,
                "{what}: a body at its middle stands where a whole build stands it"
            );
            assert!(
                here.is_some_and(|y| y > 2 * M),
                "{what}: a body at its middle stands on it ({here:?})"
            );
        }
        let mut wt = whole_of(&t);
        let d = differences(&mut t, &mut wt, 300);
        assert!(d.is_empty(), "{what}: the town equals the whole: {d:?}");
        let u = unlandform(&t, new_id(&t, 50 + k as u64), rows);
        let (whole, why, _) = apply(&mut t, &u);
        assert!(
            !whole,
            "{what} undone is cut where the tiles differ, not whole ({why:?})"
        );
        let mut wt = whole_of(&t);
        let d = differences(&mut t, &mut wt, 300);
        assert!(
            d.is_empty(),
            "{what} undone: the town equals the whole: {d:?}"
        );
    }
}

/// #11626: tiles that come or go are cut where they are, and the town equals one built whole from the same tree in every
/// prepared class, its squares the same: a tile at the outer edge, two round its corner, a hole in the middle, a hole
/// under each of some things, and a whole side of the ground; each undone after.
#[test]
fn tiles_that_come_or_go_are_cut_where_they_are_and_equal_the_whole() {
    use crate::ground::scene::F_TILES;
    let w = testworld::generate(1, 0).expect("the test world");
    let text = with_terrain(&w.text, &|x, z| 40 * ((x + 2 * z).rem_euclid(9) - 4));
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let (_, rows) = tile_rows(&t);
    let at = |r: &Value| match r {
        Value::Array(r) => match (&r[0], &r[1]) {
            (Value::Uint(x), Value::Uint(z)) => (*x as i64, *z as i64),
            (Value::Uint(x), Value::Nint(z)) => (*x as i64, -1 - *z as i64),
            (Value::Nint(x), Value::Uint(z)) => (-1 - *x as i64, *z as i64),
            (Value::Nint(x), Value::Nint(z)) => (-1 - *x as i64, -1 - *z as i64),
            _ => panic!("a tile's place"),
        },
        _ => panic!("a tile row"),
    };
    // The first tile's own heights and classes, laid at (`x`, `z`).
    let laid = |x: i64, z: i64| {
        let Value::Array(r) = &rows[0] else {
            panic!("a tile row")
        };
        Value::Array(vec![int(x), int(z), r[2].clone(), r[3].clone()])
    };
    let and = |more: &[(i64, i64)]| -> Vec<Value> {
        let more = more.iter().map(|&(x, z)| laid(x, z));
        rows.iter().cloned().chain(more).collect()
    };
    let but = |gone: &dyn Fn((i64, i64)) -> bool| -> Vec<Value> {
        rows.iter().filter(|r| !gone(at(r))).cloned().collect()
    };
    let mut cases = vec![
        ("one at the outer edge".to_owned(), and(&[(8, 3)])),
        ("two round the corner".to_owned(), and(&[(8, 7), (8, 8)])),
        ("one off the other corner".to_owned(), and(&[(-9, -9)])),
        ("a hole in the middle".to_owned(), but(&|k| k == (1, 1))),
        ("a side taken away".to_owned(), but(&|k| k.0 == 7)),
        (
            "a corner of sides".to_owned(),
            but(&|k| k.0 == -8 || k.1 == 7),
        ),
    ];
    let gh = t.tree.handle(t.ground).unwrap();
    let things = t.tree.children(gh).unwrap().iter();
    let under: BTreeSet<(i64, i64)> = things
        .filter_map(|&c| Some(t.tree.node(c)?.place()?.position))
        .map(|p| (p.x.div_euclid(16 * M), p.z.div_euclid(16 * M)))
        .filter(|k| (-8..8).contains(&k.0) && (-8..8).contains(&k.1))
        .collect();
    let step = under.len().div_ceil(5).max(1);
    for k in under.into_iter().step_by(step) {
        cases.push((format!("a hole under a thing at {k:?}"), but(&|x| x == k)));
    }
    let mut wrong = Vec::new();
    let mut moved = 0;
    for (what, tiles) in cases {
        let had = t.basis.open.squares.len();
        for (what, tiles) in [
            (what.clone(), tiles),
            (format!("{what}, undone"), rows.clone()),
        ] {
            let set = Change::Set {
                node: t.ground,
                field: F_TILES,
                to: Value::Array(tiles),
                by: None,
            };
            let p = part(&t, vec![set]);
            let (r, _) = rebuilt(&t, &p);
            let (cut, why) = (r.squares(), r.why);
            let classes = r.whole_classes();
            assert!(
                !r.whole() && classes.is_empty(),
                "{what}: cut where the tiles are ({why:?}, {classes:?})"
            );
            t.install(r, &p).unwrap();
            let mut whole = whole_of(&t);
            println!(
                "{what}: {cut} squares cut, {} now, {} in a whole build",
                t.basis.open.squares.len(),
                whole.basis.open.squares.len()
            );
            let keys =
                |t: &Town| -> Vec<(i32, i32)> { t.basis.open.squares.keys().copied().collect() };
            if keys(&t) != keys(&whole) {
                wrong.push(format!("{what}: other squares"));
            }
            for (class, of) in t.classes.iter().map(|(k, g)| (k, &g.basis)) {
                if !of
                    .open
                    .squares
                    .keys()
                    .eq(whole.classes[class].basis.open.squares.keys())
                {
                    wrong.push(format!("{what}: other squares for {class:?}"));
                }
            }
            let d = differences(&mut t, &mut whole, 60);
            wrong.extend(d.into_iter().map(|d| format!("{what}: {d}")));
            moved += usize::from(t.basis.open.squares.len() != had);
        }
    }
    assert!(moved >= 5, "the ground's edge moved out and in: {moved}");
    assert!(wrong.is_empty(), "equals the whole: {wrong:#?}");
}

/// [`platform`] of the world's building kind with one room over its whole floor: a floor of its own however low (one
/// with no room is ground cover); the room is numbered after the floor.
fn low_platform(t: &Town, at: Vec3, half: (i64, i64), y: i64, n: u64) -> Part {
    let (kind, _, rk) = building_kinds(t);
    let mut p = platform(t, &kind, at, half, y, n);
    let Changes::Changes(made) = &mut p.effects[0].body else {
        unreachable!()
    };
    let outline = polygon(-half.0, half.0, -half.1, half.1);
    made.push(ChangeRec {
        change: Change::Create {
            node: new_id(t, n + 2),
            kind: rk,
            pose: under(new_id(t, n + 1)),
            audience: Audience::Everyone,
            fields: BTreeMap::from([
                (F_LEVEL, int(0)),
                (F_HEIGHT, int(2500)),
                (F_OUTLINE, outline),
            ]),
        },
        rest: Rest::new(),
    });
    p
}

/// A crate, `node`, 2 m tall on `floor`: its middle (x, z) on the floor and its half size, mm.
fn crate_on(t: &Town, node: Id, floor: Id, (x, z, h): (i64, i64, i64)) -> Part {
    crate_held(t, node, floor, (x, 0, z, h))
}

/// [`crate_on`], its foot `y` mm over the origin of the floor's thing.
fn crate_held(t: &Town, node: Id, floor: Id, (x, y, z, h): (i64, i64, i64, i64)) -> Part {
    let change = Change::Create {
        node,
        kind: box_kind(t),
        pose: Pose {
            position: Vec3::new(x * 1000, y * 1000, z * 1000),
            ..under(floor)
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(
            F_SOLIDS,
            Value::Array(vec![row(&[0, 0, h, h, 0, 0, 2000, 1, 0])]),
        )]),
    };
    part_on(t, floor, vec![change])
}

/// A crate on one thing's floor beside another's treads. A platform 300 mm up has treads along its edges; a floor of
/// 150 mm, no higher than those treads, stands 100 mm from it, and the tread along the edge they face runs onto it. A
/// crate set on that floor beside the edge stands where the tread lies, so the tread is cut back there, and comes back
/// once it is gone. The edit is of the low floor alone, but the treads are the other's, on the open ground.
#[test]
fn a_crate_on_a_floor_beside_anothers_treads_cuts_them_back_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let (kind, _, _) = building_kinds(&t);
    let at = Vec3::new((x + 4) * M, 0, (z + 4) * M);
    let p = platform(&t, &kind, at, (2000, 2000), 300, 200);
    apply(&mut t, &p);
    let beside = Vec3::new(at.x + (2000 + 100 + 2000) * 1000, 0, at.z);
    let p = low_platform(&t, beside, (2000, 2000), 150, 210);
    apply(&mut t, &p);
    let mut w = whole_of(&t);
    let d = differences(&mut t, &mut w, 40);
    assert!(d.is_empty(), "the two placed: equals the whole: {d:?}");
    let tall = new_id(&t, 201);
    let before = treads(&t, tall, 300_000);
    let crate_ = new_id(&t, 400);
    let p = crate_on(&t, crate_, new_id(&t, 211), (-1500, 0, 400));
    let (whole, why, _) = apply(&mut t, &p);
    println!("a crate set beside treads: whole {whole} ({why:?})");
    assert_ne!(treads(&t, tall, 300_000), before, "a tread is cut back");
    let mut w = whole_of(&t);
    let set = differences(&mut t, &mut w, 40);
    let p = part_on(&t, crate_, vec![Change::Remove { node: crate_ }]);
    apply(&mut t, &p);
    assert_eq!(treads(&t, tall, 300_000), before, "and comes back");
    let mut w = whole_of(&t);
    let taken = differences(&mut t, &mut w, 40);
    assert!(
        set.is_empty() && taken.is_empty(),
        "the crate set: equals the whole: {set:?}; taken: {taken:?}"
    );
}

/// #9584: a raised floor gets treads up from the open ground once its last room is taken off it, and loses them when the
/// room is put back: an edit of the floor alone, whose treads are on the open ground. So too in a thing that has another
/// floor with no room, 12 m off. After each edit the town equals the whole, in each class.
#[test]
fn a_raised_floors_last_room_taken_off_and_put_back_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = clear_row(&town_of(&w.text));
    let at = Vec3::new((x + 4) * M, 0, (z + 4) * M);
    for deck in [false, true] {
        let mut t = town_of(&w.text);
        t.prepare_classes(CLASSES).unwrap();
        let mut p = low_platform(&t, at, (2000, 2000), 300, 200);
        if deck {
            add_floor(
                &t,
                &mut p,
                new_id(&t, 200),
                new_id(&t, 203),
                (10_000, 14_000),
            );
        }
        apply(&mut t, &p);
        let (floor, room) = (new_id(&t, 201), new_id(&t, 202));
        assert!(treads(&t, floor, 300_000).is_empty(), "a room: no treads");
        for off in [true, false, true] {
            let p = room_change(&t, room, floor, (2000, 2000), off);
            let (whole, why, _) = apply(&mut t, &p);
            println!("a room off {off}, a deck {deck}: whole {whole} ({why:?})");
            assert_eq!(treads(&t, floor, 300_000).len(), if off { 4 } else { 0 });
            let mut w = whole_of(&t);
            let d = differences(&mut t, &mut w, 40);
            assert!(d.is_empty(), "a room off {off}, a deck {deck}: {d:?}");
        }
    }
}

/// #9743: a floor a step up or lower is ground cover once its last room is taken off, and a floor again when the room is
/// put back: cut in its own squares, as is the ground along a long cover it lies against, whose edge is a step too high
/// for a body but where the floor is. That stretch of edge is cut from end to end, so the cut reaches squares far from
/// the floor. So too, a post beside the long cover cuts one square. Such a strip runs on farther than the scene of the
/// squares cut reaches (4 m and twice the widest doorway, 44 m here): one that ended where that scene ends would run
/// up to a millimetre beside it. Nor does it matter that the same edit is of the long cover's own thing, on another floor
/// of it, which leaves that thing's part of the open ground as it was. After each edit the town equals the whole, in each
/// class.
#[test]
fn a_low_floors_last_room_taken_off_and_put_back_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let cz = 100;
    // The long cover's top is 200 mm over the ground under its middle, and 260 mm over it elsewhere.
    let text = with_terrain(&w.text, &|x, z| {
        if x.abs() <= 1 && (z - cz).abs() <= 1 {
            0
        } else {
            -60
        }
    });
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let kind = building_kinds(&t).0;
    let at = |x: i64| Vec3::new(x * M, 0, cz * M);
    let mut long = platform(&t, &kind, at(0), (110_000, 700), 200, 300);
    let Changes::Changes(made) = &mut long.effects[0].body else {
        unreachable!()
    };
    let Change::Create { pose, .. } = &mut made[0].change else {
        unreachable!()
    };
    pose.orientation = Quat::from_yaw_mdeg(700).unwrap();
    // The long cover's thing has a floor with a room as well, 20 m west of its middle and 3 m off the cover.
    let (deck, crate_) = (new_id(&t, 303), new_id(&t, 330));
    let (_, fk, rk) = building_kinds(&t);
    let about = || polygon(-21_500, -18_500, 3_000, 6_000);
    let surfaces = Value::Array(vec![Value::Array(vec![int(150), about()])]);
    let room_over = [(F_HEIGHT, int(2500)), (F_OUTLINE, about())];
    for (node, kind, on, more) in [
        (deck, fk, new_id(&t, 300), vec![(F_SURFACES, surfaces)]),
        (new_id(&t, 304), rk, deck, Vec::from(room_over)),
    ] {
        made.push(ChangeRec {
            change: Change::Create {
                node,
                kind,
                pose: under(on),
                audience: Audience::Everyone,
                fields: more.into_iter().chain([(F_LEVEL, int(0))]).collect(),
            },
            rest: Rest::new(),
        });
    }
    // These may widen the open ground, which is built whole. Its edge is high from x 7 m, where the short one ends.
    apply(&mut t, &long);
    let short = platform(&t, &kind, at(6), (1000, 2000), 150, 310);
    apply(&mut t, &short);
    let p = low_platform(&t, at(90), (1500, 2000), 150, 200);
    apply(&mut t, &p);
    let (floor, room) = (new_id(&t, 201), new_id(&t, 202));
    let equal = |t: &mut Town, p: &Part, what: &str| {
        let cut = rebuilt(t, p).0.cut_squares();
        let (whole, why, _) = apply(t, p);
        assert!(!whole, "{what}: cut alone ({why:?})");
        let mut w = whole_of(t);
        let d = differences(t, &mut w, 40);
        assert!(d.is_empty(), "{what}: {d:?}");
        cut
    };
    let square = |x: i64| (x * M).div_euclid(crate::ground::SQUARE * 1000) as i32;
    for off in [true, false, true] {
        let p = room_change(&t, room, floor, (1500, 2000), off);
        let cut = equal(&mut t, &p, &format!("a room off {off}"));
        assert!(
            cut.iter().any(|sq| sq.0 == square(8)),
            "a room off {off}: the long cover's edge is cut to its far end: {cut:?}"
        );
    }
    for off in [false, true] {
        let of_room = room_change(&t, room, floor, (1500, 2000), off);
        let of_deck = if off {
            part_on(&t, crate_, vec![Change::Remove { node: crate_ }])
        } else {
            crate_on(&t, crate_, deck, (-20_000, 4_500, 200))
        };
        let p = together(&t, [of_room, of_deck]);
        let what = format!("a room off {off}, and the long cover's thing changed");
        let cut = equal(&mut t, &p, &what);
        assert!(
            cut.iter().any(|sq| sq.0 == square(8)),
            "{what}: cut to its far end: {cut:?}"
        );
    }
    let post = boxes_at(&t, 320, &[(Vec3::new(24 * M, 0, (cz + 2) * M), 100, 100)]);
    let cut = equal(&mut t, &post, "a post by the long cover");
    assert!(
        cut.iter().all(|sq| sq.0 == square(24)),
        "a post cuts its own squares: {cut:?}"
    );
    for n in [320, 310, 200, 300] {
        let node = new_id(&t, n);
        let p = part_on(&t, node, vec![Change::Remove { node }]);
        let (whole, why, _) = apply(&mut t, &p);
        println!("{n} taken away: whole {whole} ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 40);
        assert!(d.is_empty(), "{n} taken away: {d:?}");
    }
}

/// #9584: a floor whose room is taken off while something stands along each of its edges reads as it did, with no
/// treads. Once a neighbour's crate at one edge is gone, an edit of that neighbour alone, the tread there comes.
#[test]
fn a_tread_kept_off_by_a_crate_when_the_room_went_comes_once_the_crate_is_gone() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let at = Vec3::new((x + 4) * M, 0, (z + 4) * M);
    let p = low_platform(&t, at, (2000, 2000), 300, 200);
    apply(&mut t, &p);
    // A low floor along its east edge, with a crate as long as that edge.
    let p = low_platform(
        &t,
        Vec3::new(at.x + 4100 * 1000, 0, at.z),
        (2000, 2000),
        150,
        210,
    );
    apply(&mut t, &p);
    let (floor, room, crate_) = (new_id(&t, 201), new_id(&t, 202), new_id(&t, 400));
    let p = crate_on(&t, crate_, new_id(&t, 211), (0, 0, 2000));
    apply(&mut t, &p);
    // A wall on the ground along each other edge, 50 mm off it.
    let walls = [
        (0, -2150, 2000, 100),
        (0, 2150, 2000, 100),
        (-2150, 0, 100, 2000),
    ];
    let made = walls
        .iter()
        .enumerate()
        .map(|(i, &(x, z, hx, hz))| Change::Create {
            node: new_id(&t, 410 + i as u64),
            kind: box_kind(&t),
            pose: on_ground(&t, Vec3::new(at.x + x * 1000, 0, at.z + z * 1000)),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                F_SOLIDS,
                Value::Array(vec![row(&[0, 0, hx, hz, 0, 0, 2000, 1, 0])]),
            )]),
        });
    let p = part(&t, made.collect());
    apply(&mut t, &p);
    let p = room_change(&t, room, floor, (2000, 2000), true);
    apply(&mut t, &p);
    let kept_off = treads(&t, floor, 300_000);
    assert!(
        kept_off.is_empty(),
        "no edge has room for one: {kept_off:?}"
    );
    let mut w = whole_of(&t);
    let set = differences(&mut t, &mut w, 40);
    let p = part_on(&t, crate_, vec![Change::Remove { node: crate_ }]);
    apply(&mut t, &p);
    assert_eq!(treads(&t, floor, 300_000).len(), 1, "the tread comes");
    let mut w = whole_of(&t);
    let gone = differences(&mut t, &mut w, 40);
    assert!(
        set.is_empty() && gone.is_empty(),
        "the room off: {set:?}; the crate gone: {gone:?}"
    );
}

/// The room `room` over [`low_platform`]'s whole floor, `half` its size (mm), taken off (`off`), or put back.
fn room_change(t: &Town, room: Id, floor: Id, half: (i64, i64), off: bool) -> Part {
    if off {
        return part_on(t, room, vec![Change::Remove { node: room }]);
    }
    let made = Change::Create {
        node: room,
        kind: building_kinds(t).2,
        pose: under(floor),
        audience: Audience::Everyone,
        fields: BTreeMap::from([
            (F_LEVEL, int(0)),
            (F_HEIGHT, int(2500)),
            (F_OUTLINE, polygon(-half.0, half.0, -half.1, half.1)),
        ]),
    };
    part_on(t, floor, vec![made])
}

/// A floor of no room more, `floor`, in the thing `b` that `p` makes: 300 mm up, 4 m deep, from `x0` to `x1` mm east.
fn add_floor(t: &Town, p: &mut Part, b: Id, floor: Id, (x0, x1): (i64, i64)) {
    let Changes::Changes(made) = &mut p.effects[0].body else {
        unreachable!()
    };
    let surfaces = Value::Array(vec![int(300), polygon(x0, x1, -2000, 2000)]);
    made.push(ChangeRec {
        change: Change::Create {
            node: floor,
            kind: building_kinds(t).1,
            pose: under(b),
            audience: Audience::Everyone,
            fields: BTreeMap::from([
                (F_LEVEL, int(0)),
                (F_SURFACES, Value::Array(vec![surfaces])),
            ]),
        },
        rest: Rest::new(),
    });
}

/// #8366: a step found by the neighbour's side alone. A small platform stands beside the middle of a long one's side:
/// the long side meets open ground past it and is no loose step, the small one's facing edge meets none and is. A
/// crate on the long floor where that step lands stops it, and taken away lets it begin: an edit of the long floor
/// alone, which cuts no square and holds no step that says who is near. At gaps from none to 2.8 m, in each class, the
/// town equals the whole after both.
#[test]
fn a_crate_where_a_neighbours_step_lands_stops_and_starts_it_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut fresh = town_of(&w.text);
    fresh.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&fresh);
    let sizes = || std::iter::once(Size::Standard).chain(CLASSES);
    // The classes and gaps (mm) in which taking the crate away joined the two, the long one holding no loose step.
    let mut by_theirs = Vec::new();
    for gap in [0, 10, 20, 30, 60, 100, 200, 400, 700, 1_400, 2_100, 2_800] {
        let mut t = fresh.copy().unwrap();
        let (long, small, crate_) = (new_id(&t, 200), new_id(&t, 210), new_id(&t, 400));
        let at = Vec3::new((x + 3) * M, 0, (z + 4) * M);
        let p = low_platform(&t, at, (2500, 4000), 150, 200);
        apply(&mut t, &p);
        let beside = Vec3::new(at.x + (2500 + gap + 1800) * 1000, 0, at.z);
        let p = low_platform(&t, beside, (1800, 1800), 150, 210);
        apply(&mut t, &p);
        let both = |t: &mut Town, size| {
            let b = class_of(t, size).basis;
            b.joined.contains(&long) && b.joined.contains(&small)
        };
        let p = crate_on(&t, crate_, new_id(&t, 201), (2000, 0, 500));
        let (whole, why, _) = apply(&mut t, &p);
        assert!(!whole, "gap {gap}: the crate is read alone ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 40);
        assert!(
            d.is_empty(),
            "gap {gap}, crate set: equals the whole: {d:?}"
        );
        let before: Vec<(Size, bool, bool)> = sizes()
            .map(|s| {
                let none = !class_of(&mut t, s).basis.steps.contains_key(&long);
                (s, both(&mut t, s), none)
            })
            .collect();
        let p = part_on(&t, crate_, vec![Change::Remove { node: crate_ }]);
        let (whole, why, _) = apply(&mut t, &p);
        assert!(!whole, "gap {gap}: its removal is read alone ({why:?})");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 40);
        assert!(
            d.is_empty(),
            "gap {gap}, crate taken: equals the whole: {d:?}"
        );
        for (s, was, none) in before {
            println!(
                "gap {gap} {s:?}: joined {was} then {}, the long one without a loose step: {none}",
                both(&mut t, s)
            );
            if none && !was && both(&mut t, s) {
                by_theirs.push((s, gap));
            }
        }
    }
    println!("joined by the small one's step alone: {by_theirs:?}");
    assert!(
        !by_theirs.is_empty(),
        "a step begins that only the neighbour's side tells of"
    );
}

/// A flight of stairs from a thing's lower floor: which way it runs (0: east, 1: west, 2: south, 3: north), where it
/// starts and how far it reaches from the thing's middle, and how high it rises, mm.
type Way = (usize, i64, i64, i64);

/// The unit of a [`Way`]'s direction.
fn toward(dir: usize) -> (i64, i64) {
    [(1, 0), (-1, 0), (0, 1), (0, -1)][dir]
}

/// `p` ([`platform`]'s part, its nodes numbered from `n`, its floor `y` mm up) with a flight `way` from its floor to a
/// floor of its own that has nothing to stand on: the flight's top can only land on another thing's floor
/// ([`crate::links::floor_joins`]). `foot`: the platform's floor has nothing to stand on either, so the flight starts on
/// the open ground. `boxed`: a box of the thing's own stands beside the flight.
fn with_way(t: &Town, mut p: Part, n: u64, y: i64, way: Way, (foot, boxed): (bool, bool)) -> Part {
    let (_, fk, _) = building_kinds(t);
    let (dir, from, to, rise) = way;
    let (dx, dz) = toward(dir);
    let (thing, lower, upper, link) = (
        new_id(t, n),
        new_id(t, n + 1),
        new_id(t, n + 3),
        new_id(t, n + 4),
    );
    let ty = Name::new("eden:stairs").unwrap();
    let flight = Value::Array(vec![
        link.to_value(),
        Value::Text(ty.clone()),
        int(1),
        int(1200),
        int(y),
        int(y + rise),
        Value::Array(vec![row(&[dx * from, dz * from]), row(&[dx * to, dz * to])]),
    ]);
    let Changes::Changes(made) = &mut p.effects[0].body else {
        unreachable!()
    };
    for c in made.iter_mut() {
        let Change::Create { node, fields, .. } = &mut c.change else {
            unreachable!()
        };
        if *node == lower {
            fields.insert(F_STAIRS, Value::Array(vec![flight.clone()]));
            if foot {
                fields.remove(&F_SURFACES);
            }
        } else if *node == thing && boxed {
            // 0.5 m to the side of the flight's middle: in the way of a wide body, not of a slim one.
            let (x, z) = (dx * to / 2 + dz * 1000, dz * to / 2 + dx * 1000);
            let solid = row(&[x, z, 200, 200, 0, 0, 1500, 1, 0]);
            fields.insert(F_SOLIDS, Value::Array(vec![solid]));
        }
    }
    for change in [
        Change::Create {
            node: upper,
            kind: fk,
            pose: under(thing),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_LEVEL, int(1))]),
        },
        Change::Link {
            link,
            ty,
            ends: [lower, upper],
            owner: replica::world_model::End::First,
            audience: Audience::Everyone,
        },
    ] {
        made.push(ChangeRec {
            change,
            rest: Rest::new(),
        });
    }
    p
}

/// The flights that land on another thing's floor, in every class.
fn flights_joined(t: &Town) -> usize {
    std::iter::once(&t.buildings)
        .chain(t.classes.values().map(|g| &g.buildings))
        .flat_map(|bs| bs.iter())
        .flat_map(|b| b.links.iter().map(move |l| (b, l)))
        .filter(|(b, l)| {
            l.kind == Kind::Stairs && l.ends[1].is_some_and(|e| !b.floors.contains_key(&e.floor))
        })
        .count()
}

/// #9451: a crate hung over the edge of its own platform stands where the platform's own tread lies. The edit is of the
/// platform's floor alone, and nobody stands beside it.
#[test]
fn a_crate_over_the_edge_of_its_own_platform_cuts_its_treads_back_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let kind = building_kinds(&t).0;
    let at = Vec3::new((x + 6) * M, 0, (z + 6) * M);
    let p = platform(&t, &kind, at, (2000, 2000), 300, 200);
    apply(&mut t, &p);
    let (floor, crate_) = (new_id(&t, 201), new_id(&t, 400));
    let before = treads(&t, floor, 300_000);
    let p = crate_held(&t, crate_, floor, (2000, 100, 0, 400));
    apply(&mut t, &p);
    assert_ne!(treads(&t, floor, 300_000), before, "a tread is cut back");
    let mut w = whole_of(&t);
    let set = differences(&mut t, &mut w, 40);
    let p = part_on(&t, crate_, vec![Change::Remove { node: crate_ }]);
    apply(&mut t, &p);
    let mut w = whole_of(&t);
    let taken = differences(&mut t, &mut w, 40);
    assert!(
        set.is_empty() && taken.is_empty(),
        "the crate set: equals the whole: {set:?}; taken: {taken:?}"
    );
}

/// A sheet, a floor that is one only while a part seated under it bears it and nothing lies over it, at `at` on the
/// open ground: 300 mm up, `half` mm each side; its nodes and its bearer's numbered from `n`. The bearer is seated in a
/// place of the ground's own, given it here, its kind made to admit a thing there: the kind an import writes for the
/// ground admits nothing in a slot, so no world made from one has such a sheet.
fn sheet_on_a_bearer(t: &mut Town, at: Vec3, half: (i64, i64), n: u64) {
    let (ground, mm) = (t.ground, |v: i64| v / 1000);
    let node = t.tree.node(t.tree.handle(ground).unwrap()).unwrap();
    let kind = node.kind().as_str().to_owned();
    let kind = t.doors.rules.kinds.get_mut(&kind);
    let admits = &mut kind.expect("the ground's kind").slots;
    admits.insert(1, ["thing".to_owned()].into_iter().collect());
    let slots = Value::Array(vec![row(&[1, mm(at.x), 0, mm(at.z), 0, 1])]);
    let set = Change::Set {
        node: ground,
        field: crate::ground::scene::F_SLOTS,
        to: slots,
        by: None,
    };
    let p = part(t, vec![set]);
    apply(t, &p);
    let mut pose = under(ground);
    (pose.frame.slot, pose.support) = (Some(1), Support::Slot);
    let bearer = Change::Create {
        node: new_id(t, n + 5),
        kind: box_kind(t),
        pose,
        audience: Audience::Everyone,
        fields: BTreeMap::from([(
            F_SOLIDS,
            Value::Array(vec![row(&[0, 0, 300, 300, 0, 0, 300, 1, 0])]),
        )]),
    };
    let p = part(t, vec![bearer]);
    apply(t, &p);
    let kind = building_kinds(t).0;
    let mut p = platform(t, &kind, at, half, 300, n);
    let Changes::Changes(made) = &mut p.effects[0].body else {
        unreachable!()
    };
    for c in made.iter_mut() {
        if let Change::Create { node, fields, .. } = &mut c.change
            && *node == new_id(t, n + 1)
        {
            fields.insert(crate::ground::scene::F_WHILE_JOINED, int(1));
        }
    }
    apply(t, &p);
}

/// Whether the sheet numbered from `n` ([`sheet_on_a_bearer`]) is ground now.
fn sheet_is_ground(t: &Town, n: u64) -> bool {
    let floor = t.tree.handle(new_id(t, n + 1));
    floor.is_some_and(|h| crate::ground::scene::braced(&t.tree, h))
}

/// #9451: a sheet beside a platform is no ground while a crate on that platform's floor hangs over it, and is ground
/// again once the crate is gone: an edit of the platform's floor alone. A deck stands on the sheet's other side, whose
/// tread keeps clear of the sheet only while that is a floor.
#[test]
fn a_sheet_under_a_crate_on_anothers_floor_is_ground_once_it_is_gone_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    let (x, z) = clear_row(&t);
    let at = Vec3::new((x + 8) * M, 0, (z + 5) * M);
    sheet_on_a_bearer(&mut t, at, (3000, 1500), 200);
    assert!(sheet_is_ground(&t, 200), "borne, and nothing over it");
    let beside = Vec3::new(at.x + 4_700_000, 0, at.z);
    let p = low_platform(&t, beside, (1500, 1500), 150, 210);
    apply(&mut t, &p);
    let kind = building_kinds(&t).0;
    // Further from the crate than a tread keeps clear: it is asked for the sheet's sake alone.
    let deck = Vec3::new(at.x - 5_000_000, 0, at.z);
    let p = platform(&t, &kind, deck, (1500, 1500), 250, 220);
    apply(&mut t, &p);
    // Read whole: the edits below are judged alone.
    let mut t = whole_of(&t);
    t.prepare_classes(CLASSES).unwrap();
    let (floor, crate_) = (new_id(&t, 211), new_id(&t, 400));
    let before = treads(&t, new_id(&t, 221), 250_000);
    let mut wrong = Vec::new();
    for turn in 0..2 {
        let p = crate_held(&t, crate_, floor, (-1700, 700, 0, 400));
        apply(&mut t, &p);
        assert!(!sheet_is_ground(&t, 200), "a crate hangs over it");
        assert_ne!(
            treads(&t, new_id(&t, 221), 250_000),
            before,
            "the deck beyond it has its tread there"
        );
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 40);
        if !d.is_empty() {
            wrong.push(format!("hung, turn {turn}: {d:?}"));
        }
        // From the town as a start reads it with the crate there, then from the town the edits left.
        if turn == 0 {
            t = whole_of(&t);
        }
        let p = part_on(&t, crate_, vec![Change::Remove { node: crate_ }]);
        apply(&mut t, &p);
        assert!(sheet_is_ground(&t, 200), "nothing over it again");
        let mut w = whole_of(&t);
        let d = differences(&mut t, &mut w, 40);
        if !d.is_empty() {
            wrong.push(format!("gone, turn {turn}: {d:?}"));
        }
    }
    assert!(wrong.is_empty(), "equals the whole: {wrong:?}");
}

/// #9451: what may move the foot of a flight that lands on nothing. A low box a body walks onto and a post are set in
/// turn along a 6 m flight, from 1.8 m before its foot to past its top, with the foot where the flight starts and with
/// it carried out by a post there: the town equals the whole each time, and nothing under the flight itself moves it.
#[test]
fn nothing_under_a_flight_that_lands_on_nothing_moves_its_foot() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let kind = building_kinds(&t).0;
    let at = Vec3::new((x + 5) * M, 0, (z + 6) * M);
    let p = platform(&t, &kind, at, (1000, 1000), 0, 200);
    let p = with_way(&t, p, 200, 0, (0, 0, 6000, 2400), (true, false));
    apply(&mut t, &p);
    let foot = |t: &Town| {
        let b = t.buildings.iter().find(|b| b.thing == new_id(t, 200));
        let b = b.expect("the flight's thing");
        assert_eq!(b.loose.len(), 1, "it lands on nothing");
        (b.loose[0].end.middle().x - at.x) / 1000
    };
    let (mut wrong, mut moved) = (Vec::new(), Vec::new());
    for carried in [false, true] {
        if carried {
            let p = boxes_at(&t, 300, &[(at, 150, 150)]);
            apply(&mut t, &p);
        }
        let stood = foot(&t);
        for (k, (dx, high)) in (-3..=11)
            .flat_map(|s| [(s * 600, 150), (s * 600, 2500)])
            .enumerate()
        {
            let set = new_id(&t, 310 + 40 * u64::from(carried) + k as u64);
            let n = 310 + 40 * u64::from(carried) + k as u64;
            let mut p = boxes_at(&t, n, &[(Vec3::new(at.x + dx * 1000, 0, at.z), 500, 500)]);
            let Changes::Changes(made) = &mut p.effects[0].body else {
                unreachable!()
            };
            if let Change::Create { fields, .. } = &mut made[0].change {
                let solid = row(&[0, 0, 500, 500, 0, 0, high, 1, 0]);
                fields.insert(F_SOLIDS, Value::Array(vec![solid]));
            }
            apply(&mut t, &p);
            if foot(&t) != stood {
                moved.push((dx, high, stood, foot(&t)));
            }
            let mut w = whole_of(&t);
            let d = differences(&mut t, &mut w, 20);
            if foot(&w) != foot(&t) || !d.is_empty() {
                wrong.push(format!("{high} mm at {dx}, foot {stood}: {d:?}"));
            }
            let p = part_on(&t, set, vec![Change::Remove { node: set }]);
            apply(&mut t, &p);
            assert_eq!(foot(&t), stood, "back once it is gone");
        }
    }
    println!("what moves the foot (at, height, from, to; mm): {moved:?}");
    assert!(wrong.is_empty(), "equals the whole: {wrong:?}");
    assert!(!moved.is_empty(), "something at the foot moves it");
    let edge = 500 + 280 + crate::ground::MARGIN;
    assert!(
        moved.iter().all(|m| m.0 <= edge),
        "nothing further up the flight does: {moved:?}"
    );
}

/// #9451: a flight whose foot is on the open ground and whose top lands on nothing stands on the ground as it is: a
/// post set at its foot, and taken away again, leaves the town a whole build leaves.
#[test]
fn the_foot_of_a_flight_that_lands_on_nothing_follows_the_ground() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let kind = building_kinds(&t).0;
    let at = Vec3::new((x + 6) * M, 0, (z + 6) * M);
    let p = platform(&t, &kind, at, (1000, 1000), 0, 200);
    let p = with_way(&t, p, 200, 0, (0, 0, 1500, 900), (true, false));
    apply(&mut t, &p);
    let flight = |t: &Town| {
        let b = t.buildings.iter().find(|b| b.thing == new_id(t, 200));
        let b = b.expect("the flight's thing");
        (format!("{:?} {:?}", b.links, b.loose), b.loose.len())
    };
    let before = flight(&t);
    assert_eq!(before.1, 1, "it lands on nothing: {}", before.0);
    let (mut moved, mut wrong) = (0, Vec::new());
    // Across the foot from its middle, and behind it (mm).
    for (k, (dx, dz)) in [(0, 0), (0, 400), (0, 700), (-300, 0), (-300, 400)]
        .into_iter()
        .enumerate()
    {
        let post = new_id(&t, 300 + k as u64);
        let at = Vec3::new(at.x + dx * 1000, 0, at.z + dz * 1000);
        let p = boxes_at(&t, 300 + k as u64, &[(at, 150, 150)]);
        apply(&mut t, &p);
        moved += usize::from(flight(&t) != before);
        let mut w = whole_of(&t);
        let set = differences(&mut t, &mut w, 40);
        let p = part_on(&t, post, vec![Change::Remove { node: post }]);
        apply(&mut t, &p);
        let mut w = whole_of(&t);
        let taken = differences(&mut t, &mut w, 40);
        if !set.is_empty() || !taken.is_empty() {
            wrong.push(format!(
                "a post at {dx}, {dz}: set {set:?}, taken {taken:?}"
            ));
        }
    }
    println!("{moved} posts of 5 change the flight's foot");
    assert!(wrong.is_empty(), "equals the whole: {wrong:?}");
    assert!(moved > 0, "a post at its foot moves it");
}

/// #9451: the ground at a flight's foot says whether the flight has room. A rail of the thing's own stands before the
/// foot, to one side. A post at the foot carries it out past the rail, and the flight has no room; it has again once
/// the post is gone. The town equals the whole after both.
#[test]
fn a_flight_with_no_room_for_a_post_at_its_foot_has_room_once_the_post_is_gone() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&w.text);
    // No world asks for the room check yet: this town is read with it.
    let d = Doors::new(t.doors.header.clone(), t.doors.rules.clone(), t.doors.next);
    t = Town::new_reading(t.tree.frozen(), t.ground, d, true).expect("the town");
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let kind = building_kinds(&t).0;
    let at = Vec3::new((x + 6) * M, 0, (z + 6) * M);
    let p = platform(&t, &kind, at, (1000, 1000), 0, 200);
    let mut p = with_way(&t, p, 200, 0, (0, 0, 1500, 900), (true, false));
    let Changes::Changes(made) = &mut p.effects[0].body else {
        unreachable!()
    };
    for c in made.iter_mut() {
        if let Change::Create { node, fields, .. } = &mut c.change
            && *node == new_id(&t, 200)
        {
            let rail = row(&[-500, 300, 50, 50, 0, 0, 1500, 1, 0]);
            fields.insert(F_SOLIDS, Value::Array(vec![rail]));
        }
    }
    // A floor to stand on: the room check reads a thing's boxes from such a floor. It is to the side and too high to
    // step from onto the ground, so the flight's foot is all the thing has there.
    let deck = Value::Array(vec![int(2000), polygon(-1000, 1000, -4500, -2500)]);
    made.push(ChangeRec {
        change: Change::Create {
            node: new_id(&t, 210),
            kind: building_kinds(&t).1,
            pose: under(new_id(&t, 200)),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(F_LEVEL, int(0)), (F_SURFACES, Value::Array(vec![deck]))]),
        },
        rest: Rest::new(),
    });
    apply(&mut t, &p);
    let kept = |t: &Town| {
        let b = t.buildings.iter().find(|b| b.thing == new_id(t, 200));
        let b = b.expect("the flight's thing");
        let flights = (b.loose.iter()).filter(|l| l.stair.is_some() && l.kept.is_none());
        (flights.count(), b.feet.len())
    };
    assert_eq!(kept(&t), (1, 0), "the flight has room");
    let p = boxes_at(&t, 300, &[(at, 150, 150)]);
    apply(&mut t, &p);
    let mut w = whole_of(&t);
    let set = differences(&mut t, &mut w, 40);
    assert_eq!(kept(&w), (0, 1), "with a post at its foot it has none");
    let post = new_id(&t, 300);
    let p = part_on(&t, post, vec![Change::Remove { node: post }]);
    apply(&mut t, &p);
    let mut w = whole_of(&t);
    let taken = differences(&mut t, &mut w, 40);
    assert_eq!(kept(&w), (1, 0), "and has room again without it");
    assert!(
        set.is_empty() && taken.is_empty(),
        "the post set: equals the whole: {set:?}; taken: {taken:?}"
    );
}

/// #11470: what is spread over level land is read again with the land and the water under it, and only there: a top as it
/// is laid, the land itself down in a hollow dug under it, a landing once a pond stands in the hollow, the land again
/// when the pond is gone. After each edit the town equals one built whole.
#[test]
fn i11470_a_hollow_and_a_pond_made_under_what_is_spread_equal_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&with_terrain(&w.text, &|_, _| 0));
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let (cx, cz) = (x + 8, z + 6);
    let kind = building_kinds(&t).0;
    let mut sheet = platform(
        &t,
        &kind,
        Vec3::new(cx * M, 0, cz * M),
        (8000, 6000),
        15,
        40,
    );
    let Changes::Changes(made) = &mut sheet.effects[0].body else {
        unreachable!()
    };
    let Change::Create { fields, .. } = &mut made[0].change else {
        unreachable!()
    };
    fields.insert(F_OUTLINE, polygon(-8000, 8000, -6000, 6000));
    let high = |t: &Town| {
        let frame = Frame {
            node: t.ground,
            slot: None,
        };
        let (at, who) = (Vec3::new(cx * M, 0, cz * M), Id::new(Scope([0x77; 16]), 2));
        let body = t.surfaces[&t.ground].place(who.unwrap(), frame, at, Quat::IDENTITY);
        body.map(|b| b.pose.position.y / 1000).ok()
    };
    let step = |t: &mut Town, what: &str, p: &Part, want: i64| {
        let (whole, why, _) = apply(t, p);
        assert!(!whole, "{what} is cut where it changes ({why:?})");
        let mut w = whole_of(t);
        assert_eq!((high(t), high(&w)), (Some(want), Some(want)), "{what}");
        let d = differences(t, &mut w, 100);
        assert!(d.is_empty(), "{what}: equals the whole: {d:?}");
    };
    step(&mut t, "the sheet laid", &sheet, 15);
    let (hollow, _) = landform(&t, 50, (cx, cz), 5, -1_500, None);
    step(&mut t, "a hollow dug under it", &hollow, -1_500);
    let (pond, _) = landform(&t, 51, (cx, cz), 4, -200, Some(-100));
    step(&mut t, "a pond in the hollow", &pond, 15);
    let node = new_id(&t, 51);
    let gone = part_on(&t, node, vec![Change::Remove { node }]);
    step(&mut t, "the pond gone, its bed left", &gone, -1_700);
}

/// #8366: many edits in a row, drawn at random, on low platforms close beside each other over a terrain: one is placed,
/// moved, or removed, a crate is set on one's floor or taken off it, or a hill or a pond is made among them, and many
/// are undone. Their open edges step onto a neighbour's floor when it comes near and stop when it goes, at gaps from
/// none to 2.8 m and across the squares' lines. A crate where a neighbour's step lands stops that
/// step, and no square of the open ground tells: the neighbour is found by its loose steps alone. An edit reads only
/// the buildings a step may join, so after each edit and each undo the town must equal the one built whole, in every
/// class: its joins, what the next edit reads, and 40 routes.
///
/// Every other seed draws raised floors instead, with flights of stairs from one's floor up to another's and from the
/// open ground onto one, and posts set on the ground between them (#9451: a crate on one's floor cuts back the treads
/// of the floor beside it, and a flight that lands on nothing has its foot on the ground all the same).
/// `RANDOM_EDITS` and `RANDOM_SEED` make a longer run of it.
#[test]
fn random_edits_of_platforms_and_land_and_their_undos_equal_the_whole() {
    random_edits(0x8366);
}

/// The same with raised floors, flights between them and posts among them.
#[test]
fn random_edits_of_raised_floors_flights_and_posts_and_their_undos_equal_the_whole() {
    random_edits(0x8367);
}

/// [`random_edits_of_platforms_and_land_and_their_undos_equal_the_whole`], drawn from `seed`.
fn random_edits(seed: u64) {
    /// Where, half its size, how high its floor is, and its flight.
    type Spec = (Vec3, (i64, i64), i64, Option<(Way, bool)>);
    /// Platforms first, then flights that start on the open ground, then posts.
    const PLATFORMS: usize = 6;
    const FLIGHTS: usize = 3;
    const POSTS: usize = 3;
    let number = |name: &str, or: u64| {
        let v = std::env::var(name).ok();
        v.map_or(or, |v| v.parse().expect("a number"))
    };
    let edits = number("RANDOM_EDITS", 40);
    let mut seed = number("RANDOM_SEED", seed);
    // An even seed draws floors a stride up at most, with crates on them; an odd one higher floors, which have treads,
    // with flights and posts, and crates too.
    let tall = !seed.is_multiple_of(2);
    let mut draw = move |n: i64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as i64).rem_euclid(n)
    };
    let w = testworld::generate(1, 0).expect("the test world");
    let text = with_terrain(&w.text, &|x, z| 15 * ((x + 2 * z).rem_euclid(5) - 2));
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let (x0, z0) = clear_row(&t);
    let kind = building_kinds(&t).0;
    let joined = |t: &Town| -> Vec<(Size, Id)> {
        let standard = t.basis.joined.iter().map(|id| (Size::Standard, *id));
        let others = t.classes.iter();
        standard
            .chain(others.flat_map(|(s, g)| g.basis.joined.iter().map(|id| (*s, *id))))
            .collect()
    };
    let node = |t: &Town, k: usize| new_id(t, 200 + 10 * k as u64);
    let place = |t: &Town, k: usize, (at, half, y, way): Spec| {
        let n = 200 + 10 * k as u64;
        if k >= PLATFORMS + FLIGHTS {
            return boxes_at(t, n, &[(at, half.0, half.1)]);
        }
        if !tall {
            return low_platform(t, at, half, y, n);
        }
        let p = platform(t, &kind, at, half, y, n);
        match way {
            Some((way, boxed)) => with_way(t, p, n, y, way, (k >= PLATFORMS, boxed)),
            None => p,
        }
    };
    let take = |t: &Town, k: usize| {
        let node = node(t, k);
        part_on(t, node, vec![Change::Remove { node }])
    };
    let shift = |t: &Town, k: usize, at: Vec3| {
        let node = node(t, k);
        let from = Frame {
            node: t.ground,
            slot: None,
        };
        let pose = on_ground(t, at);
        part_on(t, node, vec![Change::Reparent { node, from, pose }])
    };
    let crates = |t: &Town, k: usize| new_id(t, 400 + k as u64);
    let floor = |t: &Town, k: usize| new_id(t, 201 + 10 * k as u64);
    // A crate on platform `k`'s floor: its middle (mm, from the thing's), its foot's height among it, and its half size.
    let load =
        |t: &Town, k: usize, c: (i64, i64, i64, i64)| crate_held(t, crates(t, k), floor(t, k), c);
    let unload = |t: &Town, k: usize| {
        let node = crates(t, k);
        part_on(t, node, vec![Change::Remove { node }])
    };
    // The room over platform `k`'s floor taken off, or put on it (#9584).
    let room = |t: &Town, k: usize, half: (i64, i64), off: bool| {
        room_change(t, new_id(t, 202 + 10 * k as u64), floor(t, k), half, off)
    };
    let mut there: [Option<Spec>; PLATFORMS + FLIGHTS + POSTS] = [None; _];
    // Whether platform `k` has its room: a low one is placed with it, a tall one without.
    let mut roomed = [!tall; PLATFORMS + FLIGHTS + POSTS];
    // Rooms taken off and put on.
    let mut rooms = (0, 0);
    let mut loaded: [Option<(i64, i64, i64, i64)>; PLATFORMS + FLIGHTS + POSTS] = [None; _];
    let slots = if tall { there.len() } else { PLATFORMS } as i64;
    // Edits of a floor alone after which steps join otherwise.
    let mut by_crate = 0;
    let (mut begun, mut stopped, mut local, mut whole_builds) = (0, 0, 0, 0);
    // Edits after which another number of flights lands on another thing's floor.
    let mut flights = 0;
    // With higher floors a sheet lies among them, ground only while no crate hangs over it, and the edits that make it
    // ground or stop it.
    let sheet = Vec3::new((x0 + 11) * M, 0, (z0 + 6) * M);
    let mut sheets = 0;
    if tall {
        sheet_on_a_bearer(&mut t, sheet, (1200, 1200), 500);
    }
    for n in 0..edits {
        let k = draw(slots) as usize;
        let (flight, post) = (
            (PLATFORMS..PLATFORMS + FLIGHTS).contains(&k),
            k >= PLATFORMS + FLIGHTS,
        );
        let half = if post {
            (100 + draw(4) * 100, 100 + draw(4) * 100)
        } else {
            (1000 + draw(26) * 100, 1000 + draw(26) * 100)
        };
        // Anywhere in the row, or beside another platform: up to 2.8 m from its edge, as far as a giant's step.
        let other = there[draw(PLATFORMS as i64) as usize].filter(|_| draw(4) > 0);
        // A flight that stands is moved as it runs; another runs toward the platform it is set beside.
        let run = 600 + draw(20) * 100;
        let mut dir = match there[k].and_then(|s| s.3) {
            Some(((dir, _, to, _), _)) if flight => (dir, to),
            _ => (draw(4) as usize, run),
        };
        let mut gap = draw(29) * 100;
        let a = match other {
            Some((at, h, ..)) => {
                let along = (draw(31) - 15) * 100;
                // How far its middle is from the platform's edge.
                let off = if flight {
                    gap = draw(9) * 100 - 200;
                    [dir.1 + gap; 2]
                } else {
                    [gap + half.0, gap + half.1]
                };
                let (ux, uz) = toward(dir.0);
                let (dx, dz) = if ux != 0 {
                    (-ux * (h.0 + off[0]), along)
                } else {
                    (along, -uz * (h.1 + off[1]))
                };
                let (x, z) = (at.x / 1000 + dx - x0 * 1000, at.z / 1000 + dz - z0 * 1000);
                (x.clamp(0, 22_000), z.clamp(0, 12_000))
            }
            None => (draw(200) * 100, draw(120) * 100),
        };
        let a = Vec3::new((x0 * 1000 + a.0) * 1000, 0, (z0 * 1000 + a.1) * 1000);
        let b = (x0 + draw(20), z0 + draw(12));
        let y = if tall {
            150 + draw(7) * 100
        } else {
            100 + draw(3) * 50
        };
        // Up to the platform beside it, give or take less than a step, or to nowhere in particular.
        // A platform no higher than a step is ground cover, so a flight from it would start on the open ground.
        let goal = other.map_or(300 + draw(6) * 100, |o| o.2) + (draw(5) - 2) * 50;
        let way = if flight {
            Some(((dir.0, 0, dir.1, goal.max(200)), false))
        } else if tall && !post && goal > y && y >= 350 && draw(2) == 0 {
            let edge = if dir.0 < 2 { half.0 } else { half.1 };
            dir.1 = edge + gap + draw(5) * 100;
            Some(((dir.0, edge - 500, dir.1.max(edge), goal - y), draw(3) == 0))
        } else {
            None
        };
        let spec = (a, half, if flight { 0 } else { y }, way);
        let was = there[k];
        let (had, had_room) = (loaded[k], roomed[k]);
        let (_, rows) = tile_rows(&t);
        // The edit, and what undoes it once it is made.
        type Undo<'a> = Box<dyn Fn(&Town) -> Part + 'a>;
        let (what, p, undo): (&str, Part, Undo<'_>) = match (draw(9), was) {
            (0, _) => {
                let water = (draw(2) == 0).then_some(-200);
                let h = if water.is_some() { -900 } else { 1_500 };
                let r = 3 + draw(4);
                let (p, _) = landform(&t, 1000 + n, b, r, h, water);
                (
                    if water.is_some() { "pond" } else { "hill" },
                    p,
                    Box::new(move |t| unlandform(t, new_id(t, 1000 + n), rows.clone())),
                )
            }
            (_, None) => {
                (there[k], roomed[k]) = (Some(spec), !tall);
                ("placed", place(&t, k, spec), Box::new(|t| take(t, k)))
            }
            (1..=4, Some(s)) if k < PLATFORMS => match had {
                Some(c) => {
                    loaded[k] = None;
                    ("unloaded", unload(&t, k), Box::new(move |t| load(t, k, c)))
                }
                None => {
                    // By one of its four edges, where a neighbour's step may land.
                    let (h, sign) = (150 + draw(4) * 100, if draw(2) == 0 { 1 } else { -1 });
                    let edge = |half: i64, by: i64| sign * (half - h - by).max(0);
                    let c = if tall && draw(3) == 0 {
                        // Hung over the sheet, wherever the platform stands.
                        let mut mm = |a: i64, b: i64| (a - b) / 1000 + (draw(21) - 10) * 100;
                        (mm(sheet.x, s.0.x), 700, mm(sheet.z, s.0.z), h)
                    } else if draw(2) == 0 {
                        let x = edge(s.1.0, draw(6) * 100);
                        (x, 0, (draw(21) - 10) * (s.1.1 - h).max(0) / 10, h)
                    } else {
                        let z = edge(s.1.1, draw(6) * 100);
                        ((draw(21) - 10) * (s.1.0 - h).max(0) / 10, 0, z, h)
                    };
                    loaded[k] = Some(c);
                    ("loaded", load(&t, k, c), Box::new(|t| unload(t, k)))
                }
            },
            (5, Some(s)) => {
                (there[k], loaded[k]) = (None, None);
                ("removed", take(&t, k), Box::new(move |t| place(t, k, s)))
            }
            (8, Some(s)) if k < PLATFORMS => {
                roomed[k] = !had_room;
                (
                    if had_room { "room off" } else { "room on" },
                    room(&t, k, s.1, had_room),
                    Box::new(move |t| room(t, k, s.1, !had_room)),
                )
            }
            (_, Some(s)) => {
                there[k] = Some((a, s.1, s.2, s.3));
                (
                    "moved",
                    shift(&t, k, a),
                    Box::new(move |t| shift(t, k, s.0)),
                )
            }
        };
        // A landform is always undone, so the ground stays as the platforms were placed on.
        let undone = matches!(what, "pond" | "hill") || draw(3) == 0;
        for back in [false, true] {
            if back && !undone {
                continue;
            }
            let before = joined(&t);
            let before_flights = flights_joined(&t);
            let before_sheet = sheet_is_ground(&t, 500);
            let p = if back { undo(&t) } else { p.clone() };
            let (whole, why, _) = apply(&mut t, &p);
            if whole {
                whole_builds += 1;
                println!("edit {n} ({what}, undone {back}) built whole: {why:?}");
            } else {
                local += 1;
            }
            match (what, back) {
                ("room off", false) | ("room on", true) => rooms.0 += 1,
                ("room off", true) | ("room on", false) => rooms.1 += 1,
                _ => {}
            }
            let after = joined(&t);
            by_crate += usize::from(what.ends_with("loaded") && before != after);
            flights += usize::from(flights_joined(&t) != before_flights);
            sheets += usize::from(sheet_is_ground(&t, 500) != before_sheet);
            begun += usize::from(after.iter().any(|j| !before.contains(j)));
            stopped += usize::from(before.iter().any(|j| !after.contains(j)));
            let mut w = whole_of(&t);
            let d = differences(&mut t, &mut w, 40);
            assert!(
                d.is_empty(),
                "edit {n} ({what} {k}, undone {back}) equals the whole: {d:?}; platforms {there:?}, crates {loaded:?}, rooms {roomed:?}"
            );
        }
        if undone {
            there[k] = was;
            // A platform placed again after its removal comes without its crate.
            loaded[k] = had.filter(|_| what != "removed");
            // And as it was first placed: a low one with its room, a tall one without.
            roomed[k] = if what == "removed" { !tall } else { had_room };
        }
    }
    println!(
        "{local} edits and undos cut alone, {whole_builds} built whole; steps began to join in {begun}, stopped in {stopped}, {by_crate} of them for a crate; flights land otherwise in {flights}; the sheet comes or goes in {sheets}; rooms off and on {rooms:?}"
    );
    assert!(local > whole_builds, "most are cut alone");
    assert!(
        by_crate > 0 || tall || edits < 200,
        "a crate begins or stops a neighbour's step"
    );
    assert!(
        flights > 0 || !tall || edits < 200,
        "a flight begins or stops landing on another's floor"
    );
    assert!(
        sheets > 1 || !tall || edits < 200,
        "a crate over the sheet stops it being ground, and one gone lets it be"
    );
    assert!(
        rooms.0 > 0 && rooms.1 > 0 || edits < 200,
        "rooms are taken off and put on"
    );
    assert!(
        begun > 0 && stopped > 0,
        "steps begin ({begun}) and stop ({stopped}) joining a neighbour"
    );
}

/// #8713: a pond dug in a terrain tile a building stands in, squares away from the building, leaves the town a whole
/// build leaves, and so does its undo. The cut about the pond never cuts the building's other squares again, so a
/// whole build may cut them only from the ground under them. It did not: whether a wall was cut against the terrain
/// was read from the lowest sample of the tiles it stands in (#8397), which the pond lowers.
#[test]
fn a_pond_dug_in_a_tile_a_building_stands_in_squares_away_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let text = with_terrain(&w.text, &|x, z| 40 * ((x + 2 * z).rem_euclid(9) - 4));
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    // A seam between two tiles (16 m a side, as the squares are) in the clear row, which the building's side walls
    // cross: turned 20° so that no wall lies along the grid.
    let seam = (x + 8).div_euclid(16) * 16 + 16;
    let west = (seam / 16 - 1) as i32;
    let before = t.basis.open.squares.clone();
    let b = building_turned(&t, Vec3::new((seam - 2) * M, 0, (z + 4) * M), 20_000);
    apply(&mut t, &b);
    assert!(
        before
            .iter()
            .any(|(sq, p)| sq.0 == west && t.basis.open.squares.get(sq) != Some(p)),
        "the building's walls stand on a square west of the seam"
    );
    // The pond is judged against a town built whole with the building in it.
    let mut t = whole_of(&t);
    let (_, rows) = tile_rows(&t);
    // 2.5 m deep at its middle, 12 m east of the seam: more than a body's height below the walls' feet.
    let (p, tiles) = landform(&t, 60, (seam + 12, z + 4), 3, -2_500, Some(-200));
    assert!(tiles > 0, "the pond changes the tiles");
    let (r, _) = rebuilt(&t, &p);
    assert!(
        !r.whole() && r.whole_classes().is_empty(),
        "the pond is cut where the tiles differ, not whole"
    );
    let cut = r.cut_squares();
    assert!(
        !cut.is_empty() && cut.iter().all(|sq| sq.0 > west),
        "the pond cuts its own squares, none west of the seam: {cut:?}"
    );
    t.install(r, &p)
        .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
    let mut wt = whole_of(&t);
    let d = differences(&mut t, &mut wt, 300);
    assert!(d.is_empty(), "the pond: the town equals the whole: {d:?}");
    let u = unlandform(&t, new_id(&t, 60), rows);
    let (whole, why, _) = apply(&mut t, &u);
    assert!(
        !whole,
        "the pond undone is cut where the tiles differ, not whole ({why:?})"
    );
    let mut wt = whole_of(&t);
    let d = differences(&mut t, &mut wt, 300);
    assert!(
        d.is_empty(),
        "the pond undone: the town equals the whole: {d:?}"
    );
}

/// Each difference between two towns in how they number what they hold, in every class: each surface's pieces in their
/// order, the open ground's layout, the route map's pieces, portals and links, and the pieces each link's ends lie on.
fn numbered_differently(a: &mut Town, b: &mut Town) -> Vec<String> {
    let mut out = Vec::new();
    let sizes: Vec<Size> = std::iter::once(Size::Standard)
        .chain(a.classes.keys().copied())
        .collect();
    for size in sizes {
        let (x, y) = (class_of(a, size), class_of(b, size));
        let surfaces = |c: &Class<'_>| -> Vec<(Id, String)> {
            let of = c.surfaces.iter();
            of.map(|(n, s)| (*n, format!("{:?}", s.pieces()))).collect()
        };
        if surfaces(&x) != surfaces(&y) {
            out.push(format!("{size:?}: a surface's pieces"));
        }
        let (l, m) = (&x.basis.layout, &y.basis.layout);
        if (l.count, &l.squares) != (m.count, &m.squares) {
            out.push(format!("{size:?}: the open ground's layout"));
        }
        let pieces = |m: &Map| -> Vec<String> {
            let each = (0..m.counts().0 as u32).map(|q| {
                let at = m.patch_of(q);
                format!(
                    "{:?} {:?} {} {:?}",
                    at.node,
                    at.square,
                    at.version,
                    m.piece(q)
                )
            });
            each.collect()
        };
        if x.map.counts() != y.map.counts() || pieces(x.map) != pieces(y.map) {
            out.push(format!("{size:?}: the map's pieces"));
        }
        let links = |m: &Map| -> Vec<String> {
            let rows = m.links().into_iter().zip(m.link_pieces());
            rows.map(|(l, on)| format!("{:?} {on:?}", l.id)).collect()
        };
        if links(x.map) != links(y.map) {
            out.push(format!("{size:?}: the pieces the links' ends lie on"));
        }
    }
    out
}

/// `p` on the walkers' town `t` and the edit checker's `checker`, two towns on one basis: the ground the guard cut on
/// the checker's, handed on to both as an edit's and an undo's is (#3743, #8714). Each then holds what a third, with
/// the same part cut afresh, holds, under the same numbers, and what a town built whole holds.
fn handed_on(t: &mut Town, checker: &mut Town, p: &Part, what: &str) -> Vec<(i32, i32)> {
    use crate::edit::{PlannedMap, safety};
    let known = safety::Known::of(checker);
    let (_, _, r) =
        safety::guard_kept_classes(&checker.tree, &checker.doors.header, p, &known, CLASSES)
            .expect("the guard");
    let kept = PlannedMap::of(p.clone(), &known, r)
        .reuse(p, t.ground, &t.versions, &t.basis())
        .expect("the guard's ground is for this part on this basis");
    let squares = kept.cut_squares();
    let (fresh, _) = rebuilt(t, p);
    let mut other = t.duplicate();
    other.install(fresh, p).unwrap();
    let mine = kept.copy();
    t.install(kept, p).unwrap();
    checker.install(mine, p).unwrap();
    for (who, town) in [("the walkers'", &mut *t), ("the checker's", &mut *checker)] {
        let mut d = numbered_differently(town, &mut other);
        d.extend(differences(town, &mut other, 300));
        assert!(d.is_empty(), "{what}: {who} town and a fresh cut: {d:?}");
    }
    let d = differences(t, &mut whole_of(t), 300);
    assert!(d.is_empty(), "{what}: the town equals the whole: {d:?}");
    assert!(
        t.basis().same(&checker.basis()) && !t.basis().same(&other.basis()),
        "{what}: the two towns share the ground handed on, and it is not the fresh one"
    );
    squares
}

/// #8714: the ground an undo's guard cut, handed on to the walkers' town and the checker's, is the one a fresh cut
/// gives: the same pieces under the same numbers, the same joins between squares, headroom, flags and routes, in every
/// class. Beside a building and under a roof, each across a seam between squares, where a cut reads its neighbours; and
/// the edit right after the undo, on the basis the undo handed on, too.
#[test]
fn a_ground_handed_on_by_an_undo_is_the_one_a_fresh_cut_gives() {
    let w = testworld::generate(1, 0).expect("the test world");
    let mut t = town_of(&with_terrain(&w.text, &|_, _| 0));
    t.prepare_classes(CLASSES).unwrap();
    let (x, z) = clear_row(&t);
    let seam = (x + 8).div_euclid(16) * 16 + 16;
    let p = building_turned(&t, Vec3::new((seam - 2) * M, 0, (z + 4) * M), 20_000);
    apply(&mut t, &p);
    // A roof 1.9 m up from x 7 to 19 m, over the seam at 16 m.
    let roof = Change::Create {
        node: new_id(&t, 712),
        kind: box_kind(&t),
        pose: on_ground(&t, Vec3::new(7 * M, 0, -88 * M)),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(
            F_SOLIDS,
            Value::Array(vec![row(&[6000, 0, 6000, 1200, 0, 1900, 2000, 1, 0])]),
        )]),
    };
    let p = part(&t, vec![roof]);
    apply(&mut t, &p);
    let mut checker = t.duplicate();
    let under = (13, -88);
    let spots = [
        ("beside a building", (seam + 9, z + 4), 8, 1_500, seam + 16),
        ("under a roof", under, 5, 400, 16),
    ];
    for (k, (what, at, r, h, edge)) in spots.into_iter().enumerate() {
        let n = 80 + 2 * k as u64;
        let (_, rows) = tile_rows(&t);
        let (hill, _) = landform(&t, n, at, r, h, None);
        let holds = |t: &Town| t.surfaces[&t.ground].holds([at.0 * M, at.1 * M]);
        assert!(
            holds(&t),
            "{what}: a body stands at the hill's middle before"
        );
        handed_on(&mut t, &mut checker, &hill, &format!("a hill {what}"));
        // Under the roof the hill leaves a body no headroom, and its undo gives it back.
        assert_eq!(holds(&t), at != under, "{what}: on the hill");
        let undo = unlandform(&t, new_id(&t, n), rows);
        let cut = handed_on(
            &mut t,
            &mut checker,
            &undo,
            &format!("a hill {what} undone"),
        );
        assert!(holds(&t), "{what}: where the hill stood, undone");
        let east = edge.div_euclid(16) as i32;
        assert!(
            cut.iter().any(|sq| sq.0 == east) && cut.iter().any(|sq| sq.0 == east - 1),
            "{what}: the undo cuts both sides of the seam: {cut:?}"
        );
        let (pond, _) = landform(&t, n + 1, at, 3, -900, Some(-200));
        let what = format!("a pond {what} right after the undo");
        handed_on(&mut t, &mut checker, &pond, &what);
    }
}

#[test]
fn headroom_recut_across_a_roof_keeps_the_distant_square_clear() {
    let w = testworld::generate(1, 0).unwrap();
    let mut t = town_of(&with_terrain(&w.text, &|_, _| 0));
    let z = -88i64;
    // The solid runs from 7 to 19 m across x=16. Raise the sample at
    // its centre, away from its anchor. The child itself stays unchanged.
    let p = part(
        &t,
        vec![Change::Create {
            node: new_id(&t, 712),
            kind: box_kind(&t),
            pose: on_ground(&t, Vec3::new(7 * M, 0, z * M)),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                F_SOLIDS,
                Value::Array(vec![row(&[6000, 0, 6000, 1200, 0, 1900, 2000, 1, 0])]),
            )]),
        }],
    );
    apply(&mut t, &p);
    let (side, rows) = tile_rows(&t);
    let (raised, count) = bumped(side, &rows, &|x, zm| {
        if (x, zm) == (13_000, z * 1000) {
            200
        } else {
            0
        }
    });
    assert_eq!(count, 1);
    assert!(t.surfaces[&t.ground].holds([13 * M, z * M]));
    for (to, clear) in [(raised, false), (Value::Array(rows), true)] {
        let p = part(
            &t,
            vec![Change::Set {
                node: t.ground,
                field: crate::ground::scene::F_TILES,
                to,
                by: None,
            }],
        );
        let (r, _) = rebuilt(&t, &p);
        assert_eq!(r.cut_squares(), vec![(0, z.div_euclid(16) as i32)]);
        t.install(r, &p).unwrap();
        let cold = whole_of(&t);
        for town in [&t, &cold] {
            let on = &town.surfaces[&town.ground];
            assert_eq!(on.holds([13 * M, z * M]), clear);
            for x in [12, 14, 17] {
                assert!(on.holds([x * M, z * M]), "x={x}");
            }
        }
        assert!(t.basis.open.squares == cold.basis.open.squares);
    }
}

#[test]
fn headroom_refuses_a_step_down_before_registering_the_crossing() {
    use replica::kinds::sizes::Build;
    let (mut t, deck, (x, z)) = with_low_floor_at(50);
    // A 1900 mm overhang just outside the edge of the 50 mm floor.
    // The open-ground end under it lies 341 mm out from the edge.
    let p = part(
        &t,
        vec![Change::Create {
            node: new_id(&t, 713),
            kind: box_kind(&t),
            pose: on_ground(&t, Vec3::new(x * M + 8_480_000, 0, z * M + 4 * M)),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                F_SOLIDS,
                Value::Array(vec![row(&[0, 0, 1000, 1500, 0, 1900, 2000, 1, 0])]),
            )]),
        }],
    );
    apply(&mut t, &p);
    let (link, near) = steps_onto_ground(&t, deck)
        .into_iter()
        .find_map(|id| {
            let l = find_link(&t.link_at, &t.buildings, id)?;
            let near = l.ends.iter().flatten().find(|e| e.floor != t.ground)?;
            let far = l.ends.iter().flatten().find(|e| e.floor == t.ground)?;
            (far.middle().x >= (x + 7) * M).then_some((id, *near))
        })
        .expect("an outward step");
    let who = new_id(&t, 714);
    let frame = Frame {
        node: near.floor,
        slot: None,
    };
    for (build, fits) in [
        (
            Build {
                height_mm: 1950,
                ..Build::STANDARD
            },
            false,
        ),
        (Build::STANDARD, true),
    ] {
        let body = t.surfaces[&near.floor]
            .place_built(who, frame, near.middle(), Quat::IDENTITY, build)
            .unwrap();
        let crossing = t.track(&body, link, M, 0);
        if fits {
            let track = crossing.unwrap().unwrap();
            assert_eq!(track.to, t.ground);
            assert!(track.arrive.unwrap().x >= (x + 7) * M);
        } else {
            assert_eq!(crossing.unwrap_err().name, "link-end-off-ground");
            assert!(!t.crossings.contains_key(&who));
        }
    }
}

#[test]
fn headroom_rejects_a_persistent_roof_over_a_runners_live_landing() {
    use crate::host::Runner;
    use replica::bodies::{Class, Family, Resource};
    use replica::kinds::sizes::Build;
    let (mut t, deck, (x, z)) = with_low_floor_at(50);
    let roof = |t: &Town, height: i64, whole: bool, z_mm: i64| {
        let mut changes = vec![Change::Create {
            node: new_id(t, 715),
            kind: box_kind(t),
            pose: on_ground(t, Vec3::new(x * M + 8_480_000, 0, z * M + z_mm * 1000)),
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                F_SOLIDS,
                Value::Array(vec![row(&[
                    0,
                    0,
                    1000,
                    1500,
                    0,
                    height,
                    height + 100,
                    1,
                    0,
                ])]),
            )]),
        }];
        if whole {
            changes.push(Change::Set {
                node: t.ground,
                field: F_SOLIDS,
                to: Value::Array(vec![]),
                by: None,
            });
        }
        part(t, changes)
    };
    let (link, near) = steps_onto_ground(&t, deck)
        .into_iter()
        .find_map(|id| {
            let l = find_link(&t.link_at, &t.buildings, id)?;
            let near = l.ends.iter().flatten().find(|e| e.floor != t.ground)?;
            let far = l.ends.iter().flatten().find(|e| e.floor == t.ground)?;
            (far.middle().x >= (x + 7) * M).then_some((id, *near))
        })
        .unwrap();
    let body_id = new_id(&t, 716);
    let build = Build {
        height_mm: 1950,
        ..Build::STANDARD
    };
    let body = t.surfaces[&near.floor]
        .place_built(
            body_id,
            Frame {
                node: near.floor,
                slot: None,
            },
            near.middle(),
            Quat::IDENTITY,
            build,
        )
        .unwrap();
    let family = || Family {
        name: Name::new("souls:humanoid").unwrap(),
        resources: ["souls:leg-left", "souls:leg-right"]
            .map(|n| Resource {
                name: Name::new(n).unwrap(),
                class: Class::Locomotion,
                slot: None,
            })
            .to_vec(),
    };
    let mut run = Runner::new(50_000);
    run.controller.add_built(family(), body, build).unwrap();
    let goal = Vec3::new((x + 10) * M, 0, (z + 4) * M);
    let legs = t.plan(&body, t.ground, goal).unwrap();
    assert!(legs.iter().any(|l| l.link == Some(link)));
    let route = skills::route::Route::new(
        legs.iter()
            .map(|l| skills::route::Leg {
                link: l.link,
                to: l.to,
            })
            .collect(),
        M,
        run.tick,
    );
    run.start(body_id, Box::new(route)).unwrap();
    let prepare = |height, whole, z_mm| {
        let p = roof(&t, height, whole, z_mm);
        let (r, _) = rebuilt(&t, &p);
        assert_eq!(r.whole(), whole);
        r
    };
    let blocked = [
        prepare(1900, false, 4000),
        prepare(1900, true, 4000),
        prepare(1600, false, 4000),
    ];
    let clear = [prepare(2100, false, 4000), prepare(1900, true, 24000)];
    // Each candidate predates the actual departure.
    for r in &blocked {
        t.check_landings(r, &run.controller).unwrap();
    }
    let mut moving = 0;
    for _ in 0..120 {
        run.tick(&mut t).unwrap();
        assert!(run.refused.is_empty(), "{:?}", run.refused);
        if run.controller.carried(body_id) {
            moving += 1;
            let before = *run.controller.body(body_id).unwrap();
            for r in &blocked {
                assert_eq!(
                    t.check_landings(r, &run.controller).unwrap_err().name,
                    "edit.body-support-changed"
                );
            }
            for r in &clear {
                t.check_landings(r, &run.controller).unwrap();
            }
            assert_eq!(run.controller.body(body_id), Some(&before));
        } else if moving > 0 {
            break;
        }
    }
    assert!(moving > 1);
    assert!(!run.controller.carried(body_id));
    assert_eq!(run.controller.crossers().count(), 0);
    assert_eq!(
        run.controller.body(body_id).unwrap().pose.frame.node,
        t.ground
    );
    // A changed endpoint between ticks is current immediately, including
    // a glide taking the same body off the former landing.
    let end = Vec3::new(x * M + 7_341_000, 0, z * M + 4 * M);
    let glide = |to| crate::controller::Glide {
        to,
        from_at: run.now,
        by: run.now + M,
        land: Some(t.ground),
    };
    run.controller.glide(body_id, glide(goal)).unwrap();
    t.check_landings(&blocked[0], &run.controller).unwrap();
    run.controller.glide(body_id, glide(end)).unwrap();
    assert!(t.check_landings(&blocked[0], &run.controller).is_err());
    run.controller.glide(body_id, glide(goal)).unwrap();
    t.check_landings(&blocked[0], &run.controller).unwrap();
}

/// #10197: whether a body may land somewhere is asked on the clock for each walk that leaves by a door, for points on
/// the ground and off it: none of them reads the whole ground.
#[test]
fn a_landing_off_the_ground_reads_the_ground_about_it_alone() {
    let t = town_of(&testworld::generate(1, 0).expect("the test world").text);
    let ground = &t.surfaces[&t.ground];
    let frame = Frame {
        node: t.ground,
        slot: None,
    };
    // All over the ground and 5 m past its rim, and close beside the rim.
    let of = |k: usize| {
        let all = ground.pieces().iter().flat_map(|p| p.vertices.iter());
        let (lo, hi) = all.fold((i64::MAX, i64::MIN), |(lo, hi), v| {
            (lo.min(v[k].into()), hi.max(v[k].into()))
        });
        (lo * 1000, hi * 1000)
    };
    let ((x0, x1), (z0, z1)) = (of(0), of(2));
    let at = |a: i64, b: i64, k: i64| a - 5 * M + (b - a + 10 * M) * k / 120;
    let spots = (0..=120).flat_map(|i| (0..=120).map(move |j| (i, j)));
    let spots = spots.map(|(i, j)| Vec3::new(at(x0, x1, i), 0, at(z0, z1, j)));
    let (on, off): (Vec<Vec3>, Vec<Vec3>) = spots.partition(|p| ground.holds([p.x, p.z]));
    let beside: Vec<Vec3> = (4..=116)
        .map(|j| Vec3::new(x0 - 50_000, 0, at(z0, z1, j)))
        .collect();
    let body = on
        .iter()
        .find_map(|&at| ground.place(new_id(&t, 1), frame, at, Quat::IDENTITY).ok())
        .expect("a body on the ground");
    let whole = &crate::ground::exits::WHOLE_READS;
    whole.set(0);
    let land = |spots: &[Vec3]| -> Vec<Option<Vec3>> {
        let spots = spots.iter();
        spots.map(|&p| t.landing(&body, t.ground, p)).collect()
    };
    let lands = [&on, &off, &beside].map(|spots| land(spots));
    assert_eq!(whole.get(), 0, "times the whole ground was read");
    let [lands_on, lands_off, lands_beside] =
        [0, 1, 2].map(|k: usize| lands[k].iter().flatten().count());
    println!(
        "{lands_on} of {} on the ground, {lands_off} of {} off it, {lands_beside} of {} beside its rim",
        on.len(),
        off.len(),
        beside.len()
    );
    assert!(lands_on > 1_000 && off.len() > 200 && lands_off < off.len() / 2);
    assert!(lands_beside > 0);
    // Off it, each lands where the nearest point of every triangle says.
    for (p, landed) in off
        .iter()
        .chain(&beside)
        .zip(lands[1].iter().chain(&lands[2]))
    {
        let (_, q) = crate::ground::exits::nearest(ground.pieces(), *p).expect("there is ground");
        let near = flat2(q, *p) <= i128::from(LAND).pow(2) && ground.land(&body, q).is_ok();
        let there = ground.land(&body, *p).is_ok().then_some(*p);
        assert_eq!(*landed, there.or(near.then_some(q)), "{p:?}");
    }
}

/// #10541: a long road, a lane that crosses it, a lawn and a path that ends in it, a shade that the road goes under and
/// six posts of one thing far apart, each removed and placed again: only the squares along the road and the lane are cut
/// again, and those about each post, not those of the box between their ends, and each time the town equals the whole
/// in each class. The room under the shade is entered on squares beside the road too. Of a named place's outline, which
/// only says how far the ground goes, two corners are; and a place that alone holds the ground's edge for the largest
/// bodies moves it, so their ground is built whole.
#[test]
fn a_long_road_removed_and_placed_again_is_cut_along_its_line_and_equals_the_whole() {
    let thing = |id: &str, at: [i64; 2], more: String| {
        let [x, z] = at;
        format!(
            r#"{{"id": "{id}", "def": "core-path@1", "ref": "core-path@1", "parent": null, "pose": [{x}, 0, {z}, 0],
             "world": [{x}, 0, {z}, 0], "scale_ppm": 1000000, "name": "{id}", {more}}}"#
        )
    };
    let floor = |ring: &[[i64; 2]]| {
        let ring: Vec<[i64; 2]> = ring.iter().map(|p| p.map(|m| m * 1000)).collect();
        format!(r#""floors": [{{"level": 1, "y": 40, "polygon": {ring:?}}}]"#)
    };
    let mut things = vec![
        thing(
            "e_road",
            [0, 0],
            floor(&[
                [-150, -140],
                [-20, -2],
                [150, 130],
                [150, 141],
                [-30, 9],
                [-150, -129],
            ]),
        ),
        thing(
            "e_lane",
            [0, 0],
            floor(&[[-140, 120], [140, -120], [140, -113], [-140, 127]]),
        ),
        thing(
            "e_lawn",
            [0, 0],
            floor(&[[60, -140], [145, -130], [130, -50], [70, -60]]),
        ),
        // It ends inside the lawn, just beyond its slanting edge.
        thing(
            "e_spur",
            [0, 0],
            floor(&[[30, -101], [68, -101], [68, -98], [30, -98]]),
        ),
    ];
    let boxes = [
        [-100, -90],
        [-60, 30],
        [0, 20],
        [40, 30],
        [90, -90],
        [120, 118],
        [-110, 100],
        [-10, -100],
    ];
    things.extend(boxes.iter().enumerate().map(|(k, at)| {
        let solid = r#""solids": [[0, 0, 900, 600, 0, 0, 1500, 0, 0]]"#.to_owned();
        thing(&format!("e_box{k}"), at.map(|m| m * 1000), solid)
    }));
    let shade = r#""solids": [[0, 0, 24000, 24000, 0, 2100, 2300, 0, 0]]"#.to_owned();
    things.push(thing("e_shade", [64_000, 68_000], shade));
    let posts = [
        [-130, -100],
        [-40, 0],
        [30, 60],
        [100, 100],
        [130, -20],
        [-90, 130],
    ];
    let posts = posts.map(|[x, z]| [x * 1000, z * 1000, 300, 300, 0, 0, 3000, 0, 0]);
    things.push(thing("e_posts", [0, 0], format!(r#""solids": {posts:?}"#)));
    let tile = |x: i64, z: i64| {
        format!(
            r#"{{"tx": {x}, "tz": {z}, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAAAAA=="}}"#
        )
    };
    let text = format!(
        r#"{{"format": "souls/import-eden/1",
  "kinds": [{{"ref": "core-path@1", "hash": "bb", "name": "core:path", "form": "point"}}],
  "things": [{}], "doors": [],
  "places": [{{"id": "p_yard", "name": "yard", "kind": "zone", "of": "area",
              "polygon": [[-157000, -157000], [157000, -157000], [157000, 157000], [-157000, 157000]]}},
             {{"id": "p_rim", "name": "rim", "kind": "zone", "of": "area",
              "polygon": [[-158000, -158000], [158000, -158000], [158000, 158000], [-158000, 158000]]}}],
  "ground": {{"tileM": 160, "tiles": [{}, {}, {}, {}]}},
  "bake": {{"things": 14, "doors": 0, "rooms": 0, "floors": 4, "floor surfaces": 4, "solids": 15, "slots": 0,
           "windows": 0, "doorways": 0}},
  "byRef": {{"core-path@1": 14}}
}}"#,
        things.join(", "),
        tile(-1, -1),
        tile(-1, 0),
        tile(0, -1),
        tile(0, 0)
    );
    let nodes = import_eden::load(&text).unwrap().nodes;
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();
    // The squares of the box about each: 19 by 18, 18 by 16, 7 by 7, 4 by 2, 2 by 3, 17 by 15 and 20 by 20.
    for (id, least, most) in [
        ("e_road", 10, 110),
        ("e_lane", 10, 100),
        ("e_lawn", 10, 49),
        ("e_spur", 3, 15),
        ("e_shade", 4, 16),
        ("e_posts", 6, 40),
        ("p_yard", 2, 8),
        ("p_rim", 0, usize::MAX),
    ] {
        let thing = nodes[id];
        let again = placed_again(&t, thing);
        let gone = part_on(&t, thing, vec![Change::Remove { node: thing }]);
        for p in [Some(gone), None] {
            let p = p.unwrap_or_else(|| part(&t, again.clone()));
            let (r, _) = rebuilt(&t, &p);
            let alone = !r.whole() && r.whole_classes().is_empty();
            assert_eq!(alone, id != "p_rim", "{id} is cut alone ({:?})", r.why);
            assert!(
                (least..=most).contains(&r.squares()),
                "{id}: {} squares cut again",
                r.squares()
            );
            t.install(r, &p)
                .unwrap_or_else(|e| panic!("install refused: {}: {}", e.name, e.detail));
            let mut w = whole_of(&t);
            let d = differences(&mut t, &mut w, 200);
            assert!(
                d.is_empty(),
                "{id}: the local rebuild equals the whole: {d:?}"
            );
        }
    }
}

/// The facts `text` with a house of two floors, its middle at (x, z) m on level ground: a front door onto z with a wall
/// over it from 2.2 m up, and over the way to it a balcony with rails, 2.9 m up.
fn with_lodge(text: &str, (x, z): (i64, i64)) -> String {
    use replica::rules::json::{Value as Json, parse};
    let kind = format!(
        r#"{{"ref": "core-lodge@1", "hash": "{}", "name": "core:lodge", "form": "point"}}"#,
        replica::encode::to_hex(&replica::ids::sha256(b"souls/testworld/core-lodge@1"))
    );
    let rect =
        |x: i64, z0: i64, z1: i64| format!("[[-{x},{z0}],[{x},{z0}],[{x},{z1}],[-{x},{z1}]]");
    let inside = rect(4280, -2780, 2780);
    let at = format!("[{}, 0, {}, 0]", x * 1000, z * 1000);
    let thing = format!(
        r#"{{"id": "lodge", "def": "core-lodge@1", "ref": "core-lodge@1", "parent": null, "pose": {at}, "world": {at},
        "scale_ppm": 1000000, "name": "a lodge",
        "solids": [[-2550,2890,1950,110,0,0,2800], [2550,2890,1950,110,0,0,2800], [0,-2890,4500,110,0,0,5600],
            [-4390,0,110,2780,0,0,2800], [4390,0,110,2780,0,0,2800], [0,2890,600,110,0,2200,2800],
            [1415,2890,3085,110,0,2800,5600], [-3585,2890,915,110,0,2800,5600], [-2170,2890,500,110,0,5000,5600],
            [0,4600,4400,30,0,2900,3900], [-4400,3800,30,800,0,2900,3900], [4400,3800,30,800,0,2900,3900]],
        "floors": [{{"level": 0, "y": 100, "polygon": {inside}}}, {{"level": 1, "y": 2900, "polygon": {inside}}},
            {{"level": 1, "y": 2900, "polygon": {}}}],
        "rooms": [
            {{"id": "lodge-0", "name": "hall", "floor": 0, "pose": [0,100,0,0], "height": 2600, "polygon": {inside}}},
            {{"id": "lodge-1", "name": "loft", "floor": 1, "pose": [0,2900,0,0], "height": 2600, "polygon": {inside}}}],
        "openings": [
            {{"id": "lodge-front", "kind": "arch", "at": [0,2890], "yaw": 0, "width": 1200, "height": 2100, "level": 0,
              "from": "lodge-0", "to": "outside"}},
            {{"id": "lodge-up", "kind": "arch", "at": [-2170,2890], "yaw": 0, "width": 1000, "height": 2100, "level": 1,
              "from": "lodge-1", "to": "outside"}}]}}"#,
        rect(4400, 3000, 4600)
    );
    let mut facts = parse(text).unwrap();
    let Json::Obj(top) = &mut facts else {
        panic!("facts")
    };
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", Json::Arr(a)) => a.push(parse(&kind).unwrap()),
            ("things", Json::Arr(a)) => a.push(parse(&thing).unwrap()),
            _ => {}
        }
    }
    facts.to_json()
}

/// #11408: what a creator does about a house in a hollow 1.1 m deep, on a seam between squares: it is put down there, a
/// beam is set in its front door, lowered and taken away, and the ground is dug out under it, filled and put back. Each
/// cuts only its own squares, and the town equals the whole after each; the door is open wherever a body fits.
#[test]
fn i11408_a_house_in_a_hollow_put_down_and_dug_under_is_cut_alone_and_equals_the_whole() {
    let w = testworld::generate(1, 0).expect("the test world");
    let (x, z) = (16, -88);
    let hollow = |px: i64, pz: i64| {
        let out = 400 * ((px - x).abs() - 7).max((pz - z).abs() - 7).max(0);
        -(1_100 - out).max(0)
    };
    let text = with_terrain(&with_lodge(&w.text, (48, z)), &hollow);
    let house = import_eden::load(&text).expect("the world loads").nodes["lodge"];
    let mut t = town_of(&text);
    t.prepare_classes(CLASSES).unwrap();

    let entered = |t: &Town| {
        let b = t.buildings.iter().find(|b| b.thing == house).unwrap();
        let door = |l: &&crate::links::Link| {
            l.kind == crate::links::Kind::Doorway
                && l.ends.iter().flatten().any(|e| e.floor == t.ground)
        };
        let doors: Vec<_> = b.links.iter().filter(door).collect();
        assert_eq!(doors.len(), 1, "one front door");
        doors[0].blocked.is_none()
    };
    // `open`: whether the front door is; none where the ground lies too far from it to say.
    let step = |t: &mut Town, what: &str, p: &Part, open: Option<bool>| {
        let (whole, why, _) = apply(t, p);
        assert!(!whole, "{what}: cut alone, not whole ({why:?})");
        let mut w = whole_of(t);
        let d = differences(t, &mut w, 40);
        assert!(d.is_empty(), "{what}: the town equals the whole: {d:?}");
        if let Some(open) = open {
            assert_eq!(entered(t), open, "{what}: the front door is open");
            let under = [(x + 3) * M, z * M + 3_900_000];
            assert!(
                t.surfaces[&t.ground].holds(under),
                "{what}: a body stands under the balcony"
            );
        }
    };

    assert!(entered(&t), "on level ground");
    let mut again = placed_again(&t, house);
    let gone = part_on(&t, house, vec![Change::Remove { node: house }]);
    step(&mut t, "taken away", &gone, None);
    let Change::Create { pose, .. } = &mut again[0] else {
        panic!("the house's own create first")
    };
    pose.position = Vec3::new(x * M, -1_100_000, z * M);
    let p = part(&t, again);
    step(&mut t, "put down in the hollow", &p, Some(true));

    let beam = new_id(&t, 900);
    let over = |up: i64| Vec3::new(x * M, (up - 1_100) * 1000, z * M + 2_890_000);
    let set = Change::Create {
        node: beam,
        kind: box_kind(&t),
        pose: on_ground(&t, over(2_100)),
        audience: Audience::Everyone,
        fields: BTreeMap::from([(
            F_SOLIDS,
            Value::Array(vec![row(&[0, 0, 600, 110, 0, 0, 200, 1, 0])]),
        )]),
    };
    let p = part(&t, vec![set]);
    step(&mut t, "a beam 2.1 m up in the door", &p, Some(true));
    let p = put_at(&t, beam, on_ground(&t, over(1_600)));
    step(&mut t, "the beam 1.6 m up", &p, Some(false));
    let p = part_on(&t, beam, vec![Change::Remove { node: beam }]);
    step(&mut t, "the beam taken away", &p, Some(true));

    let (side, rows) = tile_rows(&t);
    for (what, by, open) in [
        ("dug out by 50 mm", -50, Some(true)),
        ("dug out by a metre", -1_000, None),
        ("filled by 0.6 m", 600, None),
        ("put back", 0, Some(true)),
    ] {
        let under = |px: i64, pz: i64| {
            let near = (px - x * 1000).abs().max((pz - z * 1000).abs()) <= 6_000;
            if near { by } else { 0 }
        };
        let (Value::Array(land), _) = bumped(side, &rows, &under) else {
            unreachable!()
        };
        let p = land_as(&t, land);
        step(&mut t, what, &p, open);
    }
}

/// #11675: what one reading of a point takes ([`View::beside_thing`]), and how much of it is the look for free ground
/// within a walker's goal tolerance: at the plan point of every thing on the ground and in or on one there, for a walker on the open ground.
#[test]
#[ignore = "a measure: needs an exported facts file (EDEN_FACTS names another world's); release build"]
fn a_reading_beside_each_thing_of_a_whole_world_takes() {
    let path_of = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../.local/import-eden/eden-2026.facts.json"
    );
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap_or(path_of.into()))
        .expect("run v2/tools/import-eden/export/export.ts first");
    let mut t = town_of(&text);
    let who = Id::new(Scope([0x77; 16]), 1).unwrap();
    let q = (0..t.map.counts().0 as u32)
        .find(|&q| t.map.patch_of(q).node == t.ground && !t.map.standing(q).is_empty())
        .expect("open ground to stand on");
    let at = t.map.standing(q)[0];
    let at = Vec3::new(at[0] * 1000, at[1] * 1000, at[2] * 1000);
    let f = Frame {
        node: t.ground,
        slot: None,
    };
    let body = t.surfaces[&t.ground]
        .place(who, f, at, Quat::IDENTITY)
        .ok()
        .expect("a walker there");
    let ground = t.tree.handle(t.ground).unwrap();
    let under = |h| t.tree.children(h).unwrap_or(&[]).to_vec();
    let tops = under(ground);
    let inside: Vec<_> = tops.iter().flat_map(|&h| under(h)).collect();
    let points: Vec<Vec3> = (tops.into_iter().chain(inside))
        .filter(|&h| t.tree.node(h).is_some_and(|n| n.place().is_some()))
        .filter_map(|h| crate::ground::scene::xform_to(&t.tree, h, ground).ok())
        .filter_map(|x| x.point(Vec3::new(0, 0, 0)).ok())
        .map(|p| Vec3::new(p.x, 0, p.z))
        .collect();
    let view = t.view_for(who).unwrap();
    let (near, radius) = (400_000, Size::Standard.radius_mm());
    for round in 1..=3 {
        let (mut whole, mut look, mut beside) = (Vec::new(), Vec::new(), 0);
        for &p in &points {
            let t0 = Instant::now();
            let found = view.beside_thing(&body, radius, p, near);
            let took = t0.elapsed().as_micros();
            let t0 = Instant::now();
            let _ = std::hint::black_box(view.ring_near(&body, p, near));
            let ring = t0.elapsed().as_micros();
            if found.is_some() {
                beside += 1;
                whole.push(took);
                look.push(ring);
            }
        }
        let say = |of: &mut Vec<u128>| {
            of.sort_unstable();
            let n = of.len().max(1);
            let mean = of.iter().sum::<u128>() as f64 / n as f64 / 1000.0;
            let (p99, max) = (of.get(n * 99 / 100), of.last());
            format!("mean {mean:.2} ms, p99 {p99:?} us, longest {max:?} us")
        };
        println!(
            "round {round}: {} points, {beside} go beside a thing: a reading {}; the look within 0.4 m {}",
            points.len(),
            say(&mut whole),
            say(&mut look)
        );
        assert!(beside > 0);
    }
}
