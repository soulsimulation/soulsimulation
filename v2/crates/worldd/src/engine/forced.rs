//! A joined build never stands still: a step that gets nowhere for a minute is done by the world.
//!
//! One rule, for a build that goes up and for one that is taken down, asked after each pass over the joined builds
//! ([`Engine::finishes_step`]), whatever holds the step up and whoever is in it:
//!
//! - **When.** Nothing of the build has got done for [`LONG`]: no part in its place or out of it, and none lifted, carried
//!   on or set down. To and fro over the same ground is not that, and past [`MOST`] since the last part came in or went out
//!   nothing else counts either.
//! - **What.** The step the build is at. Going up, the place its crew works on, or else the first one that waits for
//!   nothing, takes the part its crew holds or the nearest loose one that it admits. Going down, the part in its crew's
//!   hands, or else one that nothing rests on, comes to lie on free ground beside the build. What lies on a moved part comes
//!   down with it. A part that would not stay by itself is moved together with those that hold it ([`Structure::check`]
//!   judges the whole of it, as it judges every seating), so nothing hangs afterwards.
//! - **How.** One commit, as any other take or seating ([`crate::assembly::Step::Forced`]): the same transfers, joints and
//!   origins, through the walkers' maps. No body holds it up for long. Who would be shut in by a part, or stands where it
//!   goes, goes clear of it first, as on a walk of its own: who sits gets up, who is at an act ends it. Whoever can't
//!   walk, or is still in there after [`SHUTS`], is carried out over what lies between as the part goes in ([`Shut`]), so
//!   the step is done and nobody is inside.
//!   Who stands on a part that is to be moved is carried down beside the build first ([`crate::bodies::Bodies::carries_off`]),
//!   and the step is done once they are off it.
//! - **Then** the crews that had a hand in it hold nothing and have nothing to do, and their members leave them as after any
//!   finished step. The record says for each part that the world did it ([`DONE`]).
//!
//! A refusal is said and the next candidate tried a second later. With no part to be had nothing is done, and the time
//! counts anew: the build's own words say what it waits for.
//!
//! [`Structure::check`]: sim::structure::Structure::check
use super::quiet::{At, How};
use super::*;
use crate::assembly::{Ready, Step, default_joins, in_slot};
use replica::effects::{Body, Change, ChangeRec, Rest, TransferRec};
use replica::pose::{Frame, Pose, Quat, Support};
use replica::world_model::{Audience, End};
use sim::activity::carry::{
    F_GOAL, F_LEFT_IN_AIR, F_LOAD, Quad, RESTS_ON, SLOT, origin, origin_laid, origin_taken,
    overlap, resting_outline,
};
use sim::ground::scene::{Terrain, slot_points, xform_to};
use sim::slots::hands::{Entry, Log};

/// How long a build gets nothing done before the world does its step, µs of world time.
const LONG: Micros = 60_000_000;
/// The same since the last part came in or went out, whatever else is done meanwhile.
const MOST: Micros = 240_000_000;
/// After a refusal, how long until the next try, µs.
const AGAIN: Micros = 1_000_000;
/// The same when nothing could be put together, µs.
const LATER: Micros = 5_000_000;
/// How long an answer is waited for that is neither in the checker's line nor with its thread, µs.
const LOST: Micros = 20_000_000;
/// How long a part waits for those it would shut in, who walk clear of it first, µs; and as long again for one who can't
/// be carried just then, on its way across a link or getting up.
const SHUTS: Micros = 20_000_000;
/// How far apart the rings of places are that a part may come to lie at, µm, and how many there are.
const RING: i64 = 600_000;
const RINGS: i64 = 60;
/// How many places each ring has.
const ROUND: i64 = 24;
/// How much room is kept about a part that lies, µm.
const ROOM: i64 = 400_000;
/// How near the top of a thing another's underside is for it to lie on it, µm.
const LIES_ON: i64 = 60_000;
/// The word in the record for a part that the world moved, and why.
pub(crate) const DONE: &str = "souls:step-finished";
const WHY: &str = "souls:nothing-done";

/// A step sent to be written.
struct Going {
    since: Micros,
    /// Each part it moves, and where it was.
    parts: Vec<(Id, Frame)>,
    /// The places it fills.
    fills: Vec<u64>,
    /// The crews that are free once it is written.
    crews: Vec<Id>,
    plan: Id,
    ground: Id,
}

/// Which step it is: the parts it moves and the places it fills.
type Moves = (Vec<Id>, Vec<u64>);

/// How a build gets on.
pub(in crate::engine) struct Pace {
    /// How many of its places are filled, and since when.
    filled: usize,
    changed: Micros,
    /// Since when nothing at all got done, and what it was seen at.
    still: Micros,
    been: BTreeSet<At>,
    going: Option<Going>,
    /// How many tries in a row were refused, and when the next is.
    tries: usize,
    next: Micros,
    /// The step that would shut somebody in and since when, and whether the last try waits for them. Forgotten once the
    /// build goes on by itself: who is in there at the next try is led out from the beginning.
    shuts: Option<(Moves, Micros)>,
    goes: bool,
}

/// How a step waits for those it would shut in ([`Engine::waits_for_shut`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shut {
    /// They walk out.
    Walk,
    /// They are carried out as it is done: it waits only for one who can't be.
    Carry,
    Never,
}

impl Pace {
    fn new(filled: usize, now: Micros) -> Pace {
        Pace {
            filled,
            changed: now,
            still: now,
            been: BTreeSet::new(),
            going: None,
            tries: 0,
            next: now,
            shuts: None,
            goes: false,
        }
    }

    /// Whether the build, with `filled` places filled and seen `at` that, has stood still for too long.
    fn stands_still(&mut self, filled: usize, at: &[At], now: Micros) -> bool {
        if filled != self.filled {
            let going = self.going.take();
            *self = Pace {
                going,
                ..Pace::new(filled, now)
            };
        }
        // A part that is only named is in nobody's hands, and who walks to it has done nothing with it yet.
        let named = |a: &At| matches!(a, At::Part(_, How::Named, _));
        if at.iter().any(|a| matches!(a, At::Part(..)) && !named(a)) {
            for a in at {
                if self.been.insert(*a) {
                    self.still = now;
                }
            }
        }
        let due = now - self.still >= LONG || now - self.changed >= MOST;
        if !due {
            self.shuts = None;
        }
        due
    }

    /// Whether a step may be sent now.
    fn asks(&self, now: Micros) -> bool {
        now >= self.next && self.going.as_ref().is_none_or(|g| now > g.since + LOST)
    }
}

/// One step as it is put together, on a copy of the world.
struct Draft {
    tree: Tree,
    log: Log,
    now: Micros,
    audience: Audience,
    plan: Id,
    ground: Id,
    parts: Vec<(Id, Frame)>,
    fills: Vec<u64>,
    /// The parts whose turn has begun: what lies on one another in a ring is moved once.
    begun: BTreeSet<Id>,
    /// Where those it lays down lie.
    lain: Vec<Quad>,
    /// The ground, read once if a part is laid on it.
    fixed: Option<Fixed>,
}

impl Draft {
    fn write(&mut self, entries: Vec<Entry>) -> R<()> {
        self.log.write(&mut self.tree, self.now, entries)
    }

    fn set(&mut self, node: Id, sets: Vec<(u64, Value)>) -> R<()> {
        let sets = sets.into_iter().map(|(field, to)| Change::Set {
            node,
            field,
            to,
            by: None,
        });
        let entry = (node, self.audience, changes(sets.collect()));
        self.write(vec![entry])
    }

    fn effects(&self) -> Vec<Effect> {
        self.log.parts.iter().flatten().cloned().collect()
    }
}

fn changes(all: Vec<Change>) -> Body {
    let rec = |change| ChangeRec {
        change,
        rest: Rest::new(),
    };
    Body::Changes(all.into_iter().map(rec).collect())
}

fn unread(e: String) -> Refusal {
    refusal("part-pose", e)
}

/// Where `id` is: its parent and slot.
fn frame_of(tree: &Tree, id: Id) -> Option<Frame> {
    let n = tree.node(tree.handle(id)?)?;
    Some(Frame {
        node: n.parent()?,
        slot: n.slot(),
    })
}

/// Which places of `plan` are filled, by what.
fn filled(tree: &Tree, plan: Id) -> BTreeMap<u64, Id> {
    let kids = tree.handle(plan).and_then(|h| tree.children(h));
    let kids = kids.unwrap_or(&[]).iter().filter_map(|h| tree.node(*h));
    kids.filter_map(|n| Some((n.slot()?, n.id()))).collect()
}

impl Engine {
    /// Does the step `build` of `plan` is at when it has stood still for too long, seen `at` that by now.
    pub(super) fn finishes_step(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (build, plan): (Id, Id),
        members: &[Member],
        at: &[At],
        now: Micros,
    ) {
        if self.no_minute {
            return;
        }
        let full = filled(tree, plan).len();
        let pace = self.forcing.entry(build);
        let pace = pace.or_insert_with(|| Pace::new(full, now));
        if !pace.stands_still(full, at, now) || !pace.asks(now) {
            return;
        }
        let tries = pace.tries;
        let step = self.step_of(tree, b, (build, plan), members, tries, now);
        let Some(pace) = self.forcing.get_mut(&build) else {
            return;
        };
        match step {
            Ok(Some((effects, going))) => {
                pace.going = Some(going);
                self.carry_ready.push(Ready {
                    by: None,
                    activity: build,
                    step: Step::Forced,
                    effects,
                    holders: b.runner.controller.ids().collect(),
                });
            }
            // Finished, or no part is to be had: it stands still from when one is.
            Ok(None) => *pace = Pace::new(full, now),
            Err(r) => {
                let goes = !self.carried_off.is_empty();
                pace.tries += 1;
                pace.next = now + if goes { AGAIN } else { LATER };
                eprintln!("worldd: the step of {} is not done yet: {r}", show(build));
            }
        }
    }

    /// The step `build` is at, as one commit; none when it has none, or no part for it.
    fn step_of(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (build, plan): (Id, Id),
        members: &[Member],
        tries: usize,
        now: Micros,
    ) -> R<Option<(Vec<Effect>, Going)>> {
        let ground = frame_of(tree, plan).ok_or_else(|| refusal("part-missing", show(plan)))?;
        let at = (plan, ground.node);
        let crews: Vec<Id> = (self.activities.ids().into_iter())
            .filter(|a| member_parent(tree, *a) == Some(build))
            .collect();
        let working: Vec<Id> = (crews.iter().copied())
            .filter(|a| self.has_work(tree, *a))
            .collect();
        let node = tree.handle(build).and_then(|h| tree.node(h));
        let down = node.is_some_and(|n| self.member_takes_apart(n.kind()));
        let mut steps = match down {
            true => self.steps_down(tree, at, &working),
            false => self.steps_up(tree, at, &working, members),
        };
        if steps.is_empty() {
            return Ok(None);
        }
        let all = steps.len();
        steps.rotate_left(tries % all);
        let mut why = None;
        for step in steps {
            match self.drafted(tree, b, at, (&working, members), step, now) {
                Ok(d) => {
                    let moved = |id: Id| d.parts.iter().any(|(p, _)| *p == id);
                    let held = |a: &Id| holds_on(tree, *a).is_some_and(|h| moved(h.load));
                    let crews = crews.into_iter();
                    let crews = crews.filter(|a| working.contains(a) || held(a));
                    let going = Going {
                        since: self.opened(now),
                        crews: crews.collect(),
                        parts: d.parts.clone(),
                        fills: d.fills.clone(),
                        plan,
                        ground: at.1,
                    };
                    return Ok(Some((d.effects(), going)));
                }
                Err(r) => why = why.or(Some(r)),
            }
        }
        why.map_or(Ok(None), Err)
    }

    /// Whether crew `a` has a part, or is to take one.
    fn has_work(&self, tree: &Tree, a: Id) -> bool {
        goal_of(tree, a).is_some()
            || named_load(tree, a).is_some()
            || in_slot(tree, a, SLOT).is_some()
            || self.carries.contains_key(&a)
            || self.raising.contains_key(&a)
    }

    /// The places that may be filled now, each with the part it takes, the crew's own first.
    fn steps_up(
        &self,
        tree: &Tree,
        (plan, ground): (Id, Id),
        working: &[Id],
        members: &[Member],
    ) -> Vec<Vec<(Option<u64>, Id)>> {
        let Some(asm) = self.asm.as_ref() else {
            return Vec::new();
        };
        let waits = asm.structure().waits(tree, plan).unwrap_or_default();
        let goals: Vec<u64> = (working.iter())
            .filter_map(|a| goal_of(tree, *a))
            .filter_map(|(of, slot)| (of == plan).then_some(slot))
            .collect();
        let mut open: Vec<u64> = (waits.iter())
            .filter_map(|(slot, on)| on.is_empty().then_some(*slot))
            .collect();
        let outer = |slot: &u64| self.inner_first(tree, plan, &waits, *slot).is_some();
        open.sort_by_cached_key(|slot| (!goals.contains(slot), outer(slot), *slot));
        let taken = BTreeSet::new();
        open.into_iter()
            .filter_map(|slot| {
                let part = self.part_for(tree, (plan, ground), slot, working, members, &taken)?;
                Some(vec![(Some(slot), part)])
            })
            .collect()
    }

    /// The part that place `slot` of `plan` takes, none of those `taken`: what a crew of the build has in hand or is to
    /// take, else the nearest loose one, and one with nothing on it before any other.
    fn part_for(
        &self,
        tree: &Tree,
        (plan, ground): (Id, Id),
        slot: u64,
        working: &[Id],
        members: &[Member],
        taken: &BTreeSet<Id>,
    ) -> Option<Id> {
        let gh = tree.handle(ground)?;
        let claims: BTreeSet<Id> = (self.activities.ids().into_iter())
            .filter(|a| !working.contains(a))
            .filter_map(|a| named_load(tree, a))
            .collect();
        let goal = |a: &Id| goal_of(tree, *a) == Some((plan, slot));
        let own: Vec<(Id, bool)> = (working.iter())
            .flat_map(|a| {
                let has = [in_slot(tree, *a, SLOT), named_load(tree, *a)];
                has.into_iter().flatten().map(|part| (part, goal(a)))
            })
            .collect();
        let loose = self.loose_stock(tree, gh, (plan, members), &claims);
        let all = own.iter().map(|(part, _)| *part);
        let all = all.chain(loose.into_iter().map(|(part, ..)| part));
        let asm = self.asm.as_ref()?;
        let centre = xform_to(tree, tree.handle(plan)?, gh).ok()?.pos;
        let far = |part: Id| {
            let x = tree.handle(part).and_then(|h| xform_to(tree, h, gh).ok());
            x.map_or(i128::MAX, |x| {
                let d = |a: i64, b: i64| i128::from(a - b).pow(2);
                d(x.pos.x, centre.x) + d(x.pos.y, centre.y) + d(x.pos.z, centre.z)
            })
        };
        all.filter(|part| !taken.contains(part))
            .filter(|part| {
                asm.goal_admits(tree, &self.rules, plan, slot, Some(*part))
                    .is_ok()
            })
            .min_by_key(|part| {
                let of = own.iter().find(|(own, _)| own == part);
                let covered = of.is_none() && !self.lie_on(tree, *part, (plan, ground)).is_empty();
                (
                    of.is_none_or(|(_, goal)| !goal),
                    of.is_none(),
                    covered,
                    far(*part),
                    *part,
                )
            })
    }

    /// What may come out now: what a crew has in hand, then the parts that nothing rests on, then the others with all
    /// that would fall.
    fn steps_down(
        &self,
        tree: &Tree,
        (plan, _): (Id, Id),
        working: &[Id],
    ) -> Vec<Vec<(Option<u64>, Id)>> {
        let hands = working.iter().filter_map(|a| in_slot(tree, *a, SLOT));
        let mut steps: Vec<_> = hands.map(|part| vec![(None, part)]).collect();
        let Some(asm) = self.asm.as_ref() else {
            return steps;
        };
        let full = filled(tree, plan);
        let keeps = asm.structure().keeps(tree, plan).unwrap_or_default();
        let named: Vec<Id> = (working.iter())
            .filter_map(|a| named_load(tree, *a))
            .collect();
        let mut places: Vec<(usize, bool, std::cmp::Reverse<u64>, Vec<u64>)> = full
            .iter()
            .map(|(&place, part)| {
                // It, and whatever would fall, and whatever would fall with that.
                let mut with = vec![place];
                let mut k = 0;
                while let Some(p) = with.get(k) {
                    let more = keeps.get(p).cloned().unwrap_or_default();
                    more.into_iter().for_each(|m| {
                        if !with.contains(&m) {
                            with.push(m);
                        }
                    });
                    k += 1;
                }
                let own = named.contains(part);
                (with.len(), !own, std::cmp::Reverse(place), with)
            })
            .collect();
        places.sort();
        steps.extend(places.into_iter().map(|(.., with)| {
            let parts = with.iter().filter_map(|p| full.get(p));
            parts.map(|part| (None, *part)).collect()
        }));
        steps
    }

    /// `step` put together: its parts moved, with every other part that has to be for all of it to stay up, and the crews
    /// at work left with nothing. Judged by the rule of joined parts as any seating.
    fn drafted(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (plan, ground): (Id, Id),
        (working, members): (&[Id], &[Member]),
        step: Vec<(Option<u64>, Id)>,
        now: Micros,
    ) -> R<Draft> {
        let copy = tree.frozen();
        let audience = self.asm.as_ref().ok_or_else(no_parts)?.audience();
        let mut d = Draft {
            log: Log::new(self.header.clone(), self.rules.clone(), copy.next()),
            tree: copy,
            now,
            audience,
            plan,
            ground,
            parts: Vec::new(),
            fills: Vec::new(),
            begun: BTreeSet::new(),
            lain: Vec::new(),
            fixed: None,
        };
        let up = step.iter().any(|(slot, _)| slot.is_some());
        for (slot, part) in step {
            match slot {
                Some(slot) => self.fill(&mut d, b, part, slot)?,
                None => self.lay(&mut d, b, part)?,
            }
        }
        // What a crew has in hand and the step has no use for comes to lie too, and nobody has anything left to do.
        for a in working {
            if let Some(part) = in_slot(&d.tree, *a, SLOT) {
                self.lay(&mut d, b, part)?;
            }
            let none = || Value::Array(Vec::new());
            let goal = goal_of(&d.tree, *a).map(|_| (F_GOAL, none()));
            let load = named_load(&d.tree, *a).map(|_| (F_LOAD, none()));
            let sets: Vec<_> = goal.into_iter().chain(load).collect();
            if !sets.is_empty() {
                d.set(*a, sets)?;
            }
        }
        // A standing part that nobody holds takes those that brace it with it.
        loop {
            self.nobody_on(tree, b, &d)?;
            let Err(r) = self.structure()?.check(tree, &d.effects()) else {
                break;
            };
            let next = up.then(|| self.braces(&d, working, members)).flatten();
            let (slot, part) = next.ok_or(r)?;
            self.fill(&mut d, b, part, slot)?;
        }
        // What the plan says of its places, as this leaves them.
        let sets = crate::assembly::waits_set(&d.tree, self.structure()?, plan);
        if let Some(sets) = sets.filter(|sets| !sets.is_empty()) {
            d.write(vec![(plan, audience, changes(sets))])?;
        }
        Ok(d)
    }

    /// Refused while anybody stands on a part that `d` moves: they are carried off it, to the ground beside.
    fn nobody_on(&mut self, tree: &Tree, b: &crate::bodies::Bodies, d: &Draft) -> R<()> {
        let gone = || refusal("part-missing", show(d.ground));
        let gh = tree.handle(d.ground).ok_or_else(gone)?;
        let moved = |id: Id| d.parts.iter().any(|(p, _)| *p == id);
        let c = &b.runner.controller;
        let mut on = None;
        for m in c.bodies().filter(|m| m.pose.support != Support::Slot) {
            let mut at = Some(m.pose.frame.node);
            while let Some(id) = at.filter(|id| !moved(*id)) {
                at = frame_of(tree, id).map(|f| f.node);
            }
            let (Some(part), Some(floor)) = (at, tree.handle(m.pose.frame.node)) else {
                continue;
            };
            if !c.carried(m.id) {
                let x = xform_to(tree, floor, gh).map_err(unread)?;
                self.carried_off.push((m.id, d.ground, x));
            }
            on = on.or(Some((m.id, part)));
        }
        let Some((who, part)) = on else {
            return Ok(());
        };
        let what = format!("{} stands on {}", show(who), show(part));
        Err(refusal("part.stood-on", what))
    }

    /// Those who stand on a part that the world is to move are carried off it.
    pub(super) fn carries_off(&mut self, b: &mut crate::bodies::Bodies) {
        for (who, ground, x) in std::mem::take(&mut self.carried_off) {
            if !b.carries_off(who, ground, &x) {
                eprintln!("worldd: {} is not carried off yet", show(who));
            }
        }
    }

    fn structure(&self) -> R<&sim::structure::Structure> {
        Ok(self.asm.as_ref().ok_or_else(no_parts)?.structure())
    }

    /// The next place whose part braces what `d` has put up, and that part.
    fn braces(&self, d: &Draft, working: &[Id], members: &[Member]) -> Option<(u64, Id)> {
        let s = self.structure().ok()?;
        let waits = s.waits(&d.tree, d.plan)?;
        let brace: BTreeSet<u64> = (d.fills.iter())
            .flat_map(|slot| s.to_brace(&d.tree, d.plan, *slot))
            // One that waits for no place is not named among them while what it is joined to is not braced yet.
            .filter(|slot| waits.get(slot).is_none_or(Vec::is_empty))
            .collect();
        let kinds = |slot: u64| {
            let plan = d.tree.node(d.tree.handle(d.plan)?)?;
            self.rules.kinds.get(plan.kind().as_str())?.slots.get(&slot)
        };
        // What bears before what stands and has to be braced itself.
        let stands = |slot: u64| kinds(slot).is_some_and(|ks| ks.iter().any(|k| s.stands(k)));
        let mut brace: Vec<u64> = brace.into_iter().collect();
        brace.sort_by_key(|slot| (stands(*slot), *slot));
        let taken = d.parts.iter().map(|(part, _)| *part).collect();
        brace.into_iter().find_map(|slot| {
            let at = (d.plan, d.ground);
            let part = self.part_for(&d.tree, at, slot, working, members, &taken)?;
            Some((slot, part))
        })
    }

    /// Puts `part` in place `slot` of the plan, turned and joined as a crew's put has it.
    fn fill(&mut self, d: &mut Draft, b: &crate::bodies::Bodies, part: Id, slot: u64) -> R<()> {
        d.begun.insert(part);
        self.clear(d, b, part)?;
        let tree = &d.tree;
        let gone = |id: Id| refusal("part-missing", show(id));
        let of = |id: Id| tree.handle(id).ok_or_else(|| gone(id));
        let (ph, th, gh) = (of(part)?, of(d.plan)?, of(d.ground)?);
        let kind = |h: Handle| tree.node(h).map(|n| n.kind().as_str().to_owned());
        let (pk, tk) = (kind(ph).unwrap_or_default(), kind(th).unwrap_or_default());
        let turn = |h| xform_to(tree, h, gh).map(|x| x.rot).map_err(unread);
        // In a crew's hands its own turn is the crew's and its own.
        let own = match frame_of(tree, part).filter(|f| f.slot == Some(SLOT) && f.node != d.plan) {
            Some(f) => {
                let own = tree.node(ph).and_then(|n| n.place());
                let own = own.ok_or_else(|| gone(part))?.orientation;
                let both = turn(of(f.node)?)?.then(own);
                both.map_err(|e| unread(format!("{e:?}")))?
            }
            None => turn(ph)?,
        };
        let asm = self.asm.as_ref().ok_or_else(no_parts)?;
        let turned = asm.seating_turn(&pk, &tk, Some(slot), own, turn(th)?)?;
        let s = asm.structure();
        let mut joins = Vec::new();
        for other in default_joins(tree, s, th, slot, &|_| true) {
            let to = kind(of(other)?).unwrap_or_default();
            let ty = s.joint_type(&pk, &to).and_then(Name::new);
            joins.push((
                ty.ok_or_else(|| refusal("joint-undeclared", pk.clone()))?,
                other,
            ));
        }
        let into = Pose {
            frame: Frame {
                node: d.plan,
                slot: Some(slot),
            },
            position: Vec3::ZERO,
            orientation: turned,
            support: Support::Slot,
        };
        self.moves_to(d, part, into, joins)?;
        d.fills.push(slot);
        Ok(())
    }

    /// Lays `part` on free ground beside the plan, after all that lies on it.
    fn lay(&mut self, d: &mut Draft, b: &crate::bodies::Bodies, part: Id) -> R<()> {
        if !d.begun.insert(part) {
            return Ok(());
        }
        self.clear(d, b, part)?;
        let into = self.lies_at(d, b, part)?;
        self.moves_to(d, part, into, Vec::new())
    }

    /// Lays down what lies on `part`.
    fn clear(&mut self, d: &mut Draft, b: &crate::bodies::Bodies, part: Id) -> R<()> {
        for on in self.lie_on(&d.tree, part, (d.plan, d.ground)) {
            self.lay(d, b, on)?;
        }
        Ok(())
    }

    /// Moves `part` `into` its new place, its joints undone and those of `joins` made: what a crew's take and put write.
    fn moves_to(&mut self, d: &mut Draft, part: Id, into: Pose, joins: Vec<(Name, Id)>) -> R<()> {
        let (tree, a) = (&d.tree, d.audience);
        let gone = || refusal("part-missing", show(part));
        let ph = tree.handle(part).ok_or_else(gone)?;
        let from = frame_of(tree, part).ok_or_else(gone)?;
        let s = self.structure()?;
        let mut out: Vec<Entry> = Vec::new();
        for e in tree.links_of(ph).unwrap_or(&[]) {
            if let Some((_, ends, owner, _)) = tree.link(e.link)
                && s.joint_link(tree, e.link)
            {
                let by = ends[usize::from(owner == End::Second)];
                out.push((by, a, changes(vec![Change::Unlink { link: e.link }])));
            }
        }
        // Taken up from rest it keeps where it lay, and laid there again it is plain stock, as after a crew.
        let loose = (tree.handle(from.node).and_then(|h| tree.node(h)))
            .is_some_and(|p| !s.is_assembly(p.kind().as_str()) && !s.is_crew(p.kind().as_str()));
        let taken = (loose && into.frame.slot.is_some()).then(|| origin_taken(tree, part));
        let laid = || origin_laid(tree, part, into.frame, into.position, into.orientation);
        let field = tree.node(ph).and_then(|n| n.fields().get(&F_LEFT_IN_AIR));
        let hung = field.is_some_and(|v| !matches!(v, Value::Array(v) if v.is_empty()));
        let lies = hung.then(|| Change::Set {
            node: part,
            field: F_LEFT_IN_AIR,
            to: Value::Array(Vec::new()),
            by: None,
        });
        let sets: Vec<Change> = (taken.flatten().or_else(laid).into_iter())
            .chain(lies)
            .collect();
        if !sets.is_empty() {
            out.push((part, a, changes(sets)));
        }
        let mut minted = || {
            let id = self.mint.mint();
            id.map_err(|e| refusal("id-counter-exhausted", e.to_string()))
        };
        let transfer = minted()?;
        let leave = TransferRec::Leave {
            transfer,
            node: part,
            lineage: d.log.header.lineage,
            zone: d.log.header.zone,
            pose: into,
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        };
        out.push((part, a, Body::Transfer(leave)));
        out.push((into.frame.node, a, Body::Transfer(arrive)));
        let mut links = Vec::new();
        for (ty, other) in joins {
            links.push(Change::Link {
                link: minted()?,
                ty,
                ends: [part, other],
                owner: End::First,
                audience: a,
            });
        }
        if !links.is_empty() {
            out.push((part, a, changes(links)));
        }
        d.write(out)?;
        d.parts.push((part, from));
        Ok(())
    }

    /// What lies on `part`: what hangs on it or on a floor it holds, and what lies on the ground's own node with its
    /// underside on it.
    fn lie_on(&self, tree: &Tree, part: Id, (plan, ground): (Id, Id)) -> Vec<Id> {
        let mut on = (self.structure()).map_or_else(|_| Vec::new(), |s| s.lie_on(tree, part));
        on.retain(|id| !self.is_body(tree, *id));
        let Some(gh) = tree.handle(ground) else {
            return on;
        };
        // In somebody's hands nothing lies on it.
        let held = frame_of(tree, part).is_some_and(|f| f.slot.is_some() && f.node != plan);
        let Some((under, [_, top])) = self.boxed(tree, part, gh).filter(|_| !held) else {
            return on;
        };
        for h in tree.children(gh).unwrap_or(&[]) {
            let Some(n) = tree.node(*h).filter(|n| n.id() != part) else {
                continue;
            };
            if n.slot().is_none()
                && n.id() != plan
                && let Some((over, [low, _])) = self.boxed(tree, n.id(), gh)
                && (low - top).abs() <= LIES_ON
                && overlap(&under, &over)
                && !on.contains(&n.id())
            {
                on.push(n.id());
            }
        }
        on
    }

    /// The outline of `id`'s bounds on the plan of ground `gh`, along its longest side there, and the heights it spans.
    fn boxed(&self, tree: &Tree, id: Id, gh: Handle) -> Option<(Quad, [i64; 2])> {
        let h = tree.handle(id)?;
        let load = self.loads.for_kind(tree.node(h)?.kind().as_str())?;
        let x = xform_to(tree, h, gh).ok()?;
        let m = x.point(load.middle).ok()?;
        let half = load.half;
        let axis = |v: Vec3| x.rot.rotate(v).ok();
        let axes = [
            axis(Vec3::new(half.x, 0, 0))?,
            axis(Vec3::new(0, half.y, 0))?,
            axis(Vec3::new(0, 0, half.z))?,
        ];
        let flat = |v: &Vec3| i128::from(v.x).pow(2) + i128::from(v.z).pow(2);
        let long = axes.iter().max_by_key(|v| flat(v))?;
        let len = flat(long).isqrt().max(1);
        // Along it and across it, each 2^20 long.
        let one = |v: i64| (i128::from(v) << 20) / len;
        let (u, v) = ([one(long.x), one(long.z)], [-one(long.z), one(long.x)]);
        let reach = |d: [i128; 2]| {
            let of = |a: &Vec3| (d[0] * i128::from(a.x) + d[1] * i128::from(a.z)).abs() >> 20;
            axes.iter().map(of).sum::<i128>()
        };
        let (ru, rv) = (reach(u), reach(v));
        let corner = |[p, q]: [i128; 2]| {
            let at = |k: usize| ((u[k] * ru * p + v[k] * rv * q) >> 20) as i64;
            [m.x + at(0), m.z + at(1)]
        };
        let ring = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(corner);
        let up: i64 = axes.iter().map(|a| a.y.abs()).sum();
        Some((ring, [m.y - up, m.y + up]))
    }

    /// Where `part` comes to lie: where it lay before it was built in, else the first free place in the rings about the
    /// plan, one with nobody there before any other.
    fn lies_at(&self, d: &mut Draft, b: &crate::bodies::Bodies, part: Id) -> R<Pose> {
        let tree = &d.tree;
        let node = |id: Id| tree.handle(id).and_then(|h| Some((h, tree.node(h)?)));
        let gone = |id: Id| refusal("part-missing", show(id));
        let (gh, _) = node(d.ground).ok_or_else(|| gone(d.ground))?;
        let (th, _) = node(d.plan).ok_or_else(|| gone(d.plan))?;
        let (_, n) = node(part).ok_or_else(|| gone(part))?;
        let load = self.loads.for_kind(n.kind().as_str());
        if d.fixed.is_none() {
            let read = fixed_seated(tree, &self.loads, d.ground);
            d.fixed = Some(read.map_err(|e| refusal("carry.ground-unread", e))?.0);
        }
        let fixed = d.fixed.as_ref().ok_or_else(|| gone(d.ground))?;
        let plan = xform_to(tree, th, gh).map_err(unread)?;
        let floor = |x: i64, z: i64| {
            fixed.level().unwrap_or_else(|| {
                let near = [x - 1, z - 1, x + 1, z + 1];
                let terrain = Terrain::within(tree, d.ground, near).ok().flatten();
                Terrain::ground(terrain.as_ref(), x, z, plan.pos.y)
            })
        };
        let on_ground = |position, orientation| Pose {
            frame: Frame {
                node: d.ground,
                slot: None,
            },
            position,
            orientation,
            support: Support::Surface {
                surface: d.ground,
                height: 0,
            },
        };
        // One of no stated load stands where it is put, a metre square.
        let lying = |[x, z]: [i64; 2]| -> R<(Pose, Quad, i64)> {
            let on = Vec3::new(x, floor(x, z), z);
            let Some(load) = load else {
                let r = 500_000;
                let ring = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
                let ring = ring.map(|[p, q]: [i64; 2]| [x + p * r, z + q * r]);
                return Ok((on_ground(on, Quat::IDENTITY), ring, 2 * r));
            };
            let (at, turn) = load.resting(on, plan.rot)?;
            let ring = resting_outline(load, (on, plan.rot))?;
            Ok((on_ground(at, turn), ring, 2 * load.rest))
        };
        let surface = b.town.surfaces.get(&d.ground);
        let c = &b.runner.controller;
        let feet: Vec<[i64; 2]> = (c.ids().filter_map(|id| c.body(id)))
            .filter(|m| m.pose.frame.node == d.ground)
            .map(|m| [m.pose.position.x, m.pose.position.z])
            .collect();
        let free = |ring: &Quad, high: i64, y: i64| {
            let seen = fixed.seen_from(y);
            let mid = [0, 1].map(|k| ring.iter().map(|p| p[k]).sum::<i64>() / 4);
            let walked = surface.is_none_or(|s| s.holds(mid) && ring.iter().all(|p| s.holds(*p)));
            walked
                && seen
                    .hit_but(ring, [RESTS_ON, high.max(2 * RESTS_ON)], &[])
                    .is_none()
                && !d.lain.iter().any(|q| overlap(q, ring))
        };
        let nobody = |ring: &Quad| {
            let about = |k: usize| {
                let of = || ring.iter().map(|p| p[k]);
                let (lo, hi) = (of().min().unwrap_or(0), of().max().unwrap_or(0));
                lo - ROOM..=hi + ROOM
            };
            let (xs, zs) = (about(0), about(1));
            !feet
                .iter()
                .any(|p| xs.contains(&p[0]) && zs.contains(&p[1]))
        };
        let points = slot_points(tree, th, gh).map_err(unread)?;
        let bound = |of: fn(&Vec3) -> i64, or: i64| {
            let all = || points.iter().map(|(_, p)| of(p));
            let (lo, hi) = (all().min().unwrap_or(or), all().max().unwrap_or(or));
            ((lo + hi) / 2, (hi - lo) / 2)
        };
        let (cx, rx) = bound(|p| p.x, plan.pos.x);
        let (cz, rz) = bound(|p| p.z, plan.pos.z);
        let long = load.map_or(ROOM, |l| l.half.x.max(l.half.y).max(l.half.z));
        let from = rx + rz + long + ROOM;
        let around = (0..RINGS).flat_map(|k| {
            (0..ROUND).filter_map(move |n| {
                let turn = Quat::from_yaw_mdeg(n * 360_000 / ROUND).ok()?;
                let out = turn.rotate(Vec3::new(from + k * RING, 0, 0)).ok()?;
                Some([cx + out.x, cz + out.z])
            })
        });
        let was = origin(tree, part)
            .filter(|o| o.frame.node == d.ground && o.frame.slot.is_none())
            .and_then(|o| {
                let m = o.orientation.rotate(load?.middle).ok()?;
                Some([o.position.x + m.x, o.position.z + m.z])
            });
        let mut crowded = None;
        for at in was.into_iter().chain(around) {
            let (pose, ring, high) = lying(at)?;
            if !free(&ring, high, floor(at[0], at[1])) {
                continue;
            }
            if nobody(&ring) {
                d.lain.push(ring);
                return Ok(pose);
            }
            crowded.get_or_insert((pose, ring));
        }
        let none = || refusal("carry.no-free-ground", show(part));
        let (pose, ring) = crowded.ok_or_else(none)?;
        d.lain.push(ring);
        Ok(pose)
    }

    /// Asked of the live world just before `r` is written: whether each part it moves is still where it was, and each
    /// place it fills still empty.
    pub(crate) fn still_forced(&self, live: &Tree, r: &Ready) -> R<()> {
        let changed = || refusal("part.moved-meanwhile", "the build has gone on by itself");
        let pace = self.forcing.get(&r.activity).ok_or_else(changed)?;
        let going = pace.going.as_ref().ok_or_else(changed)?;
        let there = |(part, from): &(Id, Frame)| frame_of(live, *part) == Some(*from);
        let full = filled(live, going.plan);
        let empty = going.fills.iter().all(|slot| !full.contains_key(slot));
        let on = |(part, _): &(Id, Frame)| {
            let on = self.structure().map(|s| s.lie_on(live, *part));
            on.is_ok_and(|on| on.iter().any(|id| self.is_body(live, *id)))
        };
        if let Some((part, _)) = going.parts.iter().find(|p| on(p)) {
            return Err(refusal("part.stood-on", show(*part)));
        }
        if going.parts.iter().all(there) && empty {
            return Ok(());
        }
        Err(changed())
    }

    /// The step the world did for build `r.activity` was written: its crews hold nothing and are at nothing, and the
    /// record says so. Or refused: the next one is tried.
    pub(in crate::engine) fn forced_written(
        &mut self,
        r: &Ready,
        written: bool,
        now: Micros,
        live: &Tree,
    ) {
        let build = r.activity;
        self.retried.remove(&build);
        let Some(pace) = self.forcing.get_mut(&build) else {
            return;
        };
        let Some(going) = pace.going.take() else {
            return;
        };
        if !written {
            // The same step again for those who go clear of it.
            let goes = std::mem::take(&mut pace.goes);
            pace.tries += usize::from(!goes);
            pace.next = now + AGAIN;
            return;
        }
        *pace = Pace::new(filled(live, going.plan).len(), now);
        for crew in &going.crews {
            self.crew_is_free(*crew);
            self.overtaken.insert(*crew, now);
        }
        self.fixed.remove(&going.ground);
        if let Some(asm) = self.asm.as_mut() {
            asm.reset_filled(live);
        }
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        let by = (now, Actor::World, Cause::World);
        let first = self.activities.members(build).and_then(|m| m.first());
        let ask = first.map(|m| Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        });
        let mut said = Vec::new();
        for crew in &going.crews {
            said.push(regrip(
                &mut self.activities,
                &mut tree,
                *crew,
                grips::RELEASED,
                None,
                by,
            ));
        }
        for (part, from) in &going.parts {
            // A hold kept for somebody who is gone ends with what it held.
            if from.node == going.plan
                && let Some(ask) = &ask
            {
                said.push(self.unkeep(&mut tree, *part, build, *ask));
            }
            self.activities.next = tree.next();
            let acts = &mut self.activities;
            said.push(acts.load_word(&mut tree, build, *part, DONE, WHY, by));
            eprintln!("worldd: {} is moved for {}", show(*part), show(build));
        }
        for r in said.into_iter().filter_map(Result::err) {
            eprintln!("worldd: a step done for {} was not said: {r}", show(build));
        }
        self.collect(None);
    }

    /// Whether the step for `build` would shut in `some`: with nobody in there, what it waited for before is over.
    pub(crate) fn shuts_some(&mut self, build: Id, some: bool) -> bool {
        if let Some(pace) = self.forcing.get_mut(&build).filter(|_| !some) {
            pace.shuts = None;
        }
        some
    }

    /// How the step for `build` waits now for those it would shut in: from the beginning for another step than the last.
    pub(crate) fn waits_for_shut(&mut self, build: Id, now: Micros) -> Shut {
        let Some(pace) = self.forcing.get_mut(&build) else {
            return Shut::Never;
        };
        let Some(going) = &pace.going else {
            return Shut::Never;
        };
        let parts = going.parts.iter().map(|(part, _)| *part);
        let step = (parts.collect(), going.fills.clone());
        let since = match &pace.shuts {
            Some((of, since)) if *of == step => *since,
            _ => now,
        };
        pace.shuts = Some((step, since));
        match now - since {
            t if t < SHUTS => Shut::Walk,
            t if t < 2 * SHUTS => Shut::Carry,
            _ => Shut::Never,
        }
    }

    /// Says how those whom the step for `build` would shut in go clear of it, `led`, each once as it begins. Why the step
    /// waits for them, if it does: while one walks, and where one can't be moved yet. Who is carried is out of it, but for
    /// one who stood where the part goes: with them there its ground could not be prepared (not `mapped`), and written so
    /// people would walk through it until the next change.
    pub(crate) fn led_out(
        &mut self,
        build: Id,
        led: &[crate::answers::LedOut],
        (wait, mapped): (Shut, bool),
        now: Micros,
    ) -> Option<String> {
        use crate::bodies::Out;
        let why = |how: &str| {
            let build = show(build);
            format!(
                "the world finishes a step of {build} that leaves no way out of where you are: {how}"
            )
        };
        let mut said = Vec::new();
        for l in led {
            let who = show(l.body);
            let how = match l.how {
                Out::Goes => format!("{who} is on its way out"),
                Out::Rises => format!("{who} gets up to go out"),
                Out::Walks => format!("{who} walks out"),
                Out::Carried => format!("{who} is moved out over what lies between"),
                Out::Stays => format!("{who} can't be moved out"),
            };
            let told = match l.how {
                Out::Walks => Some("you walk out of it first"),
                Out::Carried => Some("you are moved out over what lies between"),
                _ => None,
            };
            if let (Some(told), Some((node, to))) = (told, l.to) {
                let (from, ways) = (l.from.1, (build, build));
                let why = why(told);
                let led = crate::unstick::led_aside(now, ways, (l.body, node), (from, to), &why);
                self.push(vec![led], None);
            }
            said.push(how);
        }
        let said = said.join("; ");
        let waits = match wait {
            Shut::Walk => true,
            Shut::Carry => !mapped || led.iter().any(|l| l.how != Out::Carried),
            Shut::Never => false,
        };
        if let Some(pace) = self.forcing.get_mut(&build) {
            pace.goes = waits;
        }
        if !waits {
            eprintln!("worldd: the step of {} is done: {said}", show(build));
        }
        waits.then_some(said)
    }

    /// Whether what `r` writes was put together by a crew before the world did its step for it: never written after that.
    pub(in crate::engine) fn overtaken(&self, r: &Ready) -> R<()> {
        match self.overtaken.contains_key(&r.activity) && r.step != Step::Forced {
            true => Err(refusal("part.moved-meanwhile", show(r.activity))),
            false => Ok(()),
        }
    }

    /// The step sent for `build` is in the checker's line or with its thread (#9242): it is not lost, however long that takes.
    pub(crate) fn step_waits(&mut self, build: Id, now: Micros) {
        let since = self.newest_due.map_or(now, |due| due.max(now));
        let pace = self.forcing.get_mut(&build);
        if let Some(going) = pace.and_then(|p| p.going.as_mut()) {
            going.since = since;
        }
    }

    /// Keeps what builds stand still for those of `builds`, and which crews' late answers count no more for a while.
    pub(super) fn forced_for(&mut self, builds: &[(Id, Vec<Member>)], now: Micros) {
        let forcing = &mut self.forcing;
        forcing.retain(|a, _| builds.iter().any(|(build, _)| build == a));
        self.overtaken.retain(|_, at| now - *at < MOST);
    }

    /// Forgets whatever crew `a` was in the middle of: its part is where it belongs.
    fn crew_is_free(&mut self, a: Id) {
        self.carries.remove(&a);
        self.carry_commits.remove(&a);
        self.carry_landings.remove(&a);
        self.carry_ready.retain(|r| r.activity != a);
        self.landings_unmapped.remove(&a);
        self.landing_waits.remove(&a);
        self.probes.remove(&a);
        self.raising.remove(&a);
        self.taking.remove(&a);
        self.take_lifting.remove(&a);
        self.laying.remove(&a);
        self.ways_out.remove(&a);
        self.fed_outs.remove(&a);
        self.feeds_kept.remove(&a);
        self.fed_holds.remove(&a);
        self.fed_takes.remove(&a);
        self.set_sides.remove(&a);
        self.set_held.remove(&a);
        self.walk_back.retain(|(crew, ..)| *crew != a);
        self.told_walks.remove(&a);
        self.take_round.remove(&a);
        self.lay_tries.remove(&a);
        self.lay_ways.remove(&a);
        self.riding.retain(|(crew, _)| *crew != a);
        self.owed.remove(&a);
        self.retried.remove(&a);
        self.seat_since.remove(&a);
        self.led.remove(&a);
        self.led_stalls.remove(&a);
        self.led_near.remove(&a);
        self.approaching.remove(&a);
        self.finishing_holds.remove(&a);
        self.stances.remove(&a);
        self.stance_face.remove(&a);
        self.stands_tried.remove(&a);
        self.asides.remove(&a);
        self.lies.remove(&a);
        self.put_needs.remove(&a);
        self.beside.remove(&a);
        self.joint_held.remove(&a);
        self.joint_asked.remove(&a);
        self.passes.remove(&a);
        self.goals.remove(&a);
        self.kept.remove(&a);
        self.landed.remove(&a);
        if let Some(asm) = self.asm.as_mut() {
            asm.ended(a);
            asm.ready.retain(|r| r.activity != a);
        }
        self.unhold(a);
    }
}

fn no_parts() -> Refusal {
    refusal("part-pose", "the world joins no parts")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_stands_still_for_a_minute_and_never_longer_than_four() {
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let stood = |x: i64| At::Stood(id(1), id(9), [x, 0, 0]);
        let part = |how| At::Part(id(2), how, 2);
        let s = |n: i64| n * 1_000_000;
        // Nobody does anything: a minute.
        let mut p = Pace::new(3, 0);
        assert!(!p.stands_still(3, &[], s(59)));
        assert!(p.stands_still(3, &[], s(60)));
        // Who walks to a part that is only named gets nothing done.
        assert!(p.stands_still(3, &[part(How::Named), stood(1)], s(61)));
        // Lifted, and carried on: that counts, to and fro over the same ground does not.
        assert!(!p.stands_still(3, &[part(How::Lifted), stood(1)], s(62)));
        assert!(!p.stands_still(3, &[part(How::Held), stood(2)], s(100)));
        assert!(!p.stands_still(3, &[part(How::Held), stood(1)], s(159)));
        assert!(p.stands_still(3, &[part(How::Held), stood(2)], s(160)));
        // Whatever is done meanwhile, four minutes after the last part it ends.
        for t in 161..240 {
            assert!(!p.stands_still(3, &[part(How::Held), stood(t)], s(t)));
        }
        assert!(p.stands_still(3, &[part(How::Held), stood(240)], s(240)));
        // A part in or out starts all of it anew.
        assert!(!p.stands_still(4, &[], s(241)));
        assert!(p.stands_still(4, &[], s(301)));
    }

    /// What a crew sent to be written before the world did its step is never written after it, nor tried again.
    #[test]
    fn a_crews_late_step_is_not_written_after_the_worlds() {
        let (mut e, tree, _, a) =
            crate::engine::turning::support_tests::fixture(Some(Vec3::ZERO), 400_000);
        let crew = a.target.unwrap();
        let late = |step| Ready {
            by: None,
            activity: crew,
            step,
            effects: Vec::new(),
            holders: Vec::new(),
        };
        let steps = [Step::Seated, Step::ExplicitPut, Step::Laid];
        for step in steps {
            assert!(e.ready_current(&late(step)).is_ok(), "{step:?}");
        }
        e.overtaken.insert(crew, 0);
        let more = [Step::Taken, Step::GenericLift, Step::GenericLanding];
        for step in steps.into_iter().chain(more) {
            let no = e.ready_current(&late(step)).unwrap_err();
            assert_eq!(no.name, "part.moved-meanwhile", "{step:?}");
            assert!(!e.retry(late(step), 0, &tree), "{step:?}");
        }
        e.forced_for(&[], MOST);
        assert!(
            e.ready_current(&late(Step::Laid)).is_ok(),
            "its time is over"
        );
    }
}
