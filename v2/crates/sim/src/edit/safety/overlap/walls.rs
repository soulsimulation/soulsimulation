//! The walls of what holds a thing (#11587). What holds a thing is not judged against it, but for one case: a thing that
//! stands on a floor of its building stands clear of the walls there.
//!
//! - **On a floor.** Its own origin, or the lowest of its boxes and tops, is within [`LOW`] of a floor of what holds it: a
//!   sofa's lowest box is its back, a bed's its headboard. What hangs on the wall, or is let into it, is on none.
//! - **A wall** is a box of the holder's own that rises more than a [`STEP`] over that floor and begins under a standing
//!   body's height ([`BODY_HIGH`]) over it: not the floor's slab, a kerb, a roof, or a wall of the storey above.
//! - **No window.** One at a wall that is shut opens nothing, and the edit's answer says so (#11801); it is no thing that
//!   stands in the wall's way.
//! - **In no slot** on the way up to the holder: a slot is where its holder has it, in a wall too.
//!
//! The rule asks it only of a wall that stood there before the change: a building set down or moved with what is in it, and
//! an opening cut in the same edit for what goes into it, bring walls of their own.

use super::*;
use crate::ground::scene::{Surface, WINDOW, floors_held};
use crate::ground::{BODY_HIGH, STEP};

/// The world's own door.
const DOOR: &str = "eden:door";

/// A thing's own boxes and its top on its legs.
type Its<'a> = (&'a [Solid], Option<&'a (Solid, i64)>);

/// A holder on a floor of which a thing in it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Inside {
    pub(super) holder: Id,
    /// How high that floor is, in the open ground's frame, µm.
    floor: i64,
}

impl Inside {
    /// `thing` in `holder`; none where it is not in it, is in a slot on the way, or stands on none of its floors.
    pub(super) fn of(tree: &Tree, ground: Id, thing: Id, holder: Id) -> Option<Inside> {
        let mut at = thing;
        while at != holder {
            let n = tree.node(tree.handle(at)?)?;
            if n.slot().is_some() {
                return None;
            }
            at = n.parent()?;
        }
        let floors = floors_held(tree, holder, ground);
        if thing == holder || floors.is_empty() || is(tree, thing, WINDOW) {
            return None;
        }
        let (h, ga) = (tree.handle(thing)?, tree.handle(ground)?);
        let origin = xform_to(tree, h, ga).ok()?.pos.y;
        let (own, top) = shape(tree, h, ga);
        let foot = own.iter().chain(top.iter().map(|(s, _)| s));
        let foot = foot.map(|s| s.y0).min().unwrap_or(origin);
        let off = |y: i64| (origin - y).abs().min((foot - y).abs());
        let floor = floors.iter().map(|f| f.y).min_by_key(|y| off(*y))?;
        (off(floor) <= LOW).then_some(Inside { holder, floor })
    }

    /// Each of what holds `thing` on a floor of which it stands, the nearest first.
    pub(super) fn all(tree: &Tree, ground: Id, thing: Id) -> Vec<Inside> {
        let above = std::iter::successors(parent(tree, thing), |p| parent(tree, *p));
        let above = above.take_while(|p| *p != ground);
        above
            .filter_map(|p| Inside::of(tree, ground, thing, p))
            .collect()
    }

    /// Whether `w`, a box of the holder's own, is a wall there.
    pub(super) fn wall(&self, w: &Solid) -> bool {
        w.y1 > self.floor + STEP * 1000 && w.y0 < self.floor + BODY_HIGH * 1000
    }

    /// The outlines of the holder's floors at that height.
    pub(super) fn outlines(&self, tree: &Tree, ground: Id) -> Vec<Vec<[i64; 2]>> {
        let floors = floors_held(tree, self.holder, ground).into_iter();
        let here = |f: &Surface| (f.y - self.floor).abs() <= LOW;
        floors.filter(here).map(|f| f.ring).collect()
    }
}

/// Whether `thing` is of the world's own `kind`.
fn is(tree: &Tree, thing: Id, kind: &str) -> bool {
    let node = tree.handle(thing).and_then(|h| tree.node(h));
    node.is_some_and(|n| plain(n.kind().as_str()) == kind)
}

/// Whether `thing` belongs in an opening of a wall: the world's own door.
pub(super) fn for_an_opening(tree: &Tree, thing: Id) -> bool {
    is(tree, thing, DOOR)
}

/// Whether one of two things on `tree` stands in the other and through a wall of it.
pub(super) fn in_a_wall(tree: &Tree, ground: Id, a: (Id, Its<'_>), b: (Id, Its<'_>)) -> bool {
    [(a, b), (b, a)].into_iter().any(|(thing, holder)| {
        let inside = Inside::of(tree, ground, thing.0, holder.0);
        inside.is_some_and(|i| {
            let walls = holder.1.0.iter().filter(|w| i.wall(w));
            let walls: Vec<Solid> = walls.cloned().collect();
            cross(thing.1, (&walls, None))
        })
    })
}
