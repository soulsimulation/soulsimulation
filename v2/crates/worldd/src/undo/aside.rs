//! An undo or a redo brings a thing back, or moves it back, to where another thing stands by now. Two things never stand
//! through each other: an edit that would have them do so is refused (`sim::edit::safety::overlap`). An undo cannot be
//! asked for somewhere else, and refused it would shut every older one, so the thing comes back beside its place: at the
//! nearest spot within [`REACH`] where nothing is in its way and that has under it what its place has, found by the search
//! whose spot an edit's refusal names.
//!
//! - **What was there first keeps its place.** Only a thing the undo itself puts somewhere is put elsewhere, with all that
//!   is in it. Two that it brings back together stand as they stood, and so does one with a neighbour that it stood
//!   through before the edit ([`Stood`]).
//! - **In a slot** it goes to the next of the slot's places that nothing is at, or, where the slot names none and has room
//!   for more, to a clear spot there.
//! - **What has to be exactly where it was is refused**, naming what is in its way: a thing in a slot with no more room,
//!   one joined to something that stays, one that goes with others on a line from there, and one with no such spot so
//!   near. So is one that the undo only gives another shape. What a refusal says to do next leads on from there: to move
//!   away what is in the way would be the creator's newest edit, which their next undo takes back first.
//! - Not here: a body in the way, which the guard judges for the spot found (`super::check`), and water, which a thing
//!   beside it may come to stand in, as an edit may put it.

use super::said::{Hidden, the};
use super::{part_on, refused};
use crate::engine::Physical;
use replica::apply::Replica;
use replica::edit::Refused;
use replica::effects::{Body, Change, Effect};
use replica::ids::Id;
use replica::pose::{Pose, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::Tree;
use sim::edit::safety::{self, OVERLAPS, Stood};
use sim::edit::undo::{Aside, Asides};
use sim::ground::scene::{
    F_SLOTS, same_spot, slot_has_places, slot_holders, slot_most, slot_spots,
};
use sim::structure::Structure;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// How far beside its place a thing may come back, µm.
pub const REACH: i64 = 3_000_000;

/// How many times one undo puts a thing elsewhere, at most: each is judged on the world with those before it.
const MOST: usize = 16;

const NOWHERE: &str = "and it fits nowhere else";
/// What a refusal says to do next.
const BY_HAND: &str = "bring it back by hand at another place";

/// The world an undo is judged on.
pub struct World<'a> {
    pub copy: &'a Replica,
    /// Its open ground.
    pub ground: Id,
    pub entries: &'a Arc<Json>,
    /// What a refusal does not name.
    pub hidden: Hidden<'a>,
}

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

/// Where else `who` may stand, which is at `pose` on `tree` and had stood at each of `tried`; none where it has no room.
fn elsewhere(tree: &Tree, ground: Id, who: Id, pose: &Pose, tried: &[Vec3]) -> Option<Vec3> {
    let near = || safety::spot_near(tree, ground, who, REACH);
    let Some(n) = pose.frame.slot else {
        return near();
    };
    let h = tree.handle(pose.frame.node)?;
    let slots = tree.node(h)?.fields().get(&F_SLOTS)?.clone();
    let held = slot_holders(tree, h, n);
    let most = slot_most(&slots, n)?;
    if most < 2 || held.len() as u64 > most {
        return None;
    }
    if !slot_has_places(&slots, n) {
        return near();
    }
    let taken = |at: &Vec3| held.iter().chain(tried).any(|t| same_spot(*t, *at));
    let (places, _) = slot_spots(&slots, n)?;
    places.into_iter().find(|at| !taken(at))
}

/// `effects`, an undo's or a redo's on the world `w`, with each thing they would stand through another on its open ground
/// put beside it (the module's notes), and which those are. Those of `exact` go nowhere else, and those that `stood`
/// through each other are in nobody's way.
pub fn beside(
    w: &World<'_>,
    (exact, stood): (&BTreeSet<Id>, &Stood),
    mut effects: Vec<Effect>,
) -> Result<(Vec<Effect>, Asides), Refused> {
    let World { copy, ground, .. } = *w;
    let unchecked = |e: String| refused("edit.unsafe-check", e);
    let mut asides = Asides::new();
    let mut tried: BTreeMap<Id, Vec<Vec3>> = BTreeMap::new();
    let mut physical = None;
    for _ in 0..=MOST {
        let part = part_on(copy, effects.clone())?;
        let found = safety::overlaps(copy.tree(), copy.header(), ground, &part);
        let found = found.map_err(unchecked)?;
        if found.is_empty() {
            return Ok((effects, asides));
        }
        let structure: &Structure =
            physical.get_or_insert_with(|| Physical::current(w.entries, copy.tree()).structure);
        let mut after = copy.tree().frozen();
        after
            .apply(copy.header(), &part)
            .map_err(|r| refused(r.name, r.detail))?;
        let mut poses = posed(&mut effects);
        let new = |o: &&safety::Overlap| {
            !o.joined_in(structure) && !stood.again(&after, o.thing, o.other)
        };
        let mut found = found.iter().filter(new);
        let Some((who, by)) = found.find_map(|o| pair(&after, &poses, [o.thing, o.other])) else {
            return Ok((effects, asides));
        };
        let name = |id| match (w.hidden)(&after, id) {
            true => "something".to_owned(),
            false => the(&after, id, None),
        };
        let blocked = |who: Option<Id>, why: &str| {
            let next = match who {
                Some(_) => BY_HAND,
                None => "change it by hand",
            };
            let (who, by) = (who.map_or_else(|| "it".to_owned(), name), name(by));
            let said =
                format!("{who} can't go back: {by} stands there by now, {why}; next: {next}");
            Err(refused(OVERLAPS, said))
        };
        let Some((who, pose)) = who.and_then(|id| Some((id, poses.remove(&id)?))) else {
            return blocked(who, "and what changes is its shape, not its place");
        };
        if exact.contains(&who) || joined(&after, structure, who) {
            return blocked(Some(who), NOWHERE);
        }
        let from = asides.get(&who).map_or(pose.position, |a: &Aside| a.from);
        let tried = tried.entry(who).or_default();
        tried.push(pose.position);
        let at = elsewhere(&after, ground, who, pose, tried);
        let in_slot = pose.frame.slot.is_some();
        let far = |at: &Vec3| in_slot || metres(from, *at) <= REACH as f64 / 1e6;
        let Some(at) = at.filter(far) else {
            let why = format!("and there is no clear spot within {} m", REACH / 1_000_000);
            return blocked(Some(who), if in_slot { NOWHERE } else { &why });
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
