//! Standing orders on served bodies: the existing order skills, real town ground and seat-change notifications. A
//! queue walks to its spot by the town's supported route (B7c, #3593): the existing planner's corner for the body's
//! admitted class, asked in the runner's own batch, never a straight line through furniture.
use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::bodies::{Ask, Asked, Bodies};
use replica::effects::{Actor, Part, Refusal};
use replica::ids::Id;
use replica::intents::{Intent, Target};
use replica::kinds::sizes::Size;
use replica::pose::Vec3;
use replica::time::Micros;
use sim::mover::Body as Moved;
use sim::orders::{SlotAt, Where};
use sim::slots::Slots;
use sim::spots::Ground;
use sim::walk::town::Plans;
use skills::close::THERE;

type R<T> = Result<T, Refusal>;

/// A queueing body's way this tick: where it stood, the spot asked for, and the planner's corner toward it (none: the
/// planner refused the route).
struct Approach {
    at: Vec3,
    goal: Option<Vec3>,
    corner: Option<Vec3>,
}

struct World<'a> {
    ground: &'a mut dyn Ground,
    slots: &'a Slots,
    approaches: &'a BTreeMap<Id, Approach>,
    /// #8853: the closed kinds and the tree their one rule is asked of, so a queue's head neither names nor tells a
    /// body kept from it, or it from that body.
    closed: &'a crate::closed::Closed,
    tree: &'a replica::tree::Tree,
}
impl Ground for World<'_> {
    fn stand(&self, n: Id, p: Vec3) -> Option<(Vec3, Vec3)> {
        self.ground.stand(n, p)
    }
    fn passage(&self, n: Id, p: Vec3) -> bool {
        self.ground.passage(n, p)
    }
    fn walk(&mut self, an: Id, a: Vec3, bn: Id, b: Vec3) -> Option<i64> {
        self.ground.walk(an, a, bn, b)
    }
}
impl Where for World<'_> {
    fn toward(&self, body: Id, to: Vec3) -> Option<Vec3> {
        let a = self.approaches.get(&body)?;
        if a.goal == Some(to) {
            a.corner
        } else {
            // A seat change moved this body's spot during the tick: it stands until its new spot's way is asked.
            Some(a.at)
        }
    }
    fn slot(&self, thing: Id) -> Option<SlotAt> {
        let p = self.slots.place(thing)?;
        Some(SlotAt {
            floor: p.floor,
            stand: p.stand().ok()?,
            point: p.point,
        })
    }
    fn way(&self, c: &sim::controller::Controller, body: Id, thing: Id) -> Option<Refusal> {
        let (by, moving) = self.slots.way_of(c, body, thing)?;
        let r = self.slots.way_refused(c, body, thing)?;
        if self.hidden(by, body) {
            // Nobody hidden is named (#8853): the same refusal, its words without the body.
            return Some(Refusal {
                name: r.name,
                detail: format!(
                    "{}: somebody {}",
                    replica::world_model::show(thing),
                    if moving {
                        "crosses the way"
                    } else {
                        "stands in the way"
                    }
                ),
            });
        }
        Some(r)
    }
    fn way_still(&self, c: &sim::controller::Controller, body: Id, thing: Id) -> Option<Id> {
        self.slots
            .way_of(c, body, thing)
            .and_then(|(by, moving)| (!moving && !self.hidden(by, body)).then_some(by))
    }
    fn way_named(
        &self,
        c: &sim::controller::Controller,
        body: Id,
        thing: Id,
    ) -> (bool, Option<(Id, Vec3)>) {
        // #8995: the same rule as a waiting sit's make-way (#8941): neither the thing nor the place is named where not
        // everyone may see the thing, or the place's floor.
        let to = self
            .slots
            .free(c, body, thing)
            .and_then(|s| self.slots.way_to(thing, s));
        let place = crate::unstick::place_shown(self.closed, self.tree, thing, to);
        (self.thing_named(thing), to.filter(|_| place))
    }
    fn thing_named(&self, thing: Id) -> bool {
        // #9020: the queue's own entries (its waits and its take) by the same rule as its head's make-way.
        crate::unstick::thing_shown(self.closed, self.tree, thing)
    }
    fn kept_from(&self, thing: Id, body: Id) -> bool {
        // #9076: by the one rule a Soul's own copy is cut by (#8812, #3915).
        self.closed.hidden_from(self.tree, thing, body)
    }
    fn rests_on(&self, thing: Id) -> bool {
        !self.closed.hidden_from_all(self.tree, thing)
    }
}
impl World<'_> {
    /// Whether either of two bodies is kept from the other's Soul by that rule.
    fn hidden(&self, a: Id, b: Id) -> bool {
        self.closed.hidden_from(self.tree, a, b) || self.closed.hidden_from(self.tree, b, a)
    }
}
/// #9143: who holds link `link` of `thing` now: the other end of each link of that type at it (a body or a Soul, as
/// the kind's entry says the link is from).
fn holders(tree: &replica::tree::Tree, thing: Id, link: &replica::encode::Name) -> Vec<Id> {
    tree.links_at(thing)
        .iter()
        .filter(|e| tree.ty(e).as_str() == link.as_str())
        .map(|e| e.other)
        .collect()
}

/// #9143: the offered head `body` of the line at `thing` has sent the act that takes its role ([`sim::orders::Orders::took`]).
pub fn took(b: &mut Bodies, body: Id, thing: Id, now: Micros) -> bool {
    b.town.with_ground(|tree, ground| {
        let w = World {
            ground,
            slots: &b.slots,
            approaches: &BTreeMap::new(),
            closed: &b.closed,
            // The town's tree: nothing here asks the closed kinds' rule (no wait, make-way or take is written).
            tree,
        };
        b.orders
            .took(&mut b.runner.controller, &w, body, thing, now)
    })
}

/// #9143: the Soul of `body` has been away too long (`crate::away::GONE_AFTER`): its place in a line for a role ends
/// [`sim::orders::AWAY`], and those behind it move up. Any other order of its body is as it was.
pub fn gone(b: &mut Bodies, body: Id, now: Micros) {
    let waits = b
        .orders
        .open(body)
        .is_some_and(|o| matches!(o.what, sim::orders::What::Queue { role: Some(_), .. }));
    if waits {
        end(b, body, sim::orders::AWAY, now);
    }
}

/// #9143: the link of the role waited for at `thing`, if there is a line for a role there or one is taking it.
pub fn role_at(b: &Bodies, thing: Id) -> Option<replica::encode::Name> {
    b.orders.role_at(thing).map(|(link, _)| link)
}

/// #9143: why `body` may not take a place in the role others wait in line for at `thing`, if it may not: there is a
/// line for a role there, `body` is not its head with the role offered, and the role has no more room than those
/// waiting. The caller asks it only of an act that would take that role (its link, the name returned). A line means
/// its order: a place that frees goes to its head, and to nobody who did not wait.
pub fn line_refuses(
    b: &Bodies,
    tree: &replica::tree::Tree,
    body: Id,
    thing: Id,
) -> Option<(replica::encode::Name, Refusal)> {
    let (link, most) = b.orders.role_at(thing)?;
    let taker = b.orders.taker(thing).map(|(t, _)| t);
    if b.orders.offered(body, thing) || taker == Some(body) {
        return None;
    }
    // Those the role is kept for: the line, and the one who left it to take the role and does not hold it yet.
    let waiting = b.orders.line(thing).len() + usize::from(taker.is_some());
    let room = usize::try_from(most)
        .unwrap_or(usize::MAX)
        .saturating_sub(holders(tree, thing, &link).len());
    (room <= waiting).then(|| {
        let detail = format!(
            "{waiting} wait in line for this place, and it goes to the first of them; wait in line with them (`souls:queue`)"
        );
        (
            link,
            Refusal {
                name: "place-line-waits",
                detail,
            },
        )
    })
}

fn available(slots: &Slots, thing: Id) -> bool {
    slots
        .places_of(thing)
        .any(|p| !slots.full(thing, p.place.slot))
}

/// #8871: whether nobody can stand at any place of `thing` to take it ([`Slots::no_ground`]), or it has
/// fallen over (#11559, [`Slots::overturned`]): a queue for it would wait for good, as no place of it is offered until
/// its thing, or what stands in the way, moves. A place that waits to be
/// judged again, asked for (#9009, [`Slots::judging`]), is not known to have no ground.
fn no_ground_at_all(slots: &Slots, thing: Id) -> bool {
    let mut of = slots.places_of(thing).peekable();
    of.peek().is_some()
        && of.all(|p| {
            let slot = p.place.slot;
            slots.overturned(thing, slot)
                || slots.no_ground(thing, slot) && !slots.judging(thing, slot)
        })
}

/// `body` is resolved by the authenticated actor's world membership, never taken from the submitted field. The closed
/// kinds' rule is asked of the town's tree, where no closed container is a node: [`accept_in`] asks the world's.
pub fn accept(b: &mut Bodies, source: &Intent, body: Id, id: Id, now: Micros) -> R<()> {
    accept_seen(b, None, source, body, id, now, false, false)
}

pub fn accept_with_arrival(
    b: &mut Bodies,
    source: &Intent,
    body: Id,
    id: Id,
    now: Micros,
    exact: bool,
) -> R<()> {
    accept_seen(b, None, source, body, id, now, exact, false)
}

/// [`accept_with_arrival`], the closed kinds' rule asked of `world`, the world's tree as it is now: where the order's
/// target may not be named, its record is written for its body alone (#9055).
pub fn accept_in(
    b: &mut Bodies,
    world: &replica::tree::Tree,
    source: &Intent,
    body: Id,
    id: Id,
    now: Micros,
    exact: bool,
) -> R<()> {
    accept_seen(b, Some(world), source, body, id, now, exact, false)
}

/// A Soul's own order as it arrives (#8920): `hidden`, its target is kept from its Soul in a closed container by the
/// one rule every act asks ([`crate::acts::Acts::hides_from`]). A queue for such a thing, or a follow of such a body,
/// is answered as one for a target not in the world, by the same checks in the same order, before anything of the
/// target is read: not its places, nor whether anybody can stand at them.
pub fn accept_asked(
    b: &mut Bodies,
    world: &replica::tree::Tree,
    source: &Intent,
    body: Id,
    id: Id,
    now: Micros,
    hidden: bool,
) -> R<()> {
    accept_seen(b, Some(world), source, body, id, now, false, hidden)
}

#[allow(clippy::too_many_arguments)]
fn accept_seen(
    b: &mut Bodies,
    world: Option<&replica::tree::Tree>,
    source: &Intent,
    body: Id,
    id: Id,
    now: Micros,
    exact: bool,
    hidden: bool,
) -> R<()> {
    let mut intent = source.clone();
    intent.body = Some(body);
    if intent.verb.as_str() == "souls:queue"
        && let Some(replica::encode::Value::Text(act)) = intent.parameters.get(&1)
        && !sim::orders::commits(act)
        && !intent.parameters.contains_key(&2)
    {
        // #9143: any other act is one the head's Soul sends itself, and its order names the role it waits for.
        return Err(Refusal {
            name: "order-queue-act",
            detail: "a slot's sit or lie, or an act of its own with the role it waits for (parameters 2 and 3)"
                .into(),
        });
    }
    if hidden && matches!(intent.kind(), Ok(replica::intents::Kind::Order)) {
        let order = sim::orders::read(&intent, id, now)?;
        if b.runner.controller.body(order.body).is_none() {
            return Err(Refusal {
                name: "body-unknown",
                detail: replica::world_model::show(order.body),
            });
        }
        if let sim::orders::What::Follow { leader: gone, .. }
        | sim::orders::What::Queue { slot: gone, .. } = order.what
        {
            return Err(Refusal {
                name: "order-target-gone",
                detail: replica::world_model::show(gone),
            });
        }
    }
    // #3915: a queue for a place follows the same rule as sitting there directly, and is refused in the same words.
    if intent.verb.as_str() == "souls:queue"
        && let Some(Target::Node(thing)) = intent.target
        && let Some(replica::encode::Value::Text(act)) = intent.parameters.get(&1)
        && sim::orders::commits(act)
        && let Some(e) = crate::acts::out_of_sight(world.unwrap_or(&b.town.tree), &b.closed, thing)
    {
        return Err(e);
    }
    // #8871: a queue for a thing nobody can stand at to take is refused at once, with the way out, not left to wait.
    if intent.verb.as_str() == "souls:queue"
        && let Some(Target::Node(thing)) = intent.target
        && no_ground_at_all(&b.slots, thing)
        && let Some(e) = b.slots.ground_refused(body, thing, None)
    {
        return Err(e);
    }
    b.town.with_ground(|tree, ground| {
        let w = World {
            ground,
            slots: &b.slots,
            approaches: &BTreeMap::new(),
            closed: &b.closed,
            // #9055: the world's tree, where a closed container is a node: the order's record is written for its body
            // alone where its target may not be named (`Where::thing_named`). The town's tree is its ground's.
            tree: world.unwrap_or(tree),
        };
        if exact {
            let c = &mut b.runner.controller;
            return b
                .orders
                .accept_precise_follow(c, &w, &intent, id, now, b.runner.tick);
        }
        b.orders
            .accept(&mut b.runner.controller, &w, &intent, id, now)?;
        // #9143: a line for a role is told whether it has room by the tick, which reads who holds the role.
        if intent.verb.as_str() == "souls:queue"
            && let Some(Target::Node(slot)) = intent.target
            && !b.orders.role_lines().iter().any(|(t, ..)| *t == slot)
            && available(&b.slots, slot)
        {
            b.orders.freed(&w, slot);
        }
        Ok(())
    })
}

/// The planner's corner toward each queueing body's spot, read as any walker's is (K18b): the line it found last
/// tick, else the controller's dry run of the straight way, else asked of it now (the body stands this tick). Returns
/// the lines asked, for this tick's planner batch.
fn approaches(b: &mut Bodies, now: Micros) -> (BTreeMap<Id, Approach>, Vec<(Moved, Vec3)>) {
    let c = &b.runner.controller;
    let goals: Vec<(Moved, Size, Option<Vec3>)> = b
        .orders
        .approaches(c, now)
        .map(|(body, goal)| {
            let size = c.build(body.id).map_or(Size::Standard, |d| d.size);
            (*body, size, goal)
        })
        .collect();
    let asked = RefCell::new(Vec::new());
    let mut out = BTreeMap::new();
    for (body, size, goal) in goals {
        let corner = goal.and_then(|to| {
            // On its spot: the skill stands without asking, so the planner is not asked either.
            let (dx, dz) = (to.x - body.pose.position.x, to.z - body.pose.position.z);
            if i128::from(dx).pow(2) + i128::from(dz).pow(2) <= i128::from(THERE).pow(2) {
                return Some(to);
            }
            let view = b.town.view_for_size(size).ok()?;
            let plans = Plans {
                found: &b.planned.lines,
                asked: &asked,
            };
            let [x, z] = view.corner_planned(&body, to, &plans).ok()?;
            Some(Vec3::new(
                x,
                if [x, z] == [to.x, to.z] { to.y } else { 0 },
                z,
            ))
        });
        out.insert(
            body.id,
            Approach {
                at: body.pose.position,
                goal,
                corner,
            },
        );
    }
    (out, asked.into_inner())
}

/// Seat events wake the queue; its skills run before this tick's one controller step. Returns the lines its
/// approaches asked of the planner. `world`, the world's tree as it is now, is what the closed kinds' rule is asked of
/// (#9020), as a waiting sit's is; without it, the town's.
pub fn step(
    b: &mut Bodies,
    now: Micros,
    world: Option<&replica::tree::Tree>,
) -> Vec<(Moved, Vec3)> {
    let (approaches, asked) = approaches(b, now);
    let changed = b.slots.changes();
    // A climb out of a seat (E11d) is seen as the body's own motion; its record is not kept here.
    let _ = b.slots.climbs();
    let (takes, mut staged) = b.town.with_ground(|tree, ground| {
        let w = World {
            ground,
            slots: &b.slots,
            approaches: &approaches,
            closed: &b.closed,
            // #9020: the town's tree is its ground's; a closed container is a node of the world's.
            tree: world.unwrap_or(tree),
        };
        // #9143: a line for a role has room when fewer hold the role's link than it takes, and, where the thing has
        // places, one of them is free. Read from the world's tree each tick for the things that have such a line
        // (none, in most worlds): a link's end is written by many paths, and each of them is seen here. A body of
        // the line that holds the role has taken it by its own act: its order is done.
        let roles = b.orders.role_lines();
        // Whose entry an end is goes by what may be named now (#9076).
        b.orders.keep_own(&w);
        if let Some(tree) = world {
            for (thing, link) in b.orders.takings() {
                let held = holders(tree, thing, &link);
                if b.orders
                    .taker(thing)
                    .is_some_and(|(body, soul)| held.iter().any(|h| *h == body || Some(*h) == soul))
                {
                    b.orders.settled(thing);
                }
            }
            for (thing, link, most, free) in &roles {
                let held = holders(tree, *thing, link);
                for body in b.orders.line(*thing) {
                    let soul = b.orders.open(body).and_then(|o| match o.actor {
                        Actor::Soul(s) => Some(s),
                        _ => None,
                    });
                    if held.iter().any(|h| *h == body || Some(*h) == soul) {
                        let c = &mut b.runner.controller;
                        b.orders.end_by(c, &w, body, sim::orders::DONE, now);
                    }
                }
                let room = u64::try_from(held.len()).unwrap_or(u64::MAX) < *most
                    && (b.slots.place(*thing).is_none() || available(&b.slots, *thing));
                if room && !*free {
                    b.orders.freed(&w, *thing);
                } else if !room && *free {
                    b.orders.taken(&w, *thing);
                }
            }
        }
        for slot in changed {
            if roles.iter().any(|(t, ..)| *t == slot) {
                continue;
            }
            if available(&b.slots, slot) {
                b.orders.freed(&w, slot);
            } else if no_ground_at_all(&b.slots, slot) {
                // #8871: nobody can stand at any place of it now: each in its line is told so, not left to wait.
                // One that ends by the rule of sitting there directly ends by that (`stage`, #3915).
                for body in b.orders.line(slot) {
                    if b.orders.unseen(&w, body).is_some() {
                        continue;
                    }
                    // #11559: by the name a sit there is refused by (its thing has fallen over, or no ground).
                    let why = b.slots.ground_refused(body, slot, None);
                    let name = why.map_or(sim::slots::PLACE_NO_GROUND, |e| e.name);
                    let c = &mut b.runner.controller;
                    b.orders.end_by(c, &w, body, name, now);
                }
            } else {
                b.orders.taken(&w, slot);
            }
        }
        b.orders.stage(&mut b.runner.controller, &w, now)
    });
    let followers = staged
        .controls
        .iter()
        .filter_map(|(body, _, _)| {
            matches!(
                &b.orders.open(*body)?.what,
                sim::orders::What::Follow { .. }
            )
            .then_some(*body)
        })
        .collect();
    for (_, refusal) in b
        .runner
        .guard_order_inputs(&mut b.town, &followers, &mut staged)
    {
        eprintln!("worldd: standing follow input refused: {refusal}");
    }
    b.orders.finish(&mut b.runner.controller, &staged, now);
    for t in takes {
        let actor = b
            .orders
            .log
            .iter()
            .rev()
            .find(|e| e.envelope.cause == replica::effects::Cause::Intent(t.intent))
            .map(|e| e.envelope.actor)
            .unwrap_or(Actor::World);
        let ask = if t.act.as_str().ends_with(":lie") {
            Ask::Lie { thing: t.slot }
        } else {
            Ask::Sit { thing: t.slot }
        };
        // Takes pass through the same reach, ownership, admission and move path as an ordinary sit.
        let _ = b.start_own(vec![(
            t.intent,
            Asked {
                body: t.body,
                actor,
                ask,
                fallbacks: Vec::new(),
            },
        )]);
    }
    asked
}

/// Restore the accepted order records in log order, after the bodies and seats have been restored.
pub fn resume(b: &mut Bodies, parts: &[Part], now: Micros) -> R<()> {
    b.town.with_ground(|tree, ground| {
        let w = World {
            ground,
            slots: &b.slots,
            approaches: &BTreeMap::new(),
            closed: &b.closed,
            // The town's tree: nothing here asks the closed kinds' rule (no wait, make-way or take is written).
            tree,
        };
        b.orders.resume(&mut b.runner.controller, &w, parts, now)?;
        let slots: std::collections::BTreeSet<Id> = b
            .runner
            .controller
            .ids()
            .filter_map(|body| match &b.orders.open(body)?.what {
                sim::orders::What::Queue { slot, .. } => Some(*slot),
                _ => None,
            })
            .collect();
        for slot in slots {
            if !b.orders.role_lines().iter().any(|(t, ..)| *t == slot) && available(&b.slots, slot)
            {
                b.orders.freed(&w, slot);
            }
        }
        Ok(())
    })
}

/// Pauses `body`'s follow along a trail while the world walks it after its leader (#7183, [`crate::follow_walks`]).
pub fn pause(b: &mut Bodies, body: Id) -> bool {
    b.orders.pause(&mut b.runner.controller, body)
}

/// Takes `body`'s paused follow up again from where it stands (#7183).
pub fn unpause(b: &mut Bodies, body: Id) -> R<()> {
    b.orders.unpause(&mut b.runner.controller, body)
}

/// Ends `body`'s open order by `reason`, written as its `souls:order-ended` (#7183: a follow whose walk after its
/// leader was refused or ended short, by the walk's own reason).
pub fn end(b: &mut Bodies, body: Id, reason: &str, now: Micros) {
    b.town.with_ground(|tree, ground| {
        let w = World {
            ground,
            slots: &b.slots,
            approaches: &BTreeMap::new(),
            closed: &b.closed,
            // The town's tree: nothing here asks the closed kinds' rule (no wait, make-way or take is written).
            tree,
        };
        b.orders
            .end_by(&mut b.runner.controller, &w, body, reason, now);
    });
}
