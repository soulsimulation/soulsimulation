//! What one node's ground is cut from, read from K2's tree (`replica::tree`) into the node's own frame, in
//! micrometres: its floor surfaces, the boxes of every thing that stands on it, its doorways, and on the open ground
//! its waters and the footprints of the buildings on it. Nothing here is stored: a [`Scene`] is read, cut and dropped.
//!
//! The field numbers and kind names are N1's import (#2649, `v2/tools/import-eden/src/lib.rs`), which N2's test world (#2650) shares;
//! `tests/ground.rs` checks that they are equal to the importer's.

use i_overlay::core::overlay_rule::OverlayRule;
use replica::encode::Value;
use replica::ids::{Id, Scope, sha256};
use replica::pose::{Frame, Quat, Support, Vec3};
use replica::tree::{Handle, NodeRef, Tree};
use replica::world_model::plain;

use super::{BODY_HIGH, BODY_LOW, P, STEP, ccw, op};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, Weak};

pub const F_OPEN_DOOR_LINK: u64 = 7; // a door thing: the doorway link it stands in (N1's F_DOORWAY)
pub const F_OUTLINE: u64 = 11;
pub use replica::kinds::solid::F_SOLIDS;
pub const F_SLOTS: u64 = 13;
pub const F_SURFACES: u64 = 14;
pub const F_LINE: u64 = 16;
pub const F_LINE_WIDTH: u64 = 17;
pub const F_WATER_LEVEL: u64 = 18;
pub const F_PLACE_OF: u64 = 20;
pub const F_DOORWAYS: u64 = 22;
pub const F_TILE_SIZE: u64 = 24;
pub const F_TILES: u64 = 25;

/// Missing physical geometry from an already admitted entry, in field 12's format. The caller resolves the
/// node's entry through the world's existing admission/catalogue rules and preserves any recorded field 12.
/// Authored boxes (including an explicitly empty list) win. Bounds are used only for a physical load already
/// understood by the carry rules; a build plan's bounds describe its empty places, not a solid building.
///
/// A thin load keeps its bounds here: whether a body can step over it depends on its resting world height, which
/// the scene's cut judges after its pose is applied. Discarding it below `place::FLAT` loses a seated beam's box.
pub fn solids_for_entry(entry: &replica::rules::json::Value) -> Result<Option<Value>, String> {
    use replica::kinds::defined;
    use replica::rules::json::Value as Json;

    if entry.get("owner").and_then(Json::str) != Some("thing") {
        return Ok(None);
    }
    let Some(geometry) = entry.get("geometry") else {
        return Ok(None);
    };
    if let Some(solids) = geometry.get("solids_mm") {
        if replica::kinds::follows::any(entry) {
            return Ok(defined::solids_of(entry));
        }
        if solids.arr().is_some_and(|rows| rows.is_empty()) {
            return Ok(Some(Value::Array(Vec::new())));
        }
        return defined::solids_of(entry)
            .map(Some)
            .ok_or_else(|| "the admitted entry has invalid geometry.solids_mm".into());
    }
    let Some(bounds) = geometry.get("bounds_mm") else {
        return Ok(None);
    };
    let sides = bounds
        .arr()
        .filter(|v| v.len() == 3)
        .and_then(|v| {
            v.iter()
                .map(|v| match v {
                    Json::Int(n) if (0..=i128::from(defined::BOUNDS_MOST_MM)).contains(n) => {
                        i64::try_from(*n).ok()
                    }
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
        })
        .ok_or("the admitted entry has invalid geometry.bounds_mm")?;
    if crate::activity::carry::Load::of(entry).is_err() || sides.contains(&0) {
        return Ok(None);
    }
    let [w, h, d] = <[i64; 3]>::try_from(sides).map_err(|_| "three bounds")?;
    Ok(Some(Value::Array(vec![Value::Array(
        [0, 0, w / 2, d / 2, 0, 0, h]
            .into_iter()
            .map(|n| Value::Uint(n.unsigned_abs()))
            .collect(),
    )])))
}
/// A floor that is ground only while a part of the same assembly lies under it, its top at the floor's height (racks T6:
/// a standing place; [`braced`]). Import-eden's `F_WHILE_JOINED`.
pub const F_WHILE_JOINED: u64 = 104;
/// A thing given no box under its slots ([`under_slots`]): its kind's entry says `geometry.under: "open"`.
pub use replica::kinds::defined::F_UNDER_OPEN;

pub const GROUND: &str = "eden:ground";
pub use replica::kinds::ways::FLOOR;
pub const ROOM: &str = "eden:room";
pub const WINDOW: &str = "eden:window";
pub const PLACE: &str = "eden:place";
pub const DOORWAY: &str = "eden:doorway";
const WATER: &str = "eden:water";

/// A point on the ground plane of the node's frame, micrometres: x and z.
pub type Xz = [i64; 2];

/// A floor surface at height `y`.
#[derive(Clone, Debug)]
pub struct Surface {
    pub y: i64,
    pub ring: Vec<Xz>,
}

/// An oriented box: its four corners on the ground plane and its height span, all in the node's frame.
#[derive(Clone, Debug)]
pub struct Solid {
    pub ring: [Xz; 4],
    pub y0: i64,
    pub y1: i64,
    /// A box of a thing whose kind can be carried (#5916), as its kind's record says at each read
    /// ([`replica::kinds::defined::carried_of`], #5983): never a top a body stands on.
    pub loose: bool,
    /// A loose one that rides no slot: it lies by itself, where a hand put it down (#8555). A part seated in what is
    /// built is no such thing, however low.
    pub lying: bool,
}

/// A doorway at this node: the link, its centre, a metre along its wall (`along`) and through it (`across`), its
/// width and the height of the floor it opens from. A step ([`steps_of`]) is a doorway of no depth on a low floor's
/// open edge, `across` pointing off the floor, or between two of a floor's surfaces ([`inner_steps_of`]); its link is
/// derived ([`step_id`]), never a link of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doorway {
    pub link: Id,
    pub at: Xz,
    pub along: Xz,
    pub across: Xz,
    pub width: i64,
    pub y: i64,
    /// The height its building stands at here (#11408): `y`, but for a doorway of an upper floor `y` less how far its
    /// room lies over the building's lowest one ([`Terrain::ground_on`]).
    pub foot: i64,
    pub step: bool,
}

/// A water on the open ground: its own outline (a ring, or a line and a width) and its level, kept for N11 (#2735).
#[derive(Clone, Debug)]
pub struct Water {
    pub place: Id,
    pub ring: Vec<Xz>,
    pub line: Vec<Xz>,
    pub width: i64,
    pub level: i64,
}

/// One node's ground, read from the tree. `open` is the open ground: its edges are no walls, so it is not shrunk.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub open: bool,
    pub surfaces: Vec<Surface>,
    pub solids: Vec<Solid>,
    /// Floors of buildings standing on the open ground: never open ground (each is a node of its own).
    pub footprints: Vec<Surface>,
    /// Ground cover on the open ground (footpaths, lawns, beds, shores, piers): floors with no room whose every
    /// surface is within [`STEP`] of the ground. They are walked as the open ground, over water too (a pier).
    pub covers: Vec<Surface>,
    /// Ground cover that lies on the land under it (#11470, [`lies_on_land`]): the land is stood on, and these say only
    /// where it lies, so a change of the land or of a water under it reads it again.
    pub laid: Vec<Surface>,
    /// The tops of the open ground's low boxes a body stands on (#5916, [`box_tops`]): each such box's outline at its
    /// top. Not ground cover: the open ground is cut as before, and where a body stands on one it stands on its top
    /// ([`Terrain::with_tops`]).
    pub tops: Vec<Surface>,
    pub doorways: Vec<Doorway>,
    pub waters: Vec<Water>,
    /// The outlines of the open ground's other named places (a square, a park): open ground, which they only widen
    /// the extent of, so an empty square is cut as well as one with things on it. The open ground's own scene
    /// ([`Scene::of`]) adds the box its terrain's tiles cover (#5582): a world with nothing on its ground yet (the
    /// empty template) has ground to be born and walk on.
    pub areas: Vec<Vec<Xz>>,
    /// The open ground's terrain (N1b), on the open ground, or under a floor's thing that stands on it: what a
    /// footprint, a doorway or a step to the ground is measured from (#3227).
    pub terrain: Option<Terrain>,
    /// On a floor: the stretches of its edges that lie on another thing's floor's edge at the same height, within
    /// [`SEAM`] (racks T9: two deck sheets side by side), each `(y, [a, b])` in the floor's frame. Its cut does not
    /// take them back from the edge (`super::cut_floor`), so the two floors meet there as one floor.
    pub seams: Vec<(i64, [Xz; 2])>,
}

/// How near, µm, another thing's floor edge lies to one of a floor's own, in height and across, to be a seam.
pub const SEAM: i64 = 5_000;

/// The seams of floor `floor` ([`Scene::seams`]): its surfaces' edges against those of the floors of the other things
/// in its thing's parent (not the open ground), read in that parent's frame and given back in the floor's.
fn seams_of(tree: &Tree, floor: Handle) -> Vec<(i64, [Xz; 2])> {
    let mut out = Vec::new();
    let Some(thing) = tree
        .node(floor)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
    else {
        return out;
    };
    let Some(parent) = tree
        .node(thing)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
    else {
        return out;
    };
    // Things in a thing (parts in a bay), not every building on the open ground: a town's floors are not read
    // against each other.
    if kind_of(tree, parent) == GROUND {
        return out;
    }
    let Ok(here) = xform_to(tree, thing, parent) else {
        return out;
    };
    let Ok(mine) = surfaces_of(tree, floor, &here) else {
        return out;
    };
    let [w, x, y, z] = here.rot.parts();
    let Some(back) = Quat::new(w, -x, -y, -z)
        .or_else(|_| Quat::new(-w, x, y, z))
        .ok()
    else {
        return out;
    };
    let local = |p: Xz, y: i64| {
        back.rotate(Vec3::new(
            p[0] - here.pos.x,
            y - here.pos.y,
            p[1] - here.pos.z,
        ))
        .ok()
        .map(|v| [v.x, v.z])
    };
    let mut theirs: Vec<Surface> = Vec::new();
    for &sib in tree.children(parent).unwrap_or(&[]) {
        if sib == thing {
            continue;
        }
        let Ok(x) = xform_to(tree, sib, parent) else {
            continue;
        };
        for &f in tree.children(sib).unwrap_or(&[]) {
            if kind_of(tree, f) == FLOOR
                && let Ok(ss) = surfaces_of(tree, f, &x)
            {
                theirs.extend(ss);
            }
        }
    }
    let edges =
        |r: &[Xz]| -> Vec<[Xz; 2]> { (0..r.len()).map(|k| [r[k], r[(k + 1) % r.len()]]).collect() };
    let middle = |r: &[Xz]| {
        let n = r.len().max(1) as i64;
        let (x, z) = r
            .iter()
            .fold((0, 0), |(x, z), p| (x + p[0] / n, z + p[1] / n));
        [x, z]
    };
    for m in &mine {
        for o in theirs.iter().filter(|o| (o.y - m.y).abs() <= SEAM) {
            let (cm, co) = (middle(&m.ring), middle(&o.ring));
            for [a, b] in edges(&m.ring) {
                let (ex, ez) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
                let l2 = ex * ex + ez * ez;
                if l2 == 0 {
                    continue;
                }
                // Beside it, not over it: the other floor lies on the far side of the edge from this one (a landing
                // laid over a deck's edge is no seam).
                let side =
                    |p: Xz| (ex * i128::from(p[1] - a[1]) - ez * i128::from(p[0] - a[0])).signum();
                if side(cm) == side(co) {
                    continue;
                }
                let l = l2.isqrt();
                for [c, d] in edges(&o.ring) {
                    let off = |p: Xz| {
                        (ex * i128::from(p[1] - a[1]) - ez * i128::from(p[0] - a[0])).abs() / l
                    };
                    if off(c) > i128::from(SEAM) || off(d) > i128::from(SEAM) {
                        continue;
                    }
                    let t = |p: Xz| ex * i128::from(p[0] - a[0]) + ez * i128::from(p[1] - a[1]);
                    let (t0, t1) = (t(c).min(t(d)).max(0), t(c).max(t(d)).min(l2));
                    if t1 <= t0 {
                        continue;
                    }
                    let at = |t: i128| [a[0] + (ex * t / l2) as i64, a[1] + (ez * t / l2) as i64];
                    // Each seam runs with this floor on its left and the other on its right, as an outline step does.
                    if let (Some(p), Some(q)) = (local(at(t0), m.y), local(at(t1), m.y)) {
                        out.push((m.y - here.pos.y, if side(co) > 0 { [q, p] } else { [p, q] }));
                    }
                }
            }
        }
    }
    out
}

/// The open ground's terrain (N1b, #3197), read from its node's `F_TILE_SIZE` and `F_TILES` (N1's import, byte for
/// byte as exported): square tiles of `side` µm, each with (n + 1)² heights at side / n spacing, sampled bilinearly,
/// and n² cells, each with a class byte (today's media codes, which the engine does not name). Read on demand, so a
/// [`Scene`] that has no use for the heights does not copy them. A point off every tile has no terrain (`None`).
///
/// Cheap to clone (M15, #5514): its tiles are shared, never copied, so the towns of a world and their surfaces hold one
/// terrain.
///
/// **Tops** (#5906): the open ground a body walks may carry the tops of its ground cover ([`Terrain::with_tops`]): a
/// floor within [`STEP`] of the ground (a deck, a path, a dance floor) is walked as the open ground, and a body on it
/// stands on its top, not on the terrain under it. Only the height read ([`Terrain::height_at`]) sees them; the cut
/// reads a terrain with none, so what is ground cover is judged against the terrain alone.
#[derive(Clone, Default)]
pub struct Terrain {
    pub side: i64,
    tiles: std::collections::HashMap<(i64, i64), std::sync::Arc<Tile>>,
    tops: std::sync::Arc<Tops>,
}

/// The side of a terrain's tiles, µm, and each one's (tx, tz).
pub type Keys = (i64, Vec<(i64, i64)>);

/// The (tx, tz) of a terrain's tile as a row of its ground's tiles holds it.
pub fn tile_key(tile: &Value) -> Option<(i64, i64)> {
    let r = row(tile);
    Some((r.first().and_then(int)?, r.get(1).and_then(int)?))
}

/// The box of the tile (tx, tz) of a terrain of tiles `side` µm a side, `[x0, z0, x1, z1]` µm.
pub fn tile_box(side: i64, (tx, tz): (i64, i64)) -> [i64; 4] {
    let (x0, z0) = (tx.saturating_mul(side), tz.saturating_mul(side));
    [x0, z0, x0.saturating_add(side), z0.saturating_add(side)]
}

/// The box round the tiles `keys`, as [`tile_box`] gives each: `None` for no tile.
pub fn tiles_box(side: i64, keys: &[(i64, i64)]) -> Option<[i64; 4]> {
    keys.iter().map(|k| tile_box(side, *k)).reduce(|b, t| {
        [
            b[0].min(t[0]),
            b[1].min(t[1]),
            b[2].max(t[2]),
            b[3].max(t[3]),
        ]
    })
}

/// The tops of ground cover over the terrain, found through a grid ([`super::grid`]).
#[derive(Default, PartialEq, Eq)]
struct Tops {
    list: Vec<(Vec<Xz>, i64, [i64; 4])>,
    /// Each one's outline as it is drawn, in the list's order: what hangs over it is cut to that ([`Terrain::tops_by`]).
    drawn: Vec<Vec<Xz>>,
    grid: super::grid::BoxGrid,
}

#[derive(Clone)]
struct Tile {
    /// Samples a side, n + 1.
    n: usize,
    /// (n + 1)² heights, mm as the world's record holds them (a large ground has millions): a row of x for each z.
    /// Read through [`Tile::height`], in µm as everything here.
    heights: Vec<i32>,
    /// n² class bytes, the same order.
    classes: Vec<u8>,
}

impl Tile {
    /// The height of sample (i, j), µm.
    fn height(&self, i: usize, j: usize) -> i64 {
        i64::from(self.heights[j * (self.n + 1) + i]) * 1000
    }

    /// Whether it is the tile a row holds as the bytes `heights` and `classes`.
    fn holds(&self, heights: &[u8], classes: &[u8]) -> bool {
        self.classes == classes
            && heights.len() == self.heights.len() * 4
            && heights
                .chunks_exact(4)
                .zip(&self.heights)
                .all(|(b, h)| b == h.to_le_bytes())
    }
}

/// A terrain read whole ([`Terrain::of`]) and the fields it was read from. They are held weakly: while this stands no
/// other fields can have their address, and they are never written in place, only copied.
type Read = (Weak<BTreeMap<u64, Value>>, Terrain);
/// The terrains kept: a ground's, and the one before it, which a reader of an older copy of the world still asks for.
const READ_KEPT: usize = 2;
static READ: Mutex<VecDeque<Read>> = Mutex::new(VecDeque::new());

impl std::fmt::Debug for Terrain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Terrain({} tiles of {} µm)", self.tiles.len(), self.side)
    }
}

/// The cell of a tile holding a point: the tile, the cell's column and row, and the point's offset into the cell (µm).
struct At<'a> {
    tile: &'a Tile,
    i: usize,
    j: usize,
    u: i64,
    v: i64,
}

// Exact parameters along a chord. Arithmetic that cannot be represented refuses the
// certificate; it never rounds a crossing across a cell or a cover boundary.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ChordAt(i128, i128);
impl ChordAt {
    fn new(mut n: i128, mut d: i128) -> Result<Self, ()> {
        if d == 0 {
            return Err(());
        }
        if d < 0 {
            n = n.checked_neg().ok_or(())?;
            d = d.checked_neg().ok_or(())?;
        }
        let (mut a, mut b) = (n.checked_abs().ok_or(())?, d);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        Ok(Self(n / a, d / a))
    }
    fn cmp(self, b: Self) -> Result<std::cmp::Ordering, ()> {
        Ok(self
            .0
            .checked_mul(b.1)
            .ok_or(())?
            .cmp(&b.0.checked_mul(self.1).ok_or(())?))
    }
    /// A point strictly between two crossings, its fraction about as short as theirs: the exact middle's is as long as
    /// both together, too long to reckon a cover's side with. What covers the stretch between two crossings is the same
    /// all along it, so any point of it stands for it; one on a crossing would not.
    fn strictly_between(self, b: Self) -> Result<Self, ()> {
        use std::cmp::Ordering::Less;
        let sum = |a: i128, b: i128| a.checked_add(b).ok_or(());
        let at = Self::new(sum(self.0, b.0)?, sum(self.1, b.1)?)?;
        match (self.cmp(at)?, at.cmp(b)?) {
            (Less, Less) => Ok(at),
            _ => Err(()),
        }
    }
}

fn chord_sort<T>(values: &mut [T], key: impl Fn(&T) -> ChordAt) -> Result<(), ()> {
    let mut numerator = 0i128;
    let mut denominator = 1i128;
    for value in values.iter() {
        let at = key(value);
        numerator = numerator.max(at.0.checked_abs().ok_or(())?);
        denominator = denominator.max(at.1);
    }
    // Prove every comparison representable before sorting: an overflow must not
    // turn the comparator into a partial ordering or panic inside the sort.
    numerator.checked_mul(denominator).ok_or(())?;
    values.sort_by(|a, b| {
        let (a, b) = (key(a), key(b));
        (a.0 * b.1).cmp(&(b.0 * a.1))
    });
    Ok(())
}

fn chord_side(a: [i128; 2], b: [i128; 2], p: [i128; 2]) -> Result<i128, ()> {
    b[0].checked_sub(a[0])
        .and_then(|x| p[1].checked_sub(a[1]).and_then(|z| x.checked_mul(z)))
        .and_then(|lhs| {
            b[1].checked_sub(a[1])
                .and_then(|z| p[0].checked_sub(a[0]).and_then(|x| z.checked_mul(x)))
                .and_then(|rhs| lhs.checked_sub(rhs))
        })
        .ok_or(())
}

// Clip a parameter interval to an affine half-plane, including its boundary.
fn chord_clip(range: &mut [ChordAt; 2], a: i128, b: i128) -> Result<bool, ()> {
    use std::cmp::Ordering::{Greater, Less};
    if a < 0 && b < 0 {
        return Ok(false);
    }
    if a >= 0 && b >= 0 {
        return Ok(true);
    }
    let at = ChordAt::new(a, a.checked_sub(b).ok_or(())?)?;
    if a < 0 {
        if at.cmp(range[0])? == Greater {
            range[0] = at;
        }
    } else if at.cmp(range[1])? == Less {
        range[1] = at;
    }
    Ok(range[0].cmp(range[1])? != Greater)
}

fn chord_point(from: [i128; 2], to: [i128; 2], at: ChordAt) -> Result<[i128; 2], ()> {
    let coordinate = |k: usize| {
        from[k]
            .checked_mul(at.1)
            .and_then(|a| {
                to[k]
                    .checked_sub(from[k])
                    .and_then(|d| d.checked_mul(at.0))
                    .and_then(|b| a.checked_add(b))
            })
            .ok_or(())
    };
    Ok([coordinate(0)?, coordinate(1)?])
}

// The same bounds test as top_over(), evaluated at an exact rational point: a ring holds
// no point outside its bounds, so only a cover the point can be in is tested by its ring.
fn chord_within(bounds: &[i64; 4], p: [i128; 2], denominator: i128) -> Result<bool, ()> {
    let scale = |v: i64| i128::from(v).checked_mul(denominator).ok_or(());
    Ok(scale(bounds[0])? <= p[0]
        && p[0] <= scale(bounds[2])?
        && scale(bounds[1])? <= p[1]
        && p[1] <= scale(bounds[3])?)
}

// The same rule as holds(), every edge in, evaluated at the exact rational point `p` of the chord, `at` along it.
// Its side of an edge comes from those of the chord's two ends, whose numbers are whole and short.
fn chord_inside(
    ring: &[Xz],
    [from, to]: [[i128; 2]; 2],
    p: [i128; 2],
    at: ChordAt,
) -> Result<bool, ()> {
    use std::cmp::Ordering::Greater;
    let past = |v: Xz, k: usize| {
        let v = i128::from(v[k]).checked_mul(at.1).ok_or(())?;
        Ok::<_, ()>(v.cmp(&p[k]))
    };
    let mut inside = false;
    for k in 0..ring.len() {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let (from_z, to_z) = (past(a, 1)?, past(b, 1)?);
        if from_z == to_z && from_z.is_ne() {
            continue;
        }
        let side = |end| chord_side(a.map(i128::from), b.map(i128::from), end);
        let (first, last) = (side(from)?, side(to)?);
        let side = (at.1.checked_sub(at.0))
            .and_then(|left| first.checked_mul(left))
            .and_then(|first| last.checked_mul(at.0)?.checked_add(first))
            .ok_or(())?;
        let (from_x, to_x) = (past(a, 0)?, past(b, 0)?);
        if side == 0 && (from_x != to_x || from_x.is_eq()) {
            return Ok(true);
        }
        let up = to_z == Greater;
        if (from_z == Greater) != up && ((up && side > 0) || (!up && side < 0)) {
            inside = !inside;
        }
    }
    Ok(inside)
}

/// Exact union coverage of the triangles visited by the mover. Seam traversal rounds
/// its working point to micrometres; this check prevents that rounding bridging a gap.
pub(crate) fn chord_covered(from: [i128; 2], to: [i128; 2], triangles: &[[[i128; 2]; 3]]) -> bool {
    let check = || -> Result<bool, ()> {
        use std::cmp::Ordering::{Greater, Less};
        let mut spans = Vec::new();
        for tri in triangles {
            let mut span = [ChordAt(0, 1), ChordAt(1, 1)];
            let mut meets = true;
            for k in 0..3 {
                meets &= chord_clip(
                    &mut span,
                    chord_side(tri[k], tri[(k + 1) % 3], from)?,
                    chord_side(tri[k], tri[(k + 1) % 3], to)?,
                )?;
            }
            if meets {
                spans.push(span);
            }
        }
        chord_sort(&mut spans, |span| span[0])?;
        let mut end = ChordAt(0, 1);
        for span in spans {
            if span[0].cmp(end)? == Greater {
                return Ok(false);
            }
            if span[1].cmp(end)? == Greater {
                end = span[1];
            }
        }
        Ok(end.cmp(ChordAt(1, 1))? != Less)
    };
    check().unwrap_or(false)
}

impl Terrain {
    /// Certify the portion of a level chord inside one terrain-backed triangle.
    /// Every intersected cell must have four equal corner heights, even beneath a cover
    /// top: nonflat base cells remain conservatively uncertified. Cover edges partition
    /// each such interval into regions of constant membership: checking each region and
    /// its boundaries is an exhaustive geometric proof, not spatial sampling.
    pub(crate) fn check_level_chord(
        &self,
        from: [i128; 2],
        to: [i128; 2],
        tri: &[[i128; 2]; 3],
        y: i64,
    ) -> bool {
        self.level_chord(from, to, tri, y).unwrap_or(false)
    }

    /// Where a tile between two tiles along x and two along z may be, row by row: each place there, or, where the ground
    /// has fewer tiles than that, its own tiles there.
    fn tiles_within(&self, (x0, x1): (i64, i64), (z0, z1): (i64, i64)) -> Vec<(i64, i64)> {
        let long = |a: i64, b: i64| (i128::from(b) - i128::from(a) + 1).max(0);
        let few = long(x0, x1)
            .checked_mul(long(z0, z1))
            .is_some_and(|n| n <= self.tiles.len() as i128);
        if few {
            return (z0..=z1)
                .flat_map(|z| (x0..=x1).map(move |x| (x, z)))
                .collect();
        }
        let within = |t: &&(i64, i64)| (x0..=x1).contains(&t.0) && (z0..=z1).contains(&t.1);
        let mut own: Vec<_> = self.tiles.keys().filter(within).copied().collect();
        own.sort_unstable_by_key(|&(x, z)| (z, x));
        own
    }

    /// As [`Terrain::check_level_chord`]; an error where its exact arithmetic does not fit.
    fn level_chord(
        &self,
        from: [i128; 2],
        to: [i128; 2],
        tri: &[[i128; 2]; 3],
        y: i64,
    ) -> Result<bool, ()> {
        use std::cmp::Ordering::{Greater, Less};
        let mut span = [ChordAt(0, 1), ChordAt(1, 1)];
        for k in 0..3 {
            if !chord_clip(
                &mut span,
                chord_side(tri[k], tri[(k + 1) % 3], from)?,
                chord_side(tri[k], tri[(k + 1) % 3], to)?,
            )? {
                return Ok(false);
            }
        }
        // Only what this part of the chord can meet is asked: the tiles its box meets, in each of their rows the cells
        // between where it enters the row and where it leaves, and the tops near it. Whole µm outwards, so a cell or a
        // tile it only touches is among them.
        let reach = |span: &[ChordAt; 2], k: usize| -> Result<[i128; 2], ()> {
            let mut out = [i128::MAX, i128::MIN];
            for at in span {
                let p = chord_point(from, to, *at)?[k];
                out[0] = out[0].min(p.div_euclid(at.1));
                out[1] = out[1].max(p.div_euclid(at.1) + i128::from(p.rem_euclid(at.1) != 0));
            }
            Ok(out)
        };
        let side = Some(i128::from(self.side)).filter(|s| *s > 0).ok_or(())?;
        let (across, along) = (reach(&span, 0)?, reach(&span, 1)?);
        let met = |[lo, hi]: [i128; 2], side: i128| -> Result<(i64, i64), ()> {
            // The one before an exact boundary too: what the chord touches is certified as well.
            let first = (lo - 1).div_euclid(side);
            let last = hi.div_euclid(side);
            Ok((
                first.try_into().map_err(|_| ())?,
                last.try_into().map_err(|_| ())?,
            ))
        };
        let places = self.tiles_within(met(across, side)?, met(along, side)?);
        // However high over the terrain a top is, a body stands on it, as [`Terrain::top_over`] reads it.
        let meets = |k: usize, [lo, hi]: [i128; 2], b: &[i64; 4]| {
            i128::from(b[k]) <= hi && i128::from(b[k + 2]) >= lo
        };
        let near: Vec<_> = (self.tops.list.iter())
            .filter(|(_, _, b)| meets(0, across, b) && meets(1, along, b))
            .collect();
        let mut covered = Vec::new();
        for (tx, tz) in places {
            let Some(tile) = self.tiles.get(&(tx, tz)) else {
                continue;
            };
            let size = self
                .side
                .checked_div(tile.n as i64)
                .filter(|s| *s > 0)
                .ok_or(())?;
            let origin = [
                i128::from(tx).checked_mul(side).ok_or(())?,
                i128::from(tz).checked_mul(side).ok_or(())?,
            ];
            // The tile's cells between two places along an axis; the last one reaches the tile's edge.
            let cells = |k: usize, [lo, hi]: [i128; 2]| -> std::ops::RangeInclusive<usize> {
                let most = tile.n as i128 - 1;
                let of = |v: i128| (v - origin[k]).div_euclid(i128::from(size)).clamp(0, most);
                of(lo - 1) as usize..=of(hi) as usize
            };
            // Like at(), retain integer spacing and let the last cell reach the tile edge. Equal corners certify its
            // extrapolated strip too.
            let edges = |k: usize, i: usize| -> [i128; 2] {
                let lo = origin[k] + i as i128 * i128::from(size);
                let hi = match i + 1 == tile.n {
                    true => origin[k] + side,
                    false => lo + i128::from(size),
                };
                [lo, hi]
            };
            // The part of `span` between two lines across axis `k`, or none.
            let between = |mut span: [ChordAt; 2], k: usize, [lo, hi]: [i128; 2]| {
                let past = |a: i128, b: i128| a.checked_sub(b).ok_or(());
                let met = chord_clip(&mut span, past(from[k], lo)?, past(to[k], lo)?)?
                    && chord_clip(&mut span, past(hi, from[k])?, past(hi, to[k])?)?;
                Ok::<_, ()>(met.then_some(span))
            };
            for j in cells(1, along) {
                let Some(row) = between(span, 1, edges(1, j))? else {
                    continue;
                };
                for i in cells(0, reach(&row, 0)?) {
                    let Some(cell) = between(row, 0, edges(0, i))? else {
                        continue;
                    };
                    let base = tile.height(i, j);
                    if [
                        tile.height(i + 1, j),
                        tile.height(i, j + 1),
                        tile.height(i + 1, j + 1),
                    ]
                    .iter()
                    .any(|h| *h != base)
                    {
                        return Ok(false);
                    }
                    let mut cuts = vec![cell[0], cell[1]];
                    for (ring, _, _) in near.iter().filter(|(_, top, _)| *top > base) {
                        for k in 0..ring.len() {
                            let a = ring[k].map(i128::from);
                            let b = ring[(k + 1) % ring.len()].map(i128::from);
                            let f = chord_side(a, b, from)?;
                            let t = chord_side(a, b, to)?;
                            // Along the chord's line, or with the whole chord on one side of it: no crossing.
                            if f == t || f.signum() * t.signum() > 0 {
                                continue;
                            }
                            // The chord meets the edge's line beyond the edge: what covers it stays the same there. An
                            // edge's own ends are part of it.
                            let (p, q) = (chord_side(from, to, a)?, chord_side(from, to, b)?);
                            if p.signum() * q.signum() > 0 {
                                continue;
                            }
                            let at = ChordAt::new(f, f.checked_sub(t).ok_or(())?)?;
                            if at.cmp(cell[0])? != Less && at.cmp(cell[1])? != Greater {
                                cuts.push(at);
                            }
                        }
                    }
                    chord_sort(&mut cuts, |at| *at)?;
                    cuts.dedup();
                    let height = |at: ChordAt| -> Result<i64, ()> {
                        let point = chord_point(from, to, at)?;
                        let mut height = base;
                        for (ring, top, bounds) in &near {
                            if *top > height
                                && chord_within(bounds, point, at.1)?
                                && chord_inside(ring, [from, to], point, at)?
                            {
                                height = *top;
                            }
                        }
                        Ok(height)
                    };
                    for &at in &cuts {
                        if height(at)? != y {
                            return Ok(false);
                        }
                    }
                    for pair in cuts.windows(2) {
                        if height(pair[0].strictly_between(pair[1])?)? != y {
                            return Ok(false);
                        }
                    }
                    covered.push(cell);
                }
            }
        }
        chord_sort(&mut covered, |span| span[0])?;
        let mut end = span[0];
        if covered.is_empty() {
            return Ok(false);
        }
        for interval in covered {
            if interval[0].cmp(end)? == Greater {
                return Ok(false);
            }
            if interval[1].cmp(end)? == Greater {
                end = interval[1];
            }
        }
        Ok(end.cmp(span[1])? != Less)
    }

    /// The terrain of node `id` (the open ground), or `None` when it holds none.
    ///
    /// Several parts of a world read its ground, each for itself and each again after a change, some on the clock, and at
    /// 4 km a side it is 4,489 tiles (#10197). What was read last is kept, by the fields it was read from: the same fields
    /// give the same terrain, and another ground's tiles that are as they were are shared.
    pub fn of(tree: &Tree, id: Id) -> Result<Option<Terrain>, String> {
        let fields = tree
            .node(tree.handle(id).ok_or("no such node")?)
            .ok_or("no such node")?
            .shared_fields();
        let last = {
            let kept = READ.lock().unwrap_or_else(|e| e.into_inner());
            let same = |(of, _): &&Read| std::ptr::eq(of.as_ptr(), Arc::as_ptr(fields));
            if let Some((_, t)) = kept.iter().find(same) {
                return Ok(Some(t.clone()));
            }
            kept.back().map(|(_, t)| t.clone())
        };
        let read = Terrain::read(fields, None, last.as_ref())?;
        if let Some(t) = &read {
            let mut kept = READ.lock().unwrap_or_else(|e| e.into_inner());
            if kept.len() == READ_KEPT {
                kept.pop_front();
            }
            kept.push_back((Arc::downgrade(fields), t.clone()));
        }
        Ok(read)
    }

    /// As [`Terrain::of`], only the tiles that meet the box `[x0, z0, x1, z1]` (µm): the ground under one thing.
    pub fn within(tree: &Tree, id: Id, bb: [i64; 4]) -> Result<Option<Terrain>, String> {
        let n = tree
            .node(tree.handle(id).ok_or("no such node")?)
            .ok_or("no such node")?;
        Terrain::read(n.fields(), Some(bb), None)
    }

    /// As [`Terrain::of`], only the tiles that [`Terrain::height_at`] reads at the points `at` (x and z, µm).
    pub fn under(tree: &Tree, id: Id, at: &[[i64; 2]]) -> Result<Option<Terrain>, String> {
        let Some((side, _)) = Terrain::keys(tree, id)?.filter(|_| !at.is_empty()) else {
            return Ok(None);
        };
        // On a tile's near edge that may be the tile before it ([`Terrain::at`]).
        let near = |p: i64| {
            let k = p.div_euclid(side);
            k - i64::from(p.rem_euclid(side) == 0)..=k
        };
        let of = |[x, z]: &[i64; 2]| {
            let z = near(*z);
            near(*x).flat_map(move |tx| z.clone().map(move |tz| (tx, tz)))
        };
        let tiles: std::collections::BTreeSet<(i64, i64)> = at.iter().flat_map(of).collect();
        let n = tree.handle(id).and_then(|h| tree.node(h));
        let n = n.ok_or("no such node")?;
        let rows = n.fields().get(&F_TILES).map(row).unwrap_or(&[]).iter();
        let rows = rows.filter(|r| tile_key(r).is_some_and(|k| tiles.contains(&k)));
        let size = n.fields().get(&F_TILE_SIZE).cloned();
        let fields = BTreeMap::from([
            (F_TILE_SIZE, size.ok_or("tiles of no size")?),
            (F_TILES, Value::Array(rows.cloned().collect())),
        ]);
        Terrain::read(&fields, None, None)
    }

    /// The box of each of its tiles, `[x0, z0, x1, z1]` mm, its far edges not on it (as [`Scene::of`] widens the squares
    /// cut by all of them); none of a tile past the grid the ground is cut in.
    pub(super) fn tile_boxes(&self) -> impl Iterator<Item = [i32; 4]> + '_ {
        let side = self.side / 1000;
        self.tiles.keys().filter_map(move |&(tx, tz)| {
            let (x, z) = (tx.checked_mul(side)?, tz.checked_mul(side)?);
            let far = |v: i64| v.checked_add(side - 1);
            let mm = |v: i64| i32::try_from(v).ok();
            Some([mm(x)?, mm(z)?, mm(far(x)?)?, mm(far(z)?)?])
        })
    }

    /// The box its tiles cover, `[x0, z0, x1, z1]` µm, read from the tiles' keys alone (#3958): `None` when node `id`
    /// holds no terrain.
    pub fn extent(tree: &Tree, id: Id) -> Result<Option<[i64; 4]>, String> {
        Ok(Terrain::keys(tree, id)?.and_then(|(side, keys)| tiles_box(side, &keys)))
    }

    /// The side of its tiles, µm, and each one's (tx, tz), read from the tiles' keys alone: `None` when node `id` holds
    /// no terrain.
    pub fn keys(tree: &Tree, id: Id) -> Result<Option<Keys>, String> {
        let n = tree
            .node(tree.handle(id).ok_or("no such node")?)
            .ok_or("no such node")?;
        let (Some(side), Some(rows)) = (
            n.fields().get(&F_TILE_SIZE).and_then(int),
            n.fields().get(&F_TILES),
        ) else {
            return Ok(None);
        };
        let side = side
            .checked_mul(1000)
            .filter(|s| *s > 0)
            .ok_or("a terrain tile of no size")?;
        let wrong = || "a terrain tile is [tx, tz, heights, classes]".to_owned();
        let key = |r| tile_key(r).ok_or_else(wrong);
        let keys = row(rows).iter().map(key).collect::<Result<_, _>>()?;
        Ok(Some((side, keys)))
    }

    /// The terrain in a ground's `fields`, its tiles that meet `bb` (all without one), each shared with `last` where it is
    /// the same there.
    fn read(
        fields: &BTreeMap<u64, Value>,
        bb: Option<[i64; 4]>,
        last: Option<&Terrain>,
    ) -> Result<Option<Terrain>, String> {
        let (Some(side), Some(rows)) =
            (fields.get(&F_TILE_SIZE).and_then(int), fields.get(&F_TILES))
        else {
            return Ok(None);
        };
        let side = side * 1000;
        if side <= 0 {
            return Err("a terrain tile of no size".into());
        }
        let mut tiles = std::collections::HashMap::new();
        for r in row(rows) {
            let [tx, tz, Value::Bytes(h), Value::Bytes(c)] = row(r) else {
                return Err("a terrain tile is [tx, tz, heights, classes]".into());
            };
            let k = (int(tx).ok_or("a tile's tx")?, int(tz).ok_or("a tile's tz")?);
            let out = |b: [i64; 4]| {
                (k.0 + 1) * side < b[0]
                    || k.0 * side > b[2]
                    || (k.1 + 1) * side < b[1]
                    || k.1 * side > b[3]
            };
            if bb.is_some_and(out) {
                continue;
            }
            let n = c.len().isqrt();
            if n == 0 || n * n != c.len() || h.len() != (n + 1) * (n + 1) * 4 {
                return Err("a terrain tile's heights and classes do not agree".into());
            }
            if let Some(t) = last.and_then(|t| t.tiles.get(&k)).filter(|t| t.holds(h, c)) {
                tiles.insert(k, Arc::clone(t));
                continue;
            }
            let heights = h
                .chunks_exact(4)
                .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            let tile = Tile {
                n,
                heights,
                classes: c.clone(),
            };
            tiles.insert(k, std::sync::Arc::new(tile));
        }
        Ok(Some(Terrain {
            side,
            tiles,
            tops: Default::default(),
        }))
    }

    /// The same terrain with the tiles `rows` in place of its own there, and without those of `gone`; its tops none.
    pub fn with_rows(&self, rows: &[Value], gone: &[Value]) -> Result<Terrain, String> {
        let side = u64::try_from(self.side / 1000).map_err(|e| e.to_string())?;
        let fields = BTreeMap::from([
            (F_TILE_SIZE, Value::Uint(side)),
            (F_TILES, Value::Array(rows.to_vec())),
        ]);
        let written = Terrain::read(&fields, None, Some(self))?.ok_or("tiles of no size")?;
        let mut tiles = self.tiles.clone();
        for tile in gone.iter().filter_map(tile_key) {
            tiles.remove(&tile);
        }
        tiles.extend(written.tiles);
        Ok(Terrain {
            side: self.side,
            tiles,
            tops: Default::default(),
        })
    }

    /// The same terrain with the tops of the ground cover `covers` (the open ground's frame, µm) over it: inside one,
    /// [`Terrain::height_at`] reads the highest top there when it lies above the terrain. Each reaches [`RIM`] past its
    /// outline. Its tiles stay shared.
    pub fn with_tops(&self, covers: &[Surface]) -> Terrain {
        let covers = covers.iter().filter(|s| s.ring.len() >= 3);
        self.topped(covers.map(|s| (widened(&s.ring, RIM), s)))
    }

    /// The same terrain with these covers as its tops, each stood on within the ring beside it.
    fn topped<'a>(&self, covers: impl Iterator<Item = (Vec<Xz>, &'a Surface)>) -> Terrain {
        let mut tops = Tops::default();
        // In one order whatever order the covers came in, so the same covers make the same tops.
        let mut covers: Vec<_> = covers
            .map(|(ring, s)| {
                let bb = xz_bounds(&ring);
                ((ring, s.y, bb), &s.ring)
            })
            .collect();
        covers.sort_by(|(a, r), (b, q)| (a.2, a.1, &a.0, r).cmp(&(b.2, b.1, &b.0, q)));
        for (k, (top, drawn)) in (0u32..).zip(covers) {
            tops.grid.enter(k, top.2);
            tops.list.push(top);
            tops.drawn.push(drawn.clone());
        }
        Terrain {
            side: self.side,
            tiles: self.tiles.clone(),
            tops: std::sync::Arc::new(tops),
        }
    }

    /// The terrain `after` with this one's tiles where they are the same (shared, never copied), its tops none, and the
    /// boxes (`[x0, z0, x1, z1]` µm, one a tile) round the samples and cells that differ, each grown by one cell: the
    /// ground a terrain edit changes (#8366); of a tile that came or went, the whole tile (#11626). `None` when the two
    /// cannot be compared tile by tile: another tile size, or a tile of other samples a side.
    pub fn changed(&self, after: &Terrain) -> Option<(Terrain, Vec<[i64; 4]>)> {
        if self.side != after.side {
            return None;
        }
        let (mut tiles, mut boxes) = (std::collections::HashMap::new(), Vec::new());
        let keys: std::collections::BTreeSet<&(i64, i64)> =
            self.tiles.keys().chain(after.tiles.keys()).collect();
        for k in keys {
            let (old, new) = match (self.tiles.get(k), after.tiles.get(k)) {
                (Some(old), Some(new)) => (old, new),
                (old, new) => {
                    let n = old.or(new).map_or(1, |t| t.n.max(1)) as i64;
                    let ([x0, z0, x1, z1], step) = (tile_box(self.side, *k), self.side / n);
                    boxes.push([x0 - step, z0 - step, x1 + step, z1 + step]);
                    tiles.extend(new.map(|t| (*k, std::sync::Arc::clone(t))));
                    continue;
                }
            };
            if old.n != new.n {
                return None;
            }
            if Arc::ptr_eq(old, new) || (old.heights == new.heights && old.classes == new.classes) {
                tiles.insert(*k, std::sync::Arc::clone(old));
                continue;
            }
            // The samples (n + 1 a side) and cells (n a side) that differ, as the least and most column and row.
            let (n, w) = (new.n, new.n + 1);
            let mut b = [usize::MAX, usize::MAX, 0, 0];
            let mut mark =
                |i: usize, j: usize| b = [b[0].min(i), b[1].min(j), b[2].max(i), b[3].max(j)];
            for j in 0..w {
                for i in 0..w {
                    if old.heights[j * w + i] != new.heights[j * w + i] {
                        mark(i, j);
                    }
                }
            }
            for j in 0..n {
                for i in 0..n {
                    if old.classes.get(j * n + i) != new.classes.get(j * n + i) {
                        mark(i, j);
                        mark(i + 1, j + 1);
                    }
                }
            }
            let step = self.side / n.max(1) as i64;
            let (ox, oz) = (k.0 * self.side, k.1 * self.side);
            boxes.push([
                ox + (b[0] as i64 - 1) * step,
                oz + (b[1] as i64 - 1) * step,
                ox + (b[2] as i64 + 1) * step,
                oz + (b[3] as i64 + 1) * step,
            ]);
            tiles.insert(*k, std::sync::Arc::clone(new));
        }
        Some((
            Terrain {
                side: self.side,
                tiles,
                tops: Default::default(),
            },
            boxes,
        ))
    }

    /// Whether the two have tiles at the same places.
    pub(super) fn tiled_as(&self, other: &Terrain) -> bool {
        self.tiles.len() == other.tiles.len()
            && self.tiles.keys().all(|k| other.tiles.contains_key(k))
    }

    /// The box its tiles cover, µm, its far edges not on it, as [`Scene::of`] widens the squares cut by them.
    pub(super) fn reach(&self) -> Option<[i64; 4]> {
        let keys: Vec<(i64, i64)> = self.tiles.keys().copied().collect();
        tiles_box(self.side, &keys).map(|b| [b[0], b[1], b[2] - 1_000, b[3] - 1_000])
    }

    /// The tops it carries whose bounds may come into the box `b` (µm), in their one order: each one's height and its
    /// outline as it is drawn.
    pub(super) fn tops_by(&self, b: [i64; 4]) -> impl Iterator<Item = (i64, &[Xz])> {
        let near = self.tops.grid.near(b).into_iter();
        near.map(|k| (self.tops.list[k].1, &self.tops.drawn[k][..]))
    }

    /// Whether `other` carries the same tops (its tiles aside).
    pub fn same_tops(&self, other: &Terrain) -> bool {
        self.tops == other.tops
    }

    /// Where `other`'s tops differ from these (#6815): the box of each top that one carries and the other does not.
    /// A point outside every box has the same tops over it in both, so a body stands at the same height there.
    pub fn tops_moved(&self, other: &Terrain) -> Vec<[i64; 4]> {
        // Both lists are in [`Terrain::with_tops`]' one order: walked side by side.
        let (a, b) = (&self.tops.list, &other.tops.list);
        let (mut i, mut j, mut out) = (0, 0, Vec::new());
        loop {
            match (a.get(i), b.get(j)) {
                (Some(x), Some(y)) if x == y => (i, j) = (i + 1, j + 1),
                (Some(x), y) if y.is_none_or(|y| (x.2, x.1, &x.0) < (y.2, y.1, &y.0)) => {
                    out.push(x.2);
                    i += 1;
                }
                (_, Some(y)) => {
                    out.push(y.2);
                    j += 1;
                }
                _ => break,
            }
        }
        out
    }

    /// The highest top holding (x, z), µm, if any, however high over the terrain there (#5916, #5984): what a body
    /// stands on there ([`Terrain::height_at`]) and its feet are checked against ([`crate::walk::town::Town::sunk`]).
    /// On a slope a flat cover's low end stands higher over the terrain than its middle; a body there stands on its
    /// top, and the ground is cut along its edge where that is more than a step over what lies beyond ([`high_edges`]).
    /// Every edge of a top is on it ([`holds`]), as it is on the triangles a body walks: one on the last µm of a deck
    /// stands on the deck and not on the sea floor under it.
    pub fn top_over(&self, x: i64, z: i64) -> Option<i64> {
        let tops = &self.tops;
        tops.grid
            .over(x, z)
            .filter_map(|k| tops.list.get(k as usize))
            .filter(|(r, _, b)| {
                b[0] <= x && x <= b[2] && b[1] <= z && z <= b[3] && holds(r, [x, z])
            })
            .map(|(_, y, _)| *y)
            .max()
    }

    /// The cell holding (x, z), µm. A point on a tile's far edge, with no tile beyond, is on the tile's last cell.
    fn at(&self, x: i64, z: i64) -> Option<At<'_>> {
        let key = |p: i64| p.div_euclid(self.side);
        let (mut tx, mut tz) = (key(x), key(z));
        if !self.tiles.contains_key(&(tx, tz)) && x.rem_euclid(self.side) == 0 {
            tx -= 1;
        }
        if !self.tiles.contains_key(&(tx, tz)) && z.rem_euclid(self.side) == 0 {
            tz -= 1;
        }
        let tile: &Tile = self.tiles.get(&(tx, tz))?;
        let cell = self.side / tile.n as i64;
        let (fx, fz) = (x - tx * self.side, z - tz * self.side);
        let last = tile.n as i64 - 1;
        let (i, j) = ((fx / cell).min(last), (fz / cell).min(last));
        Some(At {
            tile,
            i: i as usize,
            j: j as usize,
            u: fx - i * cell,
            v: fz - j * cell,
        })
    }

    /// Whether the terrain (its tops aside) is lower than `y` µm at a corner of the ring `ring` or at one of its own
    /// samples inside it. A dip narrower than its samples, at the edge alone, is not seen.
    fn lower(&self, ring: &[Xz], y: i64) -> bool {
        let low = |p: &Xz| self.terrain_at(p[0], p[1]).is_some_and(|h| h < y);
        let [x0, z0, x1, z1] = xz_bounds(ring);
        ring.iter().any(low)
            || self.tiles.iter().any(|((tx, tz), tile)| {
                let (x, z, step) = (tx * self.side, tz * self.side, self.side / tile.n as i64);
                // The samples of a row or a column that lie within the ring's bounds.
                let within = |from: i64, a: i64, b: i64| {
                    let first = (a - from + step - 1).div_euclid(step).max(0);
                    first..=(b - from).div_euclid(step).min(tile.n as i64)
                };
                within(z, z0, z1).any(|j| {
                    within(x, x0, x1).any(|i| {
                        tile.height(i as usize, j as usize) < y
                            && inside(ring, [x + i * step, z + j * step])
                    })
                })
            })
    }

    /// The heights at a cell's four corners, µm: (i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1).
    fn corners(a: &At) -> [i64; 4] {
        let h = |i: usize, j: usize| a.tile.height(i, j);
        [
            h(a.i, a.j),
            h(a.i + 1, a.j),
            h(a.i, a.j + 1),
            h(a.i + 1, a.j + 1),
        ]
    }

    /// The ground's height at (x, z), µm: bilinear between the four samples of the cell holding it, as today's
    /// `Terrain.sample` reads a tile, rounded to the nearest micrometre; inside ground cover whose top lies above
    /// that, the top ([`Terrain::with_tops`], [`Terrain::top_over`]).
    pub fn height_at(&self, x: i64, z: i64) -> Option<i64> {
        let h = self.terrain_at(x, z)?;
        if self.tops.list.is_empty() {
            return Some(h);
        }
        Some(self.top_over(x, z).map_or(h, |t| t.max(h)))
    }

    /// The terrain's own height at (x, z), µm, its tops aside.
    fn terrain_at(&self, x: i64, z: i64) -> Option<i64> {
        let a = self.at(x, z)?;
        let s = i128::from(self.side / a.tile.n as i64);
        let [h00, h10, h01, h11] = Self::corners(&a).map(i128::from);
        let (u, v) = (i128::from(a.u), i128::from(a.v));
        let sum = h00 * (s - u) * (s - v) + h10 * u * (s - v) + h01 * (s - u) * v + h11 * u * v;
        let d = s * s;
        i64::try_from((sum + d / 2).div_euclid(d)).ok()
    }

    /// Where a rectangle (µm) first crosses a tile or sample boundary: the part before it and the rest. `None`
    /// when it lies in one cell, where the terrain is one bilinear patch, bounded by its four corners. Both sides
    /// of a seam retain their own interpolant.
    fn split(&self, b: [i64; 4]) -> Option<([i64; 4], [i64; 4])> {
        let [x, z, ..] = b;
        let tile = self.at(x, z);
        let outer = !self
            .tiles
            .contains_key(&(x.div_euclid(self.side), z.div_euclid(self.side)));
        let edge = |p: i64| {
            let offset = p.rem_euclid(self.side);
            let end = p - offset + self.side;
            // At an outer seam Terrain::at may use the preceding
            // tile right on the edge. Keep that row or column alone.
            if outer && offset == 0 {
                return p + 1;
            }
            let Some(tile) = tile.as_ref().map(|a| a.tile) else {
                return end;
            };
            let s = self.side / tile.n as i64;
            let next = offset / s + 1;
            if next >= tile.n as i64 {
                end
            } else {
                p - offset + next * s
            }
        };
        for k in 0..2 {
            let split = edge(b[k]);
            if split <= b[k + 2] {
                let (mut left, mut right) = (b, b);
                left[k + 2] = split - 1;
                right[k] = split;
                return Some((left, right));
            }
        }
        None
    }

    /// The terrain's own heights at a rectangle's four corners, µm: 0 where no tile lies.
    fn at_corners(&self, [x, z, u, v]: [i64; 4]) -> [i64; 4] {
        [(x, z), (x, v), (u, z), (u, v)].map(|(x, z)| self.terrain_at(x, z).unwrap_or(0))
    }

    /// A height the terrain lies nowhere below in a rectangle (µm), µm: the lowest corner of its parts, each in
    /// one cell, 0 where no tile lies. It reads the samples under the rectangle alone, and exactly what
    /// [`Terrain::above`] reads there: over a limit this is above, `above` finds the whole rectangle high (#8713).
    pub(super) fn lowest(&self, b: [i64; 4]) -> i64 {
        let (mut low, mut rest) = (i64::MAX, vec![b]);
        while let Some(b) = rest.pop() {
            match self.split(b) {
                Some((left, right)) => rest.extend([left, right]),
                None => low = self.at_corners(b).into_iter().fold(low, i64::min),
            }
        }
        low
    }

    /// Portions of a rectangle (µm) whose terrain can rise above a limit. A
    /// bilinear patch is bounded by its four corners. Split only the cells
    /// straddling the contour, conservatively enclosing it to 32 mm.
    pub(super) fn above(&self, b: [i64; 4], limit: i64, mut high: impl FnMut([i64; 4])) {
        fn visit(t: &Terrain, b: [i64; 4], limit: i64, high: &mut impl FnMut([i64; 4])) {
            // Split at each tile or sample boundary before using the corner bound.
            if let Some((left, right)) = t.split(b) {
                visit(t, left, limit, high);
                visit(t, right, limit, high);
                return;
            }
            let [x, z, u, v] = b;
            let heights = t.at_corners(b);
            if heights.iter().all(|h| *h <= limit) {
                return;
            }
            if heights.iter().all(|h| *h > limit) || (u - x).max(v - z) <= 32_000 {
                high(b);
                return;
            }
            let k = usize::from(v - z > u - x);
            let (mut left, mut right) = (b, b);
            left[k + 2] = b[k] + (b[k + 2] - b[k]) / 2;
            right[k] = left[k + 2] + 1;
            visit(t, left, limit, high);
            visit(t, right, limit, high);
        }
        visit(self, b, limit, &mut high);
    }

    /// The slope of the cell holding (x, z): its mean rise across x and across z, combined, in parts per million
    /// (1,000,000 is a rise of a metre over a metre).
    pub fn slope_at(&self, x: i64, z: i64) -> Option<i64> {
        let a = self.at(x, z)?;
        let s = self.side / a.tile.n as i64;
        let [h00, h10, h01, h11] = Self::corners(&a);
        // Twice the mean rise over the cell's width, scaled to parts per million.
        let gx = i128::from(h10 - h00 + h11 - h01) * 500_000 / i128::from(s);
        let gz = i128::from(h01 - h00 + h11 - h10) * 500_000 / i128::from(s);
        i64::try_from((gx * gx + gz * gz).isqrt()).ok()
    }

    /// The class byte of the cell holding (x, z).
    pub fn class_at(&self, x: i64, z: i64) -> Option<u8> {
        let a = self.at(x, z)?;
        a.tile.classes.get(a.j * a.tile.n + a.i).copied()
    }

    /// The open ground's height at (x, z) under something at height `y`, µm: of the terrain's height (`t`) and 0, the
    /// nearer `y` (#3227). The open ground is the terrain; over water, where `t` carries the covers' tops
    /// ([`Terrain::with_tops`]), ground cover (a pier, a shore) is at its top, as the mover reads it (#5984), and on the
    /// terrain alone the bed lies far below and 0 is the nearer; 0 off the terrain or with none.
    pub fn ground(t: Option<&Terrain>, x: i64, z: i64, y: i64) -> i64 {
        match t.and_then(|t| t.height_at(x, z)) {
            Some(h) if (y - h).abs() < y.abs() => h,
            _ => 0,
        }
    }

    /// [`Terrain::ground`] under a part at `y` of a building that stands at `foot` there (#11408): the terrain also where
    /// the foot is the nearer it. The upper floor of a house in a hollow may lie nearer 0 than the ground the house
    /// stands on, and is as far over that ground as on level land.
    pub fn ground_on(t: Option<&Terrain>, x: i64, z: i64, y: i64, foot: i64) -> i64 {
        match Terrain::ground(t, x, z, y) {
            0 => Terrain::ground(t, x, z, foot),
            h => h,
        }
    }

    /// The tiles held.
    pub fn tiles(&self) -> usize {
        self.tiles.len()
    }
}

/// A rigid move from one frame to another, micrometres (T4's integer arithmetic).
#[derive(Clone, Copy, Debug)]
pub struct Xform {
    pub pos: Vec3,
    pub rot: Quat,
}

impl Xform {
    pub const IDENTITY: Xform = Xform {
        pos: Vec3::ZERO,
        rot: Quat::IDENTITY,
    };

    pub fn point(&self, p: Vec3) -> Result<Vec3, String> {
        let r = self.rot.rotate(p).map_err(|e| format!("{e:?}"))?;
        self.pos.plus(r).map_err(|e| format!("{e:?}"))
    }

    /// The point whose [`Xform::point`] is `w`, to the arithmetic's rounding.
    pub fn back(&self, w: Vec3) -> Result<Vec3, String> {
        let r = w.minus(self.pos).map_err(|e| format!("{e:?}"))?;
        self.rot.unrotate(r).map_err(|e| format!("{e:?}"))
    }

    fn then(&self, child: Xform) -> Result<Xform, String> {
        Ok(Xform {
            pos: self.point(child.pos)?,
            rot: self.rot.then(child.rot).map_err(|e| format!("{e:?}"))?,
        })
    }
}

pub(crate) fn kind_of(tree: &Tree, h: Handle) -> String {
    tree.node(h)
        .map(|n| plain(n.kind().as_str()).to_owned())
        .unwrap_or_default()
}

/// The move from node `from` to its ancestor `frame` (the poses between, composed from the top down).
pub fn xform_to(tree: &Tree, from: Handle, frame: Handle) -> Result<Xform, String> {
    let mut chain = Vec::new();
    let mut at = from;
    while at != frame {
        let n = tree.node(at).ok_or("a node that is gone")?;
        let p = n.place().ok_or("a node outside the frame")?;
        let parent = n
            .parent()
            .and_then(|p| tree.handle(p))
            .ok_or("a node outside the frame")?;
        // A thing in a slot stands from the slot's point (T4's carry, as the import writes it since #3285).
        let point = match n.slot() {
            Some(sl) => slot_point(tree, parent, sl).ok_or("a slot its parent does not have")?,
            None => Vec3::ZERO,
        };
        chain.push(Xform {
            pos: point.plus(p.position).map_err(|e| format!("{e:?}"))?,
            rot: p.orientation,
        });
        at = parent;
    }
    let mut x = Xform::IDENTITY;
    for c in chain.iter().rev() {
        x = x.then(*c)?;
    }
    Ok(x)
}

/// Slot `n`'s point (`F_SLOTS`' `[n, x, y, z, …]` mm, the thing's frame) of node `h`, µm.
pub fn slot_point(tree: &Tree, h: Handle, n: u64) -> Option<Vec3> {
    let node = tree.node(h)?;
    let rows = node.fields().get(&F_SLOTS).map(row)?;
    rows.iter().map(row).find_map(|r| {
        (r.first().and_then(int)? == i64::try_from(n).ok()?).then_some(())?;
        let at = |k: usize| r.get(k).and_then(um);
        Some(Vec3::new(at(1)?, at(2)?, at(3)?))
    })
}

/// #7748: where a thing goes in slot `n` of a thing whose slots field (`F_SLOTS`) is `slots`, as its own pose in the
/// slot: its offset from the slot's point, µm, and its turn. The world's one choice of a place, for a creator's place, a
/// Soul's put and a seeded holder alike: the first of the slot's places (its row's places, from its ninth value on, mm
/// in the thing's frame) that no holder stands at (`taken`, the holders' own offsets); a slot that names none has its
/// point as its one place. In a slot whose row says what it holds hangs (its seventh value, how far below the place the
/// middle hangs, mm), the thing hangs by its shorter side, that far below: its depth (+z) turned down, a quarter about
/// its width; or, when the eighth value is 1, its width (+x) turned down and its depth along the width's line (x to y,
/// y to z, z to x). `None` when every place is taken, or the slot is not in the field.
pub fn slot_spot(slots: &Value, n: u64, taken: &[Vec3]) -> Option<(Vec3, Quat)> {
    let (spots, turn) = slot_spots(slots, n)?;
    spots
        .into_iter()
        .find(|o| !taken.iter().any(|t| same_spot(*t, *o)))
        .map(|o| (o, turn))
}

/// How many things slot `n` of a thing whose slots field (`F_SLOTS`) is `slots` holds: its row's sixth value (the
/// entry's `most`, else 1); `None` when the slot is not in the field. 0 is a point that is no place for things, kept
/// under the number of one for what stands at it (`worldd`'s added places).
pub fn slot_most(slots: &Value, n: u64) -> Option<u64> {
    let r = row(slots)
        .iter()
        .map(row)
        .find(|r| r.first().and_then(int) == i64::try_from(n).ok())?;
    r.get(5)
        .and_then(int)
        .and_then(|m| u64::try_from(m).ok())
        .or(Some(1))
}

/// Every place of slot `n` as [`slot_spot`] gives one (offsets from the slot's point, µm), with the turn what it holds
/// is given; `None` when the slot is not in the field. Whether the slot names places or hangs: its row is longer than
/// six values. Of a thing that names very many, the first [`SLOT_PLACES_MOST`] of each slot are given and
/// [`PLACES_MOST`] in all, in the order of its rows; one is given of every slot. What stands at another stays there.
pub fn slot_spots(slots: &Value, n: u64) -> Option<(Vec<Vec3>, Quat)> {
    let (r, most) = places_row(slots, n)?;
    let at = |k: usize| r.get(k).and_then(um);
    let point = Vec3::new(at(1)?, at(2)?, at(3)?);
    let drop = r.get(6).and_then(um).unwrap_or(0);
    let width_down = r.get(7).and_then(int) == Some(1);
    let places: Vec<Vec3> = match r.get(8..).filter(|p| p.len() >= 3) {
        Some(p) => p
            .chunks_exact(3)
            .take(most)
            .map(|c| Some(Vec3::new(um(&c[0])?, um(&c[1])?, um(&c[2])?)))
            .collect::<Option<_>>()?,
        None => vec![point],
    };
    let turn = match (drop > 0, width_down) {
        // a third of a turn about (1, 1, 1): x to y, y to z, z to x
        (true, true) => Quat::new(1 << 29, 1 << 29, 1 << 29, 1 << 29).ok()?,
        (true, false) => {
            let [w, _, y, _] = Quat::from_yaw_mdeg(90_000).ok()?.parts();
            Quat::new(w, y, 0, 0).ok()?
        }
        (false, _) => Quat::IDENTITY,
    };
    let spots = places
        .into_iter()
        .map(|p| Vec3::new(p.x - point.x, p.y - point.y - drop, p.z - point.z))
        .collect();
    Some((spots, turn))
}

/// The most places [`slot_spots`] gives of one slot; the library's most is 20.
pub const SLOT_PLACES_MOST: usize = 64;
/// The most places [`slot_spots`] gives of all a thing's slots; the library's most is 43.
pub const PLACES_MOST: usize = 256;

/// How many places a slot's row names: from its ninth value on, three values each.
fn named(row: &[Value]) -> usize {
    row.len().saturating_sub(8) / 3
}

/// Slot `n`'s row, and how many of the places it names [`slot_spots`] gives: at least one.
fn places_row(slots: &Value, n: u64) -> Option<(&[Value], usize)> {
    let mut left = PLACES_MOST;
    for r in row(slots).iter().map(row) {
        let gives = named(r).min(SLOT_PLACES_MOST).min(left);
        if r.first().and_then(int) == i64::try_from(n).ok() {
            return Some((r, gives.max(1)));
        }
        left -= gives;
    }
    None
}

/// How many places slot `n` has, given by [`slot_spots`] or not: one when it names none, 0 when it is not in the field.
pub fn slot_places(slots: &Value, n: u64) -> usize {
    places_row(slots, n).map_or(0, |(r, _)| named(r).max(1))
}

/// Within a millimetre on every axis is the same place in a slot.
pub fn same_spot(a: Vec3, b: Vec3) -> bool {
    #[cfg(test)]
    crate::compare::COMPARED.set(crate::compare::COMPARED.get() + 1);
    a.apart(b) < 1_000
}

/// Whether slot `n`'s row names places or says what it holds hangs (#7748): longer than six values.
pub fn slot_has_places(slots: &Value, n: u64) -> bool {
    row(slots)
        .iter()
        .map(row)
        .any(|r| r.first().and_then(int) == i64::try_from(n).ok() && r.len() > 6)
}

/// The own offsets of the things slot `n` of node `h` holds now (#7748: the places [`slot_spot`] counts as taken).
pub fn slot_holders(tree: &Tree, h: Handle, n: u64) -> Vec<Vec3> {
    tree.children(h)
        .unwrap_or(&[])
        .iter()
        .filter_map(|c| tree.node(*c))
        .filter(|c| c.slot() == Some(n))
        .filter_map(|c| c.place().map(|p| p.position))
        .collect()
}

/// Each slot of node `h` and its point in the frame of its ancestor `frame`, µm (none when it has no slots).
pub fn slot_points(tree: &Tree, h: Handle, frame: Handle) -> Result<Vec<(u64, Vec3)>, String> {
    let Some(v) = tree.node(h).and_then(|n| n.fields().get(&F_SLOTS).cloned()) else {
        return Ok(Vec::new());
    };
    let x = xform_to(tree, h, frame)?;
    let mut out = Vec::new();
    for r in row(&v).iter().map(row) {
        let Some(n) = r.first().and_then(int).and_then(|n| u64::try_from(n).ok()) else {
            continue;
        };
        let at = |k: usize| r.get(k).and_then(um);
        if let (Some(px), Some(py), Some(pz)) = (at(1), at(2), at(3)) {
            out.push((n, x.point(Vec3::new(px, py, pz))?));
        }
    }
    Ok(out)
}

/// The boxes of every node of the subtree at `h`, in the frame of its ancestor `frame`. A node below `h` held in a slot
/// its parent gives no point (a body standing in a stage's place, a carried load: [`carried`]) is not one of `h`'s own
/// boxes and is passed over with what it holds, as the cut passes it over: a restart, which finds bodies held in a
/// thing's places, reads the thing's boxes as a first start does (#6821).
pub fn solids_under(tree: &Tree, h: Handle, frame: Handle) -> Result<Vec<Solid>, String> {
    let mut out = Vec::new();
    let mut stack = vec![h];
    while let Some(at) = stack.pop() {
        if at != h && carried(tree, at) {
            continue;
        }
        solids_of(tree, at, &xform_to(tree, at, frame)?, &mut out)?;
        stack.extend(tree.children(at).unwrap_or(&[]).iter().copied());
    }
    Ok(out)
}

/// [`solids_under`], as if `h` stood at `at`, turned by `turn`, on `on`: the boxes it will have there, as they are once
/// that is written.
pub fn solids_there(
    tree: &Tree,
    h: Handle,
    (on, at, turn): (Handle, Vec3, Quat),
    frame: Handle,
) -> Result<Vec<Solid>, String> {
    let there = Xform { pos: at, rot: turn };
    let mut out = Vec::new();
    let mut stack = vec![(h, xform_to(tree, on, frame)?.then(there)?)];
    while let Some((at, x)) = stack.pop() {
        if at != h && carried(tree, at) {
            continue;
        }
        solids_of(tree, at, &x, &mut out)?;
        for &child in tree.children(at).unwrap_or(&[]) {
            stack.push((child, x.then(xform_to(tree, child, at)?)?));
        }
    }
    Ok(out)
}

fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

/// The most mm a length or a coordinate of a node's field may be here: 1000 km. Past it, the µm arithmetic would leave
/// `i64` (release builds check overflow), so such a value is no value (#3697 review).
const MM_MOST: i64 = 1_000_000_000;

/// A field's mm as µm: `None` when it is no whole number or beyond [`MM_MOST`].
pub(crate) fn um(v: &Value) -> Option<i64> {
    int(v)
        .filter(|n| (-MM_MOST..=MM_MOST).contains(n))
        .map(|n| n * 1000)
}

fn row(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        _ => &[],
    }
}

pub(crate) fn ring_mm(v: &Value) -> Result<Vec<Xz>, String> {
    row(v)
        .iter()
        .map(|p| match row(p) {
            [x, z, ..] => Ok([
                um(x).ok_or("a point, whole mm within the world")?,
                um(z).ok_or("a point, whole mm within the world")?,
            ]),
            _ => Err("a point is [x, z]".to_owned()),
        })
        .collect()
}

/// The box (x and z, µm) in `ground`'s frame round the line (field 16) and the outline (field 11) of the drawn thing at
/// `h`, a path, a fence or a planted area, grown by half its width: as they are drawn, a thing right on the ground in
/// the ground's frame ([`may_fill`]). `None` for one that has neither, and for a named place, whose outline is its part
/// of the scene ([`Scene::of_child`]).
pub(super) fn drawn_box(
    tree: &Tree,
    ground: Handle,
    h: Handle,
) -> Result<Option<[i64; 4]>, String> {
    let n = tree.node(h).ok_or("a node that is gone")?;
    if plain(n.kind().as_str()) == PLACE {
        return Ok(None);
    }
    let of = |f| n.fields().get(f).map(ring_mm).transpose();
    let points = [of(&F_LINE)?, of(&F_OUTLINE)?].into_iter().flatten();
    let points: Vec<Xz> = points.flatten().collect();
    if points.is_empty() {
        return Ok(None);
    }
    let x = match n.parent().and_then(|p| tree.handle(p)) == Some(ground) {
        true => Xform::IDENTITY,
        false => xform_to(tree, h, ground)?,
    };
    let half = n.fields().get(&F_LINE_WIDTH).and_then(um).unwrap_or(0) / 2;
    let mut b = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for p in points {
        let q = on_plane(&x, p, 0)?;
        b = [
            b[0].min(q.x - half),
            b[1].min(q.z - half),
            b[2].max(q.x + half),
            b[3].max(q.z + half),
        ];
    }
    Ok(Some(b))
}

fn on_plane(x: &Xform, p: Xz, y: i64) -> Result<Vec3, String> {
    x.point(Vec3::new(p[0], y, p[1]))
}

fn yaw(mdeg: i64) -> Result<Quat, String> {
    Quat::from_yaw_mdeg(mdeg).map_err(|e| format!("{e:?}"))
}

/// The most a thing may measure across, µm, and still block the ground under its seats or its top ([`under_slots`]):
/// a campfire's ring of logs (4.5 m), a swing set or a hammock between its posts stay walkable among their own boxes.
pub const UNDER_MOST: i64 = 3_000_000;

thread_local! {
    /// Set only by [`without_under_boxes`]: the ground as it was before the boxes under slots, to measure them.
    static UNDER_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether [`without_under_boxes`] is on, on this thread.
pub(crate) fn without_under() -> bool {
    UNDER_OFF.with(|c| c.get())
}

/// Runs `f` with no box under any thing's slots on this thread: the ground as before them, for a check that compares
/// the two (no piece of ground newly sealed off). The engine never calls it.
pub fn without_under_boxes<R>(f: impl FnOnce() -> R) -> R {
    UNDER_OFF.with(|c| c.set(true));
    let r = f();
    UNDER_OFF.with(|c| c.set(false));
    r
}

/// The boxes of node `h` (an N1 `solids` row each), moved into the frame by `x`, and the box under its slots or its
/// top ([`under_slots`]) when it has one.
pub(crate) fn solids_of(
    tree: &Tree,
    h: Handle,
    x: &Xform,
    out: &mut Vec<Solid>,
) -> Result<(), String> {
    solids_with_tops(tree, h, x, out, None)
}

// Collision envelopes and actual horizontal faces share the exact composed reader pose.
fn solids_with_tops(
    tree: &Tree,
    h: Handle,
    x: &Xform,
    out: &mut Vec<Solid>,
    mut tops: Option<&mut Vec<Solid>>,
) -> Result<(), String> {
    let Some(node) = tree.node(h) else {
        return Ok(());
    };
    let fields = node.fields();
    if !fields.contains_key(&F_SOLIDS) {
        return Ok(());
    }
    let loose = replica::kinds::defined::carried_of(tree, node.kind().as_str(), fields);
    let lying = loose && node.slot().is_none();
    out.extend(
        replica::kinds::solid::now(fields, x.pos, x.rot)?
            .into_iter()
            .map(|b| Solid {
                ring: b.ring,
                y0: b.y0,
                y1: b.y1,
                loose,
                lying,
            }),
    );
    if let Some(tops) = tops.as_deref_mut() {
        tops.extend(
            replica::kinds::solid::tops(fields, x.pos, x.rot)?
                .into_iter()
                .map(|b| Solid {
                    ring: b.ring,
                    y0: b.y0,
                    y1: b.y1,
                    loose,
                    lying,
                }),
        );
    }
    if replica::kinds::solid::tilted(x.rot).map_err(|e| e.to_string())? {
        return Ok(());
    }
    // Only level boxes supply synthetic infill under their slots or tops.
    let legs: Vec<_> = replica::kinds::solid::now(fields, Vec3::ZERO, Quat::IDENTITY)?
        .into_iter()
        .map(|s| (s.ring, s.y0, s.y1))
        .collect();
    if let Some(([x0, z0, x1, z1], y0, y1)) = under_slots(tree, h, &legs) {
        let c = |u: i64, v: i64| on_plane(x, [u, v], 0).map(|p| [p.x, p.z]);
        let lift = on_plane(x, [(x0 + x1) / 2, (z0 + z1) / 2], 0)?.y;
        let infill = Solid {
            ring: [c(x0, z0)?, c(x1, z0)?, c(x1, z1)?, c(x0, z1)?],
            y0: y0 + lift,
            y1: y1 + lift,
            loose,
            lying,
        };
        if let Some(tops) = tops {
            tops.push(infill.clone());
        }
        out.push(infill);
    }
    Ok(())
}

/// The box under the seats or the top of node `h` ([`under_slots`]), in its own frame, from its own boxes as they stand
/// level: `[x0, z0, x1, z1]` and its height span, µm. None where it has none.
pub fn under_top(tree: &Tree, h: Handle) -> Option<([i64; 4], i64, i64)> {
    let fields = tree.node(h)?.fields();
    let legs: Vec<_> = replica::kinds::solid::now(fields, Vec3::ZERO, Quat::IDENTITY)
        .ok()?
        .into_iter()
        .map(|s| (s.ring, s.y0, s.y1))
        .collect();
    under_slots(tree, h, &legs)
}

/// The box under the seats or the top of node `h`, in its own frame: `[x0, z0, x1, z1]` and its height span, µm. A
/// thing's boxes are its parts at least 0.3 m tall (kit/2's colliders), so a bench's are its end legs and a table's
/// its four legs: its seat plank or its top blocks nothing, and a body walked to it would stand inside it. So a thing
/// with a slot above a step and within the body's height ([`STEP`] to [`BODY_HIGH`]: a seat, a surface, a bunk) also
/// blocks the box its legs (its boxes that start below that slot) span, from their foot up to its highest such slot.
/// A thing with no such slot whose boxes all end above a step and within the body's height, and do not stand in one
/// line (a table laid for a meal, a sink: #5726), blocks the box they span up to where they end, which holds up its
/// top: a body never stands under a top whose own part is too thin to be a box. Two posts in a line (a gate whose leaf
/// is a door, not a box) are no such thing: the way between them stays open.
/// The box is the legs' whole span, never taken in: a leg's own cut then never reaches past the box's, so two such
/// things close together (a bench 950 mm from its table) block the strip between them as one, never leaving a pocket
/// of ground sealed off by their legs (measured: a 140 mm inset sealed 13 pockets on Eden and Mars camp, none
/// without; `tests/under_seats.rs`). Not a thing with fewer than two legs (its one box is all it spans), one more than
/// [`UNDER_MOST`] across, one that holds a floor (a building), one whose kind's entry says `geometry.under: "open"`
/// (it carries [`F_UNDER_OPEN`]: a rack's parts, a frame stand), nor one whose boxes the world laid along its line
/// (`crate::borders`: a hedge round three sides of a small place), nor one with a slot
/// inside that box no higher than a step (a place to stand in it: a kiosk's vendor, a bookshelf's bottom shelf). A
/// walk to it ends beside it, as at any box (N9's spots, C15's reach), and its seats' stand points, measured against
/// this ground when they are registered, are moved clear of it, never into a sealed pocket.
fn under_slots(
    tree: &Tree,
    h: Handle,
    legs: &[([Xz; 4], i64, i64)],
) -> Option<([i64; 4], i64, i64)> {
    // A thing whose kind says its ground stays open (a rack's parts hold joined parts in their slots, never a seat or a
    // top, and Souls build and take them down from inside): never a box under it, whatever its slots' heights.
    let fields = tree.node(h)?.fields();
    let laid = crate::borders::laid_in(fields);
    if laid || fields.contains_key(&F_UNDER_OPEN) || UNDER_OFF.with(|c| c.get()) {
        return None;
    }
    let slots: Vec<Vec3> = fields
        .get(&F_SLOTS)
        .map(row)
        .unwrap_or_default()
        .iter()
        .filter_map(|r| {
            let r = row(r);
            let at = |k: usize| r.get(k).and_then(um);
            Some(Vec3::new(at(1)?, at(2)?, at(3)?))
        })
        .collect();
    let within = |y: &i64| *y > STEP * 1000 && *y <= BODY_HIGH * 1000;
    // A thing with no seat or surface slot whose boxes all end within the body's height holds up what lies on them
    // there (#5726: a table's top, under 0.3 m and so no box of its own): the top is where its boxes end.
    let tops = || legs.iter().map(|(_, _, y1)| *y1);
    // Only boxes standing off one line hold a top: two posts in a line (a gate's) leave the way between them open.
    let top = match slots.iter().map(|p| p.y).filter(within).max() {
        Some(top) => top,
        None => tops()
            .max()
            .filter(|_| tops().all(|y| within(&y)) && off_one_line(legs))?,
    };
    let under: Vec<&([Xz; 4], i64, i64)> = legs.iter().filter(|(_, y0, _)| *y0 < top).collect();
    if under.len() < 2 {
        return None;
    }
    let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for p in under.iter().flat_map(|(r, _, _)| r) {
        bb = [
            bb[0].min(p[0]),
            bb[1].min(p[1]),
            bb[2].max(p[0]),
            bb[3].max(p[1]),
        ];
    }
    if bb[2] - bb[0] > UNDER_MOST || bb[3] - bb[1] > UNDER_MOST {
        return None;
    }
    let stand_in = slots.iter().any(|p| {
        p.y <= STEP * 1000 && (bb[0]..=bb[2]).contains(&p.x) && (bb[1]..=bb[3]).contains(&p.z)
    });
    let building = tree
        .children(h)
        .unwrap_or(&[])
        .iter()
        .any(|&c| kind_of(tree, c) == FLOOR);
    if stand_in || building {
        return None;
    }
    let y0 = under.iter().map(|(_, y0, _)| *y0).min()?;
    Some((bb, y0, top))
}

/// Whether the middles of boxes `legs` stand off one line: some middle lies more than [`OFF_LINE`] from the line
/// through the two farthest apart.
fn off_one_line(legs: &[([Xz; 4], i64, i64)]) -> bool {
    let mids: Vec<[i128; 2]> = legs
        .iter()
        .map(|(r, _, _)| {
            let s = |k: usize| r.iter().map(|p| i128::from(p[k])).sum::<i128>() / 4;
            [s(0), s(1)]
        })
        .collect();
    let gap = |a: [i128; 2], b: [i128; 2]| (a[0] - b[0]).pow(2) + (a[1] - b[1]).pow(2);
    let Some((a, b)) = mids
        .iter()
        .flat_map(|a| mids.iter().map(move |b| (*a, *b)))
        .max_by_key(|(a, b)| gap(*a, *b))
    else {
        return false;
    };
    let len = gap(a, b).isqrt();
    len > 0
        && mids.iter().any(|p| {
            let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            cross.abs() > i128::from(OFF_LINE) * len
        })
}

/// How far a box's middle must lie off the line through the others, µm, for [`under_slots`] to read them as holding a
/// top rather than standing in a row.
const OFF_LINE: i64 = 100_000;

/// Whether floor `floor` is ground now: every floor is, but one marked [`F_WHILE_JOINED`] only while a part seated in
/// the same assembly as its thing lies under its middle, that part's top at the floor's height ([`borne`],
/// #9140), and while nothing else in that parent lies over it within a standing body's height
/// ([`BODY_HIGH`]): a box of another part, or another part's floor (a sheet's top).
pub fn braced(tree: &Tree, floor: Handle) -> bool {
    let marked = tree
        .node(floor)
        .is_some_and(|n| n.fields().contains_key(&F_WHILE_JOINED));
    if !marked {
        return true;
    }
    borne(tree, floor) && headroom(tree, floor)
}

/// A floor's rectangle in the frame of its thing's parent: [x0, z0, x1, z1] and its height, µm (none for a floor with
/// no surfaces).
fn plan_in_parent(tree: &Tree, floor: Handle, frame: Handle) -> Option<([i64; 4], i64)> {
    let n = tree.node(floor)?;
    let thing = tree.handle(n.parent()?)?;
    let x = xform_to(tree, thing, frame).ok()?;
    let rows = n.fields().get(&F_SURFACES)?;
    let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    let mut top = None;
    for sfc in row(rows) {
        let [y, ring] = row(sfc) else { continue };
        let y = um(y)?;
        for p in ring_mm(ring).ok()? {
            let q = on_plane(&x, p, y).ok()?;
            bb = [
                bb[0].min(q.x),
                bb[1].min(q.z),
                bb[2].max(q.x),
                bb[3].max(q.z),
            ];
            top = Some(top.map_or(q.y, |t: i64| t.max(q.y)));
        }
    }
    Some((bb, top?))
}

/// Whether nothing in the parent of floor `floor`'s thing, other than the thing, lies over the floor within a standing
/// body's height (see [`braced`]).
fn headroom(tree: &Tree, floor: Handle) -> bool {
    let Some(thing) = tree
        .node(floor)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
    else {
        return false;
    };
    let Some(parent) = tree
        .node(thing)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
    else {
        return true;
    };
    let Some((bb, y)) = plan_in_parent(tree, floor, parent) else {
        return false;
    };
    let over = |r: [i64; 4], y0: i64| {
        y0 > y
            && y0 < y + BODY_HIGH * 1000
            && r[0] < bb[2]
            && r[2] > bb[0]
            && r[1] < bb[3]
            && r[3] > bb[1]
    };
    for &sib in tree.children(parent).unwrap_or(&[]) {
        if sib == thing {
            continue;
        }
        if let Ok(boxes) = solids_under(tree, sib, parent)
            && boxes.iter().any(|b| {
                let xs = b.ring.iter().map(|p| p[0]);
                let zs = b.ring.iter().map(|p| p[1]);
                let r = [
                    xs.clone().min().unwrap_or(0),
                    zs.clone().min().unwrap_or(0),
                    xs.max().unwrap_or(0),
                    zs.max().unwrap_or(0),
                ];
                over(r, b.y0)
            })
        {
            return false;
        }
        for &c in tree.children(sib).unwrap_or(&[]) {
            if kind_of(tree, c) == FLOOR
                && let Some((r, top)) = plan_in_parent(tree, c, parent)
                && over(r, top)
            {
                return false;
            }
        }
    }
    true
}

/// How far, µm, a part's top may lie off a standing place's height and still bear it: under what a foot shows.
const TOP_OFF: i64 = 10_000;

/// Whether something lies under a body in the middle of floor `floor`, its feet on it (see [`braced`]): a box of a part
/// seated beside the floor's thing in the same parent holds the floor's middle, seen from above, and ends at the
/// floor's height.
fn borne(tree: &Tree, floor: Handle) -> bool {
    let Some(thing) = tree
        .node(floor)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
    else {
        return false;
    };
    let Some(parent) = tree
        .node(thing)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
    else {
        return false;
    };
    let Some((bb, y)) = plan_in_parent(tree, floor, parent) else {
        return false;
    };
    let mid = [(bb[0] + bb[2]) / 2, (bb[1] + bb[3]) / 2];
    tree.children(parent).unwrap_or(&[]).iter().any(|&part| {
        part != thing
            && tree.node(part).is_some_and(|n| n.slot().is_some())
            && !carried(tree, part)
            && solids_under(tree, part, parent).is_ok_and(|boxes| {
                boxes
                    .iter()
                    .any(|b| b.y0 < y && (b.y1 - y).abs() <= TOP_OFF && within(&b.ring, mid, 0))
            })
    })
}

/// A floor's surfaces (N1's `F_SURFACES`, in the frame of the floor's thing), moved by `x`: none while it is not
/// [`braced`].
pub(super) fn surfaces_of(tree: &Tree, floor: Handle, x: &Xform) -> Result<Vec<Surface>, String> {
    match braced(tree, floor) {
        true => surfaces_held(tree, floor, x),
        false => Ok(Vec::new()),
    }
}

/// The heights of a floor's surfaces, in the frame of the floor's thing.
pub(super) fn tops_of(tree: &Tree, floor: Handle) -> impl Iterator<Item = i64> + '_ {
    let all = tree.node(floor).and_then(|n| n.fields().get(&F_SURFACES));
    let rows = all.map(row).unwrap_or(&[]).iter();
    rows.filter_map(|s| um(row(s).first()?))
}

/// [`surfaces_of`] a floor whether it is [`braced`] or not: where it is, or would be, ground.
pub(crate) fn surfaces_held(tree: &Tree, floor: Handle, x: &Xform) -> Result<Vec<Surface>, String> {
    let Some(v) = tree
        .node(floor)
        .and_then(|n| n.fields().get(&F_SURFACES).cloned())
    else {
        return Ok(Vec::new());
    };
    row(&v)
        .iter()
        .map(|s| match row(s) {
            [y, ring] => {
                let y = um(y).ok_or("a surface's y")?;
                let ring = ring_mm(ring)?
                    .into_iter()
                    .map(|p| on_plane(x, p, y).map(|q| [q.x, q.z]))
                    .collect::<Result<_, _>>()?;
                Ok(Surface {
                    y: on_plane(x, [0, 0], y)?.y,
                    ring,
                })
            }
            _ => Err("a surface is [y, ring]".to_owned()),
        })
        .collect()
}

/// The middle of a ring's points.
fn middle(ring: &[Xz]) -> Xz {
    let n = ring.len().max(1) as i64;
    (ring.iter()).fold([0, 0], |[x, z], p| [x + p[0] / n, z + p[1] / n])
}

/// The height of the lowest room of the building `thing`, in its frame; none for a thing with no rooms.
fn lowest_room(tree: &Tree, thing: Handle) -> Option<i64> {
    let kids = |h: Handle| tree.children(h).unwrap_or_default().iter().copied();
    kids(thing)
        .filter(|&f| kind_of(tree, f) == FLOOR)
        .flat_map(kids)
        .filter(|&r| kind_of(tree, r) == ROOM)
        .map(|r| (tree.node(r).and_then(|n| n.place())).map_or(0, |p| p.position.y))
        .min()
}

/// How far the surface `s` (in the open ground's frame) lies above the open ground under the middle of its ring
/// ([`Terrain::ground`], #3227).
pub fn above_ground(t: Option<&Terrain>, s: &Surface) -> i64 {
    let [x, z] = middle(&s.ring);
    s.y - Terrain::ground(t, x, z, s.y)
}

/// The stretches of ground cover `c`'s edge (the open ground's frame, µm; #5984) where its top stands more than a
/// [`STEP`] over what lies just beyond it: the terrain (`raw`, its tops aside; 0 off it) or another cover's top
/// (`lifted`, the terrain with the covers' tops). On a slope a flat cover's low end stands higher over the terrain than
/// its middle: nobody steps on or off there, and the cut takes the ground along it as along a footprint's edge. Where
/// a water lies beyond (`waters`: a pier's edge over the sea) the edge is left as it is. Each stretch runs from the last
/// sample before it to the first after, every 250 mm.
pub fn high_edges(raw: &Terrain, lifted: &Terrain, waters: &[Water], c: &Surface) -> Vec<(Xz, Xz)> {
    high_edges_by(raw, lifted, waters, c, &|_| true)
}

/// [`high_edges`] of the sides of the cover's ring alone whose bounds `asked` takes (#10130): a side's stretches lie on
/// that side, so a cut of a few squares reads no more of a long road than passes them.
pub fn high_edges_by(
    raw: &Terrain,
    lifted: &Terrain,
    waters: &[Water],
    c: &Surface,
    asked: &dyn Fn([i64; 4]) -> bool,
) -> Vec<(Xz, Xz)> {
    const EVERY: i64 = 250_000;
    const BEYOND: i64 = 50_000;
    let mut out = Vec::new();
    let near = waters_near(waters, &c.ring, BEYOND);
    let n = c.ring.len();
    for k in 0..n {
        let (a, b) = (c.ring[k], c.ring[(k + 1) % n]);
        if !asked(xz_bounds(&[a, b])) {
            continue;
        }
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let len = i64::try_from((i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt())
            .unwrap_or(i64::MAX);
        if len == 0 {
            continue;
        }
        let steps = (len / EVERY).max(1);
        let at = |i: i64| [a[0] + dx * i / steps, a[1] + dz * i / steps];
        let normal = [dz * BEYOND / len, -dx * BEYOND / len];
        let high = |p: Xz| {
            let mut q = [p[0] + normal[0], p[1] + normal[1]];
            if inside(&c.ring, q) {
                q = [p[0] - normal[0], p[1] - normal[1]];
            }
            if wet(near.iter().copied(), q) {
                return false;
            }
            let ground = raw.height_at(q[0], q[1]).unwrap_or(0);
            let beyond = lifted
                .top_over(q[0], q[1])
                .map_or(ground, |t| t.max(ground));
            c.y - beyond > STEP * 1000
        };
        let mut run: Option<Xz> = None;
        let mut before = a;
        for i in 0..=steps {
            let p = at(i);
            match (run, high(p)) {
                (None, true) => run = Some(before),
                (Some(s0), false) => {
                    out.push((s0, p));
                    run = None;
                }
                _ => {}
            }
            before = p;
        }
        if let Some(s0) = run {
            out.push((s0, b));
        }
    }
    out
}

/// The water the node `n` is, a named place of the open ground's: `None` for any other node.
fn water_of(n: &NodeRef) -> Result<Option<Water>, String> {
    let f = n.fields();
    if plain(n.kind().as_str()) != PLACE
        || !matches!(f.get(&F_PLACE_OF), Some(Value::Text(t)) if t.as_str() == WATER)
    {
        return Ok(None);
    }
    let points = |k| f.get(k).map(ring_mm).transpose();
    Ok(Some(Water {
        place: n.id(),
        ring: points(&F_OUTLINE)?.unwrap_or_default(),
        line: points(&F_LINE)?.unwrap_or_default(),
        width: f.get(&F_LINE_WIDTH).and_then(um).unwrap_or(0),
        level: f.get(&F_WATER_LEVEL).and_then(um).unwrap_or(0),
    }))
}

/// The waters of `waters` that can be [`wet`] at a point within `by` of ring `ring`'s edge or inside it: a water whose
/// bounds come that near (its ring's, or its line's grown by half its width, of either sign as [`wet`] squares it,
/// each with a margin for the rounding in
/// [`wet`]). [`high_edges`] asks only these at every sample round a cover's edge, not every water (#7650).
fn waters_near<'a>(waters: &'a [Water], ring: &[Xz], by: i64) -> Vec<&'a Water> {
    let grow = |b: [i64; 4], by: i64| [b[0] - by, b[1] - by, b[2] + by, b[3] + by];
    let reach = grow(xz_bounds(ring), by + 16);
    waters
        .iter()
        .filter(|w| {
            let ring = w.ring.len() >= 3 && meets(xz_bounds(&w.ring), reach);
            let line = w.line.len() >= 2
                && meets(grow(xz_bounds(&w.line), (w.width / 2).abs() + 16), reach);
            ring || line
        })
        .collect()
}

/// The bounds of `pts`, `[min x, min z, max x, max z]`; nothing for no points.
fn xz_bounds(pts: &[Xz]) -> [i64; 4] {
    pts.iter()
        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        })
}

/// Whether bounds `a` and `b` meet (edges included).
pub(crate) fn meets(a: [i64; 4], b: [i64; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

/// Whether (x, z) lies in one of `waters`: inside its outline, or within half its width of a river's line.
pub(crate) fn wet<'a>(waters: impl IntoIterator<Item = &'a Water>, q: Xz) -> bool {
    waters.into_iter().any(|w| {
        (w.ring.len() >= 3 && inside(&w.ring, q))
            || w.line.windows(2).any(|s| {
                let (a, b) = (s[0], s[1]);
                let (dx, dz) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
                let (px, pz) = (i128::from(q[0] - a[0]), i128::from(q[1] - a[1]));
                let l2 = dx * dx + dz * dz;
                let t = if l2 == 0 {
                    0
                } else {
                    (px * dx + pz * dz).clamp(0, l2)
                };
                let (ex, ez) = if l2 == 0 {
                    (px, pz)
                } else {
                    (px - dx * t / l2, pz - dz * t / l2)
                };
                let r = i128::from(w.width / 2);
                ex * ex + ez * ez <= r * r
            })
    })
}

/// How far a body's feet may lie below the top of what it stands on or in, µm, before it is sunk (#5916,
/// `walk.body-sunk`). A box that stands no higher than this over the ground is walked as the ground.
pub const SUNK: i64 = 10_000;

/// The least width a low box is stood on at, µm (#5916): a standard body's footprint, twice its radius. A low box
/// narrower than this either way is walked round (the cut's `blocks`), never stood on.
pub const FOOTPRINT: i64 = 2 * super::HUMAN_RADIUS * 1000;

/// How far box `b` (the open ground's frame) stands above the open ground under its middle, µm, as the cut measures
/// it ([`Terrain::ground`]).
pub fn box_over_ground(t: Option<&Terrain>, b: &Solid) -> i64 {
    let (x, z) = b
        .ring
        .iter()
        .fold((0, 0), |(x, z), p| (x + p[0] / 4, z + p[1] / 4));
    b.y1 - Terrain::ground(t, x, z, b.y0)
}

/// How far box `b` (the open ground's frame) stands above the open ground where that lies lowest under it, µm: the
/// most of its top over the ground at its middle and at each of its corners (#5916). On a slope its downhill side
/// stands higher than its middle does; a box is low only where it is low all over.
pub fn box_over_lowest(t: Option<&Terrain>, b: &Solid) -> i64 {
    b.ring
        .iter()
        .map(|p| b.y1 - Terrain::ground(t, p[0], p[1], b.y0))
        .fold(box_over_ground(t, b), i64::max)
}

/// Whether box `b` is at least [`FOOTPRINT`] wide both ways (its two sides, compared squared).
pub fn wide(b: &Solid) -> bool {
    let side = |a: Xz, c: Xz| {
        let (dx, dz) = (i128::from(c[0] - a[0]), i128::from(c[1] - a[1]));
        dx * dx + dz * dz
    };
    let f = i128::from(FOOTPRINT) * i128::from(FOOTPRINT);
    side(b.ring[0], b.ring[1]) >= f && side(b.ring[1], b.ring[2]) >= f
}

/// The highest a low box that no top carries may stand over the floor under it and be stepped over, µm (#5916): half a
/// [`STEP`]. A body crosses one no higher in a stride (a beam or a board lying on the ground, a rack's parts laid out
/// to be built), never walks round it; one higher (a bucket) is walked round.
pub const STRIDE: i64 = STEP * 1000 / 2;

/// Whether a box whose top lies `over` above the floor under it is low: above [`SUNK`] and within a [`STEP`].
pub fn low(over: i64) -> bool {
    over > SUNK && over <= STEP * 1000
}

/// The tops a body stands on of the open ground's boxes `solids` on the terrain `t` (#5916): each box low all over
/// ([`box_over_lowest`]) and at least a [`FOOTPRINT`] wide both ways, its outline at its top. A body there stands on
/// its top ([`Terrain::with_tops`]), never in it; the cut takes nothing from the ground for it, as for ground cover.
/// Boxes come only from fixed things (carried ones are none), and never from a thing whose kind can be carried
/// ([`Solid::loose`]): a crew may lift it from under a body, and its set-down changes no tops. With no terrain there
/// are none: no top carries a body there.
pub fn box_tops(solids: &[Solid], t: Option<&Terrain>) -> Vec<Surface> {
    if t.is_none() {
        return Vec::new();
    }
    solids
        .iter()
        .filter(|b| !b.loose && low(box_over_lowest(t, b)) && wide(b))
        .map(|b| Surface {
            y: b.y1,
            ring: b.ring.to_vec(),
        })
        .collect()
}

/// An entrance tread's depth, µm (#5906): a body's standing clearance (360 mm) each side of it and 300 mm, the depth
/// the import gives its mesh floors' treads (`import_eden`'s `TREAD_DEPTH`).
pub(crate) const TREAD_DEPTH: i64 = 1_020_000;

/// Surface `s` moved by `x`.
fn moved(x: &Xform, s: &Surface) -> Result<Surface, String> {
    Ok(Surface {
        y: on_plane(x, [0, 0], s.y)?.y,
        ring: s
            .ring
            .iter()
            .map(|&p| on_plane(x, p, s.y).map(|q| [q.x, q.z]))
            .collect::<Result<_, _>>()?,
    })
}

/// How far from the origin of node `h` anything of it and below it can lie, µm, whatever way each is turned: never less
/// than what [`solids_of`] and [`surfaces_of`] give, read from the plain numbers alone (no pose is composed). What is
/// [`carried`] is not counted, as no reader of the ground's geometry counts it.
pub(crate) fn span_of(tree: &Tree, h: Handle) -> i64 {
    let Some(n) = tree.node(h) else { return 0 };
    let size = |v: Option<&Value>| v.and_then(um).unwrap_or(0).saturating_abs();
    // Whole µm, rounded up: a pose rounds to the micrometre, and a millimetre covers both.
    let long = |x: i64, y: i64, z: i64| {
        let [x, y, z] = [x, y, z].map(|v| v as f64);
        (x * x + y * y + z * z).sqrt() as i64 + 1_000
    };
    let (mut x, mut y, mut z) = (0, 0, 0);
    for r in n.fields().get(&F_SOLIDS).map(row).unwrap_or_default() {
        // [cx, cz, hx, hz, yaw, y0, y1]
        let r = row(r);
        let half = size(r.get(2)) + size(r.get(3));
        x = x.max(size(r.first()) + half);
        z = z.max(size(r.get(1)) + half);
        y = y.max(size(r.get(5))).max(size(r.get(6)));
    }
    for r in n.fields().get(&F_SURFACES).map(row).unwrap_or_default() {
        let r = row(r);
        y = y.max(size(r.first()));
        for p in r.get(1).map(row).unwrap_or_default().iter().map(row) {
            x = x.max(size(p.first()));
            z = z.max(size(p.get(1)));
        }
    }
    // Half as far again: the box round a tilted one's shadow has corners farther than any of its own, by up to the
    // diagonal of a square.
    let mut far = match x + y + z {
        0 => 0,
        _ => long(x, y, z) / 2 * 3 + 2,
    };
    for &c in tree.children(h).unwrap_or_default() {
        let Some(k) = tree.node(c) else { continue };
        let at = match k.slot().map(|sl| slot_point(tree, h, sl)) {
            Some(None) => continue,
            Some(Some(p)) => p,
            None => Vec3::ZERO,
        };
        let p = k.place().map_or(Vec3::ZERO, |p| p.position);
        let off = long(at.x + p.x, at.y + p.y, at.z + p.z);
        far = far.max(off + span_of(tree, c));
    }
    far
}

/// A box on the open ground `ground`'s plan that holds all the geometry of its child `c` (x and z, µm: least, then
/// most), wider than it is: what lies outside it need not be read (its boxes, its floors and all it holds).
pub(crate) fn may_fill(tree: &Tree, ground: Handle, c: Handle) -> [i64; 4] {
    let Some(n) = tree.node(c) else {
        return [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    };
    let p = n.place().map_or(Vec3::ZERO, |p| p.position);
    let at = n.slot().and_then(|sl| slot_point(tree, ground, sl));
    let at = at.map_or(p, |s| Vec3::new(s.x + p.x, s.y + p.y, s.z + p.z));
    let r = span_of(tree, c);
    // A path or area thing's own geometry is the ground's, not from where it stands.
    let shaped = n.fields().contains_key(&F_OUTLINE) || n.fields().contains_key(&F_LINE);
    let own = [
        at.x.saturating_sub(r),
        at.z.saturating_sub(r),
        at.x.saturating_add(r),
        at.z.saturating_add(r),
    ];
    match shaped {
        true => [own[0].min(-r), own[1].min(-r), own[2].max(r), own[3].max(r)],
        false => own,
    }
}

/// What another thing on the ground about a floor's treads is to them (#5906).
#[derive(Clone, Copy)]
enum Near {
    /// A box (a wall, a post, a rack's upright).
    Box,
    /// A surface of a floor.
    Floor,
    /// The landing before a doorway onto the ground: [`TREAD_DEPTH`] each side of it, its width.
    Landing,
}

/// Who of the open ground's children may reach a box (x and z, µm: least, then most), in their order, for a reader that
/// keeps how far each reaches ([`may_fill`]); with none, each is asked.
pub(crate) type Among<'a> = Option<&'a dyn Fn([i64; 4]) -> Vec<Handle>>;

/// Another thing's geometry about a floor's treads: its points, the lowest and highest it reaches, and what it is.
type Nearby = (Vec<Xz>, i64, i64, Near);

/// What stands on the ground `ground` about the floor `floor` (its surfaces `own`, in its thing's frame; `to_ground`
/// moves them into the ground's) that a tread before them keeps clear of, in the ground's frame (#5906): the boxes and
/// floors' surfaces of every fixed thing on the ground but the floor's own (a carried thing and what it holds are no
/// fixed geometry, as the cut reads them, [`carried`]), and the landings before the ground's doorways. Only what lies
/// within two treads' depth of the floor's surfaces.
fn near_of(
    tree: &Tree,
    ground: Handle,
    floor: Handle,
    to_ground: &Xform,
    own: &[Surface],
    among: Among,
) -> Result<Vec<Nearby>, String> {
    let thing = tree
        .node(floor)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
        .ok_or("a floor")?;
    let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for s in own {
        for &q in &s.ring {
            let g = on_plane(to_ground, q, s.y)?;
            bb = [
                bb[0].min(g.x),
                bb[1].min(g.z),
                bb[2].max(g.x),
                bb[3].max(g.z),
            ];
        }
    }
    let d = 2 * TREAD_DEPTH;
    let bb = [bb[0] - d, bb[1] - d, bb[2] + d, bb[3] + d];
    // Its bounds meet the floor's, grown.
    let near = |pts: &[Xz]| {
        pts.iter().map(|p| p[0]).min().is_some_and(|x| x <= bb[2])
            && pts.iter().map(|p| p[0]).max().is_some_and(|x| x >= bb[0])
            && pts.iter().map(|p| p[1]).min().is_some_and(|z| z <= bb[3])
            && pts.iter().map(|p| p[1]).max().is_some_and(|z| z >= bb[1])
    };
    let mut out = Vec::new();
    // Only what may reach that far is read: every raised floor once read every box of the whole ground.
    let mut stack: Vec<Handle> = match among {
        Some(among) => among(bb),
        None => {
            let kids = tree.children(ground).ok_or("a node that is gone")?.iter();
            kids.copied()
                .filter(|&c| meets(may_fill(tree, ground, c), bb))
                .collect()
        }
    };
    while let Some(h) = stack.pop() {
        if h == thing || carried(tree, h) {
            continue;
        }
        let n = tree.node(h).ok_or("a node that is gone")?;
        let k = plain(n.kind().as_str());
        if k == FLOOR {
            let of = n.parent().and_then(|p| tree.handle(p)).ok_or("a floor")?;
            for s in surfaces_of(tree, h, &xform_to(tree, of, ground)?)? {
                if near(&s.ring) {
                    out.push((s.ring, s.y, s.y, Near::Floor));
                }
            }
        } else if k != ROOM
            && k != WINDOW
            && k != PLACE
            && !n.fields().contains_key(&F_OPEN_DOOR_LINK)
        {
            // A path or area thing on the ground carries world-frame geometry (N1's export), as the cut reads it.
            let shaped = n.fields().contains_key(&F_OUTLINE) || n.fields().contains_key(&F_LINE);
            let top = n.parent().and_then(|p| tree.handle(p)) == Some(ground);
            let x = if shaped && top {
                Xform::IDENTITY
            } else {
                xform_to(tree, h, ground)?
            };
            let mut boxes = Vec::new();
            solids_of(tree, h, &x, &mut boxes)?;
            for b in boxes {
                if near(&b.ring) {
                    out.push((b.ring.to_vec(), b.y0, b.y1, Near::Box));
                }
            }
        }
        stack.extend(
            tree.children(h)
                .ok_or("a node that is gone")?
                .iter()
                .copied(),
        );
    }
    for d in Scene::ground_doorways(tree, ground)? {
        let w = i128::from(d.width / 2);
        let m = 1_000_000;
        let pt = |u: i128, v: i128| {
            [
                d.at[0] + ((i128::from(d.along[0]) * u + i128::from(d.across[0]) * v) / m) as i64,
                d.at[1] + ((i128::from(d.along[1]) * u + i128::from(d.across[1]) * v) / m) as i64,
            ]
        };
        let v = i128::from(TREAD_DEPTH);
        let ring = vec![pt(-w, -v), pt(w, -v), pt(w, v), pt(-w, v)];
        if near(&ring) {
            out.push((ring, d.y, d.y, Near::Landing));
        }
    }
    Ok(out)
}

/// The box [x0, z0, x1, z1] round the points `pts`.
fn bounds_of(pts: &[Xz]) -> [i64; 4] {
    pts.iter()
        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        })
}

/// Boxes ([x0, z0, x1, z1], µm) found by where their middles lie (#5906): for a tread, those that may lie before its
/// edge ([`treads_of`]), so that a floor of many surfaces tests each edge against those about it, not against all.
struct Boxes {
    bb: Vec<[i64; 4]>,
    /// Those more than [`BOX_CELL`] across (width and depth together, halved), or of no points: looked at for every
    /// tread.
    big: Vec<usize>,
    cells: BTreeMap<(i64, i64), Vec<usize>>,
    /// The most any other one is across (width and depth together, halved), µm.
    reach: i64,
}

/// The side of a cell of [`Boxes`], µm.
const BOX_CELL: i64 = 2_000_000;

impl Boxes {
    fn of(bb: Vec<[i64; 4]>) -> Boxes {
        let mut out = Boxes {
            bb,
            big: Vec::new(),
            cells: BTreeMap::new(),
            reach: 0,
        };
        let c = |v: i64| v.div_euclid(BOX_CELL);
        for (i, r) in out.bb.iter().enumerate() {
            let w = (i128::from(r[2]) - i128::from(r[0]) + i128::from(r[3]) - i128::from(r[1])) / 2;
            if r[0] > r[2] || r[1] > r[3] || w > i128::from(BOX_CELL) {
                out.big.push(i);
            } else {
                let at = (c(r[0] / 2 + r[2] / 2), c(r[1] / 2 + r[3] / 2));
                out.cells.entry(at).or_default().push(i);
                out.reach = out.reach.max(w as i64);
            }
        }
        out
    }

    /// Calls `f` with each box that may lie before the tread with the corners `pts`: every big one, and each other
    /// one whose middle lies near enough. One that passes [`treads_of`]'s quick look has its middle within its own
    /// width and depth together, halved, and a centimetre, of the tread along and out of its edge, so within one and
    /// a half times that of the box round the tread's corners (a millimetre more for their rounding).
    fn each(&self, pts: &[Xz], mut f: impl FnMut(usize, &[i64; 4])) {
        for &i in &self.big {
            f(i, &self.bb[i]);
        }
        if self.cells.is_empty() {
            return;
        }
        let g = (self.reach + 10_000) * 3 / 2 + 1_000;
        let t = bounds_of(pts);
        let c = |v: i64| v.div_euclid(BOX_CELL);
        for i in c(t[0] - g)..=c(t[2] + g) {
            for j in c(t[1] - g)..=c(t[3] + g) {
                for &k in self.cells.get(&(i, j)).into_iter().flatten() {
                    f(k, &self.bb[k]);
                }
            }
        }
    }
}

/// Another surface of a floor's thing about its treads: its points, the lowest and highest it reaches, and whether
/// only a box meeting a body counts.
type Other = (Vec<Xz>, i64, i64, bool);

/// The floor `floor`'s other surfaces and flights, and its thing's boxes, about its treads ([`treads_of`]): each one's
/// points, the lowest and highest it reaches, and whether only a box meeting a body counts (a solid) or anything
/// below a head (a floor, a flight), in the thing's frame.
fn others_of(tree: &Tree, floor: Handle) -> Result<Vec<Other>, String> {
    let mut others: Vec<Other> = Vec::new();
    let thing = tree
        .node(floor)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
        .ok_or("a floor")?;
    for &c in tree.children(thing).ok_or("a node that is gone")? {
        if kind_of(tree, c) != FLOOR {
            continue;
        }
        if c != floor {
            for s in surfaces_of(tree, c, &Xform::IDENTITY)? {
                others.push((s.ring, s.y, s.y, false));
            }
        }
        let n = tree.node(c).ok_or("a node that is gone")?;
        for r in n
            .fields()
            .get(&crate::links::F_STAIRS)
            .map(row)
            .unwrap_or(&[])
        {
            let r = row(r);
            let n = |k: usize| r.get(k).and_then(int).map(|v| v * 1000);
            let (Some(width), Some(y0), Some(y1)) = (n(3), n(4), n(5)) else {
                continue;
            };
            let path: Vec<Xz> = r
                .get(6)
                .map(row)
                .unwrap_or(&[])
                .iter()
                .filter_map(|p| match row(p) {
                    [x, z, ..] => Some([int(x)? * 1000, int(z)? * 1000]),
                    _ => None,
                })
                .collect();
            let half = i128::from(width / 2);
            for w in path.windows(2) {
                let (dx, dz) = (i128::from(w[1][0] - w[0][0]), i128::from(w[1][1] - w[0][1]));
                let l = (dx * dx + dz * dz).isqrt().max(1);
                let (nx, nz) = ((-dz * half / l) as i64, (dx * half / l) as i64);
                let pts = [w[0], w[1]]
                    .iter()
                    .flat_map(|p| [[p[0] + nx, p[1] + nz], [p[0] - nx, p[1] - nz]])
                    .collect();
                others.push((pts, y0.min(y1), y0.max(y1), false));
            }
        }
    }
    for b in solids_under(tree, thing, thing)? {
        others.push((b.ring.to_vec(), b.y0, b.y1, true));
    }
    Ok(others)
}

/// Whether the scene of `floor`, a floor of a thing on the open ground `ground`, may depend on more than what the
/// ground's child it is in holds: one with no room, which may be ground cover by the terrain under it ([`cover_of`]) or
/// have treads, which keep clear of what stands about them ([`treads_of`]), or that is a floor only while nothing lies over it, where its thing lies on the ground itself ([`braced`]).
pub(crate) fn looks_about(tree: &Tree, floor: Handle, ground: Handle) -> bool {
    let kids = tree.children(floor).unwrap_or(&[]);
    let up = |h: Handle| {
        tree.node(h)
            .and_then(|n| n.parent())
            .and_then(|p| tree.handle(p))
    };
    let joined = tree
        .node(floor)
        .is_some_and(|n| n.fields().contains_key(&F_WHILE_JOINED));
    !kids.iter().any(|&c| kind_of(tree, c) == ROOM)
        || joined && up(floor).and_then(up) == Some(ground)
}

/// The treads up onto the floor `floor` of a thing standing on the open ground (#5906), in the thing's frame
/// (`to_ground` moves it into the ground's, on the terrain `t`). A floor that holds no room (a deck, a stage, a
/// platform), at each edge of a surface whose top lies more than a [`STEP`] above the ground at the edge's middle and
/// no more than two, gets a tread at half that height, [`TREAD_DEPTH`] deep, along each stretch of the edge with
/// nothing of the thing in front of it within that depth: no other surface of the floor, no other floor or flight of
/// the thing lower than a head over the tread, no box that meets a body standing on it (a wall, a rail), and nothing
/// of the things about it ([`near_of`]): no box of theirs, no floor of theirs above the tread, no doorway's landing; a
/// concave surface's own edges count as another surface's. N3 steps
/// from the ground onto the tread ([`steps_of`]) and from the tread onto the top ([`inner_steps_of`]), as up an
/// entrance flight of two risers. A top higher than two steps is reached only by its own stairs, ramps or ladders.
/// Facts from the geometry alone: a floor the import gave its treads already (a mesh floor's) has them in front of its
/// edges, and their own edges lie within a step of the ground.
fn treads_of(
    tree: &Tree,
    floor: Handle,
    ground: Handle,
    to_ground: &Xform,
    t: Option<&Terrain>,
    among: Among,
) -> Result<Vec<Surface>, String> {
    let kids = tree.children(floor).ok_or("a node that is gone")?;
    if laid_along(tree, floor) || kids.iter().any(|&c| kind_of(tree, c) == ROOM) {
        return Ok(Vec::new());
    }
    let mut own = surfaces_of(tree, floor, &Xform::IDENTITY)?;
    // Counter-clockwise, so that each edge's outer side is its right.
    for s in &mut own {
        let a2: i128 = (0..s.ring.len())
            .map(|k| {
                let (u, v) = (s.ring[k], s.ring[(k + 1) % s.ring.len()]);
                i128::from(u[0]) * i128::from(v[1]) - i128::from(v[0]) * i128::from(u[1])
            })
            .sum();
        if a2 < 0 {
            s.ring.reverse();
        }
    }
    if own.is_empty() {
        return Ok(own);
    }
    let mut out = Vec::new();
    // Read once, when an edge is high enough for a tread: what of the thing (`others_of`) and about it on the
    // ground (`near_of`, in the ground's frame) a tread keeps clear of, each with the box round its points, so that
    // an edge looks closer only at what may lie before it.
    let own_boxes = Boxes::of(own.iter().map(|s| bounds_of(&s.ring)).collect());
    let mut others: Option<(Vec<Other>, Boxes)> = None;
    let mut near: Option<(Vec<Nearby>, Boxes)> = None;
    // Each surface's edges, by their ends: an edge another surface has backwards (two sheets of one deck side by side,
    // both counter-clockwise) has that surface before it all along, so no tread.
    let mut edges: BTreeMap<(Xz, Xz), usize> = BTreeMap::new();
    for (q, s) in own.iter().enumerate() {
        for k in 0..s.ring.len() {
            edges
                .entry((s.ring[k], s.ring[(k + 1) % s.ring.len()]))
                .or_insert(q);
        }
    }
    for (p, s) in own.iter().enumerate() {
        for k in 0..s.ring.len() {
            let (a, b) = (s.ring[k], s.ring[(k + 1) % s.ring.len()]);
            let e = [i128::from(b[0] - a[0]), i128::from(b[1] - a[1])];
            let len = (e[0] * e[0] + e[1] * e[1]).isqrt();
            if len == 0 || edges.get(&(b, a)).is_some_and(|&q| q != p) {
                continue;
            }
            let mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
            let g = on_plane(to_ground, mid, s.y)?;
            let over = g.y - Terrain::ground(t, g.x, g.z, g.y);
            if over <= STEP * 1000 || over > 2 * STEP * 1000 {
                continue;
            }
            if near.is_none() {
                let all = near_of(tree, ground, floor, to_ground, &own, among)?;
                let boxes = Boxes::of(all.iter().map(|o| bounds_of(&o.0)).collect());
                near = Some((all, boxes));
            }
            if others.is_none() {
                let all = others_of(tree, floor)?;
                let boxes = Boxes::of(all.iter().map(|o| bounds_of(&o.0)).collect());
                others = Some((all, boxes));
            }
            // On whole millimetres, as every surface is (N1).
            let ty = (s.y - over / 2) / 1000 * 1000;
            let gy = g.y - (s.y - ty);
            // Along the edge from a, and out of the surface, µm: in the thing's frame, and in the ground's (from the
            // edge's ends there) for what stands about it.
            let span = |a: Xz, e: [i128; 2]| {
                let len = (e[0] * e[0] + e[1] * e[1]).isqrt().max(1);
                move |q: Xz| {
                    let (dx, dz) = (i128::from(q[0] - a[0]), i128::from(q[1] - a[1]));
                    ((e[0] * dx + e[1] * dz) / len, (e[1] * dx - e[0] * dz) / len)
                }
            };
            let (ga, gb) = (on_plane(to_ground, a, s.y)?, on_plane(to_ground, b, s.y)?);
            let local = span(a, e);
            let on_ground = (
                [ga.x, ga.z],
                [i128::from(gb.x - ga.x), i128::from(gb.z - ga.z)],
            );
            let ground = span(on_ground.0, on_ground.1);
            let at = |u: i128, d: i128| {
                let mm = |v: i128| (v / 1000) as i64 * 1000;
                [
                    a[0] + mm((e[0] * u + e[1] * d) / len),
                    a[1] + mm((e[1] * u - e[0] * d) / len),
                ]
            };
            let depth = i128::from(TREAD_DEPTH);
            let before = |lo: i64, hi: i64, solid: bool| {
                if solid {
                    hi > ty + BODY_LOW * 1000 && lo < ty + BODY_HIGH * 1000
                } else {
                    lo < ty + BODY_HIGH * 1000
                }
            };
            // Another thing's: a box meeting a body on the tread, a floor above the tread and below a head over it
            // (a neighbour's deck; one at the tread's height or lower is walked), a doorway's landing.
            let about = |lo: i64, hi: i64, n: Near| match n {
                Near::Box => hi > gy + BODY_LOW * 1000 && lo < gy + BODY_HIGH * 1000,
                Near::Floor => lo > gy && lo < gy + BODY_HIGH * 1000,
                Near::Landing => true,
            };
            let in_front = |pts: &[Xz], f: &dyn Fn(Xz) -> (i128, i128)| {
                let mut uo = pts.iter().map(|&q| f(q));
                let (u, o) = uo.next()?;
                let (mut u0, mut u1, mut o0, mut o1) = (u, u, o, o);
                for (u, o) in uo {
                    (u0, u1, o0, o1) = (u0.min(u), u1.max(u), o0.min(o), o1.max(o));
                }
                (o1 > 0 && o0 < depth && u1 > 0 && u0 < len).then_some((u0.max(0), u1.min(len)))
            };
            // Whether anything inside the box `b` may lie before the edge from `o` along `d` (a quick look, with a
            // centimetre to spare: what lies in front is judged by its points' extent along and out of the edge, and
            // the box's extent there holds theirs).
            let may = |b: &[i64; 4], o: Xz, d: [i128; 2]| {
                let l = ((d[0] * d[0] + d[1] * d[1]) as f64).sqrt().max(1.0);
                let (ex, ez) = (d[0] as f64 / l, d[1] as f64 / l);
                let f = |v: i64| v as f64;
                let (cx, cz) = ((f(b[0]) + f(b[2])) / 2.0, (f(b[1]) + f(b[3])) / 2.0);
                let (hx, hz) = ((f(b[2]) - f(b[0])) / 2.0, (f(b[3]) - f(b[1])) / 2.0);
                let (dx, dz) = (cx - f(o[0]), cz - f(o[1]));
                let (u, v) = (ex * dx + ez * dz, ez * dx - ex * dz);
                let (ru, rv) = (ex.abs() * hx + ez.abs() * hz, ez.abs() * hx + ex.abs() * hz);
                let spare = 10_000.0;
                u + ru > -spare
                    && u - ru < len as f64 + spare
                    && v + rv > -spare
                    && v - rv < depth as f64 + spare
            };
            // The tread's corners, in the thing's frame and in the ground's.
            let tread = [at(0, 0), at(len, 0), at(len, depth), at(0, depth)];
            let tread_on_ground = tread
                .iter()
                .map(|&q| on_plane(to_ground, q, s.y).map(|g| [g.x, g.z]))
                .collect::<Result<Vec<Xz>, _>>()?;
            // Its own surface's other edges (a concave ring faces itself), and the floor's other surfaces.
            let mut faced: Vec<(i128, i128)> = Vec::new();
            let n = s.ring.len();
            for j in (0..n).filter(|&j| j != k) {
                faced.extend(in_front(&[s.ring[j], s.ring[(j + 1) % n]], &local));
            }
            own_boxes.each(&tread, |q, bb| {
                if q != p && may(bb, a, e) {
                    faced.extend(in_front(&own[q].ring, &local));
                }
            });
            if let Some((all, boxes)) = &others {
                boxes.each(&tread, |i, bb| {
                    let o = &all[i];
                    if before(o.1, o.2, o.3) && may(bb, a, e) {
                        faced.extend(in_front(&o.0, &local));
                    }
                });
            }
            if let Some((all, boxes)) = &near {
                boxes.each(&tread_on_ground, |i, bb| {
                    let o = &all[i];
                    if about(o.1, o.2, o.3) && may(bb, on_ground.0, on_ground.1) {
                        faced.extend(in_front(&o.0, &ground));
                    }
                });
            }
            faced.sort_unstable();
            let mut from = 0;
            for (lo, hi) in faced.into_iter().chain([(len, len)]) {
                if lo - from >= 10_000 {
                    out.push(Surface {
                        y: ty,
                        ring: vec![at(from, 0), at(from, depth), at(lo, depth), at(lo, 0)],
                    });
                }
                from = from.max(hi);
            }
        }
    }
    Ok(out)
}

/// Whether the world laid the floor `floor` along its thing's line (#11070, [`crate::decks`]). Such a one may lie over a
/// hollow that people walk along, so it is measured against the terrain as it is, whatever its height ([`over_terrain`]);
/// it is a floor of its own also where it lies low, and gets no treads, its planks being its steps.
fn laid_along(tree: &Tree, floor: Handle) -> bool {
    (tree.node(floor)).is_some_and(|n| n.fields().contains_key(&crate::decks::F_LAID))
}

/// How far `y` lies over the terrain `t` at (x, z), µm: over 0 off it or with none.
fn over_terrain(t: Option<&Terrain>, [x, z]: Xz, y: i64) -> i64 {
    y - t.and_then(|t| t.height_at(x, z)).unwrap_or(0)
}

/// Ground cover: the floor `floor` holds no room (no walls bound it) and every surface of it lies within [`STEP`] of
/// the ground under it, read in `frame` (the open ground's, on its terrain `t`). Its surfaces in `frame` when it is;
/// `None` when it is a floor of its own.
pub(super) fn cover_of(
    tree: &Tree,
    floor: Handle,
    frame: Handle,
    t: Option<&Terrain>,
) -> Result<Option<Vec<Surface>>, String> {
    let kids = tree.children(floor).ok_or("a node that is gone")?;
    if laid_along(tree, floor) || kids.iter().any(|&c| kind_of(tree, c) == ROOM) {
        return Ok(None);
    }
    let thing = tree
        .node(floor)
        .and_then(|n| n.parent())
        .and_then(|p| tree.handle(p))
        .ok_or("a floor")?;
    let s = surfaces_of(tree, floor, &xform_to(tree, thing, frame)?)?;
    let low = !s.is_empty() && s.iter().all(|f| above_ground(t, f).abs() <= STEP * 1000);
    Ok(low.then_some(s))
}

/// How thick what is spread over the land may be, µm: sand, turf, a bed's earth, paving. A floor that lies higher over
/// its thing's own level, or below it, is built, and is as flat as it was built.
const SPREAD: i64 = 50_000;

/// Whether the ground cover `floor`, its surfaces `s` in `frame` (the open ground's, on its terrain `t`), lies on the
/// land under it and is no top of its own (#11470): it is spread ([`SPREAD`]) over the whole outline of its thing
/// ([`F_OUTLINE`]), and the land in it is somewhere more than a [`STEP`] lower than that. The page draws it down on that
/// land, so the land is what one stands on. Not so with a water in reach of it, no more than a body's height down: there
/// it is dry over the water.
fn lies_on_land(
    tree: &Tree,
    floor: Handle,
    frame: Handle,
    t: Option<&Terrain>,
    s: &[Surface],
) -> Result<bool, String> {
    let thing = (tree.node(floor)).and_then(|n| tree.node(tree.handle(n.parent()?)?));
    let outline = thing.and_then(|n| n.fields().get(&F_OUTLINE).map(ring_mm));
    let (Some(t), Some(outline)) = (t, outline.transpose()?) else {
        return Ok(false);
    };
    let points = |ring: &[Xz]| {
        let mut p = ring.to_vec();
        p.sort_unstable();
        p
    };
    let own = surfaces_of(tree, floor, &Xform::IDENTITY)?;
    let spread = matches!(&own[..], [f]
        if (0..=SPREAD).contains(&f.y) && points(&f.ring) == points(&outline));
    if !spread || !s.iter().any(|f| t.lower(&f.ring, f.y - STEP * 1000)) {
        return Ok(false);
    }
    let mut waters = Vec::new();
    for c in tree.children(frame).ok_or("no ground")? {
        waters.extend(water_of(&tree.node(*c).ok_or("a node that is gone")?)?);
    }
    let down = 0..=BODY_HIGH * 1000;
    let shore = |f: &Surface| {
        let near = waters_near(&waters, &f.ring, 0);
        near.iter().any(|w| down.contains(&(f.y - w.level)))
    };
    Ok(!s.iter().any(shore))
}

/// #8774: the surfaces of the floors `thing` holds, in the frame of `node`: none where it does not lie on that node.
pub fn floors_held(tree: &Tree, thing: Id, node: Id) -> Vec<Surface> {
    let (Some(top), Some(frame)) = (tree.handle(thing), tree.handle(node)) else {
        return Vec::new();
    };
    let kids = tree.children(top).unwrap_or(&[]).iter();
    let mut floors = kids.filter(|c| kind_of(tree, **c) == FLOOR).peekable();
    if floors.peek().is_none() {
        return Vec::new();
    }
    let Ok(x) = xform_to(tree, top, frame) else {
        return Vec::new();
    };
    let of = floors.filter_map(|f| surfaces_of(tree, *f, &x).ok());
    of.flatten().collect()
}

/// As [`floors_held`] on the open ground `ground`, without those that lie on it as its cover ([`cover_of`]): the floors that
/// are walked as floors of their own, and are cut by what `thing` holds and nothing else.
pub(crate) fn floors_apart(tree: &Tree, thing: Id, ground: Id) -> Vec<Surface> {
    let all = floors_held(tree, thing, ground);
    let (Some(top), Some(frame)) = (tree.handle(thing), tree.handle(ground)) else {
        return Vec::new();
    };
    let Ok(x) = xform_to(tree, top, frame) else {
        return Vec::new();
    };
    let points = all.iter().flat_map(|s| &s.ring);
    let none = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    let bb = points.fold(none, |b, p| {
        [
            b[0].min(p[0]),
            b[1].min(p[1]),
            b[2].max(p[0]),
            b[3].max(p[1]),
        ]
    });
    if all.is_empty() {
        return all;
    }
    let land = Terrain::within(tree, ground, bb).ok().flatten();
    let floors = tree.children(top).unwrap_or(&[]).iter();
    let floors = floors.filter(|c| kind_of(tree, **c) == FLOOR);
    let apart =
        floors.filter(|c| !matches!(cover_of(tree, **c, frame, land.as_ref()), Ok(Some(_))));
    let of = apart.filter_map(|c| surfaces_of(tree, *c, &x).ok());
    of.flatten().collect()
}

/// Whether feet at `at` are on one of `floors`, in one frame: inside its outline, or within `room` µm of it, and within
/// a [`STEP`] of its top (what stands under a high floor is not on it).
pub fn stood_on(floors: &[Surface], at: Vec3, room: i64) -> bool {
    floors
        .iter()
        .any(|s| (s.y - at.y).abs() <= STEP * 1000 && within(&s.ring, [at.x, at.z], room))
}

/// #8774: the first of `bodies` (each a body, the node it stands on and where its feet are there) on a floor `thing`
/// holds: on the floor's own node, or, where the floor is ground cover, on the ground it lies on ([`stood_on`]).
pub fn on_floor_of(
    tree: &Tree,
    thing: Id,
    bodies: impl Iterator<Item = (Id, Id, Vec3)>,
) -> Option<Id> {
    let kids = tree.children(tree.handle(thing)?)?.iter();
    let own: Vec<Id> = kids
        .filter(|c| kind_of(tree, **c) == FLOOR)
        .filter_map(|c| Some(tree.node(*c)?.id()))
        .collect();
    if own.is_empty() {
        return None;
    }
    // Read once for each node a body stands on.
    let mut held: BTreeMap<Id, Vec<Surface>> = BTreeMap::new();
    let mut on = bodies.filter(|(_, node, at)| {
        let floors = held
            .entry(*node)
            .or_insert_with(|| floors_held(tree, thing, *node));
        own.contains(node) || stood_on(floors, *at, 0)
    });
    on.next().map(|(body, ..)| body)
}

/// Every thing in the subtree at `top` (itself included), in the frame `frame`: its boxes, and, when `footprints` is
/// given, the floors it holds as footprints, or as cover when they are ground cover. A door standing in a doorway is the link's, never an obstacle. Floors are
/// not walked into when footprints are taken (their things stand on those floors, not here).
fn things_below(
    tree: &Tree,
    top: Handle,
    frame: Handle,
    world_shapes: bool,
    s: &mut Scene,
    footprints: Option<&mut Vec<Surface>>,
) -> Result<(), String> {
    let t = s.terrain.take();
    let r = things_below_on(tree, top, frame, world_shapes, s, footprints, t.as_ref());
    s.terrain = t;
    r
}

/// [`things_below`] on the terrain `t` (the scene's own is not read).
fn things_below_on(
    tree: &Tree,
    top: Handle,
    frame: Handle,
    world_shapes: bool,
    s: &mut Scene,
    mut footprints: Option<&mut Vec<Surface>>,
    t: Option<&Terrain>,
) -> Result<(), String> {
    let mut stack = vec![top];
    while let Some(h) = stack.pop() {
        let n = tree.node(h).ok_or("a node that is gone")?;
        if carried(tree, h) {
            continue;
        }
        let k = plain(n.kind().as_str());
        if k == FLOOR
            && let Some(f) = footprints.as_deref_mut()
        {
            match cover_of(tree, h, frame, t)? {
                Some(c) if lies_on_land(tree, h, frame, t, &c)? => s.laid.extend(c),
                Some(c) => s.covers.extend(c),
                None => {
                    let thing = n.parent().and_then(|p| tree.handle(p)).ok_or("a floor")?;
                    let x = xform_to(tree, thing, frame)?;
                    let mut own = surfaces_of(tree, h, &x)?;
                    if laid_along(tree, h) {
                        // The way under it is the ground's where a body has room.
                        let low = |s: &Surface| over_terrain(t, middle(&s.ring), s.y);
                        own.retain(|s| low(s) < BODY_HIGH * 1000);
                    } else if t.is_some()
                        && let Some(y) = lowest_room(tree, thing)
                    {
                        // An upper floor is as far over the ground as the building's foot has it (#11408): a balcony in
                        // a hollow leaves the way under it open, as on level land.
                        let foot = x.point(Vec3::new(0, y, 0))?.y;
                        own.retain(|s| {
                            let [mx, mz] = middle(&s.ring);
                            let over = s.y - Terrain::ground_on(t, mx, mz, s.y, foot.min(s.y));
                            s.y - foot < BODY_HIGH * 1000 || over < BODY_HIGH * 1000
                        });
                    }
                    f.extend(own);
                    let treads = treads_of(tree, h, frame, &x, t, None)?;
                    for s in &treads {
                        f.push(moved(&x, s)?);
                    }
                    let steps = steps_of(tree, h, &treads, &x, &x, t)?;
                    s.doorways.extend(steps);
                }
            }
            continue;
        }
        if k != FLOOR && k != ROOM && k != WINDOW && k != PLACE {
            let door = n.fields().contains_key(&F_OPEN_DOOR_LINK);
            if !door {
                // A path or area thing at the root of the open ground carries world-frame geometry (N1's export).
                let shaped =
                    n.fields().contains_key(&F_OUTLINE) || n.fields().contains_key(&F_LINE);
                let x = if world_shapes && shaped && h == top {
                    Xform::IDENTITY
                } else {
                    xform_to(tree, h, frame)?
                };
                let mut tops = Vec::new();
                solids_with_tops(tree, h, &x, &mut s.solids, Some(&mut tops))?;
                s.tops.extend(box_tops(&tops, t));
            }
        }
        stack.extend(
            tree.children(h)
                .ok_or("a node that is gone")?
                .iter()
                .copied(),
        );
    }
    Ok(())
}

/// The boxes of [`Scene::of_child`], in its order, for `top`, a child of the open ground `ground`: no floor's surfaces,
/// treads or doorways are read for them.
pub(crate) fn solids_on(
    tree: &Tree,
    top: Handle,
    ground: Handle,
    out: &mut Vec<Solid>,
) -> Result<(), String> {
    if kind_of(tree, top) == PLACE {
        return Ok(());
    }
    let mut stack = vec![top];
    while let Some(h) = stack.pop() {
        let n = tree.node(h).ok_or("a node that is gone")?;
        let k = plain(n.kind().as_str());
        if carried(tree, h) || k == FLOOR {
            continue;
        }
        let f = n.fields();
        if k != ROOM && k != WINDOW && k != PLACE && !f.contains_key(&F_OPEN_DOOR_LINK) {
            // A path or area thing at the root of the open ground carries world-frame geometry (N1's export).
            let shaped = f.contains_key(&F_OUTLINE) || f.contains_key(&F_LINE);
            let x = match shaped && h == top {
                true => Xform::IDENTITY,
                false => xform_to(tree, h, ground)?,
            };
            solids_of(tree, h, &x, out)?;
        }
        let kids = tree.children(h).ok_or("a node that is gone")?;
        stack.extend(kids.iter().copied());
    }
    Ok(())
}

/// What stands on the open ground about a building's crossings (#8498), read in the ground's frame. How far each of the
/// ground's children may reach ([`may_fill`]) is read once, so that a crossing reads only what may lie by it and many
/// buildings ask of one list.
pub struct About<'a> {
    tree: &'a Tree,
    ground: Handle,
    reach: Vec<(Handle, [i64; 4])>,
}

impl<'a> About<'a> {
    pub fn of(tree: &'a Tree, ground: Handle) -> About<'a> {
        let kids = tree.children(ground).unwrap_or(&[]).iter();
        About {
            tree,
            ground,
            reach: kids.map(|&c| (c, may_fill(tree, ground, c))).collect(),
        }
    }

    /// Appends the boxes that meet `bb` (x and z, µm: least, then most) of everything on the ground but `thing` and
    /// what it holds, each where it is and as it is turned: parts seated in the same assembly, what stands on another
    /// thing's floor, walls. As a floor's scene reads its own thing's: what is carried is passed over with what it
    /// holds, and a door is its doorway's.
    pub fn boxes(&self, thing: Handle, bb: [i64; 4], out: &mut Vec<Solid>) -> Result<(), String> {
        let near = self.reach.iter().filter(|(_, r)| meets(*r, bb));
        for &(top, _) in near {
            standing(self.tree, self.ground, top, Some(thing), &mut |b| {
                if meets(bounds_of(&b.ring), bb) {
                    out.push(b);
                }
            })?;
        }
        Ok(())
    }

    /// Round each box of the nodes `ids` and what they hold, as [`About::boxes`] reads them: where a change to them may
    /// put something by a crossing or take it away. Box by box: an orchard fills its trees' places, not all between.
    /// What rests on something carried, or is not on the ground, fills nothing ([`fixed`]).
    pub fn filled(tree: &Tree, ground: Handle, ids: &[Id]) -> Result<Vec<[i64; 4]>, String> {
        let mut out = Vec::new();
        for h in ids.iter().filter_map(|&n| tree.handle(n)) {
            if h != ground && fixed(tree, ground, h) {
                standing(tree, ground, h, None, &mut |b| out.push(bounds_of(&b.ring)))?;
            }
        }
        Ok(out)
    }
}

/// Gives `each` box of `top` and what it holds, but for `thing` and what that holds ([`About::boxes`]).
fn standing(
    tree: &Tree,
    ground: Handle,
    top: Handle,
    thing: Option<Handle>,
    each: &mut dyn FnMut(Solid),
) -> Result<(), String> {
    let root = tree.node(ground).ok_or("a node that is gone")?.id();
    let mut stack = vec![top];
    while let Some(h) = stack.pop() {
        if Some(h) == thing || carried(tree, h) {
            continue;
        }
        let n = tree.node(h).ok_or("a node that is gone")?;
        let (k, f) = (plain(n.kind().as_str()), n.fields());
        let holds = f.contains_key(&F_SOLIDS) && !f.contains_key(&F_OPEN_DOOR_LINK);
        if holds && k != FLOOR && k != ROOM && k != WINDOW && k != PLACE {
            // A path or area thing at the root of the open ground carries world-frame geometry (N1's export).
            let shaped = f.contains_key(&F_OUTLINE) || f.contains_key(&F_LINE);
            let x = match shaped && n.parent() == Some(root) {
                true => Xform::IDENTITY,
                false => xform_to(tree, h, ground)?,
            };
            let mut own = Vec::new();
            solids_of(tree, h, &x, &mut own)?;
            own.into_iter().for_each(&mut *each);
        }
        stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
    }
    Ok(())
}

/// Whether node `h` stands on `ground`, and neither it nor anything that holds it is [`carried`]: what a reading down
/// from the ground comes to.
pub fn fixed(tree: &Tree, ground: Handle, h: Handle) -> bool {
    let mut at = h;
    while at != ground {
        let up = tree.node(at).and_then(|n| n.parent());
        match up.and_then(|p| tree.handle(p)) {
            Some(p) if !carried(tree, at) => at = p,
            _ => return false,
        }
    }
    true
}

/// Whether the thing with these `fields` is driven over the ground now (#4932): its [`replica::schedule::F_STEER`] says
/// where to (5) and that it goes, waits or stops (6: 0, 1 or 2). Where it was put last is not where it is. Nor is it of
/// one that goes from stop to stop, between two of them (#10182, [`replica::schedule::calls::on_its_way`]).
pub fn under_way(fields: &BTreeMap<u64, Value>) -> bool {
    let steer = fields.get(&replica::schedule::F_STEER);
    let calls = fields.get(&replica::schedule::calls::F_CALLS);
    steer.is_some_and(goes_somewhere) || calls.is_some_and(replica::schedule::calls::on_its_way)
}

/// [`under_way`], of the field itself.
pub fn goes_somewhere(steer: &Value) -> bool {
    let Value::Map(m) = steer else { return false };
    m.contains_key(&5) && matches!(m.get(&6), Some(Value::Uint(0..=2)))
}

/// Whether node `h` rides a slot its parent gives no point for (N19, #3341): a body's hands, a crew's carry. It is
/// carried, so neither it nor what it holds is fixed geometry; a part seated in a bay's slot (a point) is. Nor is a
/// floor it holds a floor to walk (racks T9): a sheet with a floor of its own is one only where it lies or is seated.
/// Nor is a thing on the ground that is [`under_way`] (#4932), until it is put down.
pub fn carried(tree: &Tree, h: Handle) -> bool {
    let Some(n) = tree.node(h) else {
        return false;
    };
    if n.slot().is_none() {
        return under_way(n.fields());
    }
    let (Some(sl), Some(p)) = (n.slot(), n.parent().and_then(|p| tree.handle(p))) else {
        return false;
    };
    slot_point(tree, p, sl).is_none()
}

/// Whether `p` lies within `r` of the ring `ring` (inside it, or within `r` of an edge), µm.
pub fn within(ring: &[Xz], p: Xz, r: i64) -> bool {
    if inside(ring, p) {
        return true;
    }
    let r2 = i128::from(r) * i128::from(r);
    (0..ring.len()).any(|k| {
        let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
        let (ex, ez) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
        let (px, pz) = (i128::from(p[0] - a[0]), i128::from(p[1] - a[1]));
        let len2 = ex * ex + ez * ez;
        let t = if len2 == 0 {
            0
        } else {
            (px * ex + pz * ez).clamp(0, len2)
        };
        // The nearest point on the edge, as a fraction t / len2 of it.
        let (dx, dz) = if len2 == 0 {
            (px, pz)
        } else {
            (px - ex * t / len2, pz - ez * t / len2)
        };
        dx * dx + dz * dz <= r2
    })
}

/// The room a body takes where it stands (#8145): what every question "is anyone in the way there?" is asked with, a
/// put's, a build's and a seating's alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    /// Its size class's, mm.
    pub radius: i64,
    /// How far over the ground something must be to be over its head, mm: its own height and what it floats at, as the
    /// walkers' headroom has it, and never less than [`BODY_HIGH`], which their ground is cut to for everybody.
    pub high: i64,
}

impl Room {
    pub fn of(build: &replica::kinds::sizes::Build) -> Room {
        Room {
            radius: build.size.radius_mm(),
            high: (build.height_mm + build.hover_mm).max(BODY_HIGH),
        }
    }

    /// Whether a box from `y0` to `y1` is at the height of this body with its feet at `feet`, µm.
    pub fn at_height(self, feet: i64, [y0, y1]: [i64; 2]) -> bool {
        y1 > feet + BODY_LOW * 1000 && y0 < feet + self.high * 1000
    }
}

/// A body of this radius, mm, no taller than [`BODY_HIGH`].
impl From<i64> for Room {
    fn from(radius: i64) -> Room {
        Room {
            radius,
            high: BODY_HIGH,
        }
    }
}

/// The first body standing where `part` would be with the pose `place`, `turn` in the frame `to` (N19, #3341): a
/// node `body` says is one (by its kind), whose centre, read in the frame of `ground`, lies within `radius` mm of a
/// box of the part whose height span meets the body's ([`BODY_LOW`] to [`BODY_HIGH`] above its feet: a floating body's
/// are on the ground it floats over, as the walkers' map and [`cut_at`] have it, #8145). The seating
/// refuses such a seat before the lift (`site.occupied`), as G2 refuses an edit that would bury a Soul.
#[allow(clippy::too_many_arguments)]
pub fn stands_in(
    tree: &Tree,
    ground: Id,
    part: Id,
    to: Frame,
    place: Vec3,
    turn: Quat,
    radius: i64,
    body: &dyn Fn(&str) -> bool,
) -> Result<Option<Id>, String> {
    let room = |_: Id| Room::from(radius);
    stands_in_but(tree, ground, part, to, place, turn, &room, body, &[])
}

/// [`stands_in`], leaving out the bodies `but` (#5067: a crew's carriers who walk beside its part as it is set in
/// will not stand where they stand now when it is seated; the seating is checked again, with them, when its track
/// ends), each body judged with its own `room` (#7566, as the walkers' map cuts round its size class; #8145, to its
/// own head).
#[allow(clippy::too_many_arguments)]
pub fn stands_in_but(
    tree: &Tree,
    ground: Id,
    part: Id,
    to: Frame,
    place: Vec3,
    turn: Quat,
    room: &dyn Fn(Id) -> Room,
    body: &dyn Fn(&str) -> bool,
    but: &[Id],
) -> Result<Option<Id>, String> {
    let g = tree.handle(ground).ok_or("no such ground")?;
    let boxes = site_boxes(tree, g, part, to, place, turn)?;
    let mut stack = vec![g];
    while let Some(h) = stack.pop() {
        let n = tree.node(h).ok_or("a node that is gone")?;
        stack.extend(
            tree.children(h)
                .ok_or("a node that is gone")?
                .iter()
                .copied(),
        );
        if h == g || !body(n.kind().as_str()) || but.contains(&n.id()) {
            continue;
        }
        let Ok(w) = xform_to(tree, h, g) else {
            continue;
        };
        let above = match n.place().map(|p| p.support) {
            Some(Support::Surface { height, .. }) => height,
            _ => 0,
        };
        let Some(y) = w.pos.y.checked_sub(above) else {
            continue;
        };
        if body_in(&boxes, Vec3 { y, ..w.pos }, room(n.id())) {
            return Ok(Some(n.id()));
        }
    }
    Ok(None)
}

/// Whether a body whose feet are at `at` (in the frame of `ground`) would stand where `part` would be with the pose
/// `place`, `turn` in the frame `to`, as [`stands_in`] judges one that stands there now (#5528: where a crew's own
/// carrier would stand when its part is seated).
#[allow(clippy::too_many_arguments)]
pub fn stands_in_at(
    tree: &Tree,
    ground: Id,
    part: Id,
    to: Frame,
    place: Vec3,
    turn: Quat,
    radius: i64,
    at: Vec3,
) -> Result<bool, String> {
    let g = tree.handle(ground).ok_or("no such ground")?;
    let boxes = site_boxes(tree, g, part, to, place, turn)?;
    Ok(body_in(&boxes, at, radius.into()))
}

/// [`stands_in_at`] as the walkers' ground is cut round the part (#5547, [`super::cut_round`]): whether a body that
/// takes `room` (a radius in mm alone: one no taller than [`BODY_HIGH`]) with its feet at `at` would be left off the
/// ground, or with the part too low over its head, once `part` stands with the pose `place`, `turn` in the frame `to`.
#[allow(clippy::too_many_arguments)]
pub fn cut_at(
    tree: &Tree,
    ground: Id,
    part: Id,
    to: Frame,
    place: Vec3,
    turn: Quat,
    room: impl Into<Room>,
    at: Vec3,
) -> Result<bool, String> {
    let room = room.into();
    let g = tree.handle(ground).ok_or("no such ground")?;
    let boxes = site_boxes(tree, g, part, to, place, turn)?;
    Ok(boxes.iter().any(|s| {
        room.at_height(at.y, [s.y0, s.y1]) && super::cut_round(&s.ring, [at.x, at.z], room.radius)
    }))
}

/// The boxes of `part` with the pose `place`, `turn` in the frame `to`, in the frame of the ground `g`.
pub fn site_boxes(
    tree: &Tree,
    g: Handle,
    part: Id,
    to: Frame,
    place: Vec3,
    turn: Quat,
) -> Result<Vec<Solid>, String> {
    let th = tree.handle(to.node).ok_or("no such frame")?;
    let ph = tree.handle(part).ok_or("no such part")?;
    let at = match to.slot {
        Some(sl) => slot_point(tree, th, sl).ok_or("a slot its parent does not have")?,
        None => Vec3::ZERO,
    };
    let x = xform_to(tree, th, g)?.then(Xform {
        pos: at.plus(place).map_err(|e| format!("{e:?}"))?,
        rot: turn,
    })?;
    let mut boxes = Vec::new();
    solids_of(tree, ph, &x, &mut boxes)?;
    Ok(boxes)
}

/// Whether a body that takes `room` with its feet at `p` meets one of `boxes`: its centre within its radius of a box
/// at its height ([`Room::at_height`]).
fn body_in(boxes: &[Solid], p: Vec3, room: Room) -> bool {
    boxes.iter().any(|s| {
        room.at_height(p.y, [s.y0, s.y1]) && within(&s.ring, [p.x, p.z], room.radius * 1000)
    })
}

/// The doorway rows (N1's `F_DOORWAYS`, at each link's owning end) of every doorway link at `ends`, in `frame`.
fn doorways_at(tree: &Tree, ends: &[Handle], frame: Handle, s: &mut Scene) -> Result<(), String> {
    for &e in ends {
        for entry in tree.links_of(e).ok_or("a node that is gone")? {
            if tree.ty(entry).as_str() != DOORWAY {
                continue;
            }
            let (_, [owner, _], ..) = tree.link(entry.link).ok_or("a link that is gone")?;
            let oh = tree.handle(owner).ok_or("a doorway's owner")?;
            let on = tree.node(oh).ok_or("a doorway's owner")?;
            // A doorway's row is in its thing's frame; its height is the room's floor.
            let (thing, room_y, over_foot) = if plain(on.kind().as_str()) == ROOM {
                let floor = on.parent().and_then(|p| tree.handle(p)).ok_or("a room")?;
                let thing = tree
                    .node(floor)
                    .and_then(|f| f.parent())
                    .and_then(|p| tree.handle(p))
                    .ok_or("a floor")?;
                let y = on.place().map_or(0, |p| p.position.y);
                // Asked of an upper floor's doorways alone: a lower one is as near the ground as its building's foot.
                let upper = (y >= BODY_HIGH * 1000).then(|| lowest_room(tree, thing));
                (thing, y, y - upper.flatten().unwrap_or(y))
            } else {
                (oh, 0, 0)
            };
            let x = xform_to(tree, thing, frame)?;
            let rows = on.fields().get(&F_DOORWAYS).map(row).unwrap_or(&[]);
            let Some(r) = rows
                .iter()
                .find(|r| row(r).first() == Some(&entry.link.to_value()))
            else {
                return Err(format!(
                    "doorway {} has no row at its owner",
                    replica::world_model::show(entry.link)
                ));
            };
            let r = row(r);
            let n = |k: usize| r.get(k).and_then(int).ok_or("a doorway row");
            let m = |k: usize| r.get(k).and_then(um).ok_or("a doorway row");
            let (ax, az, yaw_mdeg, width) = (m(2)?, m(3)?, n(4)?, m(5)?);
            let d = Xform {
                pos: Vec3::new(ax, room_y, az),
                rot: yaw(yaw_mdeg)?,
            };
            let w = x.then(d)?;
            let at = on_plane(&w, [0, 0], 0)?;
            let al = w
                .rot
                .rotate(Vec3::new(1_000_000, 0, 0))
                .map_err(|e| format!("{e:?}"))?;
            let ac = w
                .rot
                .rotate(Vec3::new(0, 0, 1_000_000))
                .map_err(|e| format!("{e:?}"))?;
            if s.doorways.iter().any(|d| d.link == entry.link) {
                continue;
            }
            s.doorways.push(Doorway {
                link: entry.link,
                at: [at.x, at.z],
                along: [al.x, al.z],
                across: [ac.x, ac.z],
                width,
                y: at.y,
                foot: at.y - over_foot,
                step: false,
            });
        }
    }
    Ok(())
}

/// A step's link: derived, never minted, so that the floor's scene and the open ground's name the same step. Its
/// scope is the first 16 bytes of the SHA-256 of a label and the floor's id; its counter is the edge's number.
pub fn step_id(floor: Id, edge: u64) -> Id {
    let mut input = b"souls:step\0".to_vec();
    input.extend_from_slice(&floor.scope().0);
    input.extend_from_slice(&floor.counter().to_be_bytes());
    let h = sha256(&input);
    let mut scope = [0u8; 16];
    scope.copy_from_slice(&h[..16]);
    Id::new(Scope(scope), edge).expect("an edge's number is below 2^53")
}

/// Whether `p` lies inside the ring `r` (µm, crossing count, exact on integers).
fn inside(r: &[Xz], p: Xz) -> bool {
    let mut c = false;
    for k in 0..r.len() {
        let (a, b) = (r[k], r[(k + 1) % r.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let lhs = i128::from(p[0] - a[0]) * i128::from(b[1] - a[1]);
            let rhs = i128::from(b[0] - a[0]) * i128::from(p[1] - a[1]);
            if (b[1] > a[1] && lhs < rhs) || (b[1] < a[1] && lhs > rhs) {
                c = !c;
            }
        }
    }
    c
}

/// How far a cover's top reaches past its outline ([`Terrain::with_tops`]), µm. What a body walks on is cut in whole
/// millimetres, so along a side that runs at an angle it can stand up to 0.7 mm outside the outline: at a quay's edge it
/// was read as standing on the sea floor (#11287).
const RIM: i64 = 2_000;

/// The ring `r` with every side `by` µm farther out, its corners where the sides then meet, but no farther than twice
/// that from where they were (a sharp one).
fn widened(r: &[Xz], by: i64) -> Vec<Xz> {
    const ONE: i128 = 1 << 20;
    let n = r.len();
    let turn: i128 = (0..n)
        .map(|k| (r[k], r[(k + 1) % n]))
        .map(|(a, b)| {
            let (a, b) = (a.map(i128::from), b.map(i128::from));
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    // The way out of the side from `a` to `b`, `ONE` long.
    let out = |a: Xz, b: Xz| {
        let d = [0, 1].map(|k| i128::from(b[k]) - i128::from(a[k]));
        let len = (d[0] * d[0] + d[1] * d[1]).isqrt().max(1);
        [d[1], -d[0]].map(|v| v * turn.signum() * ONE / len)
    };
    (0..n)
        .map(|k| {
            let at = r[k];
            let before = (1..n).map(|i| r[(k + n - i) % n]).find(|p| *p != at);
            let after = (1..n).map(|i| r[(k + i) % n]).find(|p| *p != at);
            let (Some(a), Some(b)) = (before, after) else {
                return at;
            };
            let (u, v) = (out(a, at), out(at, b));
            let meet = (ONE + (u[0] * v[0] + u[1] * v[1]) / ONE).max(ONE / 2);
            [0, 1].map(|i| {
                let off = i128::from(by) * (u[i] + v[i]) / meet;
                at[i] + i64::try_from(off).unwrap_or(0)
            })
        })
        .collect()
}

/// Whether `p` lies inside the ring `r` or anywhere on its edge. [`inside`] alone counts a square's edges at its least
/// x and z in and those at its greatest out.
fn holds(r: &[Xz], p: Xz) -> bool {
    let on = |k: usize| {
        let (a, b) = (r[k], r[(k + 1) % r.len()]);
        let within = |i: usize| a[i].min(b[i]) <= p[i] && p[i] <= a[i].max(b[i]);
        within(0)
            && within(1)
            && i128::from(p[0] - a[0]) * i128::from(b[1] - a[1])
                == i128::from(b[0] - a[0]) * i128::from(p[1] - a[1])
    };
    inside(r, p) || (0..r.len()).any(on)
}

/// The steps off the floor `floor` of a thing standing on the open ground: each edge of the outline of its surfaces
/// (their union, in the thing's frame) where the surface it bounds lies within [`STEP`] of the open ground's height
/// there (`to_ground` moves the thing's frame into the ground's; the ground's height is its terrain's, `t`, or 0): a
/// porch's front, an arcade's open side. Each is a doorway of no depth on the edge, moved into the scene's frame by
/// `x`; N3 cuts its passage as a doorway's, less the boxes, so a wall or a rail along an edge leaves nothing to cross.
/// The floor's treads (`treads`, [`treads_of`], in the thing's frame) are surfaces of it here.
fn steps_of(
    tree: &Tree,
    floor: Handle,
    treads: &[Surface],
    x: &Xform,
    to_ground: &Xform,
    t: Option<&Terrain>,
) -> Result<Vec<Doorway>, String> {
    let id = tree.node(floor).ok_or("a node that is gone")?.id();
    let laid = laid_along(tree, floor);
    let mut own = surfaces_of(tree, floor, &Xform::IDENTITY)?;
    own.extend(treads.iter().cloned());
    // The surfaces are whole millimetres (N1), so the grid holds them exactly.
    let grid = |p: &Xz| P::new((p[0] / 1000) as i32, (p[1] / 1000) as i32);
    let rings: Vec<Vec<P>> = own
        .iter()
        .map(|s| ccw(s.ring.iter().map(grid).collect()))
        .collect();
    let mut out = Vec::new();
    let mut edge = 0u64;
    for c in op(&rings, &[], OverlayRule::Union).iter().flatten() {
        for k in 0..c.len() {
            let (a, b) = (c[k], c[(k + 1) % c.len()]);
            let n = edge;
            edge += 1;
            let (ex, ez) = (i64::from(b.x - a.x), i64::from(b.y - a.y));
            let len = (ex * ex + ez * ez).isqrt();
            if len == 0 {
                continue;
            }
            let mid = [
                (i64::from(a.x) + i64::from(b.x)) * 500,
                (i64::from(a.y) + i64::from(b.y)) * 500,
            ];
            // The floor lies on the edge's left (outer rings counter-clockwise, holes clockwise): its surface is the
            // highest holding the point 2 mm that way.
            let into = [mid[0] - ez * 2000 / len, mid[1] + ex * 2000 / len];
            let Some(y) = own
                .iter()
                .filter(|s| inside(&s.ring, into))
                .map(|s| s.y)
                .max()
            else {
                continue;
            };
            let g = on_plane(to_ground, mid, y)?;
            let over = match laid {
                true => over_terrain(t, [g.x, g.z], g.y),
                false => g.y - Terrain::ground(t, g.x, g.z, g.y),
            };
            if over.abs() > STEP * 1000 {
                continue;
            }
            let at = on_plane(x, mid, y)?;
            let turn = |v: [i64; 2]| {
                x.rot
                    .rotate(Vec3::new(v[0], 0, v[1]))
                    .map(|r| [r.x, r.z])
                    .map_err(|e| format!("{e:?}"))
            };
            out.push(Doorway {
                link: step_id(id, n),
                at: [at.x, at.z],
                along: turn([ex * 1_000_000 / len, ez * 1_000_000 / len])?,
                across: turn([ez * 1_000_000 / len, -ex * 1_000_000 / len])?,
                width: len * 1000,
                y: at.y,
                foot: at.y,
                step: true,
            });
        }
    }
    Ok(out)
}

/// Where a seam's step's link counters start ([`seam_steps`]), above any inner step's.
const SEAMS: u64 = 1 << 41;

/// The steps across a floor's seams ([`Scene::seams`]): a doorway of no depth on each, at its height, whose link
/// [`crate::links::floor_joins`] carries onto the other thing's floor beside it, as an outline step's onto a floor it
/// lies over (racks T9: two deck sheets side by side are walked as one floor).
fn seam_steps(floor: Id, seams: &[(i64, [Xz; 2])]) -> Vec<Doorway> {
    let mut out = Vec::new();
    for (k, (y, [a, b])) in seams.iter().enumerate() {
        let (ex, ez) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
        let len = (ex * ex + ez * ez).isqrt();
        if len < 10_000 {
            continue;
        }
        let unit = |v: i128| (v * 1_000_000 / len) as i64;
        out.push(Doorway {
            link: step_id(floor, SEAMS + k as u64),
            at: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2],
            along: [unit(ex), unit(ez)],
            across: [unit(ez), -unit(ex)],
            width: len as i64,
            y: *y,
            foot: *y,
            step: true,
        });
    }
    out
}

/// Where an inner step's link counters start ([`inner_steps_of`]), above any outline edge's number.
const INNER: u64 = 1 << 40;

/// The steps inside a floor: where two of its surfaces share a stretch of edge (within 2 mm of one line, at least
/// 10 mm long) and lie apart in height by no more than [`STEP`], what a body steps over (a bridge's deck, its quads
/// each 100 to 145 mm above the last). Each is a doorway of no depth on that stretch, at the height between the two,
/// whose link joins the floor to itself (N4 reads both its ends on the floor's patch). Its link is derived as a step
/// off the floor's outline is ([`step_id`]), counted from [`INNER`]. Surfaces of one height are one surface already;
/// surfaces further apart are joined only by a stair.
fn inner_steps_of(floor: Id, own: &[Surface]) -> Vec<Doorway> {
    let mut out = Vec::new();
    let mut k = INNER;
    for (i, s) in own.iter().enumerate() {
        for t in &own[i + 1..] {
            let dy = (s.y - t.y).abs();
            if dy == 0 || dy > STEP * 1000 {
                continue;
            }
            for e in 0..s.ring.len() {
                let (a, b) = (s.ring[e], s.ring[(e + 1) % s.ring.len()]);
                let (ex, ez) = (i128::from(b[0] - a[0]), i128::from(b[1] - a[1]));
                let len = (ex * ex + ez * ez).isqrt();
                if len == 0 {
                    continue;
                }
                for f in 0..t.ring.len() {
                    let (c, d) = (t.ring[f], t.ring[(f + 1) % t.ring.len()]);
                    // Off the line through a and b, and along it from a, µm.
                    let off =
                        |p: Xz| (ex * i128::from(p[1] - a[1]) - ez * i128::from(p[0] - a[0])) / len;
                    let on =
                        |p: Xz| (ex * i128::from(p[0] - a[0]) + ez * i128::from(p[1] - a[1])) / len;
                    if off(c).abs() > 2_000 || off(d).abs() > 2_000 {
                        continue;
                    }
                    let (lo, hi) = (on(c).min(on(d)).max(0), on(c).max(on(d)).min(len));
                    if hi - lo < 10_000 {
                        continue;
                    }
                    let at = |u: i128| [a[0] + (ex * u / len) as i64, a[1] + (ez * u / len) as i64];
                    let unit = |v: i128| (v * 1_000_000 / len) as i64;
                    out.push(Doorway {
                        link: step_id(floor, k),
                        at: at((lo + hi) / 2),
                        along: [unit(ex), unit(ez)],
                        across: [unit(ez), -unit(ex)],
                        width: (hi - lo) as i64,
                        y: (s.y + t.y) / 2,
                        foot: (s.y + t.y) / 2,
                        step: true,
                    });
                    k += 1;
                }
            }
        }
    }
    out
}

impl Scene {
    /// The part of the open ground's scene (at `ground`, on its terrain `t`) that its child `c` gives: a named place's
    /// water or outline, or everything standing in the subtree at `c`. [`Scene::of`] is these parts in the children's
    /// order, then the ground's own doorways ([`Scene::ground_doorways`]); G3b (#3449) reads again only the parts of
    /// the children a change touches (`crate::ground::open`).
    pub fn of_child(
        tree: &Tree,
        ground: Handle,
        c: Handle,
        t: Option<&Terrain>,
    ) -> Result<Scene, String> {
        let mut s = Scene {
            open: true,
            ..Scene::default()
        };
        let n = tree.node(c).ok_or("a node that is gone")?;
        if plain(n.kind().as_str()) == PLACE {
            if let Some(w) = water_of(&n)? {
                s.waters.push(w);
            } else if let Some(r) = n.fields().get(&F_OUTLINE) {
                s.areas.push(ring_mm(r)?);
            }
            return Ok(s);
        }
        let mut footprints = Vec::new();
        things_below_on(tree, c, ground, true, &mut s, Some(&mut footprints), t)?;
        s.footprints = footprints;
        Ok(s)
    }

    /// The open ground's own doorways (its gates' rows), as [`Scene::of`] reads them last.
    pub fn ground_doorways(tree: &Tree, ground: Handle) -> Result<Vec<Doorway>, String> {
        let mut s = Scene::default();
        doorways_at(tree, &[ground], ground, &mut s)?;
        Ok(s.doorways)
    }

    /// Appends `part`'s geometry to this scene's, each list after its own (the terrain is kept).
    pub fn add(&mut self, part: Scene) {
        self.surfaces.extend(part.surfaces);
        self.solids.extend(part.solids);
        self.footprints.extend(part.footprints);
        self.covers.extend(part.covers);
        self.laid.extend(part.laid);
        self.tops.extend(part.tops);
        self.doorways.extend(part.doorways);
        self.waters.extend(part.waters);
        self.areas.extend(part.areas);
    }
    /// The ground of node `id`: a floor (its surfaces, everything its building holds, its doorways) or the open ground
    /// (everything on it, the footprints of its buildings, its ground cover, its doorways, its waters). Anything else
    /// has no ground, and nor has a floor that is ground cover on the open ground (`ground-cover`): it is walked as the
    /// open ground, so a body on it stays on the open ground and crossing its edge is no transfer.
    pub fn of(tree: &Tree, id: Id) -> Result<Scene, String> {
        Scene::of_among(tree, id, None)
    }

    /// [`Scene::of`] with every child of the open ground looked at for what stands about a floor's treads, however far
    /// it is: what [`may_fill`] leaves out must change nothing (#9440). For the tests; the engine never calls it.
    pub fn of_looking_everywhere(tree: &Tree, id: Id) -> Result<Scene, String> {
        let mut top = tree.handle(id);
        while let Some(n) = top.and_then(|h| tree.node(h)) {
            if plain(n.kind().as_str()) == GROUND {
                break;
            }
            top = n.parent().and_then(|p| tree.handle(p));
        }
        let every = top.and_then(|h| tree.children(h)).unwrap_or_default();
        Scene::of_among(tree, id, Some(&|_| every.to_vec()))
    }

    /// [`Scene::of`] for a reader that keeps how far each of the open ground's children reaches.
    pub(crate) fn of_among(tree: &Tree, id: Id, among: Among) -> Result<Scene, String> {
        let h = tree.handle(id).ok_or("no such node")?;
        let mut s = Scene::default();
        match kind_of(tree, h).as_str() {
            FLOOR => {
                let n = tree.node(h).ok_or("no such node")?;
                let p = n.place().ok_or("a floor with no place")?;
                if p.position != Vec3::ZERO || p.orientation != Quat::IDENTITY {
                    return Err("a floor not at its building's origin".into());
                }
                let thing = n.parent().and_then(|p| tree.handle(p)).ok_or("a floor")?;
                // The open ground the thing stands on, when no floor lies between (as the ground takes footprints).
                let mut on_ground = None;
                let mut up = Some(thing);
                while let Some(a) = up {
                    match kind_of(tree, a).as_str() {
                        GROUND => {
                            // The terrain under the floor's surfaces, read in the ground's frame.
                            let w = surfaces_of(tree, h, &xform_to(tree, thing, a)?)?;
                            let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
                            for p in w.iter().flat_map(|s| &s.ring) {
                                bb = [
                                    bb[0].min(p[0]),
                                    bb[1].min(p[1]),
                                    bb[2].max(p[0]),
                                    bb[3].max(p[1]),
                                ];
                            }
                            let g = tree.node(a).ok_or("the ground")?.id();
                            // And under its treads, a tread's depth beyond (#5906).
                            let d = 2 * TREAD_DEPTH;
                            let bb = [bb[0] - d, bb[1] - d, bb[2] + d, bb[3] + d];
                            s.terrain = Terrain::within(tree, g, bb)?;
                            if cover_of(tree, h, a, s.terrain.as_ref())?.is_some() {
                                return Err("ground-cover: walked as the open ground".into());
                            }
                            on_ground = Some(a);
                            break;
                        }
                        FLOOR => break,
                        _ => {}
                    }
                    up = tree
                        .node(a)
                        .and_then(|x| x.parent())
                        .and_then(|p| tree.handle(p));
                }
                s.surfaces = surfaces_of(tree, h, &Xform::IDENTITY)?;
                if s.surfaces.is_empty() {
                    return Err("a floor with no surfaces".into());
                }
                let mut treads = Vec::new();
                if let Some(g) = on_ground {
                    let to_ground = xform_to(tree, thing, g)?;
                    treads = treads_of(tree, h, g, &to_ground, s.terrain.as_ref(), among)?;
                    s.surfaces.extend(treads.iter().cloned());
                }
                s.seams = seams_of(tree, h);
                s.doorways.extend(seam_steps(id, &s.seams));
                things_below(tree, thing, thing, false, &mut s, None)?;
                let mut ends = vec![h];
                ends.extend(tree.children(h).ok_or("a floor")?.iter().copied());
                doorways_at(tree, &ends, thing, &mut s)?;
                s.doorways.extend(inner_steps_of(id, &s.surfaces));
                if let Some(g) = on_ground {
                    let to_ground = xform_to(tree, thing, g)?;
                    let steps = steps_of(
                        tree,
                        h,
                        &treads,
                        &Xform::IDENTITY,
                        &to_ground,
                        s.terrain.as_ref(),
                    )?;
                    s.doorways.extend(steps);
                }
            }
            GROUND => {
                s.open = true;
                s.terrain = Terrain::of(tree, id)?;
                for &c in tree.children(h).ok_or("the ground")? {
                    let part = Scene::of_child(tree, h, c, s.terrain.as_ref())?;
                    s.add(part);
                }
                // The terrain's tiles widen the squares cut, as a named place does (#5582): its far edges are not on
                // it, so a tile edge on a square's edge adds no square past it (1 mm, the unit the ground is cut in).
                if let Some([x0, z0, x1, z1]) = Terrain::extent(tree, id)? {
                    let (x1, z1) = (x1 - 1_000, z1 - 1_000);
                    s.areas.push(vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]]);
                }
                doorways_at(tree, &[h], h, &mut s)?;
            }
            k => return Err(format!("{k} has no ground of its own")),
        }
        Ok(s)
    }
}

#[cfg(test)]
mod legs {
    //! A leg over the open ground is judged by the cells, tiles and tops it meets ([`Terrain::level_chord`]): the same
    //! answer for every leg as when each cell of the box round the whole leg, each tile and each top was asked.
    use super::*;

    /// Whether a top with this ring and these bounds covers the point `at` of the leg between two ends.
    type Covers = fn(&[Xz], &[i64; 4], [[i128; 2]; 2], ChordAt) -> Result<bool, ()>;

    /// As it was asked before: by the point itself, an error where a product of its numbers does not fit.
    fn covers_if_it_fits(
        ring: &[Xz],
        bounds: &[i64; 4],
        [from, to]: [[i128; 2]; 2],
        at: ChordAt,
    ) -> Result<bool, ()> {
        let p = chord_point(from, to, at)?;
        if !chord_within(bounds, p, at.1)? {
            return Ok(false);
        }
        let mut inside = false;
        for k in 0..ring.len() {
            let scale = |v: i64| i128::from(v).checked_mul(at.1).ok_or(());
            let a = [scale(ring[k][0])?, scale(ring[k][1])?];
            let b = [
                scale(ring[(k + 1) % ring.len()][0])?,
                scale(ring[(k + 1) % ring.len()][1])?,
            ];
            let within = |k: usize| a[k].min(b[k]) <= p[k] && p[k] <= a[k].max(b[k]);
            if within(0) && within(1) && chord_side(a, b, p)? == 0 {
                return Ok(true);
            }
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let side = chord_side(a, b, p)?;
                if (b[1] > a[1] && side > 0) || (b[1] < a[1] && side < 0) {
                    inside = !inside;
                }
            }
        }
        Ok(inside)
    }

    /// `a` times `b` against `c` times `d`, each multiplied out to 256 bits.
    fn compare([a, b]: [i128; 2], [c, d]: [i128; 2]) -> std::cmp::Ordering {
        let product = |a: i128, b: i128| {
            let half = |v: i128| {
                let v = v.unsigned_abs();
                (v >> 64, v & u128::from(u64::MAX))
            };
            let ((a1, a0), (b1, b0)) = (half(a), half(b));
            let (mid, carry) = (a1 * b0).overflowing_add(a0 * b1);
            let (low, more) = (a0 * b0).overflowing_add(mid << 64);
            let high = a1 * b1 + (mid >> 64) + (u128::from(carry) << 64) + u128::from(more);
            (a.signum() * b.signum(), (high, low))
        };
        let ((s, x), (t, y)) = (product(a, b), product(c, d));
        s.cmp(&t).then(if s < 0 { y.cmp(&x) } else { x.cmp(&y) })
    }

    /// The same with room for every number: never an error.
    fn covers_exactly(
        ring: &[Xz],
        bounds: &[i64; 4],
        [from, to]: [[i128; 2]; 2],
        at: ChordAt,
    ) -> Result<bool, ()> {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let way = [to[0] - from[0], to[1] - from[1]];
        // The point against `v` along an axis.
        let to_line = |k: usize, v: i64| compare([way[k], at.0], [i128::from(v) - from[k], at.1]);
        if (0..2).any(|k| to_line(k, bounds[k]) == Less || to_line(k, bounds[k + 2]) == Greater) {
            return Ok(false);
        }
        let mut inside = false;
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let away = |k: usize| {
                let (a, b) = (to_line(k, a[k]), to_line(k, b[k]));
                a == b && a != Equal
            };
            if away(1) {
                continue;
            }
            let e = [0, 1].map(|k| i128::from(b[k]) - i128::from(a[k]));
            let begin = e[0] * (from[1] - i128::from(a[1])) - e[1] * (from[0] - i128::from(a[0]));
            let turn = e[0] * way[1] - e[1] * way[0];
            let side = compare([begin, at.1], [-turn, at.0]);
            if side == Equal && !away(0) {
                return Ok(true);
            }
            let up = to_line(1, b[1]) == Less;
            if (to_line(1, a[1]) == Less) != up {
                inside ^= side == if up { Greater } else { Less };
            }
        }
        Ok(inside)
    }

    /// The exact middle of two places along a leg.
    fn middle(a: ChordAt, b: ChordAt) -> Result<ChordAt, ()> {
        let product = |a: i128, b: i128| a.checked_mul(b).ok_or(());
        let sum = product(a.0, b.1)?.checked_add(product(b.0, a.1)?);
        ChordAt::new(sum.ok_or(())?, product(product(a.1, b.1)?, 2)?)
    }

    /// The certificate as it was, kept to compare with: every cell of the box round the whole leg, for each triangle, cut
    /// by the whole line of each edge. Of the tops only those at most `most` over the terrain are asked.
    fn every_cell(
        land: &Terrain,
        [from, to]: [[i128; 2]; 2],
        tri: &[[i128; 2]; 3],
        y: i64,
        (covers, most): (Covers, i64),
    ) -> Result<bool, ()> {
        use std::cmp::Ordering::{Greater, Less};
        let mut span = [ChordAt(0, 1), ChordAt(1, 1)];
        for k in 0..3 {
            if !chord_clip(
                &mut span,
                chord_side(tri[k], tri[(k + 1) % 3], from)?,
                chord_side(tri[k], tri[(k + 1) % 3], to)?,
            )? {
                return Ok(false);
            }
        }
        let mut covered = Vec::new();
        for (&(tx, tz), tile) in &land.tiles {
            let size = land
                .side
                .checked_div(tile.n as i64)
                .filter(|s| *s > 0)
                .ok_or(())?;
            let origin = [
                i128::from(tx)
                    .checked_mul(i128::from(land.side))
                    .ok_or(())?,
                i128::from(tz)
                    .checked_mul(i128::from(land.side))
                    .ok_or(())?,
            ];
            let bounds = |k: usize| -> Option<(usize, usize)> {
                let lo = from[k].min(to[k]) - origin[k];
                let hi = from[k].max(to[k]) - origin[k];
                if hi < 0 || lo > i128::from(land.side) {
                    return None;
                }
                // Include the cell before an exact boundary: touching cells are certified too.
                let first = ((lo - 1).div_euclid(i128::from(size)))
                    .max(0)
                    .min(tile.n as i128 - 1) as usize;
                let last = hi
                    .div_euclid(i128::from(size))
                    .max(0)
                    .min(tile.n as i128 - 1) as usize;
                Some((first, last))
            };
            let (Some((i0, i1)), Some((j0, j1))) = (bounds(0), bounds(1)) else {
                continue;
            };
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let lo = [
                        origin[0] + i as i128 * i128::from(size),
                        origin[1] + j as i128 * i128::from(size),
                    ];
                    // Like at(), retain integer spacing and let the last cell reach
                    // the tile edge. Equal corners certify its extrapolated strip too.
                    let hi = [
                        if i + 1 == tile.n {
                            origin[0] + i128::from(land.side)
                        } else {
                            lo[0] + i128::from(size)
                        },
                        if j + 1 == tile.n {
                            origin[1] + i128::from(land.side)
                        } else {
                            lo[1] + i128::from(size)
                        },
                    ];
                    let mut cell = span;
                    let mut meets = true;
                    for k in 0..2 {
                        meets &= chord_clip(
                            &mut cell,
                            from[k].checked_sub(lo[k]).ok_or(())?,
                            to[k].checked_sub(lo[k]).ok_or(())?,
                        )?;
                        meets &= chord_clip(
                            &mut cell,
                            hi[k].checked_sub(from[k]).ok_or(())?,
                            hi[k].checked_sub(to[k]).ok_or(())?,
                        )?;
                    }
                    if !meets {
                        continue;
                    }
                    let base = tile.height(i, j);
                    if [
                        tile.height(i + 1, j),
                        tile.height(i, j + 1),
                        tile.height(i + 1, j + 1),
                    ]
                    .iter()
                    .any(|h| *h != base)
                    {
                        return Ok(false);
                    }
                    let mut cuts = vec![cell[0], cell[1]];
                    for (ring, top, _) in &land.tops.list {
                        if *top <= base || *top - base > most {
                            continue;
                        }
                        for k in 0..ring.len() {
                            let a = ring[k].map(i128::from);
                            let b = ring[(k + 1) % ring.len()].map(i128::from);
                            let f = chord_side(a, b, from)?;
                            let t = chord_side(a, b, to)?;
                            if f == t {
                                continue;
                            }
                            let at = ChordAt::new(f, f.checked_sub(t).ok_or(())?)?;
                            if at.cmp(cell[0])? != Less && at.cmp(cell[1])? != Greater {
                                cuts.push(at);
                            }
                        }
                    }
                    chord_sort(&mut cuts, |at| *at)?;
                    cuts.dedup();
                    let height = |at: ChordAt| -> Result<i64, ()> {
                        let mut height = base;
                        for (ring, top, bounds) in &land.tops.list {
                            if *top > height
                                && *top - base <= most
                                && covers(ring, bounds, [from, to], at)?
                            {
                                height = *top;
                            }
                        }
                        Ok(height)
                    };
                    for &at in &cuts {
                        if height(at)? != y {
                            return Ok(false);
                        }
                    }
                    for pair in cuts.windows(2) {
                        if height(middle(pair[0], pair[1])?)? != y {
                            return Ok(false);
                        }
                    }
                    covered.push(cell);
                }
            }
        }
        chord_sort(&mut covered, |span| span[0])?;
        let mut end = span[0];
        if covered.is_empty() {
            return Ok(false);
        }
        for interval in covered {
            if interval[0].cmp(end)? == Greater {
                return Ok(false);
            }
            if interval[1].cmp(end)? == Greater {
                end = interval[1];
            }
        }
        Ok(end.cmp(span[1])? != Less)
    }

    /// Numbers that are the same in every run.
    struct Dice(u64);
    impl Dice {
        /// One of `lo..=hi`.
        fn of(&mut self, lo: i64, hi: i64) -> i64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
            self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
            lo + ((self.0 >> 33) as i64) % (hi - lo + 1)
        }
    }

    const SIDE: i64 = 10_000_000;
    const CELLS: usize = 7;
    /// 7 cells of a 10 m side: the last one is stretched to the tile's edge.
    const CELL: i64 = SIDE / CELLS as i64;

    /// Tiles from -2 to 1 along both axes, one of them missing, each corner's height by `height` (µm, whole mm).
    fn land(height: impl Fn(i64, i64) -> i64) -> Terrain {
        let mut tiles = std::collections::HashMap::new();
        for (tx, tz) in (-2..2).flat_map(|x| (-2..2).map(move |z| (x, z))) {
            if (tx, tz) == (1, -2) {
                continue;
            }
            let at = |t: i64, i: usize| t * CELLS as i64 + i as i64;
            let heights = (0..=CELLS)
                .flat_map(|j| (0..=CELLS).map(move |i| (i, j)))
                .map(|(i, j)| {
                    let h = height(at(tx, i), at(tz, j));
                    assert_eq!(h % 1000, 0);
                    i32::try_from(h / 1000).unwrap()
                })
                .collect();
            let tile = Tile {
                n: CELLS,
                heights,
                classes: vec![0; CELLS * CELLS],
            };
            tiles.insert((tx, tz), std::sync::Arc::new(tile));
        }
        Terrain {
            side: SIDE,
            tiles,
            tops: Default::default(),
        }
    }

    fn cover(y: i64, ring: &[[i64; 2]]) -> Surface {
        Surface {
            y,
            ring: ring.to_vec(),
        }
    }

    /// `land` with `covers` as its tops, just as wide as they are: the marked places lie on their edges.
    fn as_drawn(land: Terrain, covers: &[Surface]) -> Terrain {
        land.topped(covers.iter().map(|c| (c.ring.clone(), c)))
    }

    /// Flat, hilly and covered ground, each with the heights a leg over it is asked at.
    fn grounds() -> Vec<(&'static str, Terrain, Vec<i64>)> {
        let hills = |x: i64, z: i64| i64::from((x * 5 + z * 3).rem_euclid(23) == 0) * 400_000;
        let covers = [
            cover(
                150_000,
                &[
                    [-6_000_000, -6_000_000],
                    [4_000_000, -6_000_000],
                    [4_000_000, 3_000_000],
                    [-6_000_000, 3_000_000],
                ],
            ),
            // Turned, and lower: it lies partly under the first.
            cover(
                90_000,
                &[
                    [5_000_000, 0],
                    [9_000_000, 4_000_000],
                    [5_000_000, 8_000_000],
                    [1_000_000, 4_000_000],
                ],
            ),
            // As high as the first and edge to edge with it, along a line of cells.
            cover(
                150_000,
                &[
                    [4_000_000, -6_000_000],
                    [SIDE, -6_000_000],
                    [SIDE, 0],
                    [4_000_000, 0],
                ],
            ),
            // Touching others and lines of cells with a corner and with an edge only.
            cover(
                150_000,
                &[
                    [-9_000_000, -9_000_000],
                    [-6_000_000, -9_000_000],
                    [-6_000_000, -6_000_000],
                    [-9_000_000, -6_000_000],
                ],
            ),
            cover(
                90_000,
                &[
                    [0, SIDE],
                    [3 * CELL, SIDE],
                    [3 * CELL, SIDE + 2 * CELL],
                    [0, SIDE + 2 * CELL],
                ],
            ),
            // On the first, more than a step over the terrain and not over the first.
            cover(
                300_000,
                &[
                    [-2_000_000, -2_000_000],
                    [-1_000_000, -2_000_000],
                    [-1_000_000, -1_000_000],
                    [-2_000_000, -1_000_000],
                ],
            ),
            // Too high to step on, and one far from every leg.
            cover(
                2_000_000,
                &[
                    [-9_000_000, 5_000_000],
                    [-7_000_000, 5_000_000],
                    [-7_000_000, 7_000_000],
                    [-9_000_000, 7_000_000],
                ],
            ),
            cover(
                150_000,
                &[
                    [90_000_000, 90_000_000],
                    [95_000_000, 90_000_000],
                    [95_000_000, 95_000_000],
                ],
            ),
        ];
        vec![
            ("flat", land(|_, _| 0), vec![0, 1]),
            ("hilly", land(hills), vec![0, 400_000]),
            (
                "covered",
                as_drawn(land(|_, _| 0), &covers),
                vec![0, 90_000, 150_000, 300_000, 2_000_000],
            ),
            (
                "covered hills",
                as_drawn(land(hills), &covers),
                vec![0, 150_000, 300_000],
            ),
        ]
    }

    /// Whether the ground is at `y` `n` 97ths along a leg, looked up there: its cell level, and at `y` itself or by the
    /// highest top over it. True where there is no tile.
    fn is_at(land: &Terrain, leg: [[i128; 2]; 2], n: i128, y: i64) -> bool {
        let at = ChordAt::new(n, 97).unwrap();
        let p = chord_point(leg[0], leg[1], at).unwrap();
        let tile_of = |k: usize| p[k].div_euclid(i128::from(SIDE) * at.1) as i64;
        let cell_of = |k: usize| {
            let past = p[k] - i128::from(tile_of(k) * SIDE) * at.1;
            ((past / (i128::from(CELL) * at.1)) as usize).min(CELLS - 1)
        };
        let Some(tile) = land.tiles.get(&(tile_of(0), tile_of(1))) else {
            return true;
        };
        let (i, j) = (cell_of(0), cell_of(1));
        let base = tile.height(i, j);
        let corners = [(i + 1, j), (i, j + 1), (i + 1, j + 1)];
        let over = land.tops.list.iter().filter(|(ring, top, bounds)| {
            *top > base && covers_exactly(ring, bounds, leg, at).unwrap()
        });
        corners.iter().all(|&(i, j)| tile.height(i, j) == base)
            && over.map(|(_, top, _)| *top).max().unwrap_or(base) == y
    }

    /// Places on and just beside what the cells, tiles and tops meet in.
    fn marks() -> Vec<i64> {
        let mut out = vec![0, 4_000_000, 3_000_000, -6_000_000, 2_500_000];
        out.extend([-1_900_000, -1_500_000, -1_000_000]);
        for t in [-2, -1, 0, 1] {
            // The tile's edge, a cell line, the last cell's start, inside its stretched strip.
            out.extend([0, 3, CELLS as i64].map(|i| t * SIDE + i * CELL));
            out.extend([-1, 1].map(|d| t * SIDE + d));
        }
        out.push(2 * SIDE);
        out
    }

    #[test]
    fn a_leg_asks_only_the_cells_it_meets_and_is_judged_as_by_all_of_them() {
        let mut dice = Dice(7);
        let marks = marks();
        let huge = [
            [-90_000_000, -90_000_000],
            [90_000_000, -90_000_000],
            [0, 90_000_000],
        ];
        for (name, land, levels) in grounds() {
            let mut seen = [0, 0, 0, 0];
            // Called level before though a top more than a step over the terrain lies there; not called so though the leg
            // is all on one.
            let mut high = [0, 0];
            let mut read = 0;
            let mut ask = |from: [i64; 2], to: [i64; 2], tri: [[i64; 2]; 3]| {
                let leg = [from, to].map(|p| p.map(i128::from));
                let whole = tri == huge;
                let tri = tri.map(|p| p.map(i128::from));
                for &y in &levels {
                    let now = land.level_chord(leg[0], leg[1], &tri, y);
                    let told = format!("{name}: {from:?} to {to:?} at {y} in {tri:?}");
                    let is = every_cell(&land, leg, &tri, y, (covers_exactly, i64::MAX));
                    assert_eq!(now, is, "{told}");
                    let now = now.unwrap();
                    // What was answered before is answered the same; what was only too long to reckon with now is too.
                    match every_cell(&land, leg, &tri, y, (covers_if_it_fits, i64::MAX)) {
                        Ok(was) => {
                            assert_eq!(now, was, "{told}");
                            seen[usize::from(now)] += 1;
                        }
                        Err(()) => seen[2 + usize::from(now)] += 1,
                    }
                    let low = every_cell(&land, leg, &tri, y, (covers_exactly, STEP * 1000));
                    if low != is {
                        high[usize::from(now)] += 1;
                    }
                    if now && whole {
                        assert!(
                            (0..=97).all(|n| is_at(&land, leg, n, y)),
                            "not level: {told}"
                        );
                    }
                    // Along an axis every whole µm between the ends is on the leg: what a body stands on there is read.
                    if now && whole && (from[0] == to[0] || from[1] == to[1]) {
                        for n in 0..=97 {
                            let at = [0, 1].map(|k| from[k] + (to[k] - from[k]) * n / 97);
                            // The one corner of the ground at its least x and its greatest z has no height of its own.
                            if at != [-2 * SIDE, 2 * SIDE] {
                                let stands = land.height_at(at[0], at[1]);
                                assert_eq!(stands, Some(y), "{at:?}, {told}");
                            }
                        }
                        read += 1;
                    }
                }
            };
            // Built: every pair of the marked places on a line of cells, on a line of a tile's edge, and corner to
            // corner; a leg of no length at each.
            for &a in &marks {
                for &b in &marks {
                    let lines = [0, 3 * CELL, SIDE, -SIDE + 3 * CELL, 5_000_000, -1_500_000];
                    // Along the edges of covers, and 1 µm beside them.
                    let beside = [-6_000_000, -6_000_001, 4_000_000, 4_000_001, SIDE - 1];
                    for at in lines.into_iter().chain(beside) {
                        ask([a, at], [b, at], huge);
                        ask([at, a], [at, b], huge);
                    }
                    ask([a, a], [b, b], huge);
                    ask([a, b], [b, a], huge);
                    ask([a, b], [a, b], huge);
                }
            }
            for n in 0..8_000 {
                // The first is a carrier's step on its way round a load.
                let reach = [45_000, 600_000, 5_000_000, 25_000_000][n % 4];
                let mut near = |c: [i64; 2], r: i64| c.map(|v| v + dice.of(-r, r));
                let from = near([0, 0], 21_000_000);
                let to = near(from, reach);
                // The ground's own triangles are small beside a long leg: some hold all of it, most a part, some none.
                let tri = [near(from, reach), near(to, reach), near(from, 2 * reach)];
                let turns = i128::from(tri[1][0] - tri[0][0]) * i128::from(tri[2][1] - tri[0][1])
                    - i128::from(tri[1][1] - tri[0][1]) * i128::from(tri[2][0] - tri[0][0]);
                let tri = match turns > 0 {
                    true => tri,
                    false => [tri[0], tri[2], tri[1]],
                };
                ask(from, to, huge);
                ask(from, to, tri);
            }
            println!(
                "{name}: refused, certified; too long before, now refused, certified: {seen:?}"
            );
            assert!(seen[..2].iter().all(|n| *n > 400), "{name}: {seen:?}");
            assert!(!name.starts_with("covered") || seen[3] > 100, "{seen:?}");
            println!("{name}: over high tops, no longer level, now level: {high:?}; read: {read}");
            assert!(read > 100, "{name}: {read}");
            match name.starts_with("covered") {
                true => assert!(high.iter().all(|n| *n > 10), "{name}: {high:?}"),
                false => assert_eq!(high, [0, 0], "{name}"),
            }
        }
    }

    /// The numbers of a point grow with its distance from the ground's origin: 2 km out every answer is the same.
    #[test]
    fn a_leg_far_from_the_origin_is_judged_as_one_near_it() {
        const FAR: i64 = 200;
        let out = |p: [i64; 2]| [p[0] + FAR * SIDE, p[1] - FAR * SIDE];
        let mut dice = Dice(11);
        for (name, land, levels) in grounds() {
            let covers: Vec<_> = (land.tops.list.iter())
                .map(|(ring, y, _)| cover(*y, &ring.iter().map(|p| out(*p)).collect::<Vec<_>>()))
                .collect();
            let far = Terrain {
                side: SIDE,
                tiles: (land.tiles.iter())
                    .map(|((x, z), tile)| ((x + FAR, z - FAR), std::sync::Arc::clone(tile)))
                    .collect(),
                tops: Default::default(),
            };
            let far = as_drawn(far, &covers);
            let mut seen = [0, 0];
            for n in 0..4_000 {
                let reach = [45_000, 600_000, 5_000_000, 25_000_000][n % 4];
                let mut near = |c: [i64; 2], r: i64| c.map(|v| v + dice.of(-r, r));
                let from = near([0, 0], 15_000_000);
                let to = near(from, reach);
                let tri = [
                    [-90_000_000, -90_000_000],
                    [90_000_000, -90_000_000],
                    [0, 90_000_000],
                ];
                for &y in &levels {
                    let ask = |land: &Terrain, by: &dyn Fn([i64; 2]) -> [i64; 2]| {
                        let tri = tri.map(|p| by(p).map(i128::from));
                        land.level_chord(by(from).map(i128::from), by(to).map(i128::from), &tri, y)
                    };
                    let (here, there) = (ask(&land, &|p| p), ask(&far, &out));
                    assert!(here.is_ok(), "{name}: {from:?} to {to:?} at {y}");
                    assert_eq!(here, there, "{name}: {from:?} to {to:?} at {y}");
                    seen[usize::from(here == Ok(true))] += 1;
                }
            }
            assert!(seen.iter().all(|n| *n > 200), "{name}: {seen:?}");
        }
    }

    #[test]
    fn a_ground_of_few_small_tiles_is_asked_tile_by_tile() {
        let side = 1_000;
        let tile = || {
            let (heights, classes) = (vec![0; 4], vec![0]);
            std::sync::Arc::new(Tile {
                n: 1,
                heights,
                classes,
            })
        };
        let of = |at: &[(i64, i64)]| Terrain {
            side,
            tiles: at.iter().map(|t| (*t, tile())).collect(),
            tops: Default::default(),
        };
        let (one, three) = (of(&[(0, 0)]), of(&[(5, 1), (-1, 0), (0, 0)]));
        assert_eq!(one.tiles_within((-500, 500), (-500, 500)), [(0, 0)]);
        // Row by row, as the places are where they are few.
        let all = [(-1, 0), (0, 0), (5, 1)];
        assert_eq!(three.tiles_within((-500, 500), (-500, 500)), all);
        assert_eq!(three.tiles_within((-500, 4), (-500, 500)), all[..2]);
        assert_eq!(three.tiles_within((-1, 0), (0, 0)), all[..2]);
        let huge = [
            [-9_000_000, -9_000_000],
            [9_000_000, -9_000_000],
            [0, 9_000_000],
        ];
        let mut seen = [0, 0];
        for land in [one, three] {
            for (from, to) in [
                ([-500_000, -500_000], [500_000, 500_000]),
                ([500_000, 300], [-500_000, 700]),
                ([100, 100], [900, 800]),
                ([-900, 500], [900, 500]),
                ([0, 0], [side, side]),
                ([side, 0], [side, side]),
            ] {
                let leg = [from, to].map(|p| p.map(i128::from));
                let now = land.check_level_chord(leg[0], leg[1], &huge, 0);
                let was = every_cell(&land, leg, &huge, 0, (covers_if_it_fits, i64::MAX));
                assert_eq!(Ok(now), was, "{from:?} to {to:?}");
                seen[usize::from(now)] += 1;
            }
        }
        assert!(seen.iter().all(|n| *n > 1), "{seen:?}");
    }
}

#[cfg(test)]
mod turned {
    //! E211 (#5463): a turned thing's walk boxes follow its turn, as [`solids_of`] reads them.
    use super::*;

    /// A frame 2.4 m tall: two posts 0.1 m square, 2 m apart along x, standing on a square floor.
    const FRAME: &str = r#"{
      "format": "souls/import-eden/1",
      "kinds": [{"ref": "core-hall@1", "hash": "aa", "name": "core:hall", "form": "point"},
                {"ref": "core-frame@1", "hash": "ab", "name": "core:frame", "form": "point"}],
      "things": [
        {"id": "e_hall", "def": "core-hall@1", "ref": "core-hall@1", "parent": null, "pose": [0, 0, 0, 0],
         "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-hall",
         "floors": [{"level": 0, "y": 0, "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}],
         "rooms": [{"id": "hall", "name": "Hall", "floor": 0, "pose": [0, 0, 0, 0], "height": 2400,
                    "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}]},
        {"id": "e_frame", "def": "core-frame@1", "ref": "core-frame@1", "parent": "e_hall",
         "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000,
         "slot": {"room": "hall"}, "name": "frame",
         "solids": [[-1000, 0, 50, 50, 0, 0, 2400, 0, 0], [1000, 0, 50, 50, 0, 0, 2400, 0, 0]]}
      ],
      "doors": [],
      "places": [],
      "bake": {"things": 2},
      "byRef": {"core-hall@1": 1}
    }"#;

    /// Each box's plan bounds `[x0, z0, x1, z1]` and its height span, mm (rounded).
    fn spans(out: &[Solid]) -> Vec<([i64; 4], i64, i64)> {
        let mm = |v: i64| (v + v.signum() * 500) / 1000;
        out.iter()
            .map(|s| {
                let xs = s.ring.map(|p| p[0]);
                let zs = s.ring.map(|p| p[1]);
                let (x0, x1) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap());
                let (z0, z1) = (*zs.iter().min().unwrap(), *zs.iter().max().unwrap());
                ([mm(x0), mm(z0), mm(x1), mm(z1)], mm(s.y0), mm(s.y1))
            })
            .collect()
    }

    /// #7893: Eden's washing lines (`most` 3) each held two linens in their one slot, and the auditor, which knew only
    /// a seat's places, named `slot-over-full` on every pass. A thing slot holds what its slots row says.
    #[test]
    fn a_thing_slot_holds_its_rows_most() {
        let u = Value::Uint;
        let slots = Value::Array(vec![
            Value::Array(vec![u(1), u(0), u(1500), u(0), u(0), u(3)]),
            Value::Array(vec![u(2), u(0), u(65), u(0)]),
        ]);
        assert_eq!(slot_most(&slots, 1), Some(3));
        assert_eq!(
            slot_most(&slots, 2),
            Some(1),
            "a row with no capacity holds one"
        );
        assert_eq!(slot_most(&slots, 3), None, "a slot the field does not have");
    }

    #[test]
    fn a_lying_frames_walk_boxes_lie_with_it() {
        let im = import_eden::load(FRAME).expect("the frame loads");
        let h = im.tree.handle(im.nodes["e_frame"]).unwrap();
        // Laid on its back: a quarter turn about +x (its up to +z), its lowest face lifted to the floor (0.05 m).
        let [w, _, s, _] = yaw(90_000).unwrap().parts();
        let lying = Xform {
            pos: Vec3::new(0, 50_000, 0),
            rot: Quat::new(w, s, 0, 0).unwrap(),
        };
        let mut out = Vec::new();
        solids_of(&im.tree, h, &lying, &mut out).unwrap();
        // Each post lies along +z, 2.4 m long and 0.1 m wide, its top 0.1 m off the floor: never a box 2.4 m tall
        // and of no width at its foot.
        assert_eq!(
            spans(&out),
            vec![
                ([-1050, 0, -950, 2400], 0, 100),
                ([950, 0, 1050, 2400], 0, 100)
            ]
        );
        // Standing (no turn), its walk boxes are as before.
        out.clear();
        solids_of(&im.tree, h, &Xform::IDENTITY, &mut out).unwrap();
        assert_eq!(
            spans(&out),
            vec![
                ([-1050, -50, -950, 50], 0, 2400),
                ([950, -50, 1050, 50], 0, 2400)
            ]
        );
    }

    #[test]
    fn a_lying_frame_also_turned_about_the_vertical_keeps_its_walk_boxes_turned_with_it() {
        let im = import_eden::load(FRAME).expect("the frame loads");
        let h = im.tree.handle(im.nodes["e_frame"]).unwrap();
        let [w, _, s, _] = yaw(90_000).unwrap().parts();
        let roll = Quat::new(w, s, 0, 0).unwrap();
        let lift = Vec3::new(0, 50_000, 0);
        let flat = Xform {
            pos: lift,
            rot: roll,
        };
        let mut lying = Vec::new();
        solids_of(&im.tree, h, &flat, &mut lying).unwrap();
        // The same lying frame, then turned 30 degrees about the vertical (an oblique turn: a yaw and a tilt).
        let turn = yaw(30_000).unwrap();
        let oblique = Xform {
            pos: lift,
            rot: turn.then(roll).unwrap(),
        };
        let mut out = Vec::new();
        solids_of(&im.tree, h, &oblique, &mut out).unwrap();
        assert_eq!(out.len(), 2);
        for (a, b) in out.iter().zip(&lying) {
            // Its walk boxes are the lying frame's, turned the same 30 degrees, within a few µm of rounding.
            for (p, q) in a.ring.iter().zip(&b.ring) {
                let q = turn.rotate(Vec3::new(q[0], 0, q[1])).unwrap();
                assert!(
                    (p[0] - q.x).abs() <= 3 && (p[1] - q.z).abs() <= 3,
                    "{p:?} against {q:?}"
                );
            }
            assert_eq!((a.y0, a.y1), (b.y0, b.y1));
        }
    }

    #[test]
    fn a_frame_on_its_side_reads_its_walk_boxes_along_its_z() {
        let im = import_eden::load(FRAME).expect("the frame loads");
        let h = im.tree.handle(im.nodes["e_frame"]).unwrap();
        // On its side: a quarter turn about +z, so its own x points up (its up to -x); the low post's face on the
        // floor (lifted 1.05 m). Its x's plan is nothing, so the plan box runs along its z.
        let [w, _, s, _] = yaw(90_000).unwrap().parts();
        let side = Xform {
            pos: Vec3::new(0, 1_050_000, 0),
            rot: Quat::new(w, 0, 0, s).unwrap(),
        };
        let mut out = Vec::new();
        solids_of(&im.tree, h, &side, &mut out).unwrap();
        // Each post lies along -x, 2.4 m long and 0.1 m wide: one on the floor, the other 2 m above it.
        assert_eq!(
            spans(&out),
            vec![
                ([-2400, -50, 0, 50], 0, 100),
                ([-2400, -50, 0, 50], 2000, 2100)
            ]
        );
    }
}

#[cfg(test)]
impl Terrain {
    /// The ground 32 m round (0, 0), as high as `height` says every half metre, µm.
    pub(crate) fn shaped(height: impl Fn(i64, i64) -> i64) -> Terrain {
        let (n, side) = (64, 32_000_000);
        let tile = |tx: i64, tz: i64| {
            let of = |k: usize, t: i64| t * side + k as i64 * (side / n as i64);
            let rows = (0..=n).flat_map(|j| (0..=n).map(move |i| (i, j)));
            Tile {
                n,
                heights: rows
                    .map(|(i, j)| (height(of(i, tx), of(j, tz)) / 1_000) as i32)
                    .collect(),
                classes: vec![0; n * n],
            }
        };
        let of = [(-1, -1), (-1, 0), (0, -1), (0, 0)];
        Terrain {
            side,
            tiles: of
                .map(|(x, z)| ((x, z), std::sync::Arc::new(tile(x, z))))
                .into(),
            tops: Default::default(),
        }
    }
}

#[cfg(test)]
mod tops_moved {
    //! #6815: where two sets of tops differ is the box of each top one has and the other has not, and nothing else.
    use super::*;

    fn cover(x: i64, z: i64, y: i64) -> Surface {
        let s = 2_000_000;
        Surface {
            y,
            ring: vec![[x, z], [x + s, z], [x + s, z + s], [x, z + s]],
        }
    }

    /// #10197: a ground's fields of two tiles, two cells a side, the second's first height `h` mm.
    fn two_tiles(h: i32) -> BTreeMap<u64, Value> {
        let tile = |tx: u64, first: i32| {
            let mut heights = first.to_le_bytes().to_vec();
            (1..9i32).for_each(|k| heights.extend((k * 100).to_le_bytes()));
            Value::Array(vec![
                Value::Uint(tx),
                Value::Uint(0),
                Value::Bytes(heights),
                Value::Bytes(vec![0, 1, 2, 3]),
            ])
        };
        BTreeMap::from([
            (F_TILE_SIZE, Value::Uint(2_000)),
            (F_TILES, Value::Array(vec![tile(0, 0), tile(1, h)])),
        ])
    }

    #[test]
    fn a_ground_read_again_is_what_it_is_and_shares_the_tiles_that_are_as_they_were() {
        let read = |h, last: Option<&Terrain>| {
            let t = Terrain::read(&two_tiles(h), None, last).unwrap();
            t.expect("a terrain")
        };
        let was = read(700, None);
        let (alone, now) = (read(900, None), read(900, Some(&was)));
        assert!(Arc::ptr_eq(&now.tiles[&(0, 0)], &was.tiles[&(0, 0)]));
        assert!(!Arc::ptr_eq(&now.tiles[&(1, 0)], &was.tiles[&(1, 0)]));
        for (x, z) in [(0, 0), (1_500_000, 300_000), (2_000_000, 0), (2_100_000, 1)] {
            assert_eq!(now.height_at(x, z), alone.height_at(x, z), "at {x}, {z}");
            assert_eq!(now.class_at(x, z), alone.class_at(x, z), "at {x}, {z}");
        }
        assert_eq!(now.height_at(2_000_000, 0), Some(900_000));
        assert_eq!(
            was.height_at(2_000_000, 0),
            Some(700_000),
            "the old one stays"
        );
    }

    #[test]
    fn a_ground_read_twice_is_read_once() {
        let text = r#"{"format": "souls/import-eden/1", "kinds": [], "things": [], "doors": [], "places": [],
          "bake": {}, "byRef": {}, "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0,
          "heights": "AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA", "classes": "AAECAw=="}]}}"#;
        let im = import_eden::load(text).expect("loads");
        let read = || {
            let t = Terrain::of(&im.tree, im.nodes["ground"]).unwrap();
            t.expect("a terrain")
        };
        let same = |a: &Terrain, b: &Terrain| Arc::ptr_eq(&a.tiles[&(0, 0)], &b.tiles[&(0, 0)]);
        // Other tests of this process read other grounds between two tries, never between all of them.
        assert!((0..100).any(|_| same(&read(), &read())));
        assert_eq!(read().height_at(500_000, 0), Some(500_000));
    }

    /// #11089: a deck's edges are on it, all four, and its corners. At its greatest x and z a body stood on what lies
    /// under the deck: at a quay's edge 6 m down on the sea floor. Past them it reaches [`RIM`] (#11287).
    #[test]
    fn a_top_is_stood_on_to_the_last_of_every_edge() {
        let sea = Terrain::read(&two_tiles(100), None, None).unwrap();
        let sea = sea.expect("a terrain");
        let (y, end) = (6_000_000, 1_500_000);
        let ring = vec![[0, 0], [end, 0], [end, end], [0, end]];
        let deck = sea.with_tops(&[Surface { y, ring }]);
        let slope = vec![[2_000_000, 0], [3_000_000, 500_000], [2_000_000, 1_000_000]];
        let slope = sea.with_tops(&[Surface { y, ring: slope }]);
        for at in [0, 1, 700_000, end - 1, end] {
            for (x, z) in [(at, 0), (at, end), (0, at), (end, at)] {
                assert_eq!(deck.height_at(x, z), Some(y), "at {x}, {z}");
            }
            let past = end + RIM;
            // The land of this test ends at 0: a top is read past it, a height is not.
            for (x, z) in [(at, past), (past, at), (at, -RIM), (-RIM, at)] {
                assert_eq!(deck.top_over(x, z), Some(y), "at {x}, {z}");
            }
            for (x, z) in [(at, past + 1), (past + 1, at)] {
                assert_eq!(deck.height_at(x, z), sea.height_at(x, z), "at {x}, {z}");
                assert_eq!(deck.top_over(x, z), None, "at {x}, {z}");
            }
        }
        // The corner at x 3 m is a sharp one: it goes out less than its sides would meet, and they with it.
        for (x, z, on) in [
            (3_000_000, 500_000, true),
            (2_500_000, 750_000, true),
            (2_500_000, 250_000, true),
            (2_504_000, 750_000, true),
            (2_504_000, 250_000, true),
            (3_003_500, 500_000, true),
            (2_504_100, 750_000, false),
            (2_504_100, 250_000, false),
            (3_003_600, 500_000, false),
        ] {
            assert_eq!(slope.top_over(x, z).is_some(), on, "at {x}, {z}");
        }
    }

    /// #11287: a quay that stands at an angle is stood on at its height all along its edge, wherever the whole
    /// millimetre a body stops at lies: up to 0.7 mm outside the outline it was read 6 m lower, on the sea floor.
    #[test]
    fn a_turned_quay_is_stood_on_all_along_its_edge() {
        let sea = Terrain::read(&two_tiles(100), None, None).unwrap();
        let sea = sea.expect("a terrain");
        let y = 6_000_000;
        for degrees in [10, 33, 45, 100, 213] {
            let (sin, cos) = f64::from(degrees).to_radians().sin_cos();
            let turned = |x: f64, z: f64| {
                let (x, z) = (x * cos - z * sin, x * sin + z * cos);
                [x + 1_500_000.0, z + 1_000_000.0]
            };
            let corners = [
                [-400_000.0, -300_000.0],
                [400_000.0, -300_000.0],
                [400_000.0, 300_000.0],
                [-400_000.0, 300_000.0],
            ];
            let um = |p: [f64; 2]| p.map(|v| v.round() as i64);
            for back in [false, true] {
                let mut ring: Vec<Xz> = corners.iter().map(|c| um(turned(c[0], c[1]))).collect();
                if back {
                    ring.reverse();
                }
                let quay = sea.with_tops(&[Surface {
                    y,
                    ring: ring.clone(),
                }]);
                let mut outside = 0;
                for k in 0..4 {
                    let (a, b) = (corners[k], corners[(k + 1) % 4]);
                    for i in 0..=1_000 {
                        let t = f64::from(i) / 1_000.0;
                        let at = |k: usize| a[k] + (b[k] - a[k]) * t;
                        let [x, z] =
                            turned(at(0), at(1)).map(|v| (v / 1_000.0).round() as i64 * 1_000);
                        outside += usize::from(!holds(&ring, [x, z]));
                        assert_eq!(quay.height_at(x, z), Some(y), "{degrees} degrees, {x}, {z}");
                    }
                }
                assert!(
                    outside > 100,
                    "{degrees} degrees: {outside} outside its outline"
                );
                // A step past its edge there is no quay.
                for c in [[-404_000.0, 0.0], [0.0, 304_000.0]] {
                    let [x, z] = um(turned(c[0], c[1]));
                    assert_eq!(quay.top_over(x, z), None, "{degrees} degrees");
                }
            }
        }
    }

    #[test]
    fn only_the_tops_that_differ_are_where_the_tops_moved() {
        let raw = Terrain {
            side: 20_000_000,
            tiles: Default::default(),
            tops: Default::default(),
        };
        let (a, b, c) = (
            cover(0, 0, 200_000),
            cover(10_000_000, 0, 200_000),
            cover(0, 30_000_000, 40_000),
        );
        let before = raw.with_tops(&[a.clone(), b.clone()]);
        assert!(
            before
                .tops_moved(&raw.with_tops(&[b.clone(), a.clone()]))
                .is_empty(),
            "the same tops in any order"
        );
        // `b` taken, `c` brought, `a` kept: the boxes of `b` and `c`, in the tops' order.
        let after = raw.with_tops(&[a.clone(), c.clone()]);
        let mut moved = before.tops_moved(&after);
        moved.sort();
        assert_eq!(
            moved,
            vec![
                [-RIM, 30_000_000 - RIM, 2_000_000 + RIM, 32_000_000 + RIM],
                [10_000_000 - RIM, -RIM, 12_000_000 + RIM, 2_000_000 + RIM]
            ]
        );
        // `a` raised: its box, once in each.
        let raised = raw.with_tops(&[cover(0, 0, 300_000), b]);
        assert_eq!(
            before.tops_moved(&raised),
            vec![[-RIM, -RIM, 2_000_000 + RIM, 2_000_000 + RIM]; 2]
        );
        assert!(after.tops_moved(&raw).len() == 2 && raw.tops_moved(&raw).is_empty());
        // One box, two heights: only the height that differs; a top twice against once: the one left over.
        let (low, high) = (cover(0, 0, 100_000), cover(0, 0, 300_000));
        let both = raw.with_tops(&[high.clone(), low.clone()]);
        assert_eq!(
            both.tops_moved(&raw.with_tops(&[low.clone(), cover(0, 0, 200_000)])),
            vec![[-RIM, -RIM, 2_000_000 + RIM, 2_000_000 + RIM]; 2]
        );
        assert!(
            both.tops_moved(&raw.with_tops(&[low.clone(), high]))
                .is_empty()
        );
        let twice = raw.with_tops(&[low.clone(), low.clone()]);
        assert_eq!(twice.tops_moved(&raw.with_tops(&[low])).len(), 1);
    }
}

#[cfg(test)]
mod waters_near_edges {
    //! #7650: [`high_edges`] asks only the waters near a cover ([`waters_near`]); at every point it can ask, those give
    //! the same answer as every water.
    use super::*;

    #[test]
    fn the_waters_near_a_cover_answer_as_every_water_does() {
        let water = |ring: Vec<Xz>, line: Vec<Xz>, width: i64| Water {
            place: Id::new(Scope([0; 16]), 1).unwrap(),
            ring,
            line,
            width,
            level: 0,
        };
        let square = |x: i64, z: i64, s: i64| vec![[x, z], [x + s, z], [x + s, z + s], [x, z + s]];
        // A cover 4 m square, and waters about it: a pond touching it, one just beyond reach, one far off; a river
        // passing its corner, one passing just within reach, one far off, one of negative width (wet within half of
        // it all the same) 300 mm off its east edge, and one whose bounds miss the reach by 1 µm.
        let cover: Vec<Xz> = square(0, 0, 4_000_000);
        let waters = vec![
            water(square(4_020_000, 1_000_000, 2_000_000), vec![], 0),
            water(square(4_050_000 + 17, 0, 1_000_000), vec![], 0),
            water(square(90_000_000, 0, 1_000_000), vec![], 0),
            water(
                vec![],
                vec![[-3_000_000, 5_000_000], [5_000_000, -3_000_000]],
                600_000,
            ),
            water(
                vec![],
                vec![[-2_000_000, 4_400_000], [6_000_000, 4_400_000]],
                700_000,
            ),
            water(
                vec![],
                vec![[0, 70_000_000], [9_000_000, 70_000_000]],
                900_000,
            ),
            water(
                vec![],
                vec![[4_300_000, -1_000_000], [4_300_000, 5_000_000]],
                -600_000,
            ),
            water(
                vec![],
                vec![[-1_000_000, 4_350_033], [5_000_000, 4_350_033]],
                600_000,
            ),
        ];
        let near = waters_near(&waters, &cover, 50_000);
        let kept = |k: usize| near.iter().any(|w| std::ptr::eq(*w, &waters[k]));
        assert!(kept(6), "the river of negative width is kept");
        assert!(!kept(7), "the river 1 µm beyond reach is left out");
        assert!(
            near.len() < waters.len(),
            "{} of {} near",
            near.len(),
            waters.len()
        );
        // Every point within 50 mm of the cover's edge, inside or out, every 10 mm along it and every 5 mm across.
        let mut asked = 0;
        for k in 0..4 {
            let (a, b) = (cover[k], cover[(k + 1) % 4]);
            for i in 0..=400 {
                let p = [
                    a[0] + (b[0] - a[0]) * i / 400,
                    a[1] + (b[1] - a[1]) * i / 400,
                ];
                for off in (-50_000..=50_000).step_by(5_000) {
                    for q in [[p[0] + off, p[1]], [p[0], p[1] + off]] {
                        assert_eq!(wet(near.iter().copied(), q), wet(&waters, q), "at {q:?}");
                        asked += 1;
                    }
                }
            }
        }
        assert!(asked > 30_000);
        assert!(
            waters.iter().any(|w| wet([w], [4_030_000, 1_500_000])),
            "a near water is wet at the edge"
        );
    }
}
