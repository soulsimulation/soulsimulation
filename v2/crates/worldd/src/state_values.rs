//! A creator's edit gives a thing's state only values that its kind's entry says it takes (#9928,
//! [`replica::kinds::state`]), judged here before the edit's other checks, on the operations as they were sent.
//!
//! - **An edit that is one `Set`** is a creator giving one value: a wrong one is refused `state.value`, saying what the
//!   field takes, as the creator's client refuses it before it sends one.
//! - **Every other edit is never refused for it.** On the wire nothing tells an import, a clone, a saved batch and a
//!   thing placed by hand apart: each is a list of operations, a clone of one thing being one `Place`. Refusing one
//!   would leave an import undone over one old value. So a wrong value is brought to one the field takes, and the
//!   receipt says what became of it.
//!
//! Only what the edit brings is judged, never what the world holds already: an edit of a thing whose state is out of
//! its limits is taken as before. A thing's entry is the one it borrows (`tree::F_BORROWS`), else its kind's own, a
//! creator's kind's record with the ones this batch defines among them. A world's history is effects, which never come
//! this way, and neither do an undo or a redo.

use std::collections::BTreeMap;
use std::sync::Arc;

use replica::edit::{Edit, Op, Ref, Refused};
use replica::encode::Value;
use replica::intents::answer_detail;
use replica::kinds::defined::{self, Defined};
use replica::kinds::state::{self, Wrong};
use replica::rules::json::Value as Json;
use replica::tree::{F_BORROWS, Tree};
use replica::world_model::plain;

/// The refusal of a value its field does not take.
pub const WRONG: &str = "state.value";
/// What a receipt names beside its words when values were brought to ones their fields take.
pub const BROUGHT: &str = "souls:state-value";
/// The most different values that a receipt's words name; the rest are counted.
const SAID_MOST: usize = 8;

/// The entries of the kinds an edit's things are of.
struct Entries<'a> {
    boot: &'a Json,
    tree: &'a Tree,
    /// The creator's kinds asked for so far, by full name, the batch's own first; none for a name that is no such kind.
    own: BTreeMap<String, Option<Arc<Defined>>>,
}

impl Entries<'_> {
    /// `judge` on the entry of a thing of `kind` that borrows `borrows`, found as the acts find it: the library's of the
    /// name it borrows, else of its kind's; with none there, its kind's own, a creator's.
    fn on<T>(
        &mut self,
        kind: &str,
        borrows: Option<&str>,
        judge: impl FnOnce(&Json) -> Option<T>,
    ) -> Option<T> {
        if let Some(entry) = self.boot.get(plain(borrows.unwrap_or(kind))) {
            return judge(entry);
        }
        if !self.own.contains_key(kind) {
            let found = defined::defined_named(self.tree, kind);
            self.own.insert(kind.to_owned(), found);
        }
        judge(&self.own[kind].as_ref()?.entry)
    }
}

/// The entry a thing's fields say that it borrows.
fn borrowed(fields: &BTreeMap<u64, Value>) -> Option<String> {
    match fields.get(&F_BORROWS) {
        Some(Value::Text(t)) => Some(t.as_str().to_owned()),
        _ => None,
    }
}

/// Judges every state value `edit` brings on the world's `tree`, whose boot kinds' entries are `boot`: refuses a single
/// set of a wrong one, and brings any other to a value its field takes. What became of those, in words; none when
/// every value is one its field takes.
pub fn judged(edit: &mut Edit, boot: &Json, tree: &Tree) -> Result<Option<String>, Refused> {
    let single = matches!(edit.ops.as_slice(), [Op::Set { .. }]);
    let own = edit
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Place { kind, fields, .. } if defined::is_definition(kind.as_str()) => {
                let Some(Value::Bytes(b)) = fields.get(&defined::ENTRY) else {
                    return None;
                };
                let d = defined::read_new(b, &|_| false).ok()?;
                Some((d.full.clone(), Some(Arc::new(d))))
            }
            _ => None,
        })
        .collect();
    let mut entries = Entries { boot, tree, own };
    // The kind and the borrowed entry of each thing that the batch places or gives another entry.
    let mut things: BTreeMap<Ref, (String, Option<String>)> = BTreeMap::new();
    // Each thing said, and how many values it was said of.
    let mut brought: Vec<(String, usize)> = Vec::new();
    let mut say = |wrong: Wrong, to: &mut Value| {
        let words = wrong.brought();
        *to = wrong.instead;
        match brought.iter_mut().find(|(said, _)| *said == words) {
            Some((_, times)) => *times += 1,
            None => brought.push((words, 1)),
        }
    };
    for (i, op) in edit.ops.iter_mut().enumerate() {
        match op {
            Op::Place {
                name, kind, fields, ..
            } => {
                let borrows = borrowed(fields);
                for (n, to) in fields.iter_mut() {
                    let wrong = entries.on(kind.as_str(), borrows.as_deref(), |entry| {
                        state::wrong(entry, *n, to)
                    });
                    if let Some(wrong) = wrong {
                        say(wrong, to);
                    }
                }
                things.insert(Ref::New(*name), (kind.as_str().to_owned(), borrows));
            }
            Op::Set { node, field, to } => {
                if !things.contains_key(node) {
                    let Ref::Node(id) = node else { continue };
                    // One that is not there is refused by the edit's own check.
                    let Some(n) = tree.handle(*id).and_then(|h| tree.node(h)) else {
                        continue;
                    };
                    let of = (n.kind().as_str().to_owned(), borrowed(n.fields()));
                    things.insert(*node, of);
                }
                let Some((kind, borrows)) = things.get_mut(node) else {
                    continue;
                };
                if *field == F_BORROWS {
                    *borrows = match to {
                        Value::Text(t) => Some(t.as_str().to_owned()),
                        _ => None,
                    };
                    continue;
                }
                let wrong = entries.on(kind, borrows.as_deref(), |entry| {
                    state::wrong(entry, *field, to)
                });
                match wrong {
                    Some(wrong) if single => {
                        return Err(Refused {
                            op: Some(i),
                            name: WRONG,
                            detail: wrong.refusal(),
                        });
                    }
                    Some(wrong) => say(wrong, to),
                    None => {}
                }
            }
            _ => {}
        }
    }
    if brought.is_empty() {
        return Ok(None);
    }
    let more: usize = brought.iter().skip(SAID_MOST).map(|(_, times)| times).sum();
    let mut said: Vec<String> = brought
        .into_iter()
        .take(SAID_MOST)
        .filter_map(|(words, times)| {
            let words = answer_detail(&words)?;
            Some(match times {
                1 => words,
                _ => format!("{words} ({times} times)"),
            })
        })
        .collect();
    if more > 0 {
        said.push(format!("and {more} more"));
    }
    Ok(Some(said.join("; ")))
}
