//! What an edit puts down or moves to where nobody can come to it (#11484): a seat, a stall, a board nobody gets to or
//! finds a place to stand by. The edit goes through as it would; its answer says so, and so does a check's. What was
//! there and was open before is [`crate::shuts`]' to say.
//!
//! - **Judged as a start does.** By the points its forms walk to and by its places ([`crate::no_reach`],
//!   [`crate::places`]), on the ground the edit leaves.
//! - **Of no use at all.** One that some form reaches, or some place of which can be taken, is not named: a board with its
//!   back to a wall is as it should be. Nor is one that bodies do not come to: a post, a tile.
//! - **Not said twice.** A thing put into another of the same edit is that one's, and what is boarded from the water is
//!   said where it lies ([`crate::edit_places::nobody_boards`]).
//! - No kind is named here.

use std::collections::BTreeSet;

use replica::effects::{Body, Change, Part};
use replica::ids::Id;
use replica::rules::json::Value as Json;
use replica::tree::Tree;
use sim::walk::town::Town;

use crate::edit_places::{Decks, kind_in_words, metres, places_of};
use crate::shuts::{Filed, Points, still};

/// What a receipt or a check names beside its words.
pub const NO_WAY_THERE: &str = "souls:no-way-there";
/// The most that the words name; the rest is counted.
const NAMED: usize = 3;

/// What `part` puts down or moves, but for what it puts into one of these.
pub fn put_by(part: &Part, tree: &Tree) -> Vec<Id> {
    let changes = part.effects.iter().flat_map(|e| match &e.body {
        Body::Changes(changes) => changes.as_slice(),
        _ => &[],
    });
    let put = changes.filter_map(|c| match &c.change {
        Change::Create { node, .. } | Change::Reparent { node, .. } => Some(*node),
        _ => None,
    });
    let put: BTreeSet<Id> = put.collect();
    let within = |id: &Id| {
        let n = tree.handle(*id).and_then(|h| tree.node(h));
        n.and_then(|n| n.parent()).is_some_and(|p| put.contains(&p))
    };
    put.iter().filter(|id| !within(id)).copied().collect()
}

/// Those of `put` that nobody can come to on `after`, the ground the edit leaves, with the world's entry as a start on it
/// takes it.
pub fn of(after: &mut Town, put: &[Id], entries: &Json, points: &mut Points) -> Vec<Id> {
    points.defined_in(&after.tree);
    let (tree, ground) = (after.tree.frozen(), after.ground);
    let mut filed = Filed::default();
    let mut out = Vec::new();
    let decks = Decks::of(&tree, Some(ground));
    for &thing in put {
        let Some(n) = still(&tree, thing) else {
            continue;
        };
        let used = points.of_thing(n.kind().as_str(), n.fields());
        let places = places_of(&decks, thing, entries);
        if used.is_empty() && places.is_empty() || places.iter().any(|(_, reach)| *reach > 0) {
            continue;
        }
        let walked = {
            let view = after.view();
            let open = |at| crate::no_reach::why(&view, thing, at).is_none();
            used.into_iter().any(open)
        };
        let taken = |(place, reach)| filed.reached(after, place, reach);
        if !walked && !places.into_iter().any(taken) {
            out.push(thing);
        }
    }
    out
}

/// `none` in words for whoever asked for the edit or for its check, and the name they go by ([`NO_WAY_THERE`]). A thing by
/// its kind and where the edit put it, in the measures of what holds it: its id is minted as the edit is written. None
/// for none.
pub fn said(none: &[Id], after: &Town) -> Option<(&'static str, String)> {
    let tree = &after.tree;
    let mut words = Vec::new();
    for id in none.iter().take(NAMED) {
        let n = tree.node(tree.handle(*id)?)?;
        let kind = kind_in_words(n.kind().as_str());
        let at = n.place().map(|p| p.position);
        let at = at.map(|p| format!(" at ({}, {}) m", metres(p.x), metres(p.z)));
        words.push(format!("the {kind}{}", at.unwrap_or_default()));
    }
    if none.len() > NAMED {
        words.push(format!("{} more", none.len() - NAMED));
    }
    let last = words.pop()?;
    let words = match words.is_empty() {
        true => last,
        false => format!("{} and {last}", words.join(", ")),
    };
    let over = sim::ground::stands::top_over(tree, after.ground, *none.first()?);
    let next = match over {
        Some(top) => format!("a floor lies over it at {} m: put it there", metres(top)),
        None => "put it where one can walk to it and stand by it".to_owned(),
    };
    let words = format!("nobody can come to {words}; next: {next}");
    Some((NO_WAY_THERE, replica::intents::answer_detail(&words)?))
}
