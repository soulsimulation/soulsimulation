//! #9470: a body the world says holds a standing part is at that part.
//!
//! A crew's holds on a part in its place ([`grips::HELD`]) name who holds it, and B18 (`sim::structure`) counts those
//! named. A holder's hands are its crew's but its legs are its own, so its walk could take it off while it was still
//! counted, and the part stood held by nobody. Two rules, for any part of any assembly:
//!
//! - **One who goes out of reach holds nothing.** Its hold ends as its walk begins (`souls:carry-grips` names who
//!   still holds) and is taken again when its walk ends in reach ([`Engine::walk_ends_hold`]); ended anywhere else, it
//!   is told that it holds nothing and who does (`souls:hold-out-of-reach`). It stays a member of its crew.
//! - **One the part needs does not go.** Where B18 would refuse the part without it, a walk or another act that would
//!   take it out of reach is refused `in-a-crew`, naming who else is in the crew, how far off, and what it can do. The
//!   world never lays the part down or lets go for it: that is its own `activity:leave`.
//!
//! One that stands out of reach already and is needed all the same (a restart placed it elsewhere) walks back: only a
//! walk that ends out of reach is stopped.
//!
//! A small step that keeps its hands on the part is nobody's business but its own. A crew whose part is in its hands
//! or on a track is left to its own steps ([`Engine::bound`]).
use super::{Engine, body_class, holding_stance, holds_on, param_point, refusal, stance_reaches};
use crate::bodies::Bodies;
use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Refusal, Rest};
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::show;
use sim::activity::carry::GRIP_REACH;
use sim::activity::carry::grips::{self, Hold, Holds};
use sim::controller::Controller;
use sim::spots::{REACH_PITCH, flat, kept_by_standing};
use sim::walk::town::Town;
use std::collections::BTreeMap;

/// Whether a body at `at`, going on by `line`, on node `node` (µm), keeps both hands of `hold` on `part`.
fn in_reach(tree: &Tree, part: Id, hold: &Hold, node: Id, at: Vec3, line: &[Vec3]) -> bool {
    let hands = || {
        let x = holding_stance::part_pose(tree, part, node)?;
        Some([x.point(hold.hands[0]).ok()?, x.point(hold.hands[1]).ok()?])
    };
    hands().is_some_and(|h| stance_reaches(at, line, h))
}

/// Where `body`'s walk goes: the node, and the place it was granted there or else the point it asked for.
fn walks_to(b: &Bodies, body: Id) -> Option<(Id, Vec3)> {
    let (t, _) = b.runner.asks.get(&body)?;
    let granted = b.runner.granted.get(&body).copied();
    Some((t.node, granted.unwrap_or_else(|| t.point())))
}

/// How far `b` is from `a` along the ground, µm.
fn away(a: Vec3, b: Vec3) -> i64 {
    let (dx, dz) = (i128::from(a.x - b.x), i128::from(a.z - b.z));
    i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX)
}

/// Where on `ground` a body out of reach of `hands` (µm there) is told to stand to take them: `at`, its own place at
/// that end, when a walk of its may end there; else the nearest point to it that is clear, on ground its walk leads
/// to and still in reach of both hands with a walk's own rounding at its end ([`skills::route::AT_SPOT`]), the
/// nearer to the body of two as near. `own`: whether a point is on the hands' side of the part. With none, `at`, and
/// the body standing nearest it of those that keep it. A body that moves keeps nothing. Map lookups only.
pub(super) fn hold_from(
    (c, town): (&Controller, &Town),
    (body, ground): (Id, Id),
    at: Vec3,
    hands: [Vec3; 2],
    own: &dyn Fn(Vec3) -> bool,
) -> (Vec3, Option<Id>) {
    let Some(m) = c.body(body) else {
        return (at, None);
    };
    let size = body_class(c, body);
    let still: Vec<_> = c
        .bodies()
        .filter(|o| {
            o.id != body
                && o.pose.frame.node == ground
                && o.pose.frame.slot.is_none()
                && !c.carried(o.id)
                && o.linear == Vec3::ZERO
        })
        .map(|o| (o.id, o.pose.position, body_class(c, o.id)))
        .collect();
    let keeper = |q: Vec3, fine: bool| {
        still
            .iter()
            .filter(|(_, w, s)| kept_by_standing(size, q, fine, *s, *w))
            .min_by_key(|(id, w, _)| (flat(*w, q), *id))
            .map(|(id, ..)| *id)
    };
    let spot = |p: Vec3| town.walk_spot(m, ground, p);
    // The map's own points are whole mm.
    let there = spot(at).filter(|q| flat(*q, at) <= 2_000);
    if there.is_some_and(|q| keeper(q, false).is_none()) {
        return (at, None);
    }
    let most = GRIP_REACH - skills::route::AT_SPOT;
    for k in 1..=2 * GRIP_REACH / REACH_PITCH {
        let n = 6_283 * k / 1_000;
        let near = (0..n)
            .filter_map(|j| {
                let turn = Quat::from_yaw_mdeg(j * 360_000 / n).ok()?;
                let off = turn.rotate(Vec3::new(0, 0, k * REACH_PITCH)).ok()?;
                spot(Vec3::new(at.x + off.x, at.y, at.z + off.z))
            })
            .filter(|q| hands.iter().all(|h| flat(*q, *h) <= most) && own(*q))
            .filter(|q| keeper(*q, true).is_none())
            .min_by_key(|q| flat(*q, m.pose.position));
        if let Some(q) = near {
            return (q, None);
        }
    }
    (at, keeper(at, there.is_none()))
}

impl Engine {
    /// The holds of crew `a` on a part standing in its place.
    fn holds_standing(&self, tree: &Tree, a: Id) -> Option<Holds> {
        let h = holds_on(tree, a).filter(|h| h.phase == grips::HELD)?;
        let part = tree.handle(h.load).and_then(|n| tree.node(n))?;
        (part.slot().is_some() && part.parent() != Some(a)).then_some(h)
    }

    /// Whether `hold`'s body, a member of crew `a` with no step of its crew's under way, is out of reach of its hands
    /// on `part`, or on its way out: its walk's place is out of reach, or its next step is (a way round something).
    fn goes_off(&self, tree: &Tree, b: &Bodies, a: Id, part: Id, hold: &Hold) -> bool {
        let body = hold.body;
        let Some(m) = b.runner.controller.body(body) else {
            return false;
        };
        let (node, at) = (m.pose.frame.node, m.pose.position);
        // One seated beside its part keeps its place there; one that goes to a seat is judged by its walk.
        if m.pose.frame.slot.is_some() || !self.member(a, body) || self.loaded_crew(body).is_some()
        {
            return false;
        }
        if !in_reach(tree, part, hold, node, at, &[]) {
            return true;
        }
        if !b.runner.running(body) {
            return false;
        }
        let goal = walks_to(b, body);
        if goal.is_some_and(|(n, p)| !in_reach(tree, part, hold, n, p, &[])) {
            return true;
        }
        let ahead = |v: i64| {
            let d = i128::from(v) * i128::from(b.runner.tick) / 1_000_000;
            i64::try_from(d).unwrap_or(0)
        };
        let next = Vec3::new(at.x + ahead(m.linear.x), at.y, at.z + ahead(m.linear.z));
        let arrives = goal.is_some_and(|(n, p)| n == node && away(at, p) <= away(at, next));
        !arrives && !in_reach(tree, part, hold, node, next, &[])
    }

    /// `h` without `body`, written on crew `a`'s node at `now` as the world's: what a holder going leaves.
    fn without(h: &Holds, body: Id, now: Micros) -> Holds {
        let mut left = h.clone();
        left.holds.retain(|k| k.body != body);
        left.since = now;
        left
    }

    /// Whether B18 lets the part of `h` stand with `body` no longer among crew `a`'s holders.
    fn stands_without(&self, tree: &Tree, a: Id, h: &Holds, body: Id) -> bool {
        let (Some(asm), Some(n)) = (self.asm.as_ref(), tree.handle(a).and_then(|n| tree.node(n)))
        else {
            return true;
        };
        let Ok(fields) = Self::without(h, body, h.since).fields(a) else {
            return true;
        };
        let written = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: h.since,
                cause: Cause::World,
                actor: Actor::World,
                audience: n.audience(),
                node: a,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node: a,
                    field: grips::F_GRIPS,
                    to: Value::Map(fields),
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        asm.structure().check(tree, &[written]).is_ok()
    }

    /// Why `body`, whose hold crew `a`'s part needs, stays: who else is in its crew, where, and what `body` can do.
    fn needed(&self, tree: &Tree, c: &Controller, a: Id, h: &Holds, body: Id) -> Refusal {
        let half = self.half_width(tree, h.load).map_or(0, |v| v.x);
        // How far a member stands from the nearer end of the part.
        let off = |b: Id| {
            let m = c.body(b)?;
            let x = holding_stance::part_pose(tree, h.load, m.pose.frame.node)?;
            [-half, half]
                .into_iter()
                .filter_map(|e| x.point(Vec3::new(e, 0, 0)).ok())
                .map(|p| away(p, m.pose.position))
                .min()
        };
        let others = self.activities.members(a).unwrap_or_default().iter();
        let (mut held, mut apart) = (Vec::new(), Vec::new());
        for b in others.map(|m| m.body).filter(|b| *b != body) {
            let far = off(b).unwrap_or(i64::MAX);
            match h.holds.iter().any(|k| k.body == b) {
                true => held.push((far, b)),
                false => apart.push((far, b)),
            }
        }
        apart.sort();
        let (who, crew, part) = (show(body), show(a), show(h.load));
        let stands = |(far, b): &(i64, Id)| match *far {
            _ if self.let_go.contains(b) => format!("{} is walking off", show(*b)),
            i64::MAX => format!("{} is not near it", show(*b)),
            f => format!(
                "{} is {}.{} m from it",
                show(*b),
                f / 1_000_000,
                f / 100_000 % 10
            ),
        };
        let mut said = match held.first() {
            Some((_, y)) => format!("{part} stands only while {who} and {} hold it", show(*y)),
            None => format!("{part} stands only while held, and only {who} holds it"),
        };
        let next = match apart.first() {
            Some(x) => {
                said = format!("{said}; {}", stands(x));
                // The other may be waiting for the very place this one stands in: a step within reach is free.
                format!(
                    "wait until {} is back in reach, or step aside where you still reach it",
                    show(x.1)
                )
            }
            None => format!("another Soul joins (activity:join {crew}) and takes hold"),
        };
        refusal(
            "in-a-crew",
            format!("{said}; next: {next}, or leave (activity:leave {crew})"),
        )
    }

    /// What an intent of `body` (`verb` at `target`, `params`) is refused as it is asked, when `body` holds a standing
    /// part that needs it and the act would take it out of reach of that part: a walk to a point, a seat or a bed out
    /// of reach, or an order that gives its legs to where another goes. An act whose place is known only as it starts
    /// is judged then ([`Engine::holders_there`]).
    pub fn holder_stays(
        &self,
        live: &Tree,
        c: &Controller,
        body: Id,
        verb: &str,
        target: Option<Id>,
        params: &BTreeMap<u64, Value>,
    ) -> Option<Refusal> {
        let form = replica::move_check::form(verb);
        let follows = matches!(verb, "souls:follow" | "souls:queue");
        if !follows && !matches!(form, Some("walk" | "sit" | "lie")) {
            return None;
        }
        let (a, h) = self
            .activities
            .memberships()
            .filter(|(_, _, ms)| ms.iter().any(|m| m.body == body))
            .find_map(|(a, _, _)| {
                let h = self.holds_standing(live, a)?;
                h.holds.iter().any(|k| k.body == body).then_some((a, h))
            })?;
        let hold = h.holds.iter().find(|k| k.body == body)?;
        let near = |p: Vec3| target.is_some_and(|t| in_reach(live, h.load, hold, t, p, &[]));
        let keeps = match form {
            _ if follows => false,
            Some("walk") => match param_point(params, 1, "walk") {
                Ok(Some(p)) if target.is_some() => near(p),
                _ => return None,
            },
            _ => {
                let thing = target.and_then(|t| live.handle(t))?;
                let places =
                    sim::ground::scene::slot_points(live, thing, thing).unwrap_or_default();
                match places.is_empty() {
                    true => near(Vec3::new(0, 0, 0)),
                    false => places.into_iter().any(|(_, p)| near(p)),
                }
            }
        };
        (!keeps && !self.stands_without(live, a, &h, body))
            .then(|| self.needed(live, c, a, &h, body))
    }

    /// Once a tick, after the tick's walks have started and before any of them takes a step: each body whose hold on a
    /// standing part would no longer be true ([`Engine::goes_off`]) loses it, or, where the part needs it, is returned
    /// with why it stays, for its walk to be stopped. One after another, so of two that go at once the second is
    /// judged with the first gone. One out of reach already goes first. The entries wait in [`Engine::out`].
    pub fn holders_there(&mut self, live: &Tree, b: &Bodies, now: Micros) -> Vec<(Id, Refusal)> {
        // One whose hold ended as it went has stopped: its hold is taken again, or it is told that it has none.
        let stopped: Vec<Id> = self
            .let_go
            .iter()
            .copied()
            .filter(|x| !b.runner.running(*x))
            .collect();
        for x in stopped {
            self.walk_ended(x);
        }
        let mut off: Vec<(bool, Id, Id)> = Vec::new();
        for a in self.activities.ids() {
            let Some(h) = self.holds_standing(live, a) else {
                continue;
            };
            for k in h
                .holds
                .iter()
                .filter(|k| self.goes_off(live, b, a, h.load, k))
            {
                let there = b.runner.controller.body(k.body).is_some_and(|m| {
                    in_reach(live, h.load, k, m.pose.frame.node, m.pose.position, &[])
                });
                // One out of reach that its part needs keeps its hold: standing, or on its way back, nothing is
                // written and nothing is stopped.
                let back = || {
                    !b.runner.running(k.body)
                        || walks_to(b, k.body)
                            .is_some_and(|(n, p)| in_reach(live, h.load, k, n, p, &[]))
                };
                if !there && back() && !self.stands_without(live, a, &h, k.body) {
                    continue;
                }
                off.push((there, a, k.body));
            }
        }
        if off.is_empty() {
            return Vec::new();
        }
        off.sort_by_key(|(there, ..)| *there);
        // What this tick has written so far, a hold let go of or a leave among it.
        let Ok(mut tree) = self.member_tree(live) else {
            return Vec::new();
        };
        let mut stays = Vec::new();
        for (_, a, body) in off {
            let Some(h) = self
                .holds_standing(&tree, a)
                .filter(|h| h.holds.iter().any(|k| k.body == body))
            else {
                continue;
            };
            if !self.stands_without(&tree, a, &h, body) {
                stays.push((body, self.needed(&tree, &b.runner.controller, a, &h, body)));
                continue;
            }
            self.activities.next = tree.next();
            let left = Self::without(&h, body, now);
            let by = (now, Actor::World, Cause::World);
            match self.activities.carry_grips(&mut tree, a, &left, by) {
                Ok(()) => {
                    self.collect(None);
                    self.let_go.insert(body);
                }
                Err(r) => eprintln!("worldd: {}'s hold was not let go: {r}", show(body)),
            }
        }
        stays
    }
}
