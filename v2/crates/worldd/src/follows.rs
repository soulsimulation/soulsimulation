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
//! - **An edit** ([`with_follows`]): in the same edit, so it is judged as one, and an undo takes both back.
//! - **What lies on it**: a thing left on a part that goes is not let fall. It is in the way ([`IN_THE_WAY`]).
//!
//! A door is none of these: what opens for whoever walks through is a doorway ([`crate::passing`]).

use crate::answers::several::numbered;
use crate::buildsafe;
use replica::apply::Replica;
use replica::edit::{Edit, Op, Ref, Refused};
use replica::effects::{Body, Change, ChangeRec, Effect, Refusal, Rest, TransferRec};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::follows::{self, F_LEVEL, F_SURFACES, Now};
use replica::kinds::sizes::Size;
use replica::kinds::solid::{F_SOLIDS, now as boxes_of};
use replica::kinds::{defined, parts};
use replica::pose::Vec3;
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{F_SCALE, Handle, NodeRef, Tree};
use replica::world_model::{Kind, plain, show};
use sim::edit::safety::{self, Guard, Known, Who};
use sim::forms::amounts::field_now;
use sim::ground::scene::{F_LINE, F_OPEN_DOOR_LINK, F_OUTLINE, FLOOR, within};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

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
    let kids = tree.handle(on).and_then(|h| tree.children(h)).unwrap_or(&[]);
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

/// The guard on what an act changes of what stands, and whom it judges.
pub struct Judged {
    pub guard: Guard,
    pub by_class: BTreeMap<Size, Guard>,
    pub souls: Vec<Who>,
}

impl Judged {
    /// Off the clock: `effects`' change of what stands, judged on `copy` and its `town`; none where they change nothing of
    /// it. Who sits in the thing sits on: only what is done to the ground and the boxes round them is asked.
    pub fn of(
        copy: &Replica,
        town: &mut buildsafe::TownCopy,
        kinds: &BTreeMap<String, Kind>,
        (moving, classes): (&[Who], &BTreeMap<Id, Size>),
        effects: &[Effect],
    ) -> R<Option<Judged>> {
        let mut shape: Vec<Effect> = effects
            .iter()
            .filter(|e| says_what_stands(e))
            .cloned()
            .collect();
        if shape.is_empty() {
            return Ok(None);
        }
        let Some(t) = town.on(copy, buildsafe::open_ground(copy), false) else {
            return Ok(None);
        };
        let part = numbered(copy.header(), copy.version(), &mut shape)?;
        let souls = buildsafe::souls(copy, kinds);
        let bodies = buildsafe::judged(souls.clone(), moving);
        let known = Known::of(t);
        let (guard, by_class, found) =
            safety::check_on_classes(copy.tree(), copy.header(), &part, &bodies, &known, classes)
                .map_err(|detail| Refusal {
                name: "edit.unsafe-check",
                detail,
            })?;
        verdict(&found)?;
        Ok(Some(Judged {
            guard,
            by_class,
            souls,
        }))
    }

    /// The same for the bodies as they stand now.
    pub fn still(&self, b: &crate::bodies::Bodies) -> R<()> {
        let bodies = buildsafe::judged(self.souls.clone(), &buildsafe::moving(b));
        let found = safety::judge_by_class(&self.guard, &self.by_class, &b.classes(), &bodies);
        verdict(&found.map_err(|u| Refusal {
            name: safety::CLASS_UNCHECKED,
            detail: u.to_string(),
        })?)
    }
}

/// The refusal for the first of `found`, by the name an edit's has: who is in the way, and what to do.
pub fn verdict(found: &[replica::edit::Unsafe]) -> R<()> {
    let Some(first) = found.first() else {
        return Ok(());
    };
    let soul = show(first.soul);
    let why = match first.name {
        "edit.would-bury" => {
            format!("Soul {soul} stands where it would close, or on what would go")
        }
        "edit.would-cut-off" => {
            format!("it would take the ground from under Soul {soul} or leave it no way out")
        }
        _ => format!("Soul {soul} is where it would close"),
    };
    Err(Refusal {
        name: first.name,
        detail: format!("{why}; nothing changed; next: ask again once {soul} is clear of it"),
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
