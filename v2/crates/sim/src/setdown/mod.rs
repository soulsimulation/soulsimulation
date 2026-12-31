//! Putting a thing down where there is no slot (Engine v2 E4, #2772): a Soul sets what it holds, or what it makes,
//! on the ground or on any surface, at a described spot, facing a described way. No code here names a kind.
//!
//! - **One effect, set down.** The hand's slot hands the thing to an at-rest owner of its motion: T4's rest track
//!   (`Owner::Track(Track::Rest)`, `v2/docs/pose.md` rule 8; [`SetDown::hand_off`]), with the pose kept and the
//!   velocity zero, the same owner a thrown thing lands to (N14). The change of parent is T1's leave and arrive under
//!   one transfer id ([`crate::slots::hands::transfer`]'s shape, with the pose chosen here), so at every position of
//!   the log the thing has exactly one parent. Its new parent is the room or the open ground it stands in, or the
//!   thing it rests on where that thing admits things (a window's sill rests it in the window's room). Its support is
//!   the surface it rests on. "Make at a spot" is the same choice, written as the thing's create there (F4's make);
//!   picking up again is B4's take.
//! - **The words** are Soul Actions' one list (`replica::kinds::place::Word`, `packages/form-rules/placements.json`).
//!   `next_to`, `in_front_of`, `behind`, `against`, `in` and `middle` are E2's described spots (`replica::select`:
//!   by, front, behind, by, middle), resolved on the tree as the client resolves them; `here` is where the body
//!   stands; `on` is the anchor's top (the highest of its tops the thing fits wholly on, or a window's sill), at a
//!   place where the thing rests in none of the anchor's other boxes (`rests_in`, #8503); `facing` turns the thing
//!   where it rests. A thing's tops are those its entry states (`geometry.tops`, #10175), measured from what is drawn;
//!   where it states none, the tops of its boxes ([`tops_for`]). E2's refusals stand (`spot.no-front` for in front
//!   of or behind a thing with none).
//! - **The engine's choice, recorded.** From the spot the words give, the nearest place that fits is taken
//!   ([`Chosen`]: its ring and place, as N9's tables number them): on the ground, rings [`PITCH`] apart out to
//!   [`RINGS`], a place whose middle a body could stand on (N3's ground, never in a doorway or on a stair:
//!   `crate::spots::Ground`), whose footprint overlaps no other thing's and no standing body; on a surface, the
//!   footprint inside the top, turned square to it by the quarter nearest the facing asked, clear of what already
//!   rests there. None: `setdown.no-room`. `here` takes them in the body's own order: in front of it first, then
//!   beside it, then behind it, the nearest first in each, and last what lies past a wall, a fence or any other thing
//!   that stands between ([`round_a_body`], #9535).
//! - **Facing** is toward a node, as it was, or to the wall (its back to the anchor it is set against); a thing whose
//!   kind says it has no front is refused `setdown.no-front` for the first and the last. As it was is as it is held:
//!   what trails behind its hand (`replica::tree::Sizes::trails`: a cup by its handle, a bowl by its rim) stands with
//!   its hold to the side of the hand that carried it, not away from the body ([`beside_its_hand`]); where it has no
//!   place so, as the hand's slot has it.
//! - **Two outlines** (`replica::kinds::place::Outlines`): what the thing may not overlap (its footprint) and what
//!   walkers go round (its box). A thing made here is given its walk outline as its boxes (N1's solids field), so the
//!   ground is cut round it; a flat thing (a chalk mark, a rug) has none, so setting it down rebuilds no ground. A
//!   thing that already has boxes (an imported crate) keeps them. Which ground a commit touches, and its rebuild on
//!   the tick it commits, are G3's (`crate::ground::touched`, `crate::walk::town::Town::rebuild` and `install`).
//! - **Safe, by G2's one function.** [`judge`] hands the would-be part to the safety rule (`crate::edit::safety`)
//!   with the bodies as they stand: a set-down that would bury a body or leave it no way out is refused by the rule's
//!   name (`edit.would-bury`, `edit.would-cut-off`), naming the Soul, before it commits; it is judged again on the
//!   commit tick against the bodies as they are then. A place on the ground so refused is passed over for the next
//!   nearest ([`plan_from`], by the caller); the refusal is given only where none is left.
//! - **Through another thing** (#8001): a thing that would rest inside another thing's box is refused
//!   `edit.overlaps-thing`, naming both, by the rule creator edits use (`crate::edit::safety::overlaps`); on a top it
//!   touches the top and is set down.
//!
//! - **As large as its entry says** (#9948): a thing carried in the hand that has no boxes (a cup, a book) counts as
//!   large as its entry states ([`Bulk`]), the one set down and those that stand there, so a second cup goes beside the
//!   first. What is flat ([`LOW`]) or is there to be sat or lain on (a rug, a mat, a blanket) keeps nothing off. A thing
//!   larger than a top goes on it as one of no size does, where nothing stands. It is asked of what a Soul puts down:
//!   what the world puts down itself, a thing made here or one left behind, only prefers such a place. Where the rules
//!   hold no sizes ([`Rules::sizes`]) nothing is asked.
//! - **Beside what stands on a top** (#10338): `next_to`, `against`, `in_front_of` and `behind` a thing that stands on
//!   another thing's top, 0.2 m or more over the floor, is a place on that same top (a shelf's same board): clear of
//!   what stands there, that thing included, the nearest to it first ([`stands_on`]). With no room there it is refused
//!   `setdown.no-room`, with what to do instead, and stays in the hand; it never goes down on the floor unsaid. The same
//!   is said of what a hand carries that stands in a place for things in general (a shelf's) where no top is known.
//!   A thing too high or too large for that top (a chair, a rug: [`GOES_ON_TOPS`]) goes on the ground by it, as does
//!   what is put beside a thing in a place made for it alone, beside one under way, on a thing the asker may not use,
//!   and beside what stands on the ground, a floor or a deck itself. When the thing named is taken away while another
//!   lands on the place chosen, the set-down is planned again and finds nothing to be beside on that top: it goes on
//!   the ground by its holder (read from the code, not tested).
//! - **Within reach** (#8798): a resident's set-down gives how far its body reaches ([`Ask::reach`], the form's own
//!   allowance, which the caller reads from the form's rule). It is measured on the plan (x and z) from where the body
//!   is to the nearest point of the thing's own outline at the place chosen ([`gap`]). Past it: `out-of-reach`, the
//!   thing stays in the hand, and the answer names a point to walk to from which the same words choose the same place
//!   ([`walk_to`]). `here` takes only places within it, else `setdown.no-room`; `on` takes the place on the top nearest
//!   its middle of those within it, when there is one. A set-down with no reach given is never refused for it.
//!
//! Not here: digging, hanging on walls, throwing (N14), how long a loose thing lasts (F10), the world-side routing of
//! a Soul's act to this effect (C2), walking to the spot (the act's walk, N9).

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use replica::bodies::{F_DEFAULT_FAMILY, read_default_family};
use replica::edit::Unsafe;
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Refusal, Rest,
    TransferRec,
};
use replica::encode::{Name, Value, encode};
use replica::ids::{Id, Minter};
use replica::kinds::defined::BOUNDS_MOST_MM;
use replica::kinds::place::{Facing, Outlines, Word};
use replica::kinds::sizes::Size;
use replica::kinds::solid;
use replica::pose::{Frame, HandOff, Owner, Pose, Quat, Support, Track, Vec3};
use replica::select::{self, Anchor, Spot};
use replica::time::Micros;
use replica::tree::{Handle, Rules, Tree};
use replica::world_model::{Audience, show};

use crate::activity::carry::{Quad, yaw_toward};
use crate::compare::{Boxes, Pairs};
use crate::edit::safety::{self, Who};
use crate::ground::scene::{F_LINE, F_OUTLINE, F_SOLIDS, F_SURFACES, Terrain, Xform, xform_to};
use crate::ground::{BODY_HIGH, STEP, cut_round};
use crate::moves::Side;
use crate::slots::hands::Entry;
use crate::spots::Ground;

type R<T> = Result<T, Refusal>;
/// The least and the most x and z a footprint reaches, µm.
type Bounds = ([i64; 2], [i64; 2]);

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

fn err(e: impl std::fmt::Debug) -> Refusal {
    Refusal {
        name: "setdown.frame",
        detail: format!("{e:?}"),
    }
}

/// Between rings on the ground, and between neighbouring places on a ring, µm.
pub const PITCH: i64 = 100_000;
/// Rings round the spot on the ground (3 m).
pub const RINGS: i64 = 30;
/// Between places on a surface, µm.
pub const SURFACE_PITCH: i64 = 50_000;
/// A window's sill, read as a strip this deep across its width (the wall and its ledge), mm: N1's facts give its width and height, not its
/// depth.
pub const SILL_DEPTH: i64 = 400;
/// The least height a thing is counted as having when it meets what stands beside it, mm (a chalk mark meets a rug).
pub const LOW: i64 = 50;
/// N1's fields a window carries (`v2/crates/import-eden`): its width and its sill's height, mm.
pub const F_WIDTH: u64 = 8;
pub const F_SILL: u64 = 10;

/// What is set down: a thing the body holds, or a thing made at the spot (F4's make, with no slot).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Held(Id),
    Make(Name),
}

/// A set-down as asked: by whom, what, the words, and the bodies standing (each a Soul's body, where it stands, µm in
/// the root's frame, and its size class), which no place is chosen under: each kept clear by its own class's radius,
/// as its class's ground is cut round the thing (#6320).
#[derive(Clone, Debug)]
pub struct Ask<'a> {
    pub soul: Id,
    pub body: Id,
    pub what: What,
    pub word: Word,
    pub anchor: Option<Id>,
    pub facing: Facing,
    pub bodies: &'a [(Vec3, Size)],
    /// How far the body reaches, for a set-down a resident asks (#8798); `None` for one that is not judged by reach.
    pub reach: Option<Reach>,
    /// The way the body faces, in its own pose's axes: [`AHEAD`], or in a slot that slot's front
    /// ([`crate::slots::slot_front`]).
    pub ahead: Vec3,
}

/// The way a body in no slot faces, in its own pose's axes: its +x.
pub const AHEAD: Vec3 = Vec3 {
    x: 1_000_000,
    y: 0,
    z: 0,
};

/// How far a resident's body reaches to put a thing down (#8798): where the body is, µm in the root's frame (where it
/// stands, or its place when it sits or lies), and how far from there the thing's outline may be on the plan, µm. The
/// allowance is the caller's: the one a form's own put has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    pub from: Vec3,
    pub um: i64,
    /// The body's size class, so a point it is sent to is clear of the other bodies.
    pub size: Size,
}

/// The engine's choice: the thing, its new parent, its pose there, what it rests on, and the place taken (its ring
/// and its number on the ring, from the spot the words gave).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub thing: Id,
    pub parent: Id,
    pub pose: Pose,
    pub surface: Id,
    pub ring: u16,
    pub k: u16,
}

/// A set-down worked out: the choice, the entries of its one part, the hand-off to rest (none for a thing made at
/// rest), and whether the thing has a walk outline (so its commit asks for G3's rebuild).
#[derive(Clone, Debug)]
pub struct SetDown {
    pub chosen: Chosen,
    pub entries: Vec<Entry>,
    pub hand_off: Option<HandOff>,
    pub walk: bool,
    /// The thing's outline where it goes, on the plan of its new parent's frame, µm ([`gap`]).
    pub outline: Vec<Quad>,
    /// The height of the floor or ground it rests on, µm in its new parent's frame; `None` on a top ([`gap`]).
    pub rest: Option<i64>,
}

/// What a set-down reads: the tree, the admit rules, the ground for a body's middle (N9's), a kind's outlines (K3's
/// section 7, `None` for a kind that gives none), the zone's header, and the ids to mint from.
pub struct World<'a> {
    pub tree: &'a Tree,
    pub rules: &'a Rules,
    pub ground: &'a mut dyn Ground,
    /// The ground of the asking body's class where it is not the standard one, when there is one (#8843): where a body
    /// of that class out of reach is sent to stand ([`walk_to`]). None: such a body is named no point.
    pub sized: Option<&'a dyn Ground>,
    pub outlines: &'a dyn Fn(&Name) -> Option<Outlines>,
    /// Whether a thing is one the asker cannot see: none such is named as a next step (#9948).
    pub unseen: &'a dyn Fn(Id) -> bool,
    pub header: &'a Header,
    pub mint: &'a mut Minter,
}

/// A footprint on the root's ground plane, µm, with its height span: its bounds square to the axes, and for a box a
/// turn left square to none, its own turned outline.
#[derive(Clone, Copy, Debug)]
struct Foot {
    /// Whose it is.
    of: Id,
    lo: [i64; 2],
    hi: [i64; 2],
    y0: i64,
    y1: i64,
    /// Its bottom above its own node's origin, µm: what stands on a floor starts near 0.
    base: i64,
    /// A turned box's own outline on the plan (#8898): a wall of a building turned 33 degrees meets what its outline
    /// meets, not all its bounds cover (the rooms beside it, the ground outside it).
    ring: Option<[[i64; 2]; 4]>,
    /// It is a thing's of no boxes ([`Bulk`]): it stands at its own height alone, so on the ground one on a table or on
    /// another floor is not met.
    sized: bool,
}

impl Foot {
    /// Whether it overlaps the footprint `lo`..`hi` (square to the axes) by more than nothing: its bounds do, and a
    /// turned box's outline does too, along each of its own edges' normals (the axes' are its bounds').
    fn meets(&self, lo: [i64; 2], hi: [i64; 2]) -> bool {
        if !(self.lo[0] < hi[0] && lo[0] < self.hi[0] && self.lo[1] < hi[1] && lo[1] < self.hi[1]) {
            return false;
        }
        let Some(ring) = &self.ring else { return true };
        let quad = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
        for i in 0..2 {
            let (p, q) = (ring[i], ring[i + 1]);
            let n = [i128::from(q[1] - p[1]), i128::from(p[0] - q[0])];
            if n == [0, 0] {
                continue;
            }
            let ((alo, ahi), (blo, bhi)) = (span(n, ring), span(n, &quad));
            // Strictly, as the bounds are: a footprint of no size (a point) meets a box it lies inside.
            if !(alo < bhi && blo < ahi) {
                return false;
            }
        }
        true
    }

    /// Whether the straight line on the plan from `a` to `b` runs through it or along its edge (two pieces of a wall
    /// joined on that very line stand in its way); with `b` at `a`, whether that point lies in it or on its edge.
    fn crossed(&self, a: [i64; 2], b: [i64; 2]) -> bool {
        let square = [
            self.lo,
            [self.hi[0], self.lo[1]],
            self.hi,
            [self.lo[0], self.hi[1]],
        ];
        let ring = self.ring.unwrap_or(square);
        [(ring[0], ring[1]), (ring[1], ring[2]), (a, b)]
            .into_iter()
            .all(|(p, q)| {
                let n = [i128::from(q[1] - p[1]), i128::from(p[0] - q[0])];
                let ((rlo, rhi), (lo, hi)) = (span(n, &ring), span(n, &[a, b]));
                n == [0, 0] || (rlo <= hi && lo <= rhi)
            })
    }
}

/// The least and the most of `points` along `n`.
fn span(n: [i128; 2], points: &[[i64; 2]]) -> (i128, i128) {
    points
        .iter()
        .map(|v| n[0] * i128::from(v[0]) + n[1] * i128::from(v[1]))
        .fold((i128::MAX, i128::MIN), |(a, b), d| (a.min(d), b.max(d)))
}

fn um(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).ok()?.checked_mul(1000),
        Value::Nint(n) => (-1 - i64::try_from(*n).ok()?).checked_mul(1000),
        _ => None,
    }
}

fn rows(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        _ => &[],
    }
}

fn yaw(mdeg: i64) -> R<Quat> {
    Quat::from_yaw_mdeg(mdeg).map_err(err)
}

/// A node's boxes (N1's solids), each as its middle and turn in the node's frame and its half sizes and height span,
/// µm.
fn boxes(tree: &Tree, h: Handle) -> Vec<(Xform, [i64; 2], [i64; 2])> {
    let Some(v) = tree
        .node(h)
        .and_then(|n| n.fields().get(&F_SOLIDS).cloned())
    else {
        return Vec::new();
    };
    rows(&v)
        .iter()
        .filter_map(|r| {
            // One value too large to count leaves the box out, never the next value in its stead.
            let n: Vec<i64> = rows(r).iter().take(7).map(um).collect::<Option<_>>()?;
            let [cx, cz, hx, hz, yaw_um, y0, y1] = n[..] else {
                return None;
            };
            Some((
                Xform {
                    pos: Vec3::new(cx, 0, cz),
                    rot: Quat::from_yaw_mdeg(yaw_um / 1000).ok()?,
                },
                [hx, hz],
                [y0, y1],
            ))
        })
        .collect()
}

/// A top of a thing, in its own frame, µm: its middle and turn on the plan, its half sizes and its height.
type Top = (Xform, [i64; 2], i64);

/// The tops of a thing's boxes: what it is set down on where its entry states no top.
fn box_tops(tree: &Tree, h: Handle) -> Vec<Top> {
    let own = boxes(tree, h).into_iter();
    own.map(|(x, half, ys)| (x, half, ys[1])).collect()
}

/// The tops a thing's entry states (#10175). One too large to count is none.
fn stated_tops(rules: &Rules, tree: &Tree, h: Handle) -> Vec<Top> {
    let um = |mm: i64| mm.checked_mul(1000);
    let read = |t: &replica::kinds::ways::Top| {
        let x = Xform {
            pos: Vec3::new(um(t.at[0])?, 0, um(t.at[1])?),
            rot: Quat::IDENTITY,
        };
        let half = [um(t.size[0])? / 2, um(t.size[1])? / 2];
        Some((x, half, um(t.top)?))
    };
    tree.node(h)
        .and_then(|n| rules.sizes_of(tree, n.id()))
        .map(|s| s.tops.iter().filter_map(read).collect())
        .unwrap_or_default()
}

/// Whether the overlap rule judges `thing` a solid (`crate::edit::safety::overlaps`): its boxes together span
/// [`safety::LOW`] or more in height.
fn judged_solid(tree: &Tree, thing: Id) -> bool {
    let own = tree.handle(thing).map(|h| boxes(tree, h));
    let own = own.unwrap_or_default();
    let foot = own.iter().map(|(_, _, ys)| ys[0]).min();
    let top = own.iter().map(|(_, _, ys)| ys[1]).max();
    match (foot, top) {
        (Some(y0), Some(y1)) => y1.saturating_sub(y0) >= safety::LOW,
        _ => false,
    }
}

/// How far in from a stated top's sides it is asked whether a box covers the whole of it ([`covers`]), µm.
const TOP_SIDE: i64 = 30_000;

/// Whether box `s` covers the whole of the top about `x` (the root's frame) at height `y`, `half` wide and deep, but for
/// [`TOP_SIDE`], and starts no higher than it: such a box is the thing's outer box, as high as the highest thing on it,
/// and nothing that stands on that top or hangs over it.
fn covers(s: &solid::Solid, (x, y): (&Xform, i64), half: [i64; 2]) -> bool {
    if s.y0 > y {
        return false;
    }
    let [u, v] = half.map(|h| (h - TOP_SIDE).max(0));
    [(-u, -v), (u, -v), (u, v), (-u, v)]
        .into_iter()
        .all(|(u, v)| {
            x.point(Vec3::new(u, 0, v))
                .is_ok_and(|p| in_ring(&s.ring, [p.x, p.z]))
        })
}

/// The tops `thing` is set down on of the thing `h`, which stands at `at` (its place and whether it is tilted), and
/// whether its entry states them (#10175): the stated ones, and then no other, since a box may be a table's leg, or as
/// high as the lamp on it; else each of its boxes'. A tilted thing's stated tops are not level, so they are not asked.
/// Nor are they for a thing the overlap rule judges, where one of the boxes `own` covers a stated top and reaches over
/// it: that rule reads the box, and would refuse what is planned inside it, so such a thing goes on the box.
fn tops_for(
    rules: &Rules,
    tree: &Tree,
    h: Handle,
    (at, tilted): (&Xform, bool),
    thing: Id,
    own: &[(solid::Solid, [i64; 4])],
) -> (Vec<Top>, bool) {
    let stated = match tilted {
        true => Vec::new(),
        false => stated_tops(rules, tree, h),
    };
    let under_a_box = |(x, half, y): &Top| {
        let Ok(x) = then(at, x) else { return false };
        let y = x.pos.y.saturating_add(*y);
        own.iter()
            .any(|(s, _)| s.y1 > y.saturating_add(safety::TOUCH) && covers(s, (&x, y), *half))
    };
    if stated.is_empty() || (judged_solid(tree, thing) && stated.iter().any(under_a_box)) {
        return (box_tops(tree, h), false);
    }
    (stated, true)
}

/// Where a thing put in `node` at `p` (its own frame, µm) with no slot and no support rests (#7503, a creator's place in
/// a table): raised out of each of the node's boxes (its solids) whose footprint holds the point and whose height span
/// holds its height, to that box's top, again while it stands in another (boxes stacked). None when it stands in none:
/// a box wholly above it (a lintel, a stair over it, a shelf board) is left alone, and the ground, a floor or a place
/// has none. The box under a top ([`crate::ground::scene::under_top`]) counts as one of its boxes (#7503).
pub fn rest_on(tree: &Tree, node: Id, p: Vec3) -> Option<i64> {
    let h = tree.handle(node)?;
    // The box under its top (a table's, a shelf's: its legs or sides spanning up to its top slot), which its own boxes
    // leave out, is one of them, from its own foot: a thing put at the foot of a table stands on its top.
    let under = crate::ground::scene::under_top(tree, h).map(|([x0, z0, x1, z1], y0, y1)| {
        (
            Xform {
                pos: Vec3::new((x0 + x1) / 2, 0, (z0 + z1) / 2),
                rot: Quat::IDENTITY,
            },
            [(x1 - x0) / 2, (z1 - z0) / 2],
            [y0.min(0), y1],
        )
    });
    let over: Vec<[i64; 2]> = boxes(tree, h)
        .into_iter()
        .chain(under)
        .filter(|(bx, half, _)| {
            into(bx, Vec3::new(p.x, 0, p.z))
                .is_ok_and(|q| q.x.abs() <= half[0] && q.z.abs() <= half[1])
        })
        .map(|(_, _, ys)| ys)
        .collect();
    let mut y = p.y;
    for _ in 0..over.len() {
        let Some(top) = over
            .iter()
            .filter(|ys| ys[0] <= y && y < ys[1])
            .map(|ys| ys[1])
            .max()
        else {
            break;
        };
        y = top;
    }
    (y > p.y).then_some(y)
}

/// A ring's bounds on the plan: `[x0, z0, x1, z1]`.
fn ring_bounds(r: &Quad) -> [i64; 4] {
    r.iter()
        .fold([i64::MAX, i64::MAX, i64::MIN, i64::MIN], |b, v| {
            [
                b[0].min(v[0]),
                b[1].min(v[1]),
                b[2].max(v[0]),
                b[3].max(v[1]),
            ]
        })
}

/// Whether rings `a` and `b` overlap on the plan by more than [`safety::TOUCH`] along every separating axis of the
/// two: the measure the overlap rule calls through, not touching (`crate::edit::safety::overlaps`), in its own whole
/// numbers, so a place the judge would let touch is never passed over here.
fn through_plan(a: &Quad, b: &Quad) -> bool {
    let touch = i128::from(safety::TOUCH);
    for ring in [a, b] {
        for i in 0..4 {
            let (p, q) = (ring[i], ring[(i + 1) % 4]);
            // The edge's normal, unscaled: depths along it are in µm times its length.
            let n = [i128::from(q[1] - p[1]), i128::from(p[0] - q[0])];
            let len2 = n[0] * n[0] + n[1] * n[1];
            if len2 == 0 {
                continue;
            }
            let span = |r: &Quad| {
                r.iter()
                    .map(|v| n[0] * i128::from(v[0]) + n[1] * i128::from(v[1]))
                    .fold((i128::MAX, i128::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)))
            };
            let ((alo, ahi), (blo, bhi)) = (span(a), span(b));
            let depth = ahi.min(bhi) - alo.max(blo);
            if depth <= 0
                || depth
                    .checked_mul(depth)
                    .is_some_and(|d2| d2 <= touch * touch * len2)
            {
                return false;
            }
        }
    }
    true
}

/// Whether a thing `h` tall, its bottom at the level `y` and its footprint `foot` (the root's frame, µm), would rest
/// in one of the boxes `own` of what it is set on, each with its plan bounds (#8503): one that meets its height span
/// and its footprint both by more than [`safety::TOUCH`], as the overlap rule judges a thing through another
/// (`edit.overlaps-thing`). What a thing rests clear of is what lies under its own footprint, as a carried load's
/// set-down reads what bears it (`crate::activity::carry::rest_top`, #8569), never only the one top it was tried on.
/// The top it stands on, a layer no thicker than a touch and a box wholly above it are none of them. A box's bounds
/// are tested before its ring, so a thing of many boxes is read cheaply.
fn rests_in(own: &[(solid::Solid, [i64; 4])], foot: &Quad, y: i64, h: i64) -> bool {
    let fb = ring_bounds(foot);
    own.iter().any(|(s, sb)| {
        y.saturating_add(h).min(s.y1).saturating_sub(y.max(s.y0)) > safety::TOUCH
            && fb[0] < sb[2]
            && sb[0] < fb[2]
            && fb[1] < sb[3]
            && sb[1] < fb[3]
            && through_plan(foot, &s.ring)
    })
}

fn then(a: &Xform, b: &Xform) -> R<Xform> {
    Ok(Xform {
        pos: a.point(b.pos).map_err(err)?,
        rot: a.rot.then(b.rot).map_err(err)?,
    })
}

fn root_of(tree: &Tree, id: Id) -> R<Xform> {
    let h = tree.handle(id).ok_or_else(|| err(show(id)))?;
    xform_to(tree, h, tree.root()).map_err(err)
}

/// The inverse turn, in its one byte form (q and -q are one turn).
fn inv(q: Quat) -> R<Quat> {
    let [w, x, y, z] = q.parts();
    Quat::new(w, -x, -y, -z)
        .or_else(|_| Quat::new(-w, x, y, z))
        .map_err(err)
}

/// A root-frame point in the frame `x` takes to the root.
fn into(x: &Xform, p: Vec3) -> R<Vec3> {
    inv(x.rot)?
        .rotate(p.minus(x.pos).map_err(err)?)
        .map_err(err)
}

/// The footprint of a box of half sizes `half` turned and placed by `x` (to the root), as root x and z bounds.
fn bounds(x: &Xform, half: [i64; 2]) -> R<([i64; 2], [i64; 2])> {
    let (mut lo, mut hi) = ([i64::MAX; 2], [i64::MIN; 2]);
    for p in corners(x, half)? {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    Ok((lo, hi))
}

/// The plan corners `[x, z]` of a box of half size `half` placed by `x`, round it in order (#8898).
fn corners(x: &Xform, half: [i64; 2]) -> R<[[i64; 2]; 4]> {
    let mut out = [[0; 2]; 4];
    for (k, (u, v)) in [(-1, -1), (1, -1), (1, 1), (-1, 1)].into_iter().enumerate() {
        let p = x
            .point(Vec3::new(u * half[0], 0, v * half[1]))
            .map_err(err)?;
        out[k] = [p.x, p.z];
    }
    Ok(out)
}

/// The two outlines of a node: its kind's, else read from its boxes (the footprint round them all; walked round when
/// one reaches N3's lowest blocking height).
fn outlines_of(w: &World, h: Handle) -> Option<Outlines> {
    let n = w.tree.node(h)?;
    if let Some(o) = (w.outlines)(n.kind()) {
        return Some(o);
    }
    let bs = boxes(w.tree, h);
    if bs.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = ([i64::MAX; 2], [i64::MIN; 2]);
    let mut top = 0;
    for (x, half, ys) in &bs {
        let (l, u) = bounds(x, *half).ok()?;
        lo = [lo[0].min(l[0]), lo[1].min(l[1])];
        hi = [hi[0].max(u[0]), hi[1].max(u[1])];
        top = top.max(ys[1]);
    }
    // Half the footprint round its middle: the boxes are seldom centred on the origin, so the larger side.
    let hx = lo[0].abs().max(hi[0].abs()) / 1000;
    let hz = lo[1].abs().max(hi[1].abs()) / 1000;
    let top = top / 1000;
    Some(Outlines {
        clear: [hx, hz],
        walk: (top >= replica::kinds::place::FLAT).then_some([hx, top, hz]),
        front: true,
    })
}

/// Bounds at the actual destination turn. Level destinations retain the authored outline and origin.
fn placed_bounds(tree: &Tree, thing: Id, turn: Quat) -> R<Option<Foot>> {
    let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
        return Ok(None);
    };
    if !solid::tilted(turn).map_err(err)? {
        return Ok(None);
    }
    let boxes = solid::now(n.fields(), Vec3::ZERO, turn).map_err(err)?;
    if boxes.is_empty() {
        return Ok(None);
    }
    let mut b = Foot {
        of: thing,
        lo: [i64::MAX; 2],
        hi: [i64::MIN; 2],
        y0: i64::MAX,
        y1: i64::MIN,
        base: 0,
        ring: None,
        sized: false,
    };
    for s in boxes {
        for p in s.ring {
            for (k, coordinate) in p.into_iter().enumerate() {
                b.lo[k] = b.lo[k].min(coordinate);
                b.hi[k] = b.hi[k].max(coordinate);
            }
        }
        b.y0 = b.y0.min(s.y0);
        b.y1 = b.y1.max(s.y1);
    }
    b.base = b.y0;
    Ok(Some(b))
}

/// Every footprint in the world the thing could meet: each box of a node, or a node's kind outline where it has no
/// boxes, in the root's frame. What `skip` names is left out with its subtree, and so is what is carried (in a slot with
/// no point, a hand's: it moves with its body); a thing seated in a slot that has a point (an assembly's part in its
/// place, a thing on a shelf) stands there and is met (#8001). What `own` names is left out but its children are not.
///
/// A thing carried in the hand that has no boxes is met at the size its entry states ([`Bulk`]), if it is near one of
/// `by` ([`SIZED_NEAR`]): only there is a size looked up.
fn feet(w: &World, skip: &BTreeSet<Id>, own: &BTreeSet<Id>, by: &[Vec3]) -> R<Vec<Foot>> {
    let tree = w.tree;
    let mut out = Vec::new();
    let mut stack = vec![tree.root()];
    while let Some(h) = stack.pop() {
        let Some(n) = tree.node(h) else { continue };
        if skip.contains(&n.id()) || crate::ground::scene::carried(tree, h) {
            continue;
        }
        stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        if own.contains(&n.id()) {
            continue;
        }
        // A place too far to count is no neighbour: every sum below is of places that can be counted.
        let Some(x) = xform_to(tree, boxes_of(tree, h), tree.root())
            .ok()
            .filter(counted)
        else {
            continue;
        };
        // A turned node whose boxes cannot be read is left out, as a level box's unreadable row is: one bad node never
        // stops another's set-down.
        let Ok(tilted) = solid::tilted(x.rot) else {
            continue;
        };
        if tilted {
            let Ok(selected) = solid::now(n.fields(), x.pos, x.rot) else {
                continue;
            };
            let has_boxes = !selected.is_empty();
            for b in selected {
                out.push(Foot {
                    of: n.id(),
                    lo: [
                        b.ring.iter().map(|p| p[0]).min().unwrap(),
                        b.ring.iter().map(|p| p[1]).min().unwrap(),
                    ],
                    hi: [
                        b.ring.iter().map(|p| p[0]).max().unwrap(),
                        b.ring.iter().map(|p| p[1]).max().unwrap(),
                    ],
                    y0: b.y0,
                    y1: b.y1,
                    base: b.y0 - x.pos.y,
                    ring: Some(b.ring),
                    sized: false,
                });
            }
            if has_boxes {
                continue;
            }
        }
        let bs = boxes(tree, h);
        let kind = if bs.is_empty() {
            (w.outlines)(n.kind())
        } else {
            None
        };
        let near = || {
            let within = |a: i64, b: i64| a.abs_diff(b) <= SIZED_NEAR.unsigned_abs();
            by.iter()
                .any(|p| within(x.pos.x, p.x) && within(x.pos.z, p.z))
        };
        let bulk = (bs.is_empty() && kind.is_none() && near())
            .then(|| Bulk::of(w.rules, tree, n.id()))
            .flatten()
            .filter(|b| b.bars);
        if bs.is_empty() && kind.is_none() && bulk.is_none() {
            continue;
        }
        let up = |d: i64| x.pos.y.checked_add(d);
        let mut push = |bx: &Xform, half: [i64; 2], ys: [i64; 2]| {
            if let Ok(b) = then(&x, bx)
                && let Ok((lo, hi)) = bounds(&b, half)
                && let (Some(y0), Some(y1)) = (up(ys[0]), up(ys[1]))
            {
                out.push(Foot {
                    of: n.id(),
                    lo,
                    hi,
                    y0,
                    y1,
                    base: ys[0],
                    // #8898: a box turned on the plan (its node's turn and its own) meets what its outline meets.
                    ring: corners(&b, half).ok(),
                    sized: bulk.is_some(),
                });
            }
        };
        for (bx, half, ys) in &bs {
            push(bx, *half, *ys);
        }
        if let Some(o) = kind {
            let h = o.walk.map_or(0, |w| w[1]) * 1000;
            push(
                &Xform::IDENTITY,
                [o.clear[0] * 1000, o.clear[1] * 1000],
                [0, h],
            );
        }
        if let Some(b) = bulk {
            push(&Xform::IDENTITY, b.half.map(|mm| mm * 1000), [0, b.high]);
        }
    }
    Ok(out)
}

/// The node in whose frame the boxes of `h` lie: its own, but the open ground's for a path or area thing on it, wherever
/// its own place is (#11261), as the cut reads them (`crate::ground::scene`).
pub(crate) fn boxes_of(tree: &Tree, h: Handle) -> Handle {
    let on_ground = || {
        let n = tree.node(h)?;
        let f = n.fields();
        let shaped = f.contains_key(&F_LINE) || f.contains_key(&F_OUTLINE);
        let has = f.get(&F_SOLIDS).is_some_and(|v| !rows(v).is_empty());
        (shaped && has).then_some(())?;
        let up = tree.handle(n.parent()?)?;
        replica::arrival::is_ground(tree.node(up)?.kind().as_str()).then_some(up)
    };
    on_ground().unwrap_or(h)
}

/// How far on the plan from the body, or from what a thing is set on or in, one with no boxes is met, µm: far past any
/// place tried there.
const SIZED_NEAR: i64 = 20_000_000;
/// How far from the root's origin along each axis a place is counted, µm: a million kilometres and more, so far within
/// what a number holds that no sum of two places leaves it.
const COUNTED: u64 = i64::MAX as u64 / 8;

/// Whether `x` is a place that can be counted ([`COUNTED`]).
fn counted(x: &Xform) -> bool {
    [x.pos.x, x.pos.y, x.pos.z]
        .iter()
        .all(|v| v.unsigned_abs() <= COUNTED)
}

/// How large a thing carried in the hand is that has no boxes, by its entry (#9948).
#[derive(Clone, Copy, Debug)]
struct Bulk {
    /// Half its width and half its depth, mm.
    half: [i64; 2],
    /// Its height, µm.
    high: i64,
    /// Whether it keeps others off: it is not flat ([`LOW`]), and not there to be sat or lain on.
    bars: bool,
}

impl Bulk {
    /// None for one with boxes of its own, one no hand carries, and one whose size is not known or too large to count
    /// ([`BOUNDS_MOST_MM`]).
    fn of(rules: &Rules, tree: &Tree, thing: Id) -> Option<Bulk> {
        let sizes = rules.sizes_of(tree, thing)?;
        let size = sizes.thing?;
        if size.iter().any(|mm| !(0..=BOUNDS_MOST_MM).contains(mm)) {
            return None;
        }
        let [x, high, z] = size;
        if !sizes.carried || !boxes(tree, tree.handle(thing)?).is_empty() {
            return None;
        }
        Some(Bulk {
            half: [(x + 1) / 2, (z + 1) / 2],
            high: high.checked_mul(1000)?,
            bars: high > LOW && !sizes.lain_on,
        })
    }
}

/// The outlines a held thing is put down by, and its [`Bulk`] when it has no boxes: one that would keep others off
/// takes its own size on the plan; a flat one, or a mat, goes where its middle has room.
fn held_outlines(w: &World, h: Handle, thing: Id, sized: bool) -> (Outlines, Option<Bulk>) {
    if let Some(o) = outlines_of(w, h) {
        return (o, None);
    }
    let bulk = sized.then(|| Bulk::of(w.rules, w.tree, thing)).flatten();
    let o = Outlines {
        clear: bulk.filter(|b| b.bars).map_or([0, 0], |b| b.half),
        walk: None,
        front: true,
    };
    (o, bulk)
}

/// The turn that points a thing's front (+z) along `d` (x, z).
fn front_toward(d: [i64; 2]) -> R<Quat> {
    let q = yaw_toward(d)?;
    let mut best: Option<(i128, Quat)> = None;
    for m in [90_000, 270_000] {
        let c = q.then(yaw(m)?).map_err(err)?;
        let f = c.rotate(Vec3::new(0, 0, 1 << 20)).map_err(err)?;
        let dot = i128::from(f.x) * i128::from(d[0]) + i128::from(f.z) * i128::from(d[1]);
        if best.is_none_or(|b| dot > b.0) {
            best = Some((dot, c));
        }
    }
    Ok(best.expect("two turns").1)
}

/// Whether a node's kind admits things as its children.
fn admits_things(rules: &Rules, tree: &Tree, h: Handle) -> bool {
    tree.node(h).is_some_and(|n| {
        rules
            .kinds
            .get(n.kind().as_str())
            .is_some_and(|k| k.children.contains("thing"))
    })
}

/// Whether the root-frame point `p` lies inside node `h`'s outline (N1's `F_OUTLINE`, mm in its frame).
fn holds(tree: &Tree, h: Handle, p: Vec3) -> bool {
    let Some(v) = tree
        .node(h)
        .and_then(|n| n.fields().get(&F_OUTLINE).cloned())
    else {
        return false;
    };
    let Ok(x) = xform_to(tree, h, tree.root()) else {
        return false;
    };
    let Ok(q) = into(&x, p) else { return false };
    let ring: Vec<[i64; 2]> = rows(&v)
        .iter()
        .filter_map(|r| match rows(r) {
            [a, b, ..] => Some([um(a)?, um(b)?]),
            _ => None,
        })
        .collect();
    in_ring(&ring, [q.x, q.z])
}

/// Whether plan point `q` lies inside `ring` (even-odd).
fn in_ring(ring: &[[i64; 2]], q: [i64; 2]) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > q[1]) != (b[1] > q[1]) {
            let t = i128::from(b[0] - a[0]) * i128::from(q[1] - a[1]);
            let x = i128::from(a[0]) + t / i128::from(b[1] - a[1]);
            if i128::from(q[0]) < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// The parent for a thing resting at root point `p` on node `on`: `on` when it admits things, else the child of it
/// whose outline holds `p` and admits things (a floor's room).
fn parent_at(w: &World, on: Id, p: Vec3) -> R<Id> {
    let tree = w.tree;
    let h = tree.handle(on).ok_or_else(|| err(show(on)))?;
    if admits_things(w.rules, tree, h) {
        return Ok(on);
    }
    tree.children(h)
        .unwrap_or(&[])
        .iter()
        .find(|c| admits_things(w.rules, tree, **c) && holds(tree, **c, p))
        .and_then(|c| tree.node(*c).map(|n| n.id()))
        .ok_or_else(|| Refusal {
            name: "setdown.no-room",
            detail: format!("no room of {} holds the spot", show(on)),
        })
}

/// The nearest ancestor of `id` (or `id`) that admits things.
fn admitting(w: &World, id: Id) -> R<Id> {
    let mut at = Some(id);
    while let Some(i) = at {
        let h = w.tree.handle(i).ok_or_else(|| err(show(i)))?;
        if admits_things(w.rules, w.tree, h) {
            return Ok(i);
        }
        at = w.tree.node(h).and_then(|n| n.parent());
    }
    refuse(
        "setdown.no-room",
        format!("nothing above {} admits things", show(id)),
    )
}

/// The pose of a thing at root point `p` turned by root turn `q`, in `parent`'s frame, resting on `surface`.
fn pose_in(tree: &Tree, parent: Id, p: Vec3, q: Quat, surface: Id) -> R<Pose> {
    let x = root_of(tree, parent)?;
    Ok(Pose {
        frame: Frame {
            node: parent,
            slot: None,
        },
        position: into(&x, p)?,
        orientation: inv(x.rot)?.then(q).map_err(err)?,
        support: Support::Surface { surface, height: 0 },
    })
}

/// Where the asker is for the words: where its body stands, or a point it may be sent to ([`walk_to`]).
enum Me {
    Body,
    At { node: Id, local: Vec3, root: Vec3 },
}

impl Me {
    /// Its point on the root's plan.
    fn position(&self, w: &World, a: &Ask) -> Option<[i64; 2]> {
        match self {
            Me::Body => select::position(w.tree, a.body).ok(),
            Me::At { root, .. } => Some([root.x, root.z]),
        }
    }

    /// The node it stands in and its point there.
    fn standing(&self, w: &World, a: &Ask) -> R<(Id, Vec3)> {
        match self {
            Me::Body => select::standing(w.tree, a.body),
            Me::At { node, local, .. } => Ok((*node, *local)),
        }
    }

    /// What its floor is read from ([`floor_under`]): the body itself, or the node it may be sent to.
    fn on(&self, a: &Ask) -> Id {
        match self {
            Me::Body => a.body,
            Me::At { node, .. } => *node,
        }
    }

    /// The way the body faces, x and z in the root's frame; none for a point no body stands at.
    fn ahead(&self, w: &World, a: &Ask) -> R<Option<[i64; 2]>> {
        Ok(match self {
            Me::Body => {
                let v = root_of(w.tree, a.body)?.rot.rotate(a.ahead);
                v.ok().map(|v| [v.x, v.z])
            }
            Me::At { .. } => None,
        })
    }

    /// Its point in the root's frame.
    fn root(&self, w: &World, a: &Ask) -> R<Vec3> {
        match self {
            Me::Body => Ok(root_of(w.tree, a.body)?.pos),
            Me::At { root, .. } => Ok(*root),
        }
    }
}

/// Where the words put the spot: the node whose frame it stands in and the point there (µm), as E2 resolves it, or
/// where the body stands.
fn spot_of(w: &World, a: &Ask, me: &Me) -> R<(Id, Vec3, bool)> {
    let anchor = || {
        a.anchor.ok_or_else(|| Refusal {
            name: "setdown.no-anchor",
            detail: format!("{} needs an anchor", a.word.name()),
        })
    };
    let spot = match a.word {
        Word::Here => return me.standing(w, a).map(|(n, p)| (n, p, false)),
        Word::NextTo | Word::Against => Spot::By {
            node: anchor()?,
            toward: Anchor::Me,
        },
        Word::InFrontOf => Spot::Front(anchor()?),
        Word::Behind => Spot::Behind(anchor()?),
        Word::In => Spot::Middle(anchor()?),
        Word::Middle => match a.anchor {
            Some(n) => Spot::Middle(n),
            None => {
                // The room the body is in.
                let (frame, _) = me.standing(w, a)?;
                let p = me.root(w, a)?;
                Spot::Middle(parent_at(w, frame, p)?)
            }
        },
        Word::On | Word::Facing => unreachable!("not a spot on the ground"),
    };
    let r = select::resolve(w.tree, &spot, me.position(w, a), &|_, _| false)?;
    if let (Word::In | Word::Middle, Some(place)) = (a.word, a.anchor)
        && let Some((floor, at)) = floor_of(w, a, me, place, (r.frame, r.local))?
    {
        return Ok((floor, at, true));
    }
    Ok((r.frame, r.local, false))
}

/// The building a place is in and, when it gives one, its storey: `[building, storey?]`, as the creator's client
/// writes a place it names (#6051).
pub const F_PLACE_IN: u64 = 107;

/// The floor a place's middle (`frame`'s point `local`) lies on, when the place names the building it is in
/// ([`F_PLACE_IN`], #8886): of that building's floors ([`crate::links::F_LEVEL`]; only the storey it names, when it
/// names one), those with ground a body may stand on, clear of doorways and stairs, within the search's own reach of
/// the middle (the points of [`rings`] that [`on_ground`] tries, nearest first, so a thing already at the middle,
/// which cuts the floor there, does not hide it). Of them, first those with a surface under the middle (#9034: stacked
/// floors), the one whose surface there is nearest the asker's own height, the lower on a tie, so a thing already at
/// the middle of the asker's floor does not send the next to the floor over or under it; else the one whose first such
/// point is on the nearest ring, and of those the one whose ground there is nearest the asker's height: a floor at the
/// middle is never passed over for another floor beside it. That floor and the middle in its frame at that height (the
/// surface's own, under the middle), so a thing put in the place rests on the place's own floor and never on the
/// ground under or beside it. `None` for a place that names no
/// building: it lies on the ground it stands in, as before. A building with no such floor there is refused
/// `setdown.no-room`. Cost: map lookups only, per floor until one point stands, at most the rings' points (about
/// 2,900) for a floor with none; on every choice of a put `in` such a place, which [`walk_to`] makes up to 12 times
/// more when it looks for a point to send the body to.
fn floor_of(
    w: &World,
    a: &Ask,
    me: &Me,
    place: Id,
    (frame, local): (Id, Vec3),
) -> R<Option<(Id, Vec3)>> {
    let tree = w.tree;
    let n = tree
        .handle(place)
        .and_then(|h| tree.node(h))
        .ok_or_else(|| err(show(place)))?;
    let Some(Value::Array(within)) = n.fields().get(&F_PLACE_IN) else {
        return Ok(None);
    };
    let Some(building) = within
        .first()
        .and_then(|v| replica::effects::read_id(v).ok())
    else {
        return Ok(None);
    };
    let storey = within.get(1).and_then(level);
    let middle = root_of(tree, frame)?.point(local).map_err(err)?;
    let own = me.root(w, a)?.y;
    let mut best: Option<(FloorKey, Id, Vec3)> = None;
    // Its floors: a floor with no storey is storey 0, as the links read it (`crate::links`). A node with none (a
    // labelled part of a thing, which the creator's client also names in field 107, #6450) is no building: its place
    // lies on the ground it stands in, as before.
    let floors: Vec<_> = tree
        .handle(building)
        .and_then(|b| tree.children(b))
        .unwrap_or(&[])
        .iter()
        .filter_map(|h| tree.node(*h))
        .filter(|f| is_floor(f.kind()))
        .collect();
    if floors.is_empty() {
        return Ok(None);
    }
    let points = rings(PITCH, RINGS)?;
    for f in floors {
        let lv = f
            .fields()
            .get(&crate::links::F_LEVEL)
            .and_then(level)
            .unwrap_or(0);
        if storey.is_some_and(|s| s != lv) {
            continue;
        }
        let x = root_of(tree, f.id())?;
        let mut found = None;
        for (ring, _, off) in &points {
            let p = Vec3::new(middle.x + off[0], own, middle.z + off[1]);
            if let Some((at, _)) = w.ground.stand(f.id(), into(&x, p)?)
                && !w.ground.passage(f.id(), at)
            {
                found = Some((*ring, x.point(at).map_err(err)?.y));
                break;
            }
        }
        let Some((ring, y)) = found else { continue };
        let under = surface_under(tree, &f, middle)?;
        let (ring, y) = under.map_or((ring, y), |u| (0, u));
        let key = (under.is_none(), ring, (y - own).abs(), y);
        if best.is_none_or(|(k, ..)| key < k) {
            best = Some((key, f.id(), into(&x, Vec3::new(middle.x, y, middle.z))?));
        }
    }
    match best {
        Some((_, floor, at)) => Ok(Some((floor, at))),
        None => refuse(
            "setdown.no-room",
            format!(
                "no floor of {}{} has ground clear of doorways and stairs within {} m of the middle of {}; next: set it down on a surface, or here",
                show(building),
                storey.map_or(String::new(), |s| format!(" at storey {s}")),
                RINGS * PITCH / 1_000_000,
                show(place)
            ),
        ),
    }
}

/// #9034: how [`floor_of`] ranks a floor, least first: no surface under the middle, the ring of its first standing
/// point (0 with a surface there), how far its height lies from the asker's, and its height.
type FloorKey = (bool, u16, i64, i64);

/// #9034: the height (root µm) of floor `floor`'s surface under root point `middle` on the plan (N1's
/// [`F_SURFACES`], in the frame of the floor's thing), the highest if several; none when no surface lies under it.
fn surface_under(tree: &Tree, floor: &replica::tree::NodeRef, middle: Vec3) -> R<Option<i64>> {
    let (Some(v), Some(thing)) = (floor.fields().get(&F_SURFACES), floor.parent()) else {
        return Ok(None);
    };
    let x = root_of(tree, thing)?;
    let q = into(&x, middle)?;
    let mut top = None;
    for sfc in rows(v) {
        let [y, ring] = rows(sfc) else { continue };
        let Some(y) = um(y) else { continue };
        let ring: Vec<[i64; 2]> = rows(ring)
            .iter()
            .filter_map(|r| match rows(r) {
                [a, b, ..] => Some([um(a)?, um(b)?]),
                _ => None,
            })
            .collect();
        if in_ring(&ring, [q.x, q.z]) {
            let at = x.point(Vec3::new(q.x, y, q.z)).map_err(err)?.y;
            top = Some(top.map_or(at, |t: i64| t.max(at)));
        }
    }
    Ok(top)
}

/// Whether a node of kind `kind` is a building's floor.
fn is_floor(kind: &Name) -> bool {
    replica::world_model::plain(kind.as_str()) == crate::ground::scene::FLOOR
}

/// A whole number field (a floor's storey).
fn level(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

/// The root turn the facing asks for, for a thing whose spot is root point `at`, its turn now `now`.
fn turn(w: &World, a: &Ask, o: &Outlines, at: Vec3, now: Quat) -> R<Quat> {
    let flat_from = |n: Id| -> R<[i64; 2]> {
        let p = root_of(w.tree, n)?.pos;
        Ok([p.x - at.x, p.z - at.z])
    };
    let wants_front = !matches!(a.facing, Facing::AsItWas);
    if wants_front && !o.front {
        return refuse(
            "setdown.no-front",
            format!("{:?} faces {}", a.what, a.facing.name()),
        );
    }
    match a.facing {
        Facing::AsItWas => Ok(now),
        Facing::Toward(n) => front_toward(flat_from(n)?),
        Facing::ToWall => match a.anchor {
            Some(n) => {
                let d = flat_from(n)?;
                front_toward([-d[0], -d[1]])
            }
            None => Ok(now),
        },
    }
}

/// The half sizes (µm) of a footprint of half sizes `clear` (mm) turned by `q`, on the root's plane.
fn turned(clear: [i64; 2], q: Quat) -> R<[i64; 2]> {
    let x = Xform {
        pos: Vec3::ZERO,
        rot: q,
    };
    let (lo, hi) = bounds(&x, [clear[0] * 1000, clear[1] * 1000])?;
    Ok([(hi[0] - lo[0]) / 2, (hi[1] - lo[1]) / 2])
}

/// Each place on the rings round the origin, in order: (ring, k, offset µm).
fn rings(pitch: i64, n_rings: i64) -> R<Vec<(u16, u16, [i64; 2])>> {
    let mut out = Vec::new();
    for ring in 0..=n_rings {
        let n = if ring == 0 { 1 } else { 6_283 * ring / 1_000 };
        for k in 0..n {
            let off = yaw(k * 360_000 / n)?
                .rotate(Vec3::new(0, 0, ring * pitch))
                .map_err(err)?;
            out.push((ring as u16, k as u16, [off.x, off.z]));
        }
    }
    Ok(out)
}

/// The outline of `thing` at root point `p` turned by root turn `q`, on the plan of `parent`'s frame: its boxes there,
/// or the footprint `o` gives for a thing with none (a point, for one that gives neither).
fn outline_at(tree: &Tree, thing: Id, o: &Outlines, p: Vec3, q: Quat, parent: Id) -> R<Vec<Quad>> {
    let boxes = tree
        .handle(thing)
        .and_then(|h| tree.node(h))
        .and_then(|n| solid::now(n.fields(), p, q).ok())
        .unwrap_or_default();
    let rings = if boxes.is_empty() {
        let mut ring = [[0; 2]; 4];
        for (c, (u, v)) in ring.iter_mut().zip([(-1, -1), (1, -1), (1, 1), (-1, 1)]) {
            let d = q
                .rotate(Vec3::new(u * o.clear[0] * 1000, 0, v * o.clear[1] * 1000))
                .map_err(err)?;
            *c = [p.x + d.x, p.z + d.z];
        }
        vec![ring]
    } else {
        boxes.into_iter().map(|s| s.ring).collect()
    };
    let x = root_of(tree, parent)?;
    rings
        .into_iter()
        .map(|mut r| {
            for c in &mut r {
                let p = into(&x, Vec3::new(c[0], p.y, c[1]))?;
                *c = [p.x, p.z];
            }
            Ok(r)
        })
        .collect()
}

/// Whether `a` and `b` overlap on the plan by more than nothing, as [`Foot::meets`] asks it: along both axes and each
/// edge's normal of the two. A ring of no size (a point) meets one it lies inside.
fn overlap(a: &Quad, b: &Quad) -> bool {
    let wide = |p: [i64; 2]| p.map(i128::from);
    let normals = [a, b].into_iter().flat_map(|r| {
        (0..4).map(move |i| {
            let (p, q) = (wide(r[i]), wide(r[(i + 1) % 4]));
            [q[1] - p[1], p[0] - q[0]]
        })
    });
    [[1, 0], [0, 1]]
        .into_iter()
        .chain(normals)
        .filter(|n| *n != [0, 0])
        .all(|n| {
            let span = |r: &Quad| {
                r.iter()
                    .map(|v| wide(*v))
                    .map(|v| n[0] * v[0] + n[1] * v[1])
                    .fold((i128::MAX, i128::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)))
            };
            let ((alo, ahi), (blo, bhi)) = (span(a), span(b));
            alo < bhi && blo < ahi
        })
}

/// Whether `thing`, where it rests now, overlaps `outline` ([`SetDown::outline`], in `parent`'s frame) on the plan: its
/// boxes, or the size its entry states where it has none, as a set-down is kept clear of them ([`feet`]). One that keeps
/// nothing off (a flat thing, a mat) meets none. Lookups only.
///
/// `pairs`: what the whole look at a place's surroundings may still compare ([`Pairs`]).
pub fn meets(
    rules: &Rules,
    tree: &Tree,
    thing: Id,
    parent: Id,
    own: (&Boxes<Quad>, &Pairs),
) -> bool {
    let at = |h| xform_to(tree, boxes_of(tree, h), tree.root()).ok();
    let x = tree.handle(thing).and_then(at);
    x.is_some_and(|x| meets_from(rules, tree, (thing, x), parent, own))
}

/// [`meets`] for `thing` as it will rest once it is written: at `at` turned `turn` in the frame of node `on`.
pub fn will_meet(
    rules: &Rules,
    tree: &Tree,
    (thing, on, at, turn): (Id, Id, Vec3, Quat),
    parent: Id,
    own: (&Boxes<Quad>, &Pairs),
) -> bool {
    let there = || {
        let x = root_of(tree, on)?;
        let pos = x.point(at).map_err(err)?;
        let rot = x.rot.then(turn).map_err(err)?;
        Ok::<_, Refusal>(Xform { pos, rot })
    };
    there().is_ok_and(|x| meets_from(rules, tree, (thing, x), parent, own))
}

/// [`meets`] with `thing` at `x` in the root's frame.
fn meets_from(
    rules: &Rules,
    tree: &Tree,
    (thing, x): (Id, Xform),
    parent: Id,
    (outline, pairs): (&Boxes<Quad>, &Pairs),
) -> bool {
    let rings = || {
        let h = tree.handle(thing)?;
        let x = Some(x).filter(counted)?;
        let clear = match boxes(tree, h).is_empty() {
            false => [0, 0],
            true => Bulk::of(rules, tree, thing).filter(|b| b.bars)?.half,
        };
        let o = Outlines {
            clear,
            walk: None,
            front: true,
        };
        Boxes::outlines(outline_at(tree, thing, &o, x.pos, x.rot, parent).ok()?)
    };
    rings().is_some_and(|r| pairs.meet(&r, outline, overlap))
}

/// Point `p` of node `from`'s frame in node `to`'s, µm.
pub fn across(tree: &Tree, from: Id, p: Vec3, to: Id) -> R<Vec3> {
    into(
        &root_of(tree, to)?,
        root_of(tree, from)?.point(p).map_err(err)?,
    )
}

/// How far `q` is from `ring`, µm: 0 in it. A thing with no outline is a point, and one of no width a line, round which
/// [`crate::reach::to_ring`] has no inside to tell and says 0: outside its bounds, its nearest corner is meant.
fn to_outline(q: [i64; 2], ring: &Quad) -> i64 {
    let d = crate::reach::to_ring(q, ring);
    let [x0, z0, x1, z1] = ring_bounds(ring);
    if d > 0 || ((x0..=x1).contains(&q[0]) && (z0..=z1).contains(&q[1])) {
        return d;
    }
    ring.iter()
        .map(|c| crate::reach::flat(q, *c))
        .min()
        .unwrap_or(0)
}

/// How far root point `from`, where a body in node `on` is, lies from `outline` ([`SetDown::outline`], in the frame of
/// `parent` as `tree` has it now), µm: on the plan; and where the thing rests on a floor or the ground at height `rest`
/// ([`SetDown::rest`]) and the body is on another floor ([`floor_under`]), the height between the body's point and that
/// floor counted with it (#8886), so a deck 1.6 m up is not within reach of a body on the ground beside it, and nothing
/// is reached from further off than on the plan. Lookups only: a set-down is measured by it again as it is written
/// (#8798).
pub fn gap(
    tree: &Tree,
    parent: Id,
    outline: &[Quad],
    rest: Option<i64>,
    on: Id,
    from: Vec3,
) -> R<i64> {
    let p = into(&root_of(tree, parent)?, from)?;
    let plan = outline
        .iter()
        .map(|r| to_outline([p.x, p.z], r))
        .min()
        .unwrap_or(i64::MAX);
    Ok(match rest {
        Some(y) if plan < i64::MAX && floor_under(tree, parent) != floor_under(tree, on) => {
            crate::reach::with_height(plan, p.y - y)
        }
        _ => plan,
    })
}

/// The floor node `node` is on (#8886): the outermost of it and the ancestors above it in an unbroken line that carry
/// a storey ([`crate::links::F_LEVEL`]: a room, then its floor; a floor with none is storey 0), climbing past what
/// carries none (a seat, a table);
/// `None` for the open ground and what stands on it.
pub fn floor_under(tree: &Tree, node: Id) -> Option<Id> {
    let mut at = Some(node);
    let mut floor = None;
    while let Some(n) = at.and_then(|i| tree.node(tree.handle(i)?)) {
        if n.fields().contains_key(&crate::links::F_LEVEL) || is_floor(n.kind()) {
            floor = Some(n.id());
        } else if floor.is_some() {
            break;
        }
        at = n.parent();
    }
    floor
}

/// Where a body at `position` of frame `frame` is at world time `at`, µm in the root's frame: [`body_on`] carried up the
/// tree. A seat that runs about its thing gives its place on its run at `at`, moving or not (#8849). Refused, with what
/// to do next, where it cannot be told: no point for its slot, or a thing it is on away on its own course
/// ([`carried_away`]), which the tree has where it was placed.
pub fn body_in_root(
    tree: &Tree,
    frame: Frame,
    position: Vec3,
    points: &Points,
    at: Micros,
) -> R<Vec3> {
    if carried_away(tree, frame, at) {
        return Err(under_way(tree, frame, points, at));
    }
    root_of(tree, frame.node)?
        .point(body_on(tree, frame, position, points, at)?)
        .map_err(err)
}

/// Where a body that acts from its place at world time `at` is, µm in the root's frame: [`in_thing`] carried up the
/// tree, refused while what it rides is under way.
pub fn resting_in_root(
    tree: &Tree,
    frame: Frame,
    position: Vec3,
    points: &Points,
    at: Micros,
) -> R<Vec3> {
    root_of(tree, frame.node)?
        .point(in_thing(tree, frame, position, points, at)?)
        .map_err(err)
}

/// What a thing's entry says of one of its slots, in the thing's own axes: the point a body is held at, and the point it
/// stands at to get on and off.
#[derive(Clone, Copy, Debug)]
pub struct Given {
    pub at: Vec3,
    pub stand: Vec3,
}

/// A thing's slot as the thing's entry gives it: asked for the point of one the thing itself lists none for (its field
/// 13), which a thing whose slots hold only bodies may not (#8827), and for where one gets off.
pub type Points<'a> = dyn Fn(Id, u64) -> Option<Given> + 'a;

/// #8844: [`Points`] for any tree, as the world's entries give them (worldd's `edit_places::point_of`), held by what
/// outlives one tree: the walkers' host reads a seated body's place by it ([`body_on`]).
pub type SlotPoints = dyn Fn(&Tree, Id, u64) -> Option<Given> + Send + Sync;

/// The course of `frame`'s own slot, for a seat that moves about its thing (a carousel's, N14); None for any other.
pub fn slot_course(tree: &Tree, frame: Frame) -> Option<Value> {
    let n = tree.node(tree.handle(frame.node)?)?;
    match n.fields().get(&replica::schedule::F_SEAT_COURSES)? {
        Value::Map(m) => m.get(&frame.slot?).cloned(),
        _ => None,
    }
}

/// #8926: what rides on a seat with nobody holding it, as the tree has it (after a restart): each thing in a ride on a
/// course that reads and is one of that ride's seats' own runs, with the ride and the seat's slot. A seat whose run was
/// laid again since (from another time) is found by its same stops.
pub fn riding(tree: &Tree) -> BTreeMap<Id, (Id, u64)> {
    use replica::schedule::{F_COURSE, F_SEAT_COURSES, course::Course};
    let stops = |c: &Value| Course::read(c).map(|c| (c.stations, c.shape));
    let mut found = BTreeMap::new();
    let mut next = vec![tree.root()];
    while let Some(h) = next.pop() {
        next.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        let Some(n) = tree.node(h) else { continue };
        let Some(course) = n.fields().get(&F_COURSE) else {
            continue;
        };
        if n.slot().is_some() || stops(course).is_none() {
            continue;
        }
        let runs = n
            .parent()
            .and_then(|p| tree.node(tree.handle(p)?))
            .and_then(|p| match p.fields().get(&F_SEAT_COURSES) {
                Some(Value::Map(m)) => Some((p.id(), m)),
                _ => None,
            });
        if let Some((ride, runs)) = runs
            && let Some((slot, _)) = runs
                .iter()
                .find(|(_, c)| *c == course)
                .or_else(|| runs.iter().find(|(_, c)| stops(c) == stops(course)))
        {
            found.insert(n.id(), (ride, *slot));
        }
    }
    found
}

/// #8926: the things riding on seats with nobody holding them, kept by the clock, with each one's earliest next try: read
/// from the tree ([`riding`]) the first time it is asked for, whoever asks first (a leave in the first tick after a
/// restart adds to what was riding, never instead of it).
pub fn aboard<'a>(
    kept: &'a mut Option<BTreeMap<Id, (Id, u64, Micros)>>,
    tree: &Tree,
) -> &'a mut BTreeMap<Id, (Id, u64, Micros)> {
    kept.get_or_insert_with(|| {
        riding(tree)
            .into_iter()
            .map(|(thing, (ride, slot))| (thing, (ride, slot, 0)))
            .collect()
    })
}

/// A slot at one world time, in its thing's axes ([`slot_now`]).
struct SlotNow {
    /// Where it holds a body.
    point: Vec3,
    /// Whether it stands where riders get off (always, for a slot that does not run).
    off: bool,
    /// For a seat that runs about its thing: the stand point where its riders get off next, at this stop if it stands at
    /// one where they do, else at the next it comes to.
    way_off: Option<Vec3>,
}

/// Where `frame`'s slot is at world time `at` in its thing's axes. A seat that runs about its thing is where its own
/// course has it, read by the formula the world carries it by (`replica::schedule::course`, the field the page reads
/// too), moving or not; any other slot is at the thing's own point of it, or its entry's (`points`). A run's station is
/// one riders get off at, at its stand point, as `courses::rides::seat_runs` makes it: round a ring the seat's own stand
/// point, where its height over that is in reach (a gondola at the top of a big wheel stands at a stop nobody gets off
/// at); across and back the stop the station is at, as far from the seat's point at that station as the seat's own
/// stand point is from it at its first. None in no slot, or for a slot neither gives a point.
fn slot_now(tree: &Tree, frame: Frame, points: &Points, at: Micros) -> Option<SlotNow> {
    use replica::schedule::course::{Course, Shape};
    let slot = frame.slot?;
    let listed = crate::ground::scene::slot_point(tree, tree.handle(frame.node)?, slot);
    let Some(c) = slot_course(tree, frame) else {
        let point = listed.or_else(|| Some(points(frame.node, slot)?.at))?;
        return Some(SlotNow {
            point,
            off: true,
            way_off: None,
        });
    };
    let given = points(frame.node, slot);
    // A run it cannot read, or read at `at`: where the thing places the seat, and nobody gets off there.
    let placed = || {
        Some(SlotNow {
            point: listed.or(given.map(|g| g.at))?,
            off: false,
            way_off: None,
        })
    };
    let course = Course::read(&c);
    let table = course.as_ref().and_then(|c| c.load().ok());
    let (Some(course), Some(table)) = (course, table) else {
        return placed();
    };
    let Ok((point, _)) = table.at(at) else {
        return placed();
    };
    // The stand point where riders get off at station `s`, if they do there.
    let stand = |s: usize| -> Option<Vec3> {
        let g = given?;
        let station = course.stations.get(s)?.at;
        let first = course.stations.first()?.at;
        let stand = match course.shape {
            Shape::ThereAndBack => g.stand.plus(station.minus(first).ok()?).ok()?,
            Shape::Loop | Shape::Once => g.stand,
        };
        crate::courses::rides::in_reach(station.y - stand.y).then_some(stand)
    };
    let here = table.stopped(at).ok().flatten().map(|s| s.station);
    let next = table.next(at, None, table.legs.len());
    Some(SlotNow {
        point,
        off: here.and_then(stand).is_some(),
        way_off: next.iter().find_map(|s| stand(s.station)),
    })
}

/// Whether a thing a body in `frame` is on, or one that carries it, is away at world time `at` from where the tree has
/// it, on its own course (a balloon aloft, a punt rowed out): the tree's place of it is where it was placed, so who is
/// on it has no place here.
pub fn carried_away(tree: &Tree, frame: Frame, at: Micros) -> bool {
    use replica::schedule::{F_COURSE, course::place_at};
    let mut up = Some(frame.node);
    while let Some(n) = up.and_then(|id| tree.node(tree.handle(id)?)) {
        if n.fields().contains_key(&F_COURSE) {
            let there = n.place().is_some_and(|p| {
                let (now, speed) = place_at(n.fields(), p.position, at);
                speed == Vec3::ZERO && now == p.position
            });
            if !there {
                return true;
            }
        }
        up = n.parent();
    }
    false
}

/// Whether what a body in `frame` is on stands at world time `at` where it may act from its place: its slot still and
/// where riders get off, and no thing it is on [`carried_away`].
pub fn rests(tree: &Tree, frame: Frame, points: &Points, at: Micros) -> bool {
    !carried_away(tree, frame, at) && slot_now(tree, frame, points, at).is_none_or(|s| s.off)
}

/// Where a rider in `frame`'s seat, one that runs about its thing, gets off next at world time `at`, in the thing's
/// axes: the stand point of the stop its seat stands at, if riders get off there, else of the next it comes to
/// (`courses::rides`: a rider is carried on to the next such stop). None for any other slot, a run with no such stop,
/// or one that cannot be read.
pub fn way_off(tree: &Tree, frame: Frame, points: &Points, at: Micros) -> Option<Vec3> {
    slot_now(tree, frame, points, at)?.way_off
}

/// Where a thing left on `frame`'s seat, one that runs about its thing, is at world time `at`, in the thing's axes, and
/// whether it rides on with the seat (#8926): what a rider leaves there stays on the seat, where the seat's run has it,
/// while the run comes to a stop riders get off at ([`way_off`]), there to be put down. A seat with no way off (no stop
/// in reach, a run that cannot be read, a point nothing gives) carries it nowhere it could be put down: it is left at
/// the seat's own stand point, as [`under_way`] names it, and only where the entry gives none at the thing's own
/// origin. None for any slot that does not run.
pub fn left_on(tree: &Tree, frame: Frame, points: &Points, at: Micros) -> Option<(Vec3, bool)> {
    slot_course(tree, frame)?;
    let slot = frame.slot?;
    let now = slot_now(tree, frame, points, at);
    Some(match now {
        Some(s) if s.way_off.is_some() => (s.point, true),
        _ => (
            points(frame.node, slot).map_or(Vec3::ZERO, |g| g.stand),
            false,
        ),
    })
}

/// Where a body at `position` of frame `frame` is at world time `at` in the axes of the frame's own thing: [`body_on`],
/// refused too while the body may not act from there ([`rests`]): what it rides is under way.
pub fn in_thing(tree: &Tree, frame: Frame, position: Vec3, points: &Points, at: Micros) -> R<Vec3> {
    if !rests(tree, frame, points, at) {
        return Err(under_way(tree, frame, points, at));
    }
    body_on(tree, frame, position, points, at)
}

/// Where a body at `position` of frame `frame` is at world time `at`, µm in the axes of the frame's node, wherever that
/// node itself is by now (a punt under way carries who sits in it): its position from its slot's point ([`slot_now`]),
/// for a seat that runs about its thing the point its run has it at, at `at`. Refused, with what to do next, when
/// nothing gives that point: a body is never taken to be at the thing's origin.
pub fn body_on(tree: &Tree, frame: Frame, position: Vec3, points: &Points, at: Micros) -> R<Vec3> {
    if tree.handle(frame.node).is_none() {
        return Err(err(show(frame.node)));
    }
    let Some(slot) = frame.slot else {
        return Ok(position);
    };
    match slot_now(tree, frame, points, at) {
        Some(s) => position.plus(s.point).map_err(err),
        None => {
            let why = format!("holds you in place {slot}, and where that is is not known");
            Err(refused_on(frame, &why, "stand up"))
        }
    }
}

/// `setdown.frame` for a body in `frame`: why its place is not told, and what to do next.
fn refused_on(frame: Frame, why: &str, next: &str) -> Refusal {
    Refusal {
        name: "setdown.frame",
        detail: format!("{} {why}; next: {next}, then ask again", show(frame.node)),
    }
}

/// The refusal of a body on a ride under way at world time `at`, with where it gets off next ([`way_off`]; for a ride
/// that runs as a whole, its seat's own stand point).
fn under_way(tree: &Tree, frame: Frame, points: &Points, at: Micros) -> Refusal {
    let stand = frame.slot.and_then(|slot| {
        let p =
            way_off(tree, frame, points, at).or_else(|| Some(points(frame.node, slot)?.stand))?;
        root_of(tree, frame.node).ok()?.point(p).ok()
    });
    let next = match stand {
        Some(p) => format!(
            "get off at its next stop, by ({}, {}) mm",
            p.x / 1000,
            p.z / 1000
        ),
        None => "get off at its next stop".to_owned(),
    };
    refused_on(frame, "is under way with you on it", &next)
}

/// Whole millimetres of `um`, rounded up.
pub fn mm(um: i64) -> i64 {
    um.saturating_add(999) / 1000
}

/// How much nearer than its reach a point a body is sent to lies, µm: a walk ends this near its goal.
const SPARE: i64 = skills::route::AT_GOAL;

/// A point the body may walk to from which the same words choose the place `c` again, within reach wherever a walk to
/// it ends (#8798): the node it stands on there, the point in that node's frame, and the point on the open ground's
/// plan (#8833: a place on a deck is not said by the plan alone). Tried round the place from the side the
/// body is on, each by the choice itself made from there, so it is never a guess; a point a walk from where the body
/// stands would end on another level is skipped ([`Ground::walk_ends_on`], #8964: from a deck, the ground under it).
/// [`Sent::Nowhere`] when none of them does. When every point near enough was skipped so (the place lies deep under
/// the deck the body stands on), the next step is to get down first ([`Sent::Down`], #8992), with the nearest point
/// to the place that a walk from where the body stands does end on, when there is one ([`get_down`]). When every point
/// near enough was skipped because no walk from where the body stands reaches it at all, from another level than the
/// place's, there is no way down ([`Sent::NoWayDown`], #9014). A body of another size is sent to a point on its own
/// class's ground ([`World::sized`], #8843), where it can stand; with no such ground at hand it is named none.
fn walk_to(w: &mut World, a: &Ask, r: &Reach, c: &Choice, held: &Held) -> Sent {
    walk_to_or_down(w, a, r, c, held).unwrap_or(Sent::Nowhere)
}

/// Where a body out of reach of a place is sent next (#8798, #8992): each a node, the point in its frame and the point
/// on the open ground's plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sent {
    /// A point from which the same words choose the place again, within reach, and where they put it from there, on
    /// the root's frame (#9095: words placed by where the asker is choose it a little along a long thing).
    To((Id, Vec3, Vec3), Vec3),
    /// The place is on a level a walk from where the body stands does not end on (the ground under the deck it is
    /// on): it gets down first, at the point given when one is found.
    Down(Option<(Id, Vec3, Vec3)>),
    /// The place is on another level than the one the body stands on, and no walk from where it stands reaches any
    /// point near it (#9014: a deck with no way down).
    NoWayDown,
    /// None found.
    Nowhere,
}

/// [`walk_to`]; `None` for [`Sent::Nowhere`].
fn walk_to_or_down(w: &mut World, a: &Ask, r: &Reach, c: &Choice, held: &Held) -> Option<Sent> {
    ground_of(w, r.size)?;
    let at = root_of(w.tree, c.chosen.parent)
        .ok()?
        .point(c.chosen.pose.position)
        .ok()?;
    // The ground it is reached from: the one it lies on, or the one under what it lies on.
    let node = if a.word == Word::On || held.beside.is_some() {
        select::standing(w.tree, c.chosen.surface).ok()?.0
    } else {
        c.chosen.surface
    };
    let fx = root_of(w.tree, node).ok()?;
    let from = select::standing(w.tree, a.body).ok();
    // Where the body stands, its height included, as a walk from there measures its own level (#8964).
    let level_from =
        from.and_then(|(n, _)| Some((n, into(&root_of(w.tree, n).ok()?, r.from).ok()?)));
    let side = match [r.from.x - at.x, r.from.z - at.z] {
        [0, 0] => [0, 1_000_000],
        d => d,
    };
    let long = i64::try_from((i128::from(side[0]).pow(2) + i128::from(side[1]).pow(2)).isqrt())
        .ok()?
        .max(1);
    let unit = |v: i64| i64::try_from(i128::from(v) * 1_000_000 / i128::from(long)).unwrap_or(0);
    let side = Vec3::new(unit(side[0]), 0, unit(side[1]));
    let most = r.um - SPARE;
    let mut tried = 0;
    // Points skipped only because a walk there from where the body stands ends on another level (#8992).
    let mut elsewhere = 0;
    // Points skipped only because no walk from where the body stands reaches them at all (#9014).
    let mut cut = 0;
    let here = |b: &Vec3| crate::reach::flat([b.x, b.z], [r.from.x, r.from.z]) < 1_000;
    let crowded = |root: Vec3| {
        a.bodies.iter().any(|(b, size)| {
            !here(b)
                && crate::reach::flat([b.x, b.z], [root.x, root.z]) < r.size.apart_mm(*size) * 1000
        })
    };
    let ends_off = |g: &dyn Ground, local: Vec3| {
        level_from.is_some_and(|f| !g.walk_ends_on(a.body, f, node, local))
    };
    for turn in [0, 30, 330, 60, 300, 90, 270, 120, 240, 150, 210, 180] {
        let d = yaw(turn * 1000).ok()?.rotate(side).ok()?;
        for part in [60, 90, 35] {
            let want = most * part / 100;
            // Out from the place until its outline is `want` away.
            let mut out = want;
            let mut p = at;
            for _ in 0..4 {
                let k = |v: i64| i64::try_from(i128::from(v) * i128::from(out) / 1_000_000);
                p = Vec3::new(at.x + k(d.x).ok()?, at.y, at.z + k(d.z).ok()?);
                let short = want - c.gap(w.tree, node, p).ok()?;
                if short.abs() < 1_000 {
                    break;
                }
                out += short;
            }
            let g = ground_of(w, r.size)?;
            let Some((local, plan)) = into(&fx, p).ok().and_then(|p| g.stand(node, p)) else {
                continue;
            };
            let Ok(root) = fx.point(local) else { continue };
            if crowded(root) || c.gap(w.tree, node, root).ok()? > most || g.passage(node, local) {
                continue;
            }
            if from.is_some_and(|(n, p)| !g.may_reach(n, p, node, local)) {
                cut += 1;
                continue;
            }
            // #8964: a point a walk from where the body stands would take to another level (the ground under the
            // deck it is on: the walk stays on the deck) is not one it reaches by walking there.
            if ends_off(g, local) {
                elsewhere += 1;
                continue;
            }
            // The choice made from there, with the body standing there: the same place, or the next point.
            let bodies: Vec<(Vec3, Size)> = a
                .bodies
                .iter()
                .filter(|(b, _)| !here(b))
                .copied()
                .chain([(root, r.size)])
                .collect();
            let there = Ask {
                bodies: &bodies,
                reach: Some(Reach { from: root, ..*r }),
                ..a.clone()
            };
            let me = Me::At { node, local, root };
            // #9095: words placed by where the asker is (`next_to`, `against`: the edge nearest it) choose a spot a
            // little further along a long thing from each point round it; from there the same parent and surface,
            // within reach, is the place. Any other words choose the same place again, within half a pitch.
            let anchored = matches!(a.word, Word::NextTo | Word::Against);
            if let Ok(again) = choose(w, &there, &me, held)
                && (again.chosen.parent, again.chosen.surface)
                    == (c.chosen.parent, c.chosen.surface)
                && (anchored
                    || crate::reach::flat(
                        [again.chosen.pose.position.x, again.chosen.pose.position.z],
                        [c.chosen.pose.position.x, c.chosen.pose.position.z],
                    ) < PITCH / 2)
                && again.gap(w.tree, node, root).ok()? <= most
            {
                let spot = root_of(w.tree, again.chosen.parent)
                    .ok()?
                    .point(again.chosen.pose.position)
                    .ok()?;
                return Some(Sent::To((node, local, plan), spot));
            }
            tried += 1;
            if tried == 12 {
                return None;
            }
        }
    }
    // #8992: every point near enough is walked to on the level the body stands on, none on the place's own: it gets
    // down first, at the nearest point to the place that a walk from where it stands does end on, if one is near.
    // #9014: only from another level than the place's own (a deck over it). A body on the place's own ground whose walk
    // would end on a deck (sloping ground well above the ground under it) is told to walk nearer, as before #8992.
    // From another level where no walk reaches any point near enough at all, there is no way down.
    let other = from.is_some_and(|(n, _)| n != node);
    if other && tried == 0 && elsewhere == 0 && cut > 0 {
        return Some(Sent::NoWayDown);
    }
    if elsewhere == 0 || tried > 0 || !other {
        return None;
    }
    let near = get_down(at, side, |p| {
        let g = ground_of(w, r.size)?;
        let (local, plan) = into(&fx, p).ok().and_then(|p| g.stand(node, p))?;
        let root = fx.point(local).ok()?;
        (!crowded(root)
            && !g.passage(node, local)
            && from.is_none_or(|(n, q)| g.may_reach(n, q, node, local))
            && !ends_off(g, local))
        .then_some((node, local, plan))
    });
    Some(Sent::Down(near))
}

/// The ground a body of class `size` stands on, as [`walk_to`] reads it: the standard one, or [`World::sized`] (#8843).
fn ground_of<'b>(w: &'b World<'_>, size: Size) -> Option<&'b dyn Ground> {
    match size {
        Size::Standard => Some(&*w.ground),
        _ => w.sized,
    }
}

/// How far from a place a point to get down at is looked for (#8992), µm, and the step between the rings tried.
const DOWN_MOST: i64 = 12_000_000;
const DOWN_STEP: i64 = 500_000;

/// The nearest point to `at` (µm, the root's frame) that `fits` takes, tried ring by ring out from it to
/// [`DOWN_MOST`], each ring round from `side` (a unit µm direction on the plan): the first it takes.
fn get_down<T>(at: Vec3, side: Vec3, mut fits: impl FnMut(Vec3) -> Option<T>) -> Option<T> {
    for ring in 1..=DOWN_MOST / DOWN_STEP {
        let out = ring * DOWN_STEP;
        for turn in [0, 30, 330, 60, 300, 90, 270, 120, 240, 150, 210, 180] {
            let d = yaw(turn * 1000).ok()?.rotate(side).ok()?;
            let k = |v: i64| i64::try_from(i128::from(v) * i128::from(out) / 1_000_000).ok();
            let p = Vec3::new(at.x + k(d.x)?, at.y, at.z + k(d.z)?);
            if let Some(t) = fits(p) {
                return Some(t);
            }
        }
    }
    None
}

/// What is set down, as [`plan`] reads it once: the thing, its outlines, its turn now, and what it could meet where it
/// goes.
struct Held {
    thing: Id,
    o: Outlines,
    /// Its size by its entry, when it has no boxes.
    bulk: Option<Bulk>,
    now: Quat,
    /// Whether `now` is the turn to the side of the hand ([`beside_its_hand`]): so it goes only on the top it would go
    /// on as it is held, and only wholly on it.
    turned: bool,
    feet: Vec<Foot>,
    /// What the thing the words name stands on, when they put it beside that ([`stands_on`], #10338).
    beside: Option<Beside>,
    /// How many of the places round the spot are passed over ([`plan_from`]).
    from: usize,
}

impl Held {
    /// Its height where it is set down level, µm: never less than [`LOW`].
    fn high(&self) -> i64 {
        match self.bulk {
            Some(b) => b.high.max(LOW * 1000),
            None => self.o.walk.map_or(LOW, |w| w[1].max(LOW)) * 1000,
        }
    }
}

/// A place chosen, with the thing's outline there on the plan of its new parent's frame ([`SetDown::outline`]).
struct Choice {
    chosen: Chosen,
    outline: Vec<Quad>,
    rest: Option<i64>,
    /// Where a search that passes it over goes on ([`plan_from`]); none on a top.
    next: Option<usize>,
}

impl Choice {
    /// How far root point `from` is from it: [`gap`], the one measure, as the set-down is measured again when it is
    /// written, so a body that did not move is never told otherwise by a rounding.
    fn gap(&self, tree: &Tree, on: Id, from: Vec3) -> R<i64> {
        gap(tree, self.chosen.parent, &self.outline, self.rest, on, from)
    }

    /// Whether it is within `reach` of a body in node `on`, when one is given.
    fn within(&self, tree: &Tree, reach: Option<&Reach>, on: Id) -> R<bool> {
        reach.map_or(Ok(true), |r| Ok(self.gap(tree, on, r.from)? <= r.um))
    }
}

/// The place the words give, asked from `me`.
fn choose(w: &mut World, a: &Ask, me: &Me, h: &Held) -> R<Choice> {
    if let (Some(b), Some(anchor)) = (&h.beside, a.anchor) {
        let (node, local, _) = spot_of(w, a, me)?;
        let spot = root_of(w.tree, node)?.point(local).map_err(err)?;
        // Beside it is as near its middle as there is room; in front of or behind it, as near the spot E2 gives.
        let near = match a.word {
            Word::NextTo | Word::Against => root_of(w.tree, anchor)?.pos,
            _ => spot,
        };
        let faces = spot;
        let first = on_top(w, a, h, Some(By { b, near, faces }))?;
        if matches!(a.facing, Facing::AsItWas) {
            return Ok(first);
        }
        // Which way it faces is counted from where it stands.
        let faces = root_of(w.tree, first.chosen.parent)?
            .point(first.chosen.pose.position)
            .map_err(err)?;
        let again = on_top(w, a, h, Some(By { b, near, faces }));
        return Ok(again.unwrap_or(first));
    }
    if a.word == Word::On {
        on_top(w, a, h, None)
    } else {
        on_ground(w, a, me, h)
    }
}

/// Whether words put a thing by the thing they name: beside, against, in front of or behind it.
fn by_a_thing(word: Word) -> bool {
    matches!(
        word,
        Word::NextTo | Word::Against | Word::InFrontOf | Word::Behind
    )
}

/// The thing another thing stands on (#10338), and the middle of the top it stands on there, µm in the root's frame:
/// none where it stands in one of its places and on no top that is known (a crate, a shelf that has none).
#[derive(Clone, Copy, Debug)]
struct Beside {
    on: Id,
    top: Option<Vec3>,
}

/// Beside a thing on a top, as [`on_top`] tries it (#10338): what that is, the point asked for, and the point from which
/// a facing is counted, both in the root's frame.
#[derive(Clone, Copy)]
struct By<'a> {
    b: &'a Beside,
    near: Vec3,
    faces: Vec3,
}

/// How high a thing is at most that goes on a table because what it is put beside stands there, µm: a kettle, a toolbox,
/// a desk lamp. What is higher (a chair, a floor lamp) goes on the ground by that table, and on it when that is asked.
const GOES_ON_TOPS: i64 = 550_000;

/// How far a thing may stand over or under a top and still be on it, µm: a place on a table may be written a little off
/// its top. Less than lies between two boards.
const ON_IT: i64 = 50_000;
/// How many things one on the other are looked through, down to the floor.
const STACKED: usize = 8;
/// The half size a thing is given on the plan that has no boxes and whose entry states no size, mm.
const UNSIZED: i64 = 50;

/// The thing `id` is held up by: the one whose surface it rests on, or that has it in a place or as its child. None for
/// one that is carried, and for one on the ground, on a floor, or on a thing that has a floor (a deck, a building): what
/// is put down beside it goes on that.
fn held_up_by(w: &World, id: Id) -> Option<Id> {
    let tree = w.tree;
    let thing = |id: Id| {
        let h = tree.handle(id)?;
        let n = tree.node(h)?;
        let kind = w.rules.kinds.get(n.kind().as_str())?;
        (kind.owner == "thing" && !is_floor(n.kind())).then_some((h, n))
    };
    let (h, n) = thing(id)?;
    if crate::ground::scene::carried(tree, h) {
        return None;
    }
    let on = match (n.slot(), n.place()?.support) {
        (None, Support::Surface { surface, .. }) if thing(surface).is_some() => surface,
        _ => n.parent()?,
    };
    let (under, _) = thing(on)?;
    let walked = tree
        .children(under)
        .unwrap_or(&[])
        .iter()
        .any(|c| tree.node(*c).is_some_and(|c| is_floor(c.kind())));
    (!walked && on != id).then_some(on)
}

/// What `id` stands on, when words put `thing` beside it: another thing whose top is [`TOP_HIGH`] or more over where
/// the lowest thing under it stands (#10338). None where `thing` goes on the floor by it, as beside a thing on the
/// ground, a rug or a low step; beside one that is carried or under way with what holds it; and beside one on no known
/// top that no hand carries, or that is in a place made for it: one whose entry names what it takes (a beam in its
/// bay, a guitar in its stand). A place that takes things in general (a shelf's) is not one of those.
fn stands_on(w: &World, id: Id, thing: Id) -> Option<Beside> {
    let tree = w.tree;
    let on = held_up_by(w, id)?;
    let mut up = tree.handle(on);
    while let Some(h) = up {
        if crate::ground::scene::carried(tree, h) {
            return None;
        }
        up = tree.node(h)?.parent().and_then(|p| tree.handle(p));
    }
    let at = root_of(tree, id).ok()?.pos;
    let own = boxes(tree, tree.handle(id)?);
    let foot = own.iter().map(|(_, _, ys)| ys[0]).min().unwrap_or(0);
    let foot = at.y.checked_add(foot)?;
    let mut lowest = on;
    for _ in 0..STACKED {
        let Some(under) = held_up_by(w, lowest) else {
            break;
        };
        lowest = under;
    }
    if foot.checked_sub(root_of(tree, lowest).ok()?.pos.y)? < TOP_HIGH[0] {
        return None;
    }
    let under_it = |t: &Topped, (bx, half, top, _): &TopNow| {
        let (x, y) = t.root(bx, *top)?;
        let p = into(&x, Vec3::new(at.x, x.pos.y, at.z)).ok()?;
        let on = p.x.abs() <= half[0] && p.z.abs() <= half[1];
        (on && y.abs_diff(foot) <= ON_IT.unsigned_abs()).then_some(Vec3::new(x.pos.x, y, x.pos.z))
    };
    let top = tops_now(w, on, thing).ok().and_then(|t| {
        let found = t.tops.iter().filter_map(|top| under_it(&t, top));
        found.min_by_key(|top| top.y.abs_diff(foot))
    });
    let sizes = |id: Id| w.rules.sizes_of(tree, id);
    let loose = || {
        let slot = tree.handle(id).and_then(|h| tree.node(h)?.slot());
        let general = |n: u64| sizes(on).is_some_and(|s| s.places.contains_key(&n));
        sizes(id).is_some_and(|s| s.carried) && slot.is_none_or(general)
    };
    (top.is_some() || loose()).then_some(Beside { on, top })
}

/// Where words that put `held` by the thing they name put it on what that stands on ([`stands_on`]): one the asker may
/// use, that is where the tree has it at the clock's world time `clock`, and whose top takes such a thing with nothing
/// on it. None for a thing higher than [`GOES_ON_TOPS`] and for one too large for the top or the place (a rug): those go
/// on the ground by it.
fn beside_now(w: &mut World, a: &Ask, held: &Held, clock: Micros) -> R<Option<Beside>> {
    let tree = w.tree;
    let Some(id) = a.anchor.filter(|_| by_a_thing(a.word)) else {
        return Ok(None);
    };
    let own = placed_bounds(tree, held.thing, held.now)?;
    if own.map_or(held.high(), |b| b.y1 - b.y0) > GOES_ON_TOPS {
        return Ok(None);
    }
    let Some(b) = stands_on(w, id, held.thing) else {
        return Ok(None);
    };
    let there = Frame {
        node: b.on,
        slot: None,
    };
    if replica::who_may::private_to(tree, b.on, a.soul).is_some()
        || carried_away(tree, there, clock)
    {
        return Ok(None);
    }
    let Some(middle) = b.top else {
        return Ok((!too_large_for_its_place(w, id, held.thing, b.on)).then_some(b));
    };
    let (node, local, _) = spot_of(w, a, &Me::Body)?;
    let by = By {
        b: &b,
        near: middle,
        faces: root_of(tree, node)?.point(local).map_err(err)?,
    };
    let empty = Ask {
        bodies: &[],
        reach: None,
        ..a.clone()
    };
    match on_top(w, &empty, held, Some(by)) {
        Err(r) if r.name == NO_ROOM && !held.turned => Ok(None),
        Err(r) => Err(r),
        Ok(_) => Ok(Some(b)),
    }
}

/// Whether `thing` is too large for the place of `on` that `id` is in, as their entries state both
/// ([`replica::tree::Sizes::stands`]): a rug by a book in a bookcase's place. Not where either is not stated.
fn too_large_for_its_place(w: &World, id: Id, thing: Id, on: Id) -> bool {
    let tree = w.tree;
    let slot = tree.handle(id).and_then(|h| tree.node(h)?.slot());
    let room = slot.and_then(|n| w.rules.sizes_of(tree, on)?.places.get(&n).copied());
    let size = w.rules.sizes_of(tree, thing).and_then(|s| s.thing);
    size.zip(room)
        .is_some_and(|(size, room)| !replica::tree::Sizes::stands(size, room))
}

/// The footprint a thing beside `id` keeps clear of, whatever it is: a flat one's too (a plate, a book). None for one
/// with boxes, which are met as they are.
fn foot_beside(w: &World, id: Id) -> R<Option<Foot>> {
    let tree = w.tree;
    let h = tree.handle(id).ok_or_else(|| err(show(id)))?;
    if !boxes(tree, h).is_empty() {
        return Ok(None);
    }
    let size = w.rules.sizes_of(tree, id).and_then(|s| s.thing);
    let size = size.filter(|s| s.iter().all(|mm| (0..=BOUNDS_MOST_MM).contains(mm)));
    let [half_x, high, half_z] = size.map_or([UNSIZED, LOW, UNSIZED], |[x, y, z]| {
        [(x + 1) / 2, y.max(LOW), (z + 1) / 2]
    });
    let x = root_of(tree, id)?;
    let half = [half_x * 1000, half_z * 1000];
    let (lo, hi) = bounds(&x, half)?;
    Ok(Some(Foot {
        of: id,
        lo,
        hi,
        y0: x.pos.y,
        y1: x.pos.y.saturating_add(high * 1000),
        base: 0,
        ring: corners(&x, half).ok(),
        sized: false,
    }))
}

/// The nearest place on the ground (or a floor) round the spot that fits, with its parent and pose. `here` is round the
/// body, so only places within its reach are taken (#8798).
fn on_ground(w: &mut World, a: &Ask, me: &Me, held: &Held) -> R<Choice> {
    let Held {
        thing,
        o,
        now,
        feet,
        ..
    } = held;
    let (thing, now) = (*thing, *now);
    let within = a.reach.filter(|_| a.word == Word::Here);
    let (node, local, level) = spot_of(w, a, me)?;
    let fx = root_of(w.tree, node)?;
    let target = fx.point(local).map_err(err)?;
    let q = turn(w, a, o, target, now)?;
    let chosen = placed_bounds(w.tree, thing, q)?;
    let half = match &chosen {
        Some(b) => [
            b.lo[0].abs().max(b.hi[0].abs()),
            b.lo[1].abs().max(b.hi[1].abs()),
        ],
        None => turned(o.clear, q)?,
    };
    let h = chosen
        .as_ref()
        .map_or(held.high(), |b| (b.y1 - b.y0).max(LOW * 1000));
    let near: Vec<&Foot> = feet
        .iter()
        .filter(|f| f.base < h)
        .filter(|f| {
            let r = RINGS * PITCH + half[0].max(half[1]);
            f.meets([target.x - r, target.z - r], [target.x + r, target.z + r])
        })
        .collect();
    let terrain = Terrain::within(
        w.tree,
        node,
        [
            target.x - RINGS * PITCH,
            target.z - RINGS * PITCH,
            target.x + RINGS * PITCH,
            target.z + RINGS * PITCH,
        ],
    )
    .ok()
    .flatten();
    // #9034: in a place on a floor, first the points at the place's own height (its floor's surface under its middle),
    // so a thing does not land on a step's tread beside it; then any.
    let passes: &[bool] = if level { &[true, false] } else { &[false] };
    // #9062: computed once, its error passed up (never read as `setdown.no-room`).
    let mut points = rings(PITCH, RINGS)?;
    if a.word == Word::Here
        && let Some(ahead) = me.ahead(w, a)?
    {
        // A place with something between it and the body comes last, after those behind it: nobody reaches over a fence
        // or through a wall while there is room on the near side. What a body steps over is nothing between, nor is
        // what hangs over its head, nor the thing it is in itself (a chair).
        let (from, r) = ([target.x, target.z], RINGS * PITCH);
        let between: Vec<&Foot> = feet
            .iter()
            .filter(|f| f.y1 > target.y + STEP * 1000 && f.y0 < target.y + BODY_HIGH * 1000)
            .filter(|f| f.meets(from.map(|c| c - r), from.map(|c| c + r)))
            .filter(|f| !f.crossed(from, from))
            .collect();
        points.sort_by_cached_key(|p| {
            let to = [from[0] + p.2[0], from[1] + p.2[1]];
            let past = between.iter().any(|f| f.crossed(from, to));
            (past, round_a_body(ahead, *p))
        });
    }
    let reached = |off: [i64; 2]| {
        let [x, z] = off.map(i128::from);
        within.is_none_or(|r| x * x + z * z <= i128::from(r.um).pow(2))
    };
    // What had no room for it, and how many of the places within reach it took.
    let mut taken: BTreeMap<Id, usize> = BTreeMap::new();
    let tries = passes
        .iter()
        .flat_map(|s| points.iter().map(move |r| (*s, r)));
    for (n, (same, &(ring, k, off))) in tries.enumerate().skip(held.from) {
        let p = Vec3::new(target.x + off[0], target.y, target.z + off[1]);
        let Some((at, _)) = w.ground.stand(node, into(&fx, p)?) else {
            continue;
        };
        if w.ground.passage(node, at) {
            continue;
        }
        let mut at = at;
        if let Some(t) = &terrain
            && let Some(y) = t.height_at(at.x, at.z)
        {
            at.y = y;
        }
        let floor = fx.point(at).map_err(err)?;
        // Each point in one of the two passes: a place refused in the first is not tried again in the second.
        if level && same != ((floor.y - target.y).abs() <= LEVEL_SLACK) {
            continue;
        }
        let mut p = floor;
        let (lo, hi) = match &chosen {
            Some(b) => {
                p.y -= b.y0;
                (
                    [p.x + b.lo[0], p.z + b.lo[1]],
                    [p.x + b.hi[0], p.z + b.hi[1]],
                )
            }
            None => (
                [p.x - half[0], p.z - half[1]],
                [p.x + half[0], p.z + half[1]],
            ),
        };
        let level = |f: &Foot| !f.sized || (f.y0 < floor.y + h && f.y1 > floor.y);
        if let Some(f) = near.iter().find(|f| level(f) && f.meets(lo, hi)) {
            if f.of != a.body && reached(off) {
                *taken.entry(f.of).or_default() += 1;
            }
            continue;
        }
        if a.bodies
            .iter()
            .any(|(b, size)| !keeps_clear(lo, hi, *b, *size))
        {
            continue;
        }
        let parent = parent_at(w, node, p)?;
        let choice = Choice {
            chosen: Chosen {
                thing,
                parent,
                pose: pose_in(w.tree, parent, p, q, node)?,
                surface: node,
                ring,
                k,
            },
            outline: outline_at(w.tree, thing, o, p, q, parent)?,
            rest: Some(into(&root_of(w.tree, parent)?, floor)?.y),
            next: Some(n + 1),
        };
        if !choice.within(w.tree, within.as_ref(), me.on(a))? {
            continue;
        }
        return Ok(choice);
    }
    let most = taken
        .into_iter()
        .max_by_key(|(id, n)| (*n, std::cmp::Reverse(*id)));
    let why = match most {
        Some((id, _)) if !(w.unseen)(id) => format!("{} is in the way", show(id)),
        Some(_) => "something is in the way".to_owned(),
        None => "there is no clear ground".to_owned(),
    };
    refuse(
        NO_ROOM,
        match within {
            Some(r) => format!(
                "no place within {} mm of you has room for it: {why}; next: {}",
                r.um / 1000,
                match a.what {
                    What::Held(_) => WALK_TO_ROOM,
                    What::Make(_) => "walk to where there is room, and do it there",
                }
            ),
            None => format!(
                "no place within {} m of the spot has room for it: {why}; next: set it down where you stand (`here`)",
                RINGS * PITCH / 1_000_000
            ),
        },
    )
}

/// What a set-down with no place left says to do next.
pub const WALK_TO_ROOM: &str = "walk to where there is room, and set it down there (`here`)";

/// The order `here` tries the places round a body that faces `ahead` (x and z): those in front of it first (within 45
/// degrees of that way), then those beside it, then those behind it. In each the nearest first, and of those as near
/// the one straightest that way, its right before its left. `off` is the step to the place. What has something between
/// it and the body comes after all of these ([`on_ground`]).
fn round_a_body(
    ahead: [i64; 2],
    (ring, k, off): (u16, u16, [i64; 2]),
) -> (u8, u16, i128, bool, u16) {
    let ([ax, az], [x, z]) = (ahead.map(i128::from), off.map(i128::from));
    let (along, across) = (ax * x + az * z, ax * z - az * x);
    let (side, askew) = if along >= across.abs() {
        (0, across.abs())
    } else if -along >= across.abs() {
        (2, across.abs())
    } else {
        (1, along.abs())
    };
    (side, ring, askew, across < 0, k)
}

/// #9034: how far a point's ground may lie off a place's own height and still count as at it (µm): less than a step.
const LEVEL_SLACK: i64 = 20_000;

/// Whether a thing whose footprint is the box `lo`..`hi` (root µm) leaves a body of class `size` standing at `b` on
/// its class's ground (#6320). The map step cuts each class's ground round the thing by that class's radius, the cut's
/// room and the grid's rounding ([`cut_round`]), so a wider body needs a wider clearance, and a place kept here is
/// never refused `off-surface` there.
pub(crate) fn keeps_clear(lo: [i64; 2], hi: [i64; 2], b: Vec3, size: Size) -> bool {
    let ring = [
        [lo[0], lo[1]],
        [hi[0], lo[1]],
        [hi[0], hi[1]],
        [lo[0], hi[1]],
    ];
    !cut_round(&ring, [b.x, b.z], size.radius_mm())
}

/// A top as [`on_top`] tries it: its middle and turn, its half sizes, its height, and for a turned box the face it is.
type TopNow = (Xform, [i64; 2], i64, Option<solid::Solid>);

/// The tops of a thing where it stands, highest first, with what is read to put a thing on one.
struct Topped {
    ax: Xform,
    /// Its tops are the level faces of its turned boxes, in the root's frame.
    selected: bool,
    /// Its tops are those its entry states (#10175).
    stated: bool,
    /// Its own boxes where it stands, each with its plan bounds.
    own_boxes: Vec<(solid::Solid, [i64; 4])>,
    tops: Vec<TopNow>,
}

impl Topped {
    /// A top's middle and turn in the root's frame, and its height there; none for one too far out to count, along any
    /// axis.
    fn root(&self, bx: &Xform, top: i64) -> Option<(Xform, i64)> {
        let x = if self.selected {
            *bx
        } else {
            then(&self.ax, bx).ok()?
        };
        let counted = |v: &i64| v.unsigned_abs() <= COUNTED;
        let y = x.pos.y.checked_add(top).filter(counted)?;
        (counted(&x.pos.x) && counted(&x.pos.z)).then_some((x, y))
    }
}

/// The tops of `anchor` that `thing` may go on ([`Topped`]).
fn tops_now(w: &World, anchor: Id, thing: Id) -> R<Topped> {
    let tree = w.tree;
    let ah = tree.handle(anchor).ok_or_else(|| err(show(anchor)))?;
    let n = tree.node(ah).ok_or_else(|| err("missing anchor"))?;
    let ax = root_of(tree, anchor)?;
    // Its tops: each (middle and turn, half sizes, height), highest first; or a window's sill.
    // A physical box without horizontal faces must not fall through to sill metadata.
    let tilted = solid::tilted(ax.rot).map_err(err)?;
    let selected = tilted
        && !solid::now(n.fields(), ax.pos, ax.rot)
            .map_err(err)?
            .is_empty();
    // The anchor's own boxes where it stands, each with its plan bounds, which a thing on one of its tops may lie
    // beside (#8503). A turned anchor's are envelopes of sloping boxes, read as before; so is one whose rows cannot
    // be read.
    let own_boxes: Vec<(solid::Solid, [i64; 4])> = if selected {
        Vec::new()
    } else {
        solid::now(n.fields(), ax.pos, ax.rot)
            .unwrap_or_default()
            .into_iter()
            .filter(|s| s.y1 > s.y0)
            .map(|s| {
                let b = ring_bounds(&s.ring);
                (s, b)
            })
            .collect()
    };
    let mut stated = false;
    let mut tops: Vec<TopNow> = if selected {
        solid::tops(n.fields(), ax.pos, ax.rot)
            .map_err(err)?
            .into_iter()
            .map(|s| {
                let edge =
                    |a: usize, b: usize| [s.ring[b][0] - s.ring[a][0], s.ring[b][1] - s.ring[a][1]];
                let length = |d: [i64; 2]| {
                    ((i128::from(d[0]).pow(2) + i128::from(d[1]).pow(2)).isqrt() / 2) as i64
                };
                let x = Xform {
                    pos: Vec3::new(
                        s.ring.iter().map(|p| p[0] / 4).sum(),
                        s.y1,
                        s.ring.iter().map(|p| p[1] / 4).sum(),
                    ),
                    rot: yaw_toward(edge(0, 1))?,
                };
                Ok((x, [length(edge(0, 1)), length(edge(1, 2))], 0, Some(s)))
            })
            .collect::<R<_>>()?
    } else {
        let (found, by_entry) = tops_for(w.rules, tree, ah, (&ax, tilted), thing, &own_boxes);
        stated = by_entry;
        found
            .into_iter()
            .map(|(x, half, y)| (x, half, y, None))
            .collect()
    };
    if tops.is_empty() && !selected {
        let f = tree
            .node(ah)
            .map(|n| n.fields().clone())
            .unwrap_or_default();
        if let (Some(wd), Some(sill)) = (f.get(&F_WIDTH).and_then(um), f.get(&F_SILL).and_then(um))
        {
            tops.push((Xform::IDENTITY, [wd / 2, SILL_DEPTH * 500], sill, None));
        }
    }
    tops.sort_by_key(|t| std::cmp::Reverse(if selected { t.0.pos.y + t.2 } else { t.2 }));
    Ok(Topped {
        ax,
        selected,
        stated,
        own_boxes,
        tops,
    })
}

/// The nearest place on the anchor's top (its highest box the thing fits on, or a window's sill) that fits. On a
/// level anchor a place where the thing would rest in another of the anchor's boxes is not taken ([`rests_in`],
/// #8503): the thing rests at the level of the top it is tried on, clear of every box under its own footprint. Of the
/// places on that top within the body's reach the nearest to its middle is taken (#8798: a long table is set from its
/// end), so where the middle is within reach nothing else is; with none within reach it is the nearest to the middle
/// of all, which [`plan`] refuses.
///
/// `by`: beside a thing that stands on a top (#10338). Then only the tops at that height are tried, the one it stands on
/// first, from the point asked for outwards. The nearest place to it within reach is taken, unless one out of reach is
/// more than [`NEARER`] rings nearer. The thing keeps clear of what is there by its own size, a flat one too, and of
/// the bodies on that top (who sleeps there), as on the ground.
fn on_top(w: &mut World, a: &Ask, held: &Held, by: Option<By>) -> R<Choice> {
    let Held {
        thing,
        o,
        bulk,
        now,
        feet: all,
        ..
    } = held;
    let (thing, now) = (*thing, *now);
    let tree = w.tree;
    let named = a.anchor.ok_or_else(|| Refusal {
        name: "setdown.no-anchor",
        detail: "on needs an anchor".into(),
    })?;
    let anchor = by.map_or(named, |by| by.b.on);
    // What the thing named stands on was not named by the asker: it is said only where the asker can see it.
    let under = match (w.unseen)(anchor) {
        true => "what it stands on".to_owned(),
        false => show(anchor),
    };
    if by.is_some_and(|by| by.b.top.is_none()) {
        let named = show(named);
        let detail = format!("{named} stands in {under}, and there is no top beside it there");
        return refuse(NO_ROOM, detail);
    }
    let t = tops_now(w, anchor, thing)?;
    let stated = t.stated;
    if t.tops.is_empty() {
        return refuse("setdown.no-surface", format!("{} has no top", show(anchor)));
    }
    let mut far: Option<Choice> = None;
    let spots = rings(SURFACE_PITCH, 40)?;
    let mut tops: Vec<&TopNow> = t.tops.iter().collect();
    if let Some(on) = by.and_then(|by| by.b.top) {
        let its = |(bx, _, top, _): &TopNow| {
            t.root(bx, *top)
                .is_some_and(|(x, y)| Vec3::new(x.pos.x, y, x.pos.z) == on)
        };
        tops.sort_by_key(|top| !its(top));
    }
    for (bx, half, top, support) in tops {
        let (half, top) = (*half, *top);
        // A top too far out to count takes nothing.
        let Some((x, y)) = t.root(bx, top) else {
            continue;
        };
        // #10338: beside a thing on a top is on a top at that height, tried from the point asked for.
        let from = match by {
            None => [0, 0],
            Some(by) if by.b.top.is_none_or(|t| t.y.abs_diff(y) > 1_000) => continue,
            Some(By { near, .. }) => {
                let p = into(&x, Vec3::new(near.x, x.pos.y, near.z))?;
                [p.x, p.z]
            }
        };
        // On a stated top, the thing's outer box is not one of those that stand on it (#10175).
        let own_boxes: Vec<(solid::Solid, [i64; 4])> = t
            .own_boxes
            .iter()
            .filter(|(s, _)| !(stated && covers(s, (&x, y), half)))
            .cloned()
            .collect();
        // Square to the top: the quarter turn nearest the facing asked.
        let want = turn(w, a, o, by.map_or(x.pos, |by| by.faces), now)?;
        let mut best: Option<(i128, i64)> = None;
        for m in [0, 90_000, 180_000, 270_000] {
            let c = x.rot.then(yaw(m)?).map_err(err)?;
            let f = c.rotate(Vec3::new(0, 0, 1 << 20)).map_err(err)?;
            let g = want.rotate(Vec3::new(0, 0, 1 << 20)).map_err(err)?;
            let dot = i128::from(f.x) * i128::from(g.x) + i128::from(f.z) * i128::from(g.z);
            if best.is_none_or(|b| dot > b.0) {
                best = Some((dot, m));
            }
        }
        let m = best.expect("four turns").1;
        let q = x.rot.then(yaw(m)?).map_err(err)?;
        let chosen = placed_bounds(tree, thing, q)?;
        // A footprint's half sizes along the top's own sides, µm.
        let along = |clear: [i64; 2]| match m % 180_000 {
            0 => (clear[0] * 1000, clear[1] * 1000),
            _ => (clear[1] * 1000, clear[0] * 1000),
        };
        // Where the thing would stand at `off` from the top's middle, with its bounds on the plan: none where a
        // footprint of `clear` is not wholly on the top, or lies, `h` high, in one of the anchor's own boxes.
        let at = |clear: [i64; 2], h: i64, off: [i64; 2]| -> R<Option<(Vec3, Bounds)>> {
            let half_root = turned(clear, q)?;
            let (tu, tv) = along(clear);
            if chosen.is_none() && (off[0].abs() + tu > half[0] || off[1].abs() + tv > half[1]) {
                return Ok(None);
            }
            let p = x.point(Vec3::new(off[0], top, off[1])).map_err(err)?;
            let mut p = Vec3::new(p.x, y, p.z);
            let (lo, hi) = if let Some(b) = &chosen {
                p.y -= b.y0;
                (
                    [p.x + b.lo[0], p.z + b.lo[1]],
                    [p.x + b.hi[0], p.z + b.hi[1]],
                )
            } else {
                (
                    [p.x - half_root[0], p.z - half_root[1]],
                    [p.x + half_root[0], p.z + half_root[1]],
                )
            };
            if chosen.is_some() || support.is_some() {
                let points = if chosen.is_some() {
                    let n = tree
                        .node(tree.handle(thing).ok_or_else(|| err("missing thing"))?)
                        .ok_or_else(|| err("missing thing"))?;
                    solid::now(n.fields(), p, q)
                        .map_err(err)?
                        .into_iter()
                        .flat_map(|s| s.ring)
                        .collect::<Vec<_>>()
                } else {
                    [
                        (-clear[0], -clear[1]),
                        (clear[0], -clear[1]),
                        (clear[0], clear[1]),
                        (-clear[0], clear[1]),
                    ]
                    .into_iter()
                    .map(|(u, v)| {
                        q.rotate(Vec3::new(u * 1000, 0, v * 1000))
                            .map(|v| [p.x + v.x, p.z + v.z])
                            .map_err(err)
                    })
                    .collect::<R<Vec<_>>>()?
                };
                let inside = points.into_iter().all(|point| {
                    if let Some(s) = support {
                        (0..4).all(|i| {
                            let (a, b) = (s.ring[i], s.ring[(i + 1) % 4]);
                            i128::from(b[0] - a[0]) * i128::from(point[1] - a[1])
                                - i128::from(b[1] - a[1]) * i128::from(point[0] - a[0])
                                >= 0
                        })
                    } else {
                        into(&x, Vec3::new(point[0], y, point[1]))
                            .is_ok_and(|local| local.x.abs() <= half[0] && local.z.abs() <= half[1])
                    }
                });
                if !inside {
                    return Ok(None);
                }
            }
            // Never in one of the anchor's own boxes under its footprint (#8503). The anchor is level here, so the
            // thing lies level too and its footprint is its outline's.
            if !own_boxes.is_empty() {
                let mut foot = [[0; 2]; 4];
                for (c, (u, v)) in foot.iter_mut().zip([(-1, -1), (1, -1), (1, 1), (-1, 1)]) {
                    let d = q
                        .rotate(Vec3::new(u * clear[0] * 1000, 0, v * clear[1] * 1000))
                        .map_err(err)?;
                    *c = [p.x + d.x, p.z + d.z];
                }
                if rests_in(&own_boxes, &foot, y, h) {
                    return Ok(None);
                }
            }
            Ok(Some((p, (lo, hi))))
        };
        // The footprint asked to lie wholly on the top: the thing's. One known by its entry's size alone that has no room
        // there even with nothing on it goes on as one of no size does, and is kept off by no other of that sort: such a
        // top is the narrow part a table's boxes know (its leg), or a door's edge, and one thing would fill it.
        let (mut clear, mut h) = match &chosen {
            Some(b) => (o.clear, (b.y1 - b.y0).max(LOW * 1000)),
            None => (o.clear, held.high()),
        };
        let mut fits = true;
        if let Some(b) = bulk {
            let (tu, tv) = along(b.half);
            fits = false;
            if tu <= half[0] && tv <= half[1] {
                for (_, _, off) in &spots {
                    if at(b.half, h, *off)?.is_some() {
                        fits = true;
                        break;
                    }
                }
            }
            // Beside a thing it keeps clear by its own size, a flat one too; with no room for that it goes nowhere.
            if by.is_some() {
                clear = b.half;
            } else if !fits {
                (clear, h) = ([0, 0], LOW * 1000);
            }
        }
        if held.turned && !fits {
            break;
        }
        if by.is_some() && !fits {
            continue;
        }
        let near: Vec<&Foot> = all
            .iter()
            .filter(|f| f.y1 > y + 1_000 && f.y0 < y.saturating_add(h) && (fits || !f.sized))
            .collect();
        // #10338: the bodies on this top.
        let bodies: Vec<_> = a
            .bodies
            .iter()
            .filter(|(b, _)| {
                by.is_some()
                    && b.y.abs_diff(y) <= TOP_HIGH[0].unsigned_abs()
                    && into(&x, *b).is_ok_and(|p| p.x.abs() <= half[0] && p.z.abs() <= half[1])
            })
            .collect();
        for &(ring, k, off) in &spots {
            if by.is_some() && far.as_ref().is_some_and(|f| ring > f.chosen.ring + NEARER) {
                break;
            }
            let off = [
                from[0].saturating_add(off[0]),
                from[1].saturating_add(off[1]),
            ];
            let Some((p, (lo, hi))) = at(clear, h, off)? else {
                continue;
            };
            if near.iter().any(|f| f.meets(lo, hi))
                || bodies
                    .iter()
                    .any(|(b, size)| !keeps_clear(lo, hi, *b, *size))
            {
                continue;
            }
            let parent = admitting(w, anchor)?;
            let choice = Choice {
                chosen: Chosen {
                    thing,
                    parent,
                    pose: pose_in(tree, parent, p, q, anchor)?,
                    surface: anchor,
                    ring,
                    k,
                },
                outline: outline_at(tree, thing, o, p, q, parent)?,
                rest: None,
                next: None,
            };
            if choice.within(tree, a.reach.as_ref(), a.body)? {
                return Ok(choice);
            }
            far.get_or_insert(choice);
        }
        // Never a lower top because the one it goes on is out of reach.
        if let Some(c) = far {
            return Ok(c);
        }
        if held.turned {
            break;
        }
    }
    refuse(
        NO_ROOM,
        match by {
            Some(_) => format!("no room beside {} on {under}", show(named)),
            None => format!("nothing on {} has room for it", show(anchor)),
        },
    )
}

/// How many rings nearer to the point asked for a place out of reach is, for it to be taken before one within reach
/// beside a thing on a top (#10338).
const NEARER: u16 = 4;

/// Why nothing is put `on` the thing `a` names: it is private to someone else (`object.private`), as any other use of it
/// is refused, with whose it is and what to do instead. Asked of what a Soul puts there out of its hand. A floor or the
/// ground is not asked: whoever stands there may always put down what it holds.
fn not_ones_to_use(w: &World, a: &Ask) -> Option<Refusal> {
    let tree = w.tree;
    let on = a.anchor.filter(|_| a.word == Word::On)?;
    let node = tree.node(tree.handle(on)?)?;
    let kind = node.kind();
    let known = w.rules.kinds.get(kind.as_str());
    if is_floor(kind) || known.is_some_and(|k| k.owner != "thing") {
        return None;
    }
    let words = replica::who_may::private_to(tree, on, a.soul)?;
    let ask = match replica::who_may::ownership(tree, on) {
        Some((Some(replica::who_may::Owner::Soul(_)), ..)) => ", or ask its owner",
        _ => "",
    };
    Some(Refusal {
        name: "object.private",
        detail: format!(
            "who may: {words}; next: set it down beside it (`next_to`) or where you stand (`here`){ask}"
        ),
    })
}

/// No place fits what is set down.
const NO_ROOM: &str = "setdown.no-room";
/// How far from the body another top is looked for, how many are tried, and how high above where it stands one is still
/// a table's or a shelf's, µm.
const TOP_NEAR: i64 = 5_000_000;
const TOPS_TRIED: usize = 4;
const TOP_HIGH: [i64; 2] = [200_000, 1_500_000];

/// Another thing near the body with room on its top for what no place on `a`'s anchor took, the nearest first: the next
/// step of that refusal: one its Soul can see and may use, and nothing that stands in or on the anchor itself.
fn elsewhere(w: &mut World, a: &Ask, held: &Held) -> Option<Id> {
    let (tree, unseen) = (w.tree, w.unseen);
    let from = match &a.reach {
        Some(r) => r.from,
        None => root_of(tree, a.body).ok()?.pos,
    };
    let anchor = a.anchor?;
    let mut near: Vec<(i128, Id)> = Vec::new();
    let mut stack = vec![tree.root()];
    while let Some(h) = stack.pop() {
        let Some(n) = tree.node(h) else { continue };
        if n.id() == anchor
            || n.audience() != Audience::Everyone
            || crate::ground::scene::carried(tree, h)
        {
            continue;
        }
        stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
        let thing = w.rules.kinds.get(n.kind().as_str());
        if n.id() == held.thing
            || !n.fields().contains_key(&F_SOLIDS)
            || thing.is_none_or(|k| k.owner != "thing")
        {
            continue;
        }
        let Ok(x) = xform_to(tree, h, tree.root()) else {
            continue;
        };
        let d = [(x.pos.x, from.x), (x.pos.y, from.y), (x.pos.z, from.z)]
            .map(|(a, b)| i128::from(a) - i128::from(b));
        // (each side first: the squares of a place too far to count are too)
        let most = i128::from(TOP_NEAR);
        if d.iter().any(|v| v.abs() > most) {
            continue;
        }
        let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        if d2 <= most.pow(2) {
            near.push((d2, n.id()));
        }
    }
    near.sort();
    near.into_iter()
        .map(|(_, id)| id)
        .filter(|id| replica::who_may::private_to(tree, *id, a.soul).is_none())
        .filter(|id| !unseen(*id))
        .take(TOPS_TRIED)
        .find(|id| takes_it(w, a, *id, held, from))
}

/// Whether `held` has room on a top of `id` a body at root point `from` can put it on: a table's or a shelf's.
fn takes_it(w: &mut World, a: &Ask, id: Id, held: &Held, from: Vec3) -> bool {
    let there = Ask {
        word: Word::On,
        anchor: Some(id),
        ..a.clone()
    };
    // What the world was read for once: this top's own boxes end where it begins.
    let Ok(c) = on_top(w, &there, held, None) else {
        return false;
    };
    let up = root_of(w.tree, c.chosen.parent)
        .and_then(|x| x.point(c.chosen.pose.position).map_err(err))
        .map(|p| p.y.checked_sub(from.y));
    up.is_ok_and(|up| up.is_some_and(|up| (TOP_HIGH[0]..=TOP_HIGH[1]).contains(&up)))
}

/// What already rests on `anchor` and could meet a thing set on it: every footprint but `thing`'s, the anchor's own
/// boxes and those of what holds it (the wall a sill is in).
fn on_it(w: &World, anchor: Option<Id>, thing: Id, by: &[Vec3]) -> R<Vec<Foot>> {
    let tree = w.tree;
    let mut own = BTreeSet::new();
    let mut up = anchor;
    while let Some(p) = up {
        own.insert(p);
        up = tree
            .handle(p)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
    }
    feet(w, &BTreeSet::from([thing]), &own, by)
}

fn mint(m: &mut Minter) -> R<Id> {
    m.mint().map_err(|e| Refusal {
        name: "id-counter-exhausted",
        detail: e.to_string(),
    })
}

/// Works out a set-down at world time `at`: the place it takes and the entries of its one part. Refused by name:
/// `not-held` (the body does not hold the thing), `setdown.no-anchor`, `setdown.no-surface`, `setdown.no-front`,
/// `setdown.no-room`, `setdown.unknown-kind` (a thing made of a kind with no outline), `out-of-reach` (the place is
/// past what the body reaches, when [`Ask::reach`] gives that: #8798), and E2's refusals.
pub fn plan(w: &mut World, a: &Ask, at: Micros) -> R<SetDown> {
    plan_told(w, a, at, at).map_err(NoPlan::said)
}

/// Why [`plan_told`] planned nothing: a refusal, or the place out of the body's reach with where to stand for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoPlan {
    Refused(Refusal),
    Far(Box<Far>),
}

/// A place chosen out of the body's reach (#8798, #8833): the refusal's words up to its next step, where the body
/// may stand to reach it (the node, the point in its frame, the point on the open ground's plan; none when no such
/// point was found), and the node the thing would go into.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Far {
    pub words: String,
    pub stand: Option<(Id, Vec3, Vec3)>,
    pub about: Id,
    /// The next step it says (#8992, #9014).
    pub next: Next,
}

/// The next step a place out of reach says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Walk to `stand`, or nearer when none was found.
    Walk,
    /// The place is on a level a walk from where the body stands does not end on (the ground under the deck it is on,
    /// #8992): get down first, at `stand` when one was found, else off the level it stands on.
    GetDown,
    /// No walk from where the body stands reaches any point near the place (#9014): none, said plainly.
    NoWayDown,
}

/// What a place out of reach says before its next step when the body gets down first (#8992).
pub const GET_DOWN: &str = "get down first: ";

/// What it says for a body to get down first when a point to get down at was found but is not named to it.
pub const WALK_OFF: &str = "walk off the level you stand on, then ask again";

/// What it says when no walk from where the body stands reaches any point near the place, from another level (#9014: a
/// deck with no way down, or ground near the place walled off, said plainly, not as a step it cannot take).
pub const NO_WAY_DOWN: &str =
    "there is no way down from here: no walk from where you stand reaches it";

/// What a place out of reach says when no point to stand at is named.
pub const WALK_NEARER: &str = "walk nearer to that place, then ask again";

impl From<Refusal> for NoPlan {
    fn from(r: Refusal) -> NoPlan {
        NoPlan::Refused(r)
    }
}

impl NoPlan {
    /// The refusal in words alone, the point given on the open ground's plan.
    pub fn said(self) -> Refusal {
        match self {
            NoPlan::Refused(r) => r,
            NoPlan::Far(f) => {
                let down = if f.next == Next::GetDown {
                    GET_DOWN
                } else {
                    ""
                };
                Refusal {
                    name: "out-of-reach",
                    detail: match (f.stand, f.next) {
                        (_, Next::NoWayDown) => format!("{}; {NO_WAY_DOWN}", f.words),
                        (Some((_, _, p)), _) => format!(
                            "{}; next: {down}{}, then ask again",
                            f.words,
                            replica::intents::stand_words([p.x, 0, p.z], None)
                        ),
                        (None, Next::GetDown) => format!("{}; next: {GET_DOWN}{WALK_OFF}", f.words),
                        (None, Next::Walk) => format!("{}; next: {WALK_NEARER}", f.words),
                    },
                }
            }
        }
    }
}

/// [`plan`], a place out of reach given with where to stand for it as a value (#8833). `at` is the tick's world time,
/// written on what it plans; `clock` is the time the clock has got to, later than `at` when the world owes ticks: what
/// moves by a formula of world time is read there, as the bodies it is given are (#8906).
pub fn plan_told(w: &mut World, a: &Ask, at: Micros, clock: Micros) -> Result<SetDown, NoPlan> {
    plan_from(w, a, at, clock, 0).map(|p| p.0)
}

/// [`plan_told`], its search for a place on the ground going on from `from`: 0, or what it gave beside a place that G2's
/// rule then refused, so the nearest of those not yet tried is taken. None beside a place on a top: nothing goes on.
pub fn plan_from(
    w: &mut World,
    a: &Ask,
    at: Micros,
    clock: Micros,
    from: usize,
) -> Result<(SetDown, Option<usize>), NoPlan> {
    // The order of the places tried does not depend on the turn, so `from` is good for both plans. What the first plan
    // has passed is not tried again unturned, and what is asked of a finished plan (does it cut a body off, does it
    // overlap) is asked of the turned one alone: with a thing this narrow that is a hand's width at most.
    // On a top the turn never changes which top it is, nor lets the thing hang over an edge ([`Held::turned`]).
    if let Some(turn) = beside_its_hand(w, a)
        && let Ok(planned) = plan_turned(w, a, at, clock, from, Some(turn))
    {
        return Ok(planned);
    }
    plan_turned(w, a, at, clock, from, None)
}

/// The turn, in the root's frame, of the thing `a` puts down out of a hand when it trails behind that hand
/// ([`replica::tree::Sizes::trails`]) and no facing is asked: its hold to that hand's own side of the body, as a person
/// has a cup by its handle. In the hand it has the body's own turn, its hold ahead of it, and put down so the hand would
/// have to reach round it. Which hand a slot is, the world says ([`F_DEFAULT_FAMILY`]); none for a slot that is neither.
fn beside_its_hand(w: &World, a: &Ask) -> Option<Quat> {
    let What::Held(thing) = a.what else {
        return None;
    };
    if a.word == Word::Facing || a.facing != Facing::AsItWas {
        return None;
    }
    let tree = w.tree;
    let slot = tree.node(tree.handle(thing)?)?.slot()?;
    if !w.rules.sizes_of(tree, thing)?.trails() {
        return None;
    }
    let root = tree.node(tree.root())?;
    let (_, hands) = read_default_family(root.fields().get(&F_DEFAULT_FAMILY)?).ok()?;
    let hand = &hands.iter().find(|r| r.slot == Some(slot))?.name;
    let ahead = root_of(tree, a.body).ok()?.rot.rotate(a.ahead).ok()?;
    let side = match hand {
        h if *h == Side::Left.hand() => [ahead.z, -ahead.x],
        h if *h == Side::Right.hand() => [-ahead.z, ahead.x],
        _ => return None,
    };
    yaw_toward(side).ok()
}

/// [`plan_from`], what is held turned as `turned` says, or as it is in the hand.
fn plan_turned(
    w: &mut World,
    a: &Ask,
    at: Micros,
    clock: Micros,
    from: usize,
    turned: Option<Quat>,
) -> Result<(SetDown, Option<usize>), NoPlan> {
    let tree = w.tree;
    let (thing, (o, bulk), now, held) = match &a.what {
        What::Held(t) => {
            let h = tree.handle(*t).ok_or_else(|| err(show(*t)))?;
            let n = tree.node(h).ok_or_else(|| err(show(*t)))?;
            if n.parent() != Some(a.body) || n.slot().is_none() {
                return refuse(
                    "not-held",
                    format!("{} holds no {}", show(a.body), show(*t)),
                )
                .map_err(NoPlan::from);
            }
            let o = held_outlines(w, h, *t, true);
            // As it faces in the hand; a hand its body gives no point for faces as the body does.
            let now = match turned {
                Some(q) => q,
                None => root_of(tree, *t).or_else(|_| root_of(tree, a.body))?.rot,
            };
            (*t, o, now, true)
        }
        What::Make(kind) => {
            let o = (w.outlines)(kind).ok_or_else(|| Refusal {
                name: "setdown.unknown-kind",
                detail: format!("{} gives no outline", kind.as_str()),
            })?;
            (mint(w.mint)?, (o, None), root_of(tree, a.body)?.rot, false)
        }
    };
    if a.word == Word::Facing {
        return face(w, a, thing, &o, at)
            .map(|s| (s, None))
            .map_err(NoPlan::from);
    }
    if held && let Some(r) = not_ones_to_use(w, a) {
        return Err(r.into());
    }
    let by: Vec<Vec3> = [Some(a.body), a.anchor]
        .into_iter()
        .flatten()
        .filter_map(|id| root_of(tree, id).ok())
        .map(|x| x.pos)
        .collect();
    let mut what = Held {
        thing,
        o,
        bulk,
        now,
        turned: turned.is_some(),
        feet: Vec::new(),
        beside: None,
        from,
    };
    if held {
        what.beside = beside_now(w, a, &what, clock)?;
    }
    let beside = a.anchor.zip(what.beside);
    let met = |w: &World, by: &[Vec3]| {
        if a.word == Word::On {
            return on_it(w, a.anchor, thing, by);
        }
        if let Some((id, b)) = &beside {
            let mut feet = on_it(w, Some(b.on), thing, by)?;
            feet.extend(foot_beside(w, *id)?);
            return Ok(feet);
        }
        let mut skip = BTreeSet::from([thing, a.body]);
        skip.extend(
            a.anchor
                .filter(|_| a.word == Word::In || a.word == Word::Middle),
        );
        feet(w, &skip, &BTreeSet::new(), by)
    };
    what.feet = met(w, &by)?;
    let choice = match choose(w, a, &Me::Body, &what) {
        // A piece an act makes comes down here all the same (#9948): clear of what has no boxes only where it can be.
        Err(r) if r.name == NO_ROOM && !held => {
            what.feet = met(w, &[])?;
            choose(w, a, &Me::Body, &what)?
        }
        Err(mut r) if r.name == NO_ROOM && (a.word == Word::On || what.beside.is_some()) => {
            // Beside a thing on a top (#10338): that thing's other tops first, then another thing's.
            let under = what.beside.take().map(|b| b.on);
            let there = Ask {
                anchor: under.or(a.anchor),
                ..a.clone()
            };
            let from = a
                .reach
                .map_or_else(|| root_of(tree, a.body).map(|x| x.pos), |r| Ok(r.from))?;
            let top = under.filter(|id| !(w.unseen)(*id) && takes_it(w, a, *id, &what, from));
            let top = top.or_else(|| elsewhere(w, &there, &what)).map(show);
            let here = Ask {
                word: Word::Here,
                anchor: None,
                ..a.clone()
            };
            what.feet = feet(w, &BTreeSet::from([thing, a.body]), &BTreeSet::new(), &by)?;
            let fits = match choose(w, &here, &Me::Body, &what) {
                Ok(c) => match &a.reach {
                    Some(r) => c.gap(tree, a.body, r.from)? <= r.um,
                    None => true,
                },
                Err(_) => false,
            };
            r.detail.push_str(&match (top, fits) {
                (Some(top), true) => {
                    format!("; next: set it on {top}, or down where you stand (`here`)")
                }
                (Some(top), false) => format!("; next: set it on {top}"),
                (None, true) => "; next: set it down where you stand (`here`)".to_owned(),
                (None, false) => {
                    format!("; next: {WALK_TO_ROOM}")
                }
            });
            return Err(r.into());
        }
        c => c?,
    };
    if let Some(r) = &a.reach {
        let far = choice.gap(tree, a.body, r.from)?;
        if far > r.um {
            let (stand, next, then) = match walk_to(w, a, r, &choice, &what) {
                Sent::To(s, spot) => (Some(s), Next::Walk, Some(spot)),
                Sent::Down(s) => (s, Next::GetDown, None),
                Sent::NoWayDown => (None, Next::NoWayDown, None),
                Sent::Nowhere => (None, Next::Walk, None),
            };
            // #9095: words placed by where the asker is put it a little along a long thing from where it is sent: the
            // answer says where, naming its frame. That is the root's, not the open ground's plan the point to stand at
            // is given on: a stand point on a floor is in that floor's frame.
            let along = then
                .filter(|_| matches!(a.word, Word::NextTo | Word::Against))
                .map(|p| {
                    format!(
                        "; from the point to stand at, it is put down at ({}, {}) mm in the world's frame",
                        p.x / 1000,
                        p.z / 1000
                    )
                })
                .unwrap_or_default();
            return Err(NoPlan::Far(Box::new(Far {
                words: format!(
                    "{} mm to where it would be put down, reach {} mm{along}",
                    mm(far),
                    r.um / 1000
                ),
                stand,
                about: choice.chosen.parent,
                next,
            })));
        }
    }
    let Choice {
        chosen,
        outline,
        rest,
        next,
    } = choice;
    let entries = if held {
        let transfer = mint(w.mint)?;
        let audience = tree
            .handle(thing)
            .and_then(|h| tree.node(h))
            .map_or(Audience::Everyone, |n| n.audience());
        vec![
            (
                thing,
                audience,
                Body::Transfer(TransferRec::Leave {
                    transfer,
                    node: thing,
                    lineage: w.header.lineage,
                    zone: w.header.zone,
                    pose: chosen.pose,
                }),
            ),
            (
                chosen.parent,
                audience,
                Body::Transfer(TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                }),
            ),
        ]
    } else {
        let What::Make(kind) = &a.what else {
            unreachable!("made")
        };
        let fields: BTreeMap<u64, Value> = o.solids().map(|s| (F_SOLIDS, s)).into_iter().collect();
        vec![(
            chosen.parent,
            Audience::Everyone,
            Body::Changes(vec![ChangeRec {
                change: Change::Create {
                    node: thing,
                    kind: kind.clone(),
                    pose: chosen.pose,
                    audience: Audience::Everyone,
                    fields,
                },
                rest: Rest::new(),
            }]),
        )]
    };
    let hand_off = held.then_some(HandOff {
        node: thing,
        at,
        from: Owner::Slot,
        to: Owner::Track(Track::Rest),
        pose: chosen.pose,
        linear: Vec3::ZERO,
        angular: Vec3::ZERO,
    });
    let planned = SetDown {
        chosen,
        entries,
        hand_off,
        walk: o.walk.is_some(),
        outline,
        rest,
    };
    Ok((planned, next))
}

/// Works out where a thing nobody holds is put down by the world (#8926: what a Soul left on a seat that carried it
/// on, put down where the seat's riders get off): the nearest place round point `local` of node `on` (a floor or the
/// ground; the spot itself first) that fits, by the choice an asked set-down's `here` makes: on a surface, clear of
/// every other thing's footprint and of `bodies` (each a body where it stands, or a point kept free for one, µm in the
/// root's frame, with its size class). No reach is asked: nobody holds it. Its entries move it there from where the
/// tree has it. Refused as [`plan`] is: `setdown.no-room`, `setdown.no-surface`.
pub fn plan_left(
    w: &mut World,
    thing: Id,
    on: Id,
    local: Vec3,
    bodies: &[(Vec3, Size)],
) -> R<SetDown> {
    let tree = w.tree;
    let h = tree.handle(thing).ok_or_else(|| err(show(thing)))?;
    let n = tree.node(h).ok_or_else(|| err(show(thing)))?;
    let from = Frame {
        node: n.parent().ok_or_else(|| err(show(thing)))?,
        slot: n.slot(),
    };
    let audience = n.audience();
    let now = root_of(tree, thing)?.rot;
    let root = root_of(tree, on)?.point(local).map_err(err)?;
    let by = [root];
    let as_held = |w: &World, sized: bool| -> R<Held> {
        let (o, bulk) = held_outlines(w, h, thing, sized);
        Ok(Held {
            thing,
            o,
            bulk,
            now,
            turned: false,
            feet: feet(
                w,
                &BTreeSet::from([thing]),
                &BTreeSet::new(),
                if sized { &by } else { &[] },
            )?,
            beside: None,
            from: 0,
        })
    };
    let held = as_held(w, true)?;
    let walk = held.o.walk.is_some();
    let a = Ask {
        soul: thing,
        body: thing,
        what: What::Held(thing),
        word: Word::Here,
        anchor: None,
        facing: Facing::AsItWas,
        bodies,
        reach: None,
        ahead: AHEAD,
    };
    let me = Me::At {
        node: on,
        local,
        root,
    };
    let Choice {
        chosen,
        outline,
        rest,
        ..
    } = match on_ground(w, &a, &me, &held) {
        // It comes down somewhere all the same (#9948): clear of what has no boxes only where it can be.
        Err(r) if r.name == NO_ROOM => {
            let held = as_held(w, false)?;
            on_ground(w, &a, &me, &held)?
        }
        c => c?,
    };
    let entries = if chosen.parent == from.node {
        vec![(
            thing,
            audience,
            Body::Changes(vec![ChangeRec {
                change: Change::Reparent {
                    node: thing,
                    from,
                    pose: chosen.pose,
                },
                rest: Rest::new(),
            }]),
        )]
    } else {
        let transfer = mint(w.mint)?;
        vec![
            (
                thing,
                audience,
                Body::Transfer(TransferRec::Leave {
                    transfer,
                    node: thing,
                    lineage: w.header.lineage,
                    zone: w.header.zone,
                    pose: chosen.pose,
                }),
            ),
            (
                chosen.parent,
                audience,
                Body::Transfer(TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                }),
            ),
        ]
    };
    Ok(SetDown {
        chosen,
        entries,
        hand_off: None,
        walk,
        outline,
        rest,
    })
}

/// The word `facing`: the thing turned where it rests, its position untouched.
fn face(w: &mut World, a: &Ask, thing: Id, o: &Outlines, at: Micros) -> R<SetDown> {
    let tree = w.tree;
    let h = tree.handle(thing).ok_or_else(|| err(show(thing)))?;
    let n = tree.node(h).ok_or_else(|| err(show(thing)))?;
    let (Some(parent), None, Some(place)) = (n.parent(), n.slot(), n.place()) else {
        return refuse("setdown.not-resting", format!("{} is held", show(thing)));
    };
    let x = root_of(tree, thing)?;
    let q = turn(w, a, o, x.pos, x.rot)?;
    let px = root_of(tree, parent)?;
    let frame = Frame {
        node: parent,
        slot: None,
    };
    let pose = Pose {
        frame,
        position: place.position,
        orientation: inv(px.rot)?.then(q).map_err(err)?,
        support: place.support,
    };
    let surface = match place.support {
        Support::Surface { surface, .. } => surface,
        _ => parent,
    };
    Ok(SetDown {
        chosen: Chosen {
            thing,
            parent,
            pose,
            surface,
            ring: 0,
            k: 0,
        },
        entries: vec![(
            thing,
            n.audience(),
            Body::Changes(vec![ChangeRec {
                change: Change::Reparent {
                    node: thing,
                    from: frame,
                    pose,
                },
                rest: Rest::new(),
            }]),
        )],
        hand_off: Some(HandOff {
            node: thing,
            at,
            from: Owner::Track(Track::Rest),
            to: Owner::Track(Track::Rest),
            pose,
            linear: Vec3::ZERO,
            angular: Vec3::ZERO,
        }),
        walk: o.walk.is_some(),
        outline: Vec::new(),
        rest: None,
    })
}

/// The entries as one part of the zone's log at world time `at`, by the Soul `soul` for its intent `cause`, numbered
/// from `next`.
pub fn part(
    header: &Header,
    next: u64,
    at: Micros,
    soul: Id,
    cause: Cause,
    entries: Vec<Entry>,
) -> R<Part> {
    let effects: Vec<Effect> = entries
        .into_iter()
        .zip(next..)
        .map(|((node, audience, body), sequence)| Effect {
            envelope: Envelope {
                sequence,
                at,
                cause,
                actor: Actor::Soul(soul),
                audience,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        })
        .collect();
    let bytes = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ])))
    .map_err(|e| Refusal {
        name: "encoding",
        detail: e.to_string(),
    })?;
    Part::read(&bytes)
}

/// G2's verdict on the would-be part for the bodies as they stand (`ground` the zone's open ground): refused by the
/// first unsafe body's name (`edit.would-bury`, `edit.in-use`, `edit.would-cut-off`), naming the Soul, else `Ok`.
pub fn judge(
    tree: &Tree,
    header: &Header,
    ground: Option<Id>,
    part: &Part,
    bodies: &[Who],
) -> R<Vec<Unsafe>> {
    // G2's guard cuts the ground on both sides of the change: never on the clock thread (G3b, #3449).
    crate::commit::off_clock();
    let v = verdict(safety::check(tree, header, ground, part, bodies))?;
    if let Some(g) = ground {
        through(tree, header, g, part)?;
    }
    Ok(v)
}

/// [`judge`] in a zone with a town (G2b, #3488): the guard cuts only what the set-down can affect
/// (`safety::guard_on`); `known` is the town as it stood at the copy's version.
pub fn judge_on(
    tree: &Tree,
    header: &Header,
    part: &Part,
    bodies: &[Who],
    known: &safety::Known,
) -> R<Vec<Unsafe>> {
    crate::commit::off_clock();
    let v = verdict(safety::check_on(tree, header, part, bodies, known))?;
    through(tree, header, known.ground, part)?;
    Ok(v)
}

/// Refused [`safety::OVERLAPS`] where the thing would rest inside another thing's solid (#8001): on a top it touches.
/// Judged after the bodies the guard judges here, so a Soul the set-down would bury is named first. A set-down makes
/// no joint, so no pair is set aside as joined.
fn through(tree: &Tree, header: &Header, ground: Id, part: &Part) -> R<()> {
    match safety::overlaps(tree, header, ground, part) {
        Ok(found) => match safety::refused(&found, |_| false) {
            Some(o) => refuse(safety::OVERLAPS, o.text()),
            None => Ok(()),
        },
        Err(e) => refuse("setdown.unsafe-check", e),
    }
}

fn verdict(r: Result<(safety::Guard, Vec<Unsafe>), String>) -> R<Vec<Unsafe>> {
    let (_, v) = r.map_err(|e| Refusal {
        name: "setdown.unsafe-check",
        detail: e,
    })?;
    match v.first() {
        Some(u) => Err(Refusal {
            name: u.name,
            detail: format!("{} at {}", show(u.soul), show(u.node)),
        }),
        None => Ok(v),
    }
}
