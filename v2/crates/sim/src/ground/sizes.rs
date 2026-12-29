//! A body's change of size class (Engine v2 B12, #2743): the node it stands on is cut for the new class, and N10's
//! check when geometry changes ([`super::exits::check`]) is run on that cut before anything changes.
//!
//! - **Refused, the old body kept.** A body the new class's ground would leave off the ground is refused as
//!   `size-would-not-fit`; one on a piece with no way out for that class as `size-no-way-out`. Either way the body's
//!   [`Build`] is left as it was.
//! - **A way out** is N10's: a doorway that still passes the new class's centre, the end of a stair, ramp or ladder of
//!   the floor that the class can use, or, on the open ground, the square's edge. A stair, ramp or doorway narrower
//!   than the body with its clearance ([`too_narrow`]) is no way out, as it is no route (`crate::routes`), and nor is a
//!   doorway between two rooms whose far side has no ground for the class. A doorway to the open ground is taken to
//!   lead out: the open ground is not cut here.
//!
//! Integers only: µm and mm.

use super::exits::{Finding, check, piece_of};
use super::{OpenGround, Patch, SQUARE, Scene, Turn, cut_floor, with_clearance};
use crate::links::{Building, Kind};
use replica::effects::Refusal;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::Vec3;
use replica::tree::Tree;
use replica::world_model::show;

/// The room a body on a flight has on each side at the least, mm.
const FLIGHT_SPARE: i64 = 5;

/// The width a body of `radius` mm needs on a way of `kind`, mm (#11952). A flight is walked along its own line, so the
/// body's own width and [`FLIGHT_SPARE`] is enough; a doorway or a step is walked over ground that keeps the body's clearance. A ladder is
/// climbed facing it: its width is not the body's.
pub const fn needs_mm(kind: Kind, radius: i64) -> i64 {
    match kind {
        Kind::Ladder => 0,
        Kind::Stairs | Kind::Ramp => 2 * (radius + FLIGHT_SPARE),
        _ => 2 * with_clearance(radius),
    }
}

/// A way of `kind`, `width_um` wide (0: not known), is too narrow for a body of `radius` mm ([`needs_mm`]).
pub fn too_narrow(kind: Kind, width_um: i64, radius: i64) -> bool {
    width_um > 0 && width_um < needs_mm(kind, radius) * 1000
}

fn refusal(name: &'static str, detail: String) -> Refusal {
    Refusal { name, detail }
}

/// Changes `build` to the class `to` for the body `body` standing at `at` (µm, the frame of `node`: a floor, or the
/// open ground `ground`), or refuses it by name and leaves `build` as it was. It prepares the whole open ground, which
/// takes seconds in a large town: only tests use it, as what the kept ground's answer is compared with. A served world
/// asks [`change_size_on`].
pub fn change_size(
    tree: &Tree,
    ground: Id,
    node: Id,
    body: Id,
    at: Vec3,
    build: &mut Build,
    to: Size,
) -> Result<(), Refusal> {
    let open = (node == ground)
        .then(|| OpenGround::prepare(&Scene::of(tree, ground)?, to.radius_mm()))
        .transpose()
        .map_err(|e| refusal("size-not-checked", e))?;
    let square = |i, j| {
        open.as_ref()
            .map(|o| o.cut_square(i, j))
            .ok_or_else(|| refusal("size-not-checked", "no open ground".into()))
    };
    change_size_on(tree, (ground, &square), node, body, at, build, to)
}

/// [`change_size`] on the open ground `ground` as it is already cut for the class `to`, by square
/// (`crate::walk::town::Basis::open_patch`): preparing a whole town's open ground to cut one square of it takes
/// seconds (#5540).
pub fn change_size_on(
    tree: &Tree,
    (ground, square): (Id, &dyn Fn(i32, i32) -> Result<Patch, Refusal>),
    node: Id,
    body: Id,
    at: Vec3,
    build: &mut Build,
    to: Size,
) -> Result<(), Refusal> {
    let r = to.radius_mm();
    let fail = |e: String| refusal("size-not-checked", e);
    let (patch, ends) = if node == ground {
        // The body's own square, to the micrometre as the mover stands it (truncating to the millimetre took the
        // square after it below zero), and on a square's line the squares before it, which reach the line too: the
        // first whose ground holds the body (#5603).
        let s = SQUARE * 1000;
        let own = (at.x.div_euclid(s) as i32, at.z.div_euclid(s) as i32);
        let (on_x, on_z) = (at.x.rem_euclid(s) == 0, at.z.rem_euclid(s) == 0);
        // The own square, cut once: kept when no square holds the body.
        let mine = square(own.0, own.1)?;
        let patch = if piece_of(&mine.pieces, at).is_some() {
            mine
        } else {
            let mut held = None;
            for (di, dj, on) in [(-1, 0, on_x), (0, -1, on_z), (-1, -1, on_x && on_z)] {
                if on && held.is_none() {
                    held = Some(square(own.0 + di, own.1 + dj)?)
                        .filter(|p| piece_of(&p.pieces, at).is_some());
                }
            }
            held.unwrap_or(mine)
        };
        (patch, Vec::new())
    } else {
        let h = tree
            .handle(node)
            .ok_or_else(|| fail("no such node".into()))?;
        let thing = tree
            .node(h)
            .and_then(|n| n.parent())
            .ok_or_else(|| fail("a floor with no thing".into()))?;
        let b = Building::read_sized(tree, thing, None, r).map_err(fail)?;
        let mut patch = match b.floors.get(&node) {
            Some((_, p)) => p.clone(),
            None => {
                cut_floor(&Scene::of(tree, node).map_err(fail)?, r, Turn::NONE).map_err(fail)?
            }
        };
        // A doorway inside the building that this class cannot cross (its far side has no ground for it, or it is
        // too narrow) is no way out, though its own width still passes the centre.
        let dead: Vec<Id> = b
            .links
            .iter()
            .filter(|l| l.kind == Kind::Doorway && !l.nodes.contains(&ground))
            .filter(|l| l.blocked.is_some() || too_narrow(l.kind, l.width, r))
            .map(|l| l.id)
            .collect();
        for m in patch.meets.iter_mut().filter(|m| dead.contains(&m.link)) {
            m.width_left = 0;
        }
        let ends: Vec<Vec3> = b
            .links
            .iter()
            .filter(|l| !matches!(l.kind, Kind::Doorway | Kind::Step) && l.blocked.is_none())
            .filter(|l| !too_narrow(l.kind, l.width, r))
            .flat_map(|l| l.ends.iter().flatten().filter(|e| e.floor == node))
            .map(|e| e.middle())
            .collect();
        (patch, ends)
    };
    match check(&patch, node == ground, &ends, &[(body, at)]).first() {
        None => {
            build.size = to;
            Ok(())
        }
        Some(Finding { why, .. }) => Err(refusal(
            if *why == "off-ground" {
                "size-would-not-fit"
            } else {
                "size-no-way-out"
            },
            format!(
                "{} as {} ({} mm wide) at ({}, {}) mm on {}: {why}; it stays {}",
                show(body),
                to.name(),
                2 * r,
                at.x / 1000,
                at.z / 1000,
                show(node),
                build.size.name()
            ),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::{MARGIN, clearance};

    /// #11952: a body that fits a doorway of 900 mm keeps what the doorway leaves it, at most the margin; a flight asks
    /// for the body and 5 mm on each side; a ladder for nothing.
    #[test]
    fn i11952_what_each_size_needs() {
        let of = |f: &dyn Fn(i64) -> i64| Size::ALL.map(|s| f(s.radius_mm()));
        assert_eq!(of(&clearance), [MARGIN, MARGIN, 50, MARGIN, MARGIN]);
        assert_eq!(
            of(&|r| needs_mm(Kind::Doorway, r)),
            [520, 680, 880, 1_120, 2_720]
        );
        assert_eq!(
            of(&|r| needs_mm(Kind::Stairs, r)),
            [410, 570, 790, 1_010, 2_610]
        );
        assert_eq!(of(&|r| needs_mm(Kind::Ladder, r)), [0; 5]);
        assert!(!too_narrow(Kind::Stairs, 790_000, 390));
        assert!(too_narrow(Kind::Stairs, 789_000, 390));
        assert!(
            !too_narrow(Kind::Doorway, 0, 390),
            "a width not known is no reason"
        );
    }
}
