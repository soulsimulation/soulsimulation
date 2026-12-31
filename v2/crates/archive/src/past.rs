//! The uploads a world's recorded past needs, noted while its public history is made (`replica::history::uploads`).
//!
//! Every start makes the public history again from the log's first record, or from the archive's closed objects where
//! the log is cut, and a fork's from its base: so every definition that ever named an upload passes here, also one
//! that is long gone, and no stored minute is read to find them. Minutes that were let go (#10378) are no reason to
//! forget a name: a world whose limit is taken away makes them again.

use replica::effects::{Body, Change, ChangeRec, Effect, State, TransferRec};
use replica::encode::Value;
use replica::history::uploads::named_in;
use replica::kinds::defined;
use std::collections::BTreeSet;

/// The names noted so far. They only grow: what was recorded stays recorded.
#[derive(Clone, Default)]
pub struct PastUploads {
    names: BTreeSet<String>,
    /// The records fed did not begin with the world's first, so names may be missing.
    partly: bool,
}

impl PastUploads {
    /// The names a fork's base holds: its first minutes show them.
    pub fn of_base(base: &State) -> PastUploads {
        let mut out = PastUploads::default();
        for node in base.nodes.values() {
            if defined::is_definition(node.kind.as_str())
                && let Some(Value::Bytes(entry)) = node.fields.get(&defined::ENTRY)
            {
                out.names.extend(named_in(entry));
            }
        }
        out
    }

    /// Notes what a part's effects name.
    pub fn feed(&mut self, effects: &[Effect]) {
        for e in effects {
            let changes: &[ChangeRec] = match &e.body {
                Body::Changes(cs) => cs,
                Body::Transfer(TransferRec::Arrive { carried, .. }) => carried,
                _ => continue,
            };
            for c in changes {
                let entry = match &c.change {
                    Change::Create { kind, fields, .. }
                        if defined::is_definition(kind.as_str()) =>
                    {
                        fields.get(&defined::ENTRY)
                    }
                    // Of any kind: a name too many keeps a file, one too few loses it.
                    Change::Set { field, to, .. } if *field == defined::ENTRY => Some(to),
                    _ => None,
                };
                if let Some(Value::Bytes(entry)) = entry {
                    self.names.extend(named_in(entry));
                }
            }
        }
    }

    /// The records did not begin with the world's first: what is noted is never said to be all.
    pub fn began_late(&mut self) {
        self.partly = true;
    }

    /// Every upload the records fed so far name; `None` when they did not begin with the world's first.
    pub fn names(&self) -> Option<&BTreeSet<String>> {
        (!self.partly).then_some(&self.names)
    }
}
