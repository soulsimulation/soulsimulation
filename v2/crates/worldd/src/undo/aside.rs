//! An undo or a redo brings a thing back, or moves it back, to where another thing stands by now. Two things never stand
//! through each other: an edit that would have them do so is refused (`sim::edit::safety::overlap`). An undo cannot be
//! asked for somewhere else, and refused it would shut every older one, so the thing comes back beside its place: at the
//! nearest spot within [`REACH`] where nothing is in its way, that has under it what its place has and lies on the same
//! side of every wall ([`safety::spot_near`]).
//!
//! - **What was there first keeps its place.** Only a thing the undo itself puts somewhere is put elsewhere, with all that
//!   is in it. Two that it brings back together stand as they stood, and so does one with a neighbour that it stood
//!   through before the edit ([`Stood`]).
//! - **In a slot** it goes to the next of the slot's places that nothing is at, or, where the slot names none and has room
//!   for more, to a clear spot there.
//! - **What has no other place stays as it is** ([`Held`]), and is named with what is in its way: a thing in a slot with no
//!   more room, one joined to something that stays, one that stands in a doorway of what stays, one that goes with others
//!   on a line from there, one with no such spot so near, and one that the undo only gives another shape. The rest is
//!   taken back, what only makes sense with it aside, so the older edits are not shut.
//! - **Bounded.** The searches of one undo make [`safety::SEARCH_TESTS`] tests together at most and are [`MOST`] at most,
//!   and the undo is looked at whole again as [`LOOKS`] and [`ROUNDS`] say. What is not settled by then stays too.
//! - **Ground stays under what stands on it by now** (#10541): an undo that takes tiles off the open ground from under a
//!   thing ([`safety::from_under`]), or makes it higher or lower where something stands ([`terrain::undone`]), leaves the
//!   ground as it is, by the same rule as a shape that something else stands in.
//! - **A floor laid along a line stays on it** (#11070, `crate::decks`): where an undo would leave one off its thing's
//!   line, or off the ground or the water under it, the thing stays as it is, and so does what lies under it.
//! - Not here: a body in the way, which the guard judges for the spot found (`super::check`).

use super::{part_from, part_on, refused};
use crate::engine::Physical;
use replica::apply::Replica;
use replica::edit::{Refused, claims};
use replica::effects::{Body, Change, ChangeRec, Effect, Rest, read_id};
use replica::ids::Id;
use replica::pose::{Pose, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::Tree;
use sim::decks::F_LAID;
use sim::edit::safety::{self, SEARCH_TESTS, Search, Stood};
use sim::edit::terrain;
use sim::edit::undo::{Aside, Asides, Held};
use sim::ground::open::off_ground;
use sim::ground::scene::{
    F_OPEN_DOOR_LINK, F_PLACE_OF, F_SLOTS, same_spot, slot_has_places, slot_holders, slot_most,
    slot_spots,
};
use sim::structure::Structure;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// How far beside its place a thing may come back, µm.
pub const REACH: i64 = 3_000_000;

/// How many searches for a spot one undo makes, at most.
const MOST: usize = 16;

/// How often one undo is looked at whole, at most, and how many things that takes together: one of a few things as often
/// as [`ROUNDS`] says, one of thousands no more than two or three times.
const ROUNDS: usize = 16;
const LOOKS: usize = 16_000;

/// The world an undo is judged on.
pub struct World<'a> {
    pub copy: &'a Replica,
    /// Its open ground.
    pub ground: Id,
    pub entries: &'a Arc<Json>,
    /// The bodies on it, which the guard judges and nothing here gives way to.
    pub bodies: &'a [Id],
}

/// What an undo or a redo writes, and those of its things that go nowhere but where it puts them.
pub type Writes = (Vec<Effect>, BTreeSet<Id>);

/// What it writes once nothing is in its way any more: which things stand beside their places then, and which stay.
#[derive(Debug)]
pub struct Settled {
    pub effects: Vec<Effect>,
    pub asides: Asides,
    pub held: Held,
    /// Where it makes the open ground higher or lower, which no Soul may stand on then.
    pub land: Option<terrain::Guard>,
}

/// The change by which `e` puts `id` somewhere.
fn puts(e: &Effect, id: Id) -> Option<&ChangeRec> {
    let Body::Changes(cs) = &e.body else {
        return None;
    };
    cs.iter().find(|c| match &c.change {
        Change::Create { node, .. } | Change::Reparent { node, .. } => *node == id,
        _ => false,
    })
}

/// The pose that each thing `effects` put somewhere gets from them, and the things that they give another shape.
fn posed(effects: &[Effect]) -> (BTreeMap<Id, Pose>, BTreeSet<Id>) {
    let (mut poses, mut shaped) = (BTreeMap::new(), BTreeSet::new());
    for e in effects {
        let Body::Changes(cs) = &e.body else {
            continue;
        };
        for c in cs {
            match &c.change {
                Change::Create { node, pose, .. } | Change::Reparent { node, pose, .. } => {
                    poses.insert(*node, *pose);
                }
                Change::Set { node, field, .. } | Change::Rows { node, field, .. }
                    if sim::ground::shapes(*field) =>
                {
                    shaped.insert(*node);
                }
                _ => {}
            }
        }
    }
    (poses, shaped)
}

/// Has `effects` put `id` at `at` in what it is in; whether they put it somewhere at all.
fn put(effects: &mut [Effect], id: Id, at: Vec3) -> bool {
    for e in effects {
        let Body::Changes(cs) = &mut e.body else {
            continue;
        };
        for c in cs {
            if let Change::Create { node, pose, .. } | Change::Reparent { node, pose, .. } =
                &mut c.change
                && *node == id
            {
                pose.position = at;
                return true;
            }
        }
    }
    false
}

fn parent(tree: &Tree, id: Id) -> Option<Id> {
    tree.node(tree.handle(id)?)?.parent()
}

fn up(tree: &Tree, id: Id) -> impl Iterator<Item = Id> + '_ {
    std::iter::successors(Some(id), |i| parent(tree, *i))
}

/// Whether something in `top`, or itself, is joined to what is not, or stands in a doorway between others.
fn joined(tree: &Tree, structure: &Structure, top: Id) -> bool {
    let inside = |id: Id| up(tree, id).any(|i| i == top);
    let mut stack: Vec<_> = tree.handle(top).into_iter().collect();
    while let Some(h) = stack.pop() {
        stack.extend(tree.children(h).unwrap_or(&[]));
        let mut links = tree.links_of(h).unwrap_or(&[]).iter();
        if links.any(|e| structure.joint_link(tree, e.link) && !inside(e.other)) {
            return true;
        }
        let door = tree.node(h).and_then(|n| n.fields().get(&F_OPEN_DOOR_LINK));
        if let Some(link) = door {
            let link = read_id(link).ok().and_then(|id| tree.link(id));
            if !link.is_some_and(|(_, ends, ..)| ends.into_iter().all(inside)) {
                return true;
            }
        }
    }
    false
}

/// The topmost thing at or above `id` that `poses` put somewhere and that does not hold `other` too.
fn top(tree: &Tree, poses: &BTreeMap<Id, Pose>, id: Id, other: Id) -> Option<Id> {
    let both: BTreeSet<Id> = up(tree, other).collect();
    let own = up(tree, id).take_while(|i| !both.contains(i));
    own.filter(|i| poses.contains_key(i)).last()
}

/// How many things `poses` take along, themselves too.
fn taken_along(tree: &Tree, poses: &BTreeMap<Id, Pose>) -> usize {
    let mut stack: Vec<_> = poses.keys().filter_map(|id| tree.handle(*id)).collect();
    let mut all = BTreeSet::new();
    while let Some(h) = stack.pop() {
        if all.insert(h) {
            stack.extend(tree.children(h).unwrap_or(&[]));
        }
    }
    all.len()
}

/// A thing in whose way something is at its place.
#[derive(Clone)]
struct InWay {
    /// What it gives way to.
    by: Id,
    /// All that it would stand through there.
    through: BTreeSet<Id>,
}

/// What `found` has the undo give way for: each thing that it puts somewhere and that another is in the way of, and each
/// that it only gives another shape, with the other.
type Gives = (BTreeMap<Id, InWay>, BTreeMap<Id, Option<Id>>);

fn gives_way(
    tree: &Tree,
    (poses, shaped): (&BTreeMap<Id, Pose>, &BTreeSet<Id>),
    found: &[&safety::Overlap],
) -> Gives {
    let (mut ways, mut shapes): Gives = Default::default();
    let mut through: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
    for o in found {
        let two = [o.thing, o.other];
        let tops = [(0, 1), (1, 0)].map(|(k, o)| top(tree, poses, two[k], two[o]));
        for (k, other) in [(0, two[1]), (1, two[0])] {
            if let Some(id) = tops[k] {
                through.entry(id).or_default().insert(other);
                if tops[1 - k].is_none() {
                    let through = BTreeSet::new();
                    ways.entry(id).or_insert(InWay { by: other, through });
                }
            }
        }
        if tops == [None, None] {
            // One that the undo takes along without naming it is none of these: it gave it no other shape.
            let (id, other) = match shaped.contains(&two[0]) {
                true => (two[0], two[1]),
                false => (two[1], two[0]),
            };
            shapes.entry(id).or_insert(Some(other));
        }
    }
    for (id, way) in &mut ways {
        way.through = through.remove(id).unwrap_or_default();
    }
    (ways, shapes)
}

/// Where else `who` may stand, which is at `pose` on `tree`; none where it has no room. `tried` are the places of its slot
/// that it had already.
fn elsewhere(
    tree: &Tree,
    ground: Id,
    (who, pose, tried): (Id, &Pose, &[Vec3]),
    search: Search<'_>,
) -> Option<Vec3> {
    let near = || safety::spot_near(tree, ground, who, search);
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

/// Has `id` stand at `at` on `tree`, the world of `copy` with `effects`; whether it does.
fn stands(tree: &mut Tree, copy: &Replica, effects: &[Effect], id: Id, at: Vec3) -> bool {
    let of = effects.iter().find_map(|e| Some((e, puts(e, id)?)));
    let Some((e, rec)) = of else { return false };
    let (Change::Create { pose, .. } | Change::Reparent { pose, .. }) = &rec.change else {
        return false;
    };
    let pose = Pose {
        position: at,
        ..*pose
    };
    let change = Change::Reparent {
        node: id,
        from: pose.frame,
        pose,
    };
    let mut e = Effect {
        body: Body::Changes(vec![ChangeRec {
            change,
            rest: Rest::new(),
        }]),
        events: None,
        ..e.clone()
    };
    e.envelope.node = id;
    let part = part_from(copy.header(), tree.next(), vec![e]);
    part.is_ok_and(|part| tree.apply(copy.header(), &part).is_ok())
}

/// Whether an edit may stand `id` at `at`, where it stands on `after`: on the open ground, and in nobody's claim.
fn allowed(w: &World<'_>, after: &Tree, effects: &[Effect], (id, at): (Id, Vec3)) -> bool {
    let of = effects.iter().find_map(|e| {
        let changes = vec![puts(e, id)?.clone()];
        let body = Body::Changes(changes);
        let events = None;
        Some(Effect {
            body,
            events,
            ..e.clone()
        })
    });
    let Some(e) = of else { return false };
    let mut one = [e];
    put(&mut one, id, at);
    matches!(off_ground(w.copy.tree(), after, w.ground, &[id]), Ok(None))
        && claims::judge_effects(w.copy, &one).is_ok()
}

/// Has the open ground of `w` stay as it is, in `held`, where `effects` would take it from under what stands on it by now,
/// but for what `stood` there without it, or make it higher or lower under that. Where they do so elsewhere, that.
fn keeps_ground(
    w: &World<'_>,
    effects: &[Effect],
    stood: &Stood,
    held: &mut Held,
) -> Result<Option<terrain::Guard>, Refused> {
    let World {
        copy,
        ground,
        bodies,
        ..
    } = *w;
    if held.shapes.contains_key(&ground) || !posed(effects).1.contains(&ground) {
        return Ok(None);
    }
    let unchecked = |e: String| refused("edit.unsafe-check", e);
    let part = part_on(copy, effects.to_vec())?;
    let gone = safety::from_under(copy, ground, &part, (stood, bodies)).map_err(unchecked)?;
    let (land, by) = match gone {
        Some(_) => (None, gone),
        None => terrain::undone(copy, ground, &part, bodies).map_err(unchecked)?,
    };
    if by.is_none() {
        return Ok(land);
    }
    held.shapes.insert(ground, by);
    Ok(None)
}

/// Has the things laid along a line whose floors `effects` would leave off it, or off the ground under it, stay as they
/// are, in `held`, with all that would change where such a floor lies (#11070); whether it does.
fn keeps_decks(w: &World<'_>, effects: &[Effect], held: &mut Held) -> Result<bool, Refused> {
    let tree = w.copy.tree();
    if !tree.ever_held(F_LAID) {
        return Ok(false);
    }
    let mut after = tree.frozen();
    let part = part_on(w.copy, effects.to_vec())?;
    let applied = after.apply(w.copy.header(), &part);
    applied.map_err(|r| refused(r.name, r.detail))?;
    let off = crate::decks::left_off(tree, &after, w.ground, w.entries);
    let Some([by, _]) = off.first().copied() else {
        return Ok(false);
    };
    let (poses, shaped) = posed(effects);
    let water = |id: &Id| {
        let n = after.handle(*id).and_then(|h| after.node(h));
        n.is_some_and(|n| n.fields().contains_key(&F_PLACE_OF))
    };
    let under = |id: &Id| *id == w.ground || water(id) || off.iter().flatten().any(|o| o == id);
    let stays = |id: Id| (id, Some(by).filter(|by| *by != id));
    held.places
        .extend(poses.into_keys().filter(&under).map(stays));
    held.shapes
        .extend(shaped.into_iter().filter(&under).map(stays));
    Ok(true)
}

/// What an undo or a redo that would write `writes` on the world `w` writes so that nothing it puts back stands through
/// another thing on its open ground (the module's notes); `without` says what it writes with some left as they are.
/// Those that `stood` through each other are in nobody's way.
pub fn settle(
    w: &World<'_>,
    writes: Writes,
    stood: &Stood,
    without: impl Fn(&Held) -> Result<Writes, Refused>,
) -> Result<Settled, Refused> {
    let World { copy, ground, .. } = *w;
    let unchecked = |e: String| refused("edit.unsafe-check", e);
    let (mut effects, mut exact) = writes;
    let (mut asides, mut held) = (Asides::new(), Held::default());
    let decks = keeps_decks(w, &effects, &mut held)?;
    let mut land = keeps_ground(w, &effects, stood, &mut held)?;
    if decks || held.shapes.contains_key(&ground) {
        (effects, exact) = without(&held)?;
    }
    let tests = Cell::new(SEARCH_TESTS);
    // What was in the way of each at its place, and the spots it had since.
    let mut had: BTreeMap<Id, (InWay, Vec<Vec3>)> = BTreeMap::new();
    let (mut searches, mut looked) = (0, 0);
    let mut physical = None;
    for round in 1.. {
        let part = part_on(copy, effects.clone())?;
        let found = safety::overlaps_only(copy.tree(), copy.header(), ground, &part);
        let found = found.map_err(unchecked)?;
        if found.is_empty() {
            break;
        }
        let mut after = copy.tree().frozen();
        after
            .apply(copy.header(), &part)
            .map_err(|r| refused(r.name, r.detail))?;
        let structure: &Structure =
            physical.get_or_insert_with(|| Physical::current(w.entries, copy.tree()).structure);
        let new = |o: &&safety::Overlap| {
            !o.joined_in(structure) && !stood.again(&after, o.thing, o.other)
        };
        let found: Vec<_> = found.iter().filter(new).collect();
        let (poses, shaped) = posed(&effects);
        let (ways, shapes) = gives_way(&after, (&poses, &shaped), &found);
        if ways.is_empty() && shapes.is_empty() {
            break;
        }
        let things = taken_along(&after, &poses);
        looked += things;
        let last = round == ROUNDS || (round > 1 && looked + things > LOOKS);
        let left = (held.places.len(), held.shapes.len());
        if last {
            // Nothing is put anywhere any more, so nothing comes into another's way.
            let by = |id: &Id| (*id, ways.get(id).map(|way| way.by));
            held.places.extend(poses.keys().map(by));
            let by = |id: &Id| (*id, shapes.get(id).copied().flatten());
            held.shapes.extend(shaped.iter().map(by));
        }
        held.shapes.extend(shapes);
        for (id, way) in ways {
            let pose = poses[&id];
            let from = asides.get(&id).map_or(pose.position, |a| a.from);
            let (way, tried) = had.entry(id).or_insert((way, Vec::new()));
            let by = way.by;
            let mut spot = || {
                let fixed = last || exact.contains(&id) || joined(&after, structure, id);
                if fixed || searches == MOST {
                    return None;
                }
                searches += 1;
                // It is looked for from its place.
                tried.push(pose.position);
                if pose.position != from && !stands(&mut after, copy, &effects, id, from) {
                    return None;
                }
                let search = Search {
                    within: REACH,
                    by: &way.through,
                    tests: &tests,
                    clear_of: &[],
                };
                let at = elsewhere(&after, ground, (id, &pose, &tried[..]), search)?;
                let is_new = !tried.contains(&at) && stands(&mut after, copy, &effects, id, at);
                (is_new && allowed(w, &after, &effects, (id, at))).then_some(at)
            };
            match spot() {
                Some(at) => {
                    put(&mut effects, id, at);
                    asides.insert(id, Aside { from, at, by });
                }
                None => {
                    held.places.insert(id, Some(by));
                }
            }
        }
        if (held.places.len(), held.shapes.len()) != left {
            (effects, exact) = without(&held)?;
            // One that stays after all may stand on ground that would go.
            let stays = held.shapes.contains_key(&ground);
            land = keeps_ground(w, &effects, stood, &mut held)?;
            if held.shapes.contains_key(&ground) != stays {
                (effects, exact) = without(&held)?;
            }
            asides.retain(|id, a| put(&mut effects, *id, a.at));
        }
        if last {
            break;
        }
    }
    Ok(Settled {
        effects,
        asides,
        held,
        land,
    })
}

/// How far apart two spots are on the ground, m.
pub fn metres(a: Vec3, b: Vec3) -> f64 {
    let [x, z] = [a.x - b.x, a.z - b.z].map(|d| d as f64 / 1e6);
    x.hypot(z)
}
