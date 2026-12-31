//! The open ground read again only where a change was (Engine v2 G3b, #3449). Cutting the whole of Eden's open ground
//! takes seconds; a set-down or an edit on it changes a few squares.
//!
//! - **By child.** [`Index`] keeps the open ground's scene as the parts its children give (`Scene::of_child`: a named
//!   place's water or outline, or everything standing in one child's subtree), each with its bounds, and the ground's
//!   own doorways. [`Scene::of`] is the same parts in the children's order, so a scene put together from some of them
//!   lists its boxes in the order the whole one does, and each square is cut from the same boxes in the same order.
//! - **What a change cuts again** ([`Index::recut`]): the children holding the nodes a part changes, read again from
//!   the tree it leaves, and the squares that meet their old or new bounds, grown by [`affect`] and by the reach of
//!   any doorway near them (a box beside a doorway sets how deep it is). Each changed child's squares are found from
//!   its own bounds (#5216), a road's or another ground cover's along its outline and over its inside ([`reaches`],
//!   #10541): changes whose squares meet are cut together, and the squares that no change meets are left as they are.
//!   Those cut together are cut from a scene of the parts that meet the box about them, grown by [`SELECT`] and twice
//!   the widest doorway, on the terrain under it alone.
//! - **What it gives back**: each square's dry pieces, its doorways' meets and its wet pieces. A thing standing on a
//!   shore takes its ground from the water as from the dry ground, so a square's water is cut again with it (#5602),
//!   each piece with its water's index in the whole scene; the shores and wet portals between the new pieces and
//!   their neighbours are found again by the route map (`crate::routes::Map::replace_squares`). A doorway whose meets
//!   changed has its building read again on the new meets (`crate::walk::town`).
//! - **Ground cover** (#9743) changes the ground inside its outline, and round it where a neighbouring cover's edge is
//!   high or no longer high for it ([`high_edges`]): those stretches are cut again with it. The town takes the new tops
//!   as it takes those of a low box (`crate::walk::town`).
//! - **When it cannot** (refused with why: the whole open ground is built again): the ground node itself is changed, a
//!   water that numbers the others again, what stands by the change holds a water or a named place's outline and reads
//!   otherwise, or a changed square lies outside the squares cut so far.

use super::Turn;
use super::scene::{
    Doorway, F_LINE, F_LINE_WIDTH, F_OUTLINE, F_WHILE_JOINED, FLOOR, Scene, Solid, Surface,
    TREAD_DEPTH, Terrain, Water, Xz, carried, drawn_box, high_edges_by, kind_of, looks_about,
    may_fill, ring_mm, span_of, surfaces_held, um, xform_to,
};
use super::{BODY_HIGH, Meet, OpenGround, Piece, SQUARE, Wet, jambs, prepare_on, read_by};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::tree::{Handle, Tree};
use replica::world_model::show;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};

/// How far past a changed child's bounds its squares are cut again, µm, at least: more than a standard body's radius
/// with its margin, which a box is grown by. A larger body's cut reaches further ([`affect`]).
pub const AFFECT: i64 = 1_000_000;
/// What [`AFFECT`] keeps past a standard body's clearance (280 mm radius, its margin and 1 mm), µm: kept past every
/// class's.
const AFFECT_SLACK: i64 =
    AFFECT - (replica::kinds::sizes::Size::Standard.radius_mm() + super::MARGIN + 1) * 1000;

/// How far past a changed child's bounds its squares are cut again for a body of `radius` mm (S13b): [`AFFECT`], or
/// the body's clearance (the radius, its margin and 1 mm, which a box is grown by) with the same slack when that
/// reaches further, as a giant's does.
pub fn affect(radius: i64) -> i64 {
    AFFECT.max((radius + super::MARGIN + 1) * 1000 + AFFECT_SLACK)
}
/// How far past the squares cut again their scene reaches, besides twice the widest doorway, µm: a doorway's depth is
/// set by the boxes either side of it, and its passage reaches past the wall.
pub const SELECT: i64 = 4_000_000;
/// How far past its middle a doorway's cut can reach, besides half its width, µm: the wall's depth, the passage past
/// it and a body's radius.
const DOOR_REACH: i64 = 3_000_000;

/// One child's part of the open ground's scene, and its bounds (x and z, µm), none when it holds no geometry.
#[derive(Clone)]
struct Part {
    scene: Arc<Scene>,
    bb: Option<[i64; 4]>,
    /// What its floors that may depend on what stands about them ([`looks_about`]) cover, as they were read: a change
    /// of its floors reads it again.
    about: Option<[i64; 4]>,
}

impl Part {
    /// The ground `gh`'s child at `h`, read on `terrain`.
    fn of(tree: &Tree, gh: Handle, h: Handle, terrain: Option<&Terrain>) -> Result<Part, String> {
        let scene = Scene::of_child(tree, gh, h, terrain)?;
        Ok(Part {
            bb: bounds(&scene),
            scene: Arc::new(scene),
            about: floors_about(tree, gh, h).unwrap_or_else(|_| Some(may_fill(tree, gh, h))),
        })
    }

    /// Whether it reads as `other` does.
    fn reads_as(&self, other: &Part) -> bool {
        format!("{:?}", self.scene) == format!("{:?}", other.scene)
    }

    /// Whether what reaches one of `fills` may change its floors, by the rule a carried load's ground is kept by
    /// (#9440): a tread keeps clear of what lies within two treads' depth of its floor, and no floor asks further.
    fn may_see(&self, fills: &[[i64; 4]]) -> bool {
        self.about.is_some_and(|b| {
            let b = grow(b, 2 * TREAD_DEPTH);
            fills.iter().any(|f| meets(&b, f))
        })
    }
}

/// Whom an edit of the ground's children may reach beside them (#9451).
#[derive(Default)]
pub struct Beside {
    /// How far the children that hold the change may reach, before it and after ([`Index::fills`]).
    pub fills: Vec<[i64; 4]>,
    /// The change touches the open ground only by what stands beside it ([`Index::seen_beside`]): what it changed
    /// itself is all on a floor.
    pub only: bool,
    /// The children read after the change, each once for every body size: a child's scene is the same in each.
    read: Mutex<BTreeMap<Id, Arc<OnceLock<Option<Part>>>>>,
}

impl Beside {
    /// The ground `gh`'s child `k` as the change left it, on the terrain it left: every asker's is that one, for
    /// [`Index::seen_beside`] asks only of a change that leaves the ground's own as it was. `None`: it cannot be read.
    fn part(&self, after: &Tree, gh: Handle, k: Id, terrain: Option<&Terrain>) -> Option<Part> {
        // The sizes are cut on threads of their own: the first to ask reads it, and the others wait for that one.
        let of = {
            let mut read = self.read.lock().unwrap_or_else(|p| p.into_inner());
            read.entry(k).or_default().clone()
        };
        of.get_or_init(|| (after.handle(k)).and_then(|h| Part::of(after, gh, h, terrain).ok()))
            .clone()
    }
}

/// Those of `floors` whose scene on the ground `ground` may depend on what stands about them in `tree`
/// ([`looks_about`]).
pub fn looking(tree: &Tree, ground: Id, floors: &BTreeSet<Id>) -> BTreeSet<Id> {
    let looks = |f: &Id| {
        let (f, g) = (tree.handle(*f), tree.handle(ground));
        f.zip(g).is_some_and(|(f, g)| looks_about(tree, f, g))
    };
    floors.iter().copied().filter(looks).collect()
}

/// The bounds, on the ground `gh`, of the floors of the thing at `h`, and of those in it, that may depend on what
/// stands about them, one that is no ground now for what lies over it among them. `None`: it has none. Nor has what is
/// carried: it is in no scene, wherever its bearer goes, until it is put down, which reads it again.
fn floors_about(tree: &Tree, gh: Handle, h: Handle) -> Result<Option<[i64; 4]>, String> {
    if carried(tree, h) {
        return Ok(None);
    }
    let mut bb = None;
    if kind_of(tree, h) != FLOOR {
        for &c in tree.children(h).unwrap_or(&[]) {
            if let Some(b) = floors_about(tree, gh, c)? {
                bb = Some(join(bb, b));
            }
        }
    } else if looks_about(tree, h, gh) {
        let of = (tree.node(h).and_then(|n| n.parent())).and_then(|p| tree.handle(p));
        for s in surfaces_held(tree, h, &xform_to(tree, of.ok_or("a floor")?, gh)?)? {
            ring_bb(&mut bb, &s.ring);
        }
    }
    Ok(bb)
}

/// Whether the thing at `h` holds a floor that is one only while joined ([`F_WHILE_JOINED`]).
fn holds_joined(tree: &Tree, h: Handle) -> bool {
    let marked = |h| (tree.node(h)).is_some_and(|n| n.fields().contains_key(&F_WHILE_JOINED));
    tree.ever_held(F_WHILE_JOINED)
        && (marked(h) || (tree.children(h).unwrap_or(&[]).iter()).any(|&c| holds_joined(tree, c)))
}

/// The open ground's scene by child (see the module's notes). Cheap to clone.
#[derive(Clone)]
pub struct Index {
    ground: Id,
    parts: Arc<BTreeMap<Id, Part>>,
    gates: Arc<Vec<Doorway>>,
    terrain: Option<Arc<Terrain>>,
    /// Half the widest doorway, µm.
    widest: i64,
    /// The children that hold waters, in the ground's order, each with how many (#8366): a water's wet pieces carry
    /// its index in the whole scene's waters, so a change may cut only its own squares when every other water keeps
    /// its index.
    waters: Arc<Vec<(Id, usize)>>,
}

/// A square cut again: where it is, its dry pieces, its doorways' meets, per piece and triangle whether it lies on
/// the terrain, and its wet pieces, each with its water's index in the whole open ground's scene (#5602).
pub type Square = ((i32, i32), Vec<Piece>, Vec<Meet>, Vec<Vec<bool>>, Wet);

/// The squares a change cuts again: each with its dry pieces, the doorways' meets on them, per piece and triangle
/// whether it lies on the terrain, and its wet pieces; and the index as the change leaves it.
pub struct Recut {
    pub(crate) headroom: super::Headroom,
    pub squares: Vec<Square>,
    pub index: Index,
    /// Whether the open ground's own doorways (its gates, placed by the buildings whose rooms they lead into) changed:
    /// a building with a doorway onto the ground placed, moved or removed (S13).
    pub gates_moved: bool,
    /// The children near the change whose own part of the scene reads otherwise for it (a deck whose tread came or
    /// went with what stands before it, #5906): their floors are read again too (#8213).
    pub near: Vec<Id>,
    /// Where the open ground's terrain changed (#8366): a box round each tile's changed samples. Empty when it did not.
    pub terrain_at: Vec<[i64; 4]>,
    /// Whether tiles came or went (#11626): the squares are those a whole build cuts now, and `gone` those it no
    /// longer does.
    pub tiled: bool,
    pub gone: Vec<(i32, i32)>,
}

/// The squares the open ground is cut in before a change, `[least i, least j, most i, most j]`, all of that box; and how
/// a whole build's are read from the scene as the change leaves it, asked only where the index cannot tell.
pub struct Edge<'a> {
    pub was: [i32; 4],
    pub now: &'a dyn Fn() -> Result<Option<[i32; 4]>, &'static str>,
}

/// The squares of the box `a` that are not in `b`, as boxes that share none: the rows past it whole, then what lies
/// beside it in its own rows.
fn past(a: [i32; 4], b: [i32; 4]) -> Vec<[i32; 4]> {
    let (j0, j1) = (a[1].max(b[1]), a[3].min(b[3]));
    let of = [
        [a[0], a[1], a[2], a[3].min(b[1] - 1)],
        [a[0], a[1].max(b[3] + 1), a[2], a[3]],
        [a[0], j0, a[2].min(b[0] - 1), j1],
        [a[0].max(b[2] + 1), j0, a[2], j1],
    ];
    let holds = |b: &[i32; 4]| b[0] <= b[2] && b[1] <= b[3];
    of.into_iter().filter(holds).collect()
}

impl Index {
    /// The tops a body walks on ([`Terrain::with_tops`]): every child's ground cover (#5906) and the tops of its low
    /// boxes wide enough to stand on (#5916, [`crate::ground::scene::box_tops`]).
    pub fn tops(&self) -> Vec<crate::ground::scene::Surface> {
        self.parts
            .values()
            .flat_map(|p| p.scene.covers.iter().chain(&p.scene.tops).cloned())
            .collect()
    }

    /// A box (x and z, µm) that the squares a whole build cuts always cover, whatever the body's radius
    /// ([`super::OpenGround::squares`], #6290): every box's footprint, each water's outline, the ground cover and the
    /// places' outlines, ungrown, 1 mm in from their edges for rounding onto the millimetre grid; and the terrain's
    /// tiles.
    pub fn inner(&self) -> Option<[i64; 4]> {
        let mut bb = None;
        for s in self.parts.values().map(|p| &p.scene) {
            s.solids.iter().for_each(|b| ring_bb(&mut bb, &b.ring));
            let waters = s.waters.iter().filter(|w| w.ring.len() >= 3);
            waters.for_each(|w| ring_bb(&mut bb, &w.ring));
            let covers = s.covers.iter().chain(&s.laid);
            covers.for_each(|c| ring_bb(&mut bb, &c.ring));
            s.areas.iter().for_each(|a| ring_bb(&mut bb, a));
        }
        let of = bb.map(|b| [b[0] + 1000, b[1] + 1000, b[2] - 1000, b[3] - 1000]);
        let tiles = self.terrain.as_deref().and_then(Terrain::reach);
        tiles.map(|t| join(of, t)).or(of)
    }

    /// The box of squares a whole build cuts for a body of `radius` mm, where the index alone can tell: that of
    /// [`Index::inner`], when nothing that is there comes past it, however it is grown.
    fn edge(&self, radius: i64) -> Option<[i32; 4]> {
        let sq = |b: [i64; 4]| b.map(|v| v.div_euclid(SQUARE * 1000));
        let bbs = self.parts.values().filter_map(|p| p.bb);
        let least = self.inner()?;
        let most = (bbs.chain(self.gates.iter().map(door_bb)))
            .fold(least, |m, b| join(Some(m), grow(b, affect(radius))));
        if sq(least) != sq(most) {
            return None;
        }
        let [a, b, c, d] = sq(least).map(|v| i32::try_from(v).ok());
        Some([a?, b?, c?, d?])
    }

    /// How high the land lies at (x, z), µm: none off its tiles, or without any.
    pub fn land_at(&self, x: i64, z: i64) -> Option<i64> {
        self.terrain.as_ref()?.height_at(x, z)
    }

    /// #8852: the boxes of each child's part of the scene whose bounds meet `bb` (x and z, µm: least, then most), but
    /// `skip`'s, in the open ground's frame: the boxes that stand near a point on it, read without the tree.
    pub fn solids_near(
        &self,
        bb: [i64; 4],
        skip: Id,
    ) -> impl Iterator<Item = &super::scene::Solid> {
        self.boxes_near(bb, skip).map(|(_, s)| s)
    }

    /// [`Self::solids_near`], each with the child of the ground whose it is.
    pub fn boxes_near(
        &self,
        bb: [i64; 4],
        skip: Id,
    ) -> impl Iterator<Item = (Id, &super::scene::Solid)> {
        self.parts
            .iter()
            .filter(move |(k, p)| {
                **k != skip
                    && p.bb.is_some_and(|b| {
                        b[0] <= bb[2] && bb[0] <= b[2] && b[1] <= bb[3] && bb[1] <= b[3]
                    })
            })
            .flat_map(|(k, p)| p.scene.solids.iter().map(move |s| (*k, s)))
    }

    /// The boxes of the child `k` of the ground, where its part of the scene meets `bb` as in [`Self::boxes_near`]:
    /// asked for by name, so nothing else that stands on the ground is gone through (#12145).
    pub fn boxes_of(&self, k: Id, bb: [i64; 4]) -> &[super::scene::Solid] {
        (self.parts.get(&k))
            .filter(|p| p.bb.is_some_and(|b| meets(&b, &bb)))
            .map_or(&[], |p| &p.scene.solids)
    }

    /// What stands on the ground in the box `bb` (x and z, µm: least, then most), for bodies that keep `room` from it.
    pub fn built_near(&self, bb: [i64; 4], room: i64) -> Built {
        let mut built = Built::default();
        for (k, p) in self.parts.iter() {
            if !p.bb.is_some_and(|b| meets(&grow(b, room), &bb)) {
                continue;
            }
            let s = &p.scene;
            let boxes = (s.solids.iter().map(|b| &b.ring[..]))
                .chain(s.footprints.iter().map(|f| &f.ring[..]))
                .filter_map(ring_bounds)
                .map(|b| grow(b, room))
                .filter(|b| meets(b, &bb))
                .map(|b| (*k, b));
            built.boxes.extend(boxes);
            built.waters.extend(s.waters.iter().cloned());
        }
        built
    }

    /// The children of the ground whose part of the scene, their floors with it, meets `bb` (as [`Self::solids_near`]).
    pub fn near(&self, bb: [i64; 4]) -> impl Iterator<Item = Id> {
        let near = move |(k, p): (&Id, &Part)| p.bb.is_some_and(|b| meets(&b, &bb)).then_some(*k);
        self.parts.iter().filter_map(near)
    }

    /// The child of the ground whose part of the scene holds the doorway `link` (a step off one of its floors, a
    /// doorway it places), if one does (#8213).
    pub fn holder(&self, link: Id) -> Option<Id> {
        self.parts
            .iter()
            .find(|(_, p)| p.scene.doorways.iter().any(|d| d.link == link))
            .map(|(k, _)| *k)
    }

    /// The open ground's own doorways (its gates), as the index holds them.
    pub fn gates(&self) -> &[Doorway] {
        &self.gates
    }

    /// Each child's part of the scene, by child, as text: what holds an index cut alone against a whole one reads them.
    /// Without those that give the scene nothing: such a thing placed is no change of the ground, and no index lists it
    /// before the next whole one.
    pub fn parts(&self) -> BTreeMap<Id, String> {
        let text = |p: &Part| format!("{:?} {:?}", p.bb, p.scene);
        let nothing = Part {
            scene: Arc::new(Scene {
                open: true,
                ..Scene::default()
            }),
            bb: None,
            about: None,
        };
        let nothing = text(&nothing);
        (self.parts.iter().map(|(k, p)| (*k, text(p))))
            .filter(|(_, p)| *p != nothing)
            .collect()
    }

    /// The children whose floors that may depend on what stands about them, as `whole` has them, reach past what is
    /// kept of them here ([`Part::about`]): a change beside one of those would not be seen (#9584).
    pub fn unwatched(&self, whole: &Index) -> Vec<Id> {
        let kept = |k: &Id| self.parts.get(k).and_then(|p| p.about);
        let within =
            |b: [i64; 4], a: [i64; 4]| a[0] <= b[0] && a[1] <= b[1] && b[2] <= a[2] && b[3] <= a[3];
        let missed = |(k, p): (&Id, &Part)| {
            let b = p.about?;
            (!kept(k).is_some_and(|a| within(b, a))).then_some(*k)
        };
        whole.parts.iter().filter_map(missed).collect()
    }

    /// Whether `other` is this very index (the same shared handles), for [`crate::walk::town::Basis::same`].
    pub fn same(&self, other: &Index) -> bool {
        self.ground == other.ground
            && Arc::ptr_eq(&self.parts, &other.parts)
            && Arc::ptr_eq(&self.gates, &other.gates)
            && self.widest == other.widest
    }
}

fn grow(b: [i64; 4], d: i64) -> [i64; 4] {
    [b[0] - d, b[1] - d, b[2] + d, b[3] + d]
}

fn meets(a: &[i64; 4], b: &[i64; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

fn join(a: Option<[i64; 4]>, b: [i64; 4]) -> [i64; 4] {
    match a {
        None => b,
        Some(a) => [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ],
    }
}

fn ring_bb(bb: &mut Option<[i64; 4]>, ring: &[Xz]) {
    for p in ring {
        *bb = Some(join(*bb, [p[0], p[1], p[0], p[1]]));
    }
}

/// A doorway's reach on the open ground: its middle, grown by half its width and [`DOOR_REACH`].
fn door_bb(d: &Doorway) -> [i64; 4] {
    grow(
        [d.at[0], d.at[1], d.at[0], d.at[1]],
        d.width / 2 + DOOR_REACH,
    )
}

/// What stands on the open ground in a part of it ([`Index::built_near`]).
#[derive(Default)]
pub struct Built {
    /// The bounds of each box and of each building's footprint, with the room a body keeps from it, and the child of
    /// the ground whose it is.
    boxes: Vec<(Id, [i64; 4])>,
    waters: Vec<Water>,
}

impl Built {
    /// Whether something stands at `q` (µm) on dry ground: what floats on a water takes no ground.
    pub(crate) fn holds(&self, q: Xz) -> bool {
        self.at(q).next().is_some() && !super::scene::wet(&self.waters, q)
    }

    /// The children of the ground that stand at `q` (µm), one of them once for each of its boxes there.
    pub fn at(&self, q: Xz) -> impl Iterator<Item = Id> {
        let over = move |b: &[i64; 4]| b[0] <= q[0] && q[0] <= b[2] && b[1] <= q[1] && q[1] <= b[3];
        let boxes = self.boxes.iter();
        boxes.filter(move |(_, b)| over(b)).map(|(k, _)| *k)
    }
}

/// How far past a cover's bounds what changed may make its edge high, µm: more than [`high_edges`] looks beyond it.
const EDGE_REACH: i64 = 100_000;

fn ring_bounds(ring: &[Xz]) -> Option<[i64; 4]> {
    let mut bb = None;
    ring_bb(&mut bb, ring);
    bb
}

/// The high edges of the open ground's covers ([`high_edges`]), read from the whole of it as a whole build does,
/// whatever squares are cut (#9743). What they are read from is put together at the first cover asked of.
struct Edges<'a> {
    parts: &'a BTreeMap<Id, Part>,
    raw: Option<&'a Terrain>,
    over: OnceLock<(Terrain, Vec<Water>)>,
}

impl<'a> Edges<'a> {
    fn of(parts: &'a BTreeMap<Id, Part>, raw: Option<&'a Terrain>) -> Edges<'a> {
        Edges {
            parts,
            raw,
            over: OnceLock::new(),
        }
    }

    fn high(&self, c: &Surface) -> Vec<(Xz, Xz)> {
        self.high_by(c, &|_| true)
    }

    /// [`Edges::high`] of the sides alone whose bounds `asked` takes.
    fn high_by(&self, c: &Surface, asked: &dyn Fn([i64; 4]) -> bool) -> Vec<(Xz, Xz)> {
        let Some(raw) = self.raw else {
            return Vec::new();
        };
        let (lifted, waters) = self.over.get_or_init(|| {
            let scenes = || self.parts.values().map(|p| &p.scene);
            let covers: Vec<Surface> = scenes().flat_map(|s| s.covers.iter().cloned()).collect();
            let waters = scenes().flat_map(|s| s.waters.iter().cloned()).collect();
            (raw.with_tops(&covers), waters)
        });
        high_edges_by(raw, lifted, waters, c, asked)
    }
}

fn bounds(s: &Scene) -> Option<[i64; 4]> {
    let mut bb = None;
    for b in &s.solids {
        ring_bb(&mut bb, &b.ring);
    }
    for f in s.footprints.iter().chain(&s.covers).chain(&s.laid) {
        ring_bb(&mut bb, &f.ring);
    }
    for d in &s.doorways {
        bb = Some(join(bb, door_bb(d)));
    }
    for w in &s.waters {
        ring_bb(&mut bb, &w.ring);
        ring_bb(&mut bb, &w.line);
        bb = bb.map(|b| grow(b, w.width / 2));
    }
    for a in &s.areas {
        ring_bb(&mut bb, a);
    }
    bb
}

/// Boxes that hold all of a scene that says how the ground is cut, close about it: ground cover along its outline and
/// over its inside ([`along`]), so a long road is cut again where it lies and not over all the ground between its ends
/// (#10541); every other thing in its own bounds.
fn reaches(s: &Scene) -> Vec<[i64; 4]> {
    let mut out: Vec<[i64; 4]> = Vec::new();
    out.extend(s.solids.iter().filter_map(|b| ring_bounds(&b.ring)));
    for f in s.footprints.iter().chain(&s.covers).chain(&s.laid) {
        along(&f.ring, &mut out);
    }
    out.extend(s.doorways.iter().map(door_bb));
    out.extend(s.waters.iter().filter_map(water_bb));
    // A place's outline says only how far the ground is cut (`OpenGround::squares`), never how: whether that moves is
    // seen at the two corners of its bounds, the least and the most, and no square between them comes out otherwise.
    for b in s.areas.iter().filter_map(|a| ring_bounds(a)) {
        out.extend([[b[0], b[1], b[0], b[1]], [b[2], b[3], b[2], b[3]]]);
    }
    out
}

/// The box a water lies in (µm).
fn water_bb(w: &Water) -> Option<[i64; 4]> {
    let mut bb = ring_bounds(&w.ring);
    ring_bb(&mut bb, &w.line);
    bb.map(|b| grow(b, w.width / 2))
}

/// What a child gives the scene of the squares within `window` (µm): of its boxes those that come into it, in their
/// order, as of the children only those that do. One child may hold hundreds far apart, and each group of squares is
/// cut from a scene of its own (#10541).
fn within(s: &Scene, window: &[i64; 4]) -> Scene {
    let near = |b: &&Solid| ring_bounds(&b.ring).is_some_and(|b| meets(&b, window));
    Scene {
        open: s.open,
        surfaces: s.surfaces.clone(),
        solids: s.solids.iter().filter(near).cloned().collect(),
        footprints: s.footprints.clone(),
        covers: s.covers.clone(),
        laid: s.laid.clone(),
        tops: s.tops.clone(),
        doorways: s.doorways.clone(),
        waters: s.waters.clone(),
        areas: s.areas.clone(),
        terrain: None,
        seams: Vec::new(),
    }
}

/// Where the ground cover of the children that `of` takes lies under a box that a body may stand under: the room there
/// is entered on every square of the box about the two ([`super::Headroom::prepare`]), also where the cover's outline
/// does not come (#10541). `reach`: how far past its outline a box is grown, at most.
fn roofed(
    parts: &BTreeMap<Id, Part>,
    terrain: Option<&Terrain>,
    of: &dyn Fn(&Id) -> bool,
    reach: i64,
) -> Vec<[i64; 4]> {
    let mut out = Vec::new();
    // On a ground with no terrain nothing is entered by the cover under a box.
    let Some(terrain) = terrain else {
        return out;
    };
    let covers = parts.iter().filter(|(k, _)| of(k));
    for c in covers.flat_map(|(_, p)| &p.scene.covers) {
        let mut own = Vec::new();
        along(&c.ring, &mut own);
        let Some(bb) = ring_bounds(&c.ring).map(|b| grow(b, reach)) else {
            continue;
        };
        // A small one is one box: it is cut again over all of that already.
        if own.len() < 2 {
            continue;
        }
        let near = |p: &&Part| p.bb.is_some_and(|b| meets(&grow(b, reach), &bb));
        for s in parts.values().filter(near).flat_map(|p| &p.scene.solids) {
            let Some(b) = ring_bounds(&s.ring).map(|b| grow(b, reach)) else {
                continue;
            };
            // Where the ground lies nowhere far enough under it no body stands under it.
            if s.y1 > c.y
                && s.y0 - c.y < super::headroom::HIGH
                && meets(&b, &bb)
                && own.iter().any(|o| meets(&grow(*o, SQUARE * 1000), &b))
                && terrain.lowest(b) <= s.y0 - BODY_HIGH * 1000
            {
                out.push([
                    b[0].max(bb[0]),
                    b[1].max(bb[1]),
                    b[2].min(bb[2]),
                    b[3].min(bb[3]),
                ]);
            }
        }
    }
    out
}

/// The bounds of the stretches of the line from `a` to `b`, each a square long at most, `by` µm wider all round. They
/// meet end to end at the same points: `by` is 1 at least, for their rounding.
fn stretches(a: &Xz, b: &Xz, by: i64, out: &mut Vec<[i64; 4]>) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let n = i128::from(d[0].abs().max(d[1].abs()) / (SQUARE * 1000) + 1);
    let at = |m: i128| [0, 1].map(|c| a[c] + (i128::from(d[c]) * m).div_euclid(n) as i64);
    for m in 0..n {
        out.extend(ring_bounds(&[at(m), at(m + 1)]).map(|b| grow(b, by)));
    }
}

/// Boxes that hold the outline `ring`: its bounds when a square would hold them, else each of its edges in stretches of
/// at most a square, and the squares that no edge comes into and that lie inside, one box for each run of them in a row.
/// So all it encloses lies in the squares that they come into, and none of it a square's side from one of them.
fn along(ring: &[Xz], out: &mut Vec<[i64; 4]>) {
    let sq = SQUARE * 1000;
    let Some(bb) = ring_bounds(ring) else {
        return;
    };
    if bb[2] - bb[0] <= sq && bb[3] - bb[1] <= sq {
        out.push(bb);
        return;
    }
    let first = out.len();
    for (k, a) in ring.iter().enumerate() {
        stretches(a, &ring[(k + 1) % ring.len()], 1, out);
    }
    let edges: BTreeSet<(i64, i64)> = out[first..]
        .iter()
        .flat_map(|b| {
            let [i0, j0, i1, j1] = b.map(|v| v.div_euclid(sq));
            (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| (i, j)))
        })
        .collect();
    let [i0, j0, i1, j1] = bb.map(|v| v.div_euclid(sq));
    for j in j0..=j1 {
        // Along a row, squares that no edge comes into are all inside or all outside until the next that one does.
        let mut i = i0;
        while i <= i1 {
            let from = i;
            while i <= i1 && !edges.contains(&(i, j)) {
                i += 1;
            }
            if i > from && wound(ring, [from * sq + sq / 2, j * sq + sq / 2]) {
                out.push([from * sq, j * sq, i * sq - 1, (j + 1) * sq - 1]);
            }
            i += 1;
        }
    }
}

/// The boxes of [`along`], no farther than `ring` goes: one that ends at an edge comes to it, and not past it.
fn no_farther(ring: &[Xz], out: &mut Vec<[i64; 4]>) {
    let first = out.len();
    along(ring, out);
    let Some(most) = ring_bounds(ring) else {
        return;
    };
    for b in &mut out[first..] {
        for k in 0..2 {
            b[k] = b[k].max(most[k]);
            b[k + 2] = b[k + 2].min(most[k + 2]);
        }
    }
}

/// Whether the outline `ring` goes round `p`, in either direction: where it lies over itself too, as a road that
/// crosses itself does.
fn wound(ring: &[Xz], p: Xz) -> bool {
    let mut turns = 0;
    for (k, a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let up = b[1] > a[1];
            let side = i128::from(p[0] - a[0]) * i128::from(b[1] - a[1])
                - i128::from(b[0] - a[0]) * i128::from(p[1] - a[1]);
            if up && side < 0 {
                turns += 1;
            } else if !up && side > 0 {
                turns -= 1;
            }
        }
    }
    turns != 0
}

/// The ground's children (the ground at `gh` in `tree`) whose parts of the scene in `parts` hold waters, in the
/// ground's order, each with how many: the order the whole scene lists its waters in.
fn water_order(tree: &Tree, gh: Handle, parts: &BTreeMap<Id, Part>) -> Vec<(Id, usize)> {
    tree.children(gh)
        .unwrap_or(&[])
        .iter()
        .filter_map(|&c| tree.node(c).map(|n| n.id()))
        .filter_map(|id| Some((id, parts.get(&id)?.scene.waters.len())))
        .filter(|(_, n)| *n > 0)
        .collect()
}

/// How far past the open ground's extent a thing may stand on a ground with no terrain, µm (#3958): 100 m.
pub const REACH: i64 = 100_000_000;

/// The most that the first things on a ground with no terrain and nothing on it may span together on an axis, µm
/// (#10471): 4 km. They are the ground's extent from then on.
pub const FIRST_SPAN: i64 = 4_000_000_000;

/// How far past the open ground a path, a fence or a planted area may be drawn, µm (#10490): 1 km.
pub const DRAWN_PAST: i64 = 1_000_000_000;

/// Why the nodes `changed` leave something off the open ground `ground` (#3958), read from the tree `after` they were
/// changed into from `before`: a child of the ground whose geometry reaches past the ground's extent. The extent is
/// the box the terrain's tiles cover, or, with no terrain, the box of the ground's children's origins grown by
/// [`REACH`], each joined with the changed children's old bounds (a thing already there may stay). The open ground is
/// cut in squares over its whole extent, so a thing far off it would have the walkers' maps cut squares without end.
/// The first things on a ground with neither terrain nor children make its extent, up to [`FIRST_SPAN`] (#10471).
/// What is drawn along a line or over an outline of its own ([`drawn_box`]) is held to that extent and [`DRAWN_PAST`]
/// past it (#10490).
pub fn off_ground(
    before: &Tree,
    after: &Tree,
    ground: Id,
    changed: &[Id],
) -> Result<Option<String>, String> {
    off_ground_as(before, after, ground, changed, false)
}

/// [`off_ground`]; with `stood`, for things that come as they stood in another world (#11065), one whose own point lies
/// within the extent may reach past it, up to [`REACH`] (a hill whose foot runs over the land's edge).
pub fn off_ground_as(
    before: &Tree,
    after: &Tree,
    ground: Id,
    changed: &[Id],
    stood: bool,
) -> Result<Option<String>, String> {
    let (Some(gb), Some(ga)) = (before.handle(ground), after.handle(ground)) else {
        return Ok(None);
    };
    let index = Index {
        ground,
        parts: Arc::default(),
        gates: Arc::default(),
        terrain: None,
        widest: 0,
        waters: Arc::default(),
    };
    // A terrain edit may grow the ground (`expand`, `land extend`): things may reach as far as it reaches after.
    let terrain = match (
        Terrain::extent(before, ground)?,
        Terrain::extent(after, ground)?,
    ) {
        (Some(a), Some(b)) => Some(join(Some(a), b)),
        (a, b) => a.or(b),
    };
    let mut extent = match terrain {
        Some(t) => Some(t),
        None => {
            let mut bb = None;
            for &c in before.children(gb).unwrap_or(&[]) {
                if let Some(p) = before.node(c).and_then(|n| n.place()) {
                    let (x, z) = (p.position.x, p.position.z);
                    bb = Some(join(bb, [x, z, x, z]));
                }
            }
            bb.map(|b| grow(b, REACH))
        }
    };
    for k in index.children(before, changed) {
        if let Some(h) = before.handle(k)
            && let Some(b) = reach(before, gb, h)?
        {
            extent = Some(join(extent, b));
        }
    }
    let Some(extent) = extent else {
        let mut first = None;
        for k in index.children(after, changed) {
            if let Some(h) = after.handle(k)
                && let Some(b) = reach(after, ga, h)?
            {
                first = Some(join(first, b));
            }
        }
        for &k in changed {
            if let Some(h) = after.handle(k)
                && let Some(b) = drawn_box(after, ga, h)?
            {
                first = Some(join(first, b));
            }
        }
        return Ok(first.and_then(|b| {
            let [w, d] = [0, 1].map(|k| b[k + 2].saturating_sub(b[k]));
            // Whole metres, rounded up: what is over the most reads as more than it.
            let m = |v: i64| v / 1_000_000 + i64::from(v % 1_000_000 > 0);
            (w > FIRST_SPAN || d > FIRST_SPAN).then(|| {
                format!(
                    "the first things on the open ground span {} m by {} m; with no terrain they span at most {} m; \
                     next: place them nearer to each other",
                    m(w),
                    m(d),
                    m(FIRST_SPAN)
                )
            })
        }));
    };
    let past = |b: [i64; 4], e: [i64; 4]| b[0] < e[0] || b[1] < e[1] || b[2] > e[2] || b[3] > e[3];
    let mm = |b: [i64; 4]| {
        let [x0, z0, x1, z1] = b.map(|v| v / 1000);
        format!("x {x0} to {x1} mm, z {z0} to {z1} mm")
    };
    for &k in changed {
        let Some(h) = after.handle(k) else { continue };
        let b = match drawn_box(after, ga, h) {
            Ok(Some(b)) => b,
            Ok(None) => continue,
            Err(e) => return Ok(Some(format!("{}'s line or outline: {e}", show(k)))),
        };
        // One drawn farther off before may stay there.
        let was = before
            .handle(k)
            .and_then(|h| drawn_box(before, gb, h).ok()?);
        let most = join(was, grow(extent, DRAWN_PAST));
        if past(b, most) {
            return Ok(Some(format!(
                "{} is drawn over {}; it may be drawn from {}; next: draw it nearer to the ground",
                show(k),
                mm(b),
                mm(most)
            )));
        }
    }
    for k in index.children(after, changed) {
        let Some(h) = after.handle(k) else { continue };
        let Some(b) = reach(after, ga, h)? else {
            continue;
        };
        let over_the_edge = || {
            let own = super::scene::xform_to(after, h, ga).ok();
            own.is_some_and(|x| !past([x.pos.x, x.pos.z, x.pos.x, x.pos.z], extent))
                && !past(b, grow(extent, REACH))
        };
        if past(b, extent) && !(stood && over_the_edge()) {
            return Ok(Some(format!(
                "{} reaches {}, past the open ground's {}",
                show(k),
                mm(b),
                mm(extent)
            )));
        }
    }
    Ok(None)
}

/// Where the ground's child at `h` reaches on the ground's plan (ground at `gh`), µm: the box of its geometry, or, with
/// none (a thing no walker meets, a loose beam), its origin.
fn reach(tree: &Tree, gh: Handle, h: Handle) -> Result<Option<[i64; 4]>, String> {
    if let Some(b) = bounds(&Scene::of_child(tree, gh, h, None)?) {
        return Ok(Some(b));
    }
    Ok(super::scene::xform_to(tree, h, gh)
        .ok()
        .map(|x| [x.pos.x, x.pos.z, x.pos.x, x.pos.z]))
}

/// Some tiles of a terrain, each by its (tx, tz).
pub type Tiles = BTreeSet<(i64, i64)>;

/// The children of the open ground `ground` of `tree` that stand on one of the tiles `on` of its terrain, `side` µm a side
/// (#10541): by their geometry, close about it ([`reaches`]), and by the line or the outline that a path or an area lies
/// along, which need hold no floor; by their origin where they have none of these. What only touches a tile's edge does
/// not stand on it.
pub fn standing_on(tree: &Tree, ground: Id, on: (i64, &Tiles)) -> Result<Vec<Id>, String> {
    let all = stands_where(tree, ground, on, &|_| true)?;
    Ok(all.into_iter().map(|(id, _)| id).collect())
}

/// [`standing_on`] among the things that `of` says, each with those of the tiles that it stands on.
pub fn stands_where(
    tree: &Tree,
    ground: Id,
    (side, on): (i64, &Tiles),
    of: &dyn Fn(Id) -> bool,
) -> Result<Vec<(Id, Tiles)>, String> {
    let gh = tree.handle(ground).ok_or("no such ground")?;
    let tiles = |from: i64, to: i64| {
        let first = from.div_euclid(side);
        first..=(to - 1).div_euclid(side).max(first)
    };
    let meets = |b: &[i64; 4]| {
        let all = tiles(b[0], b[2]);
        let (from, to) = (b[1], b[3]);
        all.flat_map(move |i| tiles(from, to).map(move |j| (i, j)))
            .filter(|tile| on.contains(tile))
    };
    let mut out = Vec::new();
    for &c in tree.children(gh).unwrap_or(&[]) {
        let n = tree.node(c).ok_or("a node that is gone")?;
        if !of(n.id()) {
            continue;
        }
        let mut scene = Scene::of_child(tree, gh, c, None)?;
        let mut boxes = Vec::new();
        for f in scene.footprints.drain(..).chain(scene.covers.drain(..)) {
            no_farther(&f.ring, &mut boxes);
        }
        // A place's outline is asked itself.
        scene.areas.clear();
        boxes.extend(reaches(&scene));
        let has = |f: u64| n.fields().get(&f);
        if let Some(ring) = has(F_OUTLINE) {
            no_farther(&ring_mm(ring)?, &mut boxes);
        }
        if let Some(line) = has(F_LINE) {
            let half = has(F_LINE_WIDTH).and_then(um).unwrap_or(0) / 2;
            for ends in ring_mm(line)?.windows(2) {
                stretches(&ends[0], &ends[1], half.max(1), &mut boxes);
            }
        }
        if boxes.is_empty() {
            let at = xform_to(tree, c, gh).ok().map(|x| [x.pos.x, x.pos.z]);
            boxes.extend(at.map(|[x, z]| [x, z, x, z]));
        }
        let under: Tiles = boxes.iter().flat_map(meets).collect();
        if !under.is_empty() {
            out.push((n.id(), under));
        }
    }
    Ok(out)
}

/// The square (i, j) as a box, µm.
fn square_bb((i, j): (i32, i32)) -> [i64; 4] {
    let s = SQUARE * 1000;
    let (x, z) = (i64::from(i) * s, i64::from(j) * s);
    [x, z, x + s, z + s]
}

impl Index {
    /// The open ground `ground` of `tree`, by child, on `terrain`: the ground's terrain as the town read it, shared, not
    /// read again (M15, #5514).
    pub fn of(tree: &Tree, ground: Id, terrain: Option<Arc<Terrain>>) -> Result<Index, String> {
        let gh = tree.handle(ground).ok_or("no such ground")?;
        let mut parts = BTreeMap::new();
        for &c in tree.children(gh).ok_or("the ground")? {
            crate::pieces::next();
            let id = tree.node(c).ok_or("a node that is gone")?.id();
            parts.insert(id, Part::of(tree, gh, c, terrain.as_deref())?);
        }
        let gates = Scene::ground_doorways(tree, gh)?;
        let waters = Arc::new(water_order(tree, gh, &parts));
        let widest = parts
            .values()
            .flat_map(|p| &p.scene.doorways)
            .chain(&gates)
            .map(|d| d.width / 2)
            .max()
            .unwrap_or(0);
        Ok(Index {
            ground,
            parts: Arc::new(parts),
            gates: Arc::new(gates),
            terrain,
            widest,
            waters,
        })
    }

    /// The child of the ground that holds `node` in `tree` (itself when it is one); `None` for the ground itself or a
    /// node not on it.
    fn child_of(&self, tree: &Tree, node: Id) -> Option<Id> {
        let mut up = node;
        loop {
            let p = tree.node(tree.handle(up)?)?.parent()?;
            if p == self.ground {
                return Some(up);
            }
            up = p;
        }
    }

    /// The bounds of the part of the scene that the ground's child `k` gives, for one it lists.
    pub fn bounds(&self, k: Id) -> Option<Option<[i64; 4]>> {
        self.parts.get(&k).map(|p| p.bb)
    }

    /// The open ground it indexes.
    pub fn ground(&self) -> Id {
        self.ground
    }

    /// The terrain its parts were read on, shared (no tops).
    pub fn terrain(&self) -> Option<Arc<Terrain>> {
        self.terrain.clone()
    }

    /// The children of the ground holding the nodes `ids` in `tree`.
    pub fn children(&self, tree: &Tree, ids: &[Id]) -> BTreeSet<Id> {
        ids.iter().filter_map(|&n| self.child_of(tree, n)).collect()
    }

    /// How far each child of the ground holding one of the nodes `ids` may reach in `tree` ([`may_fill`]).
    pub fn fills(&self, tree: &Tree, ids: &[Id]) -> Vec<[i64; 4]> {
        let Some(gh) = tree.handle(self.ground) else {
            return Vec::new();
        };
        let kids = self.children(tree, ids).into_iter();
        kids.filter_map(|k| Some(may_fill(tree, gh, tree.handle(k)?)))
            .collect()
    }

    /// How far the nodes `ids` themselves may reach in `tree`, for a change that touches no open ground (#9451): what
    /// else their children of the ground hold is as it was. Not so where a child holds a floor that is one only while
    /// joined: what lies over that floor says whether it is there, all of it, so the child counts whole.
    pub fn fills_alone(&self, tree: &Tree, ids: &[Id]) -> Vec<[i64; 4]> {
        let Some(gh) = tree.handle(self.ground) else {
            return Vec::new();
        };
        let alone = |&n: &Id| {
            let k = tree.handle(self.child_of(tree, n)?)?;
            let h = tree.handle(n)?;
            let whole = || may_fill(tree, gh, k);
            if h == k || holds_joined(tree, k) {
                return Some(whole());
            }
            let at = xform_to(tree, h, gh).and_then(|x| x.point(Vec3::ZERO));
            Some(at.map_or_else(
                |_| whole(),
                |at| grow([at.x, at.z, at.x, at.z], span_of(tree, h)),
            ))
        };
        ids.iter().filter_map(alone).collect()
    }

    /// Whether a floor of the ground's children reads otherwise in `after` for a change on a floor that reaches
    /// `beside`'s fills (#9451): a crate set on one thing's floor cuts back the treads of the floor beside
    /// it. The change touches the open ground then, though all it changed stands on a floor. One that cannot be read
    /// counts as reading otherwise.
    pub fn seen_beside(&self, after: &Tree, beside: &Beside) -> bool {
        let Some(gh) = after.handle(self.ground) else {
            return true;
        };
        let near = |(_, p): &(&Id, &Part)| p.may_see(&beside.fills);
        self.parts.iter().filter(near).any(|(k, p)| {
            let now = beside.part(after, gh, *k, self.terrain.as_deref());
            now.is_none_or(|now| !now.reads_as(p))
        })
    }

    /// The squares the nodes `changed` change, cut again from the tree `after` (`before`: the children of the ground
    /// that held them in the tree they were changed on, [`Index::children`]), for a body of `radius` mm; `cut`: the squares cut so far, with their meets. `None` when the whole open
    /// ground must be built again, with why (see the module's notes). `terrain`: the change sets the ground's tiles
    /// too ([`crate::ground::terrain_only`]), cut again where they differ (#8366). `beside`: whom the change may
    /// reach beside it. `edge`: the squares the ground has, all of one box; without it a change that brings tiles or
    /// takes some builds the whole ground.
    #[allow(clippy::too_many_arguments)]
    pub fn recut(
        &self,
        before: &BTreeSet<Id>,
        beside: &Beside,
        after: &Tree,
        changed: &[Id],
        radius: i64,
        terrain: bool,
        edge: Option<Edge<'_>>,
        cut: &dyn Fn((i32, i32)) -> Option<Vec<Meet>>,
    ) -> Result<Recut, &'static str> {
        let gh = after.handle(self.ground).ok_or("no ground")?;
        let mut kids = before.clone();
        for &n in changed {
            if n == self.ground {
                return Err("the ground itself");
            }
            kids.extend(self.child_of(after, n));
        }
        let mut parts = (*self.parts).clone();
        // Each changed child's bounds, before and after, and each changed gate's: each is cut again about itself
        // (#5216), never all that lies between two changes far apart.
        let mut changed_bbs: Vec<[i64; 4]> = Vec::new();
        // #8366: new tiles are cut again where their samples differ, the rest of the terrain shared as it was. One that
        // came or went is cut again all over, and may move the squares' extent (#11626, below). Another tile size
        // builds the whole ground.
        let mut tiled = None;
        let (now, terrain_at) = match (terrain, &self.terrain) {
            (false, t) => (t.clone(), Vec::new()),
            (true, Some(old)) => {
                let new = Terrain::of(after, self.ground)
                    .map_err(|_| "the terrain")?
                    .ok_or("the terrain came or went")?;
                let (t, at) = old.changed(&new).ok_or("terrain tiles of another size")?;
                if !old.tiled_as(&new) {
                    tiled = Some(edge.ok_or("terrain tiles that came or went")?);
                }
                (Some(Arc::new(t)), at)
            }
            (true, None) => return Err("the terrain came or went"),
        };
        changed_bbs.extend(terrain_at.iter().copied());
        let mut as_it_was = BTreeSet::new();
        for &k in &kids {
            let old = parts.remove(&k);
            let new = match after.handle(k) {
                Some(h) if after.node(h).and_then(|n| n.parent()) == Some(self.ground) => {
                    let new = beside.part(after, gh, k, now.as_deref());
                    Some(new.ok_or("a child that cannot be read")?)
                }
                _ => None,
            };
            // Its part of the open ground is as it was: only what stands beside it reads otherwise (below). So of a
            // house whose room lost a doorway's other end, with the thing taken from beside it (#10130).
            if let (Some(old), Some(new)) = (&old, &new)
                && new.reads_as(old)
            {
                parts.insert(k, new.clone());
                as_it_was.insert(k);
                continue;
            }
            for p in old.iter().chain(&new) {
                // A place's outline only widens the squares cut (`OpenGround::squares`), which the town's edge check
                // reads ([`Index::inner`]); a water is cut with its squares when every other water
                // keeps its index (below); ground cover within its outline, and its neighbours' edges (below).
                changed_bbs.extend(reaches(&p.scene));
            }
            if let Some(p) = new {
                parts.insert(k, p);
            }
        }
        // A floor's treads keep clear of the things about it (#5906, `scene::near_of`): the children near a change,
        // within two treads' depth, are read again, and cut again with it where they read otherwise (for one that holds
        // water or a place's outline and reads otherwise the whole ground is built).
        // So are the children over terrain that changed (#8366): what is ground cover, a tread or a box's top is read
        // on the terrain under it.
        // What stands on a child's floors is in no part of the scene, and a tread keeps clear of it all the same: who
        // may see the change is asked by how far it may reach, not by its part's bounds alone (#9451).
        let reach = 2 * TREAD_DEPTH;
        // One read again may hold a floor that is one only while joined, and that floor may have come or gone: who
        // stands about it is asked in turn.
        let (mut fills, mut again) = (beside.fills.clone(), Vec::new());
        let (mut asked, mut reread) = (kids.clone(), Vec::new());
        loop {
            let near: Vec<Id> = parts
                .iter()
                .filter(|(k, p)| {
                    !asked.contains(k)
                        && (p.may_see(&fills)
                            || p.bb.is_some_and(|b| {
                                changed_bbs.iter().any(|c| meets(&grow(b, reach), c))
                            }))
                })
                .map(|(k, _)| *k)
                .collect();
            let known = fills.len();
            for k in near {
                asked.insert(k);
                let new = (beside.part(after, gh, k, now.as_deref()))
                    .ok_or("a child that cannot be read")?;
                let old = &parts[&k];
                if new.reads_as(old) {
                    continue;
                }
                for x in [&new.scene, &old.scene] {
                    if !x.waters.is_empty() || !x.areas.is_empty() {
                        return Err("a water or a place's outline beside the change");
                    }
                }
                if let Some(h) = after.handle(k).filter(|&h| holds_joined(after, h)) {
                    fills.push(may_fill(after, gh, h));
                }
                reread.push(k);
                again.extend(reaches(&old.scene));
                again.extend(reaches(&new.scene));
                parts.insert(k, new);
            }
            if fills.len() == known {
                break;
            }
        }
        changed_bbs.append(&mut again);
        // Ground cover, a water or terrain that changed makes a stretch of a neighbouring cover's edge high, or no
        // longer high (#9743): the ground is cut again along each such stretch. So too of a cover whose own thing the
        // edit is of, where that reads as it did.
        let touched = |k: &Id| kids.contains(k) && !as_it_was.contains(k) || reread.contains(k);
        let mut by: Vec<[i64; 4]> = terrain_at.clone();
        for of in [&*self.parts, &parts] {
            for (_, p) in of.iter().filter(|(k, _)| touched(k)) {
                for c in &p.scene.covers {
                    let mut of = Vec::new();
                    along(&c.ring, &mut of);
                    // Another's edge may lie inside this one, between the boxes along its own.
                    by.extend(of.into_iter().map(|b| grow(b, SQUARE * 1000)));
                }
                by.extend(p.bb.filter(|_| !p.scene.waters.is_empty()));
            }
        }
        if !by.is_empty() {
            let old = Edges::of(&self.parts, self.terrain.as_deref());
            let new = Edges::of(&parts, now.as_deref());
            let kept = parts.iter().filter(|(k, _)| !touched(k));
            for c in kept.flat_map(|(_, p)| &p.scene.covers) {
                let Some(b) = ring_bounds(&c.ring).map(|b| grow(b, EDGE_REACH)) else {
                    continue;
                };
                // By where it lies, not by the box about it alone: every road of a town may cross that of a long one, and
                // to read an edge takes its whole length (#10541).
                let close: Vec<_> = by.iter().filter(|x| meets(&b, x)).collect();
                let mut own = Vec::new();
                if !close.is_empty() {
                    along(&c.ring, &mut own);
                }
                let beside = |b: &[i64; 4]| {
                    let b = grow(*b, EDGE_REACH);
                    close.iter().any(|x| meets(&b, x))
                };
                if !own.iter().any(beside) {
                    continue;
                }
                let (was, is) = (old.high(c), new.high(c));
                let one = |a: &[(Xz, Xz)], b: &[(Xz, Xz)]| -> Vec<[i64; 4]> {
                    let only = a.iter().filter(|e| !b.contains(e));
                    only.filter_map(|(p, q)| ring_bounds(&[*p, *q])).collect()
                };
                changed_bbs.extend(one(&was, &is));
                changed_bbs.extend(one(&is, &was));
            }
        }
        // The room over ground cover that changed, under a roof or a branch, is entered beside its outline too.
        for (of, t) in [(&*self.parts, &self.terrain), (&parts, &now)] {
            changed_bbs.extend(roofed(of, t.as_deref(), &touched, affect(radius)));
        }
        // The ground's doorways are placed by the buildings they lead into (`Scene::ground_doorways`): read again, and
        // where one changed, the squares about it before and after are cut again with the change (S13).
        let gates = Scene::ground_doorways(after, gh).map_err(|_| "the ground's doorways")?;
        let gates_moved = gates != *self.gates;
        let gates = if gates_moved {
            for d in self.gates.iter().filter(|d| !gates.contains(d)) {
                changed_bbs.push(door_bb(d));
            }
            for d in gates.iter().filter(|d| !self.gates.contains(d)) {
                changed_bbs.push(door_bb(d));
            }
            Arc::new(gates)
        } else {
            self.gates.clone()
        };
        let widest = parts
            .values()
            .flat_map(|p| &p.scene.doorways)
            .chain(gates.iter())
            .map(|d| d.width / 2)
            .max()
            .unwrap_or(0);
        // A water's wet pieces carry its index in the whole scene's waters (#5602), in the ground's order: a change
        // is cut alone when every other water keeps its index, its own waters after all of theirs before and after
        // (a pond placed, or taken away again, as the ground's last water). Else the whole ground is built.
        let waters = water_order(after, gh, &parts);
        let kept = |order: &[(Id, usize)]| {
            let n = order
                .iter()
                .take_while(|(k, _)| !kids.contains(k) && !reread.contains(k))
                .count();
            order[n..]
                .iter()
                .all(|(k, _)| kids.contains(k) || reread.contains(k))
                .then(|| order[..n].to_vec())
        };
        match (kept(&self.waters), kept(&waters)) {
            (Some(a), Some(b)) if a == b => {}
            _ => return Err("a water that numbers the others again"),
        }
        let index = Index {
            ground: self.ground,
            parts: Arc::new(parts),
            gates,
            terrain: now,
            widest,
            waters: Arc::new(waters),
        };
        // Tiles that came or went (#11626): the squares a whole build cuts now. Those past the box as it was are cut for
        // the first time, those it leaves are gone, and none is cut past it.
        let sq = SQUARE * 1000;
        let (mut bound, mut gone) = (None, Vec::new());
        if let Some(Edge { was, now }) = &tiled {
            let is = match index.edge(radius) {
                Some(is) => is,
                None => now()?.ok_or("the open ground's edge")?,
            };
            if super::squares_in(is) > super::SQUARES_MOST {
                return Err("a ground whose parts lie apart");
            }
            for b in past(is, *was) {
                let [i0, j0, i1, j1] = b.map(|v| i64::from(v) * sq);
                // Grown below by as much, it holds these squares and no others.
                changed_bbs.push(grow([i0, j0, i1 + sq - 1, j1 + sq - 1], -affect(radius)));
            }
            for b in past(*was, is) {
                gone.extend((b[1]..=b[3]).flat_map(|j| (b[0]..=b[2]).map(move |i| (i, j))));
            }
            bound = Some(is.map(i64::from));
        }
        if changed_bbs.is_empty() {
            return Ok(Recut {
                squares: Vec::new(),
                headroom: Default::default(),
                index,
                gates_moved,
                near: reread,
                terrain_at,
                tiled: tiled.is_some(),
                gone,
            });
        }
        // Each change, grown, with each doorway near it that reads otherwise for it (a box beside one sets its depth, one
        // in its passage its width), as the squares they meet (least i, least j, most i, most j). Changes that share a
        // square are cut together, from one scene of the box about them; changes apart are cut apart. The squares that
        // no change meets are left as they are, between two changes (#5216) and beside a long one (#10541).
        let doors = index.doorways(gh, after);
        type Group = ([i64; 4], BTreeSet<(i64, i64)>);
        let mut groups: Vec<Group> = Vec::new();
        // Whether each doorway reads otherwise, asked once and only of one near a change (#10130): most doorways of a
        // street stand near what changed and read as they did, and then no square of theirs is another for it.
        let mut was: BTreeMap<Id, Vec<&Doorway>> = BTreeMap::new();
        let old = self.parts.values().flat_map(|p| &p.scene.doorways);
        for d in old.chain(self.gates.iter()) {
            was.entry(d.link).or_default().push(d);
        }
        let read = |of: &Index, d: &Doorway| {
            let about = grow(door_bb(d), affect(radius));
            let near = |b: &Option<[i64; 4]>| b.is_some_and(|b| meets(&b, &about));
            let parts = of.parts.values().filter(|p| near(&p.bb));
            let boxes = parts.flat_map(|p| &p.scene.solids);
            let boxes = boxes.filter(|b| near(&ring_bounds(&b.ring)));
            jambs(d, of.terrain.as_deref(), boxes, radius).ok()
        };
        let otherwise = |d: &Doorway| {
            let stood = was.get(&d.link).is_some_and(|w| w.contains(&d));
            let (a, b) = (read(self, d), read(&index, d));
            !stood || a.is_none() || a != b
        };
        let mut asked: Vec<Option<bool>> = vec![None; doors.len()];
        for bb in changed_bbs {
            let own = grow(bb, affect(radius));
            let mut of = vec![own];
            for (d, asked) in doors.iter().zip(&mut asked) {
                let b = door_bb(d);
                if meets(&b, &own) && *asked.get_or_insert_with(|| otherwise(d)) {
                    of.push(b);
                }
            }
            let mut met: BTreeSet<(i64, i64)> = BTreeSet::new();
            for b in of {
                // By row, then along it, as they are cut.
                let [i0, j0, i1, j1] = b.map(|v| v.div_euclid(sq));
                let [a, b, c, d] = bound.unwrap_or([i64::MIN, i64::MIN, i64::MAX, i64::MAX]);
                let (i0, j0, i1, j1) = (i0.max(a), j0.max(b), i1.min(c), j1.min(d));
                met.extend((j0..=j1).flat_map(|j| (i0..=i1).map(move |i| (j, i))));
            }
            let held = |g, &(j, i): &(i64, i64)| Some(join(g, [i, j, i, j]));
            let Some(mut group) = met.iter().fold(None, held) else {
                continue;
            };
            // Only those that share a square: the scene of two apart would hold all that stands between them (#10130).
            let shares = |(g, of): &Group, group: &[i64; 4], met: &BTreeSet<_>| {
                let (few, many) = match of.len() < met.len() {
                    true => (of, met),
                    false => (met, of),
                };
                meets(g, group) && few.iter().any(|s| many.contains(s))
            };
            while let Some(k) = groups.iter().position(|g| shares(g, &group, &met)) {
                let (g, mut of) = groups.swap_remove(k);
                group = join(Some(group), g);
                if of.len() > met.len() {
                    std::mem::swap(&mut of, &mut met);
                }
                met.append(&mut of);
            }
            groups.push((group, met));
        }
        let edges = Edges::of(&index.parts, index.terrain.as_deref());
        let mut each = Vec::new();
        for (_, met) in groups {
            let mut squares = Vec::new();
            let mut window: Option<[i64; 4]> = None;
            for (j, i) in met {
                let s = (i as i32, j as i32);
                if bound.is_none() {
                    cut(s).ok_or("a square not cut before")?;
                }
                window = Some(join(window, square_bb(s)));
                squares.push(s);
            }
            each.push((squares, window.ok_or("no square")?));
        }
        // Each group is cut by itself: what it reads is shared, and nothing it makes is.
        let widest = 2 * self.widest;
        let cut_group = |(squares, window): &(Vec<(i32, i32)>, [i64; 4])| {
            let window = grow(*window, SELECT + widest);
            let mut scene = Scene {
                open: true,
                terrain: Terrain::within(after, self.ground, window).map_err(|_| "the terrain")?,
                ..Scene::default()
            };
            // Whether a box comes into a square of the group (by a few millimetres more than a cut's window).
            let boxes: Vec<_> = (squares.iter().map(|s| grow(square_bb(*s), 8_000))).collect();
            let near = |b: &[i64; 4]| boxes.iter().any(|s| meets(s, b));
            // Each water of this scene's index in the whole scene's waters, which lists every child's in order.
            let (mut all_waters, mut water_at) = (0u32, Vec::new());
            for &c in after.children(gh).ok_or("no ground")? {
                let Some(id) = after.node(c).map(|n| n.id()) else {
                    continue;
                };
                let Some(p) = index.parts.get(&id) else {
                    continue;
                };
                let n = p.scene.waters.len() as u32;
                if p.bb.is_some_and(|b| meets(&b, &window)) {
                    water_at.extend(all_waters..all_waters + n);
                    scene.add(within(&p.scene, &window));
                }
                all_waters += n;
            }
            scene.doorways.extend(
                index
                    .gates
                    .iter()
                    .filter(|d| meets(&door_bb(d), &window))
                    .cloned(),
            );
            let terrain = scene.terrain.clone();
            read_by(&mut scene, &near, radius).map_err(|_| "the scene")?;
            let only = squares.iter().copied().collect();
            let mut open = OpenGround(
                prepare_on(
                    &scene,
                    radius,
                    Turn::NONE,
                    Some((&only, &|c| {
                        edges.high_by(c, &|side| near(&grow(side, affect(radius))))
                    })),
                )
                .map_err(|_| "the scene")?,
                None,
            );
            open.1 = terrain;
            let mut out = Vec::new();
            for &(i, j) in squares {
                let p = open.cut_square(i, j);
                let on = open.on_terrain(&p.pieces);
                // Its wet pieces too (#5602): what stands on a shore takes its ground from the water as from the dry.
                let wet = open
                    .cut_water(i, j)
                    .into_iter()
                    .map(|(w, pc)| (water_at.get(w as usize).copied().unwrap_or(w), pc))
                    .collect();
                out.push(((i, j), p.pieces, p.meets, on, wet));
            }
            Ok((out, open.headroom().clone()))
        };
        let mut out = Vec::new();
        let mut headroom = super::Headroom::default();
        for group in crate::pieces::each(&each, cut_group) {
            let (cut, room) = group?;
            cut.iter().for_each(|(at, ..)| headroom.update(*at, &room));
            out.extend(cut);
        }
        // In one order whatever the groups': by square, z then x, as one box of squares is listed.
        out.sort_by_key(|(s, ..)| (s.1, s.0));
        Ok(Recut {
            squares: out,
            headroom,
            index,
            gates_moved,
            near: reread,
            terrain_at,
            tiled: tiled.is_some(),
            gone,
        })
    }

    /// Every doorway of the open ground's scene, in its order.
    fn doorways(&self, gh: replica::tree::Handle, tree: &Tree) -> Vec<Doorway> {
        let mut out = Vec::new();
        for &c in tree.children(gh).unwrap_or(&[]) {
            if let Some(p) = tree.node(c).and_then(|n| self.parts.get(&n.id())) {
                out.extend(p.scene.doorways.iter().cloned());
            }
        }
        out.extend(self.gates.iter().cloned());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #10541: an outline lies in the boxes it is cut again by, and whatever it encloses in the squares they come into,
    /// also where it crosses itself; and a long narrow one is cut along its line, not over the box between its ends.
    #[test]
    fn the_boxes_along_an_outline_hold_all_of_it_and_little_more() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut drawn = |m: i64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % (2 * m as u64 + 1)) as i64 - m
        };
        let held = |boxes: &[[i64; 4]], p: Xz| {
            boxes
                .iter()
                .any(|b| b[0] <= p[0] && p[0] <= b[2] && b[1] <= p[1] && p[1] <= b[3])
        };
        let squares = |b: &[i64; 4]| b.map(|v| v.div_euclid(SQUARE * 1000));
        let (mut enclosed, mut on) = (0, 0);
        for case in 0..400 {
            let wide = [4_000_000, 40_000_000, 200_000_000][case % 3];
            let ring: Vec<Xz> = (0..3 + case % 9)
                .map(|_| [drawn(wide), drawn(wide)])
                .collect();
            let mut boxes = Vec::new();
            along(&ring, &mut boxes);
            for _ in 0..60 {
                let p = [drawn(wide), drawn(wide)];
                if wound(&ring, p) {
                    enclosed += 1;
                    let cut: Vec<_> = boxes.iter().map(squares).collect();
                    let at = p.map(|v| v.div_euclid(SQUARE * 1000));
                    assert!(held(&cut, at), "case {case}: {p:?} of {ring:?}");
                    let wider: Vec<_> = boxes.iter().map(|b| grow(*b, SQUARE * 1000)).collect();
                    assert!(held(&wider, p), "case {case}: {p:?} of {ring:?}");
                }
            }
            for (k, a) in ring.iter().enumerate() {
                let (b, t) = (ring[(k + 1) % ring.len()], drawn(500) + 500);
                let p = [0, 1].map(|c| a[c] + (b[c] - a[c]) * t / 1000);
                on += 1;
                assert!(held(&boxes, p), "case {case}: {p:?} on {ring:?}");
            }
        }
        assert!(
            enclosed > 3_000 && on > 2_000,
            "{enclosed} enclosed, {on} on an edge"
        );
        // A road 8 m wide and 2 km by 1.5 km from end to end.
        let road =
            [[0, 0], [2_000, 1_500], [1_995, 1_507], [-5, 7]].map(|p| p.map(|m| m * 1_000_000));
        let mut boxes = Vec::new();
        along(&road, &mut boxes);
        let met: BTreeSet<_> = boxes
            .iter()
            .flat_map(|b| {
                let [i0, j0, i1, j1] = squares(b);
                (i0..=i1).flat_map(move |i| (j0..=j1).map(move |j| (i, j)))
            })
            .collect();
        assert!(
            (200..700).contains(&met.len()),
            "{} squares of the box's 11,750",
            met.len()
        );
    }
}
