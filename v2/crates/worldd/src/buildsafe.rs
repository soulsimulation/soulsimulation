//! What G2's safety rule judges a creator's edit against (Engine v2 G1c, #3456): the zone's real Souls and its open
//! ground, read off the clock thread from the frozen copy at the edit's planned version (BUILDSAFE: an edit that would
//! bury a Soul, cut it off or change what it uses is refused, not repaired).
//!
//! - **The open ground** is the node of the open ground's kind (`sim::ground::scene::GROUND`) nearest the root; a
//!   zone without one has none, and the rule then judges only what each body uses.
//! - **A Soul** is a node whose kind the world's kinds give the owner `family` (a body; `replica::world_model`). A
//!   Soul's intents name its body (`answers`'s `body_of`), so the body's id names the Soul. Its pose is where it
//!   stands, sits or lies: its frame (parent and slot) and its place there. What it holds, G2 reads from its slots on
//!   the same tree. Its abilities are today's walking body's, hands and the climb (`sim::walk::water::WALKER`, which
//!   `sim::walk::town` routes with).
//!
//! - **Moving bodies** (G1d, #3462). The world's bodies ([`crate::bodies`], I4b) are not written to the tree, so the
//!   clock thread hands off, each tick, every body the controller holds as the controller has it ([`moving`]): where
//!   it stands, sits or lies, the link it is being carried across, for a body held in a place the rise its seat would
//!   give it (#8000), and for a walker, the next corner of its line of corners as a second pose (`sim::walk::town`). The hand-off is a pointer swap ([`Moving`]), as the views take a
//!   tick and go on; the edit checker reads the newest, which is never older than the copy at the planned version
//!   (both are handed off at the end of a tick, the bodies first), and [`judged`] puts them in place of the tree's
//!   older copy of the same bodies.
//!
//! - **The town G2b's guard reads** (G1e, #3532). The edit checker plans each edit with `sim::edit::plan_on`, which
//!   cuts only what the edit can affect, on a town of its own ([`TownCopy`]) built from a frozen copy: once when the
//!   checker starts (while it waits for its first edit), then kept as each edit the clock commits leaves the ground
//!   ([`Moving::committed`]), so the map before an edit holds every edit committed before it. A zone without open
//!   ground, or whose town can't be built, is planned whole (`sim::edit::plan`), as before.
//! - **The one creator** (G1e). [`Creator`] holds the world's one creator as its directory record names it, read at
//!   the start and again on a change (`worldd serve`); every other actor's edit, and every edit while the record names
//!   none, is refused `edit.not-the-creator`.
//! - **A thing placed new** ([`stand_as_kinds`]). A place of a boot kind carries no solids of its own (the old page
//!   and `souls-god place` send none), so before the check it is given its kind's walk outline from its entry's
//!   bounds: G2 then refuses it on a standing Soul (`edit.would-bury`), as it refuses an existing thing moved there.
//!   It is given its kind's slot points too, as the import gives a seeded thing's, so a stand or a bay placed live
//!   holds its parts at those points and a crew can take and seat them (`part-pose` otherwise).
//!
//! Not here: a body partway across a link on the tree (the tree holds no crossing), other body sizes, the stretch of
//! a walker's path between it and its next corner (it walks round what is put there).

use replica::apply::Replica;
use replica::edit::Refused;
use replica::effects::{Actor, Part};
use replica::encode::encode;
use replica::ids::Id;
use replica::kinds::sizes::Size;
use replica::pose::{Frame, Pose, Support, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::{Rules, Tree};
use replica::world_model::{Kind, plain};
use sim::edit::safety::Who;
use sim::ground::Versions;
use sim::ground::scene::{
    F_LINE, F_LINE_WIDTH, F_OUTLINE, F_SLOTS, F_SOLIDS, F_UNDER_OPEN, FLOOR, GROUND,
};
use sim::links::Doors;
use sim::walk::town::{Basis, Rebuilt, Town};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::bodies::Bodies;

/// The owner of a body's kind (the entry format's `family`).
const FAMILY: &str = "family";

/// The zone's open ground on `copy`: the first node of the open ground's kind, breadth first from the root.
pub fn open_ground(copy: &Replica) -> Option<Id> {
    ground_in(copy.tree())
}

/// [`open_ground`] of a tree.
pub(crate) fn ground_in(tree: &Tree) -> Option<Id> {
    let mut queue = VecDeque::from([tree.root()]);
    while let Some(h) = queue.pop_front() {
        let n = tree.node(h)?;
        if plain(n.kind().as_str()) == GROUND {
            return Some(n.id());
        }
        queue.extend(tree.children(h).unwrap_or_default());
    }
    None
}

/// A thing placed new stands as its kind's bounds say: each place of a boot kind whose entry (in `entries`, by the
/// entry the thing names, else its kind's plain name) gives `geometry.bounds_mm` gets its walk outline as its solids
/// (N1's field 12), unless the batch gives its own. Without it a placed thing has no footprint when the edit is
/// checked, so G2 would let it land on a standing Soul; with it, G2 judges what it would bury before it commits
/// (`edit.would-bury`, naming the Soul) and walkers go round it, as `replica::edit::check` does for a creator's kind.
///
/// Its slot points (field 13) too, unless the batch gives its own, as the import writes a seeded thing's
/// ([`replica::kinds::defined::slots_of`]): without them a part on a stand or in a bay placed live has no point to
/// stand from, so a crew's `part:take` of it is refused `part-pose` and a `part:put` into it `slot.unknown`. A thing
/// whose slots take parts (`structure`'s, ones that stand or bear) gets no walk box. A bay is the frame its seated
/// parts make, and they cut the ground once seated, as in a bay seeded from a world's facts; a box would keep its
/// builders out. A frame stand is the low rest its parts stand on, walked over as a seeded one is; a box would stop a
/// crew's carry (`carry-load-blocked`) where the part comes down into it, and the put would be refused `part.not-held`.
/// A kind that declares a stair and no boxes of its own (a stair flight) gets no walk box either: a seeded one has none,
/// and the outline of its bounds would stand over its own stair. One that declares floors and no stair keeps the outline
/// where its floors do not cover it ([`off_floors`]): a stage's deck is open, its back wall is not walked through.
///
/// A physical load lower than a step where it lies (a rack beam, 102 mm) has no walk outline of its own, so it gets
/// its bounds box as `sim::ground::scene::solids_for_entry` reads it (#6022): the ground judges it where it rests, walked
/// over on the floor, a wall seated in a bay at a body's height. Bounds it cannot read refuse the whole edit
/// `part.geometry`, naming the place.
///
/// A path or area thing (one placed along a line or over an outline, carrying it in fields 16 and 11) gets no
/// box from its bounds (#6732): its shape is that line or outline in the world's frame, as the scene reads it, and its
/// node stands at the frame's origin. A bounds box there stood at the world's origin and buried whoever stood there,
/// however far away the path ran.
pub fn stand_as_kinds(
    edit: &mut replica::edit::Edit,
    entries: &Json,
    structure: &sim::structure::Structure,
    parts: &BTreeSet<u64>,
) -> Result<(), replica::edit::Refused> {
    for (i, op) in edit.ops.iter_mut().enumerate() {
        let replica::edit::Op::Place {
            name, kind, fields, ..
        } = op
        else {
            continue;
        };
        // A placed building's own parts (`with_buildings`) stand as its plan says, as a template's do.
        if parts.contains(name) {
            continue;
        }
        let Some(entry) = entries.get(import_eden::entry_name(kind.as_str(), fields)) else {
            continue;
        };
        // #6480: a thing placed with an outline has its slots laid on it, each holding the places that fit there; an
        // outline whose box does not fit in whole µm is refused by name, never laid out.
        if import_eden::outline_out_of_range(fields) {
            return Err(replica::edit::Refused {
                op: Some(i),
                name: "edit.outline-out-of-range",
                detail:
                    "the outline's points, or the box they span, do not fit in whole micrometres"
                        .into(),
            });
        }
        let (mut solids, slots) = (
            replica::kinds::defined::solids_of(entry),
            import_eden::slot_rows_on_outline(kind.as_str(), entry, fields)
                .or_else(|| replica::kinds::defined::slots_of(entry)),
        );
        if solids.is_none()
            && !fields.contains_key(&F_SOLIDS)
            && entry
                .get("geometry")
                .is_some_and(|g| g.get("solids_mm").is_none())
        {
            solids = sim::ground::scene::solids_for_entry(entry).map_err(|detail| {
                replica::edit::Refused {
                    op: Some(i),
                    name: "part.geometry",
                    detail,
                }
            })?;
        }
        // One with floors and no stair keeps the outline where its floors do not cover it, so its walls stay walls
        // (#6000). One walked by its own stair, shaped, or holding parts gets none ([`rests_unboxed`]).
        if let Some(w) = own_ways(entry) {
            solids = solids.and_then(|s| off_floors(&s, &w.floors));
        }
        if let Some(s) = solids
            && !rests_unboxed(entry, fields, structure)
        {
            fields.entry(F_SOLIDS).or_insert(s);
        }
        if let Some(s) = slots {
            fields.entry(F_SLOTS).or_insert(s);
        }
        if replica::kinds::defined::under_open(entry) {
            fields
                .entry(F_UNDER_OPEN)
                .or_insert(replica::encode::Value::Uint(1));
        }
    }
    Ok(())
}

/// The ways a kind's entry declares when it declares no boxes of its own (`geometry.solids_mm`): its floors and stairs
/// are then its walked shape.
fn own_ways(entry: &Json) -> Option<replica::kinds::ways::Ways> {
    entry
        .get("geometry")
        .is_some_and(|g| g.get("solids_mm").is_none())
        .then(|| import_eden::entry_ways(entry).ok().flatten())
        .flatten()
        .map(|(_, w, _)| w)
}

/// Whether a thing of `entry`, with `fields`, rests with no box from its entry at all, whatever its bounds or boxes
/// say. Placement ([`stand_as_kinds`]) and the resting geometry a world records for a thing that has none (at
/// start-up, `crate::engine::Engine::resting_geometry`, and for a creator's placed load) all read it. Start-up also
/// leaves unboxed a thing its facts seeded with a stair of its own ([`walked_by_own_stair`]), which a placed thing
/// never is; the creator's path records loads only, as it did:
///
/// - a thing whose slots take parts (`structure`'s): it is the frame its seated parts make, and they cut the ground;
/// - a thing that declares a stair and no boxes of its own (a stair flight, a ramp): it is walked by its ways, as a
///   seeded one is, and the outline of its bounds would stand over its own stair (#6000);
/// - a thing placed along a line or over an outline (fields 16 and 11): its shape is that line or outline, and a
///   bounds box at its frame's origin would bury whoever stood there (#6732).
pub fn rests_unboxed(
    entry: &Json,
    fields: &BTreeMap<u64, replica::encode::Value>,
    structure: &sim::structure::Structure,
) -> bool {
    holds_parts(entry, structure)
        || own_ways(entry).is_some_and(|w| !w.stairs.is_empty())
        || fields.contains_key(&F_LINE)
        || fields.contains_key(&F_OUTLINE)
}

/// Whether node `h` of `tree` is walked by a stair, ramp or ladder of its own: one of its floors (a seeded thing's
/// facts give it floors and stairs, as a building's) holds a link up (`sim::links::F_STAIRS`). A thing whose entry
/// declares no boxes of its own is then walked by those ways, as [`rests_unboxed`] says of an entry's own stair, and
/// the resting geometry a world records at start-up gives it no box from its bounds (#7101).
pub fn walked_by_own_stair(
    tree: &replica::tree::Tree,
    h: replica::tree::Handle,
    entry: &Json,
) -> bool {
    use replica::encode::Value;
    entry
        .get("geometry")
        .is_some_and(|g| g.get("solids_mm").is_none())
        && tree.children(h).unwrap_or(&[]).iter().any(|&c| {
            tree.node(c).is_some_and(|n| {
                plain(n.kind().as_str()) == sim::ground::scene::FLOOR
                    && matches!(
                        n.fields().get(&sim::links::F_STAIRS),
                        Some(Value::Array(rows)) if !rows.is_empty()
                    )
            })
        })
}

/// The bounds outline `s` (field 12's one row from [`replica::kinds::defined::solids_of`], `[0, 0, hx, hz, 0, 0, h]`)
/// less what `floors` cover from above: the rest of its footprint as boxes of its full height, cut on the floors'
/// edges and joined where they line up; `None` when the floors cover it all. Each box keeps whole mm and is widened
/// by at most 1 mm where its middle would fall on a half. An outline of any other shape is kept as it is.
fn off_floors(
    s: &replica::encode::Value,
    floors: &[replica::kinds::ways::Floor],
) -> Option<replica::encode::Value> {
    use replica::encode::Value;
    let row = match s {
        Value::Array(rows) => match rows.as_slice() {
            [Value::Array(r)] => r
                .iter()
                .map(|v| match v {
                    Value::Uint(u) => i64::try_from(*u).ok(),
                    _ => None,
                })
                .collect::<Option<Vec<i64>>>(),
            _ => None,
        },
        _ => None,
    };
    let Some([0, 0, hx, hz, 0, 0, h]) = row.and_then(|r| <[i64; 7]>::try_from(r).ok()) else {
        return Some(s.clone());
    };
    // Each floor as [x0, x1, z0, z1], as the import draws its polygon.
    let rects: Vec<[i64; 4]> = floors
        .iter()
        .map(|f| {
            let [fx, fz] = [f.size[0] / 2, f.size[1] / 2];
            [f.at[0] - fx, f.at[0] + fx, f.at[1] - fz, f.at[1] + fz]
        })
        .collect();
    let cuts = |lo: i64, hi: i64, edges: &mut dyn Iterator<Item = i64>| {
        let mut c: Vec<i64> = edges.map(|e| e.clamp(lo, hi)).chain([lo, hi]).collect();
        c.sort_unstable();
        c.dedup();
        c
    };
    let xs = cuts(-hx, hx, &mut rects.iter().flat_map(|r| [r[0], r[1]]));
    let zs = cuts(-hz, hz, &mut rects.iter().flat_map(|r| [r[2], r[3]]));
    // A cell is covered when a floor holds its middle (doubled, so it stays whole).
    let covered = |[x0, x1]: [i64; 2], [z0, z1]: [i64; 2]| {
        rects.iter().any(|r| {
            (2 * r[0]..=2 * r[1]).contains(&(x0 + x1)) && (2 * r[2]..=2 * r[3]).contains(&(z0 + z1))
        })
    };
    // Runs of open cells along x in each band of z, each joined to the box above it when it spans the same x.
    let mut boxes: Vec<[i64; 4]> = Vec::new();
    for z in zs.windows(2) {
        let mut run: Option<[i64; 2]> = None;
        let mut runs = Vec::new();
        for x in xs.windows(2) {
            match (covered([x[0], x[1]], [z[0], z[1]]), &mut run) {
                (false, Some(r)) => r[1] = x[1],
                (false, None) => run = Some([x[0], x[1]]),
                (true, r) => runs.extend(r.take()),
            }
        }
        runs.extend(run);
        for [x0, x1] in runs {
            match boxes
                .iter_mut()
                .find(|b| b[0] == x0 && b[1] == x1 && b[3] == z[0])
            {
                Some(b) => b[3] = z[1],
                None => boxes.push([x0, x1, z[0], z[1]]),
            }
        }
    }
    let int = |n: i64| match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    };
    // Its middle rounded down and its half rounded up: [x0 - 1, x1] for an odd span, never less than the cell.
    let mid = |a: i64, b: i64| ((a + b).div_euclid(2), (b - a + 1) / 2);
    let rows: Vec<Value> = boxes
        .into_iter()
        .map(|[x0, x1, z0, z1]| {
            let ((cx, hx), (cz, hz)) = (mid(x0, x1), mid(z0, z1));
            Value::Array([cx, cz, hx, hz, 0, 0, h].into_iter().map(int).collect())
        })
        .collect();
    (!rows.is_empty()).then_some(Value::Array(rows))
}

/// A thing placed loose rests as its kind says (E203, #5425; E103's D1, #5417): a kind raised about its foot to stand
/// (`sim::activity::carry::raise::Spec::of`: its entry names a `foot` at its origin and its height is its longest
/// side) cannot stand loose, so a creator's place of one on a surface lies as a crew's set-down leaves it
/// (`Load::resting`): its middle over the place's point, its lowest side at that point's height, its front face up,
/// its top along the place's turn's +x. Its support is the parent's surface at height 0 when the parent is on `tree`.
///
/// Left as stated: a place into a slot (it stands as the slot says), a placed building's own part, a place whose turn
/// already lies or leans (any turn but one about the vertical), a kind with no foot or no load (`Load::of`: a beam, a
/// 2x4 and a sheet lie as drawn), and every move.
pub fn rest_as_kinds(
    edit: &mut replica::edit::Edit,
    entries: &Json,
    tree: &replica::tree::Tree,
    parts: &BTreeSet<u64>,
) {
    use sim::activity::carry::{Load, raise::Spec};
    for op in &mut edit.ops {
        let replica::edit::Op::Place {
            name,
            kind,
            parent,
            at,
            fields,
            ..
        } = op
        else {
            continue;
        };
        // An upright turn turns +y to +y: its quaternion's x and z are none.
        let [_, qx, _, qz] = at.orientation.parts();
        if at.slot.is_some() || parts.contains(name) || qx != 0 || qz != 0 {
            continue;
        }
        let Some(entry) = entries.get(import_eden::entry_name(kind.as_str(), fields)) else {
            continue;
        };
        let Some(load) = Spec::of(entry).and_then(|_| Load::of(entry).ok()) else {
            continue;
        };
        let Ok((position, orientation)) = load.resting(at.position, at.orientation) else {
            continue;
        };
        (at.position, at.orientation) = (position, orientation);
        if let replica::edit::Ref::Node(p) = parent
            && tree.handle(*p).is_some()
        {
            at.support = Support::Surface {
                surface: *p,
                height: 0,
            };
        }
    }
}

/// How near a thing's height is to a surface to lie on it, µm: a page and a client read the ground's height in steps of
/// their own.
const RESTS: i64 = 10_000;

/// How the things of an entry lie on a water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lies {
    /// On the surface, where it is deep enough for a hull: a vehicle on deep water, or a look tagged as a boat (#11249).
    Hull,
    /// So far under the surface, µm, and never in the bed: what its entry says, `in_water` (#12300).
    Under(i64),
}

impl Lies {
    /// What `entry` says, none where its things don't float.
    pub(crate) fn read(entry: &Json) -> Option<Lies> {
        if let Ok(Some(under)) = replica::kinds::in_water::read(entry) {
            return Some(Lies::Under(under * 1_000));
        }
        let at = |path: &[&str]| path.iter().try_fold(entry, |v, k| v.get(k));
        let hull = at(&["vehicle", "ground"]).and_then(Json::str) == Some("deep_water")
            || at(&["looks", "shape", "tags"])
                .and_then(Json::arr)
                .is_some_and(|tags| tags.iter().any(|t| t.str() == Some("boat")));
        hull.then_some(Lies::Hull)
    }

    /// The same for a thing with these fields: one that is larger or smaller lies as much deeper or less deep.
    pub(crate) fn of(self, fields: &BTreeMap<u64, replica::encode::Value>) -> Lies {
        let scale = match fields.get(&import_eden::F_SCALE) {
            Some(replica::encode::Value::Uint(ppm)) => i128::from(*ppm),
            _ => 1_000_000,
        };
        match self {
            Lies::Hull => Lies::Hull,
            Lies::Under(um) => {
                Lies::Under(i64::try_from(i128::from(um) * scale / 1_000_000).unwrap_or(um))
            }
        }
    }
}

/// The waters of an open ground and its terrain, as [`sim::courses::punts::waters_of`] gives them.
pub(crate) type Land = (Vec<sim::ground::Water>, Option<sim::ground::Terrain>);

/// Where a thing that floats is, or is put, µm: its own height, the ground's there, and the level of the water that floats
/// it there, if any, or the height so far under it at which it lies ([`Lies`]).
#[derive(Clone, Copy)]
pub(crate) struct Afloat {
    pub(crate) y: i64,
    pub(crate) ground: i64,
    level: Option<i64>,
}

impl Afloat {
    /// One that lies so, at `p`.
    pub(crate) fn at((waters, terrain): &Land, lies: Lies, p: Vec3) -> Afloat {
        use sim::courses::punts::{level_at, surface_at};
        let terrain = terrain.as_ref();
        let ground = terrain.and_then(|t| t.height_at(p.x, p.z)).unwrap_or(0);
        let level = match lies {
            Lies::Hull => level_at(waters, terrain, p.x, p.z),
            Lies::Under(um) => {
                surface_at(waters, terrain, (p.x, p.z), 1).map(|level| (level - um).max(ground))
            }
        };
        Afloat {
            y: p.y,
            ground,
            level,
        }
    }

    /// How high it rests there.
    pub(crate) fn rests(self) -> i64 {
        self.level.unwrap_or(self.ground)
    }

    /// Whether it lies as it would rest there, or on the ground under the water.
    pub(crate) fn at_rest(self) -> bool {
        let near = |a: i64| (self.y - a).abs() <= RESTS;
        near(self.rests()) || near(self.ground)
    }

    /// The height it gets where it is put as `self` says, moved there from `from` or new (#11249). Put at the ground's
    /// height it rests. Moved as high over the ground as it was (a move by a distance keeps that), it rests where it
    /// rested before; one that hung over where it would rest hangs as far over it. Any other height is somebody's own.
    fn put(self, from: Option<Afloat>) -> i64 {
        let near = |a: i64, b: i64| (a - b).abs() <= RESTS;
        if near(self.y, self.ground) {
            return self.level.unwrap_or(self.y);
        }
        let Some(from) = from.filter(|f| near(self.y - self.ground, f.y - f.ground)) else {
            return self.y;
        };
        let over = from.y - from.rests();
        // Under where it would rest: a wreck in the water, a hull half in the ground. On dry land no water holds it.
        if over < -RESTS && !(from.level.is_some() && self.level.is_none()) {
            return self.y;
        }
        self.rests() + if over > RESTS { over } else { 0 }
    }
}

/// What floats lies on the water (#11249). Whoever places a thing gives the height of the ground where nothing else is
/// said; in a pond that is its bed. So a thing whose entry says that it floats ([`Lies`]), placed or moved on the open ground
/// `ground`, gets the height [`Afloat::put`] says. A page, a client and a program of a creator's own then need no rule of
/// their own for it. Not asked of an edit that brings things in as they stood ([`replica::edit::Stood`]): a file's
/// things are found again by the exact place it says.
///
/// Left as stated: a height given on purpose (a wreck a little over the bed, a boat on a crane), one that is only
/// turned, a place into a slot or into another thing, and what is not there. The waters are those of `tree`, before the
/// edit.
pub fn float_as_kinds(
    edit: &mut replica::edit::Edit,
    entries: &Json,
    tree: &Tree,
    ground: Option<Id>,
) {
    use replica::edit::{Op, Ref};
    use replica::encode::Value;
    use replica::kinds::defined;
    use sim::courses::punts::waters_of;
    let Some(ground) = ground else { return };
    let mut made: BTreeMap<String, Option<Lies>> = BTreeMap::new();
    for op in &edit.ops {
        if let Op::Place { kind, fields, .. } = op
            && defined::is_definition(kind.as_str())
            && let Some(Value::Bytes(b)) = fields.get(&defined::ENTRY)
        {
            // Its full name may be left to the world, which gives it only when it checks the edit.
            let d = match defined::named(fields) {
                Some(full) => defined::stored(full, b),
                None => defined::read(b, &|_| false).ok().map(Arc::new),
            };
            if let Some(d) = d {
                made.insert(d.full.clone(), Lies::read(&d.entry));
            }
        }
    }
    let mut known = |kind: &str, fields: &BTreeMap<u64, Value>| {
        if let Some(entry) = entries.get(import_eden::entry_name(kind, fields)) {
            return Lies::read(entry).map(|l| l.of(fields));
        }
        let own = made
            .entry(kind.to_owned())
            .or_insert_with(|| defined::entry_named(tree, kind).and_then(|e| Lies::read(&e)));
        own.map(|l| l.of(fields))
    };
    // The ground is read once, and only for an edit that places or moves what floats.
    let mut land = None;
    for op in &mut edit.ops {
        let (at, from, lies) = match op {
            Op::Place {
                kind,
                parent,
                at,
                fields,
                ..
            } if *parent == Ref::Node(ground) => match known(kind.as_str(), fields) {
                Some(lies) => (at, None, lies),
                None => continue,
            },
            Op::Move {
                node: Ref::Node(id),
                at,
            } => {
                let Some(n) = tree.handle(*id).and_then(|h| tree.node(h)) else {
                    continue;
                };
                if n.parent() != Some(ground) {
                    continue;
                }
                let Some(lies) = known(n.kind().as_str(), n.fields()) else {
                    continue;
                };
                (at, n.place().map(|p| p.position), lies)
            }
            _ => continue,
        };
        if at.slot.is_some() {
            continue;
        }
        let Some(land) = land.get_or_insert_with(|| waters_of(tree, ground).ok()) else {
            return;
        };
        let to = at.position;
        if from.is_some_and(|f| (f.x, f.z) == (to.x, to.z)) {
            continue;
        }
        let afloat = |p: Vec3| Afloat::at(land, lies, p);
        at.position.y = afloat(to).put(from.map(afloat));
    }
}

/// A building placed new brings its rooms (#5006, row 20): each place of a kind whose entry keeps a `building` section
/// (`import_eden::placed`) gets, in the same batch, its walls, floors, rooms, windows, doors, doorways and stairs, as
/// a template's building has them, so a Soul can walk in, up and out of one a creator placed. A place of a kind whose
/// entry declares ways instead (`geometry.floors`, `stairs`, `ladders`: a frame, a sheet, a stair flight) gets the
/// floors and the stair and ladder links the import gives a seeded thing of it (`import_eden::placed::way_ops`), so
/// a Soul walks up a creator-placed bay's stair onto its deck and climbs its frames. The operations are added
/// after the batch's own, so a refusal still names the creator's operations by their places; the world then checks,
/// judges (BUILDSAFE: a Soul standing where a wall or floor would go refuses the whole place) and records the batch
/// as one edit, and one undo takes it all back.
///
/// Left as it is: a place that gives its own solids (a clone's or an import's copy, which brings its own rooms in its
/// next edits), one whose batch already places a floor in it, a kind the world does not let hold a floor, every place
/// in a world that pins no floor or room kind, and a helper's edit under a build claim. The world reserved the parts'
/// ids when it took the edit in ([`parts_ids`]); a batch its parts would take over `OPS_WITH_PARTS_MOST` is refused at the
/// building's place, saying so. A plan the mapping cannot read refuses the edit
/// (`edit.building-plan`), never placing a shell. Gives the batch names of the parts it placed, which
/// [`stand_as_kinds`] leaves as the plan has them (a structural window is no furniture window's box).
///
/// A creator's own kind (#6859) is read as a boot kind is: its record and its rules from its definition in `tree`
/// (`souls:kind` at the root) or in this batch, so a god's model defined with its measured tops (`geometry.floors`)
/// gets its floors as a boot kind with ways does.
pub fn with_buildings(
    edit: &mut replica::edit::Edit,
    entries: &Json,
    kinds: &BTreeMap<String, Kind>,
    tree: &replica::tree::Tree,
) -> Result<BTreeSet<u64>, replica::edit::Refused> {
    use import_eden::placed::{Parts, ops};
    use replica::edit::{Op, Ref};
    use replica::kinds::defined;
    use sim::ground::scene::{FLOOR, ROOM, WINDOW};
    const DOOR: &str = "eden:door";
    let pinned = |p: &str| kinds.keys().find(|k| plain(k) == p).map(String::as_str);
    let (Some(floor), Some(room)) = (pinned(FLOOR), pinned(ROOM)) else {
        return Ok(BTreeSet::new());
    };
    let batch = defined_here(edit);
    let creators = |k: &str| {
        batch
            .get(k)
            .cloned()
            .or_else(|| defined::defined_named(tree, k))
    };
    let admits = |parent: &str, child: &str, category: Option<&str>| {
        let takes = |k: &Kind| {
            k.children.contains(child) || category.is_some_and(|c| k.children.contains(c))
        };
        kinds
            .get(parent)
            .map_or_else(|| creators(parent).is_some_and(|d| takes(&d.kind)), takes)
    };
    // A helper's edit under a build claim keeps its places as they are: an outside doorway's far end, the open ground,
    // is judged at the world's origin, outside every claim, so its building would be refused whole.
    if edit.claim.is_some() {
        return Ok(BTreeSet::new());
    }
    let Some(mut next) = edit
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Place { name, .. } | Op::Doorway { name, .. } | Op::Link { name, .. } => {
                Some(*name)
            }
            _ => None,
        })
        .max()
        .unwrap_or(0)
        .checked_add(1)
    else {
        return Ok(BTreeSet::new());
    };
    let floored: BTreeSet<u64> = edit
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Place {
                kind,
                parent: Ref::New(p),
                ..
            } if plain(kind.as_str()) == FLOOR => Some(*p),
            _ => None,
        })
        .collect();
    let mut added = Vec::new();
    let edit_len = edit.ops.len();
    for (k, op) in edit.ops.iter_mut().enumerate() {
        let Op::Place {
            name,
            kind,
            parent,
            fields,
            ..
        } = op
        else {
            continue;
        };
        let boot = entries.get(import_eden::entry_name(kind.as_str(), fields));
        let own = boot.is_none().then(|| creators(kind.as_str())).flatten();
        let Some(entry) = boot.or(own.as_ref().map(|d| &d.entry)) else {
            continue;
        };
        // A kind that declares ways (racks, lane C: a frame's ladders and standing places, a sheet's top, a stair
        // flight) brings the floors and the stair and ladder links the import gives a seeded thing of it. A creator's
        // record says either these or a `building` section (#11540), checked when it was read (`kinds::building`).
        if entry.get("building").is_none() {
            if fields.contains_key(&F_SOLIDS)
                || floored.contains(name)
                || !admits(kind.as_str(), FLOOR, None)
            {
                continue;
            }
            let more = import_eden::placed::way_ops(entry, Ref::New(*name), floor, &mut next)
                .map_err(|detail| replica::edit::Refused {
                    op: Some(k),
                    name: "edit.building-plan",
                    detail: format!(
                        "{}: its ways could not be read: {detail}",
                        plain(kind.as_str())
                    ),
                })?;
            if edit_len + added.len() + more.len() > replica::edit::OPS_WITH_PARTS_MOST {
                return Err(replica::edit::Refused {
                    op: Some(k),
                    name: "edit.too-many-operations",
                    detail: format!(
                        "{} brings {} parts (its floors and their ways), which takes this batch over {} with its parts: its first {k} operations fit in one",
                        plain(kind.as_str()),
                        more.len(),
                        replica::edit::OPS_WITH_PARTS_MOST
                    ),
                });
            }
            added.extend(more);
            continue;
        }
        if fields.contains_key(&F_SOLIDS)
            || floored.contains(name)
            || !admits(kind.as_str(), FLOOR, None)
        {
            continue;
        }
        // Its parts are as large as its kind says, whatever size it is drawn at.
        if own.is_some() && fields.contains_key(&import_eden::F_SCALE) {
            return Err(replica::edit::Refused {
                op: Some(k),
                name: "edit.building-plan",
                detail: format!(
                    "{}: a building with rooms has the size its kind says; next: define it at the size you want",
                    plain(kind.as_str())
                ),
            });
        }
        let door = pinned(DOOR).filter(|d| admits(kind.as_str(), plain(d), Some("thing")));
        let parts = Parts {
            floor,
            room,
            window: pinned(WINDOW),
            door,
        };
        let more =
            ops(entry, Ref::New(*name), *parent, fields, &parts, &mut next).map_err(|detail| {
                replica::edit::Refused {
                    op: Some(k),
                    name: "edit.building-plan",
                    detail: format!(
                        "{}: its rooms could not be read: {detail}",
                        plain(kind.as_str())
                    ),
                }
            })?;
        if edit_len + added.len() + more.len() > replica::edit::OPS_WITH_PARTS_MOST {
            return Err(replica::edit::Refused {
                op: Some(k),
                name: "edit.too-many-operations",
                detail: format!(
                    "{} brings {} parts (floors, rooms, doors and their ways), which takes this batch over {} with its parts: its first {k} operations fit in one",
                    plain(kind.as_str()),
                    more.len(),
                    replica::edit::OPS_WITH_PARTS_MOST
                ),
            });
        }
        added.extend(more);
    }
    let parts = added
        .iter()
        .filter_map(|op| match op {
            Op::Place { name, .. } => Some(*name),
            _ => None,
        })
        .collect();
    edit.ops.extend(added);
    Ok(parts)
}

/// Nothing is placed onto a Soul (racks, lane C): a creator's place of a kind whose entry gives `geometry.bounds_mm`
/// is refused `edit.would-bury`, naming the Soul, while any Soul's body stands inside the placed thing's bounds (its
/// width and depth about its origin, its height up from it), its walkable lane included, even where the ground would
/// let it stand there afterwards. `planned` is the edit as the check planned it, `souls` the bodies G2 judges. The
/// walk boxes a placed thing gets are as before ([`stand_as_kinds`]); this judges the bounds alone.
///
/// A set of a node's borrowed kind (field 27, `import_eden::F_ENTRY`) is judged as a place of that kind where the
/// node stands (#6136): refused by name where the place would be. A node that borrows its kind's bounds and whose
/// field 12 is explicitly empty (a labelled part: no walk box, nothing drawn of the lent kind) is not judged by the
/// lent bounds, so a part labelled where a Soul stands is accepted. Empty means empty on the place's own fields (or,
/// for a node the batch did not place, before the batch) and still after it: a later set of field 12 never switches
/// the judgement off for a place whose floors and ways were added from its fields. A place's own kind's bounds are always judged, as
/// well as any it borrows: a drawn thing never lands on a Soul by borrowing a kind with smaller bounds, or none.
///
/// A place of the land (its entry's `owner` is `place`: a hill, a mountain) that comes with an explicitly empty field 12
/// and states its own radius (`radius` in field 19, whole metres) is judged by that radius, never by more than its
/// kind's bounds (#11240): it has no walk box and the page draws it as land, and its kind's bounds are those of the
/// largest, so a mountain of 60 m was refused for a Soul 190 m away. Without the empty list, without such a radius,
/// drawn at a scale of its own, or with boxes after the batch, the kind's bounds stand. A radius that is not true lets
/// no box onto a Soul: there is none, and one set later is judged where it stands.
///
/// A path or area thing on the open ground (one carrying a line or an outline, fields 16 and 11) is judged by that
/// shape in the world's frame instead (#6732): its node stands at the frame's origin, wherever its shape runs. One no
/// higher than a step ([`sim::ground::STEP`]: a path, a painted patch, a lawn) is walked on and buries nobody (#11240).
/// Any other thing no higher than a step (a mat, a low platform) buries nobody of whom `free` says that they stand or walk
/// freely on their feet (#11410): the ground as it comes out there has the last word, and raises them, or refuses.
///
/// A set of a thing's part field that would turn the part through a Soul is refused `edit.in-the-swing` first
/// (#8354, [`crate::swing::edit_clear`]).
pub fn bounds_clear(
    copy: &Replica,
    planned: &sim::edit::Planned,
    entries: &Json,
    souls: &[Who],
    free: &dyn Fn(replica::ids::Id) -> bool,
    names: replica::ids::Minter,
) -> Result<(), replica::edit::Refused> {
    use replica::edit::{Op, Ref, Unsafe};
    use replica::encode::Value;
    use sim::ground::scene::xform_to;
    let bounds = |entry: &str| -> Option<[i64; 3]> {
        let b = entries
            .get(entry)?
            .get("geometry")?
            .get("bounds_mm")?
            .arr()?;
        let mm = |k: usize| match b.get(k) {
            Some(Json::Int(n)) => i64::try_from(*n).ok(),
            _ => None,
        };
        Some([mm(0)?, mm(1)?, mm(2)?])
    };
    // #8354: nor is a part a set turns swung through one.
    crate::swing::edit_clear(copy, planned, entries, souls)?;
    let empty = |v: Option<&Value>| matches!(v, Some(Value::Array(rows)) if rows.is_empty());
    let ops = &planned.checked.edit.ops;
    // Whether `node`'s field 12 is explicitly empty as the batch found or placed it: on the place's own fields for a
    // node it places (never a later set: a place's floors and ways are added from its own fields), else on the copy.
    let placed_empty = |node: Ref| match node {
        Ref::New(n) => ops.iter().any(|op| match op {
            Op::Place { name, fields, .. } => *name == n && empty(fields.get(&F_SOLIDS)),
            _ => false,
        }),
        Ref::Node(id) => {
            let t = copy.tree();
            t.handle(id)
                .and_then(|h| t.node(h))
                .is_some_and(|n| empty(n.fields().get(&F_SOLIDS)))
        }
    };
    let land = |entry: &str| {
        entries
            .get(entry)
            .and_then(|e| e.get("owner")?.str())
            .is_some_and(|o| o == "place")
    };
    // What the bounds say of a thing whose field 12 the batch found or placed empty, and still finds empty after it.
    #[derive(Clone, Copy)]
    enum Unboxed {
        /// As of any other: they are judged.
        Judged,
        /// Nothing: they are a borrowed kind's.
        Skipped,
        /// No more than the radius the thing states (#11240): they are a place's of the land.
        Stated,
    }
    // (operation, node, bounds, what they say of it unboxed).
    let bounded: Vec<(usize, Ref, [i64; 3], Unboxed)> = ops
        .iter()
        .enumerate()
        .flat_map(|(i, op)| match op {
            // A place is judged by its own kind's bounds and, when it borrows one, by the lent kind's too.
            Op::Place {
                name, kind, fields, ..
            } => {
                let lent = match fields.get(&import_eden::F_ENTRY) {
                    Some(Value::Text(e)) => bounds(plain(e.as_str())),
                    _ => None,
                };
                let kind = plain(kind.as_str());
                let (own, lends) = match empty(fields.get(&F_SOLIDS)) {
                    true if land(kind) => (Unboxed::Stated, Unboxed::Skipped),
                    true => (Unboxed::Judged, Unboxed::Skipped),
                    false => (Unboxed::Judged, Unboxed::Judged),
                };
                [
                    bounds(kind).map(|b| (i, Ref::New(*name), b, own)),
                    lent.map(|b| (i, Ref::New(*name), b, lends)),
                ]
            }
            Op::Set {
                node,
                field: import_eden::F_ENTRY,
                to: Value::Text(e),
            } => [
                bounds(plain(e.as_str())).map(|b| {
                    let unboxed = match placed_empty(*node) {
                        true => Unboxed::Skipped,
                        false => Unboxed::Judged,
                    };
                    (i, *node, b, unboxed)
                }),
                None,
            ],
            _ => [None, None],
        })
        .flatten()
        .collect();
    if bounded.is_empty() || souls.is_empty() {
        return Ok(());
    }
    let ground = open_ground(copy);
    let mut preview = copy.frozen();
    let mut mint = names;
    let Ok(done) = sim::edit::commit(&mut preview, &mut mint, planned, &[], 0) else {
        return Ok(());
    };
    let tree = preview.tree();
    let Some(gh) = ground.and_then(|g| tree.handle(g)) else {
        return Ok(());
    };
    // Each body's feet on the open ground's frame.
    let feet: Vec<(&Who, Vec3)> = souls
        .iter()
        .filter_map(|w| {
            let (node, p) = body_at(tree, w)?;
            Some((
                w,
                xform_to(tree, tree.handle(node)?, gh).ok()?.point(p).ok()?,
            ))
        })
        .collect();
    for (i, node, [w, h, d], unboxed) in bounded {
        let id = match node {
            Ref::New(name) => done.names.get(&name).copied(),
            Ref::Node(id) => Some(id),
        };
        let Some(th) = id.and_then(|id| tree.handle(id)) else {
            continue;
        };
        let still = tree
            .node(th)
            .map(|n| n.fields())
            .filter(|f| empty(f.get(&F_SOLIDS)));
        let [w, d] = match (unboxed, still) {
            // An explicitly empty field 12, as placed or found and still after the batch: no walk box, so the lent
            // kind's bounds stand over nothing.
            (Unboxed::Skipped, Some(_)) => continue,
            (Unboxed::Stated, Some(f)) => {
                let wide = stated_width(f).unwrap_or(i64::MAX);
                [w.min(wide), d.min(wide)]
            }
            _ => [w, d],
        };
        // A path or area thing on the open ground (#6732) is judged by its line or outline, in the world's frame, as
        // the scene reads it: its node stands at the frame's origin, so bounds about that origin would refuse it for a
        // Soul standing there, however far away it runs. A Soul whose feet are over its shape, from the open ground
        // up to its kind's height, is refused: standing, seated or lying (a hedge drawn through a bench a Soul sits
        // on), not one on a floor above it.
        let shape = tree
            .node(th)
            .filter(|n| n.parent() == ground)
            .and_then(|n| Shape::of(n.fields()));
        if let Some(shape) = shape {
            if h <= sim::ground::STEP {
                continue;
            }
            for (who, at) in &feet {
                if (0..=h * 1000).contains(&at.y) && shape.holds([at.x, at.z]) {
                    let u = Unsafe {
                        name: replica::edit::BURIES,
                        soul: who.soul,
                        node: who.pose.frame.node,
                        at: who.pose.position,
                        thing: None,
                        slot: None,
                        place_unknown: false,
                    };
                    return Err(replica::edit::Refused {
                        op: Some(i),
                        name: replica::edit::BURIES,
                        detail: u.text(),
                    });
                }
            }
            continue;
        }
        let Ok(x) = xform_to(tree, th, gh) else {
            continue;
        };
        let [qw, qx, qy, qz] = x.rot.parts();
        let Ok(back) = replica::pose::Quat::new(qw, -qx, -qy, -qz)
            .or_else(|_| replica::pose::Quat::new(-qw, qx, qy, qz))
        else {
            continue;
        };
        for (who, at) in &feet {
            let Ok(rel) = at.minus(x.pos) else {
                continue;
            };
            let Ok(p) = back.rotate(rel) else { continue };
            let inside = p.x.abs() * 2 <= w * 1000
                && p.z.abs() * 2 <= d * 1000
                && (0..=h * 1000).contains(&p.y);
            if inside && !(h <= sim::ground::STEP && free(who.body)) {
                let u = Unsafe {
                    name: replica::edit::BURIES,
                    soul: who.soul,
                    node: who.pose.frame.node,
                    at: who.pose.position,
                    thing: None,
                    slot: None,
                    place_unknown: false,
                };
                return Err(replica::edit::Refused {
                    op: Some(i),
                    name: replica::edit::BURIES,
                    detail: u.text(),
                });
            }
        }
    }
    Ok(())
}

/// How wide the land of a place is by the radius its parameters state (field 19, whole metres), mm: none for one that
/// states none, or that is drawn at a scale of its own.
fn stated_width(fields: &BTreeMap<u64, replica::encode::Value>) -> Option<i64> {
    let Some(replica::encode::Value::Bytes(said)) = fields.get(&import_eden::F_PARAMS) else {
        return None;
    };
    if fields.contains_key(&import_eden::F_SCALE) {
        return None;
    }
    let said = import_eden::json::parse_skipping_fractions(std::str::from_utf8(said).ok()?).ok()?;
    let radius = said.get("radius")?.int().filter(|r| *r > 0)?;
    radius.checked_mul(2_000)
}

/// The shape of a path or area thing (#6732): its outline (field 11) or its line (field 16) as wide as field 17 says,
/// in the world's frame, µm.
struct Shape {
    outline: Vec<[i64; 2]>,
    line: Vec<[i64; 2]>,
    half_width: i64,
}

impl Shape {
    /// The shape `fields` carry, if they carry a line or an outline.
    fn of(fields: &BTreeMap<u64, replica::encode::Value>) -> Option<Shape> {
        use replica::encode::Value;
        let um = |v: &Value| match v {
            Value::Uint(u) => i64::try_from(*u).ok()?.checked_mul(1000),
            Value::Nint(n) => (-1 - i64::try_from(*n).ok()?).checked_mul(1000),
            _ => None,
        };
        let ring = |f: u64| -> Option<Vec<[i64; 2]>> {
            let Some(Value::Array(pts)) = fields.get(&f) else {
                return Some(Vec::new());
            };
            pts.iter()
                .map(|p| match p {
                    Value::Array(xz) if xz.len() >= 2 => Some([um(&xz[0])?, um(&xz[1])?]),
                    _ => None,
                })
                .collect()
        };
        let s = Shape {
            outline: ring(F_OUTLINE)?,
            line: ring(F_LINE)?,
            half_width: fields.get(&F_LINE_WIDTH).and_then(um).unwrap_or(0) / 2,
        };
        (!s.outline.is_empty() || !s.line.is_empty()).then_some(s)
    }

    /// Whether the point `p` (µm) lies on the shape: inside its outline, or within half its width of its line.
    fn holds(&self, p: [i64; 2]) -> bool {
        use sim::ground::scene::within;
        (self.outline.len() >= 3 && within(&self.outline, p, 0))
            || self
                .line
                .windows(2)
                .any(|ab| within(ab, p, self.half_width))
            || (self.line.len() == 1 && within(&self.line, p, self.half_width))
    }
}

/// The most new ids each building kind's place can mint with its parts, by entry name
/// (`import_eden::placed::ids_most`): what the world reserves for each such place when it takes an edit in. A kind
/// that declares a link (a part that joins: a beam, a joist, a sheet) may be placed into a bay's slot, where the
/// world adds a joint to each part it rests on ([`crate::edit_joins`]): at most one per other slot of the bay, so as
/// many as the most slots any kind's entry names kinds for.
pub fn ids_most(entries: &Json) -> BTreeMap<String, u64> {
    let all = entries.obj().unwrap_or(&[]);
    let bay_slots = all
        .iter()
        .filter_map(|(_, e)| e.get("slots").and_then(Json::obj))
        .filter(|s| s.iter().any(|(_, x)| x.get("kinds").is_some()))
        .map(|s| s.len() as u64)
        .max()
        .unwrap_or(0);
    all.iter()
        .filter_map(|(k, e)| {
            let joins = e
                .get("links")
                .and_then(Json::obj)
                .is_some_and(|l| !l.is_empty());
            let parts =
                import_eden::placed::ids_most(e).or_else(|| import_eden::placed::way_ids_most(e));
            match (parts, joins) {
                (None, false) => None,
                (p, j) => Some((k.clone(), p.unwrap_or(0) + if j { bay_slots } else { 0 })),
            }
        })
        .collect()
}

/// The creator's kinds `edit` defines, by full name, as its places of them read them: a definition sent without its full
/// name has the one its record gives. One the world will refuse is read as one it holds: with nothing it can't be read
/// by, so nothing is built from a section that is wrong, and the check says what is.
pub(crate) fn defined_here(
    edit: &replica::edit::Edit,
) -> BTreeMap<String, Arc<replica::kinds::defined::Defined>> {
    use replica::kinds::defined;
    let definition = |op: &replica::edit::Op| {
        let replica::edit::Op::Place { kind, fields, .. } = op else {
            return None;
        };
        if !defined::is_definition(kind.as_str()) {
            return None;
        }
        let Some(replica::encode::Value::Bytes(b)) = fields.get(&defined::ENTRY) else {
            return None;
        };
        match defined::named(fields) {
            Some(full) => defined::stored(full, b),
            None => defined::read(b, &|_| false).ok().map(Arc::new),
        }
    };
    let all = edit.ops.iter().filter_map(definition);
    all.map(|d| (d.full.clone(), d)).collect()
}

/// How many ids `edit`'s places of building kinds may mint with their parts beyond its own operations' ([`ids_most`]),
/// as [`with_buildings`] would add them, and its places of parts the joints [`crate::edit_joins`] adds. Under a build
/// claim no building brings parts, but a part placed into a bay's slot is still joined: the count is the same, at most
/// a few ids more than are minted. A creator's kind (#6859), not in `most`, counts the building (#11540) or the floors and
/// ways its definition declares, read from `tree` or from this edit's own definitions, as [`with_buildings`] reads it.
pub fn parts_ids(
    edit: &replica::edit::Edit,
    most: &BTreeMap<String, u64>,
    tree: &replica::tree::Tree,
) -> u64 {
    use replica::kinds::defined;
    let batch = std::cell::LazyCell::new(|| defined_here(edit));
    let own = |kind: &str| {
        batch
            .get(kind)
            .cloned()
            .or_else(|| defined::defined_named(tree, kind))
            .and_then(|d| {
                import_eden::placed::ids_most(&d.entry)
                    .or_else(|| import_eden::placed::way_ids_most(&d.entry))
            })
    };
    edit.ops
        .iter()
        .filter_map(|op| match op {
            replica::edit::Op::Place { kind, fields, .. } => most
                .get(import_eden::entry_name(kind.as_str(), fields))
                .copied()
                .or_else(|| own(kind.as_str())),
            _ => None,
        })
        .fold(0, u64::saturating_add)
}

/// Whether a kind's entry has a slot that takes a part `structure` reads (one that stands or one that bears): a bay's,
/// a frame stand's.
fn holds_parts(entry: &Json, structure: &sim::structure::Structure) -> bool {
    entry
        .get("slots")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .filter_map(|(_, s)| s.get("kinds").and_then(Json::arr))
        .flatten()
        .filter_map(Json::str)
        .any(|k| structure.is_part(k))
}

/// Every Soul's body on `copy`, in the tree's order (breadth first), as G2 judges it.
pub fn souls(copy: &Replica, kinds: &BTreeMap<String, Kind>) -> Vec<Who> {
    souls_in(copy.tree(), kinds)
}

/// Same G2 observers when a world leave is planned on the current activity tree.
pub(crate) fn souls_in(tree: &replica::tree::Tree, kinds: &BTreeMap<String, Kind>) -> Vec<Who> {
    let mut out = Vec::new();
    let mut queue = VecDeque::from([tree.root()]);
    while let Some(h) = queue.pop_front() {
        let Some(n) = tree.node(h) else { continue };
        queue.extend(tree.children(h).unwrap_or_default());
        if kinds
            .get(n.kind().as_str())
            .is_none_or(|k| k.owner != FAMILY)
        {
            continue;
        }
        let (Some(parent), Some(place)) = (n.parent(), n.place()) else {
            continue;
        };
        out.push(Who {
            soul: n.id(),
            body: n.id(),
            pose: Pose {
                frame: Frame {
                    node: parent,
                    slot: n.slot(),
                },
                position: place.position,
                orientation: place.orientation,
                support: place.support,
            },
            has: sim::walk::water::WALKER,
            crossing: None,
            rise: None,
            held_at: None,
        });
    }
    out
}

/// The bodies the clock thread last handed off (G1d): written once a tick by a pointer swap, read by the edit checker;
/// and the edits it committed since the checker last took them (G1e), with the edit checker's town as the boot built
/// it (#3743), handed off once.
///
/// The clock builds a snapshot only when the edit checker has asked for one since the last ([`Moving::fresh`], S10):
/// at 750 bodies a build cost 2-3.7 ms of every tick, and edits are rare. Each check job carries the tick it was sent
/// at; the checker uses a snapshot built at that tick or later, waiting for the clock's next build when it has none,
/// and never one older.
#[derive(Default)]
pub struct Moving(
    Mutex<Arc<BodySnapshot>>,
    Mutex<Taken>,
    AtomicU64,
    AtomicBool,
    Asked,
);

/// The edit checker's asks for a fresh snapshot (S10): whether one is wanted, and the tick the newest was built at,
/// which a waiting checker watches; whether the clock has stopped, so a checker waiting with no deadline wakes; and the
/// last edit or undo that was answered while it was looked at, which is looked at no further (#10418).
#[derive(Default)]
pub struct Asked {
    wanted: AtomicBool,
    built: Mutex<u64>,
    done: Condvar,
    closed: AtomicBool,
    over: AtomicU64,
}

/// What the clock thread handed the edit checker since it last took (#3743): the town to seed its own with, once,
/// and each edit committed, in order.
#[derive(Default)]
pub struct Taken {
    pub seed: Option<(u64, Town)>,
    pub parts: Vec<Committed>,
}

/// An edit committed (G1e), with the ground prepared for it for the edit checker's town to install (#3743): the
/// third copy of the ground [`PreparedMaps`] built, so that town is not built again. None when no map was prepared.
pub struct Committed {
    pub part: Arc<Part>,
    /// The world's version once it was committed. A crew's part keeps the numbers it was prepared with, which other
    /// entries may have passed by its commit (#9369), so its own numbers never say whether the town holds it.
    pub version: u64,
    pub map: Option<Rebuilt>,
    /// #9369: the map of a load the world already had there: its part is in no log, so no version tells whether the
    /// town holds it, and it moves the town's version on by nothing.
    pub late: bool,
}

/// The authoritative map's immutable preparation input. Basis clones only its existing shared handles.
#[derive(Default)]
pub struct BodySnapshot {
    pub bodies: Arc<Vec<Who>>,
    pub classes: BTreeMap<Id, Size>,
    /// The locked doors and who may undo each (#11442).
    pub locks: Arc<sim::links::locks::Locks>,
    pub movers: Vec<sim::controller::BuildBasis>,
    pub map: Option<Arc<MapBasis>>,
}

pub struct MapBasis {
    pub version: u64,
    pub ground: Id,
    pub stamp: Arc<Versions>,
    pub basis: Basis,
}

/// Two installations prepared off-clock from the same canonical part and authoritative basis.
pub struct PreparedMaps {
    /// The open ground.
    ground: Id,
    pub part: Arc<Part>,
    pub before: Arc<Versions>,
    pub after: Arc<Versions>,
    /// The live town's and the planner's copies, each taken by the commit; a refused one leaves them here.
    pub live: Option<Rebuilt>,
    pub worker: Option<Rebuilt>,
    /// The edit checker's copy (#3743), handed back with the committed part ([`Moving::committed`]).
    pub checker: Option<Rebuilt>,
    pub rebinds: Vec<sim::controller::PreparedRebind>,
    /// The (class, node) surfaces `rebinds` were placed on, kept for a reprepare (B12b) and released off the clock.
    pub surfaces: sim::walk::town::RebindSurfaces,
    /// What a refusal calls the floors the change concerns (#11070), for who is told who stands there.
    called: Option<Called>,
    /// The guard on what stands of an act's things, where their state says so (#11564).
    pub standing: Option<Box<crate::follows::Judged>>,
    /// How often `rebinds` were placed anew at the write itself ([`Self::placed_here`]).
    pub here: u32,
}

impl PreparedMaps {
    /// The live town's copy, until a commit takes it.
    pub fn live(&self) -> Result<&Rebuilt, replica::edit::Refused> {
        self.live.as_ref().ok_or_else(|| replica::edit::Refused {
            op: None,
            name: "edit.stale",
            detail: "the prepared ground is taken".into(),
        })
    }

    pub fn prepare(
        copy: &Replica,
        planned: &sim::edit::Planned,
        reserved: replica::ids::Minter,
        souls: &[Who],
        source: &MapBasis,
    ) -> Result<Self, replica::edit::Refused> {
        Self::prepare_classes(
            copy,
            planned,
            None,
            reserved,
            souls,
            source,
            &BTreeMap::new(),
            &[],
        )
    }
    /// `kept` is the ground the plan's guard built (#3743): installed instead of building it again when it is for the
    /// same part on the same open ground, versions and basis ([`sim::edit::PlannedMap::reuse`]); otherwise built here.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_classes(
        copy: &Replica,
        planned: &sim::edit::Planned,
        kept: Option<sim::edit::PlannedMap>,
        mut reserved: replica::ids::Minter,
        souls: &[Who],
        source: &MapBasis,
        classes: &BTreeMap<Id, Size>,
        movers: &[sim::controller::BuildBasis],
    ) -> Result<Self, replica::edit::Refused> {
        let mut preview = copy.frozen();
        let part =
            sim::edit::commit_classes(&mut preview, &mut reserved, planned, souls, 0, classes)?
                .part;
        let kept = kept.and_then(|k| k.reuse(&part, source.ground, &source.stamp, &source.basis));
        let edit = &planned.checked.edit;
        let named = told(edit.actor, edit.claim.is_some());
        Self::prepare_rebuilt(copy, part, source, movers, kept, named)
    }

    /// The same preparation for an undo's or a redo's part, whose guard on the checker's town built the ground `kept`
    /// (#8714): installed when it is for this part on this basis ([`sim::edit::PlannedMap::reuse`]), else built here.
    pub fn prepare_undo(
        copy: &Replica,
        part: Arc<Part>,
        kept: Option<sim::edit::PlannedMap>,
        source: &MapBasis,
        movers: &[sim::controller::BuildBasis],
    ) -> Result<Self, replica::edit::Refused> {
        let kept = kept.and_then(|k| k.reuse(&part, source.ground, &source.stamp, &source.basis));
        // Nobody undoes under a claim.
        let by = part.effects.first().map(|e| e.envelope.actor);
        let named = by.is_some_and(|by| told(by, false));
        Self::prepare_rebuilt(copy, part, source, movers, kept, named)
    }

    /// The same preparation for a part already made off the clock (a set-down's, #3604), not an edit's plan.
    pub fn prepare_part(
        copy: &Replica,
        part: Arc<Part>,
        source: &MapBasis,
        movers: &[sim::controller::BuildBasis],
    ) -> Result<Self, replica::edit::Refused> {
        Self::prepare_rebuilt(copy, part, source, movers, None, false)
    }

    /// [`PreparedMaps::prepare_part`] with the ground `kept` that the part's guard built (#9242): installed when it is for
    /// this part on this basis ([`sim::edit::PlannedMap::reuse`]), else built here.
    pub fn prepare_kept(
        copy: &Replica,
        part: Arc<Part>,
        kept: sim::edit::PlannedMap,
        source: &MapBasis,
        movers: &[sim::controller::BuildBasis],
    ) -> Result<Self, replica::edit::Refused> {
        let kept = kept.reuse(&part, source.ground, &source.stamp, &source.basis);
        Self::prepare_rebuilt(copy, part, source, movers, kept, false)
    }

    /// The same preparation on a tree that is not the published copy's (#9369: a copy of the checker's own town's), on a
    /// thread that is not the checker's: its cuts are not counted with the checker's. `near` gets the bodies the change
    /// must place again, of which a refusal to place one says no name.
    pub fn prepare_on(
        tree: &Tree,
        header: &replica::effects::Header,
        part: Arc<Part>,
        source: &MapBasis,
        movers: &[sim::controller::BuildBasis],
        near: &mut Vec<Id>,
    ) -> Result<Self, replica::edit::Refused> {
        let rebuilt = Self::cut_on((tree, header), &part, source)?;
        let affected = movers.iter().filter(|b| rebuilt.affects(b, source.ground));
        near.extend(affected.map(|b| b.moved.id));
        Self::rebound(rebuilt, part, source, movers, None)
    }

    fn cut_on(
        (tree, header): (&Tree, &replica::effects::Header),
        part: &Part,
        source: &MapBasis,
    ) -> Result<Rebuilt, replica::edit::Refused> {
        sim::edit::safety::cut(
            &mut tree.frozen(),
            header,
            source.ground,
            &source.stamp,
            &source.basis,
            part,
        )
        .map_err(|detail| replica::edit::Refused {
            op: None,
            name: "edit.map-unchecked",
            detail,
        })
    }

    /// The ground for `part`: `kept` when the plan's guard already built it (#3743), else built here; then the rebinds.
    /// `named`: a refusal says who stands in the way, and on what.
    fn prepare_rebuilt(
        copy: &Replica,
        part: Arc<Part>,
        source: &MapBasis,
        movers: &[sim::controller::BuildBasis],
        kept: Option<Rebuilt>,
        named: bool,
    ) -> Result<Self, replica::edit::Refused> {
        let rebuilt = match kept {
            Some(r) => r,
            None => Self::cut_on((copy.tree(), copy.header()), &part, source)?,
        };
        crate::measures::EDIT_CHECKS.cuts(sim::edit::safety::cuts());
        let called = named.then(|| called(copy.tree(), &rebuilt.touched));
        Self::rebound(rebuilt, part, source, movers, called)
    }

    fn rebound(
        rebuilt: Rebuilt,
        part: Arc<Part>,
        source: &MapBasis,
        movers: &[sim::controller::BuildBasis],
        called: Option<Called>,
    ) -> Result<Self, replica::edit::Refused> {
        let (surfaces, rebinds) = rebuilt
            .prepare_rebind_surfaces(movers, source.ground)
            .map_err(|r| not_placed(r, movers, called.as_ref()))?;
        let (live, worker) = rebuilt.into_pair();
        let checker = Some(live.copy());
        Ok(Self {
            part,
            ground: source.ground,
            before: Arc::clone(&source.stamp),
            after: Arc::new(live.versions.clone()),
            live: Some(live),
            worker: Some(worker),
            checker,
            rebinds,
            surfaces,
            called,
            standing: None,
            here: 0,
        })
    }

    /// On the clock (#10418): the bodies the change concerns, `current`, placed as they stand now on the kept surfaces, a
    /// few lookups for each. None when one of them has no place there.
    pub fn placed_here(
        &self,
        current: &[sim::controller::BuildBasis],
    ) -> Option<Vec<sim::controller::PreparedRebind>> {
        self.surfaces.place(current).ok()
    }

    /// Off the clock (B12b): places the bodies the change concerns again, as they stand now, on the kept surfaces. Others
    /// than were first prepared (#10418) may stand where no surface was kept: those are built then. Nothing else changes:
    /// the map, the part and the bodies judged are the ones first prepared, and the commit judges whoever is there.
    pub fn reprepare(
        &mut self,
        current: &[sim::controller::BuildBasis],
    ) -> Result<(), replica::edit::Refused> {
        let refused = |r| not_placed(r, current, self.called.as_ref());
        if self.surfaces.hold(current) {
            self.rebinds = self.surfaces.place(current).map_err(refused)?;
            return Ok(());
        }
        let (surfaces, rebinds) = self
            .live()?
            .prepare_rebind_surfaces(current, self.ground)
            .map_err(refused)?;
        (self.surfaces, self.rebinds) = (surfaces, rebinds);
        Ok(())
    }
}

/// What a refusal calls the floors a change concerns, each by its node.
type Called = BTreeMap<Id, String>;

/// Whether a refusal may tell `actor` which Soul stands in the way of its change (#11070): the world's creator, who sees
/// every body. Not a claim's helper, which edits `under_claim`, nor an operator of the site: a body may be one they cannot
/// see (#9747).
fn told(actor: Actor, under_claim: bool) -> bool {
    matches!(actor, Actor::Creator(_)) && !under_claim && !replica::operator::acts(actor)
}

/// Each of `floors` as a refusal calls it: the thing it is a floor of, or itself for one that is no thing's part.
fn called(tree: &Tree, floors: &BTreeSet<Id>) -> Called {
    let thing = |floor: Id| {
        let n = tree.handle(floor).and_then(|h| tree.node(h));
        let part = n.filter(|n| plain(n.kind().as_str()) == FLOOR);
        part.and_then(|n| n.parent()).unwrap_or(floor)
    };
    let named = |floor: &Id| (*floor, crate::decks::called(tree, thing(*floor)));
    floors.iter().map(named).collect()
}

/// A change refused for a body it leaves with no place, or one at another height (#9747): the world's own log names the
/// body. The answer does too, with what it is on, for who has the floors `called` ([`told`]); it names nobody to anybody
/// else.
fn not_placed(
    r: sim::walk::town::NotPlaced,
    movers: &[sim::controller::BuildBasis],
    called: Option<&Called>,
) -> replica::edit::Refused {
    let show = replica::world_model::show;
    let mut detail = r.detail.clone();
    if let (Some(body), Some(called)) = (r.body, called) {
        let on = movers.iter().find(|b| b.moved.id == body);
        let on = on.map(|b| b.moved.pose.frame.node);
        let on = on.map(|n| match called.get(&n) {
            Some(thing) => format!(" is on {thing}"),
            None => format!(" is on node {}", show(n)),
        });
        let on = on.unwrap_or_default();
        detail = format!("Soul {}{on}: {}", show(body), r.detail);
    }
    if let Some(body) = r.body {
        eprintln!(
            "worldd: a change has no ground for {}: {}: {}",
            show(body),
            r.name,
            r.detail
        );
    }
    replica::edit::Refused {
        op: None,
        name: r.name,
        detail,
    }
}

impl Moving {
    /// Clock thread: a shared map basis, never a geometry build or whole-tree copy. The first offer, at boot before the
    /// first tick, also hands the edit checker a memory copy of the town to seed its own with (#3743).
    /// `tick` is the tick whose bodies these are: the snapshot is that tick's. Gives the one it takes the place of, often
    /// the last to hold the ground from before an edit of land, for its caller to let go of off the clock (#10541).
    pub fn offer_map(&self, bodies: &Bodies, version: u64, tick: u64) -> Option<Arc<BodySnapshot>> {
        // Seeded already and nobody asked since the last: nothing to build (S10).
        if self.3.load(Ordering::Acquire) && !self.4.wanted.swap(false, Ordering::AcqRel) {
            return None;
        }
        Some(self.build(bodies, version, tick))
    }

    /// Clock thread, as it stops (its queue to the checker dropped, for any reason): no snapshot comes any more, so a
    /// checker waiting for one wakes and refuses its job (S10c).
    pub fn close(&self) {
        let _built = self.4.built.lock().unwrap_or_else(|e| e.into_inner());
        self.4.closed.store(true, Ordering::Release);
        self.4.done.notify_all();
    }

    /// Clock thread: edit or undo `id` was answered, while the edit checker looks at it (#10418).
    pub fn over(&self, id: Id) {
        self.4.over.store(id.counter(), Ordering::Release);
    }

    /// Edit checker: whether anybody waits for edit or undo `id` still: a large one takes seconds, and all that makes the
    /// walkers a new map waits for its end.
    pub fn awaited(&self, id: Id) -> bool {
        self.4.over.load(Ordering::Acquire) != id.counter()
    }

    /// Clock thread: whether the edit checker has asked for a snapshot since the last build (S10).
    pub fn asked(&self) -> bool {
        self.4.wanted.load(Ordering::Acquire)
    }

    /// Edit checker: its town was built whole from the published copy, so it no longer says what the walkers' map
    /// lacks (#9369): the clock's next build seeds it from the walkers' town again.
    pub fn seed_again(&self) {
        self.3.store(false, Ordering::Release);
        self.want();
    }

    /// Clock thread: the edit checker will want a snapshot (a check job is sent): the next offer builds one.
    pub fn want(&self) {
        self.4.wanted.store(true, Ordering::Release);
    }

    fn build(&self, bodies: &Bodies, version: u64, tick: u64) -> Arc<BodySnapshot> {
        if !self.3.swap(true, Ordering::AcqRel) {
            let town = bodies.town.duplicate();
            let mut taken = self.1.lock().unwrap_or_else(|e| e.into_inner());
            // The town handed over has every map caught up so far.
            taken.parts.retain(|c| !c.late);
            taken.seed = Some((version, town));
        }
        let map = Arc::new(MapBasis {
            version,
            ground: bodies.town.ground,
            stamp: Arc::clone(&bodies.form_map),
            basis: bodies.town.basis(),
        });
        let classes = bodies
            .runner
            .controller
            .ids()
            .filter_map(|id| {
                let size = bodies.runner.controller.build(id)?.size;
                (size != Size::Standard).then_some((id, size))
            })
            .collect();
        let now = Arc::new(BodySnapshot {
            bodies: Arc::new(moving(bodies)),
            classes,
            locks: Arc::clone(&bodies.town.locks),
            movers: bodies
                .runner
                .controller
                .bodies()
                .filter_map(|b| bodies.runner.controller.build_basis(b.id))
                .collect(),
            map: Some(map),
        });
        let was = std::mem::replace(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()), now);
        let mut built = self.4.built.lock().unwrap_or_else(|e| e.into_inner());
        *built = (*built).max(tick);
        self.4.done.notify_all();
        was
    }

    /// Edit checker: the bodies as the clock had them at tick `need` or later (S10): a check job's sending tick. With
    /// no such snapshot yet it asks and waits for the clock's next build, at most `wait`; past that it is `Err` with
    /// the newest there is, which a check must refuse by a name its sender may try again (`edit.stale`), never use.
    /// With no `wait` (lockstep) it waits as long as the build takes, so the answer never depends on the machine's
    /// speed: a lockstep clock builds the asked snapshot before it runs another tick. Either wait ends, `Err`, once
    /// the clock has stopped ([`Moving::close`]).
    pub fn fresh(
        &self,
        need: u64,
        wait: Option<std::time::Duration>,
    ) -> Result<Arc<BodySnapshot>, Arc<BodySnapshot>> {
        let built = self.4.built.lock().unwrap_or_else(|e| e.into_inner());
        if *built < need {
            self.4.wanted.store(true, Ordering::Release);
        }
        let built = match wait {
            Some(wait) => {
                self.4
                    .done
                    .wait_timeout_while(built, wait, |n| {
                        *n < need && !self.4.closed.load(Ordering::Acquire)
                    })
                    .unwrap_or_else(|e| e.into_inner())
                    .0
            }
            None => self
                .4
                .done
                .wait_while(built, |n| {
                    *n < need && !self.4.closed.load(Ordering::Acquire)
                })
                .unwrap_or_else(|e| e.into_inner()),
        };
        let ok = *built >= need;
        drop(built);
        if ok {
            Ok(self.current())
        } else {
            Err(self.current())
        }
    }

    pub fn map(&self) -> Option<Arc<MapBasis>> {
        self.current().map.clone()
    }

    /// Clock thread: the tick's bodies replace the last.
    pub fn offer(&self, bodies: Vec<Who>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(BodySnapshot {
            bodies: Arc::new(bodies),
            ..BodySnapshot::default()
        });
    }

    /// The newest bodies handed off.
    pub fn latest(&self) -> Arc<Vec<Who>> {
        Arc::clone(&self.current().bodies)
    }

    pub fn current(&self) -> Arc<BodySnapshot> {
        Arc::clone(&self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Clock thread: an edit committed as `part`, leaving the live replica at `version`, with the ground prepared for
    /// it for the edit checker's town (#3743).
    pub fn committed(&self, part: Arc<Part>, version: u64, map: Option<Rebuilt>) {
        self.1
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .parts
            .push(Committed {
                part,
                version,
                map,
                late: false,
            });
        self.2.fetch_max(version, Ordering::Release);
    }

    /// Clock thread: something was put down as `part`, with the ground `made` for it, if it changed any. One that changed
    /// none (a cup set on a table) is not told to the edit checker's town, which then holds what the walkers' own does.
    /// Told, it had the whole ground built again, seconds in a large world, for the first cup a newcomer put down: it had
    /// never heard of the body that held it.
    pub fn moved(&self, part: &Arc<Part>, version: u64, made: Option<Option<Rebuilt>>) {
        match made {
            Some(map) => self.committed(Arc::clone(part), version, map),
            None => _ = self.2.fetch_max(version, Ordering::Release),
        }
    }

    /// Clock thread: the walkers' map caught up with a load let go without one (#9369), as `part` puts it there.
    pub fn caught_up(&self, part: Arc<Part>, map: Option<Rebuilt>) {
        self.1
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .parts
            .push(Committed {
                part,
                version: 0,
                map,
                late: true,
            });
    }

    /// The version after the last edit committed: a copy at least as new holds every edit.
    pub fn edited(&self) -> u64 {
        self.2.load(Ordering::Acquire)
    }

    /// The edits committed since the last take, in order, and the seed when it is new.
    pub fn take(&self) -> Taken {
        std::mem::take(&mut *self.1.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// The world's one creator as its directory record names it (G1e): `None` while it names none. There is never more
/// than one: a change replaces it.
type CreatorReader = std::sync::Arc<dyn Fn() -> Option<Id> + Send + Sync>;
/// Whether a principal is an operator of the world's site now (`directoryd::accounts::operators`), or why that could
/// not be read.
type OperatorReader = std::sync::Arc<dyn Fn(Id) -> Result<bool, &'static str> + Send + Sync>;
#[derive(Default)]
/// The last value read (`None` before the first read), how to read it now, and how to read who is an operator.
pub struct Creator(
    Mutex<Option<Option<Id>>>,
    Option<CreatorReader>,
    Option<OperatorReader>,
);

impl std::fmt::Debug for Creator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Creator").field(&self.0).finish()
    }
}

impl Creator {
    pub fn new(creator: Option<Id>) -> Creator {
        Creator(Mutex::new(Some(creator)), None, None)
    }

    /// An existing off-clock admission reads the current authority, failing closed when unavailable. `first` is the
    /// start's read, `None` when the store did not answer it.
    pub fn with_reader(first: Option<Option<Id>>, read: CreatorReader) -> Creator {
        Creator(Mutex::new(first), Some(read), None)
    }

    /// With the site's operators beside the creator ([`Creator::admits`]).
    pub fn with_operators(mut self, read: OperatorReader) -> Creator {
        self.2 = Some(read);
        self
    }

    /// Who may edit now, as an edit, an undo or a redo by `actor` is judged against: the world's creator, or, when an
    /// operator of the site asks ([`replica::operator`]), that operator while the site's directory says so. Asked for each
    /// edit, off the clock. An operator is refused by name when it has no role, and as well when that cannot be read;
    /// the creator's own edits ask nothing more than before.
    pub fn admits(&self, actor: Actor) -> Result<Option<Id>, Refused> {
        let Actor::Creator(id) = actor else {
            return Ok(self.get());
        };
        let Some(principal) = replica::operator::principal_of(id) else {
            return Ok(self.get());
        };
        let no = |name, detail| {
            Err(Refused {
                op: None,
                name,
                detail,
            })
        };
        match self.2.as_ref().map(|read| read(principal)) {
            Some(Ok(true)) => Ok(Some(id)),
            Some(Ok(false)) | None => no(
                "not-an-operator",
                "this account is no operator of this world's site: nothing was changed".into(),
            ),
            Some(Err(why)) => no(
                "operator.not-confirmed",
                format!(
                    "whether this account is an operator of this site could not be read just now ({why}): nothing was \
                     changed; try again in a few seconds"
                ),
            ),
        }
    }

    /// The creator as last read, or `None` when no read was answered yet: no store call, so the clock thread may ask.
    /// A thread of its own reads it again each 30 s (`serve.rs` `CREATOR_EVERY`), so for that long after a hand-over, or
    /// until the store answers again, it may be the one before: a question that writes nothing accepts that (#8862).
    pub fn known(&self) -> Option<Option<Id>> {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The creator now, read from the store: never called from the clock thread.
    pub fn get(&self) -> Option<Id> {
        match &self.1 {
            Some(read) => read(),
            None => self.known().flatten(),
        }
    }

    /// Replaces the creator; whether it changed.
    pub fn set(&self, creator: Option<Id>) -> bool {
        let mut c = self.0.lock().unwrap_or_else(|e| e.into_inner());
        c.replace(creator).flatten() != creator
    }
}

/// The edit checker's own town (G1e), for G2b's guard on the town: seeded at boot with a memory copy of the town the
/// boot built (#3743), or, in a world without bodies, built whole from a frozen copy for the first edit (4.5 s on
/// Eden). It is kept as each committed edit leaves the ground, as the walkers' town is: by installing the ground
/// prepared for the edit ([`Committed::map`], #3743), else as G3b does (`Town::rebuild`, then `Town::install`,
/// cutting again only the squares and floors the edit touches). An edit it can't install (its tree is the copy's as
/// built, without what else the world wrote since) has the town built whole again from a copy that holds it. `None`
/// inside: the copy's zone has no open ground or its town could not be built; edits are planned whole.
pub struct TownCopy {
    kinds: BTreeMap<String, Kind>,
    /// The version it was read at, from the walkers' town or built whole, its open ground, and the town. It holds every
    /// part committed by that version. A later one is handed over once and taken whatever its number: several can be
    /// handed over with one version (kinds defined one after another).
    built: Option<(u64, Option<Id>, Option<Town>)>,
    /// The edits handed off and not yet installed, in order ([`TownCopy::add`]).
    pending: Vec<Committed>,
    /// The body classes the seed had prepared (the catalogue's, S12): a town built whole again prepares them too, so
    /// an edit judges each on its kept basis (#6285), never a whole build per class per edit.
    classes: BTreeSet<Size>,
    /// Whether the town is another than when [`TownCopy::if_changed`] was last asked.
    changed: bool,
    /// How many parts have been put on it, and the looks now and then whether they left it as one built whole.
    parts: u64,
    looks: crate::town_compare::Looks,
    /// The world's entry as the walkers' town took it ([`Town::entry`]). The town above keeps none: only the copy places
    /// are filed on is given it ([`crate::edit_places::Projection::stands_after`], #10384).
    pub entry: Option<(Id, Vec3)>,
}

/// `part` with its entries numbered from `next`.
fn renumbered(part: &Part, next: u64) -> Option<Part> {
    let mut p = part.clone();
    for (k, e) in p.effects.iter_mut().enumerate() {
        e.envelope.sequence = next + k as u64;
    }
    Part::read(&encode(&p.to_value()).ok()?).ok()
}

impl TownCopy {
    pub fn new(kinds: BTreeMap<String, Kind>) -> TownCopy {
        TownCopy {
            kinds,
            built: None,
            pending: Vec::new(),
            classes: BTreeSet::new(),
            changed: false,
            parts: 0,
            looks: Default::default(),
            entry: None,
        }
    }

    /// The town, where a seed, an edit or a whole build changed it since this was last asked: for what is told of it
    /// after an edit ([`crate::kept_ways`]).
    pub fn if_changed(&mut self) -> Option<&mut Town> {
        let town = self.built.as_mut().and_then(|(_, _, t)| t.as_mut())?;
        std::mem::take(&mut self.changed).then_some(town)
    }

    /// The same copy with no town (after a check that panicked), keeping its kinds and classes: the next
    /// [`TownCopy::on`] builds the town whole, its classes prepared.
    pub fn reset(&mut self) {
        self.built = None;
        self.pending.clear();
    }

    /// The body classes a town built whole again prepares ([`TownCopy::classes`]).
    pub fn classes(&self) -> &BTreeSet<Size> {
        &self.classes
    }

    /// What the clock thread handed off since the last take ([`Moving::take`]): the seed replaces the town, and the
    /// edits wait for the next [`TownCopy::on`]. Every take is added, so no committed edit is missed.
    pub fn add(&mut self, taken: Taken) {
        if let Some((version, town)) = taken.seed {
            let all = [Size::Small, Size::Medium, Size::Large, Size::Giant];
            self.classes = all
                .into_iter()
                .filter(|&s| town.surfaces_for(s).is_some())
                .collect();
            self.built = Some((version, Some(town.ground), Some(town)));
            self.changed = true;
            self.pending.retain(|c| !c.late);
        }
        self.pending.extend(taken.parts);
    }

    /// The town as of `copy` (whose open ground is `ground`) with the edits added since the last call installed;
    /// built whole from `copy` when there is none yet (unless `idle`: then it waits for its seed or an edit), the ground
    /// differs, or an edit can't be installed. `copy` holds every edit committed. Off the clock thread.
    pub fn on(&mut self, copy: &Replica, ground: Option<Id>, idle: bool) -> Option<&mut Town> {
        if idle && self.built.is_none() {
            return None;
        }
        let committed = std::mem::take(&mut self.pending);
        let mut whole = !matches!(&self.built, Some((_, g, _)) if *g == ground);
        let mut why = "it has none on this open ground".to_string();
        if let Some((read_at, _, Some(town))) = &mut self.built {
            for c in committed {
                let (p, version, map, late) = (c.part, c.version, c.map, c.late);
                if version <= *read_at && !late {
                    continue;
                }
                self.changed = true;
                self.parts += 1;
                // The ground prepared for the edit, as the walkers' town installs it (#3743).
                if let Some(r) = map
                    && town.install(r, &p).is_ok()
                {
                    continue;
                }
                // The town's tree has the edits, not what else the world wrote between them: the edit's entries are
                // numbered on from the town's own, as `Town::install` numbers them.
                let header = town.doors.header.clone();
                let installed = renumbered(&p, town.doors.next).and_then(|p| {
                    let r = sim::edit::safety::cut(
                        &mut town.tree.frozen(),
                        &header,
                        town.ground,
                        &town.versions,
                        &town.basis(),
                        &p,
                    )
                    .map_err(|e| why = format!("a part could not be cut on it: {e}"))
                    .ok()?;
                    town.install(r, &p)
                        .map_err(|e| why = format!("a part could not be installed: {}", e.name))
                        .ok()
                });
                if installed.is_none() {
                    whole = true;
                    break;
                }
            }
        }
        if whole {
            let rules = Rules {
                kinds: self.kinds.clone(),
                ..Rules::default()
            };
            let build = |g| {
                let doors = Doors::new(copy.header().clone(), rules, copy.version());
                let mut t = Town::new(copy.tree().frozen(), g, doors).ok()?;
                // The seed's classes, prepared as the boot prepared them: one whole cut each, here, once (#6285).
                t.prepare_classes(self.classes.iter().copied()).ok()?;
                Some(t)
            };
            let town =
                ground.and_then(|g| crate::measures::EDIT_CHECKS.town_built(&why, || build(g)));
            self.built = Some((copy.version(), ground, town));
            self.changed = true;
        }
        crate::measures::EDIT_CHECKS.cuts(sim::edit::safety::cuts());
        let town = self.built.as_mut().and_then(|(_, _, t)| t.as_mut())?;
        // A served test's look after every part, not one an hour (`crate::town_compare`).
        #[cfg(debug_assertions)]
        if self.changed && !whole && std::env::var_os("WORLDD_TEST_TOWN_COMPARED").is_some() {
            let differs = town.kept().differences();
            let same = differs.as_ref().is_ok_and(Vec::is_empty);
            let says = if same { "as built whole" } else { "DIFFERS" };
            eprintln!("worldd: test-town: {} parts on it: {says}", self.parts);
            if !same {
                eprintln!("worldd: test-town: {differs:.1500?}");
            }
        }
        if idle {
            self.looks.idle(town, self.parts);
        }
        Some(town)
    }
}
/// #8844: where a Soul's body is, as a node and a point in its frame: its pose's place; in a slot, where
/// [`sim::setdown::body_on`] has it on its floor (#9097, [`Who::held_at`]: a seat that runs round its thing where its run
/// has it, a place its thing lists no point for where its entry puts it), else the slot's point its thing lists, else
/// where the world's seats hold it ([`Who::rise`]). None when none says (one read off the tree in a place nothing gives
/// a point for, or one whose thing is away on its own course): BUILDSAFE ([`sim::edit::safety`]) refuses a box near the
/// first, so it is never passed over.
pub fn body_at(tree: &replica::tree::Tree, w: &Who) -> Option<(Id, Vec3)> {
    let frame = w.pose.frame;
    let Some(slot) = frame.slot else {
        return Some((frame.node, w.pose.position));
    };
    if let Some(at) = w.held_at {
        return Some(at);
    }
    if let Some(p) = tree
        .handle(frame.node)
        .and_then(|h| sim::ground::scene::slot_point(tree, h, slot))
    {
        return Some((frame.node, p.plus(w.pose.position).ok()?));
    }
    let here = &w.rise.as_ref()?.here;
    (here.thing == frame.node).then_some((here.floor, here.point))
}

/// #9097: where a body in a place sits or lies, its thing's floor and the point there, as [`sim::setdown::body_on`]
/// reads it with the thing's entry (`points`: the runner's [`sim::host::Runner::slot_points`]) at world time `now`. None
/// for a body in no place, on a thing away on its own course, or in a place nothing gives a point for.
fn held_at(
    town: &sim::walk::town::Town,
    points: Option<&sim::setdown::SlotPoints>,
    now: replica::time::Micros,
    pose: Pose,
) -> Option<(Id, Vec3)> {
    let frame = pose.frame;
    frame.slot?;
    let tree = &town.tree;
    if sim::setdown::carried_away(tree, frame, now) {
        return None;
    }
    let given = |thing: Id, slot: u64| points.and_then(|f| f(tree, thing, slot));
    let local = sim::setdown::body_on(tree, frame, pose.position, &given, now).ok()?;
    // By the town, which has the land read: the tree alone would read every floor of the world, for each body in a place.
    let deck = |thing| town.deck_under(thing);
    let (floor, point, _) =
        crate::edit_places::on_floor_with(tree, Some(town.ground), (frame.node, local), deck)?;
    Some((floor, point))
}

/// Clock thread: each body the controller holds, as G2 judges it: where it stands, sits or lies, the link it is being
/// carried across, and, while it walks, again standing at the next corner of its line. One on its way into a place
/// counts there too, as held in it already (#9747).
pub fn moving(bodies: &Bodies) -> Vec<Who> {
    let (runner, town) = (&bodies.runner, &bodies.town);
    let mut out = Vec::new();
    // What each thing gives the rises of the bodies in it, read once for all of them.
    let mut around = BTreeMap::new();
    for id in runner.controller.ids() {
        let Some(b) = runner.controller.body(id) else {
            continue;
        };
        // #4932: one aboard a driven thing under way is where that thing is now, not where it was put last: held by it, on
        // the ground there, as somebody who stands there is judged.
        let aboard = b.pose.frame.slot.is_some().then_some(b.pose.frame.node);
        let there = aboard.and_then(|t| Some((t, bodies.slots.driven_at(t, runner.now)?)));
        if let Some((thing, position)) = there {
            out.push(Who {
                soul: b.id,
                body: b.id,
                pose: Pose {
                    frame: Frame {
                        node: town.ground,
                        slot: None,
                    },
                    position,
                    orientation: b.pose.orientation,
                    support: Support::Surface {
                        surface: thing,
                        height: 0,
                    },
                },
                has: sim::walk::water::WALKER,
                crossing: None,
                rise: None,
                held_at: None,
            });
            continue;
        }
        let who = Who {
            soul: b.id,
            body: b.id,
            pose: b.pose,
            has: sim::walk::water::WALKER,
            crossing: runner.controller.carrying(b.id),
            // Held in a place: the rise its seat would give it, so BUILDSAFE judges that very rise (#8000).
            rise: runner
                .controller
                .build(b.id)
                .and_then(|build| {
                    let at = b.pose.position;
                    bodies.slots.rise_of(b.id, build, at, &mut around)
                })
                .map(Arc::new),
            held_at: held_at(town, runner.slot_points.as_deref(), runner.now, b.pose),
        };
        out.push(who.clone());
        if let Some(pose) = bodies.slots.going_into(b.id) {
            out.push(Who {
                pose,
                crossing: None,
                rise: (runner.controller.build(b.id))
                    .and_then(|build| {
                        (bodies.slots).rise_of(b.id, build, pose.position, &mut around)
                    })
                    .map(Arc::new),
                held_at: held_at(town, runner.slot_points.as_deref(), runner.now, pose),
                ..who.clone()
            });
        }
        let Some((node, [x, z])) = runner
            .running(b.id)
            .then(|| town.next_corner(b.id))
            .flatten()
        else {
            continue;
        };
        let y = if node == b.pose.frame.node {
            b.pose.position.y
        } else {
            0
        };
        out.push(Who {
            pose: Pose {
                frame: Frame { node, slot: None },
                position: Vec3::new(x, y, z),
                orientation: b.pose.orientation,
                support: Support::Surface {
                    surface: node,
                    height: 0,
                },
            },
            crossing: None,
            rise: None,
            held_at: None,
            ..who
        });
    }
    out
}

/// The Souls G2 judges: the tree's bodies (`tree`, from [`souls`]), except those handed off as moving, which are
/// judged where the controller has them instead (the tree's copy of a body the controller holds is older).
pub fn judged(tree: Vec<Who>, moving: &[Who]) -> Vec<Who> {
    let held: BTreeSet<Id> = moving.iter().map(|w| w.body).collect();
    tree.into_iter()
        .filter(|w| !held.contains(&w.body))
        .chain(moving.iter().cloned())
        .collect()
}

#[cfg(test)]
mod i9097_held_at_tests {
    use super::*;
    use replica::rules::json::{Value as J, parse};

    /// #9097: the hand-off says where a body in a place its thing lists no point for sits: where its thing's entry puts
    /// the place (a stage turned a quarter, its place 3 m along it), on the open ground; nowhere when nothing gives the
    /// place, or while the thing is away on its own course. BUILDSAFE judges it there (`Who::held_at`).
    #[test]
    fn i9097_the_hand_off_says_where_a_body_in_a_place_sits() {
        let mut f = parse(&testworld::generate(1, 0).expect("the test world").text).unwrap();
        let J::Obj(top) = &mut f else { panic!("facts") };
        for (key, value) in top.iter_mut() {
            match (key.as_str(), value) {
                ("kinds", J::Arr(a)) => a.push(
                    parse(&format!(
                        r#"{{"ref":"core-stage@1","hash":"{:064x}","name":"core:stage","form":"point","layer":"solid","door":false,"mesh":false,"slots":2}}"#,
                        0x9097
                    ))
                    .unwrap(),
                ),
                ("things", J::Arr(a)) => {
                    // Things all over the ground, which nobody asks of.
                    for k in 0..200 {
                        let (x, z) = (5_000 * (k % 20), 20_000 + 5_000 * (k / 20));
                        a.push(
                            parse(&format!(
                                r#"{{"id":"far-{k}","def":"core-stage@1","ref":"core-stage@1","parent":null,"pose":[{x},0,{z},0],"world":[{x},0,{z},0],"scale_ppm":1000000,"name":"far-{k}"}}"#
                            ))
                            .unwrap(),
                        );
                    }
                    for (id, x, course) in [("stage", -5_000, ""), ("raft", 5_000, r#","course":{"stations":[[300000000,0,0,10000000],[400000000,0,0,10000000]],"shape":2,"speed":1000000,"t0":0,"within":1000000000}"#)] {
                        a.push(
                            parse(&format!(
                                r#"{{"id":"{id}","def":"core-stage@1","ref":"core-stage@1","parent":null,"pose":[{x},0,-10000,90000],"world":[{x},0,-10000,90000],"scale_ppm":1000000,"name":"{id}"{course}}}"#
                            ))
                            .unwrap(),
                        );
                    }
                }
                _ => {}
            }
        }
        let im = import_eden::load(&f.to_json()).expect("the world loads");
        let (stage, raft, ground) = (im.nodes["stage"], im.nodes["raft"], im.nodes["ground"]);
        let town = sim::walk::town::Town::new(
            im.tree,
            ground,
            sim::links::Doors::new(
                import_eden::header(im.nodes["world"], &im.rules).unwrap(),
                im.rules.clone(),
                0,
            ),
        )
        .expect("the town");
        let seated = |thing| Pose {
            frame: Frame {
                node: thing,
                slot: Some(1),
            },
            position: Vec3::ZERO,
            orientation: replica::pose::Quat::IDENTITY,
            support: Support::Slot,
        };
        // The entry's place: 3 m along the stage's x, which the quarter turn lays along the ground's -z.
        let points: Box<sim::setdown::SlotPoints> = Box::new(|_: &replica::tree::Tree, _, slot| {
            (slot == 1).then_some(sim::setdown::Given {
                at: Vec3::new(3_000_000, 0, 0),
                stand: Vec3::new(3_000_000, 0, 900_000),
            })
        });
        let (x, z) = (-5_000_000, -10_000_000);
        let at = held_at(&town, Some(&*points), 50_000_000, seated(stage)).expect("placed");
        assert_eq!(at.0, ground, "on the open ground");
        // The clock asks this of each body in a place, some ticks of a carry: it reads the thing, not the world.
        town.tree.reset_reads();
        held_at(&town, Some(&*points), 50_000_000, seated(stage)).expect("placed again");
        let (nodes, _) = town.tree.reads();
        assert!(
            (1..100).contains(&nodes),
            "{nodes} nodes read, with 200 things elsewhere"
        );
        assert!(
            (at.1.x - x).abs() <= 1 && (at.1.z - (z - 3_000_000)).abs() <= 1,
            "3 m along the stage, not at its origin: {at:?}"
        );
        assert_eq!(
            held_at(&town, None, 50_000_000, seated(stage)),
            None,
            "nothing gives it"
        );
        assert_eq!(
            held_at(&town, Some(&*points), 50_000_000, seated(raft)),
            None,
            "its thing away on its course"
        );
    }
}

#[cfg(test)]
mod w16_authority_tests {
    use super::*;
    #[test]
    fn w16_current_reader_is_authoritative_and_unavailable_never_uses_cached_founder() {
        let a = Id::new(replica::ids::Scope([1; 16]), 0).unwrap();
        let b = Id::new(replica::ids::Scope([2; 16]), 0).unwrap();
        let current = Arc::new(Mutex::new(Some(a)));
        let read = current.clone();
        let creator = Creator::with_reader(None, Arc::new(move || *read.lock().unwrap()));
        assert_eq!(creator.known(), None, "no read answered yet");
        assert_eq!(creator.get(), Some(a));
        *current.lock().unwrap() = None;
        assert!(creator.set(Some(a)));
        assert_eq!(creator.get(), None);
        assert_eq!(
            creator.known(),
            Some(Some(a)),
            "the last one read, not a read"
        );
        *current.lock().unwrap() = Some(b);
        assert_eq!(creator.get(), Some(b));
        let standalone = Creator::new(Some(a));
        assert_eq!(standalone.get(), Some(a));
        standalone.set(Some(b));
        assert_eq!(standalone.get(), Some(b));
    }
}

#[cfg(test)]
mod class_snapshot_tests {
    use super::*;
    use replica::bodies::{Class, Family, Resource, SkillShape, Want};
    use replica::encode::Name;
    use replica::ids::Scope;
    use replica::kinds::sizes::Build;
    use replica::pose::Quat;
    #[test]
    fn seated_large_body_keeps_its_actual_class_and_current_pose_in_the_guard_snapshot() {
        let facts = testworld::generate(1, 0).unwrap();
        let imported = import_eden::load(&facts.text).unwrap();
        let root = imported.nodes["world"];
        let ground = imported.nodes["ground"];
        let header = import_eden::header(root, &imported.rules).unwrap();
        let next = imported.tree.to_state().next;
        let mut town = Town::new(
            imported.tree,
            ground,
            Doors::new(header, imported.rules, next),
        )
        .unwrap();
        town.prepare_classes([Size::Large]).unwrap();
        let id = Id::new(Scope([0x56; 16]), 1).unwrap();
        let build = Build {
            size: Size::Large,
            ..Build::STANDARD
        };
        let moved = town.surfaces_for(Size::Large).unwrap()[&ground]
            .place_built(
                id,
                Frame {
                    node: ground,
                    slot: None,
                },
                Vec3::new(-40_000_000, 0, 30_000_000),
                Quat::IDENTITY,
                build,
            )
            .unwrap();
        let mut bodies = Bodies::new(town, 50_000).unwrap();
        let family = Family {
            name: Name::new("souls:humanoid").unwrap(),
            resources: vec![Resource {
                name: Name::new("souls:legs").unwrap(),
                class: Class::Locomotion,
                slot: None,
            }],
        };
        bodies.add_body_built(family, moved, build).unwrap();
        let shape = SkillShape {
            name: Name::new("souls:sit").unwrap(),
            claims: vec![Want::All(Class::Locomotion)],
            blocks: Vec::new(),
            cancelled_by: Vec::new(),
        };
        let driver = bodies.runner.controller.claim(id, &shape).unwrap();
        bodies
            .runner
            .controller
            .slot_in(
                id,
                driver,
                Frame {
                    node: ground,
                    slot: Some(1),
                },
                0,
            )
            .unwrap();
        assert_eq!(bodies.runner.controller.bodies().count(), 0);
        let moving = Moving::default();
        moving.offer_map(&bodies, 0, 0);
        let snapshot = moving.current();
        assert_eq!(snapshot.classes.get(&id), Some(&Size::Large));
        assert_eq!(
            snapshot
                .bodies
                .iter()
                .find(|b| b.body == id)
                .unwrap()
                .pose
                .support,
            Support::Slot
        );
        assert!(
            snapshot.movers.is_empty(),
            "slot-owned actors are not surface-rebound"
        );
        assert_eq!(bodies.classes().get(&id), Some(&Size::Large));

        // S10: after the seed, the clock builds a snapshot only when the edit checker asks, and what the checker gets
        // is the one built at the tick it needs or later: the same map and bodies an offer at every tick gives.
        moving.offer_map(&bodies, 7, 7);
        assert_eq!(
            moving.current().map.as_ref().map(|m| m.version),
            Some(0),
            "not asked: not built"
        );
        let asked = std::sync::Arc::new(moving);
        let reader = {
            let m = std::sync::Arc::clone(&asked);
            std::thread::spawn(move || m.fresh(7, Some(std::time::Duration::from_secs(5))))
        };
        while !asked.asked() {
            std::thread::yield_now();
        }
        asked.offer_map(&bodies, 8, 8);
        let Ok(got) = reader.join().unwrap() else {
            panic!("built at tick 8, past the 7 it needed")
        };
        assert_eq!(
            got.map.as_ref().map(|m| m.version),
            Some(8),
            "the next tick's map"
        );
        let every = Moving::default();
        every.offer_map(&bodies, 8, 8);
        let want = every.current();
        assert_eq!(got.classes, want.classes);
        assert_eq!(got.bodies.len(), want.bodies.len());
        for (a, b) in got.bodies.iter().zip(want.bodies.iter()) {
            assert_eq!((a.body, a.pose, a.crossing), (b.body, b.pose, b.crossing));
        }
        // Queued jobs sent at tick 8 (a burst of five seatings): each has the snapshot it needs at once, no tick apart.
        for _ in 0..5 {
            assert!(
                asked.fresh(8, Some(std::time::Duration::ZERO)).is_ok(),
                "no wait for a job sent at the built tick"
            );
        }
        // A free-running clock that stalls past the wait: the checker gets no snapshot older than its job's tick.
        let late = asked.fresh(9, Some(std::time::Duration::from_millis(100)));
        assert!(late.is_err(), "refused, not checked on tick 8's bodies");
        assert!(asked.asked(), "and the next tick builds one");
        // S10c: a checker waiting with no deadline (lockstep) wakes, refused, once the clock stops.
        let waiting = {
            let m = std::sync::Arc::clone(&asked);
            std::thread::spawn(move || m.fresh(9, None))
        };
        asked.close();
        assert!(
            waiting.join().unwrap().is_err(),
            "the clock stopped: refused, never blocked"
        );
    }
}

#[cfg(test)]
mod checker_town_tests {
    use super::*;
    use replica::effects::{
        Actor, Body as EffectBody, Cause, Change, ChangeRec, Effect, Envelope, Rest,
    };
    use replica::encode::Value;
    use replica::world_model::Audience;

    /// A 1 m crate's box set as `node`'s only box, numbered `sequence`.
    fn crate_box(header: &replica::effects::Header, node: Id, sequence: u64, h: u64) -> Part {
        let row = [0u64, 0, 500, 500, 0, 0, h].map(Value::Uint).to_vec();
        set_solids(header, node, sequence, vec![Value::Array(row)])
    }

    /// `node`'s boxes set to `rows`, numbered `sequence`.
    fn set_solids(
        header: &replica::effects::Header,
        node: Id,
        sequence: u64,
        rows: Vec<Value>,
    ) -> Part {
        let change = Change::Set {
            node,
            field: import_eden::F_SOLIDS,
            to: Value::Array(rows),
            by: None,
        };
        let id = |c| Id::new(replica::ids::Scope([0x37; 16]), c).unwrap();
        let e = Effect {
            envelope: Envelope {
                sequence,
                at: 0,
                cause: Cause::Intent(id(1)),
                actor: Actor::Creator(id(2)),
                audience: Audience::Everyone,
                node,
            },
            body: EffectBody::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(header.hash().to_bytes())),
            (2, Value::Array(vec![e.to_value()])),
        ])))
        .unwrap();
        Part::read(&bytes).unwrap()
    }

    /// #10130: nothing is said of a ground that is as one built whole; one that was not cut for what its tree holds is
    /// said in one line.
    #[test]
    fn a_ground_not_renewed_is_said_in_one_line() {
        let facts = testworld::generate(1, 0).unwrap();
        let im = import_eden::load(&facts.text).unwrap();
        let (root, ground) = (im.nodes["world"], im.nodes["ground"]);
        let building = im.nodes["building"];
        let header = import_eden::header(root, &im.rules).unwrap();
        let next = im.tree.to_state().next;
        let doors = Doors::new(header.clone(), im.rules, next);
        let mut town = Town::new(im.tree, ground, doors).unwrap();
        let line = crate::town_compare::said(&town.kept(), 1, std::time::Duration::ZERO);
        let same = "worldd: edit-check.town-compared: as the ground built whole, after 1 parts, ";
        assert!(line.starts_with(same), "{line}");
        assert!(line.ends_with(" of them at work"), "{line}");
        let mut tree = town.tree.frozen();
        tree.apply(&header, &set_solids(&header, building, next, Vec::new()))
            .unwrap();
        town.tree = tree;
        let line = crate::town_compare::said(&town.kept(), 2, std::time::Duration::ZERO);
        assert!(
            line.starts_with("worldd: edit-check.town-differs: "),
            "{line}"
        );
        assert!(
            line.contains(" from the ground built whole, after 2 parts, "),
            "{line}"
        );
        assert!(line.contains(" at x "), "the place: {line}");
        assert!(!line.contains('\n'), "{line}");
    }

    /// #9127: the list of the crossings kept open with no room for a whole body follows the edits: a box across the
    /// building's one stair is on it once the checker's town holds the edit, as a start on the same tree lists it, and
    /// off it when the box is gone. What did not change is not told, and a list not written is written the next time.
    #[test]
    fn i9127_the_list_of_kept_crossings_follows_an_edit() {
        let facts = testworld::generate(1, 0).unwrap();
        let imported = import_eden::load(&facts.text).unwrap();
        let (root, ground) = (imported.nodes["world"], imported.nodes["ground"]);
        let building = imported.nodes["building"];
        let header = import_eden::header(root, &imported.rules).unwrap();
        let next = imported.tree.to_state().next;
        let copy = Replica::restored(header.clone(), imported.tree.frozen(), next);
        let read = |tree| {
            let doors = Doors::new(header.clone(), imported.rules.clone(), next);
            Town::new_reading(tree, ground, doors, true).unwrap()
        };
        let mut town = read(imported.tree.frozen());
        let dir = |name: &str| {
            let d = std::env::temp_dir().join(format!("i9127-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        };
        let (here, anew) = (dir("list"), dir("anew"));
        let file = |d: &std::path::Path| std::fs::read_to_string(d.join("crossings.kept")).ok();
        let mut list = crate::kept_ways::tell(&here, &mut town);
        assert_eq!(file(&here), None, "every crossing has room");

        let mut checker = TownCopy::new(imported.rules.kinds.clone());
        let moving = Moving::default();
        moving.1.lock().unwrap().seed = Some((next, town.duplicate()));
        checker.add(moving.take());
        let seeded = checker.if_changed().expect("the seed");
        assert_eq!(list.renew(seeded), None, "the same as at the start");
        assert!(checker.if_changed().is_none(), "nothing since");

        // The building's own boxes, and one more across the middle of its stair.
        let t = &imported.tree;
        let node = t.node(t.handle(building).unwrap()).unwrap();
        let Some(Value::Array(rows)) = node.fields().get(&import_eden::F_SOLIDS) else {
            panic!("the building's walls");
        };
        let stair = (town.buildings.iter().filter(|b| b.thing == building))
            .flat_map(|b| &b.links)
            .find(|l| l.kind == sim::links::Kind::Stairs)
            .unwrap();
        let (foot, top) = (stair.line[0], stair.line[stair.line.len() - 1]);
        let int = |v: i64| match u64::try_from(v) {
            Ok(v) => Value::Uint(v),
            Err(_) => Value::Nint((-1 - v) as u64),
        };
        let mid = [(foot.x + top.x) / 2_000, (foot.z + top.z) / 2_000];
        let across = [mid[0], mid[1], 100, 500, 0, 0, 2_500, 5, 0].map(int);
        let mut more = rows.clone();
        more.push(Value::Array(across.to_vec()));

        let mut sequence = next;
        let mut edit = |rows: &Vec<Value>, checker: &mut TownCopy| {
            let part = set_solids(&header, building, sequence, rows.clone());
            sequence += 1;
            moving.committed(Arc::new(part), sequence, None);
            checker.add(moving.take());
            checker.on(&copy, Some(ground), true).expect("the town");
        };
        edit(&more, &mut checker);
        let town = checker.if_changed().expect("an edit");
        let said = list.renew(town).expect("one is new");
        assert!(said.contains("1 crossings are open"), "{said}");
        assert!(said.contains("1 of them new, and 0 are gone"), "{said}");
        let now = file(&here).expect("the list");
        assert!(now.starts_with("standard body: link-no-room-kept: Stairs"));
        assert_eq!(now.lines().count(), 1, "{now}");
        crate::kept_ways::tell(&anew, &mut read(town.tree.frozen()));
        assert_eq!(file(&anew), Some(now), "as a start on this tree lists it");

        // The box gone, while the folder cannot be written: said, and made up for the next time.
        std::fs::remove_dir_all(&here).unwrap();
        std::fs::write(&here, "no folder").unwrap();
        edit(rows, &mut checker);
        let town = checker.if_changed().expect("an edit");
        let said = list.renew(town).expect("one is gone");
        assert!(said.contains("0 of them new, and 1 are gone"), "{said}");
        assert!(said.contains("not written"), "{said}");
        std::fs::remove_file(&here).unwrap();
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(here.join("crossings.kept"), "of before").unwrap();
        assert_eq!(list.renew(town), None, "nothing new to say");
        assert_eq!(file(&here), None, "written after all");
        for d in [here, anew] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    /// #6285: the checker's town built whole again (after a check that panicked, or an edit it could not install)
    /// prepares the classes its seed had, so an edit with a medium body present is still judged on the kept basis,
    /// never a whole build of the class's ground on each edit until the world restarts.
    #[test]
    fn a_checkers_town_built_whole_again_keeps_its_seeds_classes() {
        let facts = testworld::generate(1, 0).unwrap();
        let imported = import_eden::load(&facts.text).unwrap();
        let (root, ground) = (imported.nodes["world"], imported.nodes["ground"]);
        let header = import_eden::header(root, &imported.rules).unwrap();
        let next = imported.tree.to_state().next;
        let copy = Replica::restored(header.clone(), imported.tree.frozen(), next);
        let mut town = Town::new(
            imported.tree,
            ground,
            Doors::new(header.clone(), imported.rules.clone(), next),
        )
        .unwrap();
        town.prepare_classes([Size::Medium]).unwrap();
        let mut checker = TownCopy::new(imported.rules.kinds.clone());
        let moving = Moving::default();
        moving.1.lock().unwrap().seed = Some((next, town.duplicate()));
        checker.add(moving.take());
        assert_eq!(checker.classes(), &BTreeSet::from([Size::Medium]));
        let kept = |t: &Town| sim::edit::safety::Known::of(t).keeps(Size::Medium);
        assert!(
            kept(checker.on(&copy, Some(ground), false).unwrap()),
            "the seed"
        );
        // A check that panicked: the town is dropped and built whole for the next edit.
        checker.reset();
        assert!(checker.built.is_none());
        let built = checker.on(&copy, Some(ground), false).expect("built whole");
        assert!(
            built.surfaces_for(Size::Medium).is_some() && kept(built),
            "the medium class prepared, judged on its kept basis"
        );
        // Built whole again on another ground (none): the next town on the ground prepares it too.
        assert!(checker.on(&copy, None, false).is_none());
        let built = checker.on(&copy, Some(ground), false).expect("built whole");
        assert!(kept(built), "the medium class prepared again");
    }

    /// #3743: every edit the clock thread hands off reaches the checker's town, including those taken while the
    /// checker handled a Wear job or refused an edit (no town call between the takes); the first installs the ground
    /// prepared for it, the second is rebuilt as G1e does.
    #[test]
    fn edits_taken_between_checks_still_reach_the_checkers_town() {
        let facts = testworld::generate(1, 0).unwrap();
        let imported = import_eden::load(&facts.text).unwrap();
        let (root, ground) = (imported.nodes["world"], imported.nodes["ground"]);
        let header = import_eden::header(root, &imported.rules).unwrap();
        let next = imported.tree.to_state().next;
        let t = &imported.tree;
        let things: Vec<Id> = t
            .children(t.handle(ground).unwrap())
            .unwrap_or_default()
            .iter()
            .filter_map(|&c| t.node(c))
            .filter(|n| n.fields().contains_key(&import_eden::F_SOLIDS))
            .map(|n| n.id())
            .take(2)
            .collect();
        assert_eq!(things.len(), 2, "two things with solids on the open ground");
        let copy = Replica::restored(header.clone(), imported.tree.frozen(), next);
        let town = Town::new(
            imported.tree,
            ground,
            Doors::new(header.clone(), imported.rules.clone(), next),
        )
        .unwrap();
        let mut checker = TownCopy::new(imported.rules.kinds.clone());
        let moving = Moving::default();
        moving.1.lock().unwrap().seed = Some((next, town.duplicate()));
        checker.add(moving.take());

        let first = crate_box(&header, things[0], next, 1_200);
        let prepared = Town::rebuild(
            town.tree.frozen(),
            &header,
            ground,
            &town.versions,
            &town.basis(),
            &first,
        )
        .unwrap();
        moving.committed(Arc::new(first), next + 1, Some(prepared));
        // A Wear job or a refused edit: taken, no town call.
        checker.add(moving.take());
        let second = crate_box(&header, things[1], next + 1, 900);
        moving.committed(Arc::new(second), next + 2, None);
        checker.add(moving.take());

        let built = checker.on(&copy, Some(ground), false).expect("the town");
        for (thing, h) in [(things[0], 1_200u64), (things[1], 900)] {
            let n = built.tree.node(built.tree.handle(thing).unwrap()).unwrap();
            let solids = n.fields().get(&import_eden::F_SOLIDS).unwrap();
            assert!(
                format!("{solids:?}").contains(&h.to_string()),
                "edit on {thing:?} reached the town: {solids:?}"
            );
        }
        assert_eq!(
            checker.built.as_ref().map(|b| b.0),
            Some(next),
            "the seed's"
        );
    }

    /// What is put down with no new ground made for it (a cup on a table) is not told to the checker's town, which has
    /// never heard of a newcomer's things: told of one, it had the whole ground built again. A check still waits for a
    /// copy that has it.
    #[test]
    fn what_changes_no_ground_has_none_built_again() {
        let facts = testworld::generate(1, 0).unwrap();
        let imported = import_eden::load(&facts.text).unwrap();
        let (root, ground) = (imported.nodes["world"], imported.nodes["ground"]);
        let header = import_eden::header(root, &imported.rules).unwrap();
        let next = imported.tree.to_state().next;
        let copy = Replica::restored(header.clone(), imported.tree.frozen(), next);
        let doors = Doors::new(header.clone(), imported.rules.clone(), next);
        let town = Town::new(imported.tree, ground, doors).unwrap();
        let theirs = Id::new(ground.scope(), 0x7000_0000).unwrap();
        // The version the checker's town was read or built at, once a thing it does not hold was put down.
        let built_at = |told: &dyn Fn(&Moving, Arc<Part>)| {
            let mut checker = TownCopy::new(imported.rules.kinds.clone());
            let moving = Moving::default();
            moving.1.lock().unwrap().seed = Some((next - 1, town.duplicate()));
            told(&moving, Arc::new(crate_box(&header, theirs, next, 90)));
            assert_eq!(moving.edited(), next + 1, "a check waits for it");
            checker.add(moving.take());
            assert!(checker.on(&copy, Some(ground), false).is_some());
            checker.built.as_ref().map(|b| b.0)
        };
        let whole = built_at(&|m, part| m.moved(&part, next + 1, Some(None)));
        assert_eq!(whole, Some(next), "told of it, it is built whole again");
        let kept = built_at(&|m, part| m.moved(&part, next + 1, None));
        assert_eq!(kept, Some(next - 1), "the seed's");
    }

    /// #9369: a crew's part is prepared off the clock and committed later, its numbers those of its preparation. The
    /// checker's town takes it although its own version has passed them meanwhile, and leaves out one it holds.
    #[test]
    fn a_part_committed_after_the_seed_reaches_the_checkers_town_whatever_its_numbers() {
        let facts = testworld::generate(1, 0).unwrap();
        let imported = import_eden::load(&facts.text).unwrap();
        let (root, ground) = (imported.nodes["world"], imported.nodes["ground"]);
        let header = import_eden::header(root, &imported.rules).unwrap();
        let next = imported.tree.to_state().next;
        let t = &imported.tree;
        let mut things = t
            .children(t.handle(ground).unwrap())
            .unwrap_or_default()
            .iter()
            .filter_map(|&c| t.node(c))
            .filter(|n| n.fields().contains_key(&import_eden::F_SOLIDS))
            .map(|n| n.id());
        let two = "two things with solids on the open ground";
        let (thing, other) = (things.next().expect(two), things.next().expect(two));
        drop(things);
        let copy = Replica::restored(header.clone(), imported.tree.frozen(), next);
        let doors = Doors::new(header.clone(), imported.rules.clone(), next);
        let town = Town::new(imported.tree, ground, doors).unwrap();
        let mut checker = TownCopy::new(imported.rules.kinds.clone());
        let moving = Moving::default();
        // The town as the world had it at `next + 5`.
        moving.1.lock().unwrap().seed = Some((next + 5, town.duplicate()));
        checker.add(moving.take());
        // Whether each of `parts` (a thing and its box's height) is in the town once all are handed over with `version`
        // and taken together.
        let mut high = |parts: &[(Id, u64)], version: u64| -> Vec<bool> {
            for &(thing, h) in parts {
                // Prepared when the world was at `next`.
                let part = crate_box(&header, thing, next, h);
                moving.committed(Arc::new(part), version, None);
            }
            checker.add(moving.take());
            let built = checker.on(&copy, Some(ground), false).expect("the town");
            let has = |&(thing, h): &(Id, u64)| {
                let n = built.tree.node(built.tree.handle(thing).unwrap()).unwrap();
                let solids = n.fields().get(&import_eden::F_SOLIDS).unwrap();
                format!("{solids:?}").contains(&h.to_string())
            };
            parts.iter().map(has).collect()
        };
        assert_eq!(high(&[(thing, 1_234)], next + 5), [false], "in the seed");
        assert_eq!(high(&[(thing, 1_357)], next + 7), [true], "after it");
        // Kinds defined one after another are all handed over with the version the last one left (`put_pins`).
        let both = [(thing, 1_468), (other, 1_579)];
        assert_eq!(high(&both, next + 9), [true, true], "two at one version");
        assert_eq!(high(&[(thing, 1_681)], next + 9), [true], "and one more");
    }
}

#[cfg(test)]
mod afloat {
    use super::Afloat;

    const fn at(y: i64, ground: i64, level: Option<i64>) -> Afloat {
        Afloat { y, ground, level }
    }

    /// A pond, dry land and a river, and a move from one to the other by a distance: as high over the ground as before.
    const POND: Afloat = at(0, -1_400_000, Some(-200_000));
    const LAND: Afloat = at(0, 300_000, None);
    const RIVER: Afloat = at(0, -1_000_000, Some(500_000));

    fn by(from: Afloat, y: i64, to: Afloat) -> i64 {
        let from = Afloat { y, ..from };
        let sent = y - from.ground + to.ground;
        Afloat { y: sent, ..to }.put(Some(from))
    }

    /// #11249: what the page's `movedTo` (apps/web/src/v2-engine/on-water.ts) says of the same places.
    #[test]
    fn i11249_one_moved_by_a_distance_rests_where_it_rested() {
        assert_eq!(by(POND, -200_000, LAND), 300_000, "from the water to land");
        assert_eq!(by(LAND, 300_000, POND), -200_000, "and back");
        assert_eq!(by(POND, -200_000, RIVER), 500_000, "to a higher water");
        assert_eq!(by(POND, -1_400_000, RIVER), 500_000, "from the bed");
        assert_eq!(by(LAND, 2_300_000, POND), 1_800_000, "2 m over both");
        // The water sank by 0.3 m since, rose by 0.4 m, or its bed was dug 0.5 m deeper and the boat with it.
        let sunk = at(0, -1_400_000, Some(-500_000));
        assert_eq!(by(sunk, -200_000, LAND), 600_000, "0.3 m over both");
        assert_eq!(by(POND, -600_000, LAND), 300_000, "it comes up");
        let dug = at(0, -1_900_000, Some(-200_000));
        assert_eq!(by(dug, -700_000, LAND), 300_000, "and here");
        // The water was taken away: the boat hangs over the dry bed, and as far over the land.
        let gone = at(0, -1_400_000, None);
        assert_eq!(by(gone, -200_000, LAND), 1_500_000, "as far over the land");
    }

    /// A height given on purpose stays, and so does the one that the page has worked out.
    #[test]
    fn i11249_a_height_of_its_own_stays() {
        for (to, ys) in [
            (POND, [-1_100_000, -200_000, 1_800_000]),
            (LAND, [0, 300_000, 2_300_000]),
            (RIVER, [-600_000, 500_000, 2_500_000]),
        ] {
            for y in ys {
                let to = Afloat { y, ..to };
                assert_eq!(to.put(None), y, "placed");
                for from in [POND, LAND, RIVER] {
                    let from = Afloat {
                        y: from.rests(),
                        ..from
                    };
                    if y - to.ground != from.y - from.ground {
                        assert_eq!(to.put(Some(from)), y, "moved there");
                    }
                }
            }
        }
        // A wreck in the water and a hull half in the ground, moved along: the same height again is on purpose too.
        assert_eq!(by(POND, -1_100_000, POND), -1_100_000);
        assert_eq!(by(LAND, 0, LAND), 0);
        // Water too shallow to float it is no water to it: at the ground's height it stays there.
        assert_eq!(at(-250_000, -250_000, None).put(None), -250_000);
    }
}
