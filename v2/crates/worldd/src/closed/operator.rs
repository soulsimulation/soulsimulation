//! What an operator of the site ([`replica::operator`]) may touch in a world: what everybody may see.
//!
//! What is in a closed container, and what is shown to some alone, is kept from its copy and from what it is told. The
//! public index of what happened is silent on it too, so an operator's edit of it would be one the world's creator hears
//! of nowhere once a restart has emptied the list of kept edits. So an operator changes none of it: not by an id, not by
//! putting something in, and not by an undo or a redo. A whole container it may move, take away and bring back: that is
//! an edit of a thing in the open, which everybody is told of.
//!
//! - **An id kept from it is one that never was** ([`Closed::unseen_to_operator`]): the check of the edit is given
//!   another in its place, which nothing has, and refuses it by its own rule and in its own words. So no refusal tells
//!   the two apart.
//! - **The world's claims** say who may build where, the creator and its helpers alike: they are the creator's to set.
//! - **Who may** stays as it is ([`Rights`]): an operator ties nobody to a thing (its looker, keeper, organizer, player),
//!   unlocks and locks nothing, and changes no mark of whose a thing is. Each would let a Soul into what is closed. A
//!   Soul's body it leaves alone: with it would go what the Soul keeps shut.
//! - **By what is written, not by the operation's name.** A field is judged wherever it is written: by a set, by rows, by
//!   the row of a link. The operations are judged as they are asked, for the refusal's sake; every effect of the edit,
//!   the undo or the redo is judged again as it is about to be written ([`Closed::open_to_operator`]).

use super::{Closed, MOST_ABOVE, OWNS, Rule, learn_tree, soul_of};
use replica::audience::AUDIENCE_KIND;
use replica::edit::claims::F_CLAIMS;
use replica::edit::{Op, Ref, Refused};
use replica::effects::{Actor, Body, Change, Effect};
use replica::encode::Value;
use replica::ids::{COUNTER_LIMIT, Id};
use replica::kinds::defined;
use replica::operator;
use replica::rules::json::Value as Json;
use replica::tree::{F_BORROWS, Tree};
use replica::who_may::{F_ACCESS, F_OWNER};
use replica::world_model::{Audience, End, plain};
use std::collections::{BTreeMap, BTreeSet};

/// The refusal of an operator's change of what not everybody may see.
pub(crate) const NOT_OPEN: &str = "operator.not-in-the-open";
/// The refusal of an operator's change of the world's claims.
pub(crate) const CLAIMS: &str = "operator.claims";
/// The refusal of an operator's change of who may use a thing.
pub(crate) const RIGHTS: &str = "operator.rights";

/// What the kinds' entries say of who may: read once, with the closed kinds.
#[derive(Clone, Debug, Default)]
pub(super) struct Rights {
    /// The plain types of the links between a thing and a person (`from` a body or a Soul).
    ties: BTreeSet<String>,
    /// By plain kind, the number of its state field `locked`.
    locks: BTreeMap<String, u64>,
}

impl Rights {
    /// Those of kind `kind`, by its `entry`.
    pub(super) fn learn(&mut self, kind: &str, entry: &Json) {
        let namespace = kind.split(':').next().unwrap_or(kind);
        for (name, link) in entry.get("links").and_then(Json::obj).unwrap_or(&[]) {
            if let Some("body" | "soul") = link.get("from").and_then(Json::str) {
                self.ties.insert(format!("{namespace}:{name}"));
            }
        }
        let locked = entry.get("state").and_then(|s| s.get("locked"));
        if let Some(Json::Int(n)) = locked.and_then(|f| f.get("n"))
            && let Ok(n) = u64::try_from(*n)
        {
            self.locks.insert(plain(kind).to_owned(), n);
        }
    }
}

fn no(op: Option<usize>, name: &'static str) -> Refused {
    let detail = match name {
        CLAIMS => {
            "who may build where is the world's creator's to say, and no operator's: nothing was changed; next: leave \
             the claims out"
        }
        RIGHTS => {
            "what is locked, whose a thing is, who may use it, who is tied to it and what becomes of a Soul's body is \
             for the world's creator and its Souls to say, and no operator's: nothing was changed; next: leave that out"
        }
        _ => {
            "what is in a closed container, or shown to some alone, is the world's creator's to change, and no \
             operator's: nothing was changed; next: edit or undo something else"
        }
    };
    Refused {
        op,
        name,
        detail: detail.into(),
    }
}

/// The ids of an edit that were given to its check in another's place, each after the one it stood for.
#[derive(Debug, Default)]
pub(crate) struct Unseen(Vec<(Id, Id)>);

impl Unseen {
    /// `r` in the words the edit was sent in.
    pub(crate) fn as_sent(&self, mut r: Refused) -> Refused {
        for (sent, never) in &self.0 {
            let (sent, never) = (sent.counter().to_string(), never.counter().to_string());
            r.detail = r.detail.replace(&never, &sent);
        }
        r
    }
}

/// Every id by which `op` names a node that has to be there. What a spot says it rests on has not to be.
fn ids(op: &mut Op) -> impl Iterator<Item = &mut Id> {
    let refs: Vec<&mut Ref> = match op {
        Op::Place { parent, .. } => vec![parent],
        Op::Move { node, .. }
        | Op::Set { node, .. }
        | Op::Remove { node }
        | Op::Rows { node, .. }
        | Op::RowsOut { node, .. } => {
            vec![node]
        }
        Op::Doorway {
            door,
            from,
            to,
            wall,
            ..
        } => vec![door, from, to, wall],
        Op::Link { ends, door, .. } => ends.iter_mut().chain(door).collect(),
    };
    refs.into_iter().filter_map(|r| match r {
        Ref::Node(id) => Some(id),
        Ref::New(_) => None,
    })
}

/// Each change that `effects` make.
fn changes(effects: &[Effect]) -> impl Iterator<Item = &Change> {
    let of = effects.iter().filter_map(|e| match &e.body {
        Body::Changes(cs) => Some(cs),
        _ => None,
    });
    of.flatten().map(|c| &c.change)
}

/// Whether `id` is a Soul's body.
fn is_body(tree: &Tree, id: Id) -> bool {
    soul_of(tree, id) != id
}

impl Closed {
    /// An operator's edit made ready for its check on `tree` (the module's notes): each id in it that is kept from the
    /// operator is changed for one that never was. Refused at once where what it puts or changes would not be in the open.
    pub(crate) fn unseen_to_operator(
        &self,
        tree: &Tree,
        ops: &mut [Op],
    ) -> Result<Unseen, Refused> {
        let by = self.with_defined(tree);
        let mut unseen = Unseen::default();
        for id in ops.iter_mut().flat_map(ids) {
            if !self.hidden_from_all(tree, *id) {
                continue;
            }
            let known = unseen.0.iter().find(|(sent, _)| sent == id);
            let never = match known {
                Some((_, never)) => Some(*never),
                None => Id::new(id.scope(), COUNTER_LIMIT - 1 - unseen.0.len() as u64),
            };
            let Some(never) = never else {
                return Err(no(None, NOT_OPEN));
            };
            unseen.0.push((*id, never));
            *id = never;
        }
        // The containers it places itself, and the kind of each thing it places, by the names it gives them.
        let mut shut = BTreeSet::new();
        let mut placed: BTreeMap<u64, &str> = BTreeMap::new();
        for op in ops.iter() {
            if let Op::Place { name, kind, .. } = op {
                placed.insert(*name, kind.as_str());
            }
        }
        // Why it may not write `field` of `of`. A thing of its own it locks and marks as it likes.
        let writes = |of: &Ref, field: u64| match of {
            Ref::Node(id) => by.operator_field(tree, *id, field),
            Ref::New(n) => (placed.get(n).copied())
                .is_some_and(|kind| by.keeps(kind, field))
                .then_some(NOT_OPEN),
        };
        for (i, op) in ops.iter().enumerate() {
            let refused = match op {
                Op::Place {
                    name,
                    kind,
                    parent,
                    audience,
                    fields,
                    ..
                } => {
                    if self.kinds.contains_key(plain(kind.as_str())) {
                        shut.insert(*name);
                    }
                    let within = match parent {
                        Ref::Node(id) => self.holds(tree, *id),
                        Ref::New(n) => shut.contains(n),
                    };
                    let kept = fields.keys().any(|f| by.keeps(kind.as_str(), *f));
                    let group = plain(kind.as_str()) == AUDIENCE_KIND;
                    (within || kept || group || *audience != Audience::Everyone).then_some(NOT_OPEN)
                }
                Op::Set { node, field, .. }
                | Op::Rows { node, field, .. }
                | Op::RowsOut { node, field, .. } => writes(node, *field),
                Op::Link {
                    ty,
                    ends,
                    owner,
                    field,
                    bare,
                    ..
                } => {
                    let row =
                        (!bare).then(|| writes(&ends[usize::from(*owner == End::Second)], *field));
                    row.flatten().or_else(|| by.tie(ty.as_str()))
                }
                Op::Move { node, .. } | Op::Remove { node } => match node {
                    Ref::Node(id) => is_body(tree, *id).then_some(RIGHTS),
                    Ref::New(_) => None,
                },
                // What a doorway writes is judged by its effects.
                Op::Doorway { .. } => None,
            };
            if let Some(name) = refused {
                return Err(no(Some(i), name));
            }
        }
        Ok(unseen)
    }

    /// Refuses the checked `ops` of `actor`'s, an operator's, when what they name was put away on `tree` since.
    pub(crate) fn still_open(&self, actor: Actor, tree: &Tree, ops: &[Op]) -> Result<(), Refused> {
        if !operator::acts(actor) {
            return Ok(());
        }
        match self
            .unseen_to_operator(tree, &mut ops.to_vec())?
            .0
            .is_empty()
        {
            true => Ok(()),
            false => Err(no(None, NOT_OPEN)),
        }
    }

    /// This, with what the kinds say that a creator defined in `tree`.
    fn with_defined(&self, tree: &Tree) -> Closed {
        let mut all = self.clone();
        learn_tree(&mut all.kept, None, tree);
        for (_, full, bytes) in defined::nodes(tree) {
            if let Some(d) = defined::stored(&full, &bytes) {
                all.rights.learn(plain(&d.full), &d.entry);
            }
        }
        all
    }

    /// Whether a thing of kind `kind` keeps `field` to some.
    fn keeps(&self, kind: &str, field: u64) -> bool {
        self.kept_of(kind).is_some_and(|f| f.contains_key(&field))
    }

    /// Why an operator may not write `field` of node `id`, if it may not.
    fn operator_field(&self, tree: &Tree, id: Id, field: u64) -> Option<&'static str> {
        let h = tree.handle(id)?;
        if field == F_CLAIMS && h == tree.root() {
            return Some(CLAIMS);
        }
        let node = tree.node(h)?;
        let kind = node.kind().as_str();
        if self.keeps(kind, field) || plain(kind) == AUDIENCE_KIND {
            return Some(NOT_OPEN);
        }
        // A thing goes by the entry it borrows, else by its own kind's: another entry may have no lock.
        let entry = match node.fields().get(&F_BORROWS) {
            Some(Value::Text(t)) => t.as_str(),
            _ => kind,
        };
        let shuts = |k: &str| {
            let k = plain(k);
            self.kinds.contains_key(k)
                || self.kept.contains_key(k)
                || self.rights.locks.contains_key(k)
        };
        let right = is_body(tree, id)
            || [F_OWNER, F_ACCESS].contains(&field)
            || self.rights.locks.get(plain(entry)) == Some(&field)
            || field == F_BORROWS && (shuts(kind) || shuts(entry));
        right.then_some(RIGHTS)
    }

    /// Why an operator may not make or end a link of type `ty`, if it may not: an audience is read by it, or it ties
    /// somebody to a thing.
    fn tie(&self, ty: &str) -> Option<&'static str> {
        let ty = plain(ty);
        let reads = |r: &Rule| match r {
            Rule::Creator => false,
            Rule::Owner => ty == OWNS,
            Rule::Linked(l) => ty == l,
        };
        let kept = self.kept.values().flat_map(BTreeMap::values);
        if self.kinds.values().chain(kept).any(reads) {
            return Some(NOT_OPEN);
        }
        (ty.starts_with("souls:") || self.rights.ties.contains(ty)).then_some(RIGHTS)
    }

    /// Refuses `effects`, what an edit, an undo or a redo of `actor`'s is about to write on `tree`, when `actor` is an
    /// operator and they change anything that is not in the open, or who may use a thing. What a thing brought back or
    /// taken away holds goes with it, and so do its ties.
    pub(crate) fn open_to_operator(
        &self,
        actor: Actor,
        tree: &Tree,
        effects: &[Effect],
    ) -> Result<(), Refused> {
        if !operator::acts(actor) {
            return Ok(());
        }
        let by = self.with_defined(tree);
        let (mut made, mut gone) = (BTreeSet::new(), BTreeSet::new());
        for c in changes(effects) {
            match c {
                Change::Create { node, .. } => made.insert(*node),
                Change::Remove { node } => gone.insert(*node),
                _ => false,
            };
        }
        let above = |id: Id| tree.node(tree.handle(id)?)?.parent();
        let goes = |id: &Id| {
            std::iter::successors(Some(*id), |id| above(*id))
                .take(MOST_ABOVE)
                .any(|id| gone.contains(&id))
        };
        let hidden = |id: &Id| !made.contains(id) && self.hidden_from_all(tree, *id);
        let joins =
            |ends: &[Id; 2]| !ends.iter().any(|e| made.contains(e)) && ends.iter().any(hidden);
        for c in changes(effects) {
            let refused = match c {
                Change::Create { pose, audience, .. } => {
                    let within = pose.frame.node;
                    let shut = !made.contains(&within)
                        && (*audience != Audience::Everyone
                            || self.holds(tree, within)
                            || hidden(&within));
                    shut.then_some(NOT_OPEN)
                }
                Change::Set { node, field, .. } | Change::Rows { node, field, .. }
                    if !hidden(node) =>
                {
                    by.operator_field(tree, *node, *field)
                }
                Change::Reparent { node, pose, .. } => {
                    let to = pose.frame.node;
                    let shut = !made.contains(&to) && (self.holds(tree, to) || hidden(&to));
                    (shut || hidden(node)).then_some(NOT_OPEN)
                }
                Change::Set { node, .. } | Change::Rows { node, .. } | Change::Remove { node } => {
                    hidden(node).then_some(NOT_OPEN)
                }
                Change::Motion(m) => hidden(&m.node).then_some(NOT_OPEN),
                Change::Link { ty, ends, .. } => match joins(ends) {
                    true => Some(NOT_OPEN),
                    false if ends.iter().any(|e| made.contains(e)) => None,
                    false => by.tie(ty.as_str()),
                },
                Change::Unlink { link } => {
                    tree.link(*link)
                        .and_then(|(ty, ends, ..)| match joins(&ends) {
                            true => Some(NOT_OPEN),
                            false if ends.iter().any(goes) => None,
                            false => by.tie(ty.as_str()),
                        })
                }
            };
            if let Some(name) = refused {
                return Err(no(None, name));
            }
        }
        Ok(())
    }

    /// Of the `places` a receipt of `actor`'s is to name, by their things, those it may be told of.
    pub(crate) fn told_to_operator(
        &self,
        actor: Actor,
        tree: &Tree,
        mut places: BTreeSet<(Id, u64)>,
    ) -> BTreeSet<(Id, u64)> {
        if operator::acts(actor) {
            places.retain(|(thing, _)| !self.hidden_from_all(tree, *thing));
        }
        places
    }
}
