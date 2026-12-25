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

use super::Closed;
use replica::edit::claims::F_CLAIMS;
use replica::edit::{Op, Ref, Refused};
use replica::effects::{Actor, Body, Change, Effect};
use replica::ids::{COUNTER_LIMIT, Id};
use replica::operator;
use replica::tree::Tree;
use replica::world_model::{Audience, plain};
use std::collections::BTreeSet;

/// The refusal of an operator's change of what not everybody may see.
pub(crate) const NOT_OPEN: &str = "operator.not-in-the-open";
/// The refusal of an operator's change of the world's claims.
pub(crate) const CLAIMS: &str = "operator.claims";

fn no(op: Option<usize>, name: &'static str) -> Refused {
    let detail = match name {
        CLAIMS => {
            "who may build where is the world's creator's to say, and no operator's: nothing was changed; next: leave \
             the claims out"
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

impl Closed {
    /// An operator's edit made ready for its check on `tree` (the module's notes): each id in it that is kept from the
    /// operator is changed for one that never was. Refused at once where what it puts or changes would not be in the open.
    pub(crate) fn unseen_to_operator(
        &self,
        tree: &Tree,
        ops: &mut [Op],
    ) -> Result<Unseen, Refused> {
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
        // The containers it places itself, by the names it gives them.
        let mut shut = BTreeSet::new();
        for (i, op) in ops.iter().enumerate() {
            let refused = match op {
                Op::Place {
                    name,
                    kind,
                    parent,
                    audience,
                    ..
                } => {
                    if self.kinds.contains_key(plain(kind.as_str())) {
                        shut.insert(*name);
                    }
                    let within = match parent {
                        Ref::Node(id) => self.holds(tree, *id),
                        Ref::New(n) => shut.contains(n),
                    };
                    (within || *audience != Audience::Everyone).then_some(NOT_OPEN)
                }
                Op::Set {
                    node: Ref::Node(id),
                    field,
                    ..
                }
                | Op::Rows {
                    node: Ref::Node(id),
                    field,
                    ..
                }
                | Op::RowsOut {
                    node: Ref::Node(id),
                    field,
                    ..
                } => self.operator_field(tree, *id, *field),
                _ => None,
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

    /// Why an operator may not write `field` of node `id`, if it may not.
    fn operator_field(&self, tree: &Tree, id: Id, field: u64) -> Option<&'static str> {
        if field == F_CLAIMS && tree.handle(id) == Some(tree.root()) {
            return Some(CLAIMS);
        }
        let kept = self.kept_from(tree, None, id).contains(&field);
        kept.then_some(NOT_OPEN)
    }

    /// Refuses `effects`, what an undo or a redo of `actor`'s is about to write on `tree`, when `actor` is an operator and
    /// they change anything that is not in the open. What a container brought back or taken away holds goes with it.
    pub(crate) fn open_to_operator(
        &self,
        actor: Actor,
        tree: &Tree,
        effects: &[Effect],
    ) -> Result<(), Refused> {
        if !operator::acts(actor) {
            return Ok(());
        }
        let made: BTreeSet<Id> = changes(effects)
            .filter_map(|c| match c {
                Change::Create { node, .. } => Some(*node),
                _ => None,
            })
            .collect();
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
                    self.operator_field(tree, *node, *field)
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
                Change::Link { ends, .. } => joins(ends).then_some(NOT_OPEN),
                Change::Unlink { link } => tree
                    .link(*link)
                    .is_some_and(|(_, ends, ..)| joins(&ends))
                    .then_some(NOT_OPEN),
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
