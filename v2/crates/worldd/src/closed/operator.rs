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
//!   unlocks and locks nothing, and changes no mark of whose a thing is. Each would let a Soul into what is closed.
//! - **A Soul's body** it leaves alone, and what a body holds: it moves and takes away none, brings none back, ties
//!   nothing to one and puts nothing into its hands. With a body would go what its Soul keeps shut.
//! - **One judge, of what is written** ([`Closed::why_not`]). Whatever an operator's edit does is told in [`Write`]s: by
//!   its operations as they are asked, so that a refusal names the operation, and by every effect of the edit, the undo
//!   or the redo as it is about to be written ([`Closed::open_to_operator`]). The second is the one that binds: every
//!   edit, undo and redo passes it, a check alone too, and an effect of a sort that no edit writes is refused. An
//!   operation nobody thought of here is held to the same rules by what it writes.
//! - **Whole things.** What an undo or a redo brings back or takes away whole goes with its fields, its ties and what it
//!   holds, as it was ([`At::Whole`]): a ring that the creator took out of a chest and the chest that it took away in the
//!   same edit come back together, the ring in the chest. Nothing that an edit makes new is let off so.

use super::{BODY_OF, Closed, MOST_ABOVE, OWNS, Rule, learn_tree, soul_of};
use replica::audience::AUDIENCE_KIND;
use replica::edit::claims::F_CLAIMS;
use replica::edit::{Op, Ref, Refused};
use replica::effects::{Actor, Body, Change, Effect};
use replica::encode::{Name, Value};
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
    /// By plain kind, each number that its state field `locked` has: a creator's kind may have another in each revision.
    locks: BTreeMap<String, BTreeSet<u64>>,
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
            self.locks
                .entry(plain(kind).to_owned())
                .or_default()
                .insert(n);
        }
    }

    /// Whether `field` is the lock of a thing that goes by the entry of `kind`, in any of the revisions the world has: one
    /// that uses the number for something else is left alone there too.
    fn locks(&self, kind: &str, field: u64) -> bool {
        self.locks
            .get(plain(kind))
            .is_some_and(|f| f.contains(&field))
    }
}

fn no(op: Option<usize>, name: &'static str) -> Refused {
    let detail = match name {
        CLAIMS => {
            "who may build where is the world's creator's to say, and no operator's: nothing was changed; next: leave \
             the claims out"
        }
        RIGHTS => {
            "what is locked, whose a thing is, who may use it, who is tied to it and what becomes of a Soul's body and \
             of what it holds is for the world's creator and its Souls to say, and no operator's: nothing was changed; \
             next: leave that out"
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

/// Every id by which `op` names a node or a link that has to be there. What a spot says it rests on has not to be.
fn ids(op: &mut Op) -> Vec<&mut Id> {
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
        Op::LinkOut { link, .. } => return vec![link],
    };
    let there = refs.into_iter().filter_map(|r| match r {
        Ref::Node(id) => Some(id),
        Ref::New(_) => None,
    });
    there.collect()
}

/// A node as an operator's edit names it.
#[derive(Clone, Copy, Debug)]
enum At<'a> {
    /// One that stands, or stood.
    There(Id),
    /// One that the edit makes, of this kind.
    New(&'a str),
    /// One that an undo or a redo brings back or takes away whole, or that goes with what holds it.
    Whole,
    /// No node: a Soul, at the end of a link.
    Soul,
}

/// One thing that an operator's edit writes: the one form in which all of it is judged ([`Closed::why_not`]).
#[derive(Clone, Copy, Debug)]
enum Write<'a> {
    /// The node itself moves or goes.
    Itself(At<'a>),
    /// Something goes into it or onto it.
    Into(At<'a>),
    /// A node of this kind comes, shown to these.
    Comes(&'a str, Audience),
    /// A field of it, and what the field is set to where it is set whole.
    Field(At<'a>, u64, Option<&'a Value>),
    /// A link of this type between these two begins or ends.
    Tie(&'a str, [At<'a>; 2]),
    /// What no edit writes.
    Other,
}

/// The kind of a Soul's body. One that an undo brings back has no Soul's link yet, so the kind says it.
const BODY: &str = "souls:body";

/// Whether `id` is a Soul's body, or was one's.
fn is_body(tree: &Tree, id: Id) -> bool {
    let node = tree.handle(id).and_then(|h| tree.node(h));
    node.is_some_and(|n| plain(n.kind().as_str()) == BODY) || soul_of(tree, id) != id
}

/// Whether `id` is a group that things are shown to ([`replica::audience`]).
fn is_group(tree: &Tree, id: Id) -> bool {
    let node = tree.handle(id).and_then(|h| tree.node(h));
    node.is_some_and(|n| plain(n.kind().as_str()) == AUDIENCE_KIND)
}

/// `id` and what it is in, the nearest first.
fn up(tree: &Tree, id: Id) -> impl Iterator<Item = Id> + '_ {
    let above = move |id: &Id| tree.node(tree.handle(*id)?)?.parent();
    std::iter::successors(Some(id), above).take(MOST_ABOVE)
}

/// Whether `id` is a Soul's body or in one: in its hands, in what it holds.
fn of_a_body(tree: &Tree, id: Id) -> bool {
    up(tree, id).any(|id| is_body(tree, id))
}

/// What `op` writes, as it is asked for; `placed` has the kind of each thing the edit places, by its name in the edit.
fn asked<'a>(op: &'a Op, placed: &BTreeMap<u64, &'a str>) -> Vec<Write<'a>> {
    // (a name the edit gives nothing is for the edit's own check to refuse)
    let at = |r: &Ref| match r {
        Ref::Node(id) => At::There(*id),
        Ref::New(n) => placed.get(n).map_or(At::Whole, |kind| At::New(kind)),
    };
    match op {
        Op::Place {
            kind,
            parent,
            audience,
            fields,
            ..
        } => {
            let kind = kind.as_str();
            let fields = fields.iter();
            [Write::Into(at(parent)), Write::Comes(kind, *audience)]
                .into_iter()
                .chain(fields.map(|(n, to)| Write::Field(At::New(kind), *n, Some(to))))
                .collect()
        }
        Op::Move { node, .. } | Op::Remove { node } => vec![Write::Itself(at(node))],
        Op::Set { node, field, to } => vec![Write::Field(at(node), *field, Some(to))],
        Op::Rows { node, field, .. } | Op::RowsOut { node, field, .. } => {
            vec![Write::Field(at(node), *field, None)]
        }
        Op::Link {
            ty,
            ends,
            owner,
            field,
            bare,
            ..
        } => {
            let row = Write::Field(at(&ends[usize::from(*owner == End::Second)]), *field, None);
            let tie = Write::Tie(ty.as_str(), [at(&ends[0]), at(&ends[1])]);
            match bare {
                true => vec![tie],
                false => vec![row, tie],
            }
        }
        // Its rows and the doors' fields are judged by its effects; so are a link that goes and its row.
        Op::Doorway { .. } | Op::LinkOut { .. } => Vec::new(),
    }
}

/// What `effects` write on `tree`: those of an edit, or, `turned`, of an undo or a redo.
fn written<'a>(tree: &'a Tree, effects: &'a [Effect], turned: bool) -> Vec<Write<'a>> {
    let (mut made, mut gone) = (BTreeMap::new(), BTreeSet::new());
    let changes = |e: &'a Effect| match &e.body {
        Body::Changes(cs) => cs.as_slice(),
        _ => &[],
    };
    for c in effects.iter().flat_map(changes) {
        if let Change::Create { node, kind, .. } = &c.change {
            made.insert(*node, kind.as_str());
        }
        if let Change::Remove { node } = &c.change {
            gone.insert(*node);
        }
    }
    let at = |id: Id| match made.get(&id) {
        Some(_) if turned => At::Whole,
        Some(kind) => At::New(kind),
        None if tree.handle(id).is_none() => At::Soul,
        None => At::There(id),
    };
    let goes = |id: Id| up(tree, id).any(|id| gone.contains(&id));
    let mut out = Vec::new();
    for e in effects {
        let cs = match &e.body {
            Body::Changes(cs) => cs,
            // The timers of what an undo brings back.
            Body::Timers(_) => {
                out.push(Write::Itself(at(e.envelope.node)));
                continue;
            }
            Body::Transfer(_) | Body::Time(_) => {
                out.push(Write::Other);
                continue;
            }
        };
        for c in cs {
            match &c.change {
                Change::Create {
                    kind,
                    pose,
                    audience,
                    fields,
                    ..
                } => {
                    let (kind, into) = (kind.as_str(), at(pose.frame.node));
                    out.push(Write::Into(into));
                    if !matches!(into, At::Whole) || plain(kind) == BODY {
                        out.push(Write::Comes(kind, *audience));
                    }
                    if !turned {
                        let fields = fields.iter();
                        out.extend(fields.map(|(n, to)| Write::Field(At::New(kind), *n, Some(to))));
                    }
                }
                Change::Remove { node } => out.push(Write::Itself(at(*node))),
                Change::Reparent { node, pose, .. } => {
                    out.extend([Write::Itself(at(*node)), Write::Into(at(pose.frame.node))]);
                }
                Change::Motion(m) => {
                    out.extend([
                        Write::Itself(at(m.node)),
                        Write::Into(at(m.pose.frame.node)),
                    ]);
                }
                Change::Set {
                    node, field, to, ..
                } => out.push(Write::Field(at(*node), *field, Some(to))),
                Change::Rows { node, field, .. } => {
                    out.push(Write::Field(at(*node), *field, None));
                }
                Change::Link { ty, ends, .. } => {
                    out.push(Write::Tie(ty.as_str(), ends.map(&at)));
                }
                // (one that is not there is for the write itself to refuse)
                Change::Unlink { link } => {
                    if let Some((ty, ends, ..)) = tree.link(*link) {
                        let end = |id: Id| if goes(id) { At::Whole } else { at(id) };
                        out.push(Write::Tie(ty.as_str(), ends.map(end)));
                    }
                }
            }
        }
    }
    out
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
            // A link is kept from it with either of its ends.
            let ends = tree.link(*id).map(|(_, ends, ..)| ends);
            let mut of = ends.into_iter().flatten().chain([*id]);
            if !of.any(|id| self.hidden_from_all(tree, id)) {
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
        let by = self.with_defined(tree);
        let kind = |op: &'_ Op| match op {
            Op::Place { name, kind, .. } => Some((*name, kind.clone())),
            _ => None,
        };
        let kinds: BTreeMap<u64, Name> = ops.iter().filter_map(kind).collect();
        let placed = kinds.iter().map(|(n, kind)| (*n, kind.as_str())).collect();
        for (i, op) in ops.iter().enumerate() {
            let refused = |w: &Write| by.why_not(tree, w);
            if let Some(name) = asked(op, &placed).iter().find_map(refused) {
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

    /// Why an operator may not write `w` on `tree`, if it may not: the one place that says so. A node that is not in
    /// `tree` is refused by the edit's own check, in its words.
    fn why_not(&self, tree: &Tree, w: &Write) -> Option<&'static str> {
        let hidden = |at: &At| matches!(at, At::There(id) if self.hidden_from_all(tree, *id));
        let body = |at: &At| match at {
            At::There(id) => of_a_body(tree, *id),
            At::Soul => true,
            At::New(_) | At::Whole => false,
        };
        match w {
            Write::Itself(at) | Write::Into(at) | Write::Field(at, ..) if hidden(at) => {
                Some(NOT_OPEN)
            }
            // A group stands in the thing whose own it is: moved or gone, it would be other people's, or nobody's.
            Write::Itself(At::There(id)) if is_group(tree, *id) => Some(NOT_OPEN),
            Write::Itself(At::There(id)) => of_a_body(tree, *id).then_some(RIGHTS),
            Write::Into(At::There(id)) if self.holds(tree, *id) => Some(NOT_OPEN),
            Write::Into(At::There(id)) => of_a_body(tree, *id).then_some(RIGHTS),
            Write::Into(At::New(kind)) => self.kinds.contains_key(plain(kind)).then_some(NOT_OPEN),
            Write::Comes(kind, _) if plain(kind) == BODY => Some(RIGHTS),
            Write::Comes(kind, audience) => (plain(kind) == AUDIENCE_KIND
                || *audience != Audience::Everyone)
                .then_some(NOT_OPEN),
            Write::Field(At::There(id), field, to) => self.operator_field(tree, *id, *field, *to),
            Write::Field(At::New(kind), field, _) => self.keeps(kind, *field).then_some(NOT_OPEN),
            // Whose body it is, is never an edit's to say, not of one brought back either.
            Write::Tie(ty, _) if plain(ty) == BODY_OF => Some(RIGHTS),
            Write::Tie(_, ends) if ends.iter().any(|e| matches!(e, At::Whole)) => None,
            Write::Tie(_, ends) if ends.iter().any(hidden) => Some(NOT_OPEN),
            Write::Tie(ty, ends) => {
                (self.tie(ty)).or_else(|| ends.iter().any(body).then_some(RIGHTS))
            }
            Write::Other => Some(NOT_OPEN),
            Write::Itself(At::New(_) | At::Whole | At::Soul)
            | Write::Into(At::Whole | At::Soul)
            | Write::Field(At::Whole | At::Soul, ..) => None,
        }
    }

    /// Why an operator may not write `field` of node `id`, `to` where it is set whole, if it may not.
    fn operator_field(
        &self,
        tree: &Tree,
        id: Id,
        field: u64,
        to: Option<&Value>,
    ) -> Option<&'static str> {
        let h = tree.handle(id)?;
        if field == F_CLAIMS && h == tree.root() {
            return Some(CLAIMS);
        }
        let node = tree.node(h)?;
        let kind = node.kind().as_str();
        if self.keeps(kind, field) || plain(kind) == AUDIENCE_KIND {
            return Some(NOT_OPEN);
        }
        // A thing goes by the entry it borrows where the world has that one, else by its own kind's.
        let entry = |v: &'_ Value| match v {
            Value::Text(t) => Some(t.as_str().to_owned()),
            _ => None,
        };
        let borrows = node.fields().get(&F_BORROWS).and_then(entry);
        let shuts = |k: &str| {
            let k = plain(k);
            self.kinds.contains_key(k)
                || self.kept.contains_key(k)
                || self.rights.locks.contains_key(k)
        };
        // Of an entry it is to go by, too: its own undo would be refused else.
        let entries = [borrows.clone(), to.and_then(entry)];
        let right = of_a_body(tree, id)
            || [F_OWNER, F_ACCESS].contains(&field)
            || self.rights.locks(kind, field)
            || borrows.is_some_and(|k| self.rights.locks(&k, field))
            || field == F_BORROWS && (shuts(kind) || entries.iter().flatten().any(|k| shuts(k)));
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

    /// Refuses `effects`, all that an edit of `actor`'s is about to write on `tree`, or, `turned`, an undo or a redo,
    /// when `actor` is an operator and one of them is not its to write. Each way by which an edit, an undo or a redo
    /// reaches the log asks this last, with the very effects it then writes.
    pub(crate) fn open_to_operator(
        &self,
        actor: Actor,
        tree: &Tree,
        effects: &[Effect],
        turned: bool,
    ) -> Result<(), Refused> {
        if !operator::acts(actor) {
            return Ok(());
        }
        let by = self.with_defined(tree);
        let refused = |w: &Write| by.why_not(tree, w);
        match written(tree, effects, turned).iter().find_map(refused) {
            Some(name) => Err(no(None, name)),
            None => Ok(()),
        }
    }

    /// Of the `places` a receipt of `actor`'s is to name, by their things, those it may be told of.
    pub(crate) fn told_to_operator(
        &self,
        actor: Actor,
        tree: &Tree,
        mut places: BTreeSet<(Id, u64)>,
    ) -> BTreeSet<(Id, u64)> {
        places.retain(|(thing, _)| !self.kept_from_operator(actor, tree, *thing));
        places
    }

    /// Whether `actor` is an operator of the site, who is not told of `thing`.
    pub(crate) fn kept_from_operator(&self, actor: Actor, tree: &Tree, thing: Id) -> bool {
        operator::acts(actor) && self.hidden_from_all(tree, thing)
    }

    /// What an edit's or an undo's receipt says of what it `filed` in their places: what nobody can board
    /// ([`crate::edit_places::nobody_boards`]) and what lies farther off than a step
    /// ([`crate::edit_places::far_to_board`]), of what `actor` is told of.
    pub(crate) fn filed_to_operator(
        &self,
        actor: Actor,
        tree: &Tree,
        filed: crate::edit_places::Filed,
    ) -> [Option<(&'static str, String)>; 2] {
        let nobody = self.told_to_operator(actor, tree, filed.nobody);
        let mut apart = filed.apart;
        apart.retain(|thing, _| !self.kept_from_operator(actor, tree, *thing));
        [
            crate::edit_places::nobody_boards(tree, &nobody),
            crate::edit_places::far_to_board(&apart),
        ]
    }
}
