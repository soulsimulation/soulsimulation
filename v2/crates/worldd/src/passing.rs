//! #11383: a door or a gate opens for whoever walks through it, and shuts behind the last one, in the world's own record.
//!
//! The walkers' map opens a shut door for a walker (`sim::links::Doors`). That was never written: the door read shut, and
//! the page drew the Soul going through a closed leaf. Here the world writes it, and the page draws what is written:
//!
//! - **It opens ahead of them.** A door on somebody's way is opened as that one comes so near that the leaf is drawn open
//!   (its looks table's `over_us`) before the body is where the leaf sweeps. Whoever is there sooner, having set out
//!   beside it, stands at the doorway's end until then ([`sim::links::Doors::ready`]).
//! - **It shuts behind the last one**: [`SHUT_AFTER`] after nobody is on the way to it any more, in it, or where its leaf
//!   sweeps or will sweep. One opened by an act or an edit stays open: only [`F_IN_PASSING`] marks a door for this, on the
//!   node, so a world that stops while one stands open shuts it after its next start.
//! - **Whose word it is.** The thing stands in a doorway of the walkers' map, and its entry has the field that opens it
//!   (`sim::links::opens_by`): no kind is named. What the entry lets nobody do just then (`needs` of the forms that set the
//!   field: held open) the world doesn't do either ([`lets`]), and a walker goes through as before this.
//! - **A locked one** (#11442, [`crate::locks`]) opens and shuts so too, and stays locked, for those alone who may walk
//!   through it: whoever may undo the lock, and everybody on the way out ([`sim::walk::town::Town::may_pass`]).
//! - **Whoever acts on it has the last word.** One that stands open in passing was opened by nobody: an act that asks for
//!   it shut (to open it, to knock, to lock it) is answered as on a shut one ([`as_asked`]), and one that asks for it open
//!   finds it so, for the world leaves it open until that act is done. What the act sets then stays: one opened stays open.
//! - **Nobody is held up by it.** While somebody else stands or sits where the leaf would sweep it stays shut (#8354), and
//!   after [`PATIENCE`] whoever walks goes through it as it is, and so does everybody behind, until the leaf is free.
//!
//! What it costs: one lookup for each body that walks, and a look at the bodies on its two floors for each door in use. A
//! door's entry is read once for as long as somebody is on the way to it, and while one is in use, the floor each thing
//! with a body in a place stands on once a tick ([`Bodies::of`]).

use crate::acts::entry_as_written;
use crate::edit_places::on_floor_with;
use crate::locks::Locking;
use crate::swing::{Swung, drawn_us, swung_by};
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect};
use replica::encode::Value;
use replica::ids::Id;
use replica::kinds::parts;
use replica::pose::{Pose, Quat, Vec3};
use replica::rules::json::Value as Json;
use replica::time::Micros;
use replica::tree::{NodeRef, Tree};
use sim::ground::Versions;
use sim::host::Runner;
use sim::links::{Building, F_IN_PASSING, opens_by};
use sim::walk::town::Town;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How long nobody is at a door before it shuts, µs.
pub const SHUT_AFTER: Micros = 700_000;
/// How long a walker waits at a door that does not open, beyond the time its leaf is drawn opening, µs.
pub const PATIENCE: Micros = 1_000_000;
/// How near the middle of a doorway's end somebody is in it, for a leaf whose entry says no way it turns, µm.
const IN_IT: i64 = 700_000;
/// More than any leaf and any body reach from the middle of a doorway's end, µm: nobody farther off is looked at.
const FAR: i64 = 8_000_000;

/// The doorways of the walkers' map with a door in them.
#[derive(Default)]
struct Doorways {
    versions: Option<Versions>,
    /// The door at the end of a walk's leg: the floor and the point (x and z) such a leg ends at.
    at: BTreeMap<(Id, i64, i64), Id>,
    by_link: BTreeMap<Id, Id>,
    /// Each door's ends: the floor and the middle, x and z.
    ends: BTreeMap<Id, Vec<(Id, [i64; 2])>>,
}

impl Doorways {
    fn of(town: &Town) -> Doorways {
        let mut out = Doorways {
            versions: Some(town.versions.clone()),
            ..Doorways::default()
        };
        // Each class of body has its own ends: a wider one's are cut narrower.
        let classes = town.class_maps().map(|(_, _, buildings)| buildings);
        let all = std::iter::once(town.buildings.as_slice()).chain(classes);
        for l in all.flatten().flat_map(|b: &Building| &b.links) {
            let Some(door) = l.door else { continue };
            out.by_link.insert(l.id, door);
            for e in l.ends.iter().flatten() {
                let m = e.middle();
                out.at.insert((e.floor, m.x, m.z), door);
                let ends = out.ends.entry(door).or_default();
                if !ends.contains(&(e.floor, [m.x, m.z])) {
                    ends.push((e.floor, [m.x, m.z]));
                }
            }
        }
        out
    }
}

/// The number and the name of the field of `n` that says whether it is open; none where `entry`, its own, has none.
pub(crate) fn opener(entry: &Json, n: &NodeRef<'_>) -> Option<(u64, String)> {
    let field = opens_by(n);
    let Json::Obj(state) = entry.get("state")? else {
        return None;
    };
    let numbered =
        |v: &Json| matches!(v.get("n"), Some(Json::Int(k)) if u64::try_from(*k) == Ok(field));
    Some((field, state.iter().find(|(_, v)| numbered(v))?.0.clone()))
}

/// What an act with these `needs` reads of `door` while it stands open in passing: the field that opens it, by its name,
/// and the value the act asks for. None for any other thing, and for an act that asks nothing of that field.
pub(crate) fn as_asked(
    tree: &Tree,
    entry: &Json,
    needs: &[Json],
    door: Id,
) -> Option<(String, Json)> {
    if !says(tree, door, F_IN_PASSING) {
        return None;
    }
    let (_, name) = opener(entry, &node(tree, door)?)?;
    let asks = needs.iter().find(|n| {
        n.get("need").and_then(Json::str) == Some("state")
            && n.get("link").is_none()
            && n.get("field").and_then(Json::str) == Some(name.as_str())
    })?;
    let is = asks.get("is").filter(|v| matches!(v, Json::Bool(_)))?;
    Some((name, is.clone()))
}

/// The bodies as the doors in use look at them.
struct Bodies<'a> {
    runner: &'a Runner,
    /// The floor under the thing each body in a place is on, the thing's own origin there, and its turn.
    things: BTreeMap<Id, (Id, Vec3, Quat)>,
}

impl<'a> Bodies<'a> {
    /// `town` says which deck a thing of the open ground stands on: it has the land read already.
    fn of(tree: &Tree, town: &mut Town, runner: &'a Runner) -> Bodies<'a> {
        let ground = Some(town.ground);
        let view = town.view();
        let deck = |thing| view.deck_under(tree, thing);
        let mut known = BTreeMap::new();
        let mut things = BTreeMap::new();
        let c = &runner.controller;
        for m in c.bodies().chain(c.resting()) {
            let Pose { frame, .. } = m.pose;
            if frame.slot.is_none() {
                continue;
            }
            let on = *known
                .entry(frame.node)
                .or_insert_with(|| on_floor_with(tree, ground, (frame.node, Vec3::ZERO), deck));
            things.extend(on.map(|on| (m.id, on)));
        }
        Bodies { runner, things }
    }
}

/// Whether an act that is going on will set a field of a door.
type Acted<'a> = &'a dyn Fn(Id, u64) -> bool;

/// A door's leaf while it is in use.
struct Leaf {
    /// Its entry, the world's or a creator's own.
    entry: Json,
    /// The number of its field that says whether it is open, and the field's name.
    field: u64,
    name: String,
    /// How long it is drawn turning, µs.
    over: Micros,
    /// What it sweeps, where its entry says how it turns.
    sweeps: Option<Swung>,
}

pub(crate) fn node(tree: &Tree, id: Id) -> Option<NodeRef<'_>> {
    tree.handle(id).and_then(|h| tree.node(h))
}

/// The rows of an entry's list `of`.
pub(crate) fn list(f: &Json, of: &str) -> Vec<Json> {
    f.get(of)
        .and_then(Json::arr)
        .map(<[_]>::to_vec)
        .unwrap_or_default()
}

/// The words an entry's row says for `of`.
pub(crate) fn word(v: &Json, of: &str) -> Option<String> {
    v.get(of).and_then(Json::str).map(str::to_owned)
}

impl Leaf {
    /// The leaf of `door`; none where its entry has no field that opens it.
    fn of(tree: &Tree, kinds: &Json, door: Id) -> Option<Leaf> {
        let n = node(tree, door)?;
        let entry = entry_as_written(kinds, tree, &n)?.into_owned();
        let (field, name) = opener(&entry, &n)?;
        let turned = |to: u64| move |k: u64| (k == field).then_some(Value::Uint(to));
        Some(Leaf {
            field,
            over: drawn_us(&entry, &name).unwrap_or(0).max(0),
            sweeps: swung_by(&entry, tree, door, &turned(0), &turned(1)),
            name,
            entry,
        })
    }

    /// How far from its hinge the leaf reaches, µm.
    fn reach(&self) -> i64 {
        let sweeps = self.sweeps.iter().flat_map(|s| &s.sweeps);
        let far = sweeps.map(|s| i64::try_from(s.reach()).unwrap_or(FAR));
        far.max().unwrap_or(IN_IT)
    }

    /// Whether somebody but those of `through` stands, sits or lies where the leaf sweeps, or will be there before it is
    /// drawn turned. `ends` are its doorway's.
    fn holds(
        &self,
        tree: &Tree,
        Bodies { runner, things }: &Bodies<'_>,
        ends: &[(Id, [i64; 2])],
        through: &BTreeSet<Id>,
    ) -> bool {
        let c = &runner.controller;
        // How far a point of a floor is from the doorway's nearest end there.
        let off = |(on, p): (Id, Vec3)| {
            let there = ends.iter().filter(|(f, _)| *f == on);
            there.map(|(_, e)| len([p.x - e[0], p.z - e[1]])).min()
        };
        let all = c.bodies().chain(c.resting());
        all.filter(|m| !through.contains(&m.id)).any(|m| {
            let held = m.pose.frame.slot.is_some();
            let place = if held {
                // Only where its thing is near is it looked up where on it the body is: that reads the thing's entry.
                let thing = things.get(&m.id);
                let thing = thing.filter(|t| off((t.0, t.1)).is_some_and(|d| d <= 2 * FAR));
                thing.and_then(|(on, at, turn)| {
                    let body = seat_of(tree, runner, m.pose)?;
                    Some((*on, at.plus(turn.rotate(body).ok()?).ok()?))
                })
            } else {
                Some((m.pose.frame.node, m.pose.position))
            };
            let Some((on, p)) = place else {
                return false;
            };
            let Some(near) = off((on, p)).filter(|d| *d <= FAR) else {
                return false;
            };
            let Some(s) = &self.sweeps else {
                return near <= IN_IT;
            };
            let build = c.build(m.id).unwrap_or(sim::slots::STANDARD_BUILD);
            let (radius, tall) = (build.size.radius_mm() * 1000, build.height_mm * 1000);
            // Where it is, half way through the turn and as it ends; one in a place stays there.
            let speed = if held { Vec3::ZERO } else { m.linear };
            [0i64, 1, 2].into_iter().any(|half| {
                let gone = |v: i64| v.saturating_mul(self.over) / 1_000_000 * half / 2;
                let there = Vec3::new(p.x + gone(speed.x), p.y, p.z + gone(speed.z));
                s.holds(tree, on, there, radius, tall)
            })
        })
    }
}

/// Where on its thing a body in a place sits or lies, in the thing's own axes: not at the place its pose names (#8844).
/// None on a thing that is away on its course.
fn seat_of(tree: &Tree, runner: &Runner, pose: Pose) -> Option<Vec3> {
    if sim::setdown::carried_away(tree, pose.frame, runner.now) {
        return None;
    }
    let points = runner.slot_points.as_deref();
    let given = |thing: Id, slot: u64| points.and_then(|f| f(tree, thing, slot));
    sim::setdown::body_on(tree, pose.frame, pose.position, &given, runner.now).ok()
}

/// How long the way from the origin to `[x, z]` is.
pub(crate) fn len([x, z]: [i64; 2]) -> i64 {
    let sq = |v: i64| i128::from(v) * i128::from(v);
    i64::try_from((sq(x) + sq(z)).isqrt()).unwrap_or(i64::MAX)
}

/// Whether the entry of `door`, whose leaf is `leaf`, lets anybody shut it or open it (`to`) as things stand: a form that
/// anyone may do does it, and nothing but the actor's own reach keeps it from being done now. An entry with no form that
/// sets the field says nothing against it. A `locked` one (#11541) the world shuts again behind whoever it was opened for,
/// whoever's the form that shuts it is, and also where none does: only what holds it open (a link, a state) counts.
fn lets(tree: &Tree, door: Id, leaf: &Leaf, to: bool, locked: bool) -> bool {
    let (entry, name) = (&leaf.entry, leaf.name.as_str());
    let Some(n) = node(tree, door) else {
        return false;
    };
    let sets = |f: &Json| {
        list(f, "effects").into_iter().find(|e| {
            word(e, "change").as_deref() == Some("set") && word(e, "field").as_deref() == Some(name)
        })
    };
    let forms: Vec<&Json> = match entry.get("forms") {
        Some(Json::Obj(forms)) => forms.iter().map(|(_, f)| f).collect(),
        _ => Vec::new(),
    };
    let ways: Vec<(&Json, Json)> = forms.iter().filter_map(|f| Some((*f, sets(f)?))).collect();
    let held = parts::held(entry, n.fields());
    let is = |need: &Json| -> Option<(String, String)> {
        let (field, is) = (word(need, "field")?, parts::words(need.get("is")?)?);
        Some((field, is))
    };
    // From the other way round: a knock leaves a shut door shut.
    let turns = |f: &Json| {
        let other = (name.to_owned(), (!to).to_string());
        list(f, "needs")
            .iter()
            .any(|need| is(need).as_ref() == Some(&other))
    };
    let may = |f: &Json| {
        (locked || word(f, "who").as_deref() == Some("anyone"))
            && list(f, "needs")
                .iter()
                .all(|need| match word(need, "need").as_deref() {
                    Some("within_reach") => true,
                    Some("state") => is(need).is_some_and(|(field, is)| {
                        // This field is about to be turned from there.
                        let now = held(&field).or_else(|| parts::default_words(entry, &field));
                        field == name || now == Some(is)
                    }),
                    Some("unlinked") => word(need, "link").is_some_and(|l| {
                        let ty = replica::audience::link_type(n.kind().as_str(), &l);
                        let marked = replica::who_may::owner_by_mark(tree, door, entry, &ty);
                        if let Some(owner) = marked {
                            return owner.is_empty();
                        }
                        tree.links_at(door)
                            .iter()
                            .all(|e| tree.ty(e).as_str() != ty)
                    }),
                    _ => false,
                })
    };
    let mut does = ways.iter().filter(|(f, set)| {
        set.get("to").and_then(parts::words) == Some(to.to_string()) && turns(f)
    });
    ways.is_empty() || does.clone().any(|(f, _)| may(f)) || locked && does.next().is_none()
}

/// The doors that open in passing, in a served world.
#[derive(Default)]
pub struct Passing {
    doorways: Doorways,
    pub(crate) locking: Locking,
    /// The leaves of the doors in use.
    leaves: BTreeMap<Id, Option<Leaf>>,
    /// Since when somebody stands at a door.
    waits: BTreeMap<Id, Micros>,
    /// The doors that somebody waited at for too long, their leaf held: one goes through as they are until the leaf is
    /// free.
    as_they_are: BTreeSet<Id>,
    /// Those that stand open in passing.
    open: BTreeMap<Id, Open>,
    /// Those of `open` that somebody has set since.
    taken: BTreeSet<Id>,
    /// From when each door on somebody's way at the last tick may be gone through: whoever came to its doorway's end
    /// there asks for it in the next.
    came: BTreeMap<Id, Micros>,
}

/// A door that stands open in passing.
#[derive(Clone, Copy)]
struct Open {
    /// When somebody was last at it.
    last: Micros,
    /// From when it is drawn open.
    from: Micros,
}

impl Passing {
    /// Notes the doors standing open in passing that the effects of a tick set by somebody's doing.
    pub(crate) fn committed(&mut self, effects: &[Effect]) {
        if self.open.is_empty() {
            return;
        }
        for e in effects {
            let Body::Changes(changes) = &e.body else {
                continue;
            };
            let sets = |c: &ChangeRec| match &c.change {
                Change::Set { node, field, .. } => Some((*node, *field)),
                _ => None,
            };
            let own = |door| {
                changes
                    .iter()
                    .filter_map(sets)
                    .any(|s| s == (door, F_IN_PASSING))
            };
            for (door, field) in changes.iter().filter_map(sets) {
                let leaf = self.leaves.get(&door).and_then(Option::as_ref);
                let opens = leaf.is_some_and(|l| l.field == field);
                if opens && self.open.contains_key(&door) && !own(door) {
                    self.taken.insert(door);
                }
            }
        }
    }

    /// After a tick that ends at `now`: what the world writes of its doors, and in `town` which of them somebody may go
    /// through from when. `drawn` are the leaves still drawn turning ([`crate::swing::Turning::drawn`]); `acted` says
    /// whether an act that is going on will set a field of a door.
    pub fn tick(
        &mut self,
        (tree, kinds, drawn): (&Tree, &Json, &[(Swung, Micros)]),
        town: &mut Town,
        runner: &Runner,
        acted: Acted<'_>,
        now: Micros,
    ) -> Vec<Effect> {
        let c = &runner.controller;
        if self.doorways.versions.as_ref() != Some(&town.versions) {
            self.doorways = Doorways::of(town);
            self.leaves.clear();
            // Those marked before: at a start, and one that an undo brings back.
            let opened = Open {
                last: now,
                from: now,
            };
            let ends = &self.doorways.ends;
            self.as_they_are.retain(|d| ends.contains_key(d));
            self.locking.doors(ends.keys());
            for door in ends.keys() {
                if says(tree, *door, F_IN_PASSING) {
                    self.open.entry(*door).or_insert(opened);
                }
            }
        }
        town.locks = Arc::clone(self.locking.now(tree, kinds));
        // The walkers' own map keeps its openings to itself: nothing reads them here.
        town.doors.stream.clear();
        let asked = std::mem::take(&mut town.doors.waiting);
        self.waits
            .retain(|d, _| asked.iter().any(|(door, _)| door == d));
        // Every door somebody is on the way to, and who is so near that it is to be open.
        let mut ahead: BTreeSet<Id> = BTreeSet::new();
        let mut wanted: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
        for (door, body) in asked {
            self.waits.entry(door).or_insert(now);
            wanted.entry(door).or_default().insert(body);
        }
        for m in c.bodies().filter(|m| m.linear != Vec3::ZERO) {
            let Some((on, _, Some([x, z]))) = town.next_corner_toward(m.id) else {
                continue;
            };
            let Some(&door) = self.doorways.at.get(&(on, x, z)) else {
                continue;
            };
            if on != m.pose.frame.node || c.carrying(m.id).is_some() {
                continue;
            }
            ahead.insert(door);
            let Some(leaf) = leaf(&mut self.leaves, (tree, kinds), door) else {
                continue;
            };
            let radius = c.build(m.id).map_or(0, |b| b.size.radius_mm() * 1000);
            let speed = len([m.linear.x, m.linear.z]).max(crate::bodies::WALK);
            let near = leaf.reach() + radius + speed.saturating_mul(leaf.over) / 1_000_000;
            let (mut from, mut left) = ([m.pose.position.x, m.pose.position.z], 0i64);
            // No way is shorter than the straight one.
            if len([x - from[0], z - from[1]]) > near {
                continue;
            }
            let Some((_, corners)) = town.corners_left(m.id) else {
                continue;
            };
            for to in corners {
                left = left.saturating_add(len([to[0] - from[0], to[1] - from[1]]));
                from = to;
            }
            // Whoever a lock keeps out opens nothing.
            if left <= near && town.may_pass(m, door) {
                wanted.entry(door).or_default().insert(m.id);
            }
        }
        let in_it: BTreeSet<Id> = c
            .crossers()
            .filter_map(|m| self.doorways.by_link.get(&c.carrying(m.id)?).copied())
            .collect();
        // Nobody is looked at while no door is in use.
        let bodies = match self.open.is_empty() && wanted.is_empty() {
            true => Bodies {
                runner,
                things: BTreeMap::new(),
            },
            false => Bodies::of(tree, town, runner),
        };
        let mut out = Vec::new();
        let used = |d: &Id| wanted.contains_key(d) || in_it.contains(d);
        let were: Vec<Id> = self.open.keys().copied().collect();
        self.shut((tree, kinds), &bodies, (&used, acted), now, &mut out);
        // Whoever comes to one that has just shut waits for its leaf again.
        for door in were.iter().filter(|d| !self.open.contains_key(d)) {
            self.came.remove(door);
        }
        let mut ready = BTreeMap::new();
        for (door, through) in &wanted {
            let who = (*door, through);
            let locked = town.locks.0.contains_key(door);
            let from = self.open_for((tree, kinds, drawn), &bodies, (who, locked), now, &mut out);
            if let Some(from) = from {
                self.as_they_are.remove(door);
                ready.insert(*door, from);
                continue;
            }
            // Its leaf is held: whoever has stood at it so long goes through it as it is, and so does everybody after.
            let leaf = self.leaves.get(door).and_then(Option::as_ref);
            let over = leaf.map_or(0, |l| l.over);
            let since = self.waits.get(door);
            if since.is_some_and(|s| now - s >= over + PATIENCE) {
                self.as_they_are.insert(*door);
            }
            if self.as_they_are.contains(door) {
                ready.insert(*door, now);
            }
        }
        // One that stands open is ready for whoever comes, and one that somebody was near at the last tick for whoever
        // stands at it now.
        for (door, open) in &self.open {
            ready.entry(*door).or_insert(open.from);
        }
        let mut came = std::mem::replace(&mut self.came, ready.clone());
        came.retain(|d, _| !ready.contains_key(d));
        ready.append(&mut came);
        town.doors.ready = Some(ready);
        self.leaves.retain(|d, _| {
            ahead.contains(d) || wanted.contains_key(d) || self.open.contains_key(d)
        });
        out
    }

    /// How many doors' entries are held.
    #[cfg(test)]
    pub(crate) fn held(&self) -> usize {
        self.leaves.len()
    }

    /// Shuts each door that stands open in passing and that nobody is at any more; one that somebody shut, or that is
    /// gone, is let go.
    fn shut(
        &mut self,
        (tree, kinds): (&Tree, &Json),
        bodies: &Bodies<'_>,
        (used, acted): (&dyn Fn(&Id) -> bool, Acted<'_>),
        now: Micros,
        out: &mut Vec<Effect>,
    ) {
        let nobody = BTreeSet::new();
        for (door, mut open) in std::mem::take(&mut self.open) {
            let leaf = leaf(&mut self.leaves, (tree, kinds), door);
            let Some(leaf) = leaf.filter(|_| says(tree, door, F_IN_PASSING)) else {
                continue;
            };
            // Shut by somebody, or opened: it is as they left it.
            if !says(tree, door, leaf.field) || self.taken.contains(&door) {
                out.extend(set(tree, door, &[(F_IN_PASSING, 0)], now));
                continue;
            }
            let ends = self.doorways.ends.get(&door).map_or(&[][..], Vec::as_slice);
            let stays = used(&door)
                || acted(door, leaf.field)
                || leaf.holds(tree, bodies, ends, &nobody)
                || !lets(tree, door, leaf, false, self.locking.holds(door));
            if stays {
                open.last = now;
            }
            if now - open.last < SHUT_AFTER {
                self.open.insert(door, open);
            } else {
                out.extend(set(tree, door, &[(leaf.field, 0), (F_IN_PASSING, 0)], now));
            }
        }
        self.taken.clear();
    }

    /// Opens `door` for those going `through` it: from when they may go, or none while it can't be opened yet.
    fn open_for(
        &mut self,
        (tree, kinds, drawn): (&Tree, &Json, &[(Swung, Micros)]),
        bodies: &Bodies<'_>,
        ((door, through), locked): ((Id, &BTreeSet<Id>), bool),
        now: Micros,
        out: &mut Vec<Effect>,
    ) -> Option<Micros> {
        let Some(leaf) = leaf(&mut self.leaves, (tree, kinds), door) else {
            return Some(now);
        };
        if says(tree, door, leaf.field) {
            let turning = drawn.iter().filter(|(s, _)| s.thing == door);
            let own = self.open.get(&door).map(|o| o.from);
            return turning
                .map(|(_, until)| *until)
                .chain(own)
                .max()
                .or(Some(now));
        }
        if !locked && !lets(tree, door, leaf, true, false) {
            return Some(now);
        }
        let ends = self.doorways.ends.get(&door).map_or(&[][..], Vec::as_slice);
        if leaf.holds(tree, bodies, ends, through) {
            return None;
        }
        out.extend(set(tree, door, &[(leaf.field, 1), (F_IN_PASSING, 1)], now));
        let from = now + leaf.over;
        self.open.insert(door, Open { last: now, from });
        Some(from)
    }
}

/// The leaf of `door`, read when it comes into use.
fn leaf<'a>(
    leaves: &'a mut BTreeMap<Id, Option<Leaf>>,
    (tree, kinds): (&Tree, &Json),
    door: Id,
) -> Option<&'a Leaf> {
    let read = || Leaf::of(tree, kinds, door);
    leaves.entry(door).or_insert_with(read).as_ref()
}

/// Whether `field` of `door` is 1.
pub(crate) fn says(tree: &Tree, door: Id, field: u64) -> bool {
    node(tree, door).is_some_and(|n| n.fields().get(&field) == Some(&Value::Uint(1)))
}

/// The world's own entry that sets `fields` of `door`.
fn set(tree: &Tree, door: Id, fields: &[(u64, u64)], now: Micros) -> Option<Effect> {
    let sets = fields.iter().map(|&(field, to)| Change::Set {
        node: door,
        field,
        to: Value::Uint(to),
        by: None,
    });
    crate::carrier::entry(tree, door, sets.collect(), now, Cause::World, Actor::World).ok()
}
