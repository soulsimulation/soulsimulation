//! Terrain and water (Engine v2 G5, #2762): a creator's landform (a hill, a range, a lake, a river) as an edit.
//!
//! - **The batch.** The creator's client expands a landform (soul's `src/creator/terrain`) with today's
//!   `packages/ground` as a tool (`v2/tools/terrain`): one place node for the landform under the open ground (its
//!   parameters, and for a lake or a pond the water itself: a place of water with its outline and level, as N1 imports
//!   Eden's waters), the open ground's tiles with the changed ones patched (`F_TILES`, N1's bytes), and a move for
//!   each thing resting on the changed ground, lifted or lowered by the ground's change under its origin. Undoing the
//!   batch (G4) takes the node away and gives the ground its tiles back.
//! - **The ground follows** through G3: `F_TILES` is a field the open ground is cut from, so the commit rebuilds the
//!   open ground off the clock and the walks planned on it are planned again (`crate::walk::town::Town::rebuild`).
//!   Steep cells (N11a) and water (N11b) are cut as they always are, and each route keeps to the ground its body's
//!   abilities allow (N5's masks), so a body that cannot wade goes round a pond.
//! - **What is refused**, by name ([`REFUSED`]), whole, before anything is minted or written:
//!   - [`UNDER_SOUL`]: a Soul's body stands on the open ground within its radius of a cell whose height the edit
//!     changes. Judged on the commit tick against the bodies as they stand then ([`Guard::judge`], lookups only).
//!   - [`UNDER_BUILDING`]: a thing holding a floor with a room stands where the ground changes (the box round its
//!     floors' surfaces, on the open ground): the ground is not re-terraced under a building (today's server does not
//!     re-check a joined or load-bearing part under a terrain edit either, `docs/architecture/godmode.md`).
//!   - [`STANDS_ON`]: a thing stands on a tile that a rows-out operation takes away, by the rule an undo keeps to
//!     (`crate::ground::open::standing_on`), and stays there. Each such thing is named with its tiles.
//!   - [`UNSETTLED`]: a thing resting on the open ground whose origin's ground the edit raises or lowers, and which the
//!     batch does not move by exactly that change (a pose change written in the batch, never a silent move). One that
//!     lies in a water goes with the water instead (`worldd::afloat`, #12300).
//!   - [`MALFORMED`]: the tiles cannot be read, their size changes, or their sample counts differ.
//! - **The heights compared** are N1's samples: a cell changes when one of its four corners does.
//! - **An undo and a redo are asked the same** ([`undone`], #10541), of what stands there by now: a Soul's body refuses
//!   them for as long as it does; a building, or a thing at rest that they don't move, keeps the ground as it is, named
//!   with it. Then what the edit had put on the ground as it had shaped it, and the places it had laid there, stay as
//!   well ([`lies_otherwise`]): none of them hangs over the ground or is in it. Where the undo named its edit and all of
//!   it stayed, the same undo takes it back later, whole; else the edit counts as undone, and it takes a redo first.
//!
//! Not here: erosion, tides, weather that changes movement, a terrain edit under a body that is not standing on the
//! open ground (a body in a seat is judged by G2's in-use rule, as the seat's move is), a landform that only adds a
//! water over unchanged ground under a Soul.

#[cfg(test)]
mod tests;

use super::safety::Who;
use crate::ground::open::stands_where;
use crate::ground::scene::{
    F_SURFACES, F_TILE_SIZE, F_TILES, FLOOR, PLACE, ROOM, Terrain, tile_box, tile_key, tiles_box,
    xform_to,
};
use crate::ground::{HUMAN_RADIUS, MARGIN};
use replica::apply::Replica;
use replica::edit::{Checked, Op, Ref, Refused, merged_rows, row_at};
use replica::effects::{Body, Change, ChangeRec, Header, Part};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::Vec3;
use replica::read::Read;
use replica::tree::{Handle, Tree};
use replica::world_model::{plain, show};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A Soul's body stands where the ground changes.
pub const UNDER_SOUL: &str = "edit.terrain-under-soul";
/// A building stands where the ground changes.
pub const UNDER_BUILDING: &str = "edit.terrain-under-building";
/// A thing resting where the ground changes is not moved with it.
pub const UNSETTLED: &str = "edit.terrain-unsettled";
/// A thing stands on ground that the edit takes out.
pub const STANDS_ON: &str = "edit.terrain-stands-on";
/// The tiles cannot be read, or their size or sample counts change.
pub const MALFORMED: &str = "edit.terrain-malformed";
/// The ground would reach farther than [`GROUND_MOST`].
pub const TOO_LARGE: &str = "edit.ground-too-large";
/// New tiles touch neither the ground that is there nor, tile by tile, each other up to it.
pub const APART: &str = "edit.ground-apart";
/// Every refusal a terrain edit has of its own (A3's list).
pub const REFUSED: [&str; 7] = [
    UNDER_SOUL,
    UNDER_BUILDING,
    STANDS_ON,
    UNSETTLED,
    MALFORMED,
    TOO_LARGE,
    APART,
];

/// The most the open ground's tiles may reach from side to side on an axis after an edit, µm: 16 km, as a creator's
/// client has it (#10490).
pub const GROUND_MOST: i64 = replica::edit::reach::GROUND_MOST_MM * 1000;

fn refused(name: &'static str, detail: impl Into<String>) -> Refused {
    Refused {
        op: None,
        name,
        detail: detail.into(),
    }
}

/// A terrain edit as planned off the clock: the open ground, the cells whose heights change (by global cell index,
/// each `cell` µm a side), and each thing resting there that the batch leaves where it was, with the height it should
/// have been lifted to.
#[derive(Clone, Debug)]
pub struct Guard {
    ground: Id,
    cell: i64,
    cells: BTreeSet<(i64, i64)>,
    /// The things that stand on tiles that are taken out, each with those tiles. Who stands there is the tick's to say
    /// ([`UNDER_SOUL`]): an edit is tried out before it with nobody named.
    on: Vec<(Id, BTreeSet<(i64, i64)>)>,
    /// The tiles that are taken out, and a tile's side (µm).
    gone: (i64, BTreeSet<(i64, i64)>),
    unsettled: Vec<(Id, i64)>,
}

/// The tiles of the open ground `g` in `tree`: each (tx, tz) with its samples a side and its heights, mm.
type Tiles = BTreeMap<(i64, i64), (usize, Vec<i32>)>;
/// One of them.
type Tile = ((i64, i64), (usize, Vec<i32>));

fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

fn row(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        _ => &[],
    }
}

fn tiles(tree: &Tree, g: Handle) -> Result<(Option<i64>, Tiles), String> {
    let node = tree.node(g).ok_or("the open ground is gone")?;
    let f = node.fields();
    let size = f.get(&F_TILE_SIZE).and_then(int);
    let all = f.get(&F_TILES).map(row).unwrap_or(&[]).iter();
    Ok((size, all.map(tile).collect::<Result<_, _>>()?))
}

/// One tile of the open ground, from its row.
fn tile(r: &Value) -> Result<Tile, String> {
    let [tx, tz, Value::Bytes(h), Value::Bytes(c)] = row(r) else {
        return Err("a terrain tile is [tx, tz, heights, classes]".into());
    };
    let n = c.len().isqrt();
    if n == 0 || n * n != c.len() || h.len() != (n + 1) * (n + 1) * 4 {
        return Err("a terrain tile's heights and classes do not agree".into());
    }
    let heights = h
        .chunks_exact(4)
        .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let key = (int(tx).ok_or("a tile's tx")?, int(tz).ok_or("a tile's tz")?);
    Ok((key, (n, heights)))
}

/// The cells, by global index, whose corners differ between `old` and `new` (a missing tile is flat at 0), and their
/// samples a side.
fn changed(old: &Tiles, new: &Tiles) -> Result<(usize, BTreeSet<(i64, i64)>), String> {
    let mut n_all = None;
    let mut cells = BTreeSet::new();
    let keys: BTreeSet<(i64, i64)> = old.keys().chain(new.keys()).copied().collect();
    for k in keys {
        let (a, b) = (old.get(&k), new.get(&k));
        let n = b.or(a).map_or(0, |t| t.0);
        if a.is_some_and(|a| a.0 != n) || n_all.is_some_and(|m| m != n) {
            return Err("terrain tiles of different sample counts".into());
        }
        n_all = Some(n);
        if a.map(|t| &t.1) == b.map(|t| &t.1) {
            continue;
        }
        let w = n + 1;
        let at = |t: Option<&(usize, Vec<i32>)>, i: usize| t.map_or(0, |t| t.1[i]);
        for j in 0..w {
            for i in 0..w {
                if at(a, j * w + i) == at(b, j * w + i) {
                    continue;
                }
                // The cells this sample is a corner of.
                for (di, dj) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (ci, cj) = (i as i64 - di, j as i64 - dj);
                    let n = n as i64;
                    if (0..n).contains(&ci) && (0..n).contains(&cj) {
                        cells.insert((k.0 * n + ci, k.1 * n + cj));
                    }
                }
            }
        }
    }
    Ok((n_all.unwrap_or(1), cells))
}

/// Whether `node` holds a floor with a room: a building, never re-terraced.
fn building(tree: &Tree, h: Handle) -> Vec<Handle> {
    let mut floors = Vec::new();
    let mut stack = vec![h];
    while let Some(x) = stack.pop() {
        let kids = tree.children(x).unwrap_or(&[]);
        let kind = |c: Handle| tree.node(c).map(|n| plain(n.kind().as_str()).to_owned());
        if kind(x).as_deref() == Some(FLOOR)
            && kids.iter().any(|&c| kind(c).as_deref() == Some(ROOM))
        {
            floors.push(x);
        }
        stack.extend(kids.iter().copied());
    }
    floors
}

/// The box `[x0, z0, x1, z1]` (µm, the open ground's frame) round the surfaces of `floors`.
fn bounds(tree: &Tree, g: Handle, floors: &[Handle]) -> Result<[i64; 4], String> {
    let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for &f in floors {
        let x = xform_to(tree, f, g)?;
        let rows = tree
            .node(f)
            .and_then(|n| n.fields().get(&F_SURFACES).cloned());
        for s in rows.as_ref().map(row).unwrap_or(&[]) {
            let [y, ring] = row(s) else {
                return Err("a surface is [y, ring]".into());
            };
            let y = int(y).ok_or("a surface's y")? * 1000;
            for p in row(ring) {
                let [px, pz, ..] = row(p) else {
                    return Err("a point is [x, z]".into());
                };
                let (px, pz) = (int(px).ok_or("a point")?, int(pz).ok_or("a point")?);
                let q = x.point(Vec3::new(px * 1000, y, pz * 1000))?;
                bb = [
                    bb[0].min(q.x),
                    bb[1].min(q.z),
                    bb[2].max(q.x),
                    bb[3].max(q.z),
                ];
            }
        }
    }
    Ok(bb)
}

impl Guard {
    /// Whether a changed cell meets the box `[x0, z0, x1, z1]` (µm).
    fn meets(&self, bb: [i64; 4]) -> bool {
        let c = |v: i64| v.div_euclid(self.cell);
        let (i0, j0, i1, j1) = (c(bb[0]), c(bb[1]), c(bb[2]), c(bb[3]));
        if (i1 - i0 + 1).saturating_mul(j1 - j0 + 1) > self.cells.len() as i64 {
            return self
                .cells
                .iter()
                .any(|&(i, j)| (i0..=i1).contains(&i) && (j0..=j1).contains(&j));
        }
        (i0..=i1).any(|i| (j0..=j1).any(|j| self.cells.contains(&(i, j))))
    }

    /// The cells whose heights change.
    pub fn cells(&self) -> usize {
        self.cells.len()
    }

    /// On the commit tick: nothing was put on a tile that is taken out since the edit was looked at, at `version`; else
    /// it is `edit.stale`, and asked again it names that thing. Only the things that changed since are looked at, and none
    /// where something stood there already: [`Guard::judge`] refuses that, with its name.
    pub fn still(&self, live: &Replica, version: u64) -> Result<(), Refused> {
        let (side, gone) = &self.gone;
        if gone.is_empty() || !self.on.is_empty() {
            return Ok(());
        }
        let tree = live.tree();
        let new = |id: Id| live.stamp(id) > version && !super::is_body(tree, id);
        let on = stands_where(tree, self.ground, (*side, gone), &new)
            .map_err(|why| refused(MALFORMED, why))?;
        match on.first() {
            Some((id, _)) => Err(refused(
                "edit.stale",
                format!("{} came to stand where ground is taken out", show(*id)),
            )),
            None => Ok(()),
        }
    }

    /// On the commit tick, lookups only: refuses the edit by the first Soul whose body stands on the open ground within
    /// its radius of a changed cell ([`UNDER_SOUL`]), then by the things it leaves where they were ([`UNSETTLED`]).
    pub fn judge(&self, bodies: &[Who]) -> Result<(), Refused> {
        let r = (HUMAN_RADIUS + MARGIN) * 1000;
        let under: Vec<&Who> = bodies
            .iter()
            .filter(|w| w.pose.frame.node == self.ground && w.pose.frame.slot.is_none())
            .filter(|w| {
                let p = w.pose.position;
                self.meets([p.x - r, p.z - r, p.x + r, p.z + r])
            })
            .collect();
        if !under.is_empty() {
            let text: Vec<String> = under
                .iter()
                .map(|w| {
                    let p = w.pose.position;
                    format!(
                        "{} stands at ({}, {}) mm, where the ground changes",
                        show(w.soul),
                        p.x / 1000,
                        p.z / 1000
                    )
                })
                .collect();
            return Err(refused(UNDER_SOUL, text.join("\n")));
        }
        let stands: Vec<String> = self
            .on
            .iter()
            .map(|(t, tiles)| {
                let tiles = tiles.iter().map(|(x, z)| format!("({x}, {z})"));
                let tiles = tiles.collect::<Vec<_>>().join(" ");
                format!("{} stands on ground that is taken out: {tiles}", show(*t))
            })
            .collect();
        if !stands.is_empty() {
            return Err(refused(STANDS_ON, stands.join("\n")));
        }
        let left: Vec<String> = self
            .unsettled
            .iter()
            .filter(|(t, _)| !bodies.iter().any(|w| w.body == *t))
            .map(|(t, y)| {
                format!(
                    "{} rests where the ground changes; the batch must move it to y = {y} µm",
                    show(*t)
                )
            })
            .collect();
        if !left.is_empty() {
            return Err(refused(UNSETTLED, left.join("\n")));
        }
        Ok(())
    }
}

/// Whether a change of `part` writes the tiles of `ground` or their size.
fn writes_tiles(part: &Part, ground: Id) -> bool {
    let of = |c: &ChangeRec| match &c.change {
        Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
            *node == ground && (*field == F_TILES || *field == F_TILE_SIZE)
        }
        _ => false,
    };
    part.effects
        .iter()
        .any(|e| matches!(&e.body, Body::Changes(cs) if cs.iter().any(of)))
}

/// Refuses the ground `ground` that `part` made of `before`'s, `after`, where [`grows`] does, before anything is cut for
/// it.
pub fn grown(before: &Tree, after: &Tree, ground: Id, part: &Part) -> Result<(), Refused> {
    if !writes_tiles(part, ground) {
        return Ok(());
    }
    let keys = |t| Terrain::keys(t, ground).map_err(|e| refused(MALFORMED, e));
    let Some((side, now)) = keys(after)? else {
        return Ok(());
    };
    // A ground whose tiles change their size is refused with the guard (`MALFORMED`).
    let was = keys(before)?.map_or(Vec::new(), |(_, k)| k);
    grows(side, &was, &now)
}

/// Refuses tiles `now` (each (tx, tz), `side` µm a side) after `was` where they reach past [`GROUND_MOST`]
/// ([`TOO_LARGE`]) or some lie apart from the rest ([`APART`]). A ground that reaches farther already may stay so and
/// change inside, and the first tiles on a ground that has none may lie as they like.
fn grows(side: i64, was: &[(i64, i64)], now: &[(i64, i64)]) -> Result<(), Refused> {
    let (from, to) = (tiles_box(side, was), tiles_box(side, now));
    if let Some(b) = to {
        let within =
            from.is_some_and(|a| a[0] <= b[0] && a[1] <= b[1] && a[2] >= b[2] && a[3] >= b[3]);
        let [w, d] = [0, 1].map(|k| b[k + 2].saturating_sub(b[k]));
        if !within && (w > GROUND_MOST || d > GROUND_MOST) {
            // Whole metres, rounded up: what is over the most reads as more than it.
            let m = |um: i64| um / 1_000_000 + i64::from(um % 1_000_000 > 0);
            return Err(refused(
                TOO_LARGE,
                format!(
                    "the ground would reach {} m by {} m; it reaches {} m a side at most; next: grow it less far",
                    m(w),
                    m(d),
                    m(GROUND_MOST)
                ),
            ));
        }
    }
    let old: BTreeSet<(i64, i64)> = was.iter().copied().collect();
    let mut new: BTreeSet<(i64, i64)> = now.iter().copied().filter(|k| !old.contains(k)).collect();
    // From the ground that was there and stays, over each new tile that shares an edge with one reached.
    let mut reached: Vec<(i64, i64)> = now.iter().copied().filter(|k| old.contains(k)).collect();
    // Where none of it stays, from the ground that was there.
    if reached.is_empty() {
        reached = was.to_vec();
    }
    while let Some((x, z)) = reached.pop() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let next = (x.saturating_add(dx), z.saturating_add(dz));
            if new.remove(&next) {
                reached.push(next);
            }
        }
    }
    let (Some(there), Some(&far)) = (from, new.first()) else {
        return Ok(());
    };
    let at = |b: [i64; 4]| {
        let [x0, z0, x1, z1] = b.map(|v| v / 1_000_000);
        format!("x {x0} to {x1} m, z {z0} to {z1} m")
    };
    Err(refused(
        APART,
        format!(
            "new ground at {} does not touch the ground that is there, {}; next: grow the ground edge to edge",
            at(tile_box(side, far)),
            at(there)
        ),
    ))
}

/// Off the clock thread, on the frozen copy `before`, with the would-be `part` of `checked`: the guard of an edit that
/// sets the open ground's tiles, none for any other edit. Refuses a building on the changed ground and malformed
/// tiles here; the Souls and the resting things are judged on the commit tick ([`Guard::judge`]).
pub fn guard(
    before: &Tree,
    header: &Header,
    ground: Option<Id>,
    checked: &Checked,
    part: &Part,
) -> Result<Option<Guard>, Refused> {
    let Some(ground) = ground else {
        return Ok(None);
    };
    let sets_tiles = checked.edit.ops.iter().any(|op| {
        matches!(op, Op::Set { node: Ref::Node(n), field, .. }
            | Op::Rows { node: Ref::Node(n), field, .. }
            | Op::RowsOut { node: Ref::Node(n), field, .. }
            if *n == ground && (*field == F_TILES || *field == F_TILE_SIZE))
    });
    if !sets_tiles {
        return Ok(None);
    }
    let bad = |e: String| refused(MALFORMED, e);
    let mut after = before.frozen();
    after
        .apply(header, part)
        .map_err(|e| bad(format!("{}: {}", e.name, e.detail)))?;
    let (gb, ga) = (
        before
            .handle(ground)
            .ok_or_else(|| bad("no open ground".into()))?,
        after
            .handle(ground)
            .ok_or_else(|| bad("no open ground".into()))?,
    );
    let ((size0, old), (size1, new)) = (
        tiles(before, gb).map_err(bad)?,
        tiles(&after, ga).map_err(bad)?,
    );
    let Some(size) = size1 else {
        return Err(bad("the open ground's tiles have no size".into()));
    };
    if size <= 0 || size0.is_some_and(|s| s != size) {
        return Err(bad(format!(
            "the tile size changes from {size0:?} to {size} mm"
        )));
    }
    let (n, mut cells) = changed(&old, &new).map_err(bad)?;
    // Ground that is taken out goes from under who stands on it, however flat it lies.
    let takes_out = checked.edit.ops.iter().any(
        |op| matches!(op, Op::RowsOut { node: Ref::Node(n), field: F_TILES, .. } if *n == ground),
    );
    let gone: BTreeSet<(i64, i64)> = match takes_out {
        true => old
            .keys()
            .filter(|k| !new.contains_key(k))
            .copied()
            .collect(),
        false => BTreeSet::new(),
    };
    let n = n as i64;
    for (tx, tz) in &gone {
        cells.extend((0..n * n).map(|c| (tx * n + c % n, tz * n + c / n)));
    }
    let on = match gone.is_empty() {
        true => Vec::new(),
        false => {
            let thing = |id: Id| !super::is_body(&after, id);
            stands_where(&after, ground, (size * 1000, &gone), &thing).map_err(bad)?
        }
    };
    let guard = Guard {
        ground,
        cell: size * 1000 / n,
        cells,
        on,
        gone: (size * 1000, gone),
        unsettled: Vec::new(),
    };
    let mut unsettled = Vec::new();
    for (id, how) in stands(before, &after, ground, &guard).map_err(bad)? {
        match how {
            Stands::Building => {
                return Err(refused(
                    UNDER_BUILDING,
                    format!("{} stands where the ground changes", show(id)),
                ));
            }
            // A Soul moves by itself: where it stands is the judge's to say ([`UNDER_SOUL`]), with everybody there named.
            Stands::Rests(_) if super::is_body(before, id) => {}
            // One that lies in a water goes with the water, as the world has put it (#12300).
            Stands::Rests(_) if checked.afloat.contains(&id) => {}
            Stands::Rests(want) => unsettled.push((id, want)),
        }
    }
    Ok(Some(Guard { unsettled, ..guard }))
}

/// How a thing stands on the open ground where its heights change.
enum Stands {
    Building,
    /// It rests there, and is not moved with the ground, which would have it at this height, µm.
    Rests(i64),
}

/// The things on the open ground `ground` of `before` that stand where `after`, the world with the change that `guard` is
/// of, has it higher or lower: each building, and each thing at rest that it doesn't move by just that.
fn stands(
    before: &Tree,
    after: &Tree,
    ground: Id,
    guard: &Guard,
) -> Result<Vec<(Id, Stands)>, String> {
    let gb = before.handle(ground).ok_or("no open ground")?;
    let (t0, t1) = (Terrain::of(before, ground)?, Terrain::of(after, ground)?);
    let height =
        |t: &Option<Terrain>, p: Vec3| t.as_ref().and_then(|t| t.height_at(p.x, p.z)).unwrap_or(0);
    let mut out = Vec::new();
    for &c in before.children(gb).unwrap_or(&[]) {
        let Some(node) = before.node(c) else { continue };
        if plain(node.kind().as_str()) == PLACE {
            continue;
        }
        let floors = building(before, c);
        if !floors.is_empty() {
            let bb = bounds(before, gb, &floors)?;
            // One that stands on ground that is taken out is named for that.
            let named = guard.on.iter().any(|(t, _)| *t == node.id());
            if bb[0] <= bb[2] && !named && guard.meets(bb) {
                out.push((node.id(), Stands::Building));
            }
            continue;
        }
        let (Some(p), None) = (node.place(), node.slot()) else {
            continue;
        };
        let rise = height(&t1, p.position) - height(&t0, p.position);
        if rise == 0 {
            continue;
        }
        let want = p.position.y + rise;
        let now = after
            .handle(node.id())
            .and_then(|h| after.node(h))
            .and_then(|n| n.place());
        let lifted = now.is_some_and(|q| {
            q.position == Vec3::new(p.position.x, want, p.position.z)
                && q.orientation == p.orientation
        });
        if !lifted {
            out.push((node.id(), Stands::Rests(want)));
        }
    }
    Ok(out)
}

/// Where `after` has the open ground `ground` higher or lower than `before`: the guard of an undo or a redo, that
/// refuses it for the Souls that stand there; none where it is as high everywhere. Only tiles that differ are read.
fn apart(before: &Tree, after: &Tree, ground: Id) -> Result<Option<Guard>, String> {
    type Rows<'a> = BTreeMap<(i64, i64), &'a Value>;
    fn by_key(tiles: Option<&Value>) -> Rows<'_> {
        let rows = tiles.map(row).unwrap_or(&[]).iter();
        rows.filter_map(|r| Some((tile_key(r)?, r))).collect()
    }
    let fields = |t: &Tree| {
        let n = t.handle(ground).and_then(|h| t.node(h));
        n.map(|n| Arc::clone(n.shared_fields()))
            .ok_or("the open ground is gone")
    };
    let (old, new) = (fields(before)?, fields(after)?);
    let size = match [&new, &old].map(|f| f.get(&F_TILE_SIZE).and_then(int)) {
        // Of the ground's first tiles: it had none before them.
        [Some(size), None] | [None, Some(size)] => size,
        [Some(size), Some(was)] if size == was => size,
        // No edit gives tiles another size ([`MALFORMED`]).
        _ => return Ok(None),
    };
    let (was, now) = (by_key(old.get(&F_TILES)), by_key(new.get(&F_TILES)));
    let other = |a: &Rows<'_>, b: &Rows<'_>| {
        let rows = a.iter().filter(|(k, r)| b.get(*k) != Some(*r));
        rows.map(|(_, r)| tile(r)).collect::<Result<Tiles, _>>()
    };
    let (n, cells) = changed(&other(&was, &now)?, &other(&now, &was)?)?;
    if cells.is_empty() || size <= 0 {
        return Ok(None);
    }
    Ok(Some(Guard {
        ground,
        cell: size * 1000 / n as i64,
        cells,
        on: Vec::new(),
        gone: (size * 1000, BTreeSet::new()),
        unsettled: Vec::new(),
    }))
}

/// Off the clock: what the would-be `part` of an undo or a redo finds where it makes the open ground `ground` of `copy`
/// higher or lower. The guard that refuses it for the Souls that stand there; and the first building there, or the first
/// thing that rests there and that the part puts nowhere, not a body among `bodies`, which that guard judges.
pub fn undone(
    copy: &Replica,
    ground: Id,
    part: &Part,
    bodies: &[Id],
) -> Result<(Option<Guard>, Option<Id>), String> {
    let before = copy.tree();
    let mut after = before.frozen();
    after.apply(copy.header(), part).map_err(|r| r.detail)?;
    let Some(guard) = apart(before, &after, ground)? else {
        return Ok((None, None));
    };
    let at = |t: &Tree, id: Id| {
        let n = t.node(t.handle(id)?)?;
        Some((n.parent(), n.slot(), n.place()))
    };
    let stays = |id: &Id| !bodies.contains(id) && at(before, *id) == at(&after, *id);
    let all = stands(before, &after, ground, &guard)?;
    let first = all.into_iter().map(|(id, _)| id).find(stays);
    Ok((Some(guard), first))
}

/// The open ground whose tiles `change` writes, and whether a point on it, µm, would be higher, lower or on it at all only
/// once that is written, or only until then: what was put there for the one ground is not where the other is. None for any
/// other change.
pub(super) fn lies_otherwise(tree: &Tree, change: &Change) -> Option<(Id, impl Fn(Vec3) -> bool)> {
    let (Change::Set {
        node,
        field: F_TILES,
        ..
    }
    | Change::Rows {
        node,
        field: F_TILES,
        ..
    }) = change
    else {
        return None;
    };
    let n = tree.handle(*node).and_then(|h| tree.node(h))?;
    let now = n.fields().get(&F_TILES).map(row).unwrap_or(&[]);
    let was = Terrain::of(tree, *node).ok()??;
    let is = match change {
        Change::Rows { rows, len, .. } => {
            let named: BTreeSet<_> = rows.iter().filter_map(row_at).collect();
            let own = now
                .iter()
                .filter(|r| row_at(r).is_some_and(|k| named.contains(&k)));
            // Rows of cells say what changes of a tile.
            let own = Value::Array(own.cloned().collect());
            let Value::Array(rows) = merged_rows(Some(&own), rows)? else {
                return None;
            };
            let len = len.and_then(|n| usize::try_from(n).ok());
            let gone = now.get(len.unwrap_or(now.len())..).unwrap_or(&[]);
            was.with_rows(&rows, gone).ok()?
        }
        Change::Set { to, .. } => was.with_rows(row(to), now).ok()?,
        _ => return None,
    };
    let otherwise = move |p: Vec3| was.height_at(p.x, p.z) != is.height_at(p.x, p.z);
    Some((*node, otherwise))
}
