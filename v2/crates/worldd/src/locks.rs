//! #11442: which doors of the walkers' map are locked, and who may undo each, read from their entries.
//!
//! - **Locked** is a door that not everybody could open just then (#11541): the forms of its entry that open it are the
//!   word, their `who` and their needs. It stands shut, or open only for whoever walks through ([`F_IN_PASSING`]). No kind
//!   and no field is named. One that no form opens keeps nobody out: its entry says nothing of it.
//! - **Who has its key** is whoever could open it: whom a form's `who` names (its owner; nobody, where only the world does
//!   it), with its needs of a link of the actor's. Where it waits for another field to say something else (`"locked", "is":
//!   false`), that is whom the entry lets set that field so. A door that anybody may undo keeps nobody out. What takes
//!   something else (a key in the hand, a number that is reached by and by), and a form that changes another field too, is
//!   done by its act first: nobody walks through until then.
//!
//! It is read when a door comes to the map, or an effect sets a field of it; who may undo a locked one again when a link
//! of it, or of a body to its Soul, is made or ended, when anything is given to somebody (#11537), and when what the door
//! is in comes to another place. A tick that does none of these reads nothing.
//!
//! An act that locks a door is judged off the clock before it is written ([`newly`]): who is shut in somewhere keeps the way
//! to what opens it (#11730).

use crate::acts::entry_as_written;
use crate::passing::{self, list, opener, word};
use replica::effects::{Body, Change, Effect, TransferRec};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::{defined, parts};
use replica::rules::json::Value as Json;
use replica::tree::{NodeRef, Tree};
use replica::who_may::{F_ACCESS, F_OWNER, owner_by_mark};
use replica::world_model::plain;
use sim::ground::scene::F_OPEN_DOOR_LINK;
use sim::links::F_IN_PASSING;
use sim::links::locks::{Lock, Locks};
use std::borrow::Cow;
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

    /// Whether `door` keeps somebody out.
    pub(crate) fn holds(&self, door: Id) -> bool {
        self.locks.0.contains_key(&door)
    }

    /// The locked doors as `tree` has them.
    pub(crate) fn now(&mut self, tree: &Tree, kinds: &Json) -> &Arc<Locks> {
        for door in std::mem::take(&mut self.due) {
            let read = self
                .known
                .contains(&door)
                .then(|| read(tree, kinds, door, &[]));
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

/// Those of `doors` that are locked on `tree`.
pub(crate) fn locked(tree: &Tree, kinds: &Json, doors: &BTreeSet<Id>) -> Locks {
    let of = |door: &Id| Some((*door, read(tree, kinds, *door, &[])?.0));
    Locks(doors.iter().filter_map(of).collect())
}

/// Whether `effects`, an act's, set a field of a door on `tree` so that it keeps out somebody whom it lets through now.
pub(crate) fn newly(tree: &Tree, kinds: &Json, effects: &[Effect]) -> bool {
    let mut doors: BTreeMap<Id, Vec<(u64, &Value)>> = BTreeMap::new();
    let changes = effects.iter().filter_map(|e| match &e.body {
        Body::Changes(changes) => Some(changes),
        _ => None,
    });
    for c in changes.flatten() {
        if let Change::Set {
            node, field, to, ..
        } = &c.change
            && passing::node(tree, *node)
                .is_some_and(|n| n.fields().contains_key(&F_OPEN_DOOR_LINK))
        {
            doors.entry(*node).or_default().push((*field, to));
        }
    }
    doors.iter().any(|(door, sets)| {
        let Some((then, _)) = read(tree, kinds, *door, sets) else {
            return false;
        };
        let now = read(tree, kinds, *door, &[]);
        now.is_none_or(|(now, _)| !now.keys.is_subset(&then.keys))
    })
}

/// One door while it is read.
struct Door<'a> {
    tree: &'a Tree,
    n: NodeRef<'a>,
    /// Its fields as they are read.
    fields: &'a BTreeMap<u64, Value>,
    id: Id,
    entry: &'a Json,
    /// The name of the field that says whether it is open.
    opens: &'a str,
}

/// The lock of `door`, with `sets` of its fields made, and the links that say who may undo it; none where it is not locked,
/// or anybody may undo it.
fn read(
    tree: &Tree,
    kinds: &Json,
    door: Id,
    sets: &[(u64, &Value)],
) -> Option<(Lock, BTreeSet<Id>)> {
    let n = passing::node(tree, door)?;
    let entry = entry_as_written(kinds, tree, &n)?;
    let (field, opens) = opener(&entry, &n)?;
    let mut fields = Cow::Borrowed(n.fields());
    for (field, to) in sets {
        fields.to_mut().insert(*field, Value::clone(to));
    }
    let says = |field: u64| fields.get(&field) == Some(&Value::Uint(1));
    if says(field) && !says(F_IN_PASSING) {
        return None;
    }
    let opens = opens.as_str();
    let d = Door {
        tree,
        n,
        fields: &fields,
        id: door,
        entry: &entry,
        opens,
    };
    // Whoever may open it by one of its forms, and what those say who may not.
    let (mut keys, mut told) = (May::These(BTreeSet::new()), None);
    let mut ways = d.sets(opens, |to| to == "true").peekable();
    ways.peek()?;
    for (name, f) in ways {
        let (may, says) = d.opened_by(name, f);
        keys = keys.or(may);
        told = told.or(says);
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

/// The field of the thing itself that a `state` need reads.
fn own_field(need: &Json) -> Option<String> {
    let far = need.get("link").or(need.get("of")).is_some();
    word(need, "field").filter(|_| !far)
}

/// Whether a field that says `now` is as the `state` need `need` asks.
fn asks(need: &Json, now: &str) -> bool {
    let same = |key: &str| Some(parts::words(need.get(key)?).as_deref() == Some(now));
    let number = |v: &str| v.parse::<i64>().ok();
    let bound = |key: &str, so: fn(i64, i64) -> bool| {
        let to = parts::words(need.get(key)?);
        let both = number(now).zip(to.as_deref().and_then(number));
        Some(both.is_some_and(|(now, to)| so(now, to)))
    };
    let all = [
        same("is"),
        same("not").map(|so| !so),
        bound("at_least", |now, to| now >= to),
        bound("at_most", |now, to| now <= to),
    ];
    all.iter().any(Option::is_some) && !all.contains(&Some(false))
}

impl Door<'_> {
    /// The forms that set `field` to what `so` takes, at once or in one of their stages.
    fn sets<'b>(
        &'b self,
        field: &'b str,
        so: impl Fn(&str) -> bool + 'b,
    ) -> impl Iterator<Item = &'b (String, Json)> + 'b {
        let forms = match self.entry.get("forms") {
            Some(Json::Obj(forms)) => forms.as_slice(),
            _ => &[],
        };
        forms.iter().filter(move |(_, f)| {
            let stages = list(f, "stages");
            let parts = std::iter::once(f).chain(&stages);
            let mut effects = parts.flat_map(|f| list(f, "effects"));
            effects.any(|e| {
                word(&e, "change").as_deref() == Some("set")
                    && word(&e, "field").as_deref() == Some(field)
                    && e.get("to").and_then(parts::words).is_some_and(|to| so(&to))
            })
        })
    }

    /// Whom the form `f`, which opens it, lets open it now, or once they have set back what it waits for; and what to tell
    /// whoever may not: the words of the first need that is not met, or that it takes the act.
    fn opened_by(&self, name: &str, f: &Json) -> (May, Option<Arc<str>>) {
        let (mut may, mut told) = (self.who(f), None);
        for need in list(f, "needs") {
            let met = match word(&need, "need").as_deref() {
                Some("state") if self.met(&need) => May::All,
                Some("state") => self.undone(&need),
                _ => self.meets(&need),
            };
            if matches!(met, May::These(_)) && told.is_none() {
                told = self.says(&need);
            }
            may = may.and(met);
        }
        // Whoever walks through does no more than open it: what changes another field of it too (the last of three bells), or
        // is done in stages (a portcullis that is wound up), is done by its act alone.
        let more = |e: &Json| word(e, "field").is_some_and(|field| field != self.opens);
        if f.get("stages").is_some() || list(f, "effects").iter().any(more) {
            if matches!(may, May::All) {
                told = Some(Arc::from(format!("do its act {name} first")));
            }
            may = May::These(BTreeSet::new());
        }
        (may, told)
    }

    /// Whether the door's own fields are as the `state` need `need` asks, its own opening aside.
    fn met(&self, need: &Json) -> bool {
        let Some(field) = own_field(need) else {
            return false;
        };
        let now = parts::held(self.entry, self.fields)(&field);
        let now = now.or_else(|| parts::default_words(self.entry, &field));
        field == self.opens || now.is_some_and(|now| asks(need, &now))
    }

    /// Who may set the field that `need` waits for as it asks. A number is reached by and by, and no lock that one undoes.
    fn undone(&self, need: &Json) -> May {
        let nobody = May::These(BTreeSet::new());
        let ty = |field: &str| word(self.entry.get("state")?.get(field)?, "type");
        let lock = own_field(need).filter(|f| matches!(ty(f).as_deref(), Some("bool" | "enum")));
        let Some(field) = lock else {
            return nobody;
        };
        let undo = self.sets(&field, |to| asks(need, to));
        undo.fold(nobody, |all, (_, f)| all.or(self.may(f, &field)))
    }

    /// The words of the entry that `need` says when it is not met.
    fn says(&self, need: &Json) -> Option<Arc<str>> {
        let text = self.entry.get("text")?.get(&word(need, "says")?)?.str()?;
        let end = text.floor_char_boundary(SAYS_MOST);
        Some(Arc::from(&text[..end]))
    }

    /// The far ends of the door's links of type `ty`.
    fn ends(&self, ty: &str) -> BTreeSet<Id> {
        // Named by the entry's kind, as `sim::forms::part_of` has it: a thing may borrow another kind's entry (#7333).
        let kind = word(self.entry, "kind");
        let ty =
            replica::audience::link_type(kind.as_deref().unwrap_or(self.n.kind().as_str()), ty);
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
        if f.get("stages").is_some() {
            return May::These(BTreeSet::new());
        }
        let needs = list(f, "needs");
        needs.iter().fold(self.who(f), |may, need| {
            may.and(match word(need, "need").as_deref() {
                Some("state") if word(need, "field").as_deref() == Some(field) => May::All,
                Some("state") if self.met(need) => May::All,
                Some("state") => May::These(BTreeSet::new()),
                _ => self.meets(need),
            })
        })
    }

    /// Who meets `need`, any but one of a state, once they are at the door. One that this cannot tell nobody does.
    fn meets(&self, need: &Json) -> May {
        let link = || word(need, "link").map(|l| self.ends(&l));
        let actor = word(need, "end").as_deref() == Some("actor");
        let met = match word(need, "need").as_deref() {
            // It stands in its doorway, in nobody's hand.
            Some("within_reach" | "not_in_hand") => true,
            // A hand that is free, not one with a key in it.
            Some("hand") => need.get("free").or(need.get("empty")).is_some(),
            Some("linked") if actor => {
                return link().map_or(May::These(BTreeSet::new()), May::These);
            }
            Some("linked") => link().is_some_and(|l| !l.is_empty()),
            Some("unlinked") if !actor => link().is_some_and(|l| l.is_empty()),
            _ => false,
        };
        match met {
            true => May::All,
            false => May::These(BTreeSet::new()),
        }
    }
}
