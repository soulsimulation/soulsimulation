//! A carrier that leaves: who takes its grip, and what becomes of the load.

use super::*;

impl Engine {
    /// #9364: a member who joined apart may hold a load. Check the
    /// binding while its membership link is still present. A joined child
    /// has its own checkpoint and a spare side already let go.
    fn departure_assignment(&self, tree: &Tree, activity: Id, body: Id, ask: Ask) -> Option<Holds> {
        let carry = self.carries.get(&activity)?;
        if steps::member_parent(tree, activity).is_some() {
            return None;
        }
        let bound = sim::slots::hands::on_load(tree, body)?;
        if bound.activity != activity || bound.load != carry.board {
            return None;
        }
        let mut g = holds_on(tree, activity)?;
        let members = if g.phase == grips::CARRY {
            self.activities.everyone(activity)?
        } else {
            self.activities.members(activity)?
        };
        if !members.iter().any(|m| m.body == body && m.soul == ask.soul) {
            return None;
        }
        g.holds.retain(|h| h.body != body);
        g.since = ask.at;
        Some(g)
    }

    pub(super) fn departing_grip(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        body: Id,
        ask: Ask,
    ) -> R<()> {
        if let Some(g) = self.departure_assignment(tree, activity, body, ask) {
            self.activities.next = tree.next();
            self.activities.carry_grips(
                tree,
                activity,
                &g,
                (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent)),
            )?;
        }
        Ok(())
    }

    /// Retirement and a client gone cannot be refused for a grip write.
    /// Keep a failed leave untouched. On success both changes go into
    /// the same part, with the same cause as the leave.
    pub(super) fn leave_carrier(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        activity: Id,
    ) -> R<Micros> {
        let remaining = self.departure_assignment(tree, activity, body, ask);
        let at = self.leave_member(tree, c, ask, body, activity)?;
        if !self
            .activities
            .everyone(activity)
            .is_some_and(|ms| ms.iter().any(|m| m.body == body))
        {
            self.departures.lost(activity, body);
        }
        if let Some(g) = remaining
            && g.phase == grips::CARRY
            && self
                .activities
                .everyone(activity)
                .is_some_and(|ms| ms.iter().all(|m| m.body != body))
        {
            self.activities.next = tree.next();
            if let Err(r) = self.activities.carry_grips(
                tree,
                activity,
                &g,
                (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent)),
            ) {
                eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
            }
        }
        Ok(at)
    }

    // The last hand on a restarted slide can be a member who joined
    // apart. Ordinary crew size does not tell us who is holding.
    pub(super) fn supported_return(&self, tree: &Tree, activity: Id) -> Option<Holds> {
        let carry = self
            .carries
            .get(&activity)
            .or_else(|| self.carry_landings.get(&activity).map(|(k, _)| k))?;
        holds_on(tree, activity)
            .filter(|g| g.phase == grips::SUPPORTED_RETURN && g.load == carry.board)
    }

    /// Carrier `body` leaves `activity` (a leave, or its retire), for `by`'s intent and Soul, before the leave is
    /// written: a carry it is in breaks off, its load set down where it is (`souls:partner-left`, 0.135 C3), unless
    /// it is a side carrier and the load's crew is left without it (0.135 C5), when the carry goes on with its place
    /// empty and the world says so (`souls:carry-going-on`, `souls:carrier-left`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn carrier_leaves(
        &mut self,
        c: &Controller,
        tree: &mut Tree,
        activity: Id,
        body: Id,
        now: Micros,
        by: (Id, Id),
        departure: Departure<'_>,
    ) -> R<()> {
        // One who is not a member of the carry leaves nothing it holds.
        if !self
            .activities
            .everyone(activity)
            .is_some_and(|m| m.iter().any(|m| m.body == body))
        {
            return Ok(());
        }
        // #5067: a part on its way up or down hangs on both its carriers: the leave waits until it stands or lies.
        if self.raise_given_up_held(activity).is_some() {
            return Err(refusal(
                "raise.under-way",
                format!(
                    "{} holds its part where it leans; next: part lower {} to lay it down, then leave",
                    show(activity),
                    show(activity)
                ),
            ));
        }
        if self.raise_parked(activity) {
            return Err(refusal(
                "raise.under-way",
                format!(
                    "{} holds its part standing, not seated (the ground's map stayed busy); next: part raise {} to set it in \
                     its slot, or part lower {} to lay it down, then leave",
                    show(activity),
                    show(activity),
                    show(activity)
                ),
            ));
        }
        if self.raising.contains_key(&activity) {
            return Err(refusal(
                "raise.under-way",
                format!(
                    "{} is turning its part up or down; next: leave once it stands or lies (a few seconds)",
                    show(activity)
                ),
            ));
        }
        // leave_one removes the node only with its final member.
        // A receiver may be apart from the walking crew yet remain
        // a member, including the sole member of a lowering.
        let supported = self.supported_return(tree, activity);
        let last = match &supported {
            Some(h) => h.holds.len() == 1 && h.of(body).is_some(),
            None => self
                .activities
                .everyone(activity)
                .is_some_and(|m| m.len() == 1),
        };
        // A prepared landing is still in the crew's slot. Retiring
        // its last member removes that node now, before the map drain.
        // Take back the real track and discard the obsolete prepared
        // effects at landing_changed.
        if let Some((carry, _)) = self.carry_landings.remove(&activity) {
            self.landing_waits.remove(&activity);
            self.landings_unmapped.remove(&activity);
            self.carry_ready.retain(|r| {
                r.activity != activity || r.step != crate::assembly::Step::GenericLanding
            });
            self.retried.remove(&activity);
            self.carries.insert(activity, carry);
            if !last {
                // RELEASED contains the last hands, and the prepared
                // guard exempts them. Prepare both again after departure.
                let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
                self.drop_grip(tree, activity, body, now, word);
                return Ok(());
            }
        }
        // A real loss during the timeout return drops just that grip,
        // as it does while its transfer is pending above. A remaining
        // carrier keeps the original descent, never an offset release.
        let interrupted = matches!(departure, Departure::Forced(_))
            && self
                .carries
                .get(&activity)
                .is_some_and(|k| self.returning_pickup(k));
        if (supported.is_some() || interrupted) && !last {
            if interrupted {
                if let Some(k) = self.carries.get_mut(&activity) {
                    k.sides.retain(|(id, _)| *id != body);
                }
                // A new judgment must account for the former carrier as
                // a possible bystander. An old reply matches only its own
                // request, including its exact holders and effects.
                if let Some(probes) = self.probes.get_mut(&activity) {
                    probes.retain(|p| {
                        if p.fit.is_some() {
                            return true;
                        }
                        if let Some(sent) = &p.pending {
                            self.carry_ready.retain(|r| {
                                r.activity != activity
                                    || r.step != sent.step
                                    || r.holders != sent.holders
                                    || r.effects != sent.effects
                            });
                        }
                        false
                    });
                }
                self.no_break_off(activity);
            }
            self.drop_grip(
                tree,
                activity,
                body,
                now,
                (now, Actor::Soul(by.1), Cause::Intent(by.0)),
            );
            return Ok(());
        }
        // #9142: one apart from the crew who has no hand on the load leaves the carry as it is.
        if self.apart_empty_handed(tree, activity, body) {
            return Ok(());
        }
        let Some(mut carry) = self.carries.remove(&activity) else {
            // #5067: a crew holding its part with no carry (a seated frame it holds, or a part on a seating's track,
            // which only a retire leaves) loses only the leaver's hold.
            let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
            self.drop_grip(tree, activity, body, now, word);
            return Ok(());
        };
        if supported.is_none()
            && let Some(i) = side_goes_on(&carry, body)
        {
            carry.sides.remove(i);
            // #5373: a side that led the crew's walk leads it no more; the rest stop where they are.
            if self.led.get(&activity).is_some_and(|l| l.front == body) {
                self.led.remove(&activity);
            }
            let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
            let (load, e) = (carry.board, &mut self.activities);
            self.carries.insert(activity, carry);
            e.next = tree.next();
            e.load_word(
                tree,
                activity,
                load,
                "souls:carry-going-on",
                "souls:carrier-left",
                word,
            )?;
            // #5067: only its own hold goes; every other carrier keeps its grip.
            if let Some(mut h) = holds_on(tree, activity) {
                h.holds.retain(|x| x.body != body);
                h.since = now;
                e.next = tree.next();
                if let Err(r) = e.carry_grips(tree, activity, &h, word) {
                    eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                }
            }
            return Ok(());
        }
        // #7270: never onto a body outside the crew (a leave was judged before it, #7250; a retire or a Soul gone is
        // set down beside it, [`Engine::gone_down`]).
        let w = (now, Actor::Soul(by.1), Cause::Intent(by.0));
        let why = "souls:partner-left";
        let was_lowering = carry.lowering();
        // A lowering or its pending transfer has a checked current pose.
        // An interrupted lift can still be on an unchecked unseat path
        // through installed material (#8511). Preserve its original release.
        let descent = was_lowering && !matches!(departure, Departure::Member);
        self.offset_contacts.remove(&activity);
        if matches!(departure, Departure::Member)
            && let Some(pair) = contact::Contacts::at_leave(self, tree, c, &carry, body)
        {
            self.offset_contacts.insert(activity, pair);
        }
        let retiring = match departure {
            Departure::Forced(r) => r,
            Departure::Member => None,
        };
        let requested = carry.hoist;
        let here = self.kept.get(&activity).and_then(|k| k.1);
        self.owed.remove(&activity);
        // #9464: a leave is always taken; a load this build cannot set down in time stays held where it is.
        let given = if self.held_for_good(activity) {
            self.carries.insert(activity, carry);
            None
        } else {
            let work = self.work.clone();
            let _on = work.on(activity, carry.board);
            self.gone_down(c, tree, carry, here, why, w, true)
        };
        let kept = match given {
            // #7353: the last member gone leaves nobody to hold the load while its landing is judged: it comes straight
            // down as before when no body outside the crew is under it; never where its guard refused it (#7408).
            None if last
                && self.probe_out(activity)
                && !self.landing_refused(activity)
                && !self.held_for_good(activity) =>
            {
                match self.carries.remove(&activity) {
                    Some(k)
                        if Fixed::of(tree, k.ground).is_ok_and(|f| k.release_borne(&f, here))
                            && self
                                .release_onto(c, tree, &k, here.map(|h| h.0), w.0)
                                .is_empty() =>
                    {
                        self.kept.remove(&activity);
                        Some(k)
                    }
                    Some(k) => {
                        self.carries.insert(activity, k);
                        None
                    }
                    None => None,
                }
            }
            kept => kept,
        };
        let Some(mut carry) = kept else {
            // The last member going takes the crew's node with it: a load with no clear ground to come down on is left
            // where it is held, on the ground and out of the crew, unsupported.
            if last && let Some(mut carry) = self.carries.remove(&activity) {
                self.kept.remove(&activity);
                let rule = match self.without_ground(activity) {
                    true => lowering::NoRest::Nowhere.rule(),
                    false => lowering::NoRest::Unjudged.rule(),
                };
                eprintln!(
                    "worldd: {rule}: {} stays where it is, unsupported as its last carrier goes",
                    show(carry.board)
                );
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                let ground = carry.ground;
                if descent {
                    carry.leave_lowering(tree, now, ground, transfer)?;
                } else {
                    carry.leave_held(tree, now, ground, here.map(|h| h.0), transfer)?;
                }
                let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
                self.activities.stream.extend(effects);
                self.activities.next = tree.next();
                self.left_in_the_air(tree, carry.board, now);
                self.fixed.remove(&ground);
                self.probes.remove(&activity);
                self.retirement_reply(tree, &carry, requested, false);
                let_go(&mut self.activities, tree, activity, w);
                self.unhold(activity);
            }
            // #7408: kept while its landing is judged, as after a lowering: the front's own leave lets it walk on; a
            // partner's stops the front's walk with the carry.
            match self.led.get(&activity).map(|l| l.front) {
                Some(front) if front == body => {
                    self.led.remove(&activity);
                }
                Some(_) => {
                    self.broke.insert(activity, why);
                }
                None => {}
            }
            return Ok(());
        };
        if let Err(r) = self.broke_off(c, &mut carry, tree, now, here, why, Some(by)) {
            self.unhold(activity);
            return Err(r);
        }
        // #5067: the load goes down on its track, its node kept until it rests. The last member going (a retire: a
        // leave of the last waits) takes the node with it, so its load is set down at once.
        if last && carry.lowering() {
            let t0 = carry.hoist.map_or(now, |h| h.t0);
            self.fixed.remove(&carry.ground);
            let found = self.retirement_rest(c, tree, &mut carry, now, retiring, was_lowering);
            self.probes.remove(&activity);
            let rest = found.ok().map(|r| r.0);
            if rest != Some([0, 0]) {
                self.waiting_said.remove(&activity);
                self.load_said.remove(&activity);
                self.say_waiting(
                    tree,
                    (activity, carry.board),
                    (found.map_or_else(|r| r.rule(), |r| r.1), why),
                    (None, rest),
                    BTreeSet::new(),
                    w,
                );
            }
            if let Err(r) = found {
                eprintln!(
                    "worldd: {}: {} stays where it is, unsupported at last retirement",
                    r.rule(),
                    show(carry.board)
                );
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                if descent {
                    carry.leave_lowering(tree, now, carry.ground, transfer)?;
                } else {
                    carry.leave_held(tree, now, carry.ground, here.map(|h| h.0), transfer)?;
                }
            } else {
                let mint = &mut self.mint;
                carry.lower(tree, now, || {
                    mint.mint()
                        .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
                })?;
            }
            let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
            self.activities.stream.extend(effects);
            self.activities.next = tree.next();
            if rest.is_none() {
                self.left_in_the_air(tree, carry.board, now);
            }
            let w = (now, Actor::Soul(by.1), Cause::Intent(by.0));
            if rest.is_some() {
                self.activities.carry_track(
                    tree,
                    activity,
                    carry.board,
                    "souls:released",
                    (t0, now),
                    None,
                    w,
                )?;
            }
            self.retirement_reply(tree, &carry, requested, rest.is_some());
            let_go(&mut self.activities, tree, activity, w);
            self.unhold(activity);
        } else if carry.lowering() {
            self.carries.insert(activity, carry);
        }
        // The front's own leave lets it walk on; a partner's stops the front's walk with the carry.
        if self.led.get(&activity).is_some_and(|l| l.front != body) {
            self.broke.insert(activity, "souls:partner-left");
        }
        if let Some(s) = self.asm.as_mut() {
            s.ended(activity);
        }
        Ok(())
    }

    /// One Soul's leave of `activity` taken by the world ([`Engine::gone_one`], [`Engine::withdraw_members`]), as its
    /// own leave would: a carry breaks off, a crew's hold is let go or its share kept, the one alone holding a part up
    /// keeps holding and is named once (`souls:hold-kept`). `why` says what the rest are told: `souls:member-gone`
    /// for a Soul gone, nothing here for a withdrawn kind (its end is told by [`Engine::withdraw_members`]).
    pub(super) fn leave_for_world(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        activity: Id,
        soul: Id,
        why: WorldLeave,
        now: Micros,
    ) -> Left {
        let world = (now, Actor::World, Cause::World);
        let mut again = false;
        let Some(m) = self
            .activities
            .everyone(activity)
            .and_then(|ms| ms.iter().find(|m| m.soul == soul))
            .cloned()
        else {
            return Left::Not;
        };
        // A fitting crew still owns its workers' tracks until the commit or return.
        // Let the existing world retry free the worker and its parent membership together.
        if self.asm.as_ref().is_some_and(|asm| {
            asm.busy(activity)
                || self.activities.holder(m.body).is_some_and(|child| {
                    steps::member_parent(tree, child) == Some(activity) && asm.busy(child)
                })
        }) {
            return Left::Again;
        }
        let Some((audience, part)) = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| (n.audience(), n.parent()))
        else {
            return Left::Not;
        };
        let ask = Ask {
            soul,
            intent: m.intent,
            at: now,
        };
        // A carry breaks off as at its own leave; a part on its way up or down is asked again later. A crew holding
        // its part with no carry loses the hold only once the leave is taken (below): one left holding keeps it.
        self.rider_before_departure(tree, c, activity, now);
        let carried = self.carries.contains_key(&activity)
            || self.carry_landings.contains_key(&activity)
            || self.raising.contains_key(&activity)
            || self.raise_parked(activity);
        // #9493: its body still has the load, and where the load may land is not judged yet: it holds on until it is down.
        // One of a withdrawn kind does not: its activity ends, as before.
        if carried && let WorldLeave::Gone(since) = why {
            let owed = self.landing_owed(c, tree, activity, m.body, None, now);
            if owed != lowering::Owed::No {
                self.say_owed(tree, activity, now);
                self.slow_down(activity, now);
                if owed == lowering::Owed::Soon {
                    return Left::Again;
                }
                // Nothing here may keep the world from its sleep: asked again once something has changed.
                let n = self.activities.members(activity).map_or(0, <[_]>::len);
                self.held_on.insert((activity, soul), (since, n));
                return Left::Done;
            }
        }
        if carried
            && let Err(r) = self.carrier_leaves(
                c,
                tree,
                activity,
                m.body,
                now,
                (m.intent, soul),
                Departure::Forced(None),
            )
        {
            eprintln!(
                "worldd: gone {} not let go of {}: {r}",
                show(soul),
                show(activity)
            );
            return Left::Again;
        }
        let mut left = self.leave_carrier(tree, c, ask, m.body, activity);
        let mut kept = false;
        if left.as_ref().is_err_and(|r| r.name == "support.holders") {
            // Its share of the hold stays on the crew's node, so the rest hold the part as B18 had it.
            let share = kept_of(tree, activity) + 1;
            let saved = (
                tree.frozen(),
                self.activities.stream.len(),
                self.activities.next,
            );
            let again = self
                .mark(tree, now, activity, audience, share)
                .and_then(|()| {
                    self.activities.next = tree.next();
                    self.activities.leave(
                        tree,
                        c,
                        &mut self.moves,
                        &mut self.due,
                        &mut self.mint,
                        ask,
                        m.body,
                        activity,
                    )
                });
            left = match again {
                Ok(at) => {
                    kept = true;
                    Ok(at)
                }
                // Letting go would drop it even with its share kept (it was the last but the kept shares): its
                // share is not written, and it stays holding.
                Err(r) => {
                    (*tree, self.activities.next) = (saved.0, saved.2);
                    self.activities.stream.truncate(saved.1);
                    Err(match r.name {
                        "support.none" | "support.holders" => refusal("support.none", r.detail),
                        _ => r,
                    })
                }
            };
        }
        let said = match left {
            Ok(_) => {
                self.kept_named.remove(&(activity, soul));
                if !carried {
                    self.drop_grip(tree, activity, m.body, now, world);
                }
                self.activities.next = tree.next();
                // #9552: told of as any body is, the last one too: no mate is left, but the public and the history read it.
                let named = self.told_of(tree, activity, m.body);
                let who = (m.body, soul, named);
                match why {
                    WorldLeave::Gone(since) => self.activities.member_gone(
                        tree,
                        (activity, part),
                        audience,
                        who,
                        since,
                        world,
                    ),
                    WorldLeave::Withdrawn(_) => Ok(()),
                }
            }
            // The part's only holder: it keeps holding (letting go would drop it), named once.
            Err(r) if r.name == "support.none" => {
                let n = self.activities.members(activity).map_or(0, <[_]>::len);
                kept = match why {
                    WorldLeave::Gone(since) => self
                        .kept_named
                        .insert((activity, soul), (since, n))
                        .is_none(),
                    WorldLeave::Withdrawn(_) => {
                        self.withdraw_kept.insert((activity, soul), n) != Some(n)
                    }
                };
                Ok(())
            }
            Err(r) => {
                // #7343: no input reaches a leave refused, other than for support, after its carry broke off (only the
                // structure check or the commit could refuse its unlink); what it wrote stays, so nothing is rolled back.
                debug_assert!(!carried, "a leave refused after its carry broke off: {r}");
                again = true;
                Err(r)
            }
        };
        if let Err(r) = said {
            eprintln!(
                "worldd: gone {} did not leave {}: {r}",
                show(soul),
                show(activity)
            );
        }
        if let (true, Some(part)) = (kept, part) {
            // Out of the crew: to be said when it is back ([`Engine::say_back`]).
            if matches!(why, WorldLeave::Gone(_)) && !self.member(activity, m.body) {
                self.missing.insert((activity, soul), (m.body, part));
            }
            let why = match why {
                WorldLeave::Withdrawn(why @ sim::activity::CLAIMS_NOT_RESTORED) => why,
                _ => replica::activity::MEMBER_GONE,
            };
            // #9552: a Soul is told of as its body is.
            let missing = self.told_of(tree, activity, m.body).then_some(soul);
            if let Err(r) =
                self.say_hold_kept(tree, activity, part, (why, Some(missing)), None, world)
            {
                eprintln!("worldd: a kept hold was not named: {r}");
            }
        }
        if self.activities.members(activity).is_none() {
            self.raising.remove(&activity);
            self.kept_named.retain(|(a, _), _| *a != activity);
            self.missing.retain(|(a, _), _| *a != activity);
            if let Some(s) = self.asm.as_mut() {
                s.ended(activity);
            }
        }
        if again { Left::Again } else { Left::Done }
    }

    /// Holder `body` of crew `activity` leaves the world while the rest of the crew do not hold `part` up alone (N4,
    /// the coordinator's decision of 28 Nov): its share of the hold is kept on the crew's node at once
    /// ([`sim::structure::F_KEPT`], one more), so the bay stays as B18 has it, and it leaves the crew, its membership
    /// link with it: no hold lives only in the engine's member list. Then the first holder left lays the part down beside
    /// its bay ([`Engine::lay_down`], a lone holder's lay-down, through the walkers' maps), its entries caused by the
    /// retire and acted by the retiring Soul. When it cannot be laid down (another part hangs by it, no side has room),
    /// the rest hold it on with the kept share, and another Soul may join them (`souls:hold-kept`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn holder_retired(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        activity: Id,
        part: Id,
        now: Micros,
    ) -> R<()> {
        let audience = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let kept = kept_of(tree, activity);
        self.mark(tree, now, activity, audience, kept + 1)?;
        self.activities.next = tree.next();
        self.activities.leave(
            tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            ask,
            body,
            activity,
        )?;
        let by = (ask.intent, ask.soul);
        let rest = self
            .activities
            .members(activity)
            .and_then(|m| m.iter().find(|m| c.body(m.body).is_some()).map(|m| m.body));
        // #9477: the world's own care for the bay under the leaver's act: it goes on when that act is answered. One asked
        // for by `part:unseat` ends with its act (`crate::answers::asks_a_part`, which tells the two apart by verb).
        let laid = match rest {
            Some(holder) => self.lay_down(tree, c, by, activity, holder, part, now),
            None => Err(refusal("crew.size", show(activity))),
        };
        // In the same commit as the lay-down, which ends the kept share: the world's word of it, its reason the retire
        // (acted by the retiring Soul, #5313 review).
        if laid.is_ok() {
            // Written on the same tree as the lay-down's own entries (`Engine::lay_down`), after them.
            let n = self.activities.stream.len();
            self.activities.next = tree.next();
            self.activities.carry_set_down(
                tree,
                activity,
                part,
                "souls:holder-retired",
                (now, Actor::Soul(by.1), Cause::Intent(by.0)),
            )?;
            let mut more: Vec<Effect> = self.activities.stream.drain(n..).collect();
            for e in &mut more {
                e.envelope.cause = Cause::Intent(by.0);
                e.envelope.actor = Actor::Soul(by.1);
            }
            if let Some(r) = self.asm.as_mut().and_then(|a| a.ready.last_mut()) {
                r.effects.extend(more);
            }
        }
        if let Err(r) = laid {
            eprintln!(
                "worldd: {} not laid down at its holder's retire: {r}; held on by the rest",
                show(part)
            );
            self.kept_word(tree, activity, part, None, now, by)?;
        }
        Ok(())
    }

    /// The last holder `body` of crew `activity` leaves the world while it holds `part` in its bay (0.135 A2), for
    /// `by` (intent, Soul) at `now`. Its hold is kept at once: it keeps counting, for B18, the holders it has now
    /// ([`sim::structure::F_KEPT`]), so the bay stays as B18 had it once the body (and its membership link) is gone.
    /// When the structure can be set down ([`Engine::retire_plan`]), that set-down waits in `Assembly::ready` to be
    /// written as an unseat is, through the walkers' maps and G2 (`crate::answers`), the kept hold's node removed in
    /// the same part; refused there, or with no plan, the hold stays kept (`souls:holder-left-structure-kept`) until
    /// another crew holds, takes or unseats the part ([`Engine::unkeep`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn holder_left(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        body: Id,
        activity: Id,
        part: Id,
        now: Micros,
        by: (Id, Id),
    ) -> R<()> {
        let crew_audience = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let plan = self
            .retire_plan(tree, c, body, activity, part, crew_audience, now, by)
            .unwrap_or_else(|r| {
                eprintln!("worldd: a retiring holder's part has no set-down: {r}");
                None
            });
        // The holders its holds name on the part (#9110: a member the holds do not name holds nothing; the one
        // leaving is among them, B18 having refused its leave) and the share already kept for those who retired
        // before it (#5313 review).
        let holding = holds_on(tree, activity)
            .filter(|h| h.load == part && h.phase != grips::RELEASED)
            .map_or(0, |h| h.holds.len())
            .max(1) as u64
            + kept_of(tree, activity);
        self.mark(tree, now, activity, crew_audience, holding)?;
        match (plan, self.asm.as_mut()) {
            (Some(effects), Some(asm)) => asm.ready.push(crate::assembly::Ready {
                by: Some(by),
                activity,
                step: crate::assembly::Step::Retired,
                effects,
                holders: Vec::new(),
            }),
            _ => self.kept_word(tree, activity, part, Some(body), now, by)?,
        }
        Ok(())
    }

    /// The world's word that kept hold `activity` on `part` stays (`souls:hold-kept`,
    /// `souls:holder-left-structure-kept`), caused by `by`'s intent at `now` and acted by the world: whose act it was is
    /// not told to the one it is said to (#9552). `leaving`: a holder on its way out, still a member.
    pub(super) fn kept_word(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        part: Id,
        leaving: Option<Id>,
        now: Micros,
        by: (Id, Id),
    ) -> R<()> {
        let why = ("souls:holder-left-structure-kept", None);
        let by = (now, Actor::World, Cause::Intent(by.0));
        self.say_hold_kept(tree, activity, part, why, leaving, by)
    }

    /// Says that crew `activity`'s hold on `part` is kept as it stands, and `why` (with the Soul missing, None for one
    /// a member may not see): to each member whose hands are on the part, but one `leaving`, in an entry of its own
    /// (#9552); with none left, once and to nobody, for the log.
    pub(super) fn say_hold_kept(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        part: Id,
        why: (&'static str, Option<Option<Id>>),
        leaving: Option<Id>,
        by: (Micros, Actor, Cause),
    ) -> R<()> {
        let mut to: Vec<Option<Id>> = holds_on(tree, activity)
            .filter(|h| h.load == part && h.phase != grips::RELEASED)
            .into_iter()
            .flat_map(|h| h.holds)
            .map(|k| k.body)
            .filter(|b| Some(*b) != leaving && self.member(activity, *b))
            .map(Some)
            .collect();
        if to.is_empty() {
            to.push(None);
        }
        for holder in to {
            self.activities.next = tree.next();
            self.activities
                .hold_kept(tree, activity, part, why, holder, by)?;
        }
        Ok(())
    }

    /// How a retiring last holder's structure is set down (0.135 A2): each part joined to `part` in the bay (it would
    /// hang by it) laid down first as a lone holder's lay-down lays a part ([`Engine::lay_place`], with no reach), then
    /// `part` itself ([`Engine::holder_rest`]), the set-down named (`souls:carry-set-down`), and the crew's node
    /// removed: one part's entries, caused by `by`. B18 judges all of it together against the tree as it was. `None`
    /// when a part has no room or B18 refuses.
    #[allow(clippy::too_many_arguments)]
    fn retire_plan(
        &mut self,
        tree: &Tree,
        c: &Controller,
        body: Id,
        activity: Id,
        part: Id,
        crew_audience: replica::world_model::Audience,
        now: Micros,
        by: (Id, Id),
    ) -> R<Option<Vec<Effect>>> {
        let audience =
            |t: &Tree, id: Id| t.handle(id).and_then(|h| t.node(h)).map(|n| n.audience());
        let ground = stands(c, body)?.0;
        let mut scratch = tree.frozen();
        let mut laid: Vec<Effect> = Vec::new();
        let mut room = true;
        for hanging in self.joined_in_bay(tree, part) {
            let skip = self.joined_in_bay(&scratch, hanging);
            let Some(a) = audience(&scratch, hanging) else {
                room = false;
                break;
            };
            let Ok((_, place, yaw, load)) =
                self.lay_place(&scratch, c, body, hanging, false, &skip)
            else {
                room = false;
                break;
            };
            let mut carry = Carry::new(
                hanging,
                hanging,
                ground,
                a,
                self.header.clone(),
                self.rules.clone(),
            );
            // Its joints undone, each by the node that owns the link, then the part laid down.
            let unlinks = self.joints_of(&scratch, hanging, a);
            if !unlinks.is_empty() {
                carry.log.next = scratch.next();
                carry.log.write(&mut scratch, now, unlinks)?;
            }
            carry.load = load;
            carry.track.push((now, place, yaw));
            let transfer = self
                .mint
                .mint()
                .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
            carry.set_down_here(&mut scratch, now, ground, None, transfer)?;
            laid.extend(carry.log.parts.drain(..).flatten());
        }
        let rest = match room {
            true => self.holder_rest(&scratch, c, body, part, ground),
            false => None,
        };
        let (header, rules) = (self.header.clone(), self.rules.clone());
        let held = |load: Load, place: Vec3, yaw: replica::pose::Quat| {
            let mut carry = Carry::new(
                activity,
                part,
                ground,
                crew_audience,
                header.clone(),
                rules.clone(),
            );
            carry.load = load;
            carry.track.push((now, place, yaw));
            carry
        };
        // B18 on the whole set-down, as the tree was.
        let whole = match (&rest, self.asm.as_ref()) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some((load, place, yaw, _)), Some(asm)) => {
                let mut probe = held(*load, *place, *yaw);
                let mut t = scratch.frozen();
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                probe.set_down_here(&mut t, now, ground, None, transfer)?;
                let mut all = laid.clone();
                all.extend(probe.log.parts.drain(..).flatten());
                asm.structure().check(tree, &all).is_ok()
            }
        };
        let Some((load, place, yaw, why)) = rest.filter(|_| whole) else {
            return Ok(None);
        };
        let mut effects = laid;
        let mut carry = held(load, place, yaw);
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        carry.set_down_here(&mut scratch, now, ground, None, transfer)?;
        effects.extend(carry.log.parts.drain(..).flatten());
        self.activities.next = scratch.next();
        let n = self.activities.stream.len();
        self.activities.carry_set_down(
            &mut scratch,
            activity,
            part,
            why,
            (now, Actor::Soul(by.1), Cause::Intent(by.0)),
        )?;
        effects.extend(self.activities.stream.drain(n..));
        {
            use replica::effects::{Body, Change, ChangeRec, Rest};
            let mut log = sim::slots::hands::Log::new(
                self.header.clone(),
                self.rules.clone(),
                scratch.next(),
            );
            log.write(
                &mut scratch,
                now,
                vec![(
                    activity,
                    crew_audience,
                    Body::Changes(vec![ChangeRec {
                        change: Change::Remove { node: activity },
                        rest: Rest::new(),
                    }]),
                )],
            )?;
            effects.extend(log.parts.drain(..).flatten());
        }
        // #5374: the bay's waits, in the same part.
        let bay = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.parent());
        if let Some(asm) = self.asm.as_ref() {
            effects.extend(asm.waits_written(&mut scratch, now, bay));
        }
        for e in &mut effects {
            e.envelope.cause = Cause::Intent(by.0);
            e.envelope.actor = Actor::Soul(by.1);
        }
        Ok(Some(effects))
    }
}
