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
//!   all are), one the closed-container rule keeps to its actor (`closed::Inside::apply_about`), and a thing under a
//!   private node at any depth (a public lamp in a private room: [`Private`]), so a notice never tells that a private
//!   place is near.
//! - **Each thing once an edit:** placed then moved is added, moved twice moved, placed then removed nothing.
//! - **Near** is within [`REACH`] of the followed body over the floor they share (`Places::on_floor`): a removed thing
//!   where it was before the removal, a moved one where it was and where it went.
//! - **Bounded.** A notice names at most [`NAMED_MOST`] of the things near the body, moved, then added, then removed,
//!   each in log order, and counts the rest near it: nothing is left out without a count.
//!
//! The item: `{1: 11, 2: first sequence, 3: creator, 4: [moved], 5: [added], 6: [removed], 7: more}`, the lists and
//! `7` there only when not empty or 0.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Body, Cause, Change, Effect, TransferRec};
use replica::encode::Value;
use replica::ids::Id;
use replica::tree::Tree;
use replica::world_model::Audience;

use super::interest::Places;
use crate::words::CIRCLE_REACH_MM;

/// How near a creator's change must be to the followed body to be told, µm: the reach a circle hears in.
pub const REACH: i64 = (CIRCLE_REACH_MM as i64) * 1_000;
/// The most ids a notice names; the rest near the body are counted.
pub const NAMED_MOST: usize = 16;
/// How far up a node's parents are read for a private one: deeper than any world nests.
const DEPTH_MOST: usize = 64;

/// What was done to a thing, by the notice's field that lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum How {
    Moved = 4,
    Added = 5,
    Removed = 6,
}

impl How {
    /// What a thing changed twice in one edit was: added then moved is added, added then removed nothing to tell (None),
    /// moved then removed removed, and removed then placed again added.
    fn then(self, now: How) -> Option<How> {
        match (self, now) {
            (How::Added, How::Removed) => None,
            (How::Added, _) | (How::Removed, How::Added) => Some(How::Added),
            (_, now) => Some(now),
        }
    }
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
    /// Each thing's place in `things`, so one changed twice is one (#8824 R96).
    index: BTreeMap<Id, usize>,
    /// The box around its things' places on each floor: (x, z) least and most, µm.
    bounds: BTreeMap<Id, [[i64; 2]; 2]>,
}

/// The edits of one part, in log order.
#[derive(Default)]
pub struct Edits(Vec<Edit>);

/// Which nodes are private (their audience is not everyone), and every node's parent, from the world as built and then
/// the log (#8824 R96): a public thing under a private one (a lamp in a private room) is no one's news either, nor is the
/// private room's being near.
#[derive(Default)]
pub struct Private {
    private: BTreeSet<Id>,
    parent: BTreeMap<Id, Id>,
    children: BTreeMap<Id, BTreeSet<Id>>,
    /// Each transfer in flight, the node it moves and the parent it left (#9105, as `closed::Inside` keeps them): a
    /// refused one goes back where it was, and one the other zone confirms is gone from here.
    transfers: BTreeMap<Id, (Id, Option<Id>)>,
}

impl Private {
    fn set_parent(&mut self, node: Id, parent: Option<Id>) {
        if let Some(old) = self.parent.remove(&node)
            && let Some(c) = self.children.get_mut(&old)
        {
            c.remove(&node);
            if c.is_empty() {
                self.children.remove(&old);
            }
        }
        if let Some(p) = parent {
            self.parent.insert(node, p);
            self.children.entry(p).or_default().insert(node);
        }
    }

    /// Lets go of `node` and everything under it.
    fn forget(&mut self, node: Id) {
        let mut todo = vec![node];
        while let Some(n) = todo.pop() {
            todo.extend(self.children.remove(&n).into_iter().flatten());
            self.private.remove(&n);
            if let Some(p) = self.parent.remove(&n)
                && let Some(c) = self.children.get_mut(&p)
            {
                c.remove(&n);
                if c.is_empty() {
                    self.children.remove(&p);
                }
            }
        }
    }

    /// The world as built.
    pub fn seed(&mut self, tree: &Tree) {
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            let Some(n) = tree.node(h) else { continue };
            if n.audience() != Audience::Everyone {
                self.private.insert(n.id());
            }
            self.set_parent(n.id(), n.parent());
            todo.extend(tree.children(h).unwrap_or_default());
        }
    }

    /// Follows one entry of the log.
    pub fn apply(&mut self, e: &Effect) {
        match &e.body {
            Body::Changes(cs) => {
                for c in cs {
                    match &c.change {
                        Change::Create {
                            node,
                            pose,
                            audience,
                            ..
                        } => {
                            if *audience != Audience::Everyone {
                                self.private.insert(*node);
                            }
                            self.set_parent(*node, Some(pose.frame.node));
                        }
                        Change::Reparent { node, pose, .. } => {
                            self.set_parent(*node, Some(pose.frame.node))
                        }
                        Change::Remove { node } => self.forget(*node),
                        _ => {}
                    }
                }
            }
            Body::Transfer(TransferRec::Leave {
                transfer,
                node,
                pose,
                ..
            }) => {
                let from = self.parent.get(node).copied();
                self.set_parent(*node, Some(pose.frame.node));
                self.transfers.insert(*transfer, (*node, from));
            }
            // The other zone has it: the subtree is gone from here.
            Body::Transfer(TransferRec::Settle { transfer }) => {
                if let Some((node, _)) = self.transfers.remove(transfer) {
                    self.forget(node);
                }
            }
            // The arrive was refused: the subtree is back where it was, in a private room if it left one.
            Body::Transfer(TransferRec::Return { transfer, .. }) => {
                if let Some((node, from)) = self.transfers.remove(transfer) {
                    self.set_parent(node, from);
                }
            }
            Body::Transfer(TransferRec::Arrive { transfer, carried }) => {
                self.transfers.remove(transfer);
                for c in carried {
                    if let Change::Create {
                        node,
                        pose,
                        audience,
                        ..
                    } = &c.change
                    {
                        if *audience != Audience::Everyone {
                            self.private.insert(*node);
                        }
                        self.set_parent(*node, Some(pose.frame.node));
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether `node` or a node above it is private. Closed, never open, on a doubt: a chain deeper than any world's is.
    pub fn hides(&self, node: Id) -> bool {
        if self.private.is_empty() {
            return false;
        }
        let mut at = node;
        for _ in 0..DEPTH_MOST {
            if self.private.contains(&at) {
                return true;
            }
            match self.parent.get(&at) {
                Some(p) => at = *p,
                None => return false,
            }
        }
        true
    }
}

/// The places of the things entry `e` moves or removes, read before it is applied to `places`, and whether each is
/// under a private node then; bodies left out.
pub fn before(places: &Places, private: &Private, e: &Effect) -> BTreeMap<Id, (Option<At>, bool)> {
    let Body::Changes(cs) = &e.body else {
        return BTreeMap::new();
    };
    cs.iter()
        .filter_map(|c| match &c.change {
            Change::Reparent { node, .. } | Change::Remove { node } => Some(*node),
            _ => None,
        })
        .filter(|n| !places.is_body(*n))
        .map(|n| (n, (places.on_floor(n), private.hides(n))))
        .collect()
}

/// A notice for one subscriber: its edit, the things it names (at most [`NAMED_MOST`]) and how many more near it.
pub type Told = (usize, Vec<usize>, u64);

impl Edits {
    /// Notes creator `creator`'s entry `e`, applied to `places` and `private` now, with what [`before`] read: `shown`
    /// false when the entry is hidden (private, or kept to its actor), which still opens or continues its edit but
    /// names nothing. A thing under a private node names nothing either.
    pub fn note(
        &mut self,
        creator: Id,
        e: &Effect,
        was: &BTreeMap<Id, (Option<At>, bool)>,
        shown: bool,
        places: &Places,
        private: &Private,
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
                index: BTreeMap::new(),
                bounds: BTreeMap::new(),
            });
        }
        let (Body::Changes(cs), true) = (&e.body, shown) else {
            return;
        };
        let edit = self.0.last_mut().expect("pushed above");
        for c in cs {
            let (id, how, at) = match &c.change {
                Change::Create { node, .. } if !places.is_body(*node) && !private.hides(*node) => (
                    *node,
                    How::Added,
                    places.on_floor(*node).into_iter().collect(),
                ),
                Change::Reparent { node, .. }
                    if was.get(node).is_some_and(|w| !w.1) && !private.hides(*node) =>
                {
                    (
                        *node,
                        How::Moved,
                        was[node]
                            .0
                            .into_iter()
                            .chain(places.on_floor(*node))
                            .collect::<Vec<At>>(),
                    )
                }
                Change::Remove { node } if was.get(node).is_some_and(|w| !w.1) => {
                    (*node, How::Removed, was[node].0.into_iter().collect())
                }
                _ => continue,
            };
            for (n, p) in &at {
                let b = edit.bounds.entry(*n).or_insert([*p, *p]);
                b[0] = [b[0][0].min(p[0]), b[0][1].min(p[1])];
                b[1] = [b[1][0].max(p[0]), b[1][1].max(p[1])];
            }
            match edit.index.get(&id) {
                // Changed again in the same edit: one thing, as it ended, near where it was and is.
                Some(&i) => match edit.things[i].how.then(how) {
                    Some(h) => {
                        let t = &mut edit.things[i];
                        t.how = h;
                        for a in at {
                            if !t.at.contains(&a) {
                                t.at.push(a);
                            }
                        }
                    }
                    None => {
                        edit.things.remove(i);
                        edit.index.remove(&id);
                        for v in edit.index.values_mut() {
                            if *v > i {
                                *v -= 1;
                            }
                        }
                    }
                },
                None => {
                    edit.index.insert(id, edit.things.len());
                    edit.things.push(Thing { id, how, at });
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|e| e.things.is_empty())
    }

    /// For a subscriber whose followed bodies stand at `bodies`: each edit with a thing near any of them, the things it
    /// names (moved, then added, then removed, each in log order, at most [`NAMED_MOST`], by their place in the edit)
    /// and how many more are near. Read in one pass a kind, with no sort. Many subscribers share one, and so its bytes
    /// ([`Edits::notice`]).
    pub fn near(&self, bodies: &[At]) -> Vec<Told> {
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
        let mut out = Vec::new();
        for (i, edit) in self.0.iter().enumerate() {
            // An edit wholly out of reach of every followed body, by the box around its places on each floor, is passed
            // over without a look at its things: a Soul far from a large edit costs one compare a floor.
            if !edit.bounds.iter().any(|(n, [lo, hi])| {
                bodies.iter().any(|(m, p)| {
                    let dx = i128::from((lo[0] - p[0]).max(p[0] - hi[0]).max(0));
                    let dz = i128::from((lo[1] - p[1]).max(p[1] - hi[1]).max(0));
                    m == n && dx * dx + dz * dz <= r2
                })
            }) {
                continue;
            }
            // One pass: the first of each kind in log order, enough to fill the notice, and how many are near.
            let (mut first, mut near_n): ([Vec<usize>; 3], usize) = Default::default();
            for (t, thing) in edit.things.iter().enumerate() {
                if thing.at.iter().any(near) {
                    near_n += 1;
                    let list = &mut first[thing.how as usize - How::Moved as usize];
                    if list.len() < NAMED_MOST {
                        list.push(t);
                    }
                }
            }
            let named: Vec<usize> = first.into_iter().flatten().take(NAMED_MOST).collect();
            if !named.is_empty() {
                let more = (near_n - named.len()) as u64;
                out.push((i, named, more));
            }
        }
        out
    }

    /// The notice [`Edits::near`] read for a subscriber: `{1: 11, 2: first, 3: creator, 4..6: ids, 7: more}`.
    pub fn notice(&self, (edit, named, more): &Told) -> Value {
        let edit = &self.0[*edit];
        let mut v: BTreeMap<u64, Value> = BTreeMap::from([
            (1, Value::Uint(11)),
            (2, Value::Uint(edit.first)),
            (3, edit.creator.to_value()),
        ]);
        for &t in named {
            let t = &edit.things[t];
            match v
                .entry(t.how as u64)
                .or_insert_with(|| Value::Array(Vec::new()))
            {
                Value::Array(ids) => ids.push(t.id.to_value()),
                _ => unreachable!("fields 4 to 6 are lists"),
            }
        }
        if *more > 0 {
            v.insert(7, Value::Uint(*more));
        }
        Value::Map(v)
    }
}

#[cfg(test)]
#[path = "edited_tests.rs"]
mod tests;
