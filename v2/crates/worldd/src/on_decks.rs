//! What a creator puts on a deck is the deck's (#11484), whichever parent the edit names.
//!
//! A deck, a bridge's, a pier's, a stage's, is a floor of its own ([`sim::ground::stands`]). Who puts a stall on it names
//! the ground, as for any other, and the height of the deck. The ground's walk map knows nothing of a stall over it, and
//! the deck's only of what is the deck's, so bodies walked through it. So a new thing whose foot is on a deck that stands
//! already is placed into that deck's floor, where it is and turned as it is.
//!
//! Left as the edit says it: what has a floor of its own, what is laid along a line or over an area, what goes somewhere,
//! what goes into a slot, and a thing on a deck that this very edit lays, moves or changes. What stands in a world
//! already is not touched.

use replica::edit::{Edit, Op, Ref, Spot};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::defined;
use replica::pose::Support;
use replica::rules::json::Value as Json;
use replica::schedule::{F_COURSE, F_STEER, calls::F_CALLS};
use replica::tree::{Handle, Tree};
use replica::world_model::plain;
use sim::ground::scene::{F_LINE, F_OUTLINE, F_PLACE_OF, FLOOR};
use sim::ground::stands::{deck_at, floors_of};
use std::collections::{BTreeMap, BTreeSet};

/// Fields of what is no thing standing at its node, or does not stay there.
const APART: [u64; 6] = [F_LINE, F_OUTLINE, F_PLACE_OF, F_COURSE, F_STEER, F_CALLS];

/// `batch` with each new thing the open ground `ground` was to hold, and that stands on a deck of `tree`, in that deck.
pub fn with_things_on_decks(batch: &mut Edit, entries: &Json, tree: &Tree, ground: Id) {
    let Some(g) = tree.handle(ground) else { return };
    let mut touched = BTreeSet::new();
    let mut floored = BTreeSet::new();
    for op in &batch.ops {
        match op {
            Op::Place { parent, kind, .. } => match parent {
                Ref::New(name) if plain(kind.as_str()) == FLOOR => {
                    floored.insert(*name);
                }
                Ref::Node(id) if plain(kind.as_str()) == FLOOR => {
                    touched.insert(*id);
                }
                _ => {}
            },
            Op::Move { node, .. }
            | Op::Remove { node }
            | Op::Set { node, .. }
            | Op::Rows { node, .. }
            | Op::RowsOut { node, .. } => {
                if let Ref::Node(id) = node {
                    touched.insert(*id);
                }
            }
            Op::Doorway { .. } | Op::Link { .. } => {}
        }
    }
    let left = |h: Handle| {
        let is = |h: Handle| tree.node(h).is_some_and(|n| touched.contains(&n.id()));
        !is(h) && !tree.children(h).unwrap_or(&[]).iter().any(|c| is(*c))
    };
    for op in &mut batch.ops {
        let Op::Place {
            name,
            kind,
            parent,
            at,
            fields,
            ..
        } = op
        else {
            continue;
        };
        let stands = *parent == Ref::Node(ground)
            && at.slot.is_none()
            && !floored.contains(name)
            && !defined::is_definition(kind.as_str())
            && !APART.iter().any(|f| fields.contains_key(f))
            && stays(entries, tree, kind.as_str(), fields);
        if !stands {
            continue;
        }
        let floors = floors_of(tree, g).filter(|(c, _)| left(*c));
        let Some(deck) = deck_at(tree, g, at.position, floors) else {
            continue;
        };
        let Some((position, orientation)) = deck.carry(at.position, at.orientation) else {
            continue;
        };
        let support = match at.support {
            Support::Surface { surface, height } if surface == ground => Support::Surface {
                surface: deck.floor,
                height,
            },
            other => other,
        };
        *parent = Ref::Node(deck.floor);
        *at = Spot {
            slot: None,
            position,
            orientation,
            support,
        };
    }
}

/// Whether a thing of `kind` with `fields` stays where it is put: neither of what walks about by itself nor of what is
/// driven.
fn stays(entries: &Json, tree: &Tree, kind: &str, fields: &BTreeMap<u64, Value>) -> bool {
    let moves = ["roams", "ride", "vehicle"];
    let stays = |entry: &Json| moves.iter().all(|w| entry.get(w).is_none());
    match entries.get(import_eden::entry_name(kind, fields)) {
        Some(entry) => stays(entry),
        None => defined::defined_named(tree, kind).is_some_and(|d| stays(&d.entry)),
    }
}
