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
//!
//! The same words say when a house comes without its rooms: a place under a build claim brings no parts of its kind's
//! plan ([`crate::buildsafe::with_buildings`]), and the answer alone would say that it was built.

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

/// The kinds of the places in `edit` that stand as shells, by plain name, each once: their entry has a plan
/// (`building`), and an edit under a build claim brings none of its floors, rooms and doors. One whose solids the edit
/// gives, or in which it places a floor, is as its sender made it.
fn shells(edit: &Edit, entries: &mut Entries) -> Vec<String> {
    if edit.claim.is_none() {
        return Vec::new();
    }
    let floored = |name: u64| {
        edit.ops.iter().any(|op| {
            matches!(op, Op::Place { kind, parent: Ref::New(p), .. }
                if *p == name && plain(kind.as_str()) == import_eden::FLOOR)
        })
    };
    let mut out: Vec<String> = Vec::new();
    for op in &edit.ops {
        let Op::Place {
            name, kind, fields, ..
        } = op
        else {
            continue;
        };
        if fields.contains_key(&import_eden::F_SOLIDS) || floored(*name) {
            continue;
        }
        let planned = entries.on(kind.as_str(), borrowed(fields).as_deref(), |e| {
            e.get("building").map(|_| ())
        });
        let kind = plain(kind.as_str()).to_owned();
        if planned.is_some() && !out.contains(&kind) {
            out.push(kind);
        }
    }
    out
}

/// What the answer says of `kinds` that stand as shells, and what to do.
fn shells_said(kinds: &[String]) -> Option<String> {
    if kinds.is_empty() {
        return None;
    }
    let more = match kinds.len() {
        0..=2 => String::new(),
        n => format!(" and {} more", n - 2),
    };
    Some(format!(
        "{}{more}: only a shell was built, with no floor, rooms or doors: an edit under a build claim brings none. For a \
         whole house the world's creator removes it and places it again under no claim",
        kinds[..kinds.len().min(2)].join(", ")
    ))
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
    let shells = shells_said(&shells(edit, &mut entries));
    if brought.is_empty() {
        return Ok(shells);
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
    said.extend(shells);
    Ok(Some(said.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::edit::Spot;
    use replica::encode::Name;
    use replica::ids::{Id, Scope};
    use replica::pose::{Quat, Support, Vec3};

    /// A house placed under a build claim is said to be a shell, once for its kind, and nothing is said of one placed
    /// under none, of one that brings its own floor, nor of a thing with no plan.
    #[test]
    fn a_house_that_comes_without_its_rooms_is_said() {
        let im = import_eden::load(&testworld::generate(1, 0).expect("the test world").text)
            .expect("the test world loads");
        let id = |n: u64| Id::new(Scope([0x11; 16]), n).expect("an id");
        let boot = replica::rules::json::parse(
            r#"{"eden:hut":{"kind":"eden:hut","building":{}},"eden:cup":{"kind":"eden:cup"}}"#,
        )
        .expect("entries");
        let place = |name: u64, kind: &str, parent: Ref| Op::Place {
            name,
            kind: Name::new(kind).expect("a name"),
            parent,
            at: Spot {
                slot: None,
                position: Vec3::new(0, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: replica::world_model::Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let ground = Ref::Node(im.nodes["ground"]);
        let hut = |n: u64| place(n, "eden:hut@1220ab", ground);
        let said = |claim: Option<&str>, ops: Vec<Op>| {
            let mut edit = Edit {
                claim: claim.map(|c| Name::new(c).expect("a claim")),
                intent: id(1),
                actor: replica::effects::Actor::Creator(id(2)),
                planned: 0,
                ops,
            };
            judged(&mut edit, &boot, &im.tree).expect("judged")
        };
        let words = said(Some("claim:a"), vec![hut(1), hut(2)]).expect("a shell is said");
        assert!(
            words.starts_with("eden:hut: only a shell was built"),
            "{words}"
        );
        assert!(
            words.len() <= replica::intents::DETAIL_MOST,
            "{}",
            words.len()
        );
        assert_eq!(said(None, vec![hut(1)]), None);
        let floor = place(2, "eden:floor@1220ab", Ref::New(1));
        assert_eq!(said(Some("claim:a"), vec![hut(1), floor]), None);
        let cup = place(1, "eden:cup@1220ab", ground);
        assert_eq!(said(Some("claim:a"), vec![cup]), None);
    }
}
