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
//!   its own bounds (#5216): changes whose squares meet are cut together as one box of squares, and changes far apart
//!   leave the squares between them as they are. Each box of squares is cut from a scene of the parts that meet it,
//!   grown by [`SELECT`] and twice the widest doorway, on the terrain under it alone.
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
    Doorway, F_WHILE_JOINED, FLOOR, Scene, Surface, TREAD_DEPTH, Terrain, Water, Xz, drawn_box,
    high_edges, kind_of, looks_about, may_fill, span_of, surfaces_held, xform_to,
};
use super::{Meet, OpenGround, Piece, SQUARE, Wet, prepare_on};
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
/// stands about them, one that is no ground now for what lies over it among them. `None`: it has none.
fn floors_about(tree: &Tree, gh: Handle, h: Handle) -> Result<Option<[i64; 4]>, String> {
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

    /// Each child's part of the open ground's scene, in no set order (#6290: the box what stands on it covers).
    pub fn scenes(&self) -> impl Iterator<Item = &Scene> {
        self.parts.values().map(|p| &*p.scene)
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

    /// The child of the ground whose part of the scene holds the doorway `link` (a step off one of its floors, a
    /// doorway it places), if one does (#8213).
    pub fn holder(&self, link: Id) -> Option<Id> {
        self.parts
            .iter()
            .find(|(_, p)| p.scene.doorways.iter().any(|d| d.link == link))
            .map(|(k, _)| *k)
    }

    /// The open ground's own doorways (its gates), as the index holds them: for tests.
    #[cfg(test)]
    pub fn gates(&self) -> &[Doorway] {
        &self.gates
    }

    /// Each child's part of the scene, by child, as text: for tests, which hold an index cut alone against a whole one.
    #[cfg(test)]
    pub fn parts(&self) -> BTreeMap<Id, String> {
        let text = |p: &Part| format!("{:?} {:?}", p.bb, p.scene);
        self.parts.iter().map(|(k, p)| (*k, text(p))).collect()
    }

    /// The children whose floors that may depend on what stands about them, as `whole` has them, reach past what is
    /// kept of them here ([`Part::about`]): a change beside one of those would not be seen (#9584). For tests.
    #[cfg(test)]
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
        let Some(raw) = self.raw else {
            return Vec::new();
        };
        let (lifted, waters) = self.over.get_or_init(|| {
            let scenes = || self.parts.values().map(|p| &p.scene);
            let covers: Vec<Surface> = scenes().flat_map(|s| s.covers.iter().cloned()).collect();
            let waters = scenes().flat_map(|s| s.waters.iter().cloned()).collect();
            (raw.with_tops(&covers), waters)
        });
        high_edges(raw, lifted, waters, c)
    }
}

fn bounds(s: &Scene) -> Option<[i64; 4]> {
    let mut bb = None;
    for b in &s.solids {
        ring_bb(&mut bb, &b.ring);
    }
    for f in s.footprints.iter().chain(&s.covers) {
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
    let past = |k: Id, what: &str, b: [i64; 4], e: [i64; 4]| {
        let out = b[0] < e[0] || b[1] < e[1] || b[2] > e[2] || b[3] > e[3];
        let mm = |[x0, z0, x1, z1]: [i64; 4]| {
            let [x0, z0, x1, z1] = [x0, z0, x1, z1].map(|v| v / 1000);
            format!("x {x0} to {x1} mm, z {z0} to {z1} mm")
        };
        out.then(|| {
            format!(
                "{} {what} {}, past the open ground's {}",
                show(k),
                mm(b),
                mm(e)
            )
        })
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
        if let Some(why) = past(k, "is drawn over", b, most) {
            return Ok(Some(why));
        }
    }
    for k in index.children(after, changed) {
        let Some(h) = after.handle(k) else { continue };
        let Some(b) = reach(after, ga, h)? else {
            continue;
        };
        if let Some(why) = past(k, "reaches", b, extent) {
            return Ok(Some(why));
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
    /// reach beside it.
    #[allow(clippy::too_many_arguments)]
    pub fn recut(
        &self,
        before: &BTreeSet<Id>,
        beside: &Beside,
        after: &Tree,
        changed: &[Id],
        radius: i64,
        terrain: bool,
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
        // #8366: new tiles are cut again where their samples differ, the rest of the terrain shared as it was. A tile
        // that came or went, or another tile size, moves the squares' extent: the whole ground is built.
        let (now, terrain_at) = match (terrain, &self.terrain) {
            (false, t) => (t.clone(), Vec::new()),
            (true, Some(old)) => {
                let new = Terrain::of(after, self.ground)
                    .map_err(|_| "the terrain")?
                    .ok_or("the terrain came or went")?;
                let (t, at) = old.changed(&new).ok_or("terrain tiles that came or went")?;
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
            // Its part of the open ground is as it was: only what stands beside it reads otherwise (below).
            if beside.only
                && let (Some(old), Some(new)) = (&old, &new)
                && new.reads_as(old)
            {
                parts.insert(k, new.clone());
                as_it_was.insert(k);
                continue;
            }
            for p in old.iter().chain(&new) {
                // A place's outline only widens the squares cut (`OpenGround::squares`), which the town's edge check
                // reads ([`crate::walk::town`]'s `inner`); a water is cut with its squares when every other water
                // keeps its index (below); ground cover within its outline, and its neighbours' edges (below).
                changed_bbs.extend(p.bb);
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
                again.extend(old.bb);
                again.extend(new.bb);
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
                by.extend(p.scene.covers.iter().filter_map(|c| ring_bounds(&c.ring)));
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
                if !by.iter().any(|x| meets(&b, x)) {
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
        if changed_bbs.is_empty() {
            return Ok(Recut {
                squares: Vec::new(),
                headroom: Default::default(),
                index,
                gates_moved,
                near: reread,
                terrain_at,
            });
        }
        // Each change, grown, and every doorway near it (a box beside one sets its depth), as the squares it meets
        // (least i, least j, most i, most j). Changes whose squares meet are cut together, as one box of squares;
        // changes apart are cut apart, so the squares between them are left as they are (#5216).
        let doors = index.doorways(gh, after);
        let sq = SQUARE * 1000;
        let mut groups: Vec<[i64; 4]> = Vec::new();
        for bb in changed_bbs {
            let mut affect = grow(bb, affect(radius));
            for d in &doors {
                let b = door_bb(d);
                if meets(&b, &affect) {
                    affect = join(Some(affect), b);
                }
            }
            let mut group = affect.map(|v| v.div_euclid(sq));
            while let Some(k) = groups.iter().position(|g| meets(g, &group)) {
                group = join(Some(group), groups.swap_remove(k));
            }
            groups.push(group);
        }
        let edges = Edges::of(&index.parts, index.terrain.as_deref());
        let mut out = Vec::new();
        let mut headroom = super::Headroom::default();
        for g in groups {
            let mut squares = Vec::new();
            let mut window: Option<[i64; 4]> = None;
            for j in g[1]..=g[3] {
                for i in g[0]..=g[2] {
                    let s = (i as i32, j as i32);
                    cut(s).ok_or("a square not cut before")?;
                    window = Some(join(window, square_bb(s)));
                    squares.push(s);
                }
            }
            let window = grow(window.ok_or("no square")?, SELECT + 2 * self.widest);
            let mut scene = Scene {
                open: true,
                terrain: Terrain::within(after, self.ground, window).map_err(|_| "the terrain")?,
                ..Scene::default()
            };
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
                    scene.add((*p.scene).clone());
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
            let only = squares.iter().copied().collect();
            let mut open = OpenGround(
                prepare_on(
                    &scene,
                    radius,
                    Turn::NONE,
                    Some((&only, &|c| edges.high(c))),
                )
                .map_err(|_| "the scene")?,
                None,
            );
            open.1 = terrain;
            for (i, j) in squares {
                let p = open.cut_square(i, j);
                headroom.update((i, j), open.headroom());
                let on = open.on_terrain(&p.pieces);
                // Its wet pieces too (#5602): what stands on a shore takes its ground from the water as from the dry.
                let wet = open
                    .cut_water(i, j)
                    .into_iter()
                    .map(|(w, pc)| (water_at.get(w as usize).copied().unwrap_or(w), pc))
                    .collect();
                out.push(((i, j), p.pieces, p.meets, on, wet));
            }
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
