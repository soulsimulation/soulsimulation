//! What a thing on the open ground stands on (#11484): the ground, or a deck laid over it.
//!
//! A deck, a bridge's, a pier's, a stage's or a roof terrace's, is a floor of its own, while a thing put on it may be the
//! ground's in the world's tree: whoever put it there named the ground. A body that comes to the thing stands where the
//! thing stands, so whoever looks for that place asks here ([`deck_under`]) once the way up the tree ends at the ground.
//!
//! - **By its foot.** The deck is the one whose top the thing's foot is on ([`ON_TOP`]), or sunk into by less than a
//!   [`STEP`]: nobody is under a deck so near. One whose foot is on the ground stands on the ground, under a bridge or
//!   beside a deck too, and is looked at no further.
//! - **As a whole.** What a thing holds stands where the thing does: a cup on a table, an apple on a stall.
//! - **Not what moves.** A deck that goes somewhere, or can, takes along what is its own. What is the ground's stays
//!   behind, so it is not on that deck.
//! - Nothing in the world is written for it.

use super::STEP;
use super::scene::{
    F_LINE, F_OUTLINE, F_PLACE_OF, FLOOR, Surface, Terrain, Xform, carried, cover_of, kind_of,
    surfaces_of, within, xform_to,
};
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::schedule::{F_COURSE, F_STEER, calls::F_CALLS};
use replica::tree::{Handle, Tree};

/// How far a foot may be over the top it stands on, µm.
pub const ON_TOP: i64 = 50_000;

/// How far a foot may be off the ground and be on it all the same, µm: less than the lowest plank lies over it.
const ON_GROUND: i64 = 10_000;

/// A deck something of the open ground stands on.
#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub floor: Id,
    /// From the floor's frame to the ground's.
    to_ground: Xform,
}

impl Deck {
    /// Point `at` of the ground's frame, and the turn `turn` there, in the floor's.
    pub fn carry(&self, at: Vec3, turn: Quat) -> Option<(Vec3, Quat)> {
        let [w, x, y, z] = self.to_ground.rot.parts();
        // Of the two that say one turn, the one that is written.
        let back = Quat::new(w, -x, -y, -z).or_else(|_| Quat::new(-w, x, y, z));
        Some((self.to_ground.back(at).ok()?, back.ok()?.then(turn).ok()?))
    }
}

/// The deck that `thing`, which the open ground `ground` holds itself, stands on. None where that is the ground.
pub fn deck_under(tree: &Tree, ground: Id, thing: Id) -> Option<Deck> {
    let (g, h) = (tree.handle(ground)?, tree.handle(thing)?);
    let n = tree.node(h)?;
    // One laid along a line or over an area is the ground's, and its node is not where it lies.
    let laid = |f| n.fields().contains_key(&f);
    if n.parent() != Some(ground)
        || [F_LINE, F_OUTLINE, F_PLACE_OF].into_iter().any(laid)
        || carried(tree, h)
    {
        return None;
    }
    deck_at(tree, g, xform_to(tree, h, g).ok()?.pos, &|c| c != h)
}

/// The deck whose top a foot at `foot` of the open ground `g`'s frame is on, of those of the ground's children that `of`
/// keeps.
pub fn deck_at(tree: &Tree, g: Handle, foot: Vec3, of: &dyn Fn(Handle) -> bool) -> Option<Deck> {
    let ground = tree.node(g)?.id();
    let terrain = Terrain::under(tree, ground, &[[foot.x, foot.z]]).ok()?;
    let land = terrain.and_then(|t| t.height_at(foot.x, foot.z));
    if (foot.y - land.unwrap_or(0)).abs() <= ON_GROUND {
        return None;
    }
    let stays = |h: Handle| {
        let moves = |f| tree.node(h).is_some_and(|n| n.fields().contains_key(&f));
        !carried(tree, h) && ![F_COURSE, F_STEER, F_CALLS].into_iter().any(moves)
    };
    // The nearest top, the first of two as near.
    let mut best: Option<(i64, Deck)> = None;
    for &c in tree.children(g)?.iter().filter(|c| of(**c)) {
        let floors = tree.children(c).unwrap_or(&[]).iter();
        for &f in floors.filter(|f| kind_of(tree, **f) == FLOOR) {
            if !stays(c) {
                break;
            }
            let Some((off, to_ground)) = off_top(tree, g, f, foot) else {
                continue;
            };
            if best.as_ref().is_none_or(|(o, _)| off < *o) {
                let floor = tree.node(f)?.id();
                best = Some((off, Deck { floor, to_ground }));
            }
        }
    }
    best.map(|(_, deck)| deck)
}

/// The height, µm of the ground's frame, of the lowest floor that lies over the foot of `thing` and more than a [`STEP`]
/// higher, where the ground `ground` holds the thing. None where none does.
pub fn top_over(tree: &Tree, ground: Id, thing: Id) -> Option<i64> {
    let (g, h) = (tree.handle(ground)?, tree.handle(thing)?);
    if tree.node(h)?.parent() != Some(ground) {
        return None;
    }
    let foot = xform_to(tree, h, g).ok()?.pos;
    let others = tree.children(g)?.iter().filter(|c| **c != h);
    let floors = others.flat_map(|c| tree.children(*c).unwrap_or(&[]).iter());
    let floors = floors.filter(|f| kind_of(tree, **f) == FLOOR);
    let tops = floors.filter_map(|f| surfaces_of(tree, *f, &xform_to(tree, *f, g).ok()?).ok());
    let over = |s: &Surface| {
        s.y - foot.y > STEP * 1000 && within(&s.ring, [foot.x, foot.z], 0)
    };
    tops.flatten().filter(over).map(|s| s.y).min()
}

/// How far `foot` is off the top of floor `f` it is on, and the floor's move to the ground's frame. None where it is on
/// none, and for a floor that is walked as the ground.
fn off_top(tree: &Tree, g: Handle, f: Handle, foot: Vec3) -> Option<(i64, Xform)> {
    let x = xform_to(tree, f, g).ok()?;
    let on = |s: &Surface| {
        (-STEP * 1000..=ON_TOP).contains(&(foot.y - s.y)) && within(&s.ring, [foot.x, foot.z], 0)
    };
    let tops = surfaces_of(tree, f, &x).ok()?;
    let off = tops
        .iter()
        .filter(|s| on(s))
        .map(|s| (s.y - foot.y).abs())
        .min()?;
    let mut bb = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
    for [px, pz] in tops.iter().flat_map(|s| &s.ring) {
        bb = [
            bb[0].min(*px),
            bb[1].min(*pz),
            bb[2].max(*px),
            bb[3].max(*pz),
        ];
    }
    let terrain = Terrain::within(tree, tree.node(g)?.id(), bb).ok()?;
    let cover = cover_of(tree, f, g, terrain.as_ref()).ok()?;
    cover.is_none().then_some((off, x))
}
