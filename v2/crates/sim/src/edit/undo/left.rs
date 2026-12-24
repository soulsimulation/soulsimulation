//! What an edit left of each fact that its undo writes, and which of those somebody changed since.
//!
//! An undo takes back what its edit wrote, fact by fact: a thing's place, each field, that a thing is there at all. A
//! fact that still reads as the edit left it is taken back. One that has changed since is somebody else's by now: it
//! stays as it is, the undo goes on, and [`Stays`] names it. So nothing that happens to a thing afterwards, whoever does
//! it, shuts the creator's older edits of it or of anything else. A redo is the same, of what its undo wrote.
//!
//! - **What the edit did not write is not compared.** A paint is taken back off a lamp that somebody lit since.
//! - **A thing an edit placed goes while it stands where it was put**, whatever became of its states there. Carried off,
//!   it stays. So does one with something of somebody else's in it.
//! - **The place of a thing that goes from stop to stop by itself** ([`F_CALLS`]) is the world's own, also where its line
//!   let go of it: it is taken back wherever it has come to, and it sets off anew. Not while somebody is in it or
//!   something was put on it since: that is refused [`IN_USE`], for a while. A redo puts it where the edit had put it.
//! - **What only makes sense together goes together** ([`together`]), or stays together: which entry a thing borrows and
//!   everything it has by it, its owner and who may use it, the ends of a link and what the edit wrote on them, and the
//!   things that take turns in one slot.
//! - **What can never be taken back any more is no reason to refuse either:** a thing that is gone, one whose place is
//!   gone, a definition that things are still of. It is named with the rest.

use super::unset::Unset;
use super::{Asides, SKY, WEATHER, Write, subtree};
use crate::activity::carry;
use replica::activity;
use replica::edit::{IN_USE, Refused, in_use_on, rows_written};
use replica::effects::{Actor, Body, Change, Part, TransferRec};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose};
use replica::schedule::calls::F_CALLS;
use replica::schedule::{F_COURSE, F_STEER};
use replica::sky;
use replica::tree::{F_BORROWS, Place, Tree};
use replica::who_may::{F_ACCESS, F_OWNER};
use replica::world_model::{Audience, named, plain, show};
use std::collections::{BTreeMap, BTreeSet};

/// A fact of a thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    /// Where it is.
    Place,
    /// Its field of this number.
    Field(u64),
    /// That it is there, or is not.
    There,
    /// What joins it to another thing.
    Join,
}

/// Why a fact stays as it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It has changed since, by whom when the history saw it.
    Changed(Option<Actor>),
    /// This is in it, put there since.
    Holds(Id),
    /// Things are still of the kind it defines.
    InUse,
    /// It is gone itself.
    Gone,
    /// What it was in, or was joined to, is gone.
    Nowhere,
    /// It only makes sense with this, which stays.
    With(Id),
    /// The world has no way back from it: a field's first value, where no value reads as none.
    Never,
}

/// A fact that an undo or a redo left as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stays {
    pub thing: Id,
    /// The thing's kind, which one that is gone has nowhere else.
    pub kind: Name,
    pub fact: Fact,
    pub why: Why,
}

/// Where a thing is, and whether it is in motion there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct At {
    parent: Option<Id>,
    slot: Option<u64>,
    place: Option<Place>,
    moving: bool,
}

/// What the fact that a write changes reads as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reads {
    /// Not compared: a thing brought back, a link, and the sky, which has a rule of its own (`super::Sky`).
    Nothing,
    Place(Option<At>),
    /// A field's hash, none for one that is not there or holds what reads the same (`super::unset`).
    Field(Option<Hash>),
}

/// What an edit left of the fact that one write of its inverse changes.
#[derive(Clone, Debug)]
pub(super) struct Left {
    reads: Reads,
    /// The thing's kind then; none for a link.
    kind: Option<Name>,
    /// The thing and all that was in it, of one that is taken away; and what was in it directly, of one that is moved or
    /// given another entry to borrow.
    within: BTreeSet<Id>,
    /// The writes of one number are taken back together or not at all.
    with: usize,
}

impl Left {
    pub(super) fn within(&self) -> impl Iterator<Item = Id> + '_ {
        self.within.iter().copied()
    }
}

fn at(tree: &Tree, id: Id) -> Option<At> {
    let n = tree.node(tree.handle(id)?)?;
    Some(At {
        parent: n.parent(),
        slot: n.slot(),
        place: n.place(),
        moving: n.moved().is_some(),
    })
}

/// Where `id` reads as standing: one that an undo put beside its place, and that nobody has moved since, stands at its
/// place for the edits before.
fn reads_at(tree: &Tree, id: Id, beside: &Asides) -> Option<At> {
    let mut at = at(tree, id)?;
    if let (Some(place), Some(a)) = (&mut at.place, beside.get(&id))
        && place.position == a.at
    {
        place.position = a.from;
    }
    Some(at)
}

/// The node that a write is about; none for a link.
pub(super) fn node_of(change: &Change) -> Option<Id> {
    match change {
        Change::Create { node, .. }
        | Change::Remove { node }
        | Change::Reparent { node, .. }
        | Change::Set { node, .. }
        | Change::Rows { node, .. } => Some(*node),
        _ => None,
    }
}

fn kind_of(tree: &Tree, id: Id) -> Option<Name> {
    Some(tree.node(tree.handle(id)?)?.kind().clone())
}

fn hash(v: &Value) -> Hash {
    let bytes = encode(v).unwrap_or_else(|_| unreachable!("a value a tree holds"));
    Hash::of(Purpose::StatePrivate, &bytes)
}

/// The hash of `node`'s field `k` as it reads: a field kept in blocks by theirs, so a ground as large as the world is
/// not encoded whole for it (#10197).
fn field(unset: &Unset<'_>, node: Id, k: u64) -> Option<Hash> {
    let h = unset.tree.handle(node)?;
    let n = unset.tree.node(h)?;
    let v = n.fields().get(&k)?;
    if unset.of(&n)(k).as_ref() == Some(v) {
        return None;
    }
    Some(unset.tree.blocks_hash(h, k).unwrap_or_else(|| hash(v)))
}

/// What the world alone writes on a thing: an assembly's facts (E209), what it says of a load left held (#9464) or in the
/// air (#9493), where a thing it moves itself walks (#10179) or drives (#4932, #10182). And a part's origin, which one
/// laid back keeps empty (#5453).
fn worlds_own(k: u64) -> bool {
    [
        crate::structure::F_WAITS,
        crate::structure::F_BRACED,
        crate::structure::F_KEEPS,
        carry::F_LEFT_HELD,
        carry::F_LEFT_IN_AIR,
        carry::F_ORIGIN,
        replica::roam::F_ROAM,
        replica::roam::F_ROAM_NOW,
        F_COURSE,
        F_STEER,
        F_CALLS,
    ]
    .contains(&k)
}

/// The hash of `fields` of `node` as they read, each by its number.
pub(super) fn fields(unset: &Unset<'_>, node: Id, fields: impl IntoIterator<Item = u64>) -> Hash {
    let read = |k| Some((k, field(unset, node, k)?.to_value()));
    hash(&Value::Map(fields.into_iter().filter_map(read).collect()))
}

/// Whether `field` of `node` is the sky's, on the world's root.
fn of_the_sky(tree: &Tree, node: Id, field: u64) -> bool {
    tree.handle(node) == Some(tree.root()) && SKY.iter().any(|facts| facts.contains(&field))
}

/// What the fact that `change` writes reads as now.
fn reads(unset: &Unset<'_>, change: &Change, beside: &Asides) -> Reads {
    let tree = unset.tree;
    match change {
        Change::Remove { node } | Change::Reparent { node, .. } => {
            Reads::Place(reads_at(tree, *node, beside))
        }
        Change::Set { node, field: k, .. } if of_the_sky(tree, *node, *k) => Reads::Nothing,
        // What a thing has by the entry it borrows is read by that entry alone.
        Change::Set { node, field: k, .. } if *k == F_BORROWS => {
            let n = tree.handle(*node).and_then(|h| tree.node(h));
            let all = n.map(|n| n.fields().keys().copied().collect::<Vec<_>>());
            let all = all.map(|all| all.into_iter().filter(|k| !worlds_own(*k)));
            Reads::Field(all.map(|all| fields(unset, *node, all)))
        }
        // Who may use a thing says little without whose it is.
        Change::Set { node, field: k, .. } if [F_OWNER, F_ACCESS].contains(k) => {
            Reads::Field(Some(fields(unset, *node, [F_OWNER, F_ACCESS])))
        }
        Change::Set { node, field: k, .. } => Reads::Field(field(unset, *node, *k)),
        Change::Rows {
            node,
            field: k,
            rows,
            len,
        } => {
            let n = tree.handle(*node).and_then(|h| tree.node(h));
            let now = n.and_then(|n| n.fields().get(k).cloned());
            let rows: Vec<&Value> = rows.iter().collect();
            // Only the rows it writes, while the field keeps its length.
            let own = now.filter(|_| len.is_none());
            let own = own.and_then(|now| rows_written(&now, &now, &rows));
            Reads::Field(match own {
                Some((own, _)) => Some(hash(&own)),
                None => field(unset, *node, *k),
            })
        }
        _ => Reads::Nothing,
    }
}

/// What the edit whose inverse is `writes` and that wrote `part` left of each fact they change, on the tree after it.
pub(super) fn left(unset: &Unset<'_>, writes: &[Write], part: &Part, beside: &Asides) -> Vec<Left> {
    let tree = unset.tree;
    let of = |(i, w): (usize, &Write)| Left {
        reads: reads(unset, &w.change, beside),
        kind: match &w.change {
            Change::Create { kind, .. } => Some(kind.clone()),
            c => node_of(c).and_then(|id| kind_of(tree, id)),
        },
        within: match &w.change {
            Change::Remove { node } => subtree(tree, *node).into_iter().collect(),
            Change::Reparent { node, .. } => directly_in(tree, *node),
            Change::Set { node, field, .. } if *field == F_BORROWS => directly_in(tree, *node),
            _ => BTreeSet::new(),
        },
        with: i,
    };
    let mut left: Vec<Left> = writes.iter().enumerate().map(of).collect();
    together(tree, writes, part, &mut left);
    left
}

/// Has `next`, which reverses what an undo or a redo wrote, put each thing where the edit had left it, as `left` of its
/// `writes` has it: a thing that goes by itself stood elsewhere by then, and that place was nobody's doing.
pub(super) fn where_it_was_put(next: &mut [Write], writes: &[Write], left: &[Left]) {
    let mut put: BTreeMap<Id, At> = BTreeMap::new();
    for (w, l) in writes.iter().zip(left) {
        if let (Some(id), Reads::Place(Some(at))) = (node_of(&w.change), l.reads) {
            put.insert(id, at);
        }
    }
    for w in next {
        let (Change::Create { node, pose, .. } | Change::Reparent { node, pose, .. }) =
            &mut w.change
        else {
            continue;
        };
        let Some(at) = put.get(node) else { continue };
        let same = (at.parent, at.slot) == (Some(pose.frame.node), pose.frame.slot);
        if let Some(place) = at.place.filter(|_| same) {
            pose.position = place.position;
            pose.orientation = place.orientation;
            pose.support = place.support;
        }
    }
}

/// The number of the writes that `i` goes with.
fn number(with: &mut [usize], mut i: usize) -> usize {
    while with[i] != i {
        with[i] = with[with[i]];
        i = with[i];
    }
    i
}

/// Gives the writes that only make sense together one number (the module's notes).
fn together(tree: &Tree, writes: &[Write], part: &Part, left: &mut [Left]) {
    let mut with: Vec<usize> = (0..writes.len()).collect();
    let mut join = |all: &[usize]| {
        for pair in all.windows(2) {
            let (a, b) = (number(&mut with, pair[0]), number(&mut with, pair[1]));
            with[a.max(b)] = a.min(b);
        }
    };
    let mut of: BTreeMap<Id, Vec<usize>> = BTreeMap::new();
    for (i, w) in writes.iter().enumerate() {
        match &w.change {
            Change::Remove { .. } => {
                for id in left[i].within() {
                    of.entry(id).or_default().push(i);
                }
            }
            c => {
                if let Some(id) = node_of(c) {
                    of.entry(id).or_default().push(i);
                }
            }
        }
    }
    let sets = |i: usize| match &writes[i].change {
        Change::Set { field, .. } | Change::Rows { field, .. } => Some(*field),
        _ => None,
    };
    for (id, all) in &of {
        let fields: Vec<usize> = all.iter().copied().filter(|i| sets(*i).is_some()).collect();
        if fields.iter().any(|i| sets(*i) == Some(F_BORROWS)) {
            join(&fields);
        }
        let some = |which: &dyn Fn(u64) -> bool| -> Vec<usize> {
            let all = fields.iter().copied();
            all.filter(|i| sets(*i).is_some_and(which)).collect()
        };
        join(&some(&|k| [F_OWNER, F_ACCESS].contains(&k)));
        if tree.handle(*id) == Some(tree.root()) {
            join(&some(&|k| {
                SKY[WEATHER].contains(&k) || k == sky::F_WEATHER_UNTIL
            }));
        }
    }
    // A link, with what the edit wrote on both its ends.
    let mut ends: BTreeMap<Id, ([Id; 2], Vec<usize>)> = BTreeMap::new();
    for e in &part.effects {
        let Body::Changes(cs) = &e.body else { continue };
        for c in cs {
            if let Change::Link { link, ends: at, .. } = &c.change {
                ends.insert(*link, (*at, Vec::new()));
            }
        }
    }
    for (i, w) in writes.iter().enumerate() {
        match &w.change {
            Change::Link { link, ends: at, .. } => {
                ends.entry(*link).or_insert((*at, Vec::new())).1.push(i);
            }
            Change::Unlink { link } => {
                if let Some((_, own)) = ends.get_mut(link) {
                    own.push(i);
                }
            }
            _ => {}
        }
    }
    for (at, mut all) in ends.into_values() {
        all.extend(at.iter().filter_map(|id| of.get(id)).flatten());
        join(&all);
    }
    // The things that take turns in one slot.
    let mut slots: BTreeMap<(Id, u64), usize> = BTreeMap::new();
    for (i, w) in writes.iter().enumerate() {
        let from = match (&w.change, left[i].reads) {
            (Change::Remove { .. } | Change::Reparent { .. }, Reads::Place(Some(at))) => {
                at.parent.zip(at.slot)
            }
            _ => None,
        };
        let to = match &w.change {
            Change::Create { pose, .. } | Change::Reparent { pose, .. } => {
                pose.frame.slot.map(|slot| (pose.frame.node, slot))
            }
            _ => None,
        };
        for slot in from.into_iter().chain(to) {
            let first = *slots.entry(slot).or_insert(i);
            join(&[first, i]);
        }
    }
    for (i, l) in left.iter_mut().enumerate() {
        l.with = number(&mut with, i);
    }
}

/// Whether the thing with these `fields` has a line it goes on by itself, from stop to stop. What had one once says an
/// empty one.
pub(super) fn has_line(fields: &BTreeMap<u64, Value>) -> bool {
    matches!(fields.get(&F_CALLS), Some(Value::Map(m)) if !m.is_empty())
}

fn directly_in(tree: &Tree, node: Id) -> BTreeSet<Id> {
    let in_it = tree.handle(node).and_then(|h| tree.children(h));
    let in_it = in_it.unwrap_or(&[]).iter().filter_map(|h| tree.node(*h));
    in_it.map(|n| n.id()).chain([node]).collect()
}

/// Whether `node` is somebody's body.
fn is_body(tree: &Tree, node: Id) -> bool {
    let mut links = tree.links_at(node).iter();
    links.any(|e| plain(tree.ty(e).as_str()) == "souls:body-of")
}

/// Who is in `node` now, at any depth, and what is there that was not among `within`: with `deep` at any depth too, else
/// in it directly. A game begun on it since is no thing: it ends with what it is played on, as it does when that is
/// removed by hand.
fn others(tree: &Tree, node: Id, within: &BTreeSet<Id>, deep: bool) -> (Option<Id>, Option<Id>) {
    let top = tree.handle(node);
    let (mut who, mut what) = (None, None);
    let mut stack: Vec<_> = tree.handle(node).into_iter().collect();
    while let Some(h) = stack.pop() {
        for &c in tree.children(h).unwrap_or(&[]) {
            let Some(n) = tree.node(c) else { continue };
            if is_body(tree, n.id()) {
                who.get_or_insert(n.id());
            } else if within.contains(&n.id()) || !(deep || Some(h) == top) {
                stack.push(c);
            } else if activity::Node::from_fields(n.fields()).is_err() {
                what.get_or_insert(n.id());
            }
        }
    }
    (who, what)
}

fn in_use<T>(detail: String) -> Result<T, Refused> {
    Err(Refused {
        op: None,
        name: IN_USE,
        detail,
    })
}

/// Refuses for `who` is in `thing`.
fn somebody_in<T>(tree: &Tree, who: Id, thing: Id) -> Result<T, Refused> {
    in_use(format!(
        "{} is in {} now; next: ask again once they are out of it",
        named(tree, &BTreeSet::from([who])),
        show(thing)
    ))
}

/// Who changed each fact since of the things that the edits kept name, as the world's parts tell it. A creator's own
/// changes are not told: an edit between is taken back before the one it hides.
#[derive(Debug, Default)]
pub(super) struct Since(BTreeMap<Id, (usize, BTreeMap<Fact, Actor>)>);

impl Since {
    /// An edit kept names `ids`.
    pub(super) fn watch(&mut self, ids: impl IntoIterator<Item = Id>) {
        for id in ids {
            self.0.entry(id).or_default().0 += 1;
        }
    }

    /// The edit that named `ids` is kept no more.
    pub(super) fn forget(&mut self, ids: impl IntoIterator<Item = Id>) {
        for id in ids {
            if let Some((edits, _)) = self.0.get_mut(&id) {
                *edits -= 1;
                if *edits == 0 {
                    self.0.remove(&id);
                }
            }
        }
    }

    #[cfg(test)]
    pub(super) fn watched(&self) -> usize {
        self.0.len()
    }

    /// The world wrote `part`.
    pub(super) fn saw(&mut self, part: &Part) {
        if self.0.is_empty() {
            return;
        }
        for e in &part.effects {
            let actor = e.envelope.actor;
            if matches!(actor, Actor::Creator(_)) {
                continue;
            }
            let mut tell = |id: Id, fact: Fact| {
                if let Some((_, facts)) = self.0.get_mut(&id) {
                    facts.insert(fact, actor);
                }
            };
            match &e.body {
                Body::Changes(cs) => {
                    for c in cs {
                        match &c.change {
                            Change::Reparent { node, .. } => tell(*node, Fact::Place),
                            Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
                                tell(*node, Fact::Field(*field));
                            }
                            Change::Remove { node } => tell(*node, Fact::There),
                            _ => {}
                        }
                    }
                }
                Body::Transfer(TransferRec::Leave { node, .. }) => tell(*node, Fact::Place),
                _ => {}
            }
        }
    }

    fn by(&self, id: Id, fact: Fact) -> Option<Actor> {
        self.0.get(&id)?.1.get(&fact).copied()
    }

    /// The field of `id` somebody changed since, of those told.
    fn field(&self, id: Id) -> Option<u64> {
        let mut facts = self.0.get(&id)?.1.keys();
        facts.find_map(|f| match f {
            Fact::Field(k) if !worlds_own(*k) => Some(*k),
            _ => None,
        })
    }
}

/// What becomes of one write.
enum Then {
    /// Its fact is as the edit left it.
    Taken,
    /// Its fact reads as it would after it already.
    Done,
    /// Its fact stays.
    Stays(Fact, Why),
}

/// What becomes of `change`, whose fact the edit left as `left`.
fn then(
    unset: &Unset<'_>,
    change: &Change,
    left: &Left,
    since: &Since,
    beside: &Asides,
) -> Result<Then, Refused> {
    let tree = unset.tree;
    let Some(node) = node_of(change) else {
        return Ok(Then::Taken);
    };
    let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
        return Ok(match change {
            Change::Remove { .. } => Then::Done,
            _ => Then::Stays(Fact::There, Why::Gone),
        });
    };
    let as_left = reads(unset, change, beside) == left.reads;
    let changed = |fact| Then::Stays(fact, Why::Changed(since.by(node, fact)));
    // Where a thing with a line is, or was let go of by one, is the world's own.
    let worlds_place = || {
        let had_one = n.fields().contains_key(&F_CALLS);
        has_line(n.fields()) || had_one && since.by(node, Fact::Place) == Some(Actor::World)
    };
    Ok(match change {
        Change::Remove { .. } => {
            if !as_left && !worlds_place() {
                return Ok(changed(Fact::Place));
            }
            match others(tree, node, &left.within, true) {
                (Some(who), _) => return somebody_in(tree, who, node),
                (None, Some(what)) => Then::Stays(Fact::There, Why::Holds(what)),
                (None, None) => Then::Taken,
            }
        }
        Change::Reparent { pose, from, .. } => {
            let here = at(tree, node);
            let place = Place {
                position: pose.position,
                orientation: pose.orientation,
                support: pose.support,
            };
            let back = At {
                parent: Some(pose.frame.node),
                slot: pose.frame.slot,
                place: Some(place),
                moving: false,
            };
            if here == Some(back) {
                return Ok(Then::Done);
            }
            if !worlds_place() {
                return Ok(match as_left {
                    true => Then::Taken,
                    false => changed(Fact::Place),
                });
            }
            if (n.parent(), n.slot()) != (Some(from.node), from.slot) {
                return Ok(changed(Fact::Place));
            }
            match others(tree, node, &left.within, false) {
                (Some(who), _) => return somebody_in(tree, who, node),
                (None, Some(what)) => {
                    let h = tree.handle(what).and_then(|h| tree.node(h));
                    let all = h.is_some_and(|n| n.audience() == Audience::Everyone);
                    return in_use(format!(
                        "{} is on {}, put there since; next: ask again once it is taken off",
                        if all {
                            show(what)
                        } else {
                            "something".to_owned()
                        },
                        show(node)
                    ));
                }
                (None, None) => Then::Taken,
            }
        }
        Change::Set { field: k, to, .. } => {
            let k = *k;
            if as_left {
                // The places it has by the entry it borrows go with it, so nothing may be in them since.
                let since = (k == F_BORROWS).then(|| others(tree, node, &left.within, false));
                return match since {
                    Some((Some(who), _)) => somebody_in(tree, who, node),
                    Some((None, Some(what))) => Ok(Then::Stays(Fact::Field(k), Why::Holds(what))),
                    _ => Ok(Then::Taken),
                };
            }
            let none = unset.of(&n)(k);
            let now = n.fields().get(&k).filter(|v| none.as_ref() != Some(*v));
            // What goes with others is as good as taken back only when they are too.
            let alone = ![F_BORROWS, F_OWNER, F_ACCESS].contains(&k);
            if alone && now == Some(to).filter(|v| none.as_ref() != Some(*v)) {
                return Ok(Then::Done);
            }
            let other = match k {
                F_OWNER if since.by(node, Fact::Field(k)).is_none() => F_ACCESS,
                F_ACCESS if since.by(node, Fact::Field(k)).is_none() => F_OWNER,
                F_BORROWS => since.field(node).unwrap_or(k),
                k => k,
            };
            match since.by(node, Fact::Field(other)) {
                Some(_) => changed(Fact::Field(other)),
                None => changed(Fact::Field(k)),
            }
        }
        Change::Rows { field: k, .. } => match as_left {
            true => Then::Taken,
            false => changed(Fact::Field(*k)),
        },
        _ => Then::Taken,
    })
}

/// The things of `within`, taken away with `node` when they were in it, that are somewhere else by now: the topmost of
/// each. They stay where they are.
fn elsewhere(tree: &Tree, node: Id, within: &BTreeSet<Id>) -> Vec<Id> {
    let here: BTreeSet<Id> = subtree(tree, node).into_iter().collect();
    let gone: BTreeSet<Id> = within.difference(&here).copied().collect();
    let up = |id: Id| tree.node(tree.handle(id)?)?.parent();
    let top = |id: &Id| up(*id).is_some_and(|p| !gone.contains(&p));
    gone.iter().copied().filter(top).collect()
}

/// Which of `writes`, an edit's inverse, are written on the tree as it stands, and what stays as it is; `left` is what
/// the edit left of their facts. Refused [`IN_USE`] while somebody is in what would go.
pub(super) fn admit(
    unset: &Unset<'_>,
    writes: &[Write],
    left: &[Left],
    since: &Since,
    beside: &Asides,
) -> Result<(Vec<Write>, Vec<Stays>), Refused> {
    let tree = unset.tree;
    let alive = |id: Id| tree.handle(id).is_some();
    let mut stays = Vec::new();
    let mut stay = |i: usize, thing: Id, fact: Fact, why: Why| {
        let kind = kind_of(tree, thing).or_else(|| left[i].kind.clone());
        if let Some(kind) = kind {
            stays.push(Stays {
                thing,
                kind,
                fact,
                why,
            });
        }
    };
    // The numbers whose writes all stay, each with the thing it is for; the writes that are not needed; and the things
    // that come back.
    let mut held: BTreeMap<usize, Id> = BTreeMap::new();
    let mut done: BTreeSet<usize> = BTreeSet::new();
    let mut back: BTreeSet<Id> = BTreeSet::new();
    for (i, (w, l)) in writes.iter().zip(left).enumerate() {
        match &w.change {
            Change::Create { node, pose, .. } => {
                let into = pose.frame.node;
                if back.contains(&into) || alive(into) {
                    back.insert(*node);
                } else {
                    stay(i, *node, Fact::There, Why::Nowhere);
                    held.entry(l.with).or_insert(*node);
                }
            }
            Change::Link { link, ends, .. } => {
                let there = |id: &&Id| alive(**id) || back.contains(*id);
                if tree.link(*link).is_some() {
                    done.insert(i);
                } else if !ends.iter().all(|id| there(&id)) {
                    done.insert(i);
                    if let Some(end) = ends.iter().find(|id| alive(**id)) {
                        stay(i, *end, Fact::Join, Why::Nowhere);
                    }
                }
            }
            Change::Unlink { link } => {
                if tree.link(*link).is_none() {
                    done.insert(i);
                }
            }
            change => match then(unset, change, l, since, beside)? {
                Then::Taken => {}
                Then::Done => {
                    done.insert(i);
                }
                Then::Stays(fact, why) => {
                    let node = node_of(change).expect("a write of a node's fact");
                    stay(i, node, fact, why);
                    held.entry(l.with).or_insert(node);
                }
            },
        }
    }
    // A definition is not taken from under the things that are of its kind (#3697).
    loop {
        let goes = writes.iter().zip(left).enumerate();
        let goes = goes.filter(|(i, (_, l))| !done.contains(i) && !held.contains_key(&l.with));
        let goes = goes.filter_map(|(i, (w, _))| match w.change {
            Change::Remove { node } => Some((Some(i), node)),
            _ => None,
        });
        let goes: Vec<(Option<usize>, Id)> = goes.collect();
        match in_use_on(tree, &goes) {
            Ok(()) => break,
            Err(Refused { op: Some(i), .. }) => {
                let node = node_of(&writes[i].change).expect("a removal");
                stay(i, node, Fact::There, Why::InUse);
                held.insert(left[i].with, node);
            }
            Err(e) => return Err(e),
        }
    }
    let mut out = Vec::new();
    let mut made: BTreeSet<Id> = BTreeSet::new();
    for (i, (w, l)) in writes.iter().zip(left).enumerate() {
        if let Some(cause) = held.get(&l.with) {
            // What stays only for another's sake is named too, once.
            if let Some(node) = node_of(&w.change).filter(|n| n != cause) {
                stay(i, node, Fact::There, Why::With(*cause));
            }
            continue;
        }
        if done.contains(&i) {
            continue;
        }
        let there = |id: Id| alive(id) || made.contains(&id);
        match &w.change {
            Change::Remove { node } => {
                for id in elsewhere(tree, *node, &l.within) {
                    let by = since.by(id, Fact::Place);
                    stay(i, id, Fact::Place, Why::Changed(by));
                }
            }
            // What it was in stays away, or is gone: one that was in it when it was taken away goes with it.
            Change::Create { node, pose, .. } => {
                if !there(pose.frame.node) {
                    stay(i, *node, Fact::There, Why::With(pose.frame.node));
                    continue;
                }
                made.insert(*node);
            }
            Change::Link { ends, .. } if !ends.iter().all(|id| there(*id)) => continue,
            _ => {}
        }
        out.push(w.clone());
    }
    // One word for each thing that only stays for another's.
    let mut seen: BTreeSet<Id> = BTreeSet::new();
    let own = |s: &Stays| !matches!(s.why, Why::With(_));
    seen.extend(stays.iter().filter(|s| own(s)).map(|s| s.thing));
    let mut said: BTreeSet<(Id, Fact)> = BTreeSet::new();
    stays.retain(|s| match own(s) {
        true => said.insert((s.thing, s.fact)),
        false => seen.insert(s.thing),
    });
    Ok((out, stays))
}
