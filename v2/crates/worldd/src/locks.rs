//! #11442: which doors of the walkers' map are locked, and who may undo each, read from their entries.
//!
//! - **Locked** is a door that no form of its entry opens just then, because each needs another field to say something
//!   else (`"locked", "is": false`). It stands shut, or open only for whoever walks through ([`F_IN_PASSING`]). What
//!   keeps it is any such field: no kind and no field is named. A form with a need this reads no field from says nothing.
//! - **Who may undo it** is whom the entry lets set each such field back: the form's `who`, and its needs of a link of
//!   the actor's (`keeper`). A door that anybody may undo keeps nobody out. One that somebody could undo only with
//!   something else (a key in the hand) is undone by that act first.
//!
//! It is read when a door comes to the map, or an effect sets a field of it; who may undo a locked one again when a link
//! of it, or of a body to its Soul, is made or ended, when anything is given to somebody (#11537), and when what the door
//! is in comes to another place. A tick that does none of these reads nothing.

use crate::acts::entry_as_written;
use crate::passing::{self, list, opener, says, word};
use replica::effects::{Body, Change, Effect, TransferRec};
use replica::ids::Id;
use replica::kinds::{defined, parts};
use replica::rules::json::Value as Json;
use replica::tree::{NodeRef, Tree};
use replica::who_may::{F_ACCESS, F_OWNER, owner_by_mark};
use replica::world_model::plain;
use sim::links::F_IN_PASSING;
use sim::links::locks::{Lock, Locks};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const BODY_OF: &str = "souls:body-of";
/// The most of an entry's words a refusal carries, bytes: with the door's name it fits a receipt.
const SAYS_MOST: usize = 160;

/// The locked doors, kept as the world changes.
#[derive(Default)]
pub(crate) struct Locking {
    /// The doors read, and those to read again.
    known: BTreeSet<Id>,
    due: BTreeSet<Id>,
    /// The links that say who may undo a locked door.
    links: BTreeMap<Id, BTreeSet<Id>>,
    locks: Arc<Locks>,
}

impl Locking {
    /// Notes what a tick's committed effects changed of the doors.
    pub(crate) fn committed(&mut self, tree: &Tree, effects: &[Effect]) {
        for e in effects {
            let changes = match &e.body {
                Body::Changes(changes) => changes,
                Body::Transfer(TransferRec::Arrive { carried, .. }) => carried,
                Body::Transfer(TransferRec::Leave { node, .. }) => {
                    self.moved(tree, *node);
                    continue;
                }
                _ => continue,
            };
            for c in changes {
                match &c.change {
                    Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
                        if [F_OWNER, F_ACCESS].contains(field) {
                            // Whose a thing is says whose the doors in it are.
                            self.due.extend(self.known.iter().copied());
                        } else if self.known.contains(node) {
                            self.due.insert(*node);
                        } else if *field == defined::ENTRY
                            && passing::node(tree, *node)
                                .is_some_and(|n| n.kind().as_str() == defined::kind().0)
                        {
                            // A creator's own entry may be any door's.
                            self.due.extend(self.known.iter().copied());
                        }
                    }
                    Change::Link { ty, ends, .. } => {
                        if plain(ty.as_str()) == BODY_OF {
                            self.due.extend(self.locks.0.keys().copied());
                        }
                        // Also one that keeps nobody out until somebody keeps it.
                        let doors = ends.iter().filter(|e| self.known.contains(e));
                        self.due.extend(doors.copied());
                    }
                    Change::Unlink { link } => {
                        let of = self.links.iter().filter(|(_, l)| l.contains(link));
                        self.due.extend(of.map(|(door, _)| *door));
                    }
                    _ => {}
                }
            }
        }
    }

    /// `node` came to be in something else: the doors in it are read again, for what is round them may be somebody's.
    fn moved(&mut self, tree: &Tree, node: Id) {
        let mut under: Vec<_> = tree.handle(node).into_iter().collect();
        while let Some(h) = under.pop() {
            let id = tree.node(h).map(|n| n.id());
            self.due.extend(id.filter(|id| self.known.contains(id)));
            under.extend(tree.children(h).unwrap_or(&[]));
        }
    }

    /// The doors standing in the map's doorways changed to `doors`: a new one is read.
    pub(crate) fn doors<'a>(&mut self, doors: impl Iterator<Item = &'a Id>) {
        let doors: BTreeSet<Id> = doors.copied().collect();
        self.due.extend(doors.difference(&self.known));
        self.due.extend(self.known.difference(&doors));
        self.known = doors;
    }

    /// The locked doors as `tree` has them.
    pub(crate) fn now(&mut self, tree: &Tree, kinds: &Json) -> &Arc<Locks> {
        for door in std::mem::take(&mut self.due) {
            let read = self.known.contains(&door).then(|| read(tree, kinds, door));
            let (lock, links) = read.flatten().unzip();
            match links {
                Some(links) => self.links.insert(door, links),
                None => self.links.remove(&door),
            };
            if self.locks.0.get(&door) != lock.as_ref() {
                let locks = Arc::make_mut(&mut self.locks);
                match lock {
                    Some(lock) => locks.0.insert(door, lock),
                    None => locks.0.remove(&door),
                };
            }
        }
        &self.locks
    }
}

/// Everybody, or these.
enum May {
    All,
    These(BTreeSet<Id>),
}

impl May {
    fn and(self, other: May) -> May {
        match (self, other) {
            (May::All, m) | (m, May::All) => m,
            (May::These(a), May::These(b)) => May::These(&a & &b),
        }
    }

    fn or(self, other: May) -> May {
        match (self, other) {
            (May::These(a), May::These(b)) => May::These(&a | &b),
            _ => May::All,
        }
    }
}

/// One door while it is read.
struct Door<'a> {
    tree: &'a Tree,
    n: NodeRef<'a>,
    id: Id,
    entry: &'a Json,
    /// The name of the field that says whether it is open.
    opens: &'a str,
}

/// The lock of `door` and the links that say who may undo it; none where it is not locked, or anybody may undo it.
fn read(tree: &Tree, kinds: &Json, door: Id) -> Option<(Lock, BTreeSet<Id>)> {
    let n = passing::node(tree, door)?;
    let entry = entry_as_written(kinds, tree, &n)?;
    let (field, opens) = opener(&entry, &n)?;
    if says(tree, door, field) && !says(tree, door, F_IN_PASSING) {
        return None;
    }
    let opens = opens.as_str();
    let d = Door {
        tree,
        n,
        id: door,
        entry: &entry,
        opens,
    };
    // Each way to open it, and what keeps it from being done now.
    let (mut keys, mut told) = (May::These(BTreeSet::new()), None);
    let mut ways = d.sets(opens, "true").peekable();
    ways.peek()?;
    for f in ways {
        let shut: Vec<Json> = d.unmet(f)?;
        if shut.is_empty() {
            return None;
        }
        let mut may = d.who(f);
        for need in shut {
            let (field, to) = is(&need)?;
            let mut undo = May::These(BTreeSet::new());
            for f in d.sets(&field, &to) {
                undo = undo.or(d.may(f, &field));
            }
            may = may.and(undo);
            told = told.or_else(|| {
                let text = entry.get("text")?.get(&word(&need, "says")?)?.str()?;
                let end = text.floor_char_boundary(SAYS_MOST);
                Some(Arc::from(&text[..end]))
            });
        }
        keys = keys.or(may);
    }
    let May::These(ends) = keys else {
        return None;
    };
    // A link names a Soul or a body: the one who walks is a body.
    let mut keys = ends.clone();
    let mut links: BTreeSet<Id> = tree.links_at(door).iter().map(|e| e.link).collect();
    for end in ends {
        for e in tree.links_at(end) {
            if plain(tree.ty(e).as_str()) == BODY_OF {
                keys.insert(e.other);
                links.insert(e.link);
            }
        }
    }
    Some((Lock { keys, says: told }, links))
}

/// The field a `state` need reads on the thing itself, and the value it asks for.
fn is(need: &Json) -> Option<(String, String)> {
    if word(need, "need").as_deref() != Some("state") || need.get("link").is_some() {
        return None;
    }
    Some((word(need, "field")?, parts::words(need.get("is")?)?))
}

impl Door<'_> {
    /// The forms that set `field` to `to`, each with a need or none that it is something else now.
    fn sets<'b>(&'b self, field: &'b str, to: &'b str) -> impl Iterator<Item = &'b Json> + 'b {
        let forms = match self.entry.get("forms") {
            Some(Json::Obj(forms)) => forms.as_slice(),
            _ => &[],
        };
        forms.iter().map(|(_, f)| f).filter(move |f| {
            list(f, "effects").iter().any(|e| {
                word(e, "change").as_deref() == Some("set")
                    && word(e, "field").as_deref() == Some(field)
                    && e.get("to").and_then(parts::words).as_deref() == Some(to)
            })
        })
    }

    /// Whether what `is` asks for is so now.
    fn holds(&self, (field, to): &(String, String)) -> bool {
        let now = parts::held(self.entry, self.n.fields())(field);
        now.or_else(|| parts::default_words(self.entry, field))
            .as_ref()
            == Some(to)
    }

    /// The needs of `f` on the door's other fields that are not met now; none where a need of its fields can't be read.
    fn unmet(&self, f: &Json) -> Option<Vec<Json>> {
        let mut out = Vec::new();
        for need in list(f, "needs") {
            if word(&need, "need").as_deref() != Some("state") {
                continue;
            }
            let read = is(&need)?;
            if read.0 != self.opens && !self.holds(&read) {
                out.push(need);
            }
        }
        Some(out)
    }

    /// The far ends of the door's links of type `ty`.
    fn ends(&self, ty: &str) -> BTreeSet<Id> {
        // Named by the entry's kind, as `sim::forms::part_of` has it: a thing may borrow another kind's entry (#7333).
        let kind = word(self.entry, "kind");
        let ty = replica::audience::link_type(kind.as_deref().unwrap_or(self.n.kind().as_str()), ty);
        if let Some(owner) = owner_by_mark(self.tree, self.id, self.entry, &ty) {
            return owner.into_iter().collect();
        }
        let links = self.tree.links_at(self.id).iter();
        let of = links.filter(|e| plain(self.tree.ty(e).as_str()) == ty);
        of.map(|e| e.other).collect()
    }

    /// Whom `f`'s `who` lets do it.
    fn who(&self, f: &Json) -> May {
        use replica::who_may::Who;
        match Who::read(f) {
            Some(Who::Anyone) => May::All,
            Some(Who::Link(ty)) => May::These(self.ends(&ty)),
            // Nobody holds a door that stands in its doorway, and what the world does is nobody's to do.
            _ => May::These(BTreeSet::new()),
        }
    }

    /// Who may do `f` as things stand, once they are at the door: `field` is what it changes.
    fn may(&self, f: &Json, field: &str) -> May {
        let nobody = || May::These(BTreeSet::new());
        let mut may = self.who(f);
        for need in list(f, "needs") {
            let link = || word(&need, "link").map(|l| self.ends(&l));
            let actor = word(&need, "end").as_deref() == Some("actor");
            let met = match word(&need, "need").as_deref() {
                Some("within_reach" | "hand") => true,
                Some("state") => {
                    is(&need).is_some_and(|r| r.0 == field || r.0 == self.opens || self.holds(&r))
                }
                Some("linked") if actor => {
                    may = may.and(link().map_or_else(nobody, May::These));
                    true
                }
                Some("linked") => link().is_some_and(|l| !l.is_empty()),
                Some("unlinked") if !actor => link().is_some_and(|l| l.is_empty()),
                _ => false,
            };
            if !met {
                return nobody();
            }
        }
        may
    }
}
