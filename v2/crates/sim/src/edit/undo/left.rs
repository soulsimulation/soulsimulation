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
//! - **What goes behind another on its line is put back only where it goes with it again** ([`alone`]): that one stands, and
//!   it comes behind it as it was. Else it would stand on the way by itself, where the line stops before it and waits
//!   for ever. So one that was moved stays where it is; one that was taken away is back, for it has to be somewhere. Both
//!   are named ([`Why::GoneOn`]), and what to do about it. One that goes behind that very one again keeps the place it
//!   has there ([`Why::Behind`]).
//! - **What only makes sense together goes together** ([`together`]), or stays together: which entry a thing borrows and
//!   everything it has by it, what it is drawn by and its boxes, its owner and who may use it, the ends of a link and
//!   what the edit wrote on them, and the things that take turns in one slot.
//! - **Nothing is shown again as a kind whose definition is gone since** ([`Why::Nowhere`], #11801): it keeps its look,
//!   and its boxes with it.
//! - **What stayed is asked again** ([`Kept`]) by the undo after a redo, and by the redo after that: it is taken back if it
//!   can be by then, else named again. So no answer says less than what stayed.
//! - **What has something else in its place by now, and no other spot, stays too** ([`Held`], [`Why::Taken`]).
//! - **Ground that stays keeps what the edit had put on it** ([`goes_with`], #10541): a thing that was lifted with it, or
//!   lowered, stands as it does, for its place before is in that ground or in the air over it; and a place that the edit
//!   laid there, or changed, still says what the ground is.
//! - **Nothing goes back into ground that is another by now** ([`sunk`], #10541): a thing that a newer edit's hill would
//!   bury, or its pit leave in the air, stays where it is, or stays away, and is named with that ground.
//! - **What something stands on stays** ([`unheld`], [`Why::Holds`]): a cup on a table that was put beside it, not in it.
//! - **What can never be taken back any more is no reason to refuse either:** a thing that is gone, one whose place is
//!   gone, a definition that things are still of. It is named with the rest.

use super::unset::Unset;
use super::{BY_HAND, Beside, Held, Newer, SKY, WEATHER, Write, subtree};
use crate::activity::carry;
use crate::courses::lines::COUPLES;
use crate::edit::is_body;
use crate::edit::terrain::lies_otherwise;
use crate::ground::scene::{F_TILES, PLACE, Terrain};
use replica::activity;
use replica::edit::claims::F_PARAMS;
use replica::edit::{IN_USE, Refused, in_use_on, rows_cut, rows_written};
use replica::effects::{Actor, Body, Change, Part, TransferRec};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose};
use replica::kinds::defined::{self, F_SHOWN_AS};
use replica::kinds::solid::F_SOLIDS;
use replica::pose::{Frame, Pose, Support, Vec3};
use replica::schedule::calls::{Calls, F_CALLS, on_its_way};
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
    /// A newer edit that stands wrote it.
    Edited,
    /// This is in it, or stands on it, put there since.
    Holds(Id),
    /// Things are still of the kind it defines.
    InUse,
    /// It is gone itself.
    Gone,
    /// What it was in, was joined to or was shown as is gone.
    Nowhere,
    /// It only makes sense with this, which stays; the thing itself where that is another fact of it.
    With(Id),
    /// It went behind this on its line, and that is elsewhere by now, on its way or gone.
    GoneOn(Id),
    /// It goes behind this on its line again, wherever that is.
    Behind(Id),
    /// Something else stands there by now, this where it is known, and there is no other spot for it.
    Taken(Option<Id>),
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
pub(super) struct At {
    pub(super) parent: Option<Id>,
    pub(super) slot: Option<u64>,
    pub(super) place: Option<Place>,
    pub(super) moving: bool,
}

/// What the fact that a write changes reads as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Reads {
    /// Not compared: a thing brought back, a link, and the sky, which has a rule of its own (`super::Sky`).
    Nothing,
    Place(Option<At>),
    /// A field's hash, none for one that is not there or holds what reads the same (`super::unset`).
    Field(Option<Hash>),
    /// Of a field that says little without others, the hash of each of them that is there.
    Fields(BTreeMap<u64, Hash>),
}

/// What an edit left of the fact that one write of its inverse changes.
#[derive(Clone, Debug)]
pub(super) struct Left {
    pub(super) reads: Reads,
    /// The thing's kind then; none for a link.
    pub(super) kind: Option<Name>,
    /// The thing and all that was in it, of one that is taken away; and what was in it directly, of one that is moved or
    /// given another entry to borrow.
    pub(super) within: BTreeSet<Id>,
    /// Where the write puts a thing back on the open ground, that ground under it as the edit left it.
    pub(super) under: Option<Under>,
    /// Of a thing that is moved back, what stood on it as the edit left it, without being in it.
    pub(super) on: BTreeSet<Id>,
    /// The writes of one number are taken back together or not at all.
    pub(super) with: usize,
}

/// The height of the open ground at a spot, µm; none where it has no tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Under(pub(super) Option<i64>);

impl Left {
    pub(super) fn within(&self) -> impl Iterator<Item = Id> + '_ {
        self.within.iter().copied()
    }
}

/// What an undo or a redo of an edit left as it is, for the next but one: the writes that would have taken it back, with
/// what the edit left of their facts.
#[derive(Clone, Debug, Default)]
pub(super) struct Kept {
    pub(super) writes: Vec<Write>,
    pub(super) left: Vec<Left>,
    /// What was in each thing that was taken away, and is elsewhere by now.
    pub(super) within: BTreeMap<Id, Vec<Id>>,
}

impl Kept {
    /// The things it is about.
    pub(super) fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        let written = self.writes.iter().filter_map(|w| node_of(&w.change));
        let within = self.left.iter().flat_map(Left::within);
        let elsewhere = self.within.values().flatten().copied();
        written.chain(within).chain(elsewhere)
    }

    /// Has the edit whose inverse is `writes`, with `left` of their facts, ask for these again.
    pub(super) fn again(&self, writes: &mut Vec<Write>, left: &mut Vec<Left>) {
        for (w, l) in writes.iter().zip(left.iter_mut()) {
            if let Change::Remove { node } = &w.change {
                l.within.extend(self.within.get(node).into_iter().flatten());
            }
        }
        let mut with: BTreeMap<usize, usize> = BTreeMap::new();
        for (w, l) in self.writes.iter().zip(&self.left) {
            let first = *with.entry(l.with).or_insert(writes.len());
            writes.push(w.clone());
            left.push(Left {
                with: first,
                ..l.clone()
            });
        }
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

/// The places that `id`, standing at `at`, stands for: that one, the one that an undo put it beside, and where it stood
/// beside another already, that one's too.
pub(super) fn along(beside: &Beside, id: Id, at: Vec3) -> Vec<Vec3> {
    let mut all = vec![at];
    let mut last = at;
    while let Some(from) = beside.get(&(id, last)).filter(|p| !all.contains(p)) {
        last = *from;
        all.push(last);
    }
    all
}

/// Whether `id` stands where `left` has it, or beside that place ([`along`]).
fn stands_as(tree: &Tree, id: Id, left: &Reads, beside: &Beside) -> bool {
    let (Reads::Place(Some(then)), Some(now)) = (left, at(tree, id)) else {
        return false;
    };
    let Some(place) = now.place else {
        return false;
    };
    along(beside, id, place.position).into_iter().any(|p| {
        let place = Some(Place {
            position: p,
            ..place
        });
        At { place, ..now } == *then
    })
}

/// Where `id` reads as standing: one that an undo put beside its place, and that nobody has moved since, stands at its
/// place for the edits before.
fn reads_at(tree: &Tree, id: Id, beside: &Beside) -> Option<At> {
    let mut at = at(tree, id)?;
    if let Some(place) = &mut at.place
        && let Some(from) = beside.get(&(id, place.position))
    {
        place.position = *from;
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

/// The hash of each of `fields` of `node` that is there, as it reads.
pub(super) fn fields(
    unset: &Unset<'_>,
    node: Id,
    fields: impl IntoIterator<Item = u64>,
) -> BTreeMap<u64, Hash> {
    let read = |k| Some((k, field(unset, node, k)?));
    fields.into_iter().filter_map(read).collect()
}

/// Whether `field` of `node` is the sky's, on the world's root.
fn of_the_sky(tree: &Tree, node: Id, field: u64) -> bool {
    tree.handle(node) == Some(tree.root()) && SKY.iter().any(|facts| facts.contains(&field))
}

/// What the fact that `change` writes reads as now.
fn reads(unset: &Unset<'_>, change: &Change, beside: &Beside) -> Reads {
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
            let all = all.unwrap_or_default().into_iter();
            Reads::Fields(fields(unset, *node, all.filter(|k| !worlds_own(*k))))
        }
        // Who may use a thing says little without whose it is.
        Change::Set { node, field: k, .. } if [F_OWNER, F_ACCESS].contains(k) => {
            Reads::Fields(fields(unset, *node, [F_OWNER, F_ACCESS]))
        }
        Change::Set { node, field: k, .. } => Reads::Field(field(unset, *node, *k)),
        Change::Rows {
            node,
            field: k,
            rows,
            len,
        } => {
            let n = tree.handle(*node).and_then(|h| tree.node(h));
            let now = n.as_ref().and_then(|n| n.fields().get(k));
            let rows: Vec<&Value> = rows.iter().collect();
            // Only the rows it writes and, where it cuts the field to a length, those after it and how many there are: every
            // other stays as it is, so land laid on goes again though the land before it was shaped since (#10541).
            let own = now.and_then(|now| match len {
                None => rows_written(now, now, &rows).map(|(own, _)| own),
                Some(len) => rows_cut(now, &rows, *len),
            });
            Reads::Field(match own {
                Some(own) => Some(hash(&own)),
                None => field(unset, *node, *k),
            })
        }
        _ => Reads::Nothing,
    }
}

/// What the edit whose inverse is `writes` and that wrote `part` left of each fact they change, on the tree after it.
pub(super) fn left(unset: &Unset<'_>, writes: &[Write], part: &Part, beside: &Beside) -> Vec<Left> {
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
        under: None,
        on: BTreeSet::new(),
        with: i,
    };
    let mut left: Vec<Left> = writes.iter().enumerate().map(of).collect();
    let stand = standing(tree, writes);
    for (w, l) in writes.iter().zip(&mut left) {
        if let Change::Reparent { node, .. } = &w.change {
            l.on = on_it(tree, *node, &stand).into_iter().collect();
        }
    }
    together(tree, writes, part, &mut left);
    left
}

/// Notes the ground under each spot of it that `writes` put a thing back to, as it is on `tree`, which the edit has
/// just left so.
pub(super) fn lies(tree: &Tree, writes: &[Write], left: &mut [Left]) {
    let under = under(tree, writes);
    for (l, under) in left.iter_mut().zip(under) {
        l.under = under.map(|(_, under)| under);
    }
}

/// The open ground on which each of `writes` puts a thing, and that ground under it. Not of a place, which is a shape
/// on the ground and lies as the ground does.
fn under(tree: &Tree, writes: &[Write]) -> Vec<Option<(Id, Under)>> {
    let spot = |w: &Write| {
        let (kind, pose) = match &w.change {
            Change::Create { kind, pose, .. } => (Some(kind.clone()), pose),
            Change::Reparent { node, pose, .. } => (kind_of(tree, *node), pose),
            _ => return None,
        };
        let ground = pose.frame.node;
        let n = tree.node(tree.handle(ground)?)?;
        let on = pose.frame.slot.is_none() && n.fields().contains_key(&F_TILES);
        let place = kind.is_some_and(|k| plain(k.as_str()) == PLACE);
        (on && !place).then_some((ground, [pose.position.x, pose.position.z]))
    };
    let spots: Vec<_> = writes.iter().map(spot).collect();
    let mut at: BTreeMap<Id, Vec<[i64; 2]>> = BTreeMap::new();
    for (ground, p) in spots.iter().flatten() {
        at.entry(*ground).or_default().push(*p);
    }
    let read = |(ground, at): (Id, Vec<_>)| {
        let t = Terrain::under(tree, ground, &at).ok().flatten();
        (ground, t)
    };
    let grounds: BTreeMap<Id, Option<Terrain>> = at.into_iter().map(read).collect();
    let height = |(ground, [x, z]): (Id, [i64; 2])| {
        let t = grounds[&ground].as_ref();
        (ground, Under(t.and_then(|t| t.height_at(x, z))))
    };
    spots.into_iter().map(|s| s.map(height)).collect()
}

/// What stands on another thing without being in it, by the thing it stands on: of all beside or round the things that
/// `writes` take away or move. Not a body, for which the edit's own guard looks.
fn standing(tree: &Tree, writes: &[Write]) -> BTreeMap<Id, Vec<Id>> {
    let mut round = BTreeSet::new();
    for w in writes {
        let (Change::Remove { node } | Change::Reparent { node, .. }) = &w.change else {
            continue;
        };
        let up = |id: Id| tree.node(tree.handle(id)?)?.parent();
        let mut at = up(*node);
        while let Some(p) = at.filter(|p| round.insert(*p)) {
            at = up(p);
        }
    }
    let mut on: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    for p in round {
        let all = tree.handle(p).and_then(|h| tree.children(h)).unwrap_or(&[]);
        for n in all.iter().filter_map(|h| tree.node(*h)) {
            if let Some(Support::Surface { surface, .. }) = n.place().map(|at| at.support)
                && n.slot().is_none()
                && surface != p
                && surface != n.id()
                && !is_body(tree, n.id())
            {
                on.entry(surface).or_default().push(n.id());
            }
        }
    }
    on
}

/// What of `stand` ([`standing`]) stands on `node` or on anything in it.
fn on_it(tree: &Tree, node: Id, stand: &BTreeMap<Id, Vec<Id>>) -> Vec<Id> {
    if stand.is_empty() {
        return Vec::new();
    }
    let all: BTreeSet<Id> = subtree(tree, node).into_iter().collect();
    let on = all.iter().filter_map(|id| stand.get(id)).flatten();
    on.copied().filter(|id| !all.contains(id)).collect()
}

/// Has `next`, which reverses what an undo or a redo wrote, put each thing where the edit had left it, as `left` of its
/// `writes` has it: a thing that goes by itself stood elsewhere by then, and that place was nobody's doing. One that
/// stands beside its place reads as at it, and is put there, but for one that the edit had `found_there`: by its id,
/// where it stands and the place that stands for.
pub(super) fn where_it_was_put(
    next: &mut [Write],
    writes: &[Write],
    left: &[Left],
    found_there: impl Fn(Id, Vec3, Vec3) -> bool,
) {
    let mut put: BTreeMap<Id, At> = BTreeMap::new();
    for (w, l) in writes.iter().zip(left) {
        if let (Some(id), Reads::Place(Some(at))) = (node_of(&w.change), &l.reads) {
            put.insert(id, *at);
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
        if let Some(place) = at.place.filter(|_| same)
            && !found_there(*node, pose.position, place.position)
        {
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
        // #11801: a house's picture and its walls' boxes, else one shows an opening that the other has not.
        join(&some(&|k| [F_SHOWN_AS, F_PARAMS, F_SOLIDS].contains(&k)));
        // A field that is cut and laid on again (`Tree::rows_to`).
        for pair in fields.windows(2).filter(|p| sets(p[0]) == sets(p[1])) {
            join(pair);
        }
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
        let from = match (&w.change, &left[i].reads) {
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

/// What goes one behind the other on a line, as it stood where it was put down last: the first, then each of the others,
/// the nearest first.
pub(super) type Row = Vec<(Id, Place)>;

/// What a thing went with on a line, and where it is to stand with it.
#[derive(Clone, Debug)]
pub(super) struct Went {
    pub(super) row: Row,
    pub(super) at: Place,
}

/// The thing that `w` puts somewhere, and where.
fn put_by(w: &Write) -> Option<(Id, Place)> {
    let (Change::Create { node, pose, .. } | Change::Reparent { node, pose, .. }) = &w.change
    else {
        return None;
    };
    let place = Place {
        position: pose.position,
        orientation: pose.orientation,
        support: pose.support,
    };
    Some((*node, place))
}

/// What each thing that `writes` put somewhere goes with there, by the `row` it was of when it stood there.
pub(super) fn went(writes: &[Write], row: impl Fn(Id) -> Option<Row>) -> BTreeMap<Id, Went> {
    let put = writes.iter().filter_map(put_by);
    put.filter_map(|(id, at)| Some((id, Went { row: row(id)?, at })))
        .collect()
}

/// The thing that one with these `fields` goes behind on a line.
fn behind(fields: &BTreeMap<u64, Value>) -> Option<Id> {
    Calls::read(fields.get(&F_CALLS)?)?.behind
}

/// The row that `id` is of, when it goes with others.
pub(super) fn row(tree: &Tree, id: Id) -> Option<Row> {
    let node = |id: Id| tree.node(tree.handle(id)?);
    let n = node(id).filter(|n| has_line(n.fields()))?;
    let first = behind(n.fields()).unwrap_or(id);
    let stands = node(first)?.place()?;
    let all = tree.children(tree.handle(node(first)?.parent()?)?)?;
    let all = all.iter().filter_map(|h| tree.node(*h));
    let all = all.filter(|n| behind(n.fields()) == Some(first));
    let mut row: Row = all.filter_map(|n| Some((n.id(), n.place()?))).collect();
    let far = |p: &Place| {
        let d = |a: i64, b: i64| i128::from(a) - i128::from(b);
        let d = [
            d(p.position.x, stands.position.x),
            d(p.position.z, stands.position.z),
        ];
        d[0] * d[0] + d[1] * d[1]
    };
    row.sort_by_key(|(id, p)| (far(p), *id));
    row.insert(0, (first, stands));
    (row.len() > 1).then_some(row)
}

/// Where `b` is as `a` faces, µm: to its side, above it and before it.
fn seen_from(a: &Place, b: &Place) -> Option<[i128; 3]> {
    const ONE: i64 = 1_000_000;
    let [p, q] = [a.position, b.position];
    let d = [(q.x, p.x), (q.y, p.y), (q.z, p.z)].map(|(q, p)| i128::from(q) - i128::from(p));
    let along = |axis: Vec3| {
        let v = a.orientation.rotate(axis).ok()?;
        let by = [v.x, v.y, v.z].map(i128::from);
        Some((0..3).map(|k| d[k] * by[k]).sum::<i128>() / i128::from(ONE))
    };
    Some([
        along(Vec3::new(ONE, 0, 0))?,
        along(Vec3::new(0, ONE, 0))?,
        along(Vec3::new(0, 0, ONE))?,
    ])
}

/// How far off where it stood behind another a thing may stand and still go with it, µm: little beside [`COUPLES`], for
/// how far apart they stood is not known here.
const AS_IT_STOOD: i64 = COUPLES / 10;

fn as_it_stood(now: [i128; 3], then: [i128; 3]) -> bool {
    let off = (0..3).map(|k| (now[k] - then[k]).pow(2)).sum::<i128>();
    off <= i128::from(AS_IT_STOOD).pow(2)
}

/// Whether `b` stands behind `a` as it did in `was`.
fn coupled([a, b]: [&Place; 2], was: [&Place; 2]) -> bool {
    let both = seen_from(a, b).zip(seen_from(was[0], was[1]));
    both.is_some_and(|(now, then)| as_it_stood(now, then))
}

/// Of the things that went with others on a line, by their `rows`, those that would stand by themselves once `writes`
/// are written, each with the first of its row; and those that go with the others again. The first one put back leaves
/// those behind it that stand elsewhere. One that is put somewhere else than with them has nothing to do with them.
fn alone<'a>(
    tree: &Tree,
    writes: impl Iterator<Item = &'a Write>,
    rows: &BTreeMap<Id, Went>,
) -> (BTreeMap<Id, Id>, BTreeSet<Id>) {
    let (mut out, mut again) = (BTreeMap::new(), BTreeSet::new());
    if rows.is_empty() {
        return (out, again);
    }
    let to: BTreeMap<Id, Place> = writes.filter_map(put_by).collect();
    let spot = |p: &Place| [p.position.x, p.position.y, p.position.z].map(i128::from);
    let node = |id: Id| tree.node(tree.handle(id)?);
    let stands = |id: Id| to.get(&id).copied().or_else(|| node(id)?.place());
    for (id, Went { row, at }) in rows {
        if !(to.get(id)).is_some_and(|p| as_it_stood(spot(p), spot(at))) {
            continue;
        }
        let first = row[0].0;
        // Where one on its way was put down last says nothing of where it is.
        let here = to.contains_key(&first)
            || node(first).is_some_and(|n| !n.fields().get(&F_CALLS).is_some_and(on_its_way));
        let pairs = row.windows(2).map(|two| {
            let now = stands(two[0].0).zip(stands(two[1].0));
            now.is_some_and(|(a, b)| coupled([&a, &b], [&two[0].1, &two[1].1]))
        });
        let with = pairs.take_while(|with| *with && here).count();
        if row.iter().take(with + 1).any(|(other, _)| other == id) {
            again.insert(*id);
        }
        for (other, _) in row.iter().skip(with + 1) {
            if other == id || (*id == first && node(*other).is_some()) {
                out.insert(*other, first);
            }
        }
    }
    (out, again)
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
/// changes are not told: an edit between is taken back before the one it hides, or the history knows it by itself
/// (`super::History::newer`).
#[derive(Clone, Debug, Default)]
pub(super) struct Since(BTreeMap<Id, (usize, BTreeMap<Fact, Actor>)>);

impl Since {
    /// An edit kept names `ids`.
    pub(super) fn watch(&mut self, ids: impl IntoIterator<Item = Id>) {
        for id in ids {
            self.0.entry(id).or_default().0 += 1;
        }
    }

    /// Each fact it knows of, and who changed it.
    pub(super) fn facts(&self) -> impl Iterator<Item = (Id, (Fact, Actor))> + '_ {
        let of = |(id, (_, facts)): (&Id, &(usize, BTreeMap<Fact, Actor>))| {
            let id = *id;
            let all: Vec<_> = facts.iter().map(|(f, by)| (id, (*f, *by))).collect();
            all
        };
        self.0.iter().flat_map(of)
    }

    /// Those an earlier run knew, of the things that an edit kept names.
    pub(super) fn know(&mut self, facts: impl IntoIterator<Item = (Id, (Fact, Actor))>) {
        for (id, (fact, by)) in facts {
            if let Some((_, known)) = self.0.get_mut(&id) {
                known.insert(fact, by);
            }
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

    /// What it knows of `ids`.
    pub(super) fn only(&self, ids: impl IntoIterator<Item = Id>) -> Since {
        let of = |id: Id| Some((id, self.0.get(&id)?.clone()));
        Since(ids.into_iter().filter_map(of).collect())
    }

    /// How often the edits kept name `id`.
    pub(super) fn edits(&self, id: Id) -> usize {
        self.0.get(&id).map_or(0, |(edits, _)| *edits)
    }

    /// Whether an edit kept names `id`.
    pub(super) fn names(&self, id: Id) -> bool {
        self.0.contains_key(&id)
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

    /// Who changed `fact` of `id` last: since an edit, when it reads otherwise than that edit left it.
    pub(super) fn by(&self, id: Id, fact: Fact) -> Option<Actor> {
        self.0.get(&id)?.1.get(&fact).copied()
    }
}

/// What becomes of one write.
enum Then {
    /// Its fact is as the edit left it.
    Taken,
    /// Its fact reads as it would after it already.
    Done,
    /// The same of the place of a thing with a line, which was nobody's doing: a redo puts it back where it was put.
    Stood,
    /// Its fact stays: what is named for it.
    Stays(Vec<(Fact, Why)>),
}

/// What becomes of `change`, whose fact the edit left as `left`.
fn then(
    unset: &Unset<'_>,
    change: &Change,
    left: &Left,
    (since, newer): (&Since, &Newer),
    beside: &Beside,
) -> Result<Then, Refused> {
    let tree = unset.tree;
    let Some(node) = node_of(change) else {
        return Ok(Then::Taken);
    };
    let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
        return Ok(match change {
            Change::Remove { .. } => Then::Done,
            _ => Then::Stays(vec![(Fact::There, Why::Gone)]),
        });
    };
    // What a newer edit that stands wrote is that one's (#10541); rows are compared one by one.
    let theirs = |fact| newer.contains(&(node, fact));
    let theirs = match change {
        Change::Remove { .. } => {
            let within = |(id, _): &(Id, Fact)| *id == node || left.within.contains(id);
            let mut here = newer.iter().filter(|f| within(f));
            here.any(|(id, _)| *id == node || subtree(tree, node).contains(id))
        }
        // What a newer edit joined stands where it was joined.
        Change::Reparent { .. } => theirs(Fact::Place) || theirs(Fact::Join),
        Change::Set { field, .. } => theirs(Fact::Field(*field)),
        _ => false,
    };
    if theirs {
        let fact = match change {
            Change::Remove { .. } => Fact::There,
            Change::Set { field, .. } => Fact::Field(*field),
            _ => Fact::Place,
        };
        return Ok(Then::Stays(vec![(fact, Why::Edited)]));
    }
    let now = reads(unset, change, beside);
    let as_left = now == left.reads || stands_as(tree, node, &left.reads, beside);
    let by = |fact| (fact, Why::Changed(since.by(node, fact)));
    let changed = |fact| Then::Stays(vec![by(fact)]);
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
                (None, Some(what)) => Then::Stays(vec![(Fact::There, Why::Holds(what))]),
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
                return Ok(match worlds_place() {
                    true => Then::Stood,
                    false => Then::Done,
                });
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
                        "{} is on {}, put there since; next: {BY_HAND}",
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
                    Some((None, Some(what))) => {
                        Ok(Then::Stays(vec![(Fact::Field(k), Why::Holds(what))]))
                    }
                    _ => Ok(Then::Taken),
                };
            }
            let none = unset.of(&n)(k);
            let has = n.fields().get(&k).filter(|v| none.as_ref() != Some(*v));
            let done = has == Some(to).filter(|v| none.as_ref() != Some(*v));
            let (Reads::Fields(then), Reads::Fields(now)) = (&left.reads, &now) else {
                return Ok(match done {
                    true => Then::Done,
                    false => changed(Fact::Field(k)),
                });
            };
            // What goes with others is taken back only when none of them has changed: each that has is named, and it.
            let both: BTreeSet<u64> = then.keys().chain(now.keys()).copied().collect();
            let other = both.into_iter().filter(|k| then.get(k) != now.get(k));
            let mut all: Vec<_> = other.map(|k| by(Fact::Field(k))).collect();
            if !done && all.iter().all(|(fact, _)| *fact != Fact::Field(k)) {
                all.push((Fact::Field(k), Why::With(node)));
            }
            Then::Stays(all)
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

/// The write that puts a thing with a line where `left` has it, which stands at `pose` by itself by now.
fn put_there(w: &Write, left: &Left) -> Option<Write> {
    let (Change::Reparent { node, pose, .. }, Reads::Place(Some(at))) = (&w.change, &left.reads)
    else {
        return None;
    };
    let (from, place) = (pose.frame, at.place?);
    let mut to = *pose;
    to.frame.slot = at.slot;
    to.position = place.position;
    to.orientation = place.orientation;
    to.support = place.support;
    let change = Change::Reparent {
        node: *node,
        from,
        pose: to,
    };
    (at.parent == Some(from.node)).then_some(Write {
        change,
        ..w.clone()
    })
}

/// The thing and the fact of it that `w` writes.
pub(super) fn fact_of(w: &Write) -> (Id, Fact) {
    let fact = match &w.change {
        Change::Reparent { .. } => Fact::Place,
        Change::Set { field, .. } | Change::Rows { field, .. } => Fact::Field(*field),
        Change::Link { .. } | Change::Unlink { .. } => Fact::Join,
        _ => Fact::There,
    };
    (node_of(&w.change).unwrap_or(w.node), fact)
}

/// What of an edit's inverse is written on the tree as it stands.
pub(super) struct Admits {
    pub(super) writes: Vec<Write>,
    pub(super) stays: Vec<Stays>,
    /// What a redo writes besides: where the edit had put what stood in its old place already ([`Then::Stood`]).
    pub(super) again: Vec<Write>,
    /// What stays, to be asked again.
    pub(super) kept: Kept,
    /// Those that go with others on a line where they are put, and nowhere else.
    pub(super) exact: BTreeSet<Id>,
}

/// What stands where `w` would put something, or in the shape it would give it, by `taken`: none when nothing does.
fn taken_by(w: &Write, taken: &Held) -> Option<Option<Id>> {
    match &w.change {
        Change::Create { node, .. } | Change::Reparent { node, .. } => taken.places.get(node),
        Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
            let shape = crate::ground::shapes(*field);
            taken.shapes.get(node).filter(|_| shape)
        }
        _ => None,
    }
    .copied()
}

/// Whether what `change` takes away, puts on the open ground `ground` or shapes there goes with its tiles as the edit had
/// left them: a place, its shape or its water, or a thing that comes to where the ground lies `otherwise` with those
/// tiles than without.
fn goes_with(tree: &Tree, change: &Change, ground: Id, otherwise: impl Fn(Vec3) -> bool) -> bool {
    let place = |kind: &Name| plain(kind.as_str()) == PLACE;
    let (node, slot) = (ground, None);
    let on = |pose: &Pose| pose.frame == Frame { node, slot };
    let is_place = |id: Id| {
        at(tree, id).is_some_and(|at| at.parent == Some(ground))
            && kind_of(tree, id).is_some_and(|kind| place(&kind))
    };
    match change {
        Change::Create { kind, pose, .. } => on(pose) && (place(kind) || otherwise(pose.position)),
        Change::Reparent { pose, .. } => on(pose) && otherwise(pose.position),
        Change::Remove { node } => is_place(*node),
        Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
            crate::ground::shapes(*field) && is_place(*node)
        }
        _ => false,
    }
}

/// The open ground that a write would put its thing back on, by `here`, that ground under it now, where it lies there
/// otherwise than the edit had `left` it: the thing would be in it, or hang over it.
fn sunk(left: &Left, here: Option<(Id, Under)>) -> Option<Id> {
    let (ground, now) = here?;
    left.under.is_some_and(|then| then != now).then_some(ground)
}

/// Of the `writes` that go, by `goes`, those that would take a thing from under what stands on it by `stand`
/// ([`standing`]) and does not go itself: each with the thing, its fact and what stands on it.
fn unheld(
    tree: &Tree,
    writes: &[Write],
    left: &[Left],
    stand: &BTreeMap<Id, Vec<Id>>,
    goes: impl Fn(usize) -> bool,
) -> Vec<(usize, Id, Fact, Id)> {
    let all = || writes.iter().enumerate().filter(|(i, _)| goes(*i));
    let leaves = all().flat_map(|(_, w)| match &w.change {
        Change::Remove { node } => subtree(tree, *node),
        Change::Reparent { node, .. } => vec![*node],
        _ => Vec::new(),
    });
    let leaves: BTreeSet<Id> = leaves.collect();
    let of = |(i, w): (usize, &Write)| {
        let (node, fact) = match &w.change {
            Change::Remove { node } => (*node, Fact::There),
            Change::Reparent { node, .. } => (*node, Fact::Place),
            _ => return None,
        };
        let stays = |id: &Id| !leaves.contains(id) && !left[i].on.contains(id);
        let by = on_it(tree, node, stand).into_iter().find(stays)?;
        Some((i, node, fact, by))
    };
    all().filter_map(of).collect()
}

/// Which of `writes`, an edit's inverse, are written on the tree as it stands, and what stays as it is; `left` is what
/// the edit left of their facts, `rows` what went with others, and `taken` what has something else in its place. Refused
/// [`IN_USE`] while somebody is in what would go.
pub(super) fn admit(
    unset: &Unset<'_>,
    writes: &[Write],
    (left, rows): (&[Left], &BTreeMap<Id, Went>),
    (since, newer): (&Since, &Newer),
    beside: &Beside,
    taken: &Held,
) -> Result<Admits, Refused> {
    let tree = unset.tree;
    let alive = |id: Id| tree.handle(id).is_some();
    let (mut stays, mut again) = (Vec::new(), Vec::new());
    let mut stay = |i: usize, thing: Id, fact: Fact, why: Why| {
        let kind = kind_of(tree, thing).or_else(|| left[i].kind.clone());
        if let Some(kind) = kind {
            let one = Stays {
                thing,
                kind,
                fact,
                why,
            };
            // Two writes of one field say it once.
            if !stays.contains(&one) {
                stays.push(one);
            }
        }
    };
    // The numbers whose writes all stay, each with the thing it is for; the writes that are not needed; and the things
    // that come back.
    let mut held: BTreeMap<usize, Id> = BTreeMap::new();
    let mut done: BTreeSet<usize> = BTreeSet::new();
    // Those named already.
    let mut own: BTreeSet<usize> = BTreeSet::new();
    let mut back: BTreeSet<Id> = BTreeSet::new();
    let here = under(tree, writes);
    for (i, (w, l)) in writes.iter().zip(left).enumerate() {
        match &w.change {
            Change::Create { node, pose, .. } => {
                let into = pose.frame.node;
                let why = match taken_by(w, taken) {
                    _ if !back.contains(&into) && !alive(into) => Some(Why::Nowhere),
                    // What was in it goes with it, and is named so.
                    by => {
                        back.insert(*node);
                        let with = !alive(into) && taken.places.contains_key(&into);
                        let by = by.filter(|_| !with).map(Why::Taken);
                        by.or_else(|| sunk(l, here[i]).map(Why::With))
                    }
                };
                if let Some(why) = why {
                    stay(i, *node, Fact::There, why);
                    own.insert(i);
                    held.entry(l.with).or_insert(*node);
                }
            }
            Change::Link { link, ends, .. } => {
                let there = |id: &&Id| alive(**id) || back.contains(*id);
                if tree.link(*link).is_some() {
                    done.insert(i);
                } else if !ends.iter().all(|id| there(&id)) {
                    done.insert(i);
                    own.insert(i);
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
            change => {
                let node = node_of(change).expect("a write of a node's fact");
                let all = match then(unset, change, l, (since, newer), beside)? {
                    Then::Taken => match taken_by(w, taken) {
                        Some(by) => vec![(fact_of(w).1, Why::Taken(by))],
                        None => match sunk(l, here[i]) {
                            Some(ground) => vec![(Fact::Place, Why::With(ground))],
                            None => continue,
                        },
                    },
                    Then::Done => {
                        done.insert(i);
                        continue;
                    }
                    Then::Stood => {
                        done.insert(i);
                        again.extend(put_there(w, l));
                        continue;
                    }
                    Then::Stays(all) => all,
                };
                for (fact, why) in all {
                    stay(i, node, fact, why);
                }
                own.insert(i);
                held.entry(l.with).or_insert(node);
            }
        }
    }
    // What something stands on stays, unless that goes too; and so what that one stands on.
    let stand = standing(tree, writes);
    while !stand.is_empty() {
        let goes = |i: usize| !done.contains(&i) && !held.contains_key(&left[i].with);
        let held_up = unheld(tree, writes, left, &stand, goes);
        if held_up.is_empty() {
            break;
        }
        for (i, node, fact, by) in held_up {
            stay(i, node, fact, Why::Holds(by));
            own.insert(i);
            held.entry(left[i].with).or_insert(node);
        }
    }
    // Ground that stays keeps what the edit had put on it (#10541).
    let stays_put = writes.iter().zip(left);
    let stays_put = stays_put.filter(|(_, l)| held.contains_key(&l.with));
    let lands: Vec<_> = stays_put
        .filter_map(|(w, _)| lies_otherwise(tree, &w.change))
        .collect();
    for (ground, otherwise) in &lands {
        for (i, (w, l)) in writes.iter().zip(left).enumerate() {
            let goes = !held.contains_key(&l.with) && !done.contains(&i);
            if goes && goes_with(tree, &w.change, *ground, otherwise) {
                let (node, fact) = fact_of(w);
                stay(i, node, fact, Why::With(*ground));
                own.insert(i);
                held.insert(l.with, node);
            }
        }
    }
    // What would stand by itself on the way of what it went behind stays too, and may leave another so.
    let (alone, exact) = loop {
        let goes = writes.iter().zip(left);
        let goes = goes.filter(|(_, l)| !held.contains_key(&l.with));
        let (alone, exact) = alone(tree, goes.map(|(w, _)| w), rows);
        let before = held.len();
        for (i, (w, l)) in writes.iter().zip(left).enumerate() {
            let Change::Reparent { node, .. } = &w.change else {
                continue;
            };
            let first = alone.get(node).filter(|_| !done.contains(&i));
            if let Some(first) = first.filter(|_| !held.contains_key(&l.with)) {
                let n = tree.handle(*node).and_then(|h| tree.node(h));
                let why = match n.and_then(|n| behind(n.fields())) == Some(*first) {
                    true => Why::Behind(*first),
                    false => Why::GoneOn(*first),
                };
                stay(i, *node, Fact::Place, why);
                own.insert(i);
                held.insert(l.with, *node);
            }
        }
        if held.len() == before {
            break (alone, exact);
        }
    };
    // A definition is not taken from under the things that are of its kind (#3697), and nothing is shown again as a kind
    // whose definition is gone since (#11801).
    loop {
        let nowhere = writes.iter().zip(left).enumerate().find_map(|(i, (w, l))| {
            let Change::Set {
                node, field, to, ..
            } = &w.change
            else {
                return None;
            };
            let goes = *field == F_SHOWN_AS && !done.contains(&i) && !held.contains_key(&l.with);
            let name = defined::shown_as(Some(to)).filter(|_| goes)?;
            let back = writes.iter().zip(left).any(|(w, l)| match &w.change {
                Change::Create { kind, fields, .. } => {
                    defined::is_definition(kind.as_str())
                        && !held.contains_key(&l.with)
                        && defined::named(fields).is_some_and(|full| plain(full) == name)
                }
                _ => false,
            });
            let stands = back
                || defined::nodes(tree)
                    .iter()
                    .any(|(_, f, _)| plain(f) == name);
            (!stands).then_some((i, *node))
        });
        if let Some((i, node)) = nowhere {
            stay(i, node, Fact::Field(F_SHOWN_AS), Why::Nowhere);
            own.insert(i);
            held.insert(left[i].with, node);
            continue;
        }
        let goes = writes.iter().zip(left).enumerate();
        let goes = goes.filter(|(i, (_, l))| !done.contains(i) && !held.contains_key(&l.with));
        let goes = goes.filter_map(|(i, (w, _))| match w.change {
            Change::Remove { node } => Some((Some(i), node)),
            _ => None,
        });
        let goes: Vec<(Option<usize>, Id)> = goes.collect();
        // #11801: what its other writes leave things shown as.
        let shown = writes.iter().zip(left);
        let shown = shown.filter(|(_, l)| !held.contains_key(&l.with));
        let shown = shown.filter_map(|(w, _)| match &w.change {
            Change::Set {
                node, field, to, ..
            } if *field == F_SHOWN_AS => Some((*node, to.clone())),
            _ => None,
        });
        match in_use_on(tree, &goes, &shown.collect()) {
            Ok(()) => break,
            Err(Refused { op: Some(i), .. }) => {
                let node = node_of(&writes[i].change).expect("a removal");
                stay(i, node, Fact::There, Why::InUse);
                own.insert(i);
                held.insert(left[i].with, node);
            }
            Err(e) => return Err(e),
        }
    }
    let mut out = Vec::new();
    let mut made: BTreeSet<Id> = BTreeSet::new();
    let mut kept = Kept::default();
    let keep = |kept: &mut Kept, i: usize| {
        kept.writes.push(writes[i].clone());
        kept.left.push(left[i].clone());
    };
    for (i, (w, l)) in writes.iter().zip(left).enumerate() {
        if let Some(cause) = held.get(&l.with) {
            // What stays only for another's sake is named too, by its own fact; the sky's has a rule of its own.
            let moot = match &w.change {
                Change::Set {
                    node, field, to, ..
                } => {
                    let n = tree.handle(*node).and_then(|h| tree.node(h));
                    of_the_sky(tree, *node, *field)
                        || n.is_some_and(|n| n.fields().get(field) == Some(to))
                }
                _ => false,
            };
            if !own.contains(&i) && !done.contains(&i) && !moot {
                let (node, fact) = fact_of(w);
                stay(i, node, fact, Why::With(*cause));
            }
            // What goes with others is asked again with all of them.
            keep(&mut kept, i);
            continue;
        }
        if done.contains(&i) {
            if own.contains(&i) {
                keep(&mut kept, i);
            }
            continue;
        }
        let there = |id: Id| alive(id) || made.contains(&id);
        match &w.change {
            Change::Remove { node } => {
                for id in elsewhere(tree, *node, &l.within) {
                    let by = since.by(id, Fact::Place);
                    stay(i, id, Fact::Place, Why::Changed(by));
                    kept.within.entry(*node).or_default().push(id);
                }
            }
            // What it was in stays away, or is gone: one that was in it when it was taken away goes with it.
            Change::Create { node, pose, .. } => {
                if !there(pose.frame.node) {
                    stay(i, *node, Fact::There, Why::With(pose.frame.node));
                    keep(&mut kept, i);
                    continue;
                }
                made.insert(*node);
                if let Some(first) = alone.get(node) {
                    stay(i, *node, Fact::There, Why::GoneOn(*first));
                }
            }
            Change::Link { ends: [a, b], .. } if !(there(*a) && there(*b)) => {
                let (end, other) = if there(*a) { (a, b) } else { (b, a) };
                if there(*end) {
                    stay(i, *end, Fact::Join, Why::With(*other));
                }
                keep(&mut kept, i);
                continue;
            }
            _ => {}
        }
        // Those that went behind what is put back here, and stand elsewhere.
        let first = node_of(&w.change).filter(|id| rows.contains_key(id));
        for (other, _) in alone
            .iter()
            .filter(|(id, of)| Some(**of) == first && alive(**id))
        {
            stay(i, *other, Fact::Place, Why::GoneOn(alone[other]));
        }
        out.push(w.clone());
    }
    // Once for each fact, those with a reason of their own first.
    stays.sort_by_key(|s| matches!(s.why, Why::With(_)));
    let mut said: BTreeSet<(Id, Fact)> = BTreeSet::new();
    stays.retain(|s| said.insert((s.thing, s.fact)));
    Ok(Admits {
        writes: out,
        stays,
        again,
        kept,
        exact,
    })
}
