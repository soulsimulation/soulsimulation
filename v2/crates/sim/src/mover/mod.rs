//! The surface mover (Engine v2 N6, #2654): the one owner of a walking body's motion (T4 rule 7, `v2/docs/pose.md`).
//! It moves a body by a wanted velocity across the walkable pieces of its node (N3's patch, `crate::ground`), in that
//! node's frame, and never off them. N11, N12 and N13 reuse it.
//!
//! - **Input.** T4's `ControllerInput`: a velocity in three dimensions in the body's frame, and a mode; only walking
//!   on a surface is built. The height part of the velocity is not used: the height comes from the surface.
//! - **A step.** The wanted move for one tick (velocity times the tick, rounded once per number) is walked across the
//!   piece's triangles by orientation tests on whole micrometres: a straight walk from triangle to triangle through
//!   the edges the line crosses. An edge with no triangle across it is the piece's edge: where it lies on a 16 m square's line and another
//!   piece of the same node holds the point just past it with the line going into it (the open ground's next square;
//!   at a corner of four squares, the one ahead, not one beside), the walk goes on there;
//!   otherwise the rest of the move slides along the edge. At most [`PASSES`] slides a step, so a tight corner cannot loop.
//! - **Rounding.** A point is put on the micrometre grid toward where the walk last stood, then checked: one that
//!   rounding put outside its triangle falls back to the last point that was inside one. A slid point is moved
//!   inwards by a micrometre at a time until it is on the piece's side of the edge.
//! - **Something too low for its head** (#8145) is no edge of a piece: the pieces are cut for a usual body. A step that
//!   would go under it is refused whole; of a body that walks it is taken along that thing's edge instead
//!   ([`Surface::step_beside`]) where at least half of it is left there, and refused as before where less is.
//! - **What is stored.** The pose (its frame is the body's parent, its support the surface with height 0, its height
//!   the surface's at that point) and the velocity it moved at, relative to the frame. A step that changes neither
//!   writes nothing; one that does gives T6's motion sample (`HandOff`, from mover to mover). A body standing on a
//!   moving deck is carried by the deck's own motion and writes nothing.
//! - **Crossing.** Into another node's frame (a doorway's other side, a deck to a dock): T4's hand-off keeps the
//!   body's motion in the root frame, and T1's leave and arrive carry it under one transfer id, inside one zone.
//!   Within one node (one square of the open ground to the next) nothing crosses: the node and frame are the same.
//!
//! - **Along the surface** (N11a, #2735). A speed is along the surface: where the walked line climbs or falls, the move
//!   is walked again from the start, its length on the plan times the line's cosine, so the distance covered on a
//!   slope is the speed's. Across a top's edge (a step onto ground cover) the rise is the edge's whatever the length,
//!   so a move still longer than the reach (by more than 0.1 %) is walked a third time, across what the tick's reach
//!   leaves after the rise (#6817). The height part of
//!   the velocity stored is the climb.
//!
//! Not here: other people (N7), the gaits' table (`crate::gaits`), the controller's resources (B1), facing (B1's
//! separate input), drawing.

use crate::ground::{Piece, SQUARE, Terrain, exits};
use replica::effects::{Refusal, TransferRec};
use replica::ids::{Id, Scope};
use replica::pose::{
    ControllerInput, Frame, HandOff, Mode, Owner, Pose, Quat, Scene, Support, Vec3,
};
use replica::time::Micros;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Slides a step may take before it stops where it stands.
pub const PASSES: u32 = 4;
/// Triangles a step may walk through.
const WALK: u32 = 4_096;
const NONE: u32 = u32::MAX;
/// Across this edge, no triangle of the piece, but the edge lies on a 16 m square's line: the next square's piece.
const SEAM: u32 = u32::MAX - 1;

type R<T> = Result<T, Refusal>;

/// What a step is refused by that would go under something too low for its body's head.
const NO_HEADROOM: &str = "no-route";

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

/// `n / d`, halves away from zero (T4 rule 3).
fn div_round(n: i128, d: i128) -> i128 {
    let (n, d) = if d < 0 { (-n, -d) } else { (n, d) };
    if n >= 0 {
        (n + d / 2) / d
    } else {
        -((-n + d / 2) / d)
    }
}

/// How far off the edge of what is too low a step along it ends at least, µm: past the rounding of both its numbers.
const BESIDE: i128 = 2;

/// How many ways along such edges a step is tried by, of those that keep most of it: by a corner two are to be had, and
/// between two low things four.
const WAYS: usize = 4;

/// The velocity `v` taken along the edge `p`–`q` of an outline, for a body at `a` outside it that `v` brings to `b` in
/// `dt` µs, held off the edge by [`BESIDE`]. None where that way does not cross the edge (#8145).
fn along(
    [p, q]: [[i128; 2]; 2],
    (a, b): ([i128; 2], [i128; 2]),
    v: Vec3,
    dt: i128,
) -> Option<Vec3> {
    let e = [q[0] - p[0], q[1] - p[1]];
    let ee = e[0] * e[0] + e[1] * e[1];
    let side = orient(p, q, a).signum();
    let across = side * orient(p, q, b).signum() <= 0
        && orient(a, b, p).signum() * orient(a, b, q).signum() <= 0;
    if ee == 0 || side == 0 || !across {
        return None;
    }
    let dot = i128::from(v.x) * e[0] + i128::from(v.z) * e[1];
    // Off the edge, to the side the body is on.
    let off = [-e[1] * side, e[0] * side];
    let len = ee.isqrt() * dt;
    let by = |k: usize| {
        let w = div_round(dot * e[k], ee) + div_round(off[k] * BESIDE * 1_000_000, len);
        i64::try_from(w).ok()
    };
    Some(Vec3::new(by(0)?, 0, by(1)?))
}

/// Which side of `a`–`b` the point `p` lies: positive to the left.
fn orient(a: [i128; 2], b: [i128; 2], p: [i128; 2]) -> i128 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// A triangle: its corners counter-clockwise (µm, x and z), their vertex indices, and what lies across each edge.
type Tri = ([[i128; 2]; 3], [u32; 3], [u32; 3]);

/// An off-clock prepared triangle: no search or geometry construction is needed to certify a current point.
#[derive(Clone, Debug)]
pub struct RebindTriangle {
    node: Id,
    vertices: [[i128; 2]; 3],
    heights: [i128; 3],
    headroom: Arc<crate::ground::Headroom>,
    terrain: Option<Arc<Terrain>>,
    piece: u32,
    tri: u32,
}

fn triangle_height(
    v: &[[i128; 2]; 3],
    y: [i128; 3],
    terrain: Option<&Terrain>,
    p: [i128; 2],
) -> i64 {
    if let Some(h) = terrain.and_then(|ground| ground.height_at(p[0] as i64, p[1] as i64)) {
        return h;
    }
    let a = orient(v[0], v[1], v[2]);
    if a == 0 {
        return y[0] as i64;
    }
    let w = [
        orient(v[1], v[2], p),
        orient(v[2], v[0], p),
        orient(v[0], v[1], p),
    ];
    div_round(w[0] * y[0] + w[1] * y[1] + w[2] * y[2], a) as i64
}

/// How fast a body that stands is raised or let down with its floor (#11410), µm/s: the highest step in half a second.
pub const WITH_FLOOR: i64 = crate::ground::STEP * 1000 * 2;

/// Whether a floor `off` µm above or below the feet is within what a body steps by itself as it walks (#11410).
pub fn within_a_step(off: i64) -> bool {
    off.abs() <= crate::ground::STEP * 1000
}

impl RebindTriangle {
    /// Certifies only the current point against this exact prepared triangle and authoritative terrain: the triangle may lie
    /// a step above or below the feet (#11410), for who prepared it has asked whether this body may be moved with its floor.
    pub fn permits(&self, body: &Body) -> bool {
        let Support::Surface { surface, height } = body.pose.support else {
            return false;
        };
        if surface != self.node
            || body.pose.frame.node != self.node
            || body.pose.frame.slot.is_some()
        {
            return false;
        }
        let p = [
            i128::from(body.pose.position.x),
            i128::from(body.pose.position.z),
        ];
        let xz = [body.pose.position.x, body.pose.position.z];
        self.headroom
            .permits(self.terrain.as_deref(), body.extent(), xz, xz)
            && (0..3).all(|k| orient(self.vertices[k], self.vertices[(k + 1) % 3], p) >= 0)
            && self.off(body, height).is_some_and(within_a_step)
    }

    /// Whether this triangle lies at another height than the body's feet, so that the body would move with it (#11410).
    pub fn moves(&self, body: &Body) -> bool {
        match body.pose.support {
            Support::Surface { height, .. } => self.off(body, height) != Some(0),
            _ => false,
        }
    }

    /// How far this triangle is above the body's feet where it stands, µm.
    fn off(&self, body: &Body, height: i64) -> Option<i64> {
        let p = [
            i128::from(body.pose.position.x),
            i128::from(body.pose.position.z),
        ];
        triangle_height(&self.vertices, self.heights, self.terrain.as_deref(), p)
            .checked_add(height)?
            .checked_sub(body.pose.position.y)
    }
    /// Whether the body's current point (x, z) lies in this triangle, its height not judged (B12b: a body that
    /// walked on is told apart from one whose support changed).
    pub fn contains(&self, body: &Body) -> bool {
        let p = [
            i128::from(body.pose.position.x),
            i128::from(body.pose.position.z),
        ];
        (0..3).all(|k| orient(self.vertices[k], self.vertices[(k + 1) % 3], p) >= 0)
    }
    /// The numbers of its piece and its triangle on the prepared ground.
    pub(crate) fn numbers(&self) -> (u32, u32) {
        (self.piece, self.tri)
    }
    /// Returns the unchanged current body with only the certified target indices substituted. One whose floor came out at
    /// another height stays where it is too, but no longer at rest, so the mover steps it and brings it to its floor
    /// ([`WITH_FLOOR`], #11410).
    pub fn rebind(&self, body: &Body) -> Option<Body> {
        let Support::Surface { height, .. } = body.pose.support else {
            return None;
        };
        let off = self.permits(body).then(|| self.off(body, height))??;
        let mut linear = body.linear;
        if off != 0 && linear == Vec3::ZERO {
            linear.y = off.signum();
        }
        Some(Body {
            piece: self.piece,
            tri: self.tri,
            linear,
            ..*body
        })
    }
}

/// The walkable pieces of one node, in its frame, ready to walk on. Cheap to clone: the cut is shared (M15, #5514), so
/// the clock's, the planner's and the build check's towns hold one copy of each node's ground; a town that cuts a node
/// again ([`Surface::replace`]) copies that node's list of pieces and cells first, never a piece (M21, #5558), and
/// never writes through a shared one.
#[derive(Clone)]
pub struct Surface {
    pub node: Id,
    cut: Arc<Cut>,
}

type WalkTriangle = ((i64, i64), [[i128; 2]; 3]);

/// A bounded record of the ground tested by [`Surface::holds`]. The weak handle permits
/// a fast identity check without keeping the old terrain, pieces or cells alive.
#[derive(Default)]
pub struct WalkPatch {
    cut: std::sync::Weak<Cut>,
    area: Option<[i64; 4]>,
    triangles: Vec<WalkTriangle>,
}

impl WalkPatch {
    /// Extend the closed rectangle (µm, xz low then high) only if every earlier read
    /// still agrees. A different triangulation can force a new search. The cell matters
    /// at a boundary. Heights and links play no part in [`Surface::holds`].
    pub fn observe(&mut self, now: &Surface, mut area: [i64; 4]) -> bool {
        if let Some(old) = self.area {
            if self.cut.as_ptr() != Arc::as_ptr(&now.cut) {
                let Some(current) = now.walk_triangles(old) else {
                    return false;
                };
                if self.triangles != current {
                    return false;
                }
                self.cut = Arc::downgrade(&now.cut);
            }
            for i in 0..2 {
                area[i] = area[i].min(old[i]);
                area[i + 2] = area[i + 2].max(old[i + 2]);
            }
            if old == area {
                return true;
            }
        }
        let Some(current) = now.walk_triangles(area) else {
            return false;
        };
        self.triangles = current;
        self.cut = Arc::downgrade(&now.cut);
        self.area = Some(area);
        true
    }
}

/// A surface's pieces as cut, with what the mover finds in them. Each piece and each cell's list is shared on its own,
/// so a copy of the cut is a list of handles: a cut again writes only the pieces and cells it changes.
#[derive(Clone)]
struct Cut {
    pieces: Vec<Arc<PieceCut>>,
    /// The pieces whose bounds meet each 16 m cell.
    cells: BTreeMap<(i64, i64), Arc<Vec<u32>>>,
    headroom: Arc<crate::ground::Headroom>,
    /// The terrain under the open ground (N11a, #2735).
    terrain: Option<Arc<Terrain>>,
}

/// One piece of a surface as cut.
pub struct PieceCut {
    piece: Piece,
    /// Per triangle: its vertices counter-clockwise (µm, x and z), and the triangle across each edge `k` (vertex `k` to
    /// `k + 1`), or `NONE`.
    tris: Vec<Tri>,
    /// With the surface's terrain, per triangle, whether the triangle lies on it (each corner at the terrain's height
    /// there): such a triangle's heights are the terrain's own. Empty without a terrain.
    on: Vec<bool>,
}

impl PieceCut {
    /// `piece` with whether each of its triangles lies on the terrain, ready for [`Surface::replace`]: what of it takes
    /// time is done off the clock (#10130).
    pub fn of(piece: Piece, on: Vec<bool>) -> PieceCut {
        let tris = tris_of(&piece);
        PieceCut { piece, tris, on }
    }
}

impl Cut {
    /// Whether triangle `t` of piece `q` lies on the terrain, with the terrain.
    fn terrain_at(&self, q: u32, t: u32) -> Option<&Arc<Terrain>> {
        let on = self.pieces.get(q as usize)?.on.get(t as usize).copied();
        self.terrain.as_ref().filter(|_| on.unwrap_or(false))
    }
}

/// A surface's pieces, in order: what [`Surface::pieces`] gives.
#[derive(Clone, Copy)]
pub struct Pieces<'a>(&'a [Arc<PieceCut>]);

impl<'a> Pieces<'a> {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> PiecesIter<'a> {
        self.0.iter().map(piece_in as fn(&Arc<PieceCut>) -> &Piece)
    }
}

fn piece_in(c: &Arc<PieceCut>) -> &Piece {
    &c.piece
}

pub type PiecesIter<'a> =
    std::iter::Map<std::slice::Iter<'a, Arc<PieceCut>>, fn(&Arc<PieceCut>) -> &Piece>;

impl<'a> IntoIterator for Pieces<'a> {
    type Item = &'a Piece;
    type IntoIter = PiecesIter<'a>;
    fn into_iter(self) -> PiecesIter<'a> {
        self.iter()
    }
}

impl std::ops::Index<usize> for Pieces<'_> {
    type Output = Piece;
    fn index(&self, q: usize) -> &Piece {
        &self.0[q].piece
    }
}

impl std::fmt::Debug for Pieces<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// A body the mover owns: its pose and velocity (in its frame), and the piece and triangle it stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    /// Admitted stature, independent of the width class and the support offset.
    pub height_mm: i64,
    pub id: Id,
    pub pose: Pose,
    pub linear: Vec3,
    pub piece: u32,
    pub tri: u32,
}

impl Body {
    pub(crate) fn with_height(self, height_mm: i64) -> Self {
        Self { height_mm, ..self }
    }

    pub(crate) fn extent(&self) -> i64 {
        let offset = match self.pose.support {
            Support::Surface { height, .. } => height,
            _ => 0,
        };
        self.height_mm.saturating_mul(1000).saturating_add(offset)
    }
}

#[cfg(test)]
thread_local! {
    /// How often [`Surface::keeps`] asked for the nearest point.
    pub(crate) static NEAREST_ASKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many pieces [`Surface::nearest_within`] has read the triangles of, each time it read them.
    pub(crate) static PIECES_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn cell(v: i128) -> i64 {
    (v as i64).div_euclid(SQUARE * 1000)
}

/// A piece's triangles, counter-clockwise, with the triangle across each edge.
fn tris_of(pc: &Piece) -> Vec<Tri> {
    let um = |k: u32| {
        let v = pc.vertices[k as usize];
        [i128::from(v[0]) * 1000, i128::from(v[2]) * 1000]
    };
    let mut list = Vec::with_capacity(pc.triangles.len());
    let mut edges: BTreeMap<(u32, u32), (u32, usize)> = BTreeMap::new();
    for (t, tri) in pc.triangles.iter().enumerate() {
        let mut idx = *tri;
        if orient(um(idx[0]), um(idx[1]), um(idx[2])) < 0 {
            idx.swap(1, 2);
        }
        for k in 0..3 {
            edges.insert((idx[k], idx[(k + 1) % 3]), (t as u32, k));
        }
        list.push(([um(idx[0]), um(idx[1]), um(idx[2])], idx, [NONE; 3]));
    }
    for tr in list.iter_mut() {
        let idx = tr.1;
        for k in 0..3 {
            if let Some(&(o, _)) = edges.get(&(idx[(k + 1) % 3], idx[k])) {
                tr.2[k] = o;
            } else {
                let (a, b) = (tr.0[k], tr.0[(k + 1) % 3]);
                let on = |u: i128, v: i128| u == v && u % (i128::from(SQUARE) * 1000) == 0;
                if on(a[0], b[0]) || on(a[1], b[1]) {
                    tr.2[k] = SEAM;
                }
            }
        }
    }
    list
}

/// Lists piece `q`, of the triangles `tris`, in each cell of `cells` it is in.
fn list_in(cells: &mut BTreeMap<(i64, i64), Arc<Vec<u32>>>, q: u32, tris: &[Tri]) {
    for at in cells_of(tris) {
        Arc::make_mut(cells.entry(at).or_default()).push(q);
    }
}

/// The cells a piece of these triangles is listed in: all that their box meets.
fn cells_of(tris: &[Tri]) -> Vec<(i64, i64)> {
    let (mut lo, mut hi) = ([i128::MAX; 2], [i128::MIN; 2]);
    for (v, ..) in tris {
        for p in v {
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
    }
    if tris.is_empty() {
        return Vec::new();
    }
    (cell(lo[0])..=cell(hi[0]))
        .flat_map(|i| (cell(lo[1])..=cell(hi[1])).map(move |j| (i, j)))
        .collect()
}

impl Surface {
    /// The pieces of node `node` (one floor's patch, or every square of the open ground), in its frame.
    pub fn new(node: Id, pieces: Vec<Piece>) -> Surface {
        let mut cells = BTreeMap::new();
        let pieces = (pieces.into_iter().enumerate())
            .map(|(q, piece)| {
                let cut = PieceCut::of(piece, Vec::new());
                list_in(&mut cells, q as u32, &cut.tris);
                Arc::new(cut)
            })
            .collect();
        Surface {
            node,
            cut: Arc::new(Cut {
                pieces,
                cells,
                terrain: None,
                headroom: Default::default(),
            }),
        }
    }

    /// Placement by the same mover, retaining the admitted support offset above its surface.
    pub fn place_built(
        &self,
        id: Id,
        frame: Frame,
        at: Vec3,
        orientation: Quat,
        build: replica::kinds::sizes::Build,
    ) -> R<Body> {
        let mut body = self.place(id, frame, at, orientation)?;
        body.pose.position.y = body
            .pose
            .position
            .y
            .checked_add(build.hover_mm.checked_mul(1000).ok_or_else(|| Refusal {
                name: "out-of-range",
                detail: "support height".into(),
            })?)
            .ok_or_else(|| Refusal {
                name: "out-of-range",
                detail: "support height".into(),
            })?;
        body.pose.support = build.support(self.node);
        body.height_mm = build.height_mm;
        self.check_headroom(&body, at)?;
        Ok(body)
    }

    /// The same placement for crossing admission, an alternate end, and
    /// the controller's landing, with the travelling body's own clearance.
    pub(crate) fn land(&self, body: &Body, at: Vec3) -> R<Body> {
        use replica::kinds::sizes::Build;
        let height = match body.pose.support {
            Support::Surface { height, .. } => height,
            _ => 0,
        };
        let frame = Frame {
            node: self.node,
            slot: None,
        };
        let build = Build {
            height_mm: body.height_mm,
            hover_mm: height / 1000,
            ..Build::STANDARD
        };
        self.place_built(body.id, frame, at, body.pose.orientation, build)
    }

    pub(crate) fn set_headroom(&mut self, h: &Arc<crate::ground::Headroom>) {
        Arc::make_mut(&mut self.cut).headroom = Arc::clone(h);
    }

    /// What lies loose underfoot on the squares that meet `bb`, farther than `off` from what stands (µm):
    /// [`crate::ground::Headroom::lying`].
    pub(crate) fn lying(&self, bb: [i64; 4], off: i64) -> Vec<[crate::ground::scene::Xz; 4]> {
        self.cut.headroom.lying(bb, off)
    }

    pub(crate) fn check_headroom(&self, body: &Body, end: Vec3) -> R<()> {
        let start = body.pose.position;
        if !self.cut.headroom.permits(
            self.cut.terrain.as_deref(),
            body.extent(),
            [start.x, start.z],
            [end.x, end.z],
        ) {
            return refuse(NO_HEADROOM, "not enough headroom");
        }
        Ok(())
    }

    /// Whether nothing hangs too low for `body` on the straight way from `a` to `b` (#8145).
    pub fn head_clear(&self, body: &Body, a: Vec3, b: Vec3) -> bool {
        let terrain = self.cut.terrain.as_deref();
        let (a, b) = ([a.x, a.z], [b.x, b.z]);
        self.cut.headroom.permits(terrain, body.extent(), a, b)
    }

    /// Whether the ground carries `body` straight from where it stands to `to` (x and z, µm) with headroom all the way:
    /// the walk a step first tries ends on that very point, before a slope shortens it ([`Surface::step`]). On level
    /// ground a step of that length ends there too, or neither does.
    pub fn leads_to(&self, body: &Body, to: [i64; 2]) -> bool {
        let p = body.pose.position;
        let end = [i128::from(to[0]), i128::from(to[1])];
        let from = [i128::from(p.x), i128::from(p.z)];
        matches!(body.pose.support, Support::Surface { surface, .. } if surface == self.node)
            && self.walk(body.piece, body.tri, from, end).2 == end
            && self
                .check_headroom(body, Vec3::new(to[0], p.y, to[1]))
                .is_ok()
    }

    /// The outlines about `bb` (µm), grown by its radius, of what hangs too low for `body` alone:
    /// [`crate::ground::Headroom::low`].
    pub(crate) fn low_over(&self, body: &Body, bb: [i64; 4]) -> Vec<Vec<crate::ground::scene::Xz>> {
        let terrain = self.cut.terrain.as_deref();
        self.cut.headroom.low(terrain, body.extent(), bb)
    }

    /// Refused where something hangs too low for `body` over `at` itself, wherever it stands now (#9691).
    pub(crate) fn check_headroom_at(&self, body: &Body, at: Vec3) -> R<()> {
        let mut there = *body;
        there.pose.position = at;
        self.check_headroom(&there, at)
    }

    /// Replaces the pieces `drop` with `add` (G3b, #3449: the open ground's squares cut again after a change): the
    /// dropped pieces are left empty, so no body stands on them and every other piece keeps its number; the new ones
    /// follow the last, in their order. Returns the first new piece's number.
    pub fn replace(&mut self, drop: &[u32], add: Vec<Arc<PieceCut>>) -> u32 {
        let c = Arc::make_mut(&mut self.cut);
        for &q in drop {
            let Some(pc) = c.pieces.get_mut(q as usize) else {
                continue;
            };
            // It leaves the cells it is listed in, not looked for in every cell of the ground (#10541).
            for at in cells_of(&pc.tris) {
                if let Some(list) = c.cells.get_mut(&at) {
                    Arc::make_mut(list).retain(|p| *p != q);
                }
            }
            // A piece of its own, empty, so one another surface shares is not copied only to be emptied.
            *pc = Arc::new(PieceCut {
                piece: Piece {
                    outline: Vec::new(),
                    vertices: Vec::new(),
                    triangles: Vec::new(),
                    ground: pc.piece.ground,
                },
                tris: Vec::new(),
                on: Vec::new(),
            });
        }
        let first = c.pieces.len() as u32;
        for (k, piece) in add.into_iter().enumerate() {
            list_in(&mut c.cells, first + k as u32, &piece.tris);
            c.pieces.push(piece);
        }
        first
    }

    /// The same surface on terrain `t` (the open ground's, `crate::ground::OpenGround::terrain`): inside a triangle
    /// that `on` marks (per piece, per triangle: `crate::ground::OpenGround::on_terrain`), the height is the
    /// terrain's, read at the point, the covers' tops included (a pier over water stands at its top, #5984); elsewhere
    /// (open water at its level, a floor) it is the triangle's.
    pub fn on_terrain(self, t: Terrain, on: Vec<Vec<bool>>) -> Surface {
        self.on_terrain_shared(Arc::new(t), on)
    }

    /// Stands it on terrain `t` in place of the one it had, each piece's flags kept (#8366: new tiles under the open
    /// ground). A surface with no terrain is left as it is.
    pub fn retop(&mut self, t: Arc<Terrain>) {
        if self
            .cut
            .terrain
            .as_ref()
            .is_some_and(|old| !Arc::ptr_eq(old, &t))
        {
            Arc::make_mut(&mut self.cut).terrain = Some(t);
        }
    }

    /// Uses the authoritative immutable terrain without cloning its tile storage.
    pub fn on_terrain_shared(mut self, t: Arc<Terrain>, on: Vec<Vec<bool>>) -> Surface {
        let c = Arc::make_mut(&mut self.cut);
        c.terrain = Some(t);
        let mut on = on.into_iter();
        for pc in &mut c.pieces {
            let flags = on.next().unwrap_or_default();
            match Arc::get_mut(pc) {
                Some(pc) => pc.on = flags,
                None => {
                    *pc = Arc::new(PieceCut {
                        piece: pc.piece.clone(),
                        tris: pc.tris.clone(),
                        on: flags,
                    })
                }
            }
        }
        self
    }

    pub fn pieces(&self) -> Pieces<'_> {
        Pieces(&self.cut.pieces)
    }

    /// Whether `other` holds this very cut, not a copy (M15's tests).
    #[cfg(test)]
    pub(crate) fn same_cut(&self, other: &Surface) -> bool {
        Arc::ptr_eq(&self.cut, &other.cut)
    }

    /// Whether `p` (µm, x and z) lies in triangle `t` of piece `q`, its edges included.
    pub fn inside(&self, q: u32, t: u32, p: [i64; 2]) -> bool {
        let Some((v, ..)) = self
            .cut
            .pieces
            .get(q as usize)
            .and_then(|l| l.tris.get(t as usize))
        else {
            return false;
        };
        let p = [i128::from(p[0]), i128::from(p[1])];
        (0..3).all(|k| orient(v[k], v[(k + 1) % 3], p) >= 0)
    }

    fn walk_triangles(&self, area: [i64; 4]) -> Option<Vec<WalkTriangle>> {
        let lo = |i: usize| cell(area[i].into());
        let hi = |i: usize| cell(area[i + 2].into());
        if (0..2).any(|i| hi(i) - lo(i) > 8) {
            return None;
        }
        let mut list = Vec::new();
        for x in lo(0)..=hi(0) {
            for z in lo(1)..=hi(1) {
                let at = (x, z);
                for &k in self.cut.cells.get(&at).into_iter().flat_map(|ks| ks.iter()) {
                    for (v, ..) in &self.cut.pieces[k as usize].tris {
                        if (0..2).all(|i| {
                            v.iter().any(|p| p[i] >= i128::from(area[i]))
                                && v.iter().any(|p| p[i] <= i128::from(area[i + 2]))
                        }) {
                            if list.len() == 1024 {
                                return None;
                            }
                            list.push((at, *v));
                        }
                    }
                }
            }
        }
        list.sort_unstable();
        list.dedup();
        Some(list)
    }

    /// Whether `p` (µm, x and z) lies in a triangle of more than no area, its edges included, found through the
    /// cells: when it does, `crate::ground::exits::piece_of` finds a piece holding it too (the same triangles, the same
    /// test), without reading every triangle of the surface.
    pub fn holds(&self, p: [i64; 2]) -> bool {
        let p = [i128::from(p[0]), i128::from(p[1])];
        let Some(qs) = self.cut.cells.get(&(cell(p[0]), cell(p[1]))) else {
            return false;
        };
        qs.iter().any(|&q| {
            self.cut.pieces[q as usize].tris.iter().any(|(v, ..)| {
                orient(v[0], v[1], v[2]) != 0
                    && (0..3).all(|k| orient(v[k], v[(k + 1) % 3], p) >= 0)
            })
        })
    }

    /// The nearest legal point to `at` and its piece, as [`exits::nearest`] gives them.
    pub fn nearest(&self, at: Vec3) -> Option<(u32, Vec3)> {
        self.nearest_where(at, &|_| true)
    }

    /// What [`exits::nearest_where`] gives for all of this surface's pieces, found from those about `at` (#10197): the
    /// clock asks it where a walk out of a door stands on the open ground, and that is as large as the world.
    ///
    /// The cells about `at` are read, then those twice as far out. A piece none of the cells read has is farther off
    /// than they reach, so a point nearer than that is the nearest of all, and the first of several as near.
    pub fn nearest_where(&self, at: Vec3, ok: &dyn Fn(Vec3) -> bool) -> Option<(u32, Vec3)> {
        self.nearest_within(at, i64::MAX, ok)
    }

    /// [`Self::nearest_where`] for a caller that takes no point farther than `most` (µm) from `at`: the search ends
    /// there. A point is up to 1.5 mm off the edge it was found by, so one a little farther than `most` can still come:
    /// the caller's own bound stays its own.
    pub fn nearest_within(
        &self,
        at: Vec3,
        most: i64,
        ok: &dyn Fn(Vec3) -> bool,
    ) -> Option<(u32, Vec3)> {
        let last = (i128::from(most) + 2_000).pow(2);
        let (i, j) = (cell(at.x.into()), cell(at.z.into()));
        let Cut { pieces, cells, .. } = &*self.cut;
        let numbered = |q: u32| (q, &pieces[q as usize].piece);
        let mut skip = Vec::new();
        let mut own = cells.get(&(i, j)).into_iter().flat_map(|qs| qs.iter());
        if let Some(&q) = own.find(|&&q| exits::piece_of([numbered(q).1], at).is_some()) {
            if ok(at) {
                return Some((q, at));
            }
            skip.push(q);
        }
        let mut out = 1;
        loop {
            // As many cells as there are, or more: every piece then.
            let all = (2 * out + 1) * (2 * out + 1) >= cells.len() as i64;
            let read: Vec<u32> = if all {
                (0..pieces.len() as u32).collect()
            } else {
                let columns =
                    (i - out..=i + out).flat_map(|i| cells.range((i, j - out)..=(i, j + out)));
                let of: BTreeSet<u32> = columns.flat_map(|(_, qs)| qs.iter().copied()).collect();
                of.into_iter().collect()
            };
            let off = |skip: &[u32]| {
                #[cfg(test)]
                PIECES_READ.set(PIECES_READ.get() + read.len());
                exits::nearest_off(read.iter().map(|&q| numbered(q)), at, skip)
            };
            let reach = (i128::from(out) * i128::from(SQUARE) * 1000).pow(2);
            while let Some((d, q, p)) = off(&skip)
                && (all || d <= reach)
                && d <= last
            {
                if ok(p) {
                    return Some((q, p));
                }
                skip.push(q);
            }
            if all || last <= reach {
                return None;
            }
            out *= 2;
        }
    }

    /// Whether `crate::ground::exits::nearest` gives `at` back: a triangle holds it, or it is a triangle's centre as
    /// rounded to whole µm, which can lie just off a very thin one. Off every triangle `nearest` gives no other point
    /// of its own, so only for such a centre is it asked: elsewhere off the ground the answer is no from the point's own
    /// cell.
    pub fn keeps(&self, at: Vec3) -> bool {
        self.holds([at.x, at.z])
            || self.centres([i128::from(at.x), i128::from(at.z)]) && {
                #[cfg(test)]
                NEAREST_ASKED.set(NEAREST_ASKED.get() + 1);
                self.nearest(at).is_some_and(|(_, p)| p == at)
            }
    }

    /// Whether `p` is the rounded centre of a triangle. A centre lies within its triangle's least and most along each
    /// axis, rounded too, so the cell it is in has the triangle's piece.
    fn centres(&self, p: [i128; 2]) -> bool {
        let qs = self.cut.cells.get(&(cell(p[0]), cell(p[1])));
        qs.into_iter()
            .flat_map(|qs| qs.iter())
            .flat_map(|&q| &self.cut.pieces[q as usize].tris)
            .any(|(v, ..)| (0..2).all(|k| (v[0][k] + v[1][k] + v[2][k]) / 3 == p[k]))
    }

    /// Where the ground ends in the 16 m square `at` or on its border: each edge of it, µm, that no other of its
    /// triangles lies along on the other side. The ground is on the left of an edge, from its first end to its second.
    /// Two pieces that meet at a slant with corners of their own there leave the edge in: it is never left out wrongly.
    pub fn edges(&self, at: (i64, i64)) -> Vec<[[i64; 2]; 2]> {
        // A piece is listed in the square its far border lies on, but not in the one before its near border.
        let about = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, z)| (at.0 + x, at.1 + z));
        let pieces: std::collections::BTreeSet<u32> = (about.iter())
            .filter_map(|c| self.cut.cells.get(c))
            .flat_map(|qs| qs.iter().copied())
            .collect();
        let side = i128::from(SQUARE) * 1000;
        let (lo, hi) = (
            [i128::from(at.0) * side, i128::from(at.1) * side],
            [i128::from(at.0 + 1) * side, i128::from(at.1 + 1) * side],
        );
        // By the line an edge lies on where that is straight across or along, each with the way it runs; else by its ends.
        type Run = (i128, i128, bool);
        let mut lines: BTreeMap<(usize, i128), Vec<Run>> = BTreeMap::new();
        let mut slant: std::collections::BTreeSet<[[i128; 2]; 2]> = Default::default();
        for q in pieces {
            let tris = &self.cut.pieces[q as usize].tris;
            let flat = |(v, ..): &Tri| orient(v[0], v[1], v[2]) == 0;
            for (v, _, across) in tris.iter().filter(|t| !flat(t)) {
                // One that has no area is no ground on the other side.
                let ends = |&k: &usize| tris.get(across[k] as usize).is_none_or(flat);
                for k in (0..3).filter(ends) {
                    let (a, b) = (v[k], v[(k + 1) % 3]);
                    let meets = |i: usize| a[i].max(b[i]) >= lo[i] && a[i].min(b[i]) <= hi[i];
                    if !(meets(0) && meets(1)) {
                        continue;
                    }
                    match (0..2).find(|&i| a[i] == b[i]) {
                        Some(i) => {
                            let (from, to) = (a[1 - i], b[1 - i]);
                            let run = (from.min(to), from.max(to), from < to);
                            lines.entry((i, a[i])).or_default().push(run);
                        }
                        None => {
                            slant.insert([a, b]);
                        }
                    }
                }
            }
        }
        let um = |p: [i128; 2]| p.map(|v| v as i64);
        let mut out: Vec<[[i64; 2]; 2]> = (slant.iter())
            .filter(|&&[a, b]| !slant.contains(&[b, a]))
            .map(|&[a, b]| [um(a), um(b)])
            .collect();
        for ((i, on), runs) in lines {
            let mut ends: Vec<i128> = runs.iter().flat_map(|r| [r.0, r.1]).collect();
            ends.sort_unstable();
            ends.dedup();
            for w in ends.windows(2) {
                let runs_so = |up: bool| {
                    let over = |r: &&Run| r.2 == up && r.0 <= w[0] && w[1] <= r.1;
                    runs.iter().any(|r| over(&r))
                };
                let (up, down) = (runs_so(true), runs_so(false));
                if up == down {
                    continue;
                }
                let end = |v: i128| um(if i == 0 { [on, v] } else { [v, on] });
                let ends = if up { [w[0], w[1]] } else { [w[1], w[0]] };
                out.push(ends.map(end));
            }
        }
        out
    }

    /// The piece and triangle holding `p`, other than piece `not`.
    fn locate(&self, p: [i128; 2], not: u32) -> Option<(u32, u32)> {
        let qs = self.cut.cells.get(&(cell(p[0]), cell(p[1])))?;
        qs.iter().filter(|&&q| q != not).find_map(|&q| {
            self.cut.pieces[q as usize]
                .tris
                .iter()
                .position(|(v, ..)| (0..3).all(|k| orient(v[k], v[(k + 1) % 3], p) >= 0))
                .map(|t| (q, t as u32))
        })
    }

    /// The piece and triangle, other than piece `not`, that a walk from `p` toward `to` enters: it holds `p`, and on
    /// every edge `p` lies on, `to` is on its side. At a corner several squares hold `p`; only this one is ahead.
    fn enter(&self, p: [i128; 2], to: [i128; 2], not: u32) -> Option<(u32, u32)> {
        let qs = self.cut.cells.get(&(cell(p[0]), cell(p[1])))?;
        qs.iter().filter(|&&q| q != not).find_map(|&q| {
            self.cut.pieces[q as usize]
                .tris
                .iter()
                .position(|(v, ..)| {
                    (0..3).all(|k| {
                        let (a, b) = (v[k], v[(k + 1) % 3]);
                        let o = orient(a, b, p);
                        o > 0 || (o == 0 && orient(a, b, to) >= 0)
                    })
                })
                .map(|t| (q, t as u32))
        })
    }

    /// The surface's height at `p` in triangle `t` of piece `q`, µm.
    fn height(&self, q: u32, t: u32, p: [i128; 2]) -> i64 {
        let (v, idx, _) = &self.cut.pieces[q as usize].tris[t as usize];
        let heights = std::array::from_fn(|k| {
            i128::from(self.cut.pieces[q as usize].piece.vertices[idx[k] as usize][1]) * 1000
        });
        let terrain = self.cut.terrain_at(q, t).map(Arc::as_ref);
        triangle_height(v, heights, terrain, p)
    }

    /// Captures a fixed triangle, retaining only its authoritative terrain handle: one lookup.
    pub fn rebind_triangle(&self, q: u32, t: u32, piece_offset: u32) -> R<RebindTriangle> {
        let Some((v, idx, _)) = self
            .cut
            .pieces
            .get(q as usize)
            .and_then(|l| l.tris.get(t as usize))
        else {
            return refuse("edit.body-stale", crate::controller::GROUND_CHANGED);
        };
        if orient(v[0], v[1], v[2]) <= 0 {
            return refuse("edit.body-stale", crate::controller::GROUND_CHANGED);
        }
        let piece = q.checked_add(piece_offset).ok_or_else(|| Refusal {
            name: "out-of-range",
            detail: "piece index".into(),
        })?;
        Ok(RebindTriangle {
            piece,
            tri: t,
            node: self.node,
            vertices: *v,
            heights: std::array::from_fn(|k| {
                i128::from(self.cut.pieces[q as usize].piece.vertices[idx[k] as usize][1]) * 1000
            }),
            terrain: self.cut.terrain_at(q, t).cloned(),
            headroom: Arc::clone(&self.cut.headroom),
        })
    }

    /// A body standing at `at` (its frame's position, µm) on this surface, at rest: `off-surface` when no piece
    /// holds it.
    pub fn place(&self, id: Id, frame: Frame, at: Vec3, orientation: Quat) -> R<Body> {
        let p = [i128::from(at.x), i128::from(at.z)];
        let Some((q, t)) = self.locate(p, NONE) else {
            return refuse("off-surface", format!("({}, {}) µm", at.x, at.z));
        };
        Ok(Body {
            height_mm: replica::kinds::sizes::Build::STANDARD.height_mm,
            id,
            pose: Pose {
                frame,
                position: Vec3::new(at.x, self.height(q, t, p), at.z),
                orientation,
                support: Support::Surface {
                    surface: self.node,
                    height: 0,
                },
            },
            linear: Vec3::ZERO,
            piece: q,
            tri: t,
        })
    }

    /// Certifies continuous support for this exact level chord, without changing the body.
    /// The caller must use the surface selected for the body's admitted build. The frame,
    /// support offset and both endpoint heights remain exact; edges never slide here.
    pub fn check_level_chord(&self, body: &Body, end: Vec3) -> R<()> {
        let Support::Surface { surface, height } = body.pose.support else {
            return refuse("level-chord.unsupported", "body has no surface support");
        };
        if surface != self.node
            || body.pose.frame.node != self.node
            || body.pose.frame.slot.is_some()
        {
            return refuse(
                "level-chord.unsupported",
                "frame or support does not name this surface",
            );
        }
        self.check_headroom(body, end)?;
        let start = body.pose.position;
        let from = [i128::from(start.x), i128::from(start.z)];
        let to = [i128::from(end.x), i128::from(end.z)];
        let Some(y) = start.y.checked_sub(height) else {
            return refuse(
                "level-chord.unsupported",
                "support height is not representable",
            );
        };
        if end.y != start.y
            || !self.inside(body.piece, body.tri, [start.x, start.z])
            || self.height(body.piece, body.tri, from) != y
        {
            return refuse(
                "level-chord.unsupported",
                "start or endpoint changed support height",
            );
        }
        if !self.holds([end.x, end.z]) {
            return refuse("level-chord.unsupported", "endpoint is outside the surface");
        }
        let mut crossed = Vec::new();
        let check = |q: u32, t: u32| {
            let (v, idx, _) = &self.cut.pieces[q as usize].tris[t as usize];
            if orient(v[0], v[1], v[2]) <= 0 {
                return false;
            }
            crossed.push(*v);
            if let Some(terrain) = self.cut.terrain_at(q, t) {
                return terrain.check_level_chord(from, to, v, y);
            }
            // A plane's height along a line is affine: equality at both ends proves
            // every point in each traversed triangle, without rounding the plane.
            [from, to].iter().all(|&p| {
                let mut sum = Some(0i128);
                for k in 0..3 {
                    let weight = orient(v[(k + 1) % 3], v[(k + 2) % 3], p);
                    let delta =
                        i128::from(self.cut.pieces[q as usize].piece.vertices[idx[k] as usize][1])
                            * 1000
                            - i128::from(y);
                    sum =
                        sum.and_then(|s| weight.checked_mul(delta).and_then(|w| s.checked_add(w)));
                }
                sum == Some(0)
            })
        };
        match self.walk_checked(body.piece, body.tri, from, to, check, false) {
            Some((q, t, p))
                if p == to
                    && self.height(q, t, p) == y
                    && crate::ground::scene::chord_covered(from, to, &crossed) =>
            {
                Ok(())
            }
            _ => refuse(
                "level-chord.unsupported",
                "chord lacks continuous level support",
            ),
        }
    }

    /// Walks from `p` (in triangle `t` of piece `q`) toward `target`: where it ends, in which piece and triangle.
    fn walk(&self, q: u32, t: u32, from: [i128; 2], to: [i128; 2]) -> (u32, u32, [i128; 2]) {
        self.walk_checked(q, t, from, to, |_, _| true, true)
            .expect("ordinary traversal does not refuse")
    }

    fn walk_checked(
        &self,
        mut q: u32,
        mut t: u32,
        from: [i128; 2],
        to: [i128; 2],
        mut check: impl FnMut(u32, u32) -> bool,
        slide: bool,
    ) -> Option<(u32, u32, [i128; 2])> {
        let (mut p, mut target) = (from, to);
        let mut legal = (q, t, p);
        let mut entry: Option<usize> = None;
        let mut passes = 0;
        let mut steps = 0;
        loop {
            steps += 1;
            if steps > WALK {
                return Some(legal);
            }
            if !check(q, t) {
                return None;
            }
            let (v, _, adj) = &self.cut.pieces[q as usize].tris[t as usize];
            let out: Vec<usize> = (0..3)
                .filter(|&k| orient(v[k], v[(k + 1) % 3], target) < 0)
                .collect();
            if out.is_empty() {
                return Some((q, t, target));
            }
            // The edge the line leaves by: the only one the target is past, or, of the two that meet at the corner
            // opposite the edge it came in by, the one on that corner's side of the line.
            let k = match (entry, out.as_slice()) {
                (_, [k]) => *k,
                _ => {
                    let apex = match entry {
                        Some(e) => (e + 2) % 3,
                        None => {
                            let (a, b) = (out[0], out[1]);
                            if (a + 1) % 3 == b { b } else { a }
                        }
                    };
                    let s = orient(p, target, v[apex]);
                    // The edge ending at the apex when the apex is left of the line (or on it), else the one from it.
                    let k = if s >= 0 { (apex + 2) % 3 } else { apex };
                    if out.contains(&k) { k } else { out[0] }
                }
            };
            let (a, b) = (v[k], v[(k + 1) % 3]);
            if adj[k] < SEAM {
                let n = adj[k];
                entry = (0..3).find(|&e| self.cut.pieces[q as usize].tris[n as usize].2[e] == t);
                t = n;
                continue;
            }
            // The piece's edge: where the line meets it, rounded toward where the walk stands, and just past it.
            let (op, ot) = (orient(a, b, p).max(0), orient(a, b, target));
            let den = op - ot;
            let at = |round_out: bool| -> [i128; 2] {
                let mut c = [0i128; 2];
                for i in 0..2 {
                    let n = (target[i] - p[i]) * op;
                    let f = if round_out {
                        // Away from p: up in magnitude.
                        (n.abs() + den - 1) / den * n.signum()
                    } else {
                        n / den
                    };
                    c[i] = p[i] + f;
                }
                c
            };
            let c = at(false);
            if !(0..3).all(|e| orient(v[e], v[(e + 1) % 3], c) >= 0) {
                return Some(legal);
            }
            legal = (q, t, c);
            let past = at(true);
            if let Some((nq, nt)) = (adj[k] == SEAM)
                .then(|| self.enter(past, target, q))
                .flatten()
            {
                (q, t, p) = (nq, nt, past);
                legal = (q, t, p);
                entry = None;
                continue;
            }
            if !slide {
                return None;
            }
            passes += 1;
            if passes > PASSES {
                return Some(legal);
            }
            // Slide: the rest of the move along the edge, kept on the piece's side of it.
            let (e, rest) = (
                [b[0] - a[0], b[1] - a[1]],
                [target[0] - c[0], target[1] - c[1]],
            );
            let ee = e[0] * e[0] + e[1] * e[1];
            let dot = rest[0] * e[0] + rest[1] * e[1];
            let mut s = [c[0] + dot * e[0] / ee, c[1] + dot * e[1] / ee];
            let inward = [-e[1].signum(), e[0].signum()];
            let mut nudge = 0;
            while orient(a, b, s) < 0 && nudge < 4 {
                s = [s[0] + inward[0], s[1] + inward[1]];
                nudge += 1;
            }
            if s == c || orient(a, b, s) < 0 {
                return Some(legal);
            }
            p = c;
            target = s;
            entry = None;
        }
    }

    /// [`Surface::step`] of a body that walks (#8145): where that step is refused for something too low for its head, the
    /// step along that thing's edge, as one into a wall goes along the wall. It is a step like any other, held to the same
    /// room over it, and no longer than what was asked. Where less than half of that is left, more at the edge than along
    /// it or in a corner, the body stands and the step is refused as before: it would creep, and its walk not end. Only
    /// the few ways that keep most of it ([`WAYS`]) are walked. A dry run asks [`Surface::step`]: a line under something is
    /// not clear, whatever leads along it.
    ///
    /// Who chose `input` kept clear of everybody near by the step it asked for, not by the one along the edge. Of each
    /// such step `keeps` is asked, with where the step asked for would have ended (x, z) and where this one does: it is
    /// taken only on a yes.
    pub fn step_beside(
        &self,
        body: &mut Body,
        input: ControllerInput,
        dt: Micros,
        at: Micros,
        keeps: &dyn Fn([i64; 2], [i64; 2]) -> bool,
    ) -> R<Option<HandOff>> {
        let refused = match self.step(body, input, dt, at) {
            Err(r) if r.name == NO_HEADROOM => r,
            done => return done,
        };
        let (p, v, t) = (body.pose.position, input.velocity, i128::from(dt));
        let to = |p: i64, v: i64| i128::from(p) + div_round(i128::from(v) * t, 1_000_000);
        let (a, b) = (
            [i128::from(p.x), i128::from(p.z)],
            [to(p.x, v.x), to(p.z, v.z)],
        );
        let fit = |v: i128| i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX });
        let bb = [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[0].max(b[0]),
            a[1].max(b[1]),
        ];
        let point = |[x, z]: [i64; 2]| [i128::from(x), i128::from(z)];
        let dot = |a: [i128; 2], b: [i128; 2]| a[0] * b[0] + a[1] * b[1];
        let of = |w: Vec3| [w.x, w.z].map(i128::from);
        // At least half as long as what was asked: a shorter one is refused below.
        let half = |w: &Vec3| 4 * dot(of(*w), of(*w)) >= dot(of(v), of(v));
        let mut ways: Vec<Vec3> = Vec::new();
        for ring in self.low_over(body, bb.map(fit)) {
            let n = ring.len();
            let edges = (0..n).map(|k| [point(ring[k]), point(ring[(k + 1) % n])]);
            ways.extend(edges.filter_map(|e| along(e, (a, b), v, t)).filter(half));
        }
        // The one that keeps most of the move; equals by their numbers, never by the order the outlines came in.
        let asked = [b[0] - a[0], b[1] - a[1]];
        let kept = |w: &Vec3| dot(of(*w), asked);
        ways.sort_unstable_by_key(|w| (std::cmp::Reverse(kept(w)), w.x, w.z));
        ways.dedup();
        for velocity in ways.into_iter().take(WAYS) {
            let mut moved = *body;
            let beside = ControllerInput { velocity, ..input };
            let Ok(sample) = self.step(&mut moved, beside, dt, at) else {
                continue;
            };
            let q = moved.pose.position;
            let went = [q.x - p.x, q.z - p.z].map(i128::from);
            if dot(went, asked) > 0
                && 4 * dot(went, went) >= dot(asked, asked)
                && keeps(b.map(fit), [q.x, q.z])
            {
                *body = moved;
                return Ok(sample);
            }
        }
        Err(refused)
    }

    /// One tick of walking: `body` moves by `input` for `dt` µs, ending at world time `at`. Returns T6's motion
    /// sample when its pose or velocity changed, and nothing when neither did.
    pub fn step(
        &self,
        body: &mut Body,
        input: ControllerInput,
        dt: Micros,
        at: Micros,
    ) -> R<Option<HandOff>> {
        let Mode::Surface = input.mode;
        if dt <= 0 {
            return refuse("tick-not-positive", format!("{dt} µs"));
        }
        if !matches!(body.pose.support, Support::Surface { surface, .. } if surface == self.node) {
            return refuse(
                "support-not-this-surface",
                "the body stands on another surface",
            );
        }
        let (dt, m) = (i128::from(dt), 1_000_000i128);
        let p = [
            i128::from(body.pose.position.x),
            i128::from(body.pose.position.z),
        ];
        let want = [
            div_round(i128::from(input.velocity.x) * dt, m),
            div_round(i128::from(input.velocity.z) * dt, m),
        ];
        let (mut q, mut t, mut e) = if want == [0, 0] {
            (body.piece, body.tri, p)
        } else {
            self.walk(body.piece, body.tri, p, [p[0] + want[0], p[1] + want[1]])
        };
        let offset = match body.pose.support {
            Support::Surface { height, .. } => i128::from(height),
            Support::Slot | Support::Volume { .. } | Support::Track | Support::None => 0,
        };
        let mut y = i128::from(self.height(q, t, e)) + offset;
        // One who stands is brought to a floor that came out at another height a little each tick (#11410).
        if want == [0, 0] {
            let (old, most) = (
                i128::from(body.pose.position.y),
                i128::from(WITH_FLOOR) * dt / m,
            );
            y = y.clamp(old - most, old + most);
        }
        // Speed is along the surface (N11a, #2735): on a slope the move is walked again, shortened by the cosine of
        // the line just walked (its length on the plan over its length on the surface), once.
        let dy = y - i128::from(body.pose.position.y);
        if dy != 0 && want != [0, 0] {
            let (hx, hz) = (e[0] - p[0], e[1] - p[1]);
            let h2 = hx * hx + hz * hz;
            let (h, l) = (h2.isqrt(), (h2 + dy * dy).isqrt());
            if h > 0 {
                let w = [div_round(want[0] * h, l), div_round(want[1] * h, l)];
                (q, t, e) = self.walk(body.piece, body.tri, p, [p[0] + w[0], p[1] + w[1]]);
                y = i128::from(self.height(q, t, e)) + offset;
                // At a top's edge (a step onto ground cover, not a slope) the walk again still climbs the whole rise,
                // so the move on the surface would be longer than the speed allows (#6817: 73 mm a tick onto a path
                // 40 mm up): it is walked a third time, across what the tick's reach leaves after the rise. On an even
                // slope the second walk is within the reach and this never runs; where a slope eases within the tick
                // (a crest) it may, and keeps that tick within the speed too. A rise past the reach is still climbed in
                // the tick (#6816).
                let reach = (want[0] * want[0] + want[1] * want[1]).isqrt();
                let rise = y - i128::from(body.pose.position.y);
                let (hx, hz) = (e[0] - p[0], e[1] - p[1]);
                let len = (hx * hx + hz * hz + rise * rise).isqrt();
                if len * 1000 > reach * 1001 && rise.abs() < reach {
                    let across = (reach * reach - rise * rise).isqrt();
                    let w = [
                        div_round(want[0] * across, reach),
                        div_round(want[1] * across, reach),
                    ];
                    (q, t, e) = self.walk(body.piece, body.tri, p, [p[0] + w[0], p[1] + w[1]]);
                    y = i128::from(self.height(q, t, e)) + offset;
                }
            }
        }
        let fit = |v: i128| i64::try_from(v).map_err(|_| ());
        let (Ok(x), Ok(z)) = (fit(e[0]), fit(e[1])) else {
            return refuse("out-of-range", "a position past 64 bits");
        };
        let position = Vec3::new(x, y as i64, z);
        self.check_headroom(body, position)?;
        let old = body.pose.position;
        let v = |d: i128| fit(div_round(d * m, dt)).unwrap_or(0);
        let linear = Vec3::new(v(e[0] - p[0]), v(y - i128::from(old.y)), v(e[1] - p[1]));
        let changed = position != old || linear != body.linear;
        body.pose.position = position;
        body.linear = linear;
        body.piece = q;
        body.tri = t;
        Ok(changed.then_some(HandOff {
            node: body.id,
            at,
            from: Owner::Mover,
            to: Owner::Mover,
            pose: body.pose,
            linear,
            angular: Vec3::ZERO,
        }))
    }
}

/// The body crosses into `frame` onto `to` (another node's surface) at world time `at`: T4's hand-off keeps its
/// motion in the root frame, and T1's leave and arrive, inside zone `zone` of the world `lineage`, carry it under the
/// one id `transfer`. The scene holds the body as it stands; it is changed only when the crossing is made.
/// `off-surface` when the body would not stand on `to`.
#[allow(clippy::too_many_arguments)]
pub fn cross(
    scene: &mut Scene,
    body: &Body,
    to: &Surface,
    frame: Frame,
    at: Micros,
    transfer: Id,
    lineage: Scope,
    zone: Id,
) -> R<(Body, [TransferRec; 2])> {
    let pose_refusal = |e: replica::pose::PoseRefusal| Refusal {
        name: e.name(),
        detail: "the crossing".into(),
    };
    let mut next = scene.clone();
    let support = Support::Surface {
        surface: to.node,
        height: 0,
    };
    let (h, _) = next
        .hand_off(body.id, at, frame, support, Owner::Mover, Vec3::ZERO)
        .map_err(pose_refusal)?;
    let mut b = to.place(body.id, frame, h.pose.position, h.pose.orientation)?;
    b.height_mm = body.height_mm;
    to.check_headroom(&b, b.pose.position)?;
    b.linear = h.linear;
    *scene = next;
    let pose = b.pose;
    Ok((
        b,
        [
            TransferRec::Leave {
                transfer,
                node: body.id,
                lineage,
                zone,
                pose,
            },
            TransferRec::Arrive {
                transfer,
                carried: Vec::new(),
            },
        ],
    ))
}

/// Already-prepared support surfaces selected by the body's admitted build.
pub trait Floors {
    fn for_build(
        &self,
        build: replica::kinds::sizes::Build,
    ) -> Option<&std::collections::BTreeMap<Id, Surface>>;

    /// Whether `at` (µm, `node`'s frame) lies over water or wading ground on `node` (E11d: what a body climbing out of
    /// a seat may pass over). None known here: never.
    fn wet(&self, _node: Id, _at: Vec3) -> bool {
        false
    }

    /// Whether `at` (µm, `node`'s frame) is dry ground sealed off, for a body of `build`, from the main ground: the part
    /// of the ground that holds the world's entry, where Souls are born (`crate::walk::town::Town::set_entry`), on the
    /// map for the body's size. A pocket no walk from there reaches: a restart never places a body there, nor does a
    /// climb out land one there. No entry known, or no dry ground at `at`: never.
    fn sealed(&self, _node: Id, _at: Vec3, _build: replica::kinds::sizes::Build) -> bool {
        false
    }
}
impl Floors for std::collections::BTreeMap<Id, Surface> {
    fn for_build(
        &self,
        build: replica::kinds::sizes::Build,
    ) -> Option<&std::collections::BTreeMap<Id, Surface>> {
        (build.size == replica::kinds::sizes::Size::Standard).then_some(self)
    }
}

#[cfg(test)]
mod tests;
