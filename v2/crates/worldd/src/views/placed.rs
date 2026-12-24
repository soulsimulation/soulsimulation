//! Where each place a body is held in is (#9150): what the world tells the view tier, so who hears a Soul on a bench or
//! a stage is measured from where it sits or stands there, never from its thing's origin. The log the tier reads names
//! a body's place (its thing and slot) and never where that is; the world reads it from the thing or its entry, as
//! every reader on the clock does ([`sim::setdown::body_on`]). No view works a place out on its own.
//!
//! - **When.** Handed with a tick's record, and only for a tick the hub measures from bodies in: one that holds an
//!   utterance or a creator's edit ([`measured`]). Any other tick costs nothing.
//! - **What.** The place's point in its thing's own axes, so the hub carries it to the floor by the poses it follows and
//!   a thing that moved takes its places with it. The hub has a thing where the log put it down; the places of one that
//!   goes over the ground meanwhile (#4932, #10182) are told so that they come out where they are.
//! - **Not told.** A place left in the tick itself: the places are read once the tick's changes are made, and the record
//!   of a leave names where the body goes, not the place it left. A line said in that tick before the body left is
//!   measured from its thing's origin, as for a place nothing gives a point for.
//! - **Cost.** A point is read from its entry once, when it is first asked for, and kept while a body is in the place
//!   and what it is read from is the same: the entries, and the thing's own fields (its size, the places it lists). A
//!   seat that runs round its thing is read each time, at that tick's world time.

use std::collections::BTreeMap;
use std::sync::Arc;

use replica::effects::{Actor, Effect};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Frame, Vec3};
use replica::rules::json::Value as Json;
use replica::schedule::course::pose_at;
use replica::speech::SAID;
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use sim::ground::scene::under_way;

/// Each place a body is held in (its thing, its slot) and its point in the thing's axes, µm; none when nothing gives it.
pub type PlacesAt = BTreeMap<(Id, u64), Option<Vec3>>;

/// Whether the hub measures from bodies over a tick of `effects`: somebody is heard in it, or a creator changed a thing
/// near somebody.
pub fn measured(effects: &[Effect]) -> bool {
    effects.iter().any(|e| {
        matches!(e.envelope.actor, Actor::Creator(_))
            || e.events.iter().flatten().any(|ev| ev.name.as_str() == SAID)
    })
}

/// The places as last told, kept by the clock.
#[derive(Default)]
pub struct Placed {
    /// The entries the points were read from: other ones, and every point is read again.
    from: Option<Arc<Json>>,
    /// The fields each thing had when its places' points were read: others, and its places are read again.
    fields: BTreeMap<Id, BTreeMap<u64, Value>>,
    at: Arc<PlacesAt>,
}

/// `p`, a point in the axes of thing `n`, which is under way, in the axes it was put down in last: carried down to the
/// ground from where the log has the thing, it is where the thing is at `now`.
fn taken_along(n: &NodeRef<'_>, p: Vec3, now: Micros) -> Option<Vec3> {
    let put = n.place()?;
    let (at, turned) = pose_at(n.fields(), (put.position, put.orientation), now);
    let there = at.plus(turned.rotate(p).ok()?).ok()?;
    put.orientation
        .unrotate(there.minus(put.position).ok()?)
        .ok()
}

impl Placed {
    /// The place of each of `bodies` that is in one, as `tree` has it, at world time `now`: read by `points` (the
    /// engine's, from `entries`) where the thing lists none.
    pub fn read(
        &mut self,
        tree: &Tree,
        bodies: impl Iterator<Item = Id>,
        entries: Option<&Arc<Json>>,
        points: Option<&sim::setdown::SlotPoints>,
        now: Micros,
    ) -> Arc<PlacesAt> {
        let same = match (&self.from, entries) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let given = |thing: Id, slot: u64| points.and_then(|f| f(tree, thing, slot));
        let mut at = PlacesAt::new();
        // Each thing met, and whether its places' points can be kept.
        let mut things: BTreeMap<Id, bool> = BTreeMap::new();
        for body in bodies {
            let Some(n) = tree.handle(body).and_then(|h| tree.node(h)) else {
                continue;
            };
            let (Some(node), Some(slot)) = (n.parent(), n.slot()) else {
                continue;
            };
            let Some(thing) = tree.handle(node).and_then(|h| tree.node(h)) else {
                continue;
            };
            // Of one that is under way over the ground the log has where it was put down last, not where it is.
            let goes = under_way(thing.fields());
            let same = *things.entry(node).or_insert_with(|| {
                if same && !goes && self.fields.get(&node) == Some(thing.fields()) {
                    return true;
                }
                self.fields.insert(node, thing.fields().clone());
                false
            });
            at.entry((node, slot)).or_insert_with(|| {
                let frame = Frame {
                    node,
                    slot: Some(slot),
                };
                match self.at.get(&(node, slot)) {
                    Some(&kept) if same && sim::setdown::slot_course(tree, frame).is_none() => kept,
                    _ => {
                        let at = sim::setdown::body_on(tree, frame, Vec3::ZERO, &given, now).ok();
                        match goes {
                            true => at.and_then(|p| taken_along(&thing, p, now)),
                            false => at,
                        }
                    }
                }
            });
        }
        self.fields.retain(|id, _| things.contains_key(id));
        self.from = entries.cloned();
        if *self.at != at {
            self.at = Arc::new(at);
        }
        Arc::clone(&self.at)
    }
}
