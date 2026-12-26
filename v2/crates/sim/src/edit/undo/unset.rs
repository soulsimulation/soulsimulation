//! What a node's field reads the same with as with none (#9876). A world can change a field but never take one away
//! (T6 has no unset, and a build that did not know one would refuse the log), so an undo of a field's first value
//! writes this one, and what an undo compares (`super::left`) counts a field that holds it as absent.
//!
//! - **The engine's own fields** say theirs: `replica::edit::claims::neutral`, and on the world's root
//!   `replica::sky::unset_on_world`.
//! - **A state of a thing's kind** is its default in the kind's entry: a place writes none of them, and every reader
//!   takes the default for one that is not there. The entry is the one the readers find: the world's, by the name the
//!   thing borrows (field 27) or its kind's, which stays the same while the world runs; else the record of the
//!   creator's kind, by its full name, so each thing keeps the default of the revision it was placed with. A timed
//!   state's is its default's three numbers as they are. A schedule, and a text whose default is the kind's own words,
//!   have no such value: nothing stores one.

use crate::forms::amounts::F_ENTRY;
use replica::encode::{Name, Value};
use replica::kinds::defined;
use replica::rules::json::Value as J;
use replica::tree::{NodeRef, Tree};
use replica::world_model::plain;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A kind's states by number, each with its default as a node holds it.
pub(super) type Defaults = BTreeMap<u64, Value>;

/// The defaults of the states of every kind the world's entries give, by the entries' names (the module's notes).
#[derive(Debug, Default)]
pub struct States(BTreeMap<String, Arc<Defaults>>);

impl States {
    /// Read from the world's `entries` (`{kind: entry}`).
    pub fn of(entries: &J) -> States {
        let entries = entries.obj().unwrap_or(&[]).iter();
        States(
            entries
                .map(|(kind, entry)| (kind.clone(), Arc::new(defaults(entry))))
                .collect(),
        )
    }
}

/// The states of one entry that have a default a node can hold.
pub(super) fn defaults(entry: &J) -> Defaults {
    let held = |f: &J| match (f.get("type").and_then(J::str)?, f.get("default")?) {
        // No words yet: no reference, as a text set to nothing holds.
        ("text", J::Null) => Some(Value::Map(BTreeMap::new())),
        ("text" | "schedule" | "timed", _) => None,
        (_, d) => skills::form_runner::default_value(entry, f, d).ok(),
    };
    let timed = crate::timed::timed_of(entry).into_iter();
    let state = entry.get("state").and_then(J::obj).unwrap_or(&[]).iter();
    state
        .filter_map(|(_, f)| match f.get("n")? {
            J::Int(n) => Some((u64::try_from(*n).ok()?, held(f)?)),
            _ => None,
        })
        .chain(timed.map(|(n, d)| (n, d.default.to_value())))
        .collect()
}

/// The fields' values that read as none on one tree. What it finds of a creator's kind it keeps, so a batch of many
/// things of one kind reads its record once.
pub(super) struct Unset<'a> {
    pub(super) tree: &'a Tree,
    states: &'a States,
    defined: RefCell<BTreeMap<Name, Arc<Defaults>>>,
}

impl<'a> Unset<'a> {
    pub(super) fn on(tree: &'a Tree, states: &'a States) -> Unset<'a> {
        Unset {
            tree,
            states,
            defined: RefCell::default(),
        }
    }

    /// The states of `n`'s kind, by the entry its readers find.
    fn states_of(&self, n: &NodeRef<'_>) -> Arc<Defaults> {
        let entry = match n.fields().get(&F_ENTRY) {
            Some(Value::Text(e)) => plain(e.as_str()),
            _ => plain(n.kind().as_str()),
        };
        if let Some(found) = self.states.0.get(entry) {
            return Arc::clone(found);
        }
        let mut defined = self.defined.borrow_mut();
        let found = defined.entry(n.kind().clone()).or_insert_with(|| {
            let record = defined::defined_named(self.tree, n.kind().as_str());
            Arc::new(record.map(|d| defaults(&d.entry)).unwrap_or_default())
        });
        Arc::clone(found)
    }

    /// The value each field of `n` reads as none with; none for a field that has no such value.
    pub(super) fn of(&self, n: &NodeRef<'_>) -> impl Fn(u64) -> Option<Value> + use<> {
        let states = self.states_of(n);
        let root = n.parent().is_none();
        move |k| {
            replica::edit::claims::neutral(k)
                .or_else(|| replica::sky::unset_on_world(k).filter(|_| root))
                .or_else(|| states.get(&k).cloned())
        }
    }
}
