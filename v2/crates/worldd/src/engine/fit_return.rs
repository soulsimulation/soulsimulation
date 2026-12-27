//! A refused step on the return of an explicit put keeps the original order,
//! clocks and hands. A long stop can end only straight below the held pose.
use super::wait_told::Told;
use super::*;
use crate::assembly::{Assembly, STALLED_CLEARABLE, Setting, Stated as Wait};
use sim::walk::town::Town;

pub(super) const HELD: &str = "souls:way-back-held";
fn egress() -> Refusal {
    wait("the landing would block a way out. Clear the landing or the way back")
}
fn wait(detail: &str) -> Refusal {
    refusal("part.way-back-held", detail)
}

fn missing_position() -> Refusal {
    wait("the landing needs current body positions. Restore the footing or clear the way back")
}

fn check_reach(carriers: &[crate::assembly::Carrier], at: (Vec3, replica::pose::Quat)) -> R<()> {
    crate::assembly::out_of_reach(carriers, at).map_err(|_| missing_grip())
}
fn missing_grip() -> Refusal {
    wait("the carriers must stay at their grips. Clear the way back")
}

/// Only the installations for this particular return may be stopped. A
/// replacement by the same activity gets another generation.
pub(super) fn walk(
    asm: Option<&mut Assembly>,
    c: &mut Controller,
    a: Id,
    body: Id,
    track: sim::controller::Track,
) -> R<()> {
    let Some(s) = asm.and_then(|asm| asm.explicit_return(a)) else {
        return c.carry_on(body, track);
    };
    c.carry_for_activity(body, a, track)?;
    if let Some(n) = c.activity_track_generation(body, a) {
        s.returning_walks.insert(body, n);
    }
    Ok(())
}

/// What a look for a place beside a load asks once for all its places (#8109): neither the world nor who is in the
/// controller changes in it. Of one ground, one tree and one time.
#[derive(Default)]
pub(super) struct Around {
    missing: std::cell::OnceCell<bool>,
    standing: std::cell::OnceCell<Option<Vec<crate::setdown::Standing>>>,
}

impl Around {
    /// [`Engine::body_missing`].
    fn missing(&self, e: &Engine, tree: &Tree, c: &Controller, ground: Id) -> bool {
        let of = |t: &Tree| e.body_missing(t, c, ground);
        let missing = *self.missing.get_or_init(|| of(tree));
        debug_assert_eq!(missing, of(&tree.frozen()));
        missing
    }

    /// [`crate::setdown::bodies_on`], none where it cannot be said.
    pub(super) fn standing(
        &self,
        tree: &Tree,
        with: (&replica::rules::json::Value, Micros),
        c: &Controller,
        ground: Id,
    ) -> Option<&[crate::setdown::Standing]> {
        let of = || crate::setdown::bodies_on(tree, with, c, ground).ok();
        let standing = self.standing.get_or_init(of);
        debug_assert!(*standing == of());
        standing.as_deref()
    }
}

impl Engine {
    /// Check the return of an explicit fit and a level offset with
    /// one remaining carrier, or with everybody's hands off it however
    /// many held it (#9142), including the live pose at commit.
    pub(super) fn release_descent_clear(
        &self,
        live: &Tree,
        carry: &Carry,
        controller: Option<&Controller>,
        now: Micros,
        shift: i64,
    ) -> R<()> {
        let Some(h) = carry.hoist else { return Ok(()) };
        if h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN) {
            return match self.pickup_blockers(
                live,
                carry,
                controller.ok_or_else(missing_position)?,
                now,
                shift,
            ) {
                Ok(v) if v.is_empty() => Ok(()),
                _ => Err(refusal(
                    replica::edit::BURIES,
                    "the lift needs clear ground and its original support to return",
                )),
            };
        }
        if h.phase == sim::activity::carry::Phase::Release(HELD) {
            let c = controller.ok_or_else(missing_position)?;
            return self.physical_descent_clear(live, carry, c, now, shift);
        }
        if h.clock.offset_release
            && h.from.1 == h.to.1
            && matches!(h.at.1.parts(), [_, 0, _, 0])
            && holds_on(live, carry.activity).is_some_and(|v| {
                v.load == carry.board
                    && (v.phase == grips::RELEASED || v.phase == grips::CARRY && v.holds.len() == 1)
            })
        {
            let blocked = || {
                refusal(
                    replica::edit::BURIES,
                    "the offset lowering needs clear ground and current body positions",
                )
            };
            let c = controller.ok_or_else(blocked)?;
            self.physical_descent_clear(live, carry, c, now, shift)
                .map_err(|_| blocked())?;
            let points = self.slot_points();
            let places = carry_room::places_at(live, c, Some(&*points), now);
            if !carry_room::offset_free(
                live,
                c,
                carry,
                &places,
                self.offset_contacts.get(&carry.activity),
            ) {
                return Err(blocked());
            }
        }
        Ok(())
    }

    /// Who is in the way of `carry` when [`Engine::release_descent_clear`] refused it, moved by `shift` (#9563). Nobody
    /// when it was refused for something else.
    pub(super) fn in_way_of_release(
        &self,
        live: &Tree,
        carry: &Carry,
        c: &Controller,
        now: Micros,
        shift: i64,
    ) -> Vec<Id> {
        let back = sim::activity::carry::Phase::Release(LIFT_RETURN);
        let found = match carry.hoist.is_some_and(|h| h.phase == back) {
            true => self.pickup_blockers(live, carry, c, now, shift),
            false => self.physical_blockers(live, carry, c, now, shift),
        };
        found.unwrap_or_default()
    }

    /// Even a beam too low to cut the walking map must miss every
    /// body down to the feet. Include the released material itself.
    pub(super) fn physical_descent_clear(
        &self,
        live: &Tree,
        carry: &Carry,
        c: &Controller,
        now: Micros,
        shift: i64,
    ) -> R<()> {
        if self
            .physical_blockers(live, carry, c, now, shift)?
            .is_empty()
        {
            Ok(())
        } else {
            Err(wait(
                "someone is below the part. Clear the landing or the way back",
            ))
        }
    }

    /// An interrupted pickup goes back to its source. There is no
    /// ordinary release outline or alternative landing for this track.
    pub(super) fn reverse_lift(
        &self,
        tree: &Tree,
        c: &Controller,
        carry: &Carry,
        now: Micros,
    ) -> R<BTreeSet<Id>> {
        if !self.judges || !carry.lifting() || !carry.back {
            return Err(refusal(
                "carry.landing-state",
                "the pickup needs a verified return",
            ));
        }
        let mut plan = carry.planning_copy();
        plan.release(tree, now, carry.ground, None, LIFT_RETURN)?;
        plan.check_box_current(tree)?;
        let blocked = self.pickup_blockers(tree, &plan, c, now, 0)?;
        if blocked.is_empty() {
            let (fixed, _) = fixed_seated(tree, &self.loads, carry.ground)
                .map_err(|_| refusal("carry-geometry", "ground unavailable"))?;
            if plan.descent_change(&fixed)? != 0 {
                return Err(refusal("carry.unbalanced", "restore the pickup support"));
            }
        }
        Ok(blocked.into_iter().collect())
    }

    pub(super) fn keep_lift(
        &mut self,
        tree: &mut Tree,
        carry: Carry,
        rule: &'static str,
        by: (Micros, Actor, Cause),
    ) -> Option<Carry> {
        let (a, board) = (carry.activity, carry.board);
        self.carries.insert(a, carry);
        self.kept.insert(a, (LIFT_RETURN, None));
        self.no_break_off(a);
        self.say_waiting(
            tree,
            (a, board),
            (rule, LIFT_RETURN),
            (None, None),
            BTreeSet::new(),
            by,
        );
        None
    }

    /// Reuse the full body and material check. Only a cancelled pickup
    /// returning to the unchanged source may retain its original contacts.
    pub(super) fn pickup_blockers(
        &self,
        live: &Tree,
        carry: &Carry,
        c: &Controller,
        now: Micros,
        shift: i64,
    ) -> R<Vec<Id>> {
        let h = carry.hoist.ok_or_else(missing_position)?;
        if h.at.1 != h.to.1
            || h.at.0.x != h.to.0.x
            || h.at.0.z != h.to.0.z
            || shift != 0
            || h.at.0.y < h.to.0.y
        {
            return Err(missing_position());
        }
        let a = carry.activity;
        let slot = live
            .handle(carry.board)
            .and_then(|i| live.node(i))
            .filter(|n| n.parent() == Some(a))
            .and_then(|n| n.place())
            .ok_or_else(missing_position)?;
        let world = |at: (Vec3, replica::pose::Quat)| {
            Some((
                at.0.plus(at.1.rotate(slot.position).ok()?).ok()?,
                at.1.then(slot.orientation).ok()?,
            ))
        };
        let start = world(h.at).ok_or_else(missing_position)?;
        let rest = (h.rest.1, h.rest.2);
        if world(h.to) != Some(rest) {
            return Err(missing_position());
        }
        // The only changing coordinate is height. Every intermediate
        // contact is between the two endpoints at the very same x,z.
        // Check both the crew frame and the actual load attachment.
        let holds = holds_on(live, a)
            .filter(|v| v.load == carry.board && v.phase == grips::LIFT && !v.holds.is_empty())
            .ok_or_else(missing_grip)?;
        let contacts = self.contact_carriers(live, carry.ground, a, &holds, |body| {
            c.build(body).map_or(i64::MIN, sim::slots::standing_reach)
        });
        if contacts.len() != holds.holds.len()
            || !self.activities.members(a).is_some_and(|m| {
                m.len() == holds.holds.len() && m.iter().all(|b| holds.of(b.body).is_some())
            })
        {
            return Err(missing_grip());
        }
        for (_, mut hand) in contacts {
            let id = hand.body;
            let held = holds.of(id).ok_or_else(missing_grip)?;
            if !stands_to_hold(c, id)
                || self.activities.holder(id) != Some(a)
                || !sim::slots::hands::on_load(live, id).is_some_and(|v| {
                    v.load == carry.board && v.activity == a && v.hands == held.needs()
                })
            {
                return Err(missing_grip());
            }
            hand.feet = stands_on(live, c, carry.ground, id)?;
            hand.more = reach_more(c, id);
            let actual = if hand.hands.is_some() {
                held.hands
            } else {
                [held.middle(); 2]
            };
            hand.hands = Some(hand.hands.unwrap_or([hand.grip; 2]));
            check_reach(&[hand], h.at)?;
            check_reach(&[hand], h.to)?;
            hand.hands = Some(actual);
            check_reach(&[hand], start)?;
            check_reach(&[hand], rest)?;
        }
        let mut blocked = self.physical_blockers(live, carry, c, now, shift)?;
        if !blocked.is_empty()
            && let Some(original) = self.lift_contacts.get(&carry.activity)
            && original.current(self, live, c, carry)
        {
            blocked.retain(|id| !original.held_by(*id));
        }
        Ok(blocked)
    }

    pub(super) fn physical_blockers(
        &self,
        live: &Tree,
        carry: &Carry,
        c: &Controller,
        now: Micros,
        shift: i64,
    ) -> R<Vec<Id>> {
        self.blockers_about(&Around::default(), live, carry, c, now, shift)
    }

    /// [`Engine::physical_blockers`], where `around` is of the carry's ground, `live`, `c` and `now`.
    pub(super) fn blockers_about(
        &self,
        around: &Around,
        live: &Tree,
        carry: &Carry,
        c: &Controller,
        now: Micros,
        shift: i64,
    ) -> R<Vec<Id>> {
        let h = carry.hoist.ok_or_else(missing_position)?;
        if h.rest.0 != carry.ground || around.missing(self, live, c, carry.ground) {
            return Err(missing_position());
        }
        let (ring, [y0, y1]) = carry.lowering_outline(h.to, 0)?;
        let declared = replica::kinds::solid::Solid { ring, y0, y1 };
        let node = live
            .handle(carry.board)
            .and_then(|id| live.node(id))
            .ok_or_else(missing_position)?;
        let mut solids = replica::kinds::solid::now(node.fields(), h.rest.1, h.rest.2)
            .map_err(|_| missing_position())?;
        if !solids.contains(&declared) {
            solids.push(declared);
        }
        for q in &mut solids {
            q.y0 = q.y0.checked_add(shift).ok_or_else(missing_position)?;
            q.y1 = q.y1.checked_add(shift).ok_or_else(missing_position)?;
        }
        // All boxes translate together. Read each body at this instant
        // once, then test it against every physical box and the load.
        let rise = (h.at.0.y - h.to.0.y - shift).max(0);
        around
            .standing(live, (&self.entries, now), c, carry.ground)
            .and_then(|standing| crate::setdown::blockers_among(standing, &solids, rise).ok())
            .ok_or_else(missing_position)
    }

    /// A body can enter while a checked landing is in flight. Drop
    /// that proposal alone and let the original lowering say why.
    pub(crate) fn fit_landing_occupied(
        &mut self,
        live: &Tree,
        r: &crate::assembly::Ready,
        controller: Option<&Controller>,
        now: Micros,
    ) -> bool {
        if self
            .carry_landings
            .get(&r.activity)
            .is_some_and(|(carry, _)| {
                self.release_descent_clear(live, carry, controller, now, 0)
                    .is_err()
            })
        {
            self.resume_landing(r);
            return true;
        }
        false
    }

    /// The only prior proof a forced retirement may use is the successful
    /// probe for this exact lowering. A mere proposal is never sufficient.
    pub(super) fn promote_return(&mut self, carry: &Carry, fit: (Id, Micros)) {
        if let Some(probes) = self.probes.get_mut(&carry.activity) {
            let mut promoted = false;
            for p in probes.iter_mut().rev() {
                if !promoted
                    && p.fit == Some(fit)
                    && p.board == carry.board
                    && carry.hoist.is_some_and(|h| h.rest == p.rest)
                    && matches!(p.answer, Some((_, Ok(()))))
                {
                    p.fit = None;
                    promoted = true;
                } else {
                    p.proof = None;
                }
            }
        }
    }

    /// A pending request still owns its checker slot through its callback.
    /// Discard finished verdicts on progress or termination, including if no
    /// notice was published. A successful lowering can retain its prior proof.
    pub(super) fn expire_return_probes(&mut self) {
        let asm = &self.asm;
        self.probes.retain(|a, probes| {
            probes.retain(|p| {
                p.fit.is_none()
                    || p.answer.is_none()
                    || p.fit == asm.as_ref().and_then(|s| s.paused_fit(*a))
            });
            !probes.is_empty()
        })
    }

    pub(super) fn blocked_returns(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        slots: &Slots,
        town: &Town,
        now: Micros,
    ) {
        let Some(asm) = self.asm.as_ref() else { return };
        let mut stale = self.return_said.keys().copied().collect::<BTreeSet<_>>();
        let due: Vec<_> = asm
            .fitting()
            .filter_map(|(a, s)| {
                let (since, why) = s.refused_return.as_ref()?;
                let elapsed = now - *since;
                if elapsed < 10_000_000 {
                    return None;
                }
                stale.remove(&a);
                // A part put back by its crew, or handed between levels, is rested where it is, and so is one that the
                // world moves for a build: its crew asked for nothing and is not to hold it for as long as somebody
                // stands there (#9142).
                let ends = s.explicit || s.handed() || steps::member_parent(tree, a).is_some();
                let check = elapsed >= STALLED_CLEARABLE && ends;
                if check && now < s.retry_rest {
                    return None;
                }
                Some((
                    a,
                    self.return_blocker(tree, a, why),
                    check.then(|| s.clone()),
                ))
            })
            .collect();
        for a in stale {
            self.return_notice(tree, a, now, None);
        }
        for (a, mut why, s) in due {
            if let Some(s) = s {
                // #9142: handed between levels, the part can be stopped where its crew does not reach it: nobody can
                // rest it there by hand, and it ends as one that nobody holds.
                if !(s.explicit && (!s.handed() || self.crew_has_it(tree, c, slots, a, &s))) {
                    self.way_let_down(tree, c, a, now);
                    // Down on the ground it is taken up once more and carried to where it lay: near the build it is in
                    // the others' way. Not while whoever stopped it is still there, and where it fails too it stays:
                    // it is held over nobody.
                    let stopped = s.refused_return.as_ref().and_then(|(_, w)| w.tested);
                    let by = match stopped {
                        Some(sim::activity::Tested::Body(who)) => {
                            steps::stands_at(tree, &self.entries, c, who, now).map(|at| (who, at))
                        }
                        _ => None,
                    };
                    let tries = self.lay_tries.entry(a).or_default();
                    tries.taken_on = tries.taken_on.max(steps::TAKEN_ON - 1);
                    tries.kept_by = by;
                    self.return_notice(tree, a, now, None);
                    continue;
                }
                match self.rest_return(tree, c, slots, town, now, a, &s) {
                    Ok(true) => {
                        self.return_notice(tree, a, now, None);
                        continue;
                    }
                    Ok(false) => {
                        // A late verdict changes neither the order nor the grips.
                        // Keep reporting any change of the actual blocking body.
                        if self
                            .return_said
                            .get(&a)
                            .is_some_and(|r| r.0.refusal == egress())
                        {
                            continue;
                        }
                        if now - s.refused_return.as_ref().unwrap().0
                            < STALLED_CLEARABLE + PROBE_KEPT
                        {
                            self.return_notice(tree, a, now, Some(why));
                            continue;
                        }
                        why = Told::plain(wait(
                            "the landing is still awaiting a safety check. Clear the way back",
                        ));
                    }
                    Err(r) => {
                        if let Some(setting) =
                            self.asm.as_mut().and_then(|asm| asm.explicit_return(a))
                        {
                            setting.retry_rest = now + 250_000;
                        }
                        why = self.wait_told(tree, a, &r, None);
                    }
                }
            }
            self.return_notice(tree, a, now, Some(why));
        }
    }

    /// Never replay free text from a check. It can refer to an unread body,
    /// another carrier or the load. Name only the current obstruction, and only
    /// when everyone in crew `a` may see it (#9545): else it is somebody.
    fn return_blocker(&self, tree: &Tree, a: Id, why: &Wait) -> Told {
        use sim::activity::Tested;
        let unnamed =
            wait("the way back is blocked. Clear the path and check the carriers' footing");
        let told = self.wait_told(tree, a, &unnamed, why.tested);
        match told.tested {
            Some(
                Tested::Body(id)
                | Tested::AtRest {
                    thing: Some(id), ..
                },
            ) => Told {
                refusal: refusal(
                    why.refusal.name,
                    format!("{} is in the way. Clear the path back", show(id)),
                ),
                ..told
            },
            _ => told,
        }
    }

    fn return_notice(&mut self, tree: &mut Tree, a: Id, now: Micros, why: Option<Told>) {
        // Said again when a leave asked since waits for it too: its member is told so.
        let mut leaving: BTreeSet<Id> = self.leavers(tree, a).into_values().collect();
        match (&why, self.return_said.get(&a)) {
            (None, None) => return,
            (Some(why), Some((said, of))) if why == said && leaving.is_subset(of) => return,
            (None, Some((_, of))) => leaving = of.clone(),
            _ => {}
        }
        // A concurrent ordinary leave is parked without asking any step while
        // this return is busy. Don't overwrite an earlier holder leave notice.
        if self
            .leave_waits
            .iter()
            .any(|(id, x)| *x == a && self.leave_said.contains_key(id))
        {
            self.return_said.remove(&a);
            return;
        }
        let told = why.clone().unwrap_or_else(Told::over);
        match self.say_wait(tree, a, now, &told, &leaving, (false, None)) {
            Ok(()) => {
                if let Some(r) = why {
                    self.return_said.insert(a, (r, leaving));
                } else {
                    self.return_said.remove(&a);
                }
            }
            Err(r) => {
                eprintln!("worldd: a return wait could not be said: {r}");
                // #9142: that it is over is not tried again at every tick.
                if why.is_none() {
                    self.return_said.remove(&a);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rest_return(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        slots: &Slots,
        town: &Town,
        now: Micros,
        a: Id,
        s: &Setting,
    ) -> R<bool> {
        let changed =
            || wait("the held part or its ground changed. Restore it or clear the way back");
        let hands = missing_grip;
        let footing = || {
            wait(
                "a carrier cannot stop on the current ground. Restore the footing or clear the way back",
            )
        };
        let unsafe_rest =
            || wait("the part cannot rest safely here. Restore its support or clear the way back");
        let node = tree
            .handle(a)
            .and_then(|h| tree.node(h))
            .ok_or_else(changed)?;
        let p = node.place().ok_or_else(changed)?;
        let at = s.checked.1;
        // The tree can say the node in the parent frame. Never apply that
        // transform twice or round-trip via an approximate inverse.
        let frame = sim::activity::carry::node_frame(tree, a, s.ground);
        let expected = if let Some((parent, x)) = frame {
            (
                parent,
                x.point(at.0).map_err(|_| changed())?,
                x.rot.then(at.1).map_err(|_| changed())?,
            )
        } else {
            (s.ground, at.0, at.1)
        };
        if node.parent() != Some(expected.0)
            || (p.position, p.orientation) != (expected.1, expected.2)
        {
            return Err(changed());
        }
        let [_, x, _, z] = at.1.parts();
        if x != 0 || z != 0 {
            return Err(unsafe_rest());
        }
        let mut carry = Carry::new(
            a,
            s.part,
            s.ground,
            node.audience(),
            self.header.clone(),
            self.rules.clone(),
        );
        let (load, held, across) = self.set_held.get(&a).copied().ok_or_else(changed)?;
        let floor = s.start.0.y - load.carried;
        carry.load = load.at_height(at.0.y, floor);
        carry.held = held;
        carry.across = across;
        carry.span = s.span;
        carry.sides = self.set_sides.get(&a).cloned().unwrap_or_default();
        carry.check_released_box(tree, &self.entries, at.1);
        let h = holds_on(tree, a)
            .filter(|h| h.phase == grips::RETURN && h.load == s.part)
            .ok_or_else(hands)?;
        let members = self.activities.members(a).ok_or_else(hands)?;
        let ids = h.holds.iter().map(|h| h.body).collect::<BTreeSet<_>>();
        if ids.len() != h.holds.len()
            || (ids.len() as u64) < load.crew
            || ids.len() != members.len()
            || s.paths()
                .any(|w| c.carried(w.body) && !ids.contains(&w.body))
            || members.iter().any(|m| !ids.contains(&m.body))
        {
            return Err(hands());
        }
        let mut carriers = self.holds_reach(tree, slots, a, &h);
        if carriers.len() != ids.len() {
            return Err(hands());
        }
        let mut stops = Vec::new();
        for (_, hand) in &mut carriers {
            let body = hand.body;
            hand.feet = stands_on(tree, c, s.ground, body).map_err(|_| footing())?;
            if !stands_to_hold(c, body) || hand.feet.y != floor {
                return Err(footing());
            }
            let build = c.build(body).ok_or_else(footing)?;
            let surfaces = town.surfaces_for(build.size).ok_or_else(footing)?;
            let pose = c.body(body).ok_or_else(footing)?.pose;
            let on = surfaces.get(&pose.frame.node).ok_or_else(footing)?;
            if !on
                .place_built(body, pose.frame, pose.position, pose.orientation, build)
                .is_ok_and(|m| m.pose == pose)
            {
                return Err(footing());
            }
            if c.carried(body) {
                if c.activity_track_generation(body, a)
                    .is_none_or(|n| s.returning_walks.get(&body) != Some(&n))
                {
                    return Err(footing());
                }
                stops.push(
                    c.prepare_activity_track_cancel(body, a, surfaces)
                        .map_err(|_| footing())?
                        .ok_or_else(footing)?,
                );
            }
        }
        let carriers = carriers.into_iter().map(|(_, h)| h).collect::<Vec<_>>();
        check_reach(&carriers, at)?;
        let here = Some((at, Some(floor)));
        // There can only be one outstanding probe for this activity.
        // Avoid rebuilding the fixed scene while that check is out.
        if self.probe_out(a) {
            return Ok(false);
        }
        let (fixed, _) = fixed_seated(tree, &self.loads, s.ground).map_err(|_| unsafe_rest())?;
        if !carry.release_borne(&fixed, here) {
            return Err(unsafe_rest());
        }
        if !self.release_onto(c, tree, &carry, Some(at), now).is_empty() {
            return Err(wait(
                "someone is below the part. Clear the landing or the way back",
            ));
        }
        // Pure translation, unchanged stances. The two endpoints bound every
        // intermediate contact. Check the lowest possible point too, in case
        // a support is removed after the descent starts.
        check_reach(&carriers, (Vec3::new(at.0.x, floor, at.0.z), at.1))?;
        let fit = (s.by.0, s.refused_return.as_ref().ok_or_else(changed)?.0);
        match self
            .judge_rest(tree, &carry, now, Some(fit), |engine, p, t| {
                p.release(t, now, s.ground, here, HELD)?;
                if p.lowering()
                    && p.hoist.is_some_and(|h| {
                        h.t1 > h.t0
                            && h.from == at
                            && h.to.0.y <= at.0.y
                            && h.to.0.x == at.0.x
                            && h.to.0.z == at.0.z
                            && h.to.1 == at.1
                    })
                {
                    engine.release_descent_clear(t, p, Some(c), now, 0)
                } else {
                    Err(unsafe_rest())
                }
            })
            .map_err(|r| {
                if r.name == "part.way-back-held" {
                    r
                } else {
                    unsafe_rest()
                }
            })? {
            Judged::Pending => return Ok(false),
            Judged::Refused(_) => {
                return Err(egress());
            }
            Judged::Failed => {
                return Err(wait(
                    "the landing could not be worked out, and is tried again. Clear the way back",
                ));
            }
            Judged::Clear => {}
        }
        // Stage the handoff and release together. A failed effect must not
        // consume the return or let old walking tracks resume without it.
        let mut staged = tree.frozen();
        let effects = self
            .asm
            .as_mut()
            .ok_or_else(changed)?
            .stage_return(&mut staged, a, now)
            .map_err(|_| changed())?;
        let start = self.activities.stream.len();
        if self
            .broke_off(c, &mut carry, &mut staged, now, here, HELD, Some(s.by))
            .is_err()
        {
            self.activities.stream.truncate(start);
            self.activities.next = tree.next();
            return Err(changed());
        }
        *tree = staged;
        self.send(vec![(s.by, effects)]);
        for stop in stops {
            c.cancel_activity_track(stop)
        }
        self.walk_back.retain(|(id, ..)| *id != a);
        self.set_held.remove(&a);
        self.set_sides.remove(&a);

        self.promote_return(&carry, fit);
        self.carries.insert(a, carry);
        if let Some(asm) = self.asm.as_mut() {
            asm.ended(a)
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::super::turning::support_tests::fixture;
    use super::*;
    use sim::walk::town::Town;

    #[test]
    fn i9398_the_former_return_pose_still_refuses_a_direct_rest() {
        use crate::assembly::Carrier;
        use replica::pose::Quat;
        // Measured at 29.70 s in the interrupted straight fit before
        // the walking correction. Grips here are in the crew frame.
        let (e, tree, _, act) = fixture(None, 400_000);
        let a = act.target.unwrap();
        let hands = holds_on(&tree, a).unwrap().holds;
        let node = (
            Vec3::new(63_785_040, 863_393, -23_993_141),
            Quat::new(551_915_879, 0, -921_037_658, 0).unwrap(),
        );
        let mut pair = [
            Carrier {
                body: hands[0].body,
                feet: Vec3::new(63_174_151, 0, -23_152_029),
                grip: Vec3::new(1_057_182, 51_000, -561_404),
                hands: None,
                more: 0,
                reach: 2_060_000,
            },
            Carrier {
                body: hands[1].body,
                feet: Vec3::new(63_909_824, 0, -24_839_888),
                grip: Vec3::new(-1_057_182, 51_000, 561_404),
                hands: None,
                more: 0,
                reach: 2_060_000,
            },
        ];
        let contact = node.0.plus(node.1.rotate(pair[0].grip).unwrap()).unwrap();
        assert_eq!(contact, Vec3::new(63_781_548, 914_393, -22_796_146));
        let refused = check_reach(&pair, node).unwrap_err();
        assert_eq!(refused.name, "part.way-back-held");
        assert!(refused.detail.contains("grip"));
        for d in [699_999, 700_000, 700_001] {
            pair[0].feet = Vec3::new(contact.x - d, 0, contact.z);
            assert_eq!(check_reach(&pair, node).is_ok(), d <= 700_000);
        }
        assert_eq!(holds_on(&tree, a).unwrap().holds, hands);
        assert!(!e.carries[&a].lowering());
    }

    fn interrupted_pickup() -> (Engine, Tree, Controller, Act, Carry) {
        use super::super::turning::support_tests::board_fixture;
        use replica::pose::Quat;
        let (mut e, mut tree, mut c, act) = board_fixture(None, 400_000, 0, 0, true, false);
        let a = act.target.unwrap();
        let mut carry = e.carries.remove(&a).unwrap();
        let ground = carry.ground;
        e.activities.next = tree.next();
        e.activities
            .start(
                &mut tree,
                &mut c,
                Ask {
                    at: 5_010_000,
                    soul: act.soul,
                    intent: act.id,
                },
                a,
            )
            .unwrap();
        let mut first = holds_on(&tree, a).unwrap();
        first.phase = grips::LIFT.into();
        e.activities.next = tree.next();
        e.activities
            .carry_grips(
                &mut tree,
                a,
                &first,
                (5_100_000, Actor::World, Cause::World),
            )
            .unwrap();

        let at = 6_000_000;
        // Real geometry extends 200 mm beyond the declared ends and
        // stands below the cut in the walking map.
        carry.load.middle.y = 20_000;
        carry.load.half.y = 20_000;
        carry.load = carry.load.held_at(Vec3::ZERO, Quat::IDENTITY).unwrap();
        let source = (Vec3::ZERO, Quat::IDENTITY);
        let raised = (Vec3::new(0, 1_050_000, 0), Quat::IDENTITY);
        carry
            .take_up(
                at,
                source,
                raised,
                carry.span,
                (ground, source.0, source.1),
                false,
            )
            .unwrap();
        carry.hoist.as_mut().unwrap().at = (Vec3::new(0, 600_000, 0), Quat::IDENTITY);
        carry.back = true;

        (e, tree, c, act, carry)
    }

    #[test]
    fn i9419_a_second_holder_cannot_acquire_another_holders_contact() {
        use super::super::turning::support_tests::humanoid;
        let (e, tree, mut c, _, mut carry) = interrupted_pickup();
        let a = carry.activity;
        let at = 6_000_000;
        let g = holds_on(&tree, a).unwrap();
        let h = carry.hoist.as_mut().unwrap();
        h.at = h.from;
        carry
            .release(&tree, at, carry.ground, None, LIFT_RETURN)
            .unwrap();
        let closer = |c: &mut Controller, i: usize| {
            let b = g.holds[i].body;
            let mut m = *c.body(b).unwrap();
            let build = c.build(b).unwrap();
            let x = m.pose.position.x;
            m.pose.position.x = x - x.signum() * 100_000;
            c.remove(b);
            c.add_built(humanoid(), m, build).unwrap();
        };
        closer(&mut c, 0);
        let original = e.pickup_blockers(&tree, &carry, &c, at, 0).unwrap();
        assert_eq!(original, [g.holds[0].body]);
        closer(&mut c, 1);
        let mut current = e.pickup_blockers(&tree, &carry, &c, at, 0).unwrap();
        current.retain(|b| !original.contains(b));
        assert_eq!(current, [g.holds[1].body]);
    }

    #[test]
    fn i9419_a_real_loss_drops_only_that_hand_before_or_during_transfer() {
        enum Loss {
            AtSource,
            AboveSource,
            Lowering,
            Prepared,
        }
        for when in [
            Loss::AtSource,
            Loss::AboveSource,
            Loss::Lowering,
            Loss::Prepared,
        ] {
            let (mut e, mut tree, mut c, act, mut carry) = interrupted_pickup();
            let a = carry.activity;
            let at = 6_000_000;
            let mut end = at;
            let waiting = matches!(when, Loss::AtSource | Loss::AboveSource);
            let prepared = matches!(when, Loss::Prepared);
            e.judges = true;
            if matches!(when, Loss::AtSource) {
                let h = carry.hoist.as_mut().unwrap();
                h.at = h.from;
            }
            let pose = carry.hoist.unwrap().at;
            if !waiting {
                end = carry
                    .release(&tree, at, carry.ground, None, LIFT_RETURN)
                    .unwrap()
                    .unwrap()
                    .1;
            }
            let pending = if prepared {
                e.prepare_landing(&tree, a, carry, end).unwrap();
                Some(e.assembled().0.pop().unwrap())
            } else if waiting {
                e.carries.insert(a, carry);
                e.end_lift(&c, &mut tree, a, at);
                assert!(e.waiting_at_pickup(&e.carries[&a]));
                Some(e.assembled().0.pop().unwrap())
            } else {
                e.carries.insert(a, carry);
                None
            };
            let first = holds_on(&tree, a).unwrap();
            let m = e.activities.members(a).unwrap()[0].clone();
            let now = if prepared { end } else { at + 50_000 };
            e.carrier_leaves(
                &c,
                &mut tree,
                a,
                m.body,
                now,
                (act.id, m.soul),
                Departure::Forced(None),
            )
            .unwrap();
            e.leave_carrier(
                &mut tree,
                &mut c,
                Ask {
                    soul: m.soul,
                    intent: act.id,
                    at: now,
                },
                m.body,
                a,
            )
            .unwrap();
            let remaining = holds_on(&tree, a).unwrap();
            assert_eq!(remaining.holds, first.holds[1..]);
            assert_eq!(remaining.since, now);
            if let Some(p) = pending {
                if waiting {
                    assert_eq!(e.carries[&a].hoist.unwrap().at, pose);
                    assert!(!e.probe_out(a));
                    e.end_lift(&c, &mut tree, a, now);
                    let fresh = e.assembled().0.pop().unwrap();
                    assert_eq!(fresh.holders, [remaining.holds[0].body]);
                    e.probe_answered(&p, Some(Ok(())), None, now);
                    assert!(e.probe_out(a));
                    e.probe_answered(&fresh, Some(Ok(())), None, now);
                    e.end_lift(&c, &mut tree, a, now + 50_000);
                    let h = e.carries[&a].hoist.unwrap();
                    assert_eq!(h.at, pose);
                    assert_eq!(h.to.0, Vec3::ZERO);
                    end = h.t1;
                } else {
                    assert!(e.landing_changed(&tree, &p, None));
                }
            }
            let k = &e.carries[&a];
            assert!(k.lowering());
            assert!(e.pickup_blockers(&tree, k, &c, end, 0).unwrap().is_empty());
        }
    }

    /// #11174: a build's lift that also drew its load in to its carriers has no straight way back. Ended, it comes down
    /// from where it is, and is not held for as long as they stand there.
    #[test]
    fn a_held_lift_that_drew_its_load_in_comes_down_from_where_it_is() {
        for off in [0, 1, 250_000] {
            let (mut e, mut tree, c, _, mut carry) = interrupted_pickup();
            let a = carry.activity;
            let mut now = 6_000_000;
            e.judges = true;
            let h = carry.hoist.as_mut().unwrap();
            h.from.0.x += off;
            h.rest.1.x += off;
            h.at.0.x += off / 2;
            let held = h.at.0;
            e.carries.insert(a, carry);
            for _ in 0..4 {
                e.end_lift(&c, &mut tree, a, now);
                if e.carries[&a].lowering() {
                    break;
                }
                let kept = e.kept.get(&a).map(|k| k.0);
                let asked = e.assembled().0.pop();
                let asked = asked.unwrap_or_else(|| panic!("{off}: held for good, {kept:?}"));
                now += 50_000;
                e.probe_answered(&asked, Some(Ok(())), None, now);
            }
            let k = &e.carries[&a];
            assert!(k.lowering(), "{off}: {:?}", e.kept.get(&a));
            let h = k.hoist.unwrap();
            assert_eq!(h.at.0, held, "{off}: from where it is");
            let back = matches!(h.phase, sim::activity::carry::Phase::Release(LIFT_RETURN));
            assert_eq!(back, off == 0, "{off}: {:?}", h.phase);
            assert!(apart(h.to.0, held) <= 1_000_000, "{off}: {:?}", h.to);
        }
    }

    #[test]
    fn i9419_a_changed_hand_invalidates_the_old_release() {
        let (mut e, mut tree, c, _, mut carry) = interrupted_pickup();
        let a = carry.activity;
        let (_, end) = carry
            .release(&tree, 6_000_000, carry.ground, None, LIFT_RETURN)
            .unwrap()
            .unwrap();
        e.prepare_landing(&tree, a, carry, end).unwrap();
        let ready = e.assembled().0.pop().unwrap();
        let mut hands = holds_on(&tree, a).unwrap();
        hands.holds[0].hands[0].x += 1000;
        e.activities.next = tree.next();
        e.activities
            .carry_grips(&mut tree, a, &hands, (end, Actor::World, Cause::World))
            .unwrap();
        assert!(e.landing_changed(&tree, &ready, None));
        assert!(!e.same_landing(&ready));
        let held = e.carries.remove(&a).unwrap();
        e.prepare_landing(&tree, a, held, end + 50_000).unwrap();
        let fresh = e.assembled().0.pop().unwrap();
        assert_eq!(release_hands(&fresh.effects, a).unwrap().holds, hands.holds);
        assert!(!e.fit_landing_occupied(&tree, &fresh, Some(&c), end + 50_000));
    }

    /// #10427: a leave that waits for a lift going back down runs again when that is not looked at again yet, too.
    #[test]
    fn i10427_a_leave_runs_again_though_the_way_back_down_is_not_looked_at_yet() {
        let (mut e, tree, _, act, mut carry) = interrupted_pickup();
        let a = carry.activity;
        let (_, end) = carry
            .release(&tree, 6_000_000, carry.ground, None, LIFT_RETURN)
            .unwrap()
            .unwrap();
        e.prepare_landing(&tree, a, carry, end).unwrap();
        let ready = e.assembled().0.pop().unwrap();
        e.hold(a, &act);
        assert!(e.reruns().is_empty(), "it waits for the landing");
        assert!(e.goes_back_later(&ready));
        assert!(e.carries.contains_key(&a), "the crew holds on");
        let again: Vec<Id> = e.reruns().iter().map(|a| a.id).collect();
        assert_eq!(again, [act.id]);
    }

    #[test]
    fn i9419_a_clear_return_checks_motion_and_the_last_moment_of_transfer() {
        use super::super::turning::support_tests::humanoid;
        let (mut e, tree, mut c, _, mut carry) = interrupted_pickup();
        let a = carry.activity;
        let ground = carry.ground;
        let first = holds_on(&tree, a).unwrap();
        let who = c.ids().find(|&id| first.of(id).is_none()).unwrap();
        let at = 6_000_000;
        assert!(e.reverse_lift(&tree, &c, &carry, at).is_err());
        e.judges = true;
        let ask = |e: &mut Engine, now| {
            e.judge_landing(&tree, &carry, now, |k, t| {
                k.release(t, now, ground, None, LIFT_RETURN).map(|_| ())
            })
            .unwrap()
        };
        let mut now = at;
        for _ in 0..=PROBE_TRIES {
            assert!(matches!(ask(&mut e, now), Judged::Pending));
            let probe = e.assembled().0.pop().unwrap();
            assert!(e.judging(a, now));
            assert!(matches!(ask(&mut e, now), Judged::Pending));
            assert!(e.assembled().0.is_empty());
            now += 50_000;
            e.probe_answered(&probe, None, None, now);
        }
        assert!(matches!(ask(&mut e, now), Judged::Pending));
        let probe = e.assembled().0.pop().unwrap();
        e.probe_answered(&probe, Some(Ok(())), None, now);
        assert!(matches!(ask(&mut e, now), Judged::Clear));
        let at = now;
        let (_, end) = carry
            .release(&tree, at, ground, None, LIFT_RETURN)
            .unwrap()
            .unwrap();
        let move_body = |c: &mut Controller, who, position| {
            let mut body = *c.body(who).unwrap();
            let build = c.build(who).unwrap();
            body.pose.position = position;
            assert!(c.remove(who));
            c.add_built(humanoid(), body, build).unwrap();
        };
        let place = |c: &mut Controller, p| move_body(c, who, p);
        let judge =
            |c: &Controller, shift| e.release_descent_clear(&tree, &carry, Some(c), at, shift);
        judge(&c, 0).unwrap();
        let partial = Fixed::with_heights(
            vec![[
                [400_000, -200_000],
                [500_000, -200_000],
                [500_000, 200_000],
                [400_000, 200_000],
            ]],
            vec![[0, 50_000]],
        );
        assert!(carry.descent_change(&partial).is_err());
        assert!(judge(&c, 50_000).is_err());
        let holder = first.holds[0].body;
        let feet = c.body(holder).unwrap().pose.position;
        move_body(&mut c, holder, Vec3::new(5_000_000, 0, 0));
        assert!(judge(&c, 0).is_err());
        move_body(&mut c, holder, feet);
        judge(&c, 0).unwrap();
        place(&mut c, Vec3::new(0, 500_000, 0));
        assert!(judge(&c, 0).is_err());
        place(&mut c, Vec3::new(8_000_000, 0, 0));
        judge(&c, 0).unwrap();
        e.prepare_landing(&tree, a, carry, end).unwrap();
        let ready = e.assembled().0.pop().unwrap();
        assert!(!e.fit_landing_occupied(&tree, &ready, Some(&c), end));
        e.landing_unmapped(a);
        assert_eq!(e.landing_wait(&ready, end, &tree, &[]).unwrap().len(), 1);
        assert!(e.landing_wait(&ready, end, &tree, &[]).unwrap().is_empty());
        assert!(!e.landings_unmapped.contains(&a));
        e.landing_written(&ready, false, end);
        assert_eq!(holds_on(&tree, a).unwrap(), first);
        let still = e.carries.remove(&a).unwrap();
        e.prepare_landing(&tree, a, still, end + 50_000).unwrap();
        let ready = e.assembled().0.pop().unwrap();
        place(&mut c, Vec3::new(0, 0, 350_000));
        assert!(e.fit_landing_occupied(&tree, &ready, Some(&c), end));
        assert!(!e.same_landing(&ready));
        assert_eq!(holds_on(&tree, a).unwrap(), first);
        let held = &e.carries[&a];
        assert!(
            e.release_descent_clear(&tree, held, Some(&c), end, 0)
                .is_err()
        );
        place(&mut c, Vec3::new(8_000_000, 0, 0));
        e.release_descent_clear(&tree, held, Some(&c), end, 0)
            .unwrap();
    }

    /// When the load of [`going_down_over`] sets off, world µs.
    const SETS_OFF: Micros = 6_000_000;

    /// A crew's load on its way down from [`SETS_OFF`] on, over one body outside the crew, private to a Soul when
    /// `hidden`: with the crew and that body.
    fn going_down_over(hidden: bool) -> (Engine, Tree, Controller, Town, Id, Id) {
        use super::super::turning::support_tests::{board_fixture, town};
        let under = Some(Vec3::new(0, 0, 0));
        let (mut e, mut tree, c, act) = board_fixture(under, 400_000, 0, 0, true, false);
        let a = act.target.unwrap();
        let who = c.ids().find(|b| !e.member(a, *b)).expect("SETUP: a third");
        if hidden {
            for (field, to) in [
                (replica::who_may::F_ACCESS, Value::Uint(2)),
                (replica::who_may::F_OWNER, act.soul.to_value()),
            ] {
                mark(&e, &mut tree, who, field, to);
            }
        }
        let town = town(&e, &tree, &act);
        let mut carry = e.carries.remove(&a).unwrap();
        let ground = carry.ground;
        // As thick as its box says ([`i9397_a_low_footprint_is_checked_again_on_reuse_and_at_commit`]).
        carry.load.middle.y = 20_000;
        carry.load.half.y = 20_000;
        carry.held = Some((Vec3::ZERO, replica::pose::Quat::IDENTITY));
        carry.load = carry
            .load
            .held_at(Vec3::ZERO, replica::pose::Quat::IDENTITY)
            .unwrap();
        carry.release(&tree, SETS_OFF, ground, None, HELD).unwrap();
        e.carries.insert(a, carry);
        e.activities.next = tree.next();
        e.activities.stream.clear();
        (e, tree, c, town, a, who)
    }

    /// Each `souls:set-down-waiting` that `e` wrote: its reason (field 3) and who is in the way (field 5).
    fn waits_said(e: &Engine) -> Vec<(Value, Value)> {
        e.out
            .iter()
            .flat_map(|e| e.events.iter().flatten())
            .filter(|e| e.name.as_str() == "souls:set-down-waiting")
            .map(|e| (e.fields[&3].clone(), e.fields[&5].clone()))
            .collect()
    }

    /// #9914: a load that stops and goes on again as somebody passes under it says so once, not at each stop; and one
    /// that stays stopped says who is in its way when that is somebody else for three seconds.
    #[test]
    fn i9914_a_lowering_that_stops_again_is_not_said_each_time_and_another_in_its_way_is() {
        use super::super::turning::support_tests::humanoid;
        use sim::activity::carry::HOIST_TICK;
        let (mut e, tree, mut c, town, a, who) = going_down_over(false);
        let mut slots = sim::slots::Slots::new();
        let mut now = SETS_OFF;
        let mut ticks = |e: &mut Engine, c: &mut Controller, n: u32| {
            for _ in 0..n {
                now += HOIST_TICK;
                e.tick(&tree, c, &mut slots, &town, now);
            }
        };
        let build = c.build(who).unwrap();
        let stood = *c.body(who).unwrap();
        let away = Vec3::new(8_000_000, 0, 0);
        let put = |c: &mut Controller, id: Id, at: Vec3| {
            let mut body = stood;
            (body.id, body.pose.position) = (id, at);
            c.remove(id);
            c.add_built(humanoid(), body, build).unwrap();
        };
        for k in 0..6 {
            put(&mut c, who, stood.pose.position);
            ticks(&mut e, &mut c, 2);
            assert!(e.carries[&a].descent_waiting(), "stop {k}");
            put(&mut c, who, away);
            ticks(&mut e, &mut c, 1);
            assert!(
                !e.carries[&a].descent_waiting(),
                "it goes on after stop {k}"
            );
        }
        let said = waits_said(&e);
        println!("K9914 six stops: {} words", said.len());
        let named = |v: Value| Value::Array(vec![v]);
        let way: Vec<_> = said.iter().map(|w| w.1.clone()).collect();
        assert_eq!(way, [named(who.to_value())], "the first of six stops");
        // It stops for the same one. Another, that the crew may not see, comes under it, and the first one goes.
        put(&mut c, who, stood.pose.position);
        ticks(&mut e, &mut c, 2);
        let other = Id::new(who.scope(), 90_000).unwrap();
        put(&mut c, other, stood.pose.position);
        put(&mut c, who, away);
        ticks(&mut e, &mut c, 40);
        assert_eq!(waits_said(&e).len(), 1, "two seconds");
        ticks(&mut e, &mut c, 40);
        assert!(
            e.carries[&a].descent_waiting(),
            "it waits for the other one"
        );
        let way: Vec<_> = waits_said(&e).into_iter().map(|w| w.1).collect();
        let somebody = Value::Text(replica::encode::Name::new("souls:somebody").unwrap());
        assert_eq!(
            way,
            [named(who.to_value()), named(somebody)],
            "four seconds"
        );
    }

    /// #9914: what a crew was told ends with its load's way down, though nothing else is carried in the world: its next
    /// load, stopped by the same body, is said as the first was.
    #[test]
    fn i9914_the_same_crews_next_load_is_told_anew() {
        let (mut e, tree, mut c, town, a, who) = going_down_over(false);
        let mut slots = sim::slots::Slots::new();
        let mut now = SETS_OFF;
        let mut ticks = |e: &mut Engine, n: u32| {
            for _ in 0..n {
                now += sim::activity::carry::HOIST_TICK;
                e.tick(&tree, &mut c, &mut slots, &town, now);
            }
        };
        let next = e.carries[&a].planning_copy();
        ticks(&mut e, 2);
        assert!(e.carries[&a].descent_waiting(), "it stops");
        assert_eq!(waits_said(&e).len(), 1);
        // It lies, and nothing is carried.
        e.carries.remove(&a);
        ticks(&mut e, 1);
        e.carries.insert(a, next);
        ticks(&mut e, 2);
        assert!(e.carries[&a].descent_waiting(), "the next one stops");
        let named = Value::Array(vec![who.to_value()]);
        let way: Vec<_> = waits_said(&e).into_iter().map(|w| w.1).collect();
        assert_eq!(way, [named.clone(), named], "each of them is said");
    }

    /// #9914: a kept load whose reason changes with the same bodies in its way, or none, says so; who stands there now
    /// is kept for the engine while the word on it is held back; and one who asks then is told.
    #[test]
    fn i9914_a_kept_load_says_another_reason_and_holds_back_who_only_passes() {
        let (mut e, mut tree, c, act) = fixture(Some(Vec3::new(0, 0, 4_000_000)), 400_000);
        let a = act.target.unwrap();
        let load = holds_on(&tree, a).unwrap().load;
        let passer = c.ids().find(|b| !e.member(a, *b)).expect("SETUP: a third");
        let start = e.activities.stream.len();
        let mut say = |e: &mut Engine, rule, who: &[Id], at: Micros| {
            let by = (at, Actor::World, Cause::World);
            let who = who.iter().copied().collect();
            e.say_waiting(&mut tree, (a, load), (rule, HELD), (None, None), who, by);
            e.activities.stream.len() - start
        };
        let (one, two) = (replica::edit::BURIES, replica::edit::CUTS_OFF);
        assert_eq!(say(&mut e, one, &[], 5_000_000), 1);
        assert_eq!(say(&mut e, one, &[], 5_050_000), 1, "said once");
        assert_eq!(say(&mut e, two, &[], 5_100_000), 2, "another reason");
        assert_eq!(say(&mut e, two, &[passer], 5_150_000), 2, "held back");
        assert_eq!(e.waiting_said[&a], BTreeSet::from([passer]), "it is there");
        e.load_wait_asked(a);
        assert_eq!(say(&mut e, two, &[passer], 5_200_000), 3, "asked");
        assert_eq!(say(&mut e, two, &[], 5_250_000), 3, "it has gone");
        assert!(e.waiting_said[&a].is_empty(), "nobody is there");
    }

    /// #9563: a load going down that stops for somebody under it says who that is: "somebody" for one its crew may not
    /// see.
    #[test]
    fn a_lowering_that_waits_for_somebody_under_it_says_who() {
        for hidden in [false, true] {
            let (mut e, tree, mut c, town, a, who) = going_down_over(hidden);
            let mut slots = sim::slots::Slots::new();
            for n in 1..4 {
                let at = SETS_OFF + n * sim::activity::carry::HOIST_TICK;
                e.tick(&tree, &mut c, &mut slots, &town, at);
                assert!(e.carries[&a].descent_waiting(), "it waits for that one");
            }
            let said = waits_said(&e);
            let why = Value::Bytes(b"part.way-back-held".to_vec());
            let named = match hidden {
                true => Value::Text(replica::encode::Name::new("souls:somebody").unwrap()),
                false => who.to_value(),
            };
            assert_eq!(said, [(why, Value::Array(vec![named]))], "said once");
        }
    }

    #[test]
    fn i9397_a_low_footprint_is_checked_again_on_reuse_and_at_commit() {
        use super::super::turning::support_tests::{board_fixture, humanoid};
        use replica::pose::Quat;
        let (mut e, tree, mut c, act) = board_fixture(None, 400_000, 0, 0, true, false);
        e = e.with_judges(true);
        let a = act.target.unwrap();
        let mut carry = e.carries.remove(&a).unwrap();
        let ground = carry.ground;
        // The generic fixture uses a zero-thickness load. This beam has a
        // 40 mm section and its slot is at its underside, as in the world.
        let flat = replica::kinds::solid::Solid {
            ring: [[0, 0]; 4],
            y0: 0,
            y1: 0,
        };
        assert!(
            crate::setdown::descent_blockers(
                &tree,
                (&e.entries, 0),
                &c,
                ground,
                &[flat],
                1_050_000
            )
            .is_err()
        );
        carry.load.middle.y = 20_000;
        carry.load.half.y = 20_000;
        carry.held = Some((Vec3::ZERO, Quat::IDENTITY));
        carry.load = carry.load.held_at(Vec3::ZERO, Quat::IDENTITY).unwrap();
        let first = holds_on(&tree, a).unwrap();
        let now = 6_000_000;
        let fit = Some((act.id, 1_000_000));
        let ask = |e: &mut Engine, c: &Controller, now| {
            e.judge_rest(&tree, &carry, now, fit, |engine, p, t| {
                p.release(t, now, ground, None, HELD)?;
                engine.release_descent_clear(t, p, Some(c), now, 0)
            })
        };
        let place = |c: &mut Controller, x| {
            let mut body = *c.body(act.body).unwrap();
            let build = c.build(act.body).unwrap();
            body.pose.position.x = x;
            assert!(c.remove(act.body));
            c.add_built(humanoid(), body, build).unwrap();
        };
        assert!(matches!(ask(&mut e, &c, now), Ok(Judged::Pending)));
        let sent = e.assembled().0.pop().unwrap();
        e.probe_answered(&sent, Some(Ok(())), None, now + 50_000);
        // The declared half length is 1m. The actual 40mm high
        // solid extends another 200mm. Only that solid meets the foot.
        place(&mut c, 1_450_000);
        assert!(ask(&mut e, &c, now + 100_000).is_err());
        assert!(e.assembled().0.is_empty());
        place(&mut c, 1_500_000);
        assert!(matches!(ask(&mut e, &c, now + 150_000), Ok(Judged::Clear)));
        carry
            .release(&tree, now + 150_000, ground, None, HELD)
            .unwrap();
        // At 300 mm clear of the solid, this body is outside physical
        // contact but inside the walking cut. Only a higher rest makes
        // that cut. Losing the support restores the low clear case.
        e.release_descent_clear(&tree, &carry, Some(&c), now + 150_000, 0)
            .unwrap();
        assert!(
            e.release_descent_clear(&tree, &carry, Some(&c), now + 150_000, 250_000)
                .is_err()
        );
        let end = carry.hoist.unwrap().t1;
        e.prepare_landing(&tree, a, carry, end).unwrap();
        let ready = e.assembled().0.pop().unwrap();
        assert!(!e.fit_landing_occupied(&tree, &ready, Some(&c), end));
        place(&mut c, 1_450_000);
        assert!(e.fit_landing_occupied(&tree, &ready, Some(&c), end));
        assert!(!e.same_landing(&ready));
        assert_eq!(holds_on(&tree, a).unwrap().holds, first.holds);
        let held = &e.carries[&a];
        place(&mut c, 1_500_000);
        e.release_descent_clear(&tree, held, Some(&c), end, 0)
            .unwrap();
        assert!(c.remove(act.body));
        assert!(
            e.release_descent_clear(&tree, held, Some(&c), end, 0)
                .is_err()
        );
    }

    /// Sets one of `node`'s marks of whose it is.
    fn mark(e: &Engine, tree: &mut Tree, node: Id, field: u64, to: Value) {
        use replica::effects::{Body, Change, ChangeRec, Envelope, Part, Rest};
        let set = Effect {
            envelope: Envelope {
                sequence: tree.next(),
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Set {
                    node,
                    field,
                    to,
                    by: None,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let part = Part::of_effects(e.header.hash().to_bytes(), vec![set]).unwrap();
        tree.apply(&e.header, &part).unwrap();
    }

    #[test]
    fn i9397_the_return_notice_rechecks_the_current_obstruction() {
        use sim::activity::Tested;
        let (mut e, tree, _, act) = fixture(None, 400_000);
        let body = act.body;
        let original = |tested| Wait {
            refusal: refusal("site.occupied", "unread detail"),
            tested,
        };
        let a = act.target.unwrap();
        let named = original(Some(Tested::Body(body)));
        let public = e.return_blocker(&tree, a, &named);
        assert_eq!(public.tested, named.tested);
        assert!(!public.somebody);
        assert!(public.refusal.detail.contains(&show(body)));
        assert!(!public.refusal.detail.contains("unread"));
        let unstated = e.return_blocker(&tree, a, &original(None));
        assert!(unstated.tested.is_none() && !unstated.somebody);
        assert!(!unstated.refusal.detail.contains("unread"));
        // One that is not there, or that the crew may not see, is somebody: the same words, no id.
        let hidden = Told {
            somebody: true,
            ..unstated
        };
        assert_eq!(
            e.return_blocker(&tree, a, &original(Some(Tested::Body(act.id)))),
            hidden
        );
        // A thing in the way is named by the same rule: not when it is private, though it be a member's own.
        let thing = holds_on(&tree, a).unwrap().load;
        let at_rest = |thing| Some(Tested::AtRest { thing, loose: true });
        let open = e.return_blocker(&tree, a, &original(at_rest(Some(thing))));
        assert_eq!(open.tested, at_rest(Some(thing)));
        assert!(open.refusal.detail.contains(&show(thing)));
        let said = refusal("site.occupied", format!("{} is there", show(thing)));
        assert_eq!(e.wait_told(&tree, a, &said, None).refusal, said);
        let mut private = tree.frozen();
        for (field, to) in [
            (replica::who_may::F_ACCESS, Value::Uint(2)),
            (replica::who_may::F_OWNER, act.soul.to_value()),
        ] {
            mark(&e, &mut private, thing, field, to);
            let kept = e.return_blocker(&private, a, &original(at_rest(Some(thing))));
            assert_eq!(kept.tested, at_rest(None));
            assert_eq!(kept.refusal, hidden.refusal);
            // A build's own wait, and its node, say it by the same judge.
            assert_eq!(
                e.wait_told(&private, a, &said, None).refusal.detail,
                "something is there"
            );
        }
        let parent = tree
            .node(tree.handle(body).unwrap())
            .unwrap()
            .parent()
            .unwrap();
        let container = tree.node(tree.handle(parent).unwrap()).unwrap();
        e.closed.insert(plain(container.kind().as_str()).to_owned());
        assert_eq!(e.return_blocker(&tree, a, &named), hidden);
    }

    /// #9142: a way back that stays blocked holds for a minute and then ends, also where the crew does not reach its
    /// part: handed between levels and stopped 3 m up, it comes down. One its crew reaches, and one nobody apart took
    /// hold of on its way, are the crew's to rest: they do not end so.
    #[test]
    fn i9142_a_way_back_that_stays_blocked_out_of_its_crews_reach_comes_down() {
        use super::super::turning::support_tests::town;
        use replica::pose::Quat;
        const SINCE: Micros = 6_000_000;
        for (handed, high, ends) in [
            (true, 3_000_000, true),
            (true, 1_050_000, false),
            (false, 3_000_000, false),
        ] {
            let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
            let a = act.target.unwrap();
            let third = c.ids().find(|b| !e.member(a, *b));
            let ask = Ask {
                soul: act.soul,
                intent: act.id,
                at: 5_000_000,
            };
            e.activities.next = tree.next();
            e.activities.start(&mut tree, &mut c, ask, a).unwrap();
            let town = town(&e, &tree, &act);
            let carry = e.carries.remove(&a).unwrap();
            let mut asm = Assembly::new(e.header.clone(), e.rules.clone(), Default::default());
            asm.stopped_on_its_way_back(
                (a, carry.board, carry.ground),
                third.filter(|_| handed),
                (Vec3::new(0, high, 0), Quat::IDENTITY),
                (SINCE, wait("somebody is there").into()),
            );
            e.asm = Some(asm);
            e.fed_holds.insert(a, holds_on(&tree, a).unwrap());
            let slots = Slots::new();
            for (s, stands) in [(59, true), (60, !ends)] {
                e.blocked_returns(&mut tree, &mut c, &slots, &town, SINCE + s * 1_000_000);
                let still = e.asm.as_ref().unwrap().paused_fit(a).is_some();
                assert_eq!(still, stands, "{s} s, {high} µm up, handed {handed}");
                let down = e.carries.get(&a).is_some_and(Carry::lowering);
                assert_eq!(down, !stands, "kept: {:?}", e.kept.get(&a));
            }
        }
    }

    /// #9142: a part on its way out of its place that a body stands under says so once it has waited ten seconds, naming
    /// that body. Two who take it out by themselves go on holding it. Of a build it comes down after a minute, beside
    /// that body, and its crew is free.
    #[test]
    fn i9142_a_way_out_that_somebody_stands_under_is_told_and_a_builds_ends() {
        for build in [false, true] {
            way_out_over_somebody(build);
        }
    }

    fn way_out_over_somebody(build: bool) {
        use super::super::turning::support_tests::town;
        use replica::pose::Quat;
        use sim::activity::Tested;
        const SINCE: Micros = 6_000_000;
        let (mut e, mut tree, mut c, act) = fixture(None, 400_000);
        let a = act.target.unwrap();
        let under = c.ids().find(|b| !e.member(a, *b)).expect("SETUP: a third");
        let ask = Ask {
            soul: act.soul,
            intent: act.id,
            at: 5_000_000,
        };
        e.activities.next = tree.next();
        e.activities.start(&mut tree, &mut c, ask, a).unwrap();
        let town = town(&e, &tree, &act);
        let carry = e.carries.remove(&a).unwrap();
        if build {
            let of = vec![(steps::F_MEMBER_ACTIVITY, carry.ground.to_value())];
            e.activities.next = tree.next();
            e.set_goal(&mut tree, 5_500_000, a, of).unwrap();
        }
        let (mut body, size) = (*c.body(under).unwrap(), c.build(under).unwrap());
        body.pose.position = Vec3::ZERO;
        assert!(c.remove(under));
        c.add_built(super::super::turning::support_tests::humanoid(), body, size)
            .unwrap();
        let mut asm = Assembly::new(e.header.clone(), e.rules.clone(), Default::default());
        let why = Wait {
            refusal: wait("somebody is there"),
            tested: Some(Tested::Body(under)),
        };
        asm.stopped_on_its_way_back(
            (a, carry.board, carry.ground),
            None,
            (Vec3::new(0, 1_756_000, 0), Quat::IDENTITY),
            (SINCE, why),
        );
        asm.explicit_return(a).unwrap().explicit = false;
        assert_eq!(asm.held_up(a).map(|h| h.by), Some(under));
        e.asm = Some(asm);
        e.fed_holds.insert(a, holds_on(&tree, a).unwrap());
        let start = e.activities.stream.len();
        for (s, times) in [(9, 0), (10, 1), (59, 1), (60, 1), (300, 1)] {
            if build && s >= 60 {
                let slots = Slots::new();
                e.blocked_returns(&mut tree, &mut c, &slots, &town, SINCE + s * 1_000_000);
                assert!(e.asm.as_ref().unwrap().held_up(a).is_none(), "{s} s");
                println!("DBG no_ground {} between {:?} out {} carry {:?}", e.no_ground.contains(&a), e.between.get(&a), e.probe_out(a), e.carries.get(&a).map(|k| (k.lowering(), k.hoist, k.ground)));
                for w in e.activities.stream[start..].iter().flat_map(|w| w.events.iter().flatten()) {
                    println!("DBG SAID {} {:?}", w.name.as_str(), w.fields);
                }
                {
                    let k = e.carries.get(&a).unwrap();
                    let entries = Arc::clone(&e.entries);
                    let on = crate::setdown::bodies_on(&tree, (&*entries, SINCE), &c, k.ground);
                    println!("DBG bodies_on {:?}", on.map(|v| v.len()));
                    println!("DBG fixed {:?}", Fixed::of(&tree, k.ground).map(|_| ()).map_err(|r| r.to_string()));
                    println!("DBG load half {:?} rest {} above {}", k.load.half, k.load.rest, k.load.above);
                    if let Some(b) = e.barred.as_ref() {
                        println!("DBG barred by {:?} more {}", b.by, b.more);
                    }
                }
                for id in c.ids() {
                    println!("DBG BODY {id:?} {:?} member {}", c.body(id).map(|b| (b.pose.frame.node, b.pose.position)), e.member(a, id));
                }
                if e.kept.contains_key(&a) {
                    for n in 1..=400 {
                        let t = SINCE + s * 1_000_000 + n * 50_000;
                        e.rider_down(&mut tree, &c, a, t);
                        if !e.kept.contains_key(&a) {
                            println!("DBG after {n} more looks {:?}", e.carries.get(&a).map(|k| (k.lowering(), k.hoist)));
                            break;
                        }
                    }
                    println!("DBG at last no_ground {} between {:?} kept {:?}", e.no_ground.contains(&a), e.between.get(&a), e.kept.get(&a));
                }
                let carry = e.carries.get(&a).expect("it comes down");
                assert!(carry.lowering(), "kept: {:?}", e.kept.get(&a));
                let to = carry.hoist.unwrap().to.0;
                assert!(apart(to, Vec3::ZERO) > 280_000, "not onto them: {to:?}");
                return;
            }
            let slots = Slots::new();
            e.blocked_returns(&mut tree, &mut c, &slots, &town, SINCE + s * 1_000_000);
            let said: Vec<_> = e.activities.stream[start..]
                .iter()
                .flat_map(|w| w.events.iter().flatten())
                .filter(|v| v.name.as_str() == "souls:member-waiting")
                .collect();
            assert_eq!(said.len(), times, "{s} s: {said:?}");
            let named = format!("{} is in the way", show(under));
            let told = |v: &Value| match v {
                Value::Bytes(b) => String::from_utf8_lossy(b).contains(&named),
                _ => false,
            };
            let all = said.iter().all(|w| w.fields.values().any(told));
            assert!(all, "{said:?}");
            assert!(e.asm.as_ref().unwrap().held_up(a).is_some(), "{s} s");
        }
    }

    /// #9552: whose leave waits, who leaves a load held and who is walked clear after its leave are named by the one
    /// judge of names: "somebody" for one that not everyone told may see, its id nowhere in the word.
    #[test]
    fn i9552_one_who_leaves_is_named_only_when_everyone_told_may_see_it() {
        // Seen by all; in a container that shows nobody in it; one who has left, private to its own Soul.
        for (container, private) in [(false, false), (true, false), (false, true)] {
            let at = Some(Vec3::new(0, 0, 4_000_000));
            let (mut e, mut tree, c, act) = fixture(at, 400_000);
            let a = act.target.unwrap();
            let load = holds_on(&tree, a).unwrap().load;
            let of = act.body;
            let left = c.ids().find(|b| !e.member(a, *b)).expect("SETUP: a third");
            if private {
                for (field, to) in [
                    (replica::who_may::F_ACCESS, Value::Uint(2)),
                    (replica::who_may::F_OWNER, act.soul.to_value()),
                ] {
                    mark(&e, &mut tree, left, field, to);
                }
            }
            if container {
                let node = |id: Id| tree.node(tree.handle(id).unwrap()).unwrap();
                let within = node(node(of).parent().unwrap());
                let kind = plain(within.kind().as_str()).to_owned();
                e.closed.insert(kind);
            }
            let start = e.activities.stream.len();
            let (now, by) = (5_000_000, (5_000_000, Actor::World, Cause::World));
            let leaving = BTreeSet::from([of]);
            e.say_wait(&mut tree, a, now, &Told::over(), &leaving, (false, None))
                .unwrap();
            let why = (replica::edit::BURIES, "souls:partner-left");
            e.say_waiting(
                &mut tree,
                (a, load),
                why,
                (Some(of), None),
                BTreeSet::new(),
                by,
            );
            e.say_stepping_clear(&mut tree, a, left, (load, Vec3::ZERO, 1), by)
                .unwrap();
            let said: Vec<_> = e.activities.stream[start..]
                .iter()
                .flat_map(|e| e.events.iter().flatten())
                .collect();
            let names: Vec<_> = said.iter().map(|ev| ev.name.as_str()).collect();
            let words = [
                "souls:member-waiting",
                "souls:set-down-waiting",
                "souls:stepping-clear",
            ];
            assert_eq!(names, words);
            let shown = |id: Id, hidden: bool| match hidden {
                true => Value::Text(replica::encode::Name::new("souls:somebody").unwrap()),
                false => id.to_value(),
            };
            let bytes = |v: &Value| replica::encode::encode(v).unwrap();
            for (ev, field, id, hidden) in [
                (said[0], 9, of, container),
                (said[1], 6, of, container),
                (said[2], 2, left, container || private),
            ] {
                let who = match field {
                    9 => Value::Array(vec![shown(id, hidden)]),
                    _ => shown(id, hidden),
                };
                let word = ev.name.as_str();
                assert_eq!(ev.fields[&field], who, "{word} {field}");
                let (all, id) = (bytes(&Value::Map(ev.fields.clone())), bytes(&id.to_value()));
                let holds = all.windows(id.len()).any(|w| w == id);
                assert_eq!(holds, !hidden, "{word}: its id in the word");
            }
        }
    }

    #[test]
    fn i9397_a_refused_egress_verdict_keeps_the_hands_and_retries_once() {
        let (mut e, mut tree, mut c, act) = fixture(Some(Vec3::new(0, 0, 4_000_000)), 400_000);
        e = e.with_judges(true);
        let a = act.target.unwrap();
        e.activities.next = tree.next();
        e.activities
            .start(
                &mut tree,
                &mut c,
                sim::activity::Ask {
                    soul: act.soul,
                    intent: act.id,
                    at: 5_000_000,
                },
                a,
            )
            .unwrap();
        let carry = e.carries.remove(&a).unwrap();
        let holds = holds_on(&tree, a).unwrap();
        let fit = Some((act.id, 5_000_000));
        let check = |e: &mut Engine, t: &Tree, now| {
            e.judge_rest(t, &carry, now, fit, |_, p, live| {
                p.release(live, now, carry.ground, None, HELD).map(|_| ())
            })
            .unwrap()
        };
        assert!(matches!(check(&mut e, &tree, 65_000_000), Judged::Pending));
        let first = e.assembled().0.pop().unwrap();
        // Supply the checker verdict at its real callback, independently
        // of the test town's route layout.
        let unsafe_exit = replica::edit::Unsafe {
            name: replica::edit::CUTS_OFF,
            soul: act.soul,
            node: carry.ground,
            at: Vec3::new(0, 0, 4_000_000),
            thing: None,
            slot: None,
            place_unknown: false,
        };
        e.probe_answered(&first, Some(Err(vec![unsafe_exit])), None, 65_050_000);
        let start = e.activities.stream.len();
        for i in 0..4 {
            let now = 65_050_000 + i * 250_000;
            let Judged::Refused(v) = check(&mut e, &tree, now) else {
                panic!("unsafe rest accepted")
            };
            assert_eq!(v[0].name, replica::edit::CUTS_OFF);
            e.return_notice(&mut tree, a, now, Some(Told::plain(egress())));
            assert_eq!(e.activities.stream.len(), start + 1);
            assert_eq!(holds_on(&tree, a).unwrap().holds, holds.holds);
            assert!(e.assembled().0.is_empty());
        }
        assert!(matches!(check(&mut e, &tree, 66_050_000), Judged::Pending));
        let next = e.assembled().0.pop().unwrap();
        assert_eq!(e.probes[&a].len(), 1);
        e.probe_answered(&next, Some(Ok(())), None, 66_100_000);
        assert!(matches!(check(&mut e, &tree, 66_100_000), Judged::Clear));
        e.return_notice(&mut tree, a, 66_100_000, None);
        assert_eq!(e.activities.stream.len(), start + 2);
        assert!(e.assembled().0.is_empty());
    }
}
