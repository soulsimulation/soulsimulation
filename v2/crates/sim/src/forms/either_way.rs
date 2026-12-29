//! #11808: a way with two ends (a bridge, a path beside a canal), an act of two walks whose entry says `either_way`.
//! It is walked from the end its walker comes to and out at the other. In its written order it brought everybody to one
//! end: who came from there crossed, turned round and was back on their own side, and the act was `done`.
//!
//! Which end is first is settled once. As the act starts it is the nearer one, as the crow flies: a tick looks for no
//! way. The way there may still lead over the thing from its other end; whoever comes to that end first has come in by
//! it, so the walk under way is the crossing, and the run ends where it ends. After that no new plan turns it round.

use form_runner::Step;
use replica::{ids::Id, pose::Vec3};
use skills::form_runner;

use super::{FormRun, Geometry, World, point_off};
use crate::moves::Reach;

/// How near an end somebody comes who takes the way in there, µm, where the thing has no floor of its own to stand on.
const AT_END: i64 = 2_000_000;

/// The two ends still ahead: the act's walks to points of its own thing, with nothing after them.
fn ends(ahead: &[Step]) -> Option<(Vec3, Vec3)> {
    match ahead {
        [
            Step::WalkTo {
                at: first,
                on: None,
                approach: false,
                ..
            },
            Step::WalkTo {
                at: last,
                on: None,
                approach: false,
                ..
            },
        ] => Some((*first, *last)),
        _ => None,
    }
}

/// How far `body` is from the first and from the last of two points of `node`, over the ground, µm: where a walk to
/// them goes, so on its own line for a way drawn along one ([`Reach::laid`]), never by the origin it is placed at.
fn gaps<G: Geometry, R: Reach>(
    w: &World<'_, G, R>,
    (body, node): (Id, Id),
    (first, last): (Vec3, Vec3),
) -> Option<(i64, i64)> {
    let stands = w.controller.body(body)?.pose;
    let parent = w.tree.node(w.tree.handle(node)?)?.parent()?;
    let gap = |off| {
        let p = match w.reach.laid(node, off) {
            Some(p) if parent == stands.frame.node => Some(p),
            Some(p) => replica::select::point_in(w.tree, parent, p, stands.frame.node).ok(),
            None => point_off(w, body, node, off),
        };
        p.map(|p| crate::orders::apart(p, stands.position))
    };
    Some((gap(first)?, gap(last)?))
}

/// Puts the end nearer to `body` first; the points are turned with their thing already.
pub(super) fn nearer_first<G: Geometry, R: Reach>(
    w: &World<'_, G, R>,
    body: Id,
    node: Id,
    steps: &mut [Step],
) {
    // (a seated body's rise may stand before them)
    let Some(k) = steps.len().checked_sub(2) else {
        return;
    };
    if let Some(two) = ends(&steps[k..])
        && let Some((first, last)) = gaps(w, (body, node), two)
        && last < first
    {
        steps.swap(k, k + 1);
    }
}

/// Whether run `fr`'s body, on its way to the first end, has come to the other one before it.
pub(super) fn in_by_the_other<G: Geometry, R: Reach>(w: &World<'_, G, R>, fr: &FormRun) -> bool {
    fr.noted.either_way
        && ends(fr.runner.ahead())
            .and_then(|two| gaps(w, (fr.body, fr.node), two))
            .is_some_and(|(first, last)| last < first && (last <= AT_END || on_it(w, fr)))
}

/// Whether the body stands on a floor of the run's thing.
fn on_it<G: Geometry, R: Reach>(w: &World<'_, G, R>, fr: &FormRun) -> bool {
    let mut at = w.controller.body(fr.body).map(|b| b.pose.frame.node);
    while let Some(n) = at {
        if n == fr.node {
            return true;
        }
        at = w.tree.handle(n).and_then(|h| w.tree.node(h)?.parent());
    }
    false
}
