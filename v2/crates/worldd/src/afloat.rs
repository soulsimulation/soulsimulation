//! What lies in a water goes with the water (#12300): an edit that digs, fills, raises, sinks, moves or takes away a water
//! of the open ground, or changes the ground under it, puts each thing whose entry says `in_water`
//! ([`replica::kinds::in_water`]) where it then rests, in the same edit, so that one undo takes back both. It lies on the
//! new surface, or on the ground where no water is left. One that somebody hung higher or sank deeper on purpose stays as
//! it is, and so does a boat (`crate::carrier` moors it where its creator put it).
//!
//! What is placed or moved by itself is [`crate::buildsafe::float_as_kinds`]'s.

use crate::buildsafe::{Afloat, Land, Lies, defined_here};
use replica::apply::Replica;
use replica::edit::{self, Edit, Op, Ref, Spot, World};
use replica::ids::{Id, Minter};
use replica::kinds::defined;
use replica::pose::{Support, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::{NodeRef, Tree};
use sim::courses::punts::{is_water, waters_of};
use sim::ground::scene::F_TILES;
use std::collections::{BTreeMap, BTreeSet};

/// Whether `batch` changes a water of the open ground `ground`, or the ground's heights.
fn changes_water(batch: &Edit, tree: &Tree, ground: Id) -> bool {
    let water = |r: &Ref| {
        let Ref::Node(id) = r else { return false };
        let n = tree.handle(*id).and_then(|h| tree.node(h));
        n.is_some_and(|n| n.parent() == Some(ground) && is_water(n.fields()))
    };
    batch.ops.iter().any(|op| match op {
        Op::Place { parent, fields, .. } => *parent == Ref::Node(ground) && is_water(fields),
        Op::Set { node, field, .. }
        | Op::Rows { node, field, .. }
        | Op::RowsOut { node, field, .. } => {
            (*node == Ref::Node(ground) && *field == F_TILES) || water(node)
        }
        Op::Move { node, .. } | Op::Remove { node } => water(node),
        _ => false,
    })
}

/// The things on the open ground `ground` of `tree` that lie in a water by what their entries say, how each does and where
/// it is: no boat, and nothing in a slot.
fn lying(
    tree: &Tree,
    ground: Id,
    says: &mut dyn FnMut(&Tree, &NodeRef<'_>) -> Option<Lies>,
) -> BTreeMap<Id, (Lies, Vec3)> {
    let on = tree.handle(ground).and_then(|h| tree.children(h));
    let things = on.unwrap_or(&[]).iter().filter_map(|&c| tree.node(c));
    let lies = things.filter(|n| n.slot().is_none()).filter_map(|n| {
        let at = n.place()?.position;
        let lies = says(tree, &n).filter(|l| matches!(l, Lies::Under(_)))?;
        Some((n.id(), (lies.of(n.fields()), at)))
    });
    lies.collect()
}

/// `batch` with what lies in the waters it changes put where that rests then (the module's notes), and the things that are,
/// for the check of the ground under them ([`replica::edit::Checked::afloat`]). One that changes no water, and one that the
/// world's check refuses, is left as it is.
pub fn with_water(
    batch: &mut Edit,
    copy: &Replica,
    world: &World,
    (entries, ground): (&Json, Option<Id>),
) -> BTreeSet<Id> {
    let (tree, none) = (copy.tree(), BTreeSet::new());
    let Some(ground) = ground.filter(|g| changes_water(batch, tree, *g)) else {
        return none;
    };
    let here = defined_here(batch);
    let mut known: BTreeMap<String, Option<Lies>> = BTreeMap::new();
    let mut says = |tree: &Tree, n: &NodeRef<'_>| {
        let kind = n.kind().as_str();
        if let Some(entry) = entries.get(import_eden::entry_name(kind, n.fields())) {
            return Lies::read(entry);
        }
        let own = || match here.get(kind) {
            Some(d) => Lies::read(&d.entry),
            None => defined::entry_named(tree, kind).and_then(|e| Lies::read(&e)),
        };
        *known.entry(kind.to_owned()).or_insert_with(own)
    };
    let was = lying(tree, ground, &mut says);
    let places = |op: &Op| matches!(op, Op::Place { parent, fields, .. } if *parent == Ref::Node(ground) && !is_water(fields));
    if was.is_empty() && !batch.ops.iter().any(places) {
        return none;
    }
    // The batch as it would stand, on a copy.
    let Ok(planned) =
        edit::check(batch.clone(), copy, world).and_then(|c| sim::edit::plan(c, copy, None))
    else {
        return none;
    };
    let planned = planned.only_where();
    let mut preview = copy.frozen();
    let mut minter = Minter::new(sim::edit::PROVISIONAL);
    let Ok(done) = sim::edit::commit(&mut preview, &mut minter, &planned, &[], 0) else {
        return none;
    };
    let after = preview.tree();
    let (Ok(land), Ok(then)) = (waters_of(tree, ground), waters_of(after, ground)) else {
        return none;
    };
    let names: BTreeMap<Id, u64> = done.names.iter().map(|(name, id)| (*id, *name)).collect();
    let mut afloat = BTreeSet::new();
    for (id, (lies, at)) in lying(after, ground, &mut says) {
        let before = was.get(&id).map(|(_, p)| *p);
        if !rested(&land, &then, lies, before, at) {
            continue;
        }
        let y = Afloat::at(&then, lies, at).rests();
        if before.is_some() {
            afloat.insert(id);
        }
        if y == at.y {
            continue;
        }
        let of_it = |op: &&mut Op| match op {
            Op::Place { name, .. } => names.get(&id) == Some(name),
            Op::Move { node, .. } => *node == Ref::Node(id),
            _ => false,
        };
        if let Some(Op::Place { at, .. } | Op::Move { at, .. }) =
            batch.ops.iter_mut().rev().find(of_it)
        {
            at.position.y = y;
            continue;
        }
        let Some(p) = after
            .handle(id)
            .and_then(|h| after.node(h))
            .and_then(|n| n.place())
        else {
            continue;
        };
        batch.ops.push(Op::Move {
            node: Ref::Node(id),
            at: Spot {
                slot: None,
                position: Vec3::new(at.x, y, at.z),
                orientation: p.orientation,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
        });
    }
    afloat
}

/// Whether a thing that `lies` so, and is at `at` once the edit stands, is at rest and not where somebody hung or sank it:
/// by where it was `before`, when it is not put elsewhere on the plan; else by the ground and the water there, as they were
/// (`land`), which is what its height was given by, and as they are `then`.
fn rested(land: &Land, then: &Land, lies: Lies, before: Option<Vec3>, at: Vec3) -> bool {
    match before {
        Some(p) if (p.x, p.z) == (at.x, at.z) => Afloat::at(land, lies, p).at_rest(),
        _ => Afloat::at(land, lies, at).at_rest() || Afloat::at(then, lies, at).at_rest(),
    }
}
