//! The floors of things laid along a line and walked above the ground (#11070, [`sim::decks`]) as a creator's edit makes
//! them: laid with the thing, in the same edit, and laid anew by every later edit that changes the line, the thing's
//! place, the ground or a water under it. So one undo takes a bridge and its floor back together, and no edit leaves a
//! floor where its thing no longer is.
//!
//! - **Whose floor.** The world's own is marked ([`F_LAID`]). A thing that brings solids or a floor of its own, as a
//!   building does ([`crate::buildsafe::with_buildings`]), and one that stood without a floor before, get none.
//! - **Not set by hand.** An edit that moves or reshapes the world's own floor is refused `deck.own-floor`: it follows the
//!   line. It may be taken away; then the thing is drawn and nothing more, as one without the word in its entry.
//! - **Brought by a file.** A marked floor placed into a thing that has one already takes that one's place: a copy's thing
//!   and its floor may come in two edits.
//! - **An edit that has nothing to do with one** is looked at no further than its own operations.

use replica::apply::Replica;
use replica::edit::{self, Edit, Op, Ref, Refused, Spot, World};
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter};
use replica::kinds::defined;
use replica::kinds::ways::Deck;
use replica::pose::{Quat, Support};
use replica::rules::json::Value as Json;
use replica::tree::{NodeRef, Tree};
use replica::world_model::{Audience, plain};
use sim::decks::{F_LAID, Off, Unlaid, off};
use sim::ground::scene::{F_LINE, F_PLACE_OF, F_SOLIDS, F_SURFACES, FLOOR};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

fn refused(op: Option<usize>, name: &'static str, detail: String) -> Refused {
    Refused { op, name, detail }
}

/// What the entry of a node's kind says of its deck: one of the world's own `entries`, or a creator's, by its definition
/// in `tree`.
pub fn of_kinds<'a>(
    entries: &'a Json,
    tree: &'a Tree,
) -> impl Fn(&NodeRef<'_>) -> Option<Deck> + 'a {
    let creators: RefCell<BTreeMap<String, Option<Deck>>> = RefCell::default();
    move |n| {
        let kind = n.kind().as_str();
        if let Some(entry) = entries.get(import_eden::entry_name(kind, n.fields())) {
            return Deck::read(entry).ok().flatten();
        }
        let read = || {
            Deck::read(&defined::defined_named(tree, kind)?.entry)
                .ok()
                .flatten()
        };
        *(creators.borrow_mut().entry(kind.to_owned())).or_insert_with(read)
    }
}

/// The name a refusal gives the thing `id`: what its kind is called, and its id.
fn called(tree: &Tree, id: Id) -> String {
    let kind = tree.handle(id).and_then(|h| tree.node(h));
    let kind = kind.map(|n| plain(n.kind().as_str()).to_owned());
    let words = kind.as_deref().and_then(|k| k.split(':').next_back());
    format!(
        "the {} {}",
        words.unwrap_or("thing").replace('_', " "),
        replica::world_model::show(id)
    )
}

/// The world's own floors of the thing `id` in `tree`.
fn own_floors(tree: &Tree, id: Id) -> Vec<Id> {
    let kids = tree
        .handle(id)
        .and_then(|h| tree.children(h))
        .unwrap_or(&[]);
    let kids = kids.iter().filter_map(|h| tree.node(*h));
    kids.filter(|n| n.fields().contains_key(&F_LAID))
        .map(|n| n.id())
        .collect()
}

/// Whether `batch` lays a thing that is walked along its line, or changes where such a floor lies: its thing, the ground
/// or a water. Read from its operations and from the nodes they name alone.
fn touches(batch: &Edit, entries: &Json, tree: &Tree, ground: Id) -> bool {
    let states = |entry: &Json| matches!(Deck::read(entry), Ok(Some(_)));
    let has_deck = |kind: &str, fields: &BTreeMap<u64, Value>| {
        if let Some(entry) = entries.get(import_eden::entry_name(kind, fields)) {
            return states(entry);
        }
        // One that this batch defines is read once the batch stands.
        let defines = |op: &Op| {
            matches!(op, Op::Place { kind: k, fields, .. }
                if defined::is_definition(k.as_str()) && defined::named(fields) == Some(kind))
        };
        batch.ops.iter().any(defines)
            || defined::defined_named(tree, kind).is_some_and(|d| states(&d.entry))
    };
    let lays = |op: &Op| match op {
        Op::Place { kind, fields, .. } => {
            fields.contains_key(&F_LAID)
                || (fields.contains_key(&F_LINE) && has_deck(kind.as_str(), fields))
        }
        Op::Set {
            node: Ref::New(_),
            field,
            ..
        } => *field == F_LINE,
        _ => false,
    };
    // A water, a floor of the world's own, or a thing that has one.
    let under_one = |r: &Ref| {
        let Ref::Node(id) = r else { return false };
        let n = tree.handle(*id).and_then(|h| tree.node(h));
        n.is_some_and(|n| {
            [F_PLACE_OF, F_LAID]
                .iter()
                .any(|f| n.fields().contains_key(f))
                || !own_floors(tree, *id).is_empty()
        })
    };
    let changes = |op: &Op| match op {
        Op::Place { fields, .. } => fields.contains_key(&F_PLACE_OF),
        Op::Set { node, field, .. }
        | Op::Rows { node, field, .. }
        | Op::RowsOut { node, field, .. } => {
            sim::ground::shapes(*field) && (*node == Ref::Node(ground) || under_one(node))
        }
        Op::Move { node, .. } | Op::Remove { node } => under_one(node),
        _ => false,
    };
    batch.ops.iter().any(lays) || (tree.ever_held(F_LAID) && batch.ops.iter().any(changes))
}

/// `batch` with the floors that the world lays along the lines of its things, and those it lays anew (the module's notes).
/// One with nothing of the kind is left as it is; one that the world's check refuses is left for that check.
pub fn with_decks(
    batch: &mut Edit,
    copy: &Replica,
    world: &World,
    (entries, ground): (&Json, Option<Id>),
) -> Result<(), Refused> {
    let tree = copy.tree();
    let Some(ground) = ground.filter(|g| touches(batch, entries, tree, *g)) else {
        return Ok(());
    };
    let pinned = |k: &&String| plain(k) == FLOOR;
    let Some(floor) = world.kinds.keys().find(pinned).and_then(|k| Name::new(k)) else {
        return Ok(());
    };
    // A floor of the world's own is no creator's to shape; one that a file brings takes the place of the one there.
    let mut out = BTreeSet::new();
    for (i, op) in batch.ops.iter().enumerate() {
        match op {
            Op::Move {
                node: Ref::Node(id),
                ..
            }
            | Op::Set {
                node: Ref::Node(id),
                field: F_SURFACES | F_LAID,
                ..
            }
            | Op::Rows {
                node: Ref::Node(id),
                field: F_SURFACES,
                ..
            }
            | Op::RowsOut {
                node: Ref::Node(id),
                field: F_SURFACES,
                ..
            } => {
                let n = tree.handle(*id).and_then(|h| tree.node(h));
                let of = n
                    .filter(|n| n.fields().contains_key(&F_LAID))
                    .and_then(|n| n.parent());
                if let Some(of) = of {
                    let why = format!(
                        "this floor is laid by the world along {}, and follows its line; next: change the line or the \
                         width of that, or take it away and lay it again",
                        called(tree, of)
                    );
                    return Err(refused(Some(i), "deck.own-floor", why));
                }
            }
            Op::Place {
                parent: Ref::Node(id),
                fields,
                ..
            } if fields.contains_key(&F_LAID) => {
                out.extend(own_floors(tree, *id));
            }
            _ => {}
        }
    }
    let gone = |op: &Op| matches!(op, Op::Remove { node: Ref::Node(id) } if out.contains(id));
    if !batch.ops.iter().any(gone) {
        batch.ops.extend(out.iter().map(|id| Op::Remove {
            node: Ref::Node(*id),
        }));
    }
    // The batch as it would stand, on a copy.
    let Ok(planned) =
        edit::check(batch.clone(), copy, world).and_then(|c| sim::edit::plan(c, copy, None))
    else {
        return Ok(());
    };
    let mut preview = copy.frozen();
    let mut minter = Minter::new(sim::edit::PROVISIONAL);
    let Ok(done) = sim::edit::commit(&mut preview, &mut minter, &planned, &[], 0) else {
        return Ok(());
    };
    let after = preview.tree();
    let names: BTreeMap<Id, u64> = done.names.iter().map(|(name, id)| (*id, *name)).collect();
    let placed = |name: u64| {
        let at = |op: &Op| matches!(op, Op::Place { name: n, .. } if *n == name);
        batch.ops.iter().position(at)
    };
    let own = |id: Id| names.get(&id).and_then(|name| placed(*name));
    // The operation that names the thing, if one does.
    let named = |id: Id| {
        let names_it = |op: &Op| match op {
            Op::Set { node, .. } | Op::Move { node, .. } => *node == Ref::Node(id),
            _ => false,
        };
        own(id).or_else(|| batch.ops.iter().position(names_it))
    };
    let brings = |thing: Id| {
        let n = after.handle(thing).and_then(|h| after.node(h));
        n.is_some_and(|n| n.fields().contains_key(&F_SOLIDS))
    };
    let mut next = batch
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::Place { name, .. } | Op::Doorway { name, .. } | Op::Link { name, .. } => {
                Some(*name)
            }
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let (mut adds, mut lies) = (Vec::new(), Vec::new());
    for o in off(tree, after, ground, &of_kinds(entries, after)) {
        if o.floor.is_none() && brings(o.thing) {
            continue;
        }
        let laid = match o.laid {
            Ok(laid) => laid,
            Err(why) => return Err(unlaid(after, (o.thing, own(o.thing), named(o.thing)), &why)),
        };
        match o.floor.map(|id| (id, own(id))) {
            // One the batch brings: it is placed as it should lie.
            Some((_, Some(i))) => lies.push((i, laid.surfaces)),
            Some((id, None)) => adds.push(Op::Set {
                node: Ref::Node(id),
                field: F_SURFACES,
                to: laid.surfaces,
            }),
            None => {
                next += 1;
                adds.push(Op::Place {
                    name: next,
                    kind: floor.clone(),
                    parent: names
                        .get(&o.thing)
                        .map_or(Ref::Node(o.thing), |n| Ref::New(*n)),
                    at: Spot {
                        slot: None,
                        position: laid.at,
                        orientation: Quat::IDENTITY,
                        support: Support::None,
                    },
                    audience: Audience::Everyone,
                    fields: BTreeMap::from([
                        (import_eden::F_LEVEL, Value::Uint(0)),
                        (F_SURFACES, laid.surfaces),
                        (F_LAID, Value::Uint(1)),
                    ]),
                });
            }
        }
    }
    for (i, surfaces) in lies {
        if let Some(Op::Place { fields, .. }) = batch.ops.get_mut(i) {
            fields.insert(F_SURFACES, surfaces);
        }
    }
    batch.ops.extend(adds);
    Ok(())
}

/// The refusal of an edit whose thing `thing` cannot be laid: by the operation that lays it, or that names it, or, where
/// none does, as what changes the ground under it.
fn unlaid(
    after: &Tree,
    (thing, laid, named): (Id, Option<usize>, Option<usize>),
    why: &Unlaid,
) -> Refused {
    let what = match laid {
        Some(_) => "the thing laid here".to_owned(),
        None => called(after, thing),
    };
    let (name, mut detail) = why.refusal(&what);
    if named.is_none() {
        detail = format!("this changes what lies under {what}, which people walk on: {detail}");
    }
    refused(named, name, detail)
}

/// The floors of the world's own that `after` has off their lines and `before` had not, each with its thing: what an undo
/// or a redo would leave so.
pub fn left_off(before: &Tree, after: &Tree, ground: Id, entries: &Json) -> Vec<[Id; 2]> {
    if !after.ever_held(F_LAID) {
        return Vec::new();
    }
    let all = off(before, after, ground, &of_kinds(entries, after));
    let own = |o: Off| Some([o.thing, o.floor?]);
    all.into_iter().filter_map(own).collect()
}

#[cfg(test)]
mod tests;
