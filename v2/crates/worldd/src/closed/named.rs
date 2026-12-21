//! The nodes whose fields name another by its id (#9226): an activity its members, a crew its load, a walker the body
//! it gives way to. Kept beside the sync copy, so that the records an asker's copy may not have as they are (one names
//! a thing hidden from it) are found from the hidden things, not by reading every node's fields.

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Body, Change, Part, TransferRec};
use replica::ids::Id;
use replica::tree::{Handle, Tree};

/// The holders let go of between two sweeps of those no longer in the tree (a removal names only its top node).
const SWEEP: usize = 4096;

/// Which node's fields name which ids, both ways. An id is any id a field holds: a Soul's or an intent's is no node's
/// and is never asked for.
#[derive(Debug, Default)]
pub(super) struct Named {
    of: BTreeMap<Id, BTreeSet<Id>>,
    by: BTreeMap<Id, BTreeSet<Id>>,
    /// Changes followed since the last sweep.
    since: usize,
}

impl Named {
    /// Read from the whole tree, once.
    pub(super) fn new(tree: &Tree) -> Named {
        let mut out = Named::default();
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            todo.extend(tree.children(h).unwrap_or_default());
            out.read(tree, h);
        }
        out
    }

    fn read(&mut self, tree: &Tree, h: Handle) {
        let Some(n) = tree.node(h) else { return };
        let mut ids = BTreeSet::new();
        for v in n.fields().values() {
            replica::unnamed::ids(v, &mut |id| {
                ids.insert(id);
            });
        }
        self.set(n.id(), ids);
    }

    fn set(&mut self, holder: Id, ids: BTreeSet<Id>) {
        if self
            .of
            .get(&holder)
            .map_or(ids.is_empty(), |was| *was == ids)
        {
            return;
        }
        for id in self.of.remove(&holder).into_iter().flatten() {
            if let Some(by) = self.by.get_mut(&id) {
                by.remove(&holder);
                if by.is_empty() {
                    self.by.remove(&id);
                }
            }
        }
        for id in &ids {
            self.by.entry(*id).or_default().insert(holder);
        }
        if !ids.is_empty() {
            self.of.insert(holder, ids);
        }
    }

    /// Follows `part`, applied to `tree`: each node it made or whose fields it wrote is read again.
    pub(super) fn applied(&mut self, tree: &Tree, part: &Part) {
        for e in &part.effects {
            let changes = match &e.body {
                Body::Changes(cs) => cs,
                Body::Transfer(TransferRec::Arrive { carried, .. }) => carried,
                _ => continue,
            };
            for c in changes {
                let node = match &c.change {
                    Change::Create { node, .. }
                    | Change::Set { node, .. }
                    | Change::Rows { node, .. }
                    | Change::Remove { node } => *node,
                    _ => continue,
                };
                self.since += 1;
                match tree.handle(node) {
                    Some(h) => self.read(tree, h),
                    None => self.set(node, BTreeSet::new()),
                }
            }
        }
        if self.since >= SWEEP {
            self.since = 0;
            let gone = |id: &&Id| tree.handle(**id).is_none();
            for id in self.of.keys().filter(gone).copied().collect::<Vec<Id>>() {
                self.set(id, BTreeSet::new());
            }
        }
    }

    /// The nodes of `tree` whose fields name one of `hidden`, themselves not among them.
    pub(super) fn holders(&self, tree: &Tree, hidden: &BTreeSet<Id>) -> BTreeSet<Id> {
        let named = hidden.iter().filter_map(|id| self.by.get(id)).flatten();
        named
            .filter(|h| !hidden.contains(h) && tree.handle(**h).is_some())
            .copied()
            .collect()
    }

    /// Whether it says the same as one read from `tree` now (tests).
    #[cfg(test)]
    pub(super) fn as_read(&self, tree: &Tree) -> bool {
        let fresh = Named::new(tree);
        fresh
            .of
            .iter()
            .all(|(id, ids)| self.of.get(id) == Some(ids))
            && self
                .of
                .keys()
                .all(|id| tree.handle(*id).is_none() || fresh.of.contains_key(id))
    }
}
