//! An undo or a redo brings a thing back, or moves it back, to where another thing stands by now. Two things never stand
//! through each other: an edit that would have them do so is refused (`sim::edit::safety::overlap`). An undo cannot be
//! asked for somewhere else, and refused it would shut every older one, so the thing comes back beside its place: at the
//! nearest spot within [`REACH`] where nothing is in its way, found by the search whose spot an edit's refusal names.
//!
//! - **What was there first keeps its place.** Only a thing the undo itself puts somewhere is put elsewhere, with all that
//!   is in it. Two that it brings back together stand as they stood.
//! - **What has to be exactly where it was is refused**, naming what is in its way: a thing in a slot, one joined to
//!   something that stays, one that goes with others on a line from there, and one with no clear spot so near. So is one
//!   that the undo only gives another shape. What a refusal says to do next leads on from there: to move away what is in
//!   the way would be the creator's newest edit, which their next undo takes back first.
//! - Not here: a body in the way, which the guard judges for the spot found (`super::check`).

use super::{part_on, refused};
use crate::engine::Physical;
use replica::apply::Replica;
use replica::edit::Refused;
use replica::effects::{Body, Change, Effect};
use replica::ids::Id;
use replica::pose::{Pose, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::Tree;
use replica::world_model::{Audience, show};
use sim::edit::safety::{self, OVERLAPS};
use sim::edit::undo::{Aside, Asides};
use sim::ground::scene::Terrain;
use sim::slots::hands::kind_words;
use sim::structure::Structure;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// How far beside its place a thing may come back, µm.
pub const REACH: i64 = 3_000_000;

/// What to do about a thing that can't go back.
const BY_HAND: &str = "bring it back by hand at another place";

/// How many times one undo puts a thing elsewhere, at most: each is judged on the world with those before it.
const MOST: usize = 16;

/// The pose that each thing `effects` put somewhere gets from them.
fn posed(effects: &mut [Effect]) -> BTreeMap<Id, &mut Pose> {
    let mut out = BTreeMap::new();
    for e in effects {
        let Body::Changes(cs) = &mut e.body else {
            continue;
        };
        for c in cs {
            if let Change::Create { node, pose, .. } | Change::Reparent { node, pose, .. } =
                &mut c.change
            {
                out.insert(*node, pose);
            }
        }
    }
    out
}

fn parent(tree: &Tree, id: Id) -> Option<Id> {
    tree.node(tree.handle(id)?)?.parent()
}

fn up(tree: &Tree, id: Id) -> impl Iterator<Item = Id> + '_ {
    std::iter::successors(Some(id), |i| parent(tree, *i))
}

/// Whether something in `top`, or itself, is joined to what is not.
fn joined(tree: &Tree, structure: &Structure, top: Id) -> bool {
    let mut stack: Vec<_> = tree.handle(top).into_iter().collect();
    while let Some(h) = stack.pop() {
        stack.extend(tree.children(h).unwrap_or(&[]));
        let mut links = tree.links_of(h).unwrap_or(&[]).iter();
        if links.any(|e| structure.joint_link(tree, e.link) && !up(tree, e.other).any(|i| i == top))
        {
            return true;
        }
    }
    false
}

/// `id` as a refusal names it: its kind too when everyone may see the thing.
fn the(tree: &Tree, id: Id) -> String {
    let n = tree.handle(id).and_then(|h| tree.node(h));
    let n = n.filter(|n| n.audience() == Audience::Everyone);
    let kind = n.map(|n| kind_words(n.kind().as_str()));
    match kind.filter(|k| !k.is_empty()) {
        Some(kind) => format!("the {kind} {}", show(id)),
        None => "something".to_owned(),
    }
}

/// What of `found` the undo has to give way to: a pair of which it puts one somewhere and finds the other there. The
/// topmost thing that it puts there, none when it only gave it another shape, and the other.
fn pair(tree: &Tree, posed: &BTreeMap<Id, &mut Pose>, two: [Id; 2]) -> Option<(Option<Id>, Id)> {
    let top = |id| up(tree, id).filter(|i| posed.contains_key(i)).last();
    match two.map(top) {
        [Some(_), Some(_)] => None,
        [Some(a), None] => Some((Some(a), two[1])),
        [None, Some(b)] => Some((Some(b), two[0])),
        [None, None] => Some((None, two[1])),
    }
}

/// `effects`, an undo's or a redo's on `copy`, with each thing they would stand through another on the open `ground` put
/// beside it (the module's notes), and which those are. Those of `exact` go nowhere else. `entries` are the world's.
pub fn beside(
    copy: &Replica,
    (ground, exact): (Id, &BTreeSet<Id>),
    entries: &Arc<Json>,
    mut effects: Vec<Effect>,
) -> Result<(Vec<Effect>, Asides), Refused> {
    let unchecked = |e: String| refused("edit.unsafe-check", e);
    let mut asides = Asides::new();
    let mut physical = None;
    for _ in 0..=MOST {
        let part = part_on(copy, effects.clone())?;
        let found = safety::overlaps(copy.tree(), copy.header(), ground, &part);
        let found = found.map_err(unchecked)?;
        if found.is_empty() {
            return Ok((effects, asides));
        }
        let structure: &Structure =
            physical.get_or_insert_with(|| Physical::current(entries, copy.tree()).structure);
        let mut after = copy.tree().frozen();
        after
            .apply(copy.header(), &part)
            .map_err(|r| refused(r.name, r.detail))?;
        let mut poses = posed(&mut effects);
        let mut found = found.iter().filter(|o| !o.joined_in(structure));
        let Some((who, by)) = found.find_map(|o| pair(&after, &poses, [o.thing, o.other])) else {
            return Ok((effects, asides));
        };
        let blocked = |who: Option<Id>, why: &str| {
            let next = if who.is_some() { BY_HAND } else { "change it by hand" };
            let who = who.map_or_else(|| "it".to_owned(), |id| the(&after, id));
            let by = the(&after, by);
            let said = format!("{who} can't go back: {by} stands there by now, {why}; next: {next}");
            Err(refused(OVERLAPS, said))
        };
        let Some((who, pose)) = who.and_then(|id| Some((id, poses.remove(&id)?))) else {
            return blocked(who, "and what changes is its shape, not its place");
        };
        if pose.frame.slot.is_some() || exact.contains(&who) || joined(&after, structure, who) {
            return blocked(Some(who), "and it fits nowhere else");
        }
        let from = asides.get(&who).map_or(pose.position, |a: &Aside| a.from);
        let at = safety::spot_near(&after, ground, who, REACH);
        let at = at.map(|at| match pose.frame.node == ground {
            true => settled(copy.tree(), ground, pose.position, at),
            false => at,
        });
        let far = |at: &Vec3| metres(from, *at) <= REACH as f64 / 1e6;
        let Some(at) = at.filter(far) else {
            let why = format!("and there is no clear spot within {} m", REACH / 1_000_000);
            return blocked(Some(who), &why);
        };
        pose.position = at;
        asides.insert(who, Aside { from, at, by });
        let part = part_on(copy, effects.clone())?;
        sim::edit::on_ground(copy, ground, &part)?;
    }
    Err(refused(
        OVERLAPS,
        format!("too much stands where it would go back; next: {BY_HAND}"),
    ))
}

/// How far apart two spots are on the ground, m.
pub fn metres(a: Vec3, b: Vec3) -> f64 {
    let [x, z] = [a.x - b.x, a.z - b.z].map(|d| d as f64 / 1e6);
    x.hypot(z)
}

/// `at` as high over the open ground there as `from` is over the ground at `from`.
fn settled(tree: &Tree, ground: Id, from: Vec3, at: Vec3) -> Vec3 {
    let land = Terrain::of(tree, ground).ok().flatten();
    let height = |p: Vec3| land.as_ref().and_then(|t| t.height_at(p.x, p.z));
    let up = height(at).zip(height(from)).map_or(0, |(a, f)| a - f);
    Vec3::new(at.x, at.y + up, at.z)
}
