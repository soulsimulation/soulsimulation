//! Locked doors (#11442): a shut door that its entry lets nobody open just then stops whoever may not undo that.
//!
//! The world says which doors are locked, who may undo each and what to tell the others ([`Locks`]); it reads that from
//! the entries, whatever the kind. The walkers' map says which way each keeps out ([`crate::routes::locked`]): a lock
//! never keeps anybody in. A route goes round a locked door or is refused [`DOOR_LOCKED`], and a walker that comes to one
//! locked since is planned again from there ([`crate::walk::town::Town::may_pass`]).

use replica::ids::Id;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The refusal of a walk that has no way but through a locked door.
pub const DOOR_LOCKED: &str = "walk.door-locked";

/// A locked door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    /// Who may undo it, and so walks through.
    pub keys: BTreeSet<Id>,
    /// What to tell whoever may not: the entry's own words, or none.
    pub says: Option<Arc<str>>,
}

/// The locked doors of a world, by door.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locks(pub BTreeMap<Id, Lock>);

impl Locks {
    /// What a walker is told of the locked door `door`: which it is and what to do, never who is behind it or whose it is.
    pub fn words(&self, door: Id) -> String {
        let says = self.0.get(&door).and_then(|l| l.says.as_deref());
        format!(
            "door {} is locked; next: {}",
            replica::world_model::show(door),
            says.unwrap_or("walk somewhere else, or ask somebody inside to open it")
        )
    }
}
