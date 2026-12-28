//! The body of a thing follows its state (#11564): the boxes and flat floors that its kind's record lists for a value of a
//! state (`geometry.while`, [`replica::kinds::follows`]) stand while the state has it.
//!
//! What stands is written on the thing and its floors, in the part that writes the state, so whoever reads the ground
//! reads what it always read. [`missing`] is the one place that says what is to be written: from the state as the part
//! leaves it, never from what stood before, so an act, a creator's edit and an undo come to the same.
//!
//! - **An act or a timer** ([`with`]): worked out as its effects are emitted, and once more as they are written, for what
//!   else changed in between. Its entries are held until the walkers have their map (`Clock::hold_solids`), and the guard
//!   that judges every edit judges them ([`Judged`]): what would bury somebody, shut them in or take the ground from under
//!   them is refused, naming who, and nothing changes. A timer refused so asks again ([`asks_again`]).
//! - **Who can open it again** may be shut in ([`Opener`]): a castle's gate shuts at night with its people inside. Whoever is
//!   in there is asked the same at each further shutting that takes ground from it. Each is judged alone, by an act of the
//!   same thing that brings back what stood before: whether it gets on foot to where that is done with the way shut, through
//!   no locked door that it can't undo ([`Judged::of`], off the clock, and again as it lands), and may do it and has what it
//!   needs ([`Judged::still`], as it lands).
//! - **An edit** ([`with_follows`]): in the same edit, so it is judged as one, and an undo takes both back.
//! - **What lies on it**: a thing left on a part that goes is not let fall. It is in the way ([`IN_THE_WAY`]).
//!
//! While somebody is shut in so, the way to what opens it stays free for them, whatever would bar it: a set-down, an edit or an
//! undo of anything, an act that locks a door (#11730). [`Entries`] tells the guard which acts open what; the rule is the
//! guard's own ([`safety::Opens`]).
//!
//! A door is none of these: what opens for whoever walks through is a doorway ([`crate::passing`]).

use crate::answers::several::numbered;
use crate::buildsafe;
use replica::apply::Replica;
use replica::edit::{CUTS_OFF, Edit, Op, Ref, Refused, Unsafe, Use};
use replica::effects::{Body, Change, ChangeRec, Effect, Refusal, Rest, TransferRec};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::follows::{self, F_LEVEL, F_SURFACES, Now};
use replica::kinds::sizes::Size;
use replica::kinds::solid::{F_SOLIDS, now as boxes_of};
use replica::kinds::{defined, parts};
use replica::pose::{Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{F_SCALE, Handle, NodeRef, Tree};
use replica::world_model::{Kind, plain, show};
use sim::edit::safety::{self, Guard, Known, Opening, Who};
use sim::forms::amounts::field_now;
use sim::ground::scene::{F_LINE, F_OPEN_DOOR_LINK, F_OUTLINE, FLOOR, within};
use sim::links::locks::Locks;
use sim::slots::hands::kind_words;
use skills::form_runner::{self, Step};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type R<T> = Result<T, Refusal>;

/// A thing lies on a part that would go.
pub const IN_THE_WAY: &str = "something-on-it";

/// How far a foot may be off the top it stands on, µm.
const ON_TOP: i64 = 50_000;

/// How soon a timer refused for who or what is in its way asks again: at first, and at most (each refusal doubles it).
const AGAIN: Micros = 2_000_000;
const AGAIN_MOST: Micros = 60_000_000;

/// How long a timer waits that was refused as `name` for the `tries`th time in a row; none when that is nothing that
/// goes away by itself. Somebody in the way goes, and so do many who move about beside it while its map is prepared.
pub fn asks_again(name: &str, tries: u32) -> Option<Micros> {
    let goes = matches!(
        name,
        IN_THE_WAY | "edit.would-bury" | "edit.would-cut-off" | "edit.in-use"
    );
    (goes || crate::answers::prepared_again(name)).then(|| (AGAIN << tries.min(5)).min(AGAIN_MOST))
}

/// A field a node is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub node: Id,
    pub field: u64,
    pub to: Value,
}

/// Its size, parts per million of its kind's.
fn size(v: Option<&Value>) -> i64 {
    match v {
        Some(Value::Uint(n)) => i64::try_from(*n).unwrap_or(1_000_000),
        _ => 1_000_000,
    }
}

/// Whether a thing with `fields` is laid along a line or over an area, or is the leaf of a doorway: its shape is that.
fn shaped(has: &dyn Fn(u64) -> bool) -> bool {
    has(F_LINE) || has(F_OUTLINE) || has(F_OPEN_DOOR_LINK)
}

/// What stands of a thing of `entry` with the fields `field` gives.
fn stands(entry: &Json, field: &dyn Fn(u64) -> Option<Value>) -> Option<Now> {
    let held = |name: &str| {
        let n = match entry.get("state")?.get(name)?.get("n")? {
            Json::Int(n) => u64::try_from(*n).ok()?,
            _ => return None,
        };
        parts::held_words(entry, name, &field(n)?)
    };
    Now::of(entry, &held, size(field(F_SCALE).as_ref()))
}

fn is_floor(n: &NodeRef<'_>) -> bool {
    plain(n.kind().as_str()) == FLOOR
}

fn level(n: &NodeRef<'_>) -> Option<u64> {
    match n.fields().get(&F_LEVEL) {
        Some(Value::Uint(l)) => Some(*l),
        _ => None,
    }
}

/// The floors of the thing `h`.
fn floors<'a>(tree: &'a Tree, h: Handle) -> impl Iterator<Item = NodeRef<'a>> {
    let kids = tree.children(h).unwrap_or(&[]).iter();
    kids.filter_map(|c| tree.node(*c)).filter(is_floor)
}

/// Where things are once a part is written, as far as it moves them: those it takes from where they are, and what it
/// puts somewhere in no slot, each with its new parent and the point there (none by id for what it makes).
#[derive(Default)]
struct Moves {
    left: BTreeSet<Id>,
    comes: Vec<(Option<Id>, Id, Vec3)>,
}

impl Moves {
    fn comes(&mut self, id: Option<Id>, kind: &str, pose: (Id, Option<u64>, Vec3)) {
        let (parent, slot, at) = pose;
        if slot.is_none() && lies(kind) {
            self.comes.push((id, parent, at));
        }
    }

    fn of(tree: &Tree, out: &[Effect]) -> Moves {
        let mut moves = Moves::default();
        for e in out {
            if let Body::Transfer(TransferRec::Leave { node, .. }) = &e.body {
                moves.left.insert(*node);
            }
        }
        let changes = out.iter().filter_map(|e| match &e.body {
            Body::Changes(changes) => Some(changes),
            _ => None,
        });
        for c in changes.flatten() {
            let (id, pose) = match &c.change {
                Change::Create {
                    node, kind, pose, ..
                } => {
                    let at = (pose.frame.node, pose.frame.slot, pose.position);
                    moves.comes(Some(*node), kind.as_str(), at);
                    continue;
                }
                Change::Remove { node } => (*node, None),
                Change::Reparent { node, pose, .. } => (*node, Some(*pose)),
                Change::Motion(m) => (m.node, Some(m.pose)),
                _ => continue,
            };
            moves.left.insert(id);
            moves.comes.retain(|(k, ..)| *k != Some(id));
            let n = tree.handle(id).and_then(|h| tree.node(h));
            if let (Some(p), Some(n)) = (pose, n) {
                let at = (p.frame.node, p.frame.slot, p.position);
                moves.comes(Some(id), n.kind().as_str(), at);
            }
        }
        moves
    }

    fn in_edit(tree: &Tree, ops: &[Op]) -> Moves {
        let mut moves = Moves::default();
        for op in ops {
            match op {
                Op::Place {
                    kind,
                    parent: Ref::Node(p),
                    at,
                    ..
                } => moves.comes(None, kind.as_str(), (*p, at.slot, at.position)),
                Op::Remove {
                    node: Ref::Node(id),
                } => {
                    moves.left.insert(*id);
                    moves.comes.retain(|(k, ..)| *k != Some(*id));
                }
                Op::Move {
                    node: Ref::Node(id),
                    at,
                } => {
                    moves.left.insert(*id);
                    moves.comes.retain(|(k, ..)| *k != Some(*id));
                    let n = tree.handle(*id).and_then(|h| tree.node(h));
                    if let Some(n) = n
                        && let Some(p) = n.parent()
                    {
                        let at = (p, at.slot, at.position);
                        moves.comes(Some(*id), n.kind().as_str(), at);
                    }
                }
                _ => {}
            }
        }
        moves
    }
}

/// Whether a thing of `kind` lies where it is put: no body and no floor.
fn lies(kind: &str) -> bool {
    !matches!(plain(kind), "souls:body" | FLOOR)
}

/// The boxes and the floors that stand otherwise than the thing `n` of `entry` says, its fields and its floors' as `field`
/// gives them and other things where `moves` puts them; or that something lies on what would go.
fn sets(
    tree: &Tree,
    n: &NodeRef<'_>,
    entry: &Json,
    field: &dyn Fn(Id, u64) -> Option<Value>,
    moves: &Moves,
) -> R<Vec<Set>> {
    let id = n.id();
    if shaped(&|f| n.fields().contains_key(&f)) {
        return Ok(Vec::new());
    }
    let (Some(now), Some(h)) = (stands(entry, &|f| field(id, f)), tree.handle(id)) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let was = field(id, F_SOLIDS).unwrap_or(Value::Array(Vec::new()));
    if was != now.solids {
        // What goes for its state, whatever its size becomes: both as they are at the size it has.
        let live = |f: u64| n.fields().get(&f).cloned();
        let then = |f: u64| match f {
            F_SCALE => live(f),
            _ => field(id, f),
        };
        if let (Some(before), Some(after)) = (stands(entry, &live), stands(entry, &then)) {
            off_boxes(tree, n, (&before.solids, &after.solids), moves)?;
        }
        out.push(Set {
            node: id,
            field: F_SOLIDS,
            to: now.solids,
        });
    }
    for floor in floors(tree, h) {
        let Some(to) = level(&floor).and_then(|l| now.floors.get(&l)) else {
            continue;
        };
        let was = field(floor.id(), F_SURFACES).unwrap_or(Value::Array(Vec::new()));
        if was == *to {
            continue;
        }
        if matches!(to, Value::Array(rows) if rows.is_empty())
            && let Some(on) = lying(tree, (floor.id(), id), moves).next()
        {
            return Err(in_the_way(on));
        }
        out.push(Set {
            node: floor.id(),
            field: F_SURFACES,
            to: to.clone(),
        });
    }
    Ok(out)
}

fn in_the_way(at: Vec3) -> Refusal {
    let mm = |v: i64| (v + 500 * v.signum()) / 1000;
    Refusal {
        name: IN_THE_WAY,
        detail: format!(
            "something lies on the part that would go, at ({}, {}, {}) mm of what it is on; next: take it away first",
            mm(at.x),
            mm(at.y),
            mm(at.z)
        ),
    }
}

/// Where the things lie that are on `on`, in no slot, once `moves` are made, less the thing `but` itself; the bodies on it
/// are the guard's.
fn lying<'a>(
    tree: &'a Tree,
    (on, but): (Id, Id),
    moves: &'a Moves,
) -> impl Iterator<Item = Vec3> + 'a {
    let kids = tree
        .handle(on)
        .and_then(|h| tree.children(h))
        .unwrap_or(&[]);
    let there = kids.iter().filter_map(move |c| {
        let n = tree.node(*c)?;
        let stays = n.id() != but && !moves.left.contains(&n.id()) && lies(n.kind().as_str());
        let still = stays && n.slot().is_none() && n.moved().is_none();
        n.place().filter(|_| still).map(|p| p.position)
    });
    let comes = moves.comes.iter();
    let comes = comes.filter(move |(id, p, _)| *p == on && *id != Some(but));
    there.chain(comes.map(|(.., at)| *at))
}

/// Refused when a thing lies on top of a box of `n` that is in `was` and no more in `to`.
fn off_boxes(tree: &Tree, n: &NodeRef<'_>, (was, to): (&Value, &Value), moves: &Moves) -> R<()> {
    let rows = |v: &Value| match v {
        Value::Array(rows) => rows.clone(),
        _ => Vec::new(),
    };
    let left = rows(to);
    let gone: Vec<Value> = (rows(was).into_iter())
        .filter(|r| !left.contains(r))
        .collect();
    let (Some(ground), Some(place)) = (n.parent(), n.place()) else {
        return Ok(());
    };
    if gone.is_empty() || n.slot().is_some() {
        return Ok(());
    }
    let gone = BTreeMap::from([(F_SOLIDS, Value::Array(gone))]);
    let Ok(boxes) = boxes_of(&gone, place.position, place.orientation) else {
        return Ok(());
    };
    let on = |p: &Vec3| {
        let top = |y1: i64| (p.y - y1).abs() <= ON_TOP;
        boxes
            .iter()
            .any(|s| top(s.y1) && within(&s.ring, [p.x, p.z], 0))
    };
    lying(tree, (ground, n.id()), moves)
        .find(on)
        .map_or(Ok(()), |p| Err(in_the_way(p)))
}

/// Whether a set of `field` may change what stands of a thing of `entry`.
fn may_change(entry: &Json, field: u64) -> bool {
    matches!(field, F_SCALE | F_SOLIDS) || follows::fields(entry).contains(&field)
}

/// The entry of `n` where something of it follows its state.
fn entry_of<'a>(entries: &'a Json, tree: &Tree, n: &NodeRef<'_>) -> Option<Cow<'a, Json>> {
    crate::acts::entry_as_written(entries, tree, n).filter(|e| follows::any(e))
}

/// What the effects `out` from the `from`th on leave to be written, on `tree` with all of `out`: by thing.
pub fn missing(
    entries: &Json,
    tree: &Tree,
    out: &[Effect],
    from: usize,
) -> R<BTreeMap<Id, Vec<Set>>> {
    let mut things: BTreeSet<Id> = BTreeSet::new();
    let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
    for e in &out[from.min(out.len())..] {
        let Body::Changes(changes) = &e.body else {
            continue;
        };
        for c in changes {
            let Change::Set {
                node: id, field, ..
            } = &c.change
            else {
                continue;
            };
            let Some(n) = node(*id) else { continue };
            let of = match (*field, is_floor(&n)) {
                (F_SURFACES, true) => n.parent().and_then(node),
                (_, true) => None,
                _ => Some(n),
            };
            let Some(of) = of.filter(|n| !things.contains(&n.id())) else {
                continue;
            };
            let entry = entry_of(entries, tree, &of);
            if entry.is_some_and(|e| *field == F_SURFACES || may_change(&e, *field)) {
                things.insert(of.id());
            }
        }
    }
    if things.is_empty() {
        return Ok(BTreeMap::new());
    }
    let field = |id: Id, f: u64| field_now(tree, out, id, f);
    let moves = Moves::of(tree, out);
    let mut found = BTreeMap::new();
    for id in things {
        let Some(n) = node(id) else { continue };
        if sim::forms::amounts::kind_now(tree, out, id).is_none() {
            continue;
        }
        if let Some(entry) = entry_of(entries, tree, &n) {
            let sets = sets(tree, &n, &entry, &field, &moves)?;
            if !sets.is_empty() {
                found.insert(id, sets);
            }
        }
    }
    Ok(found)
}

/// `sets` of the node `id` as an entry of its own, written with `like`, the last entry before it.
fn entry(like: &Effect, tree: &Tree, id: Id, sets: Vec<Set>) -> Effect {
    let mut envelope = like.envelope;
    envelope.node = id;
    if let Some(n) = tree.handle(id).and_then(|h| tree.node(h)) {
        envelope.audience = n.audience();
    }
    let changes = sets.into_iter().map(|s| ChangeRec {
        change: Change::Set {
            node: s.node,
            field: s.field,
            to: s.to,
            by: None,
        },
        rest: Rest::new(),
    });
    Effect {
        envelope,
        body: Body::Changes(changes.collect()),
        events: None,
        rest: Rest::new(),
    }
}

/// The entries that go with `out` from the `from`th on: what then stands of the things they change.
pub fn entries_with(entries: &Json, tree: &Tree, out: &[Effect], from: usize) -> R<Vec<Effect>> {
    let Some(last) = out.get(from..).and_then(<[Effect]>::last) else {
        return Ok(Vec::new());
    };
    let found = missing(entries, tree, out, from)?;
    // A node's own entry writes it: the thing's its boxes, each floor's its surface.
    let mut by_node: BTreeMap<Id, Vec<Set>> = BTreeMap::new();
    for set in found.into_values().flatten() {
        by_node.entry(set.node).or_default().push(set);
    }
    let of = |(id, sets)| entry(last, tree, id, sets);
    Ok(by_node.into_iter().map(of).collect())
}

/// Whether `e`, one of an act's, only says what stands ([`entry`]).
pub fn says_what_stands(e: &Effect) -> bool {
    let shape = |c: &ChangeRec| {
        matches!(
            c.change,
            Change::Set {
                field: F_SOLIDS | F_SURFACES,
                ..
            }
        )
    };
    e.events.is_none()
        && matches!(&e.body, Body::Changes(c) if !c.is_empty() && c.iter().all(shape))
}

/// Whether `effects`, an act's, change what stands of a thing.
pub fn changes_what_stands(effects: &[Effect]) -> bool {
    effects.iter().any(says_what_stands)
}

/// `effects`, an act's, with what stands of its things once they are written on `tree` as it is now, in place of what was
/// worked out before; and whether that is the same.
pub fn with(entries: &Json, tree: &Tree, effects: &[Effect]) -> R<(Vec<Effect>, bool)> {
    let (before, mut out): (Vec<Effect>, Vec<Effect>) =
        effects.iter().cloned().partition(says_what_stands);
    let now = entries_with(entries, tree, &out, 0)?;
    let sets = |of: &[Effect]| -> Vec<(Id, Body)> {
        let one = |e: &Effect| (e.envelope.node, e.body.clone());
        of.iter().map(one).collect()
    };
    let same = sets(&before) == sets(&now);
    out.extend(now);
    Ok((out, same))
}

/// An act of the thing `node` that brings back what stands of it now, and the points that it is done at (µm, the open
/// ground's frame); none where it is done from anywhere.
pub struct Opener {
    pub node: Id,
    pub form: String,
    at: Vec<Vec3>,
}

/// What opens again what is changed: that thing as a refusal calls it (`the gate`; empty for several), and its acts.
#[derive(Default)]
pub struct Openers {
    thing: String,
    acts: Vec<Opener>,
}

/// The acts that bring back what stands on `copy` of the thing that `effects` change it of.
pub fn openers(copy: &Replica, entries: &Json, effects: &[Effect]) -> R<Openers> {
    let (mut written, mut after) = (effects.to_vec(), copy.frozen());
    after.apply(&numbered(copy.header(), copy.version(), &mut written)?)?;
    let (was, tree) = (copy.tree(), after.tree());
    let Some(ground) = buildsafe::ground_in(tree).and_then(|g| tree.handle(g)) else {
        return Ok(Openers::default());
    };
    let mut things = BTreeSet::new();
    for e in effects.iter().filter(|e| says_what_stands(e)) {
        let n = was.handle(e.envelope.node).and_then(|h| was.node(h));
        things.extend(n.and_then(|n| {
            if is_floor(&n) {
                n.parent()
            } else {
                Some(n.id())
            }
        }));
    }
    // An act of one thing brings back only its own.
    if things.len() != 1 {
        return Ok(Openers::default());
    }
    let mut found = Openers::default();
    for id in things {
        let (Some(h), Some(before)) = (tree.handle(id), was.handle(id)) else {
            continue;
        };
        let (Some(n), Some(then)) = (tree.node(h), was.node(before)) else {
            continue;
        };
        let Some(entry) = crate::acts::entry_in(entries, tree, &n) else {
            continue;
        };
        let words = kind_words(n.kind().as_str());
        if !words.is_empty() {
            found.thing = format!("the {words}");
        }
        let stood = |now: &Now| {
            let none = Value::Array(Vec::new());
            then.fields().get(&F_SOLIDS).unwrap_or(&none) == &now.solids
                && floors(was, before).all(|f| {
                    let to = level(&f).and_then(|l| now.floors.get(&l));
                    to.is_none_or(|to| f.fields().get(&F_SURFACES).unwrap_or(&none) == to)
                })
        };
        for (form, _) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
            let Some(sets) = gives(&entry, form) else {
                continue;
            };
            let field = |f: u64| sets.get(&f).or_else(|| n.fields().get(&f)).cloned();
            if !stands(&entry, &field).is_some_and(|s| stood(&s)) {
                continue;
            }
            let Some(at) = done_at(&entry, form) else {
                continue;
            };
            let to = sim::ground::scene::xform_to(tree, h, ground);
            let at = to.and_then(|to| at.into_iter().map(|p| to.point(p)).collect());
            if let Ok(at) = at {
                let form = form.clone();
                found.acts.push(Opener { node: id, form, at });
            }
        }
    }
    Ok(found)
}

/// The world's entries, as they say which acts open what stands shut, and which doors are locked ([`safety::Opens`]).
pub struct Entries<'a>(pub &'a Json);

impl safety::Opens for Entries<'_> {
    fn openings(&self, tree: &Tree, ground: Id) -> Vec<Opening> {
        let Some(ground) = tree.handle(ground) else {
            return Vec::new();
        };
        let (mut found, mut under) = (Vec::new(), vec![tree.root()]);
        while let Some(h) = under.pop() {
            under.extend(tree.children(h).unwrap_or(&[]));
            found.extend(openings_of(self.0, tree, h, ground));
        }
        found
    }

    fn locks(&self, tree: &Tree, doors: &BTreeSet<Id>) -> Arc<Locks> {
        Arc::new(crate::locks::locked(tree, self.0, doors))
    }
}

/// The acts of the thing `h` that take away something of it, or lay a floor of it, as it stands on `tree`.
fn openings_of(entries: &Json, tree: &Tree, h: Handle, ground: Handle) -> Vec<Opening> {
    let mut found = Vec::new();
    let Some(n) = tree.node(h) else {
        return found;
    };
    if shaped(&|f| n.fields().contains_key(&f)) || entry_of(entries, tree, &n).is_none() {
        return found;
    }
    // Its points where its parts have them now, as an act is done at them.
    let Some(entry) = crate::acts::entry_in(entries, tree, &n) else {
        return found;
    };
    let live = |f: u64| n.fields().get(&f).cloned();
    let (Some(now), Ok(to)) = (
        stands(&entry, &live),
        sim::ground::scene::xform_to(tree, h, ground),
    ) else {
        return found;
    };
    let rows = |v: Option<&Value>| match v {
        Some(Value::Array(rows)) => rows.clone(),
        _ => Vec::new(),
    };
    let less = |all: Option<&Value>, those: Option<&Value>| {
        let those = rows(those);
        let mut left = rows(all);
        left.retain(|r| !those.contains(r));
        left
    };
    for (form, _) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        let Some(sets) = gives(&entry, form) else {
            continue;
        };
        let field = |f: u64| sets.get(&f).cloned().or_else(|| live(f));
        let Some(then) = stands(&entry, &field).filter(|then| *then != now) else {
            continue;
        };
        let Some(at) = done_at(&entry, form) else {
            continue;
        };
        let at: Result<Vec<Vec3>, String> = at.into_iter().map(|p| to.point(p)).collect();
        let Ok(at) = at else { continue };
        let mut opening = Opening {
            thing: n.id(),
            act: form.clone(),
            at,
            near: form_runner::APPROACH_REACH / 1000,
            edges: Vec::new(),
        };
        let gone = less(Some(&now.solids), Some(&then.solids));
        let gone = BTreeMap::from([(F_SOLIDS, Value::Array(gone))]);
        for b in boxes_of(&gone, Vec3::ZERO, Quat::IDENTITY).unwrap_or_default() {
            edges(&mut opening, &to, &b.ring, (b.y0, b.y1));
        }
        for floor in floors(tree, h) {
            let Some(l) = level(&floor) else { continue };
            let comes = less(then.floors.get(&l), now.floors.get(&l));
            let to = tree.handle(floor.id()).map(|f| {
                let to = sim::ground::scene::xform_to(tree, f, ground);
                to.map(|to| (to, comes))
            });
            let Some(Ok((to, comes))) = to else { continue };
            for (y, ring) in comes.iter().filter_map(surface) {
                edges(&mut opening, &to, &ring, (y, y));
            }
        }
        if !opening.edges.is_empty() {
            found.push(opening);
        }
    }
    found
}

/// Adds to `opening` the edges of a box or a surface over `ring` (µm, the frame that `to` leads from), `y` its heights.
fn edges(
    opening: &mut Opening,
    to: &sim::ground::scene::Xform,
    ring: &[[i64; 2]],
    (y0, y1): (i64, i64),
) {
    let point = |p: &[i64; 2]| to.point(Vec3::new(p[0], y0, p[1]));
    if let Ok(ring) = ring.iter().map(point).collect::<Result<Vec<_>, _>>()
        && let Some(first) = ring.first()
    {
        let low = first.y;
        let ring: Vec<[i64; 2]> = ring.iter().map(|p| [p.x, p.z]).collect();
        opening.along(&ring, (low, low + y1 - y0));
    }
}

/// A row of a floor's surfaces ([`F_SURFACES`]): its height and its corners, µm.
fn surface(row: &Value) -> Option<(i64, Vec<[i64; 2]>)> {
    let um = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).ok()?.checked_mul(1000),
        Value::Nint(n) => (-1 - i64::try_from(*n).ok()?).checked_mul(1000),
        _ => None,
    };
    let corner = |p: &Value| match p {
        Value::Array(p) => Some([um(p.first()?)?, um(p.get(1)?)?]),
        _ => None,
    };
    let Value::Array(row) = row else { return None };
    let [y, Value::Array(ring)] = row.as_slice() else {
        return None;
    };
    Some((um(y)?, ring.iter().map(corner).collect::<Option<_>>()?))
}

/// The fields that act `form` of `entry` gives its thing; none for one that no Soul does by itself.
fn gives(entry: &Json, form: &str) -> Option<BTreeMap<u64, Value>> {
    let f = entry.get("forms")?.get(form)?;
    let says = |k: &str| f.get(k).and_then(Json::str);
    if says("starts") != Some("act") || says("who") == Some("world") {
        return None;
    }
    let effects = form_runner::bind_effects_args(entry, form, &form_runner::Args::new()).ok()?;
    let set = |e| match e {
        form_runner::Effect::Set { field, to } => Some((field, to)),
        _ => None,
    };
    Some(effects.into_iter().filter_map(set).collect())
}

/// The points of the thing that act `form` of `entry` is done at; none where it takes more than walks and moves there.
fn done_at(entry: &Json, form: &str) -> Option<Vec<Vec3>> {
    // One that joins a role has its walk put in by the world, and no step that says so.
    if form_runner::role_reach(entry, form).is_some() {
        return None;
    }
    let args = form_runner::Args::new();
    let needs = entry.get("forms")?.get(form)?.get("needs");
    let near = |n: &&Json| n.get("need").and_then(Json::str) == Some("within_reach");
    if !matches!(sim::forms::bind_stages_with(entry, form, &args), Ok(None)) {
        return None;
    }
    let mut at = Vec::new();
    for step in form_runner::bind_with(entry, form, &args).ok()? {
        match step {
            // The walk to a move's point says it without its height: the move does.
            Step::WalkTo { approach: true, .. } | Step::Wait(_) => {}
            Step::WalkTo {
                at: p, on: None, ..
            } => at.push(p),
            Step::Move {
                at: None, on: None, ..
            } => {}
            Step::Move {
                at: Some(p),
                on: None,
                ..
            } => {
                at.push(form_runner::point(entry, p.as_str()).ok()?);
            }
            _ => return None,
        }
    }
    for need in needs.and_then(Json::arr).unwrap_or(&[]).iter().filter(near) {
        let p = need.get("point").and_then(Json::str)?;
        at.push(form_runner::point(entry, p).ok()?);
    }
    Some(at)
}

/// Those of `bodies` that `of`'s guards leave with less ground than they had and that had no way out before
/// ([`Guard::parts_off`]): for a change of what stands, each shutting is to be undone from inside, one after the other.
fn parted<'a>(bodies: &[Who], of: &dyn Fn(Id) -> Option<&'a Guard>) -> Vec<Unsafe> {
    let one = |w: &Who| of(w.body)?.parts_off(w);
    bodies.iter().filter_map(one).collect()
}

/// `found`, whom no act is asked for.
fn unanswered(found: Vec<Unsafe>) -> Vec<(Unsafe, Option<String>)> {
    found.into_iter().map(|u| (u, None)).collect()
}

/// Refused when a guard finds somebody of `found` kept from what lets them out ([`Judged::of`]'s rule for what changes
/// nothing of what stands).
pub fn bars_nobody(mut found: Vec<Unsafe>) -> R<()> {
    found.retain(barred);
    verdict(&unanswered(found), "")
}

/// Refused when `guards` part one of `bodies` so: several acts together are not asked what opens them again.
pub fn parts_nobody(
    bodies: &[Who],
    (guard, by_class): (&Guard, &BTreeMap<Size, Guard>),
    classes: &BTreeMap<Id, Size>,
) -> R<()> {
    let of = |body| of_class(guard, by_class, classes, body);
    verdict(&unanswered(parted(bodies, &of)), "")
}

/// Those of `found`, who is [`parted`] among them, that may not stay, each with why none of `openers` lets it: one that would be shut in may, when it
/// walks to where such an act is done with the way shut and `opens` lets it do it.
fn stuck<'a>(
    found: Vec<Unsafe>,
    bodies: &[Who],
    (guard, locks): (&dyn Fn(Id) -> Option<&'a Guard>, &Arc<Locks>),
    openers: &Openers,
    opens: &dyn Fn(Id, &Opener) -> Result<(), String>,
) -> Vec<(Unsafe, Option<String>)> {
    let mut stuck = Vec::new();
    for u in found {
        let who = bodies.iter().find(|w| w.soul == u.soul);
        let asked = u.name == CUTS_OFF && !barred(&u) && !openers.acts.is_empty();
        let (Some(w), true) = (who, asked) else {
            stuck.push((u, None));
            continue;
        };
        let walks = |o: &&Opener| {
            let near = form_runner::APPROACH_REACH / 1000;
            guard(w.body).is_some_and(|g| o.at.iter().all(|p| g.walks_to(w, *p, near, locks)))
        };
        let (soul, it) = (show(u.soul), thing_or(&openers.thing, "it"));
        let by = |o: &Opener, but: String| {
            format!(
                "{it} is opened again by `{}`, and Soul {soul} {but}",
                o.form
            )
        };
        let mut why = Some(by(
            &openers.acts[0],
            "couldn't get to where that is done".into(),
        ));
        for o in openers.acts.iter().filter(walks) {
            match opens(w.body, o) {
                Ok(()) => why = None,
                Err(no) => {
                    let no = no.split("; next:").next().unwrap_or_default();
                    let no = plainly(no);
                    let but = match no.strip_prefix("you hold ") {
                        Some(what) => format!("holds {what}"),
                        None if no.is_empty() => "couldn't do that".to_owned(),
                        None => format!("couldn't do that ({no})"),
                    };
                    why = Some(by(o, but));
                }
            }
            if why.is_none() {
                break;
            }
        }
        if why.is_some() {
            stuck.push((u, why));
        }
    }
    stuck
}

/// The guard on what an act changes of what stands, whom it judges, and what opens it again.
pub struct Judged {
    pub guard: Guard,
    pub by_class: BTreeMap<Size, Guard>,
    pub souls: Vec<Who>,
    pub openers: Openers,
    /// Whether it changes what stands; else it is asked only whether it bars somebody's way to what lets them out.
    pub shapes: bool,
}

/// Off the clock: refused for the first of `found` that is stuck however the acts that open it again stand to it.
pub fn stays(
    mut found: Vec<Unsafe>,
    bodies: &[Who],
    (guard, by_class): (&Guard, &BTreeMap<Size, Guard>),
    (classes, locks): (&BTreeMap<Id, Size>, &Arc<Locks>),
    openers: &Openers,
) -> R<()> {
    let of = |body| of_class(guard, by_class, classes, body);
    found.extend(parted(bodies, &of));
    for (g, w) in asks_ways(&found, bodies, &of, openers) {
        g.finds_ways(w, locks);
    }
    let stuck = stuck(found, bodies, (&of, locks), openers, &|_, _| Ok(()));
    verdict(&stuck, &openers.thing)
}

/// Whether `u` is somebody whom the change keeps from what lets them out: no act of what changes makes up for that.
fn barred(u: &Unsafe) -> bool {
    matches!(u.thing, Some((_, Use::Opens)))
}

/// Who of `found` is asked whether it gets to where it is opened again, each with its guard.
fn asks_ways<'a, 'b>(
    found: &[Unsafe],
    bodies: &'b [Who],
    guard: &dyn Fn(Id) -> Option<&'a Guard>,
    openers: &Openers,
) -> Vec<(&'a Guard, &'b Who)> {
    if openers.acts.iter().all(|o| o.at.is_empty()) {
        return Vec::new();
    }
    let cut = found.iter().filter(|u| u.name == CUTS_OFF);
    let who = cut.filter_map(|u| bodies.iter().find(|w| w.soul == u.soul));
    who.filter_map(|w| Some((guard(w.body)?, w))).collect()
}

/// The guard that judges `body`.
fn of_class<'a>(
    guard: &'a Guard,
    by_class: &'a BTreeMap<Size, Guard>,
    classes: &BTreeMap<Id, Size>,
    body: Id,
) -> Option<&'a Guard> {
    match classes.get(&body) {
        None | Some(Size::Standard) => Some(guard),
        Some(size) => by_class.get(size),
    }
}

impl Judged {
    /// Off the clock: `effects`' change of what stands, judged on `copy` and its `town`. Where they change nothing of it (a
    /// thing put down or taken, a door locked), they are judged only while somebody is shut in, and only for who is kept from
    /// what lets them out; none while nobody is. Who sits in the thing sits on: only what is done to the ground and the
    /// boxes round them is asked.
    pub fn of(
        copy: &Replica,
        town: &mut buildsafe::TownCopy,
        (kinds, entries): (&BTreeMap<String, Kind>, &Json),
        (moving, classes, locks): (&[Who], &BTreeMap<Id, Size>, &Arc<Locks>),
        effects: &[Effect],
    ) -> R<Option<Judged>> {
        let mut shape: Vec<Effect> = effects
            .iter()
            .filter(|e| says_what_stands(e))
            .cloned()
            .collect();
        let shapes = !shape.is_empty();
        let Some(t) = town.on(copy, buildsafe::open_ground(copy), false) else {
            return Ok(None);
        };
        let souls = buildsafe::souls(copy, kinds);
        let bodies = buildsafe::judged(souls.clone(), moving);
        let opens = Entries(entries);
        let known = Known::of(t).inside(&opens, &bodies);
        if !shapes {
            if !safety::anybody_inside(&known, &bodies, classes) {
                return Ok(None);
            }
            shape = effects.to_vec();
        }
        let part = numbered(copy.header(), copy.version(), &mut shape)?;
        let (guard, by_class, mut found) =
            safety::check_on_classes(copy.tree(), copy.header(), &part, &bodies, &known, classes)
                .map_err(|detail| Refusal {
                name: "edit.unsafe-check",
                detail,
            })?;
        let mut its = Openers::default();
        if shapes {
            its = openers(copy, entries, effects)?;
            let of = (classes, locks);
            stays(found, &bodies, (&guard, &by_class), of, &its)?;
        } else {
            found.retain(barred);
            verdict(&unanswered(found), "")?;
        }
        Ok(Some(Judged {
            guard,
            by_class,
            souls,
            openers: its,
            shapes,
        }))
    }

    /// The same for the bodies as they stand now, and whether those it would shut in may open it (`opens`). Lookups only:
    /// where a door was locked or undone since, or one with other keys came in, it is judged again off the clock
    /// (`prepared_again`).
    pub fn still(
        &self,
        b: &crate::bodies::Bodies,
        opens: &dyn Fn(Id, &Opener) -> Result<(), String>,
    ) -> R<()> {
        let bodies = buildsafe::judged(self.souls.clone(), &buildsafe::moving(b));
        let classes = b.classes();
        let found = safety::judge_by_class(&self.guard, &self.by_class, &classes, &bodies);
        let mut found = found.map_err(|u| Refusal {
            name: safety::CLASS_UNCHECKED,
            detail: u.to_string(),
        })?;
        if !self.shapes {
            found.retain(barred);
            return verdict(&unanswered(found), "");
        }
        let of = |body| of_class(&self.guard, &self.by_class, &classes, body);
        let locks = &b.town.locks;
        found.extend(parted(&bodies, &of));
        let asked = asks_ways(&found, &bodies, &of, &self.openers);
        if asked.iter().any(|(g, w)| !g.has_ways(w, locks)) {
            return Err(Refusal {
                name: "edit.stale",
                detail: "who is inside, or which doors are locked, changed each time it was looked at; nothing changed; next: ask again".into(),
            });
        }
        let stuck = stuck(found, &bodies, (&of, locks), &self.openers, opens);
        verdict(&stuck, &self.openers.thing)
    }
}

/// `thing`, else `other` where it has no words of its own.
fn thing_or<'a>(thing: &'a str, other: &'a str) -> &'a str {
    if thing.is_empty() { other } else { thing }
}

/// `words` with each kind in them as a person reads it (`you hold no eden:chair` reads `you hold no chair`). A node's
/// short id has a number behind its colon, a kind never.
fn plainly(words: &str) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || "_-:@".contains(c);
    let kind = |w: &str| {
        let own = w.split_once(':');
        own.is_some_and(|(of, k)| {
            !of.is_empty() && k.starts_with(|c: char| c.is_ascii_alphabetic())
        })
    };
    let mut out = String::with_capacity(words.len());
    let mut left = words;
    while let Some(c) = left.chars().next() {
        let end = left.find(|c: char| !part(c)).unwrap_or(left.len());
        let end = left[..end].trim_end_matches(':').len();
        let (word, rest) = left.split_at(end.max(c.len_utf8()));
        match kind(word) {
            true => out.push_str(&kind_words(word)),
            false => out.push_str(word),
        }
        left = rest;
    }
    out
}

/// The refusal for the first of `found`, by the name an edit's has: who is in the way of `thing`, why it couldn't open it
/// again, and what to do.
fn verdict(found: &[(Unsafe, Option<String>)], thing: &str) -> R<()> {
    let Some((first, stuck)) = found.first() else {
        return Ok(());
    };
    let soul = show(first.soul);
    if let Some(why) = stuck {
        return Err(Refusal {
            name: first.name,
            detail: format!(
                "Soul {soul} would be shut in: {why}; nothing changed; next: ask again once Soul {soul} is out"
            ),
        });
    }
    if barred(first) {
        return Err(Refusal {
            name: first.name,
            detail: format!(
                "Soul {soul} is shut in and would no longer get to where that is opened; nothing changed; next: ask again once Soul {soul} is out"
            ),
        });
    }
    let thing = thing_or(thing, "it");
    let why = match first.name {
        "edit.would-bury" => {
            format!("Soul {soul} stands where {thing} would close, or on what would go")
        }
        "edit.would-cut-off" => {
            format!("{thing} would take the ground from under Soul {soul}, or leave no way out")
        }
        _ => format!("Soul {soul} is where {thing} would close"),
    };
    Err(Refusal {
        name: first.name,
        detail: format!("{why}; nothing changed; next: ask again once Soul {soul} is clear of it"),
    })
}

/// `edit` with what stands of its things: each that it places, resizes or gives another state.
pub fn with_follows(edit: &mut Edit, entries: &Json, tree: &Tree) -> Result<(), Refused> {
    // What it places, by its name there: the entry, and its fields as the whole edit leaves them.
    type Placed = (Json, BTreeMap<u64, Value>);
    let mut placed: BTreeMap<u64, Placed> = BTreeMap::new();
    let batch = buildsafe::defined_in(edit);
    let mut leaves: BTreeSet<Ref> = BTreeSet::new();
    let mut sets_now: BTreeMap<(Id, u64), Value> = BTreeMap::new();
    let mut things: BTreeMap<Id, usize> = BTreeMap::new();
    for (i, op) in edit.ops.iter().enumerate() {
        match op {
            Op::Place {
                name, kind, fields, ..
            } if !defined::is_definition(kind.as_str()) => {
                let full = kind.as_str();
                let boot = entries.get(import_eden::entry_name(full, fields)).cloned();
                let own = || {
                    let d = batch.get(full).cloned();
                    let d = d.or_else(|| defined::defined_named(tree, full))?;
                    Some(d.entry.clone())
                };
                if let Some(e) = boot.or_else(own).filter(follows::any) {
                    placed.insert(*name, (e, fields.clone()));
                }
            }
            Op::Doorway { door, .. } => {
                leaves.insert(*door);
            }
            Op::Set {
                node: Ref::New(name),
                field,
                to,
            } => {
                if let Some((_, fields)) = placed.get_mut(name) {
                    fields.insert(*field, to.clone());
                }
            }
            Op::Set {
                node: Ref::Node(id),
                field,
                to,
            } => {
                let Some(n) = tree.handle(*id).and_then(|h| tree.node(h)) else {
                    continue;
                };
                sets_now.insert((*id, *field), to.clone());
                let of = match is_floor(&n) && *field == F_SURFACES {
                    true => (n.parent().and_then(|p| tree.handle(p))).and_then(|h| tree.node(h)),
                    false => Some(n),
                };
                let Some(of) = of else { continue };
                let entry = entry_of(entries, tree, &of);
                if entry.is_some_and(|e| *field == F_SURFACES || may_change(&e, *field)) {
                    things.entry(of.id()).or_insert(i);
                }
            }
            _ => {}
        }
    }
    let gone: BTreeSet<Ref> = (edit.ops.iter())
        .filter_map(|op| match op {
            Op::Remove { node } => Some(*node),
            _ => None,
        })
        .collect();
    for (name, (entry, fields)) in placed {
        if shaped(&|f| fields.contains_key(&f)) || leaves.contains(&Ref::New(name)) {
            continue;
        }
        let Some(now) = stands(&entry, &|f| fields.get(&f).cloned()) else {
            continue;
        };
        for op in &mut edit.ops {
            match op {
                Op::Place {
                    name: n, fields, ..
                } if *n == name => {
                    fields.insert(F_SOLIDS, now.solids.clone());
                }
                Op::Place {
                    kind,
                    parent: Ref::New(p),
                    fields,
                    ..
                } if *p == name && plain(kind.as_str()) == FLOOR => {
                    if let Some(Value::Uint(l)) = fields.get(&F_LEVEL)
                        && let Some(to) = now.floors.get(l)
                    {
                        fields.insert(F_SURFACES, to.clone());
                    }
                }
                Op::Set {
                    node: Ref::New(n),
                    field: F_SOLIDS,
                    to,
                } if *n == name => *to = now.solids.clone(),
                _ => {}
            }
        }
    }
    let field = |id: Id, f: u64| {
        let live = || {
            let n = tree.handle(id).and_then(|h| tree.node(h))?;
            n.fields().get(&f).cloned()
        };
        sets_now.get(&(id, f)).cloned().or_else(live)
    };
    let moves = Moves::in_edit(tree, &edit.ops);
    let mut adds = Vec::new();
    for (id, op) in things {
        let Some(n) = tree.handle(id).and_then(|h| tree.node(h)) else {
            continue;
        };
        let Some(entry) = entry_of(entries, tree, &n) else {
            continue;
        };
        let r = Ref::Node(id);
        if gone.contains(&r) || leaves.contains(&r) {
            continue;
        }
        let found = sets(tree, &n, &entry, &field, &moves).map_err(|r| Refused {
            op: Some(op),
            name: r.name,
            detail: r.detail,
        })?;
        adds.extend(found);
    }
    for s in adds {
        let there = edit.ops.iter_mut().find_map(|op| match op {
            Op::Set {
                node: Ref::Node(id),
                field,
                to,
            } if (*id, *field) == (s.node, s.field) => Some(to),
            _ => None,
        });
        match there {
            Some(to) => *to = s.to,
            None => edit.ops.push(Op::Set {
                node: Ref::Node(s.node),
                field: s.field,
                to: s.to,
            }),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
