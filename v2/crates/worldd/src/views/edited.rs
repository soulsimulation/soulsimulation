//! A creator's change near a Soul (#8824): what the subscription hub tells a subscriber whose followed body is near
//! things a creator moved, added or removed. A moved table changes no body, so no entry of it reaches a Soul by its
//! interest set; this notice does. It is told only: it is the hub's reading of the log, nothing is written, moved or
//! refused, and a replay of the same parts reads the same notices.
//!
//! - **One per edit.** `sim::edit` writes an edit (an undo and a redo too) as one part under one cause, one effect a
//!   writer: moving forty things is forty entries. A part's consecutive entries with the same creator and cause are
//!   one edit, named by its first entry's sequence, the number an undo names it by (`replica::edit::reverses`).
//! - **What counts.** A `Create` is added, a `Reparent` moved (a creator's move is one), a `Remove` removed (the node
//!   named, not its subtree). A body is left out: its own entries reach the Souls near it already.
//! - **Hidden things** add nothing and are not counted, by the stream's own rules: an entry whose audience is not
//!   everyone (`sim::edit` writes each effect with its node's audience, so a private thing's place, move and removal
//!   all are), and one the closed-container rule keeps to its actor (`closed::Inside::apply_about`).
//! - **Near** is within [`REACH`] of the followed body over the floor they share (`Places::on_floor`): a removed thing
//!   where it was before the removal, a moved one where it was and where it went.
//! - **Bounded.** A notice names at most [`NAMED_MOST`] of the things near the body, moved, then added, then removed,
//!   each in log order, and counts the rest near it: nothing is left out without a count.
//!
//! The item: `{1: 11, 2: first sequence, 3: creator, 4: [moved], 5: [added], 6: [removed], 7: more}`, the lists and
//! `7` there only when not empty or 0.

use std::collections::BTreeMap;

use replica::effects::{Body, Cause, Change, Effect};
use replica::encode::Value;
use replica::ids::Id;

use super::interest::Places;
use crate::words::CIRCLE_REACH_MM;

/// How near a creator's change must be to the followed body to be told, µm: the reach a circle hears in.
pub const REACH: i64 = (CIRCLE_REACH_MM as i64) * 1_000;
/// The most ids a notice names; the rest near the body are counted.
pub const NAMED_MOST: usize = 16;

/// What was done to a thing, by the notice's field that lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum How {
    Moved = 4,
    Added = 5,
    Removed = 6,
}

/// A place over a floor: the floor node and where on it (x, z µm).
type At = (Id, [i64; 2]);

struct Thing {
    id: Id,
    how: How,
    /// Where it was and is, as far as either is known: near when any is.
    at: Vec<At>,
}

struct Edit {
    creator: Id,
    cause: Cause,
    first: u64,
    things: Vec<Thing>,
}

/// The edits of one part, in log order.
#[derive(Default)]
pub struct Edits(Vec<Edit>);

/// The places of the things entry `e` moves or removes, read before it is applied to `places`; bodies left out.
pub fn before(places: &Places, e: &Effect) -> BTreeMap<Id, Option<At>> {
    let Body::Changes(cs) = &e.body else {
        return BTreeMap::new();
    };
    cs.iter()
        .filter_map(|c| match &c.change {
            Change::Reparent { node, .. } | Change::Remove { node } => Some(*node),
            _ => None,
        })
        .filter(|n| !places.is_body(*n))
        .map(|n| (n, places.on_floor(n)))
        .collect()
}

impl Edits {
    /// Notes creator `creator`'s entry `e`, applied to `places` now, with what [`before`] read: `shown` false when it
    /// is hidden (private, or kept to its actor), which still opens or continues its edit but names nothing.
    pub fn note(
        &mut self,
        creator: Id,
        e: &Effect,
        was: &BTreeMap<Id, Option<At>>,
        shown: bool,
        places: &Places,
    ) {
        let cause = e.envelope.cause;
        if !self
            .0
            .last()
            .is_some_and(|l| l.creator == creator && l.cause == cause)
        {
            self.0.push(Edit {
                creator,
                cause,
                first: e.envelope.sequence,
                things: Vec::new(),
            });
        }
        let (Body::Changes(cs), true) = (&e.body, shown) else {
            return;
        };
        let edit = self.0.last_mut().expect("pushed above");
        for c in cs {
            let thing = match &c.change {
                Change::Create { node, .. } if !places.is_body(*node) => Thing {
                    id: *node,
                    how: How::Added,
                    at: places.on_floor(*node).into_iter().collect(),
                },
                Change::Reparent { node, .. } if was.contains_key(node) => Thing {
                    id: *node,
                    how: How::Moved,
                    at: was[node]
                        .into_iter()
                        .chain(places.on_floor(*node))
                        .collect(),
                },
                Change::Remove { node } if was.contains_key(node) => Thing {
                    id: *node,
                    how: How::Removed,
                    at: was[node].into_iter().collect(),
                },
                _ => continue,
            };
            edit.things.push(thing);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|e| e.things.is_empty())
    }

    /// For a subscriber whose followed bodies stand at `bodies`: each edit with a thing near any of them, by its place
    /// in the part, and those things by theirs in the edit, in log order. Many subscribers share a set, and so the
    /// notice's bytes ([`Edits::notice`]).
    pub fn near(&self, bodies: &[At]) -> Vec<(usize, Vec<usize>)> {
        if bodies.is_empty() {
            return Vec::new();
        }
        let r2 = i128::from(REACH) * i128::from(REACH);
        let near = |at: &At| {
            bodies.iter().any(|(n, p)| {
                let (dx, dz) = (i128::from(at.1[0] - p[0]), i128::from(at.1[1] - p[1]));
                *n == at.0 && dx * dx + dz * dz <= r2
            })
        };
        self.0
            .iter()
            .enumerate()
            .filter_map(|(i, edit)| {
                let told: Vec<usize> = (0..edit.things.len())
                    .filter(|&t| edit.things[t].at.iter().any(near))
                    .collect();
                (!told.is_empty()).then_some((i, told))
            })
            .collect()
    }

    /// The notice of edit `edit` naming its things `told` ([`Edits::near`]): moved, then added, then removed, each in
    /// log order, at most [`NAMED_MOST`], and how many more.
    pub fn notice(&self, edit: usize, told: &[usize]) -> Value {
        let edit = &self.0[edit];
        let mut things: Vec<&Thing> = told.iter().map(|&t| &edit.things[t]).collect();
        // A stable sort: log order within each list.
        things.sort_by_key(|t| t.how);
        let more = things.len().saturating_sub(NAMED_MOST);
        let mut v: BTreeMap<u64, Value> = BTreeMap::from([
            (1, Value::Uint(11)),
            (2, Value::Uint(edit.first)),
            (3, edit.creator.to_value()),
        ]);
        for t in things.into_iter().take(NAMED_MOST) {
            match v
                .entry(t.how as u64)
                .or_insert_with(|| Value::Array(Vec::new()))
            {
                Value::Array(ids) => ids.push(t.id.to_value()),
                _ => unreachable!("fields 4 to 6 are lists"),
            }
        }
        if more > 0 {
            v.insert(7, Value::Uint(more as u64));
        }
        Value::Map(v)
    }
}

#[cfg(test)]
#[path = "edited_tests.rs"]
mod tests;
