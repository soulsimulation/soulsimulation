//! What the log says of a part, taken into the engine.

use super::*;

impl Engine {
    /// Whether what crew `take.activity` does still waits for its `take` (#10418): a part it takes up, or the raise or
    /// lowering that asked for it.
    pub(super) fn take_awaited(&self, take: &crate::assembly::Ready) -> bool {
        self.taking.contains_key(&take.activity) || self.raises_by(take.activity, take.by)
    }

    /// A lift's own entries moved to `now` when it is written after the tick it was prepared for (#7128): its
    /// `souls:lift` word's track (fields 4 and 5) and its crew's first sample, at the track's start, by how late it
    /// is. Nothing else in the part is a time of the track.
    pub fn lift_from(effects: &mut [Effect], now: Micros) {
        let Some(lift) = Name::new("souls:lift").map(Value::Text) else {
            return;
        };
        let time = |v: Option<&Value>| match v {
            Some(Value::Uint(t)) => Micros::try_from(*t).ok(),
            _ => None,
        };
        let starts: BTreeMap<Id, Micros> = effects
            .iter()
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.fields.get(&3) == Some(&lift))
            .filter_map(|ev| {
                let crew = read_id(ev.fields.get(&1)?).ok()?;
                Some((crew, time(ev.fields.get(&4))?))
            })
            .filter(|(_, t0)| *t0 < now)
            .collect();
        for e in effects.iter_mut() {
            for ev in e.events.iter_mut().flatten() {
                let crew = ev.fields.get(&1).and_then(|v| read_id(v).ok());
                let Some(t0) = crew.and_then(|c| starts.get(&c)).copied() else {
                    continue;
                };
                if ev.fields.get(&3) != Some(&lift) {
                    continue;
                }
                for k in [4, 5] {
                    if let Some(t) = time(ev.fields.get(&k)) {
                        let moved = u64::try_from(t + now - t0).unwrap_or(0);
                        ev.fields.insert(k, Value::Uint(moved));
                    }
                }
            }
            if let replica::effects::Body::Changes(cs) = &mut e.body {
                for c in cs.iter_mut() {
                    if let replica::effects::Change::Motion(m) = &mut c.change
                        && starts.get(&m.node) == Some(&m.at)
                    {
                        m.at = now;
                    }
                }
            }
        }
    }

    /// A crew's lift was written with the walkers' maps or refused (#7128): written, its carry begins now, its
    /// track said from now for as long as it was to take; refused, nothing of it was written and the crew holds
    /// nothing. Either way the acts held meanwhile run again.
    fn lift_written(
        &mut self,
        r: &crate::assembly::Ready,
        written: bool,
        now: Micros,
        live: &Tree,
    ) {
        self.retried.remove(&r.activity);
        if self
            .carry_commits
            .get(&r.activity)
            .is_none_or(|(_, by)| *by != r.by)
        {
            return;
        }
        let Some((mut carry, by)) = self.carry_commits.remove(&r.activity) else {
            return;
        };
        if written {
            // The map's check takes no motion time: a lift written after the tick it was prepared for starts when
            // it is written, its entries moved to then before they were ([`lift_from`]).
            if let Some(h) = carry.hoist.as_mut().filter(|h| h.t0 < now) {
                let duration = h.t1 - h.t0;
                h.t0 = now;
                h.t1 = now + duration;
            }
            self.collect(by);
            if let Some(last) = carry.track.last_mut() {
                last.0 = now;
            }
            self.keep_ends(live, r.activity, carry.board);
            self.carries.insert(r.activity, carry);
        }
        self.unhold(r.activity);
    }

    /// #10060: crew `activity` carries `load` from here with the ends its take or lift gave it, its first two holders
    /// (R107, [`grips::holders_first`]) by its holds on `tree`, until it carries it no more ([`Engine::ends_over`]).
    /// Every step reads who is its front and its back from [`Activities::members`], which answers so meanwhile: read as
    /// they joined, the ends of a crew whose second to join held first changed places, and the load turned in its hands.
    /// Nothing is kept of a crew that holds as it joined. The holds are on the crew's own node, so a restart reads them
    /// the same ([`Engine::restore`]).
    pub(super) fn keep_ends(&mut self, tree: &Tree, activity: Id, load: Id) {
        let holds = holds_on(tree, activity);
        let joined = self.activities.joined(activity);
        let order = grips::holders_first(&joined, holds.as_ref(), load);
        self.activities.carry_as(activity, &order);
    }

    /// The crews that carry no more, at the tick's start and before its acts, are read as they joined again
    /// ([`Engine::keep_ends`]): no load of theirs is in their hands, on its way into a place or back, or yet to be found
    /// again after a restart.
    pub(super) fn ends_over(&mut self) {
        let fits = |a: Id| {
            let mut fitting = self.asm.iter().flat_map(|asm| asm.fitting());
            fitting.any(|(k, _)| k == a)
        };
        let carries = |a: Id| {
            carrying(&self.carries, &self.carry_commits, &self.carry_landings, a)
                || self.riding.iter().any(|(r, _)| *r == a)
                || fits(a)
        };
        let over: Vec<Id> = (self.activities.carried_as())
            .filter(|a| !carries(*a))
            .collect();
        for a in over {
            self.activities.carry_as(a, &[]);
        }
    }

    /// A crew's landing was written with the walkers' maps or refused (#7128). Written, the load rests and the carry
    /// is over. Refused, the carry keeps holding the load where its track left it and its landing is prepared
    /// again each tick; the set-down that asked for it is answered by its refusal, so the wait is the world's.
    pub(super) fn landing_written(
        &mut self,
        r: &crate::assembly::Ready,
        written: bool,
        _now: Micros,
    ) {
        if !self.same_landing(r) {
            return;
        }
        self.retried.remove(&r.activity);
        let Some((mut carry, _)) = self.carry_landings.remove(&r.activity) else {
            return;
        };
        // Its set-down is answered with this commit (`crate::answers`), not again when the carry ends.
        self.answering.remove(&r.activity);
        self.probes.remove(&r.activity);
        if written {
            self.landing_waits.remove(&r.activity);
            self.lift_contacts.remove(&r.activity);
            // A pending landing was already absent from the moving
            // crews cache key. Its map may not see a low loose solid.
            self.fixed.remove(&carry.ground);
            self.landed.insert(r.activity);
        } else {
            if let Some(h) = carry.hoist.as_mut() {
                h.by = None;
                h.clock.held_off =
                    (self.landing_waits.get(&r.activity)).is_some_and(|v| !v.is_empty());
            }
            self.carries.insert(r.activity, carry);
        }
        // The acts held meanwhile run again: against a landed load, or a carry still lowering (whose last member's
        // leave waits again).
        self.unhold(r.activity);
    }

    /// A take or a seating was committed (`written`) or refused at its commit: a committed take starts its crew's
    /// carry (B9's samples between its carriers); a refused one leaves the crew holding nothing.
    pub fn part_written(
        &mut self,
        r: &crate::assembly::Ready,
        written: bool,
        now: Micros,
        live: &Tree,
    ) {
        self.part_committed(r, written, now, live, None)
    }

    pub(crate) fn part_committed(
        &mut self,
        r: &crate::assembly::Ready,
        written: bool,
        now: Micros,
        live: &Tree,
        controller: Option<&Controller>,
    ) {
        if r.step == crate::assembly::Step::Laid {
            self.laying.remove(&r.activity);
        }
        if written
            && r.step.seating()
            && let Some(asm) = self.asm.as_mut()
        {
            asm.reset_filled(live);
        }
        if r.step == crate::assembly::Step::GenericLanding {
            self.landing_written(r, written, now);
            return;
        }
        if r.step == crate::assembly::Step::GenericLift {
            self.lift_written(r, written, now, live);
            return;
        }
        if r.step == crate::assembly::Step::LetDown {
            self.let_down_written(r, written);
            return;
        }
        if r.step == crate::assembly::Step::Forced {
            self.forced_written(r, written, now, live);
            return;
        }
        let Some((intent, soul)) = r.by else {
            return;
        };
        // Written or refused for good: its retries of stale maps are over.
        self.retried.remove(&r.activity);
        self.seat_since.remove(&r.activity);
        // #10418: a take nobody waits for any more: what its crew does since is not touched.
        if r.step == crate::assembly::Step::Taken && !self.take_awaited(r) {
            return;
        }
        // #7773: the part a member was kept for lies on the ground, so the world asks again to let that member go. Not
        // under its own kept leave, which goes through now and is answered as its Soul's.
        if r.step == crate::assembly::Step::Laid
            && written
            && !self.leave_waits.contains_key(&intent)
        {
            self.withdraw_kept.retain(|(a, _), _| *a != r.activity);
        }
        // #5067: a raise's or a lowering's own commits.
        if self.raising.contains_key(&r.activity)
            && matches!(
                r.step,
                crate::assembly::Step::Taken | crate::assembly::Step::Seated
            )
        {
            self.raise_written(r, written, now, live);
            return;
        }
        let taking = self.taking.remove(&r.activity);
        // #5067: a set-in's track, said ended as its part is seated.
        let fit = self
            .asm
            .as_ref()
            .and_then(|a| a.set_in_times(r.activity))
            .filter(|_| written && r.step.seating());
        if let Some(asm) = self.asm.as_mut() {
            asm.written(r.activity, r.step, written);
        }

        if r.step == crate::assembly::Step::Retired {
            self.retried.remove(&r.activity);
            // A retiring holder's structure set down (its kept hold's node gone with it) is forgotten here; refused
            // (by the walkers' maps, G2 or B18), the hold stays kept.
            if written {
                self.activities.forgotten(r.activity);
                if let Some(asm) = self.asm.as_mut() {
                    asm.ended(r.activity);
                }
                return;
            }
            let mut tree = live.frozen();
            let part = tree
                .handle(r.activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent());
            if let Some(part) = part {
                let by = (intent, soul);
                match self.kept_word(&mut tree, r.activity, part, None, now, by) {
                    Ok(()) => self.collect(Some((intent, soul))),
                    Err(e) => eprintln!("worldd: a kept hold was not named: {e}"),
                }
            }
            return;
        }
        // A lay-down at a holder's retire refused at its commit (another part hangs by it, a body came where it would
        // lie): the rest hold it on with the retired share kept, and the world says so (#5313 review).
        if r.step == crate::assembly::Step::Laid && !written {
            let mut tree = live.frozen();
            if kept_of(&tree, r.activity) > 0
                && let Some(part) = tree
                    .handle(r.activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent())
            {
                let by = (intent, soul);
                match self.kept_word(&mut tree, r.activity, part, None, now, by) {
                    Ok(()) => self.collect(Some((intent, soul))),
                    Err(e) => eprintln!("worldd: a kept hold was not named: {e}"),
                }
                return;
            }
        }
        if r.step != crate::assembly::Step::Taken {
            // A seating refused at its commit is stopped where its track ended.
            let mut tree = live.frozen();
            // #5067: a part seated is let go of, unless its crew stays on holding it (a frame in a bay: their node moved
            // under it).
            if r.step.seating() && written {
                self.set_sides.remove(&r.activity);
                self.set_held.remove(&r.activity);
                let word = (now, Actor::Soul(soul), Cause::Intent(intent));
                if let Some((part, t0, t1)) = fit {
                    self.activities.next = tree.next();
                    if let Err(e) = self.activities.carry_track(
                        &mut tree,
                        r.activity,
                        part,
                        "souls:fitted",
                        (t0, t1),
                        None,
                        word,
                    ) {
                        eprintln!("worldd: a set-in's end was not said: {e}");
                    }
                }
                let holds = holds_on(&tree, r.activity).map(|h| h.load);
                let under = tree
                    .handle(r.activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent());
                // A frame held in its bay: its holders' hands on its posts at a standing body's height (#5067).
                let said = match holds.filter(|_| under == holds) {
                    Some(part) => {
                        let w = self.half_width(&tree, part);
                        self.stances.insert(r.activity);
                        hold_standing(&mut self.activities, &mut tree, r.activity, w, word)
                    }
                    None => regrip(
                        &mut self.activities,
                        &mut tree,
                        r.activity,
                        grips::RELEASED,
                        None,
                        word,
                    ),
                };
                if let Err(e) = said {
                    eprintln!(
                        "worldd: the grips of {} were not let go: {e}",
                        show(r.activity)
                    );
                }
                self.collect(Some((intent, soul)));
            }
            self.stop_refused(&mut tree, now);
            return;
        }
        let Some((ground, at, turn, span, sides, from, lay, rested, admitted, unseat, held)) =
            taking
        else {
            return;
        };
        let part = self
            .asm
            .as_ref()
            .and_then(|a| a.held.get(&r.activity).copied());
        let audience = live
            .handle(r.activity)
            .and_then(|h| live.node(h))
            .map(|n| n.audience());
        // A take or an unseat committed ends the kept holds on the part (0.135 A2): they rode out with it.
        if written && let Some(p) = part {
            let mut tree = live.frozen();
            let ask = Ask {
                soul,
                intent,
                at: now,
            };
            match self.unkeep(&mut tree, p, r.activity, ask) {
                Ok(()) => self.collect(Some((intent, soul))),
                Err(e) => eprintln!("worldd: a kept hold did not end at a take: {e}"),
            }
        }
        // #10060: from here to where the carry is over its ends are those the take read, as its holds are said next.
        if written && let Some(p) = part {
            self.keep_ends(live, r.activity, p);
        }
        // #8511: a part whose way out of its place has more than one leg leaves on the track a refused set-in goes
        // back on, and is handed to its crew's carry where that ends ([`Engine::came_back`]).
        let way = self.ways_out.remove(&r.activity).filter(|_| written);
        if let (Some((frame, legs, reach, fed)), Some(part)) = (way, part) {
            // #9169: fed out, its walkers walk back beside it and those who let go are not said to hold it until
            // it is back within their reach.
            let fed_walks = fed.as_ref().map(|f| f.walks.clone()).unwrap_or_default();
            let fed_lets: Option<Vec<Id>> = fed
                .as_ref()
                .map(|f| f.lets.iter().map(|(b, _)| *b).collect());
            // #9142: those apart from the crew who hold it on its way out, and who of them has it as it sets off.
            let fed_takes = fed.as_ref().map(|f| f.takes.clone()).unwrap_or_default();
            let holding: Vec<Id> = self
                .activities
                .members(r.activity)
                .map(|m| m.iter().map(|m| m.body).collect())
                .unwrap_or_default();
            let mut tree = live.frozen();
            let word = (now, Actor::Soul(soul), Cause::Intent(intent));
            let started = self.asm.as_mut().map(|asm| {
                let w = crate::assembly::Withdrawal {
                    part,
                    from: frame,
                    place: from,
                    legs,
                    by: (intent, soul),
                    ground,
                    reach,
                    span,
                    holding,
                    fed,
                };
                let effects = asm.withdraw(&mut tree, now, r.activity, w);
                let until = asm
                    .tracks(now)
                    .into_iter()
                    .find(|t| t.activity == r.activity)
                    .map(|t| t.until);
                (effects, until)
            });
            match started {
                Some((Ok(effects), until)) => {
                    self.send(vec![((intent, soul), effects)]);
                    if let Some(l) = self.held_load(live, part, admitted) {
                        self.set_held.insert(r.activity, (l, None, false));
                    }
                    self.grip(&mut tree, r.activity, part, &sides, grips::RETURN, word);
                    let points = [&self.grips, &self.hand_overs];
                    let points = Self::grips_held(points, &self.loads, &tree, r.activity);
                    let takes: Vec<_> = (fed_takes.iter())
                        .filter_map(|(body, at, ..)| hand_down::taken_at(&points, *body, *at))
                        .collect();
                    let said = match (&fed_lets, holds_on(&tree, r.activity)) {
                        (Some(lets), Some(full)) => {
                            let mut h = full.clone();
                            h.holds.retain(|x| !lets.contains(&x.body));
                            let first = |b: Id| fed_takes.iter().any(|t| t.0 == b && t.3.is_none());
                            let first = takes.iter().filter(|(_, hold)| first(hold.body));
                            h.holds.extend(first.map(|(_, hold)| hold.clone()));
                            if !takes.is_empty() {
                                self.fed_takes.insert(r.activity, takes);
                            }
                            h.phase = grips::RETURN.to_owned();
                            h.since = now;
                            h.until = until;
                            self.fed_holds.insert(r.activity, full);
                            self.fed_outs.insert(r.activity);
                            self.activities.next = tree.next();
                            self.activities.carry_grips(&mut tree, r.activity, &h, word)
                        }
                        _ => regrip(
                            &mut self.activities,
                            &mut tree,
                            r.activity,
                            grips::RETURN,
                            until,
                            word,
                        ),
                    };
                    if let Err(e) = said {
                        eprintln!(
                            "worldd: the grips of {} were not said: {e}",
                            show(r.activity)
                        );
                    }
                    if !fed_walks.is_empty() {
                        let span = self
                            .asm
                            .as_ref()
                            .and_then(|s| s.slide_back(r.activity, now))
                            .unwrap_or(until.map_or(0, |u| u - now));
                        self.walk_back.retain(|(a, _, _)| *a != r.activity);
                        self.walk_back
                            .extend(fed_walks.iter().map(|w| (r.activity, ground, w.back(span))));
                    }
                    self.set_sides.insert(r.activity, sides);
                    self.collect(Some((intent, soul)));
                    return;
                }
                // Never left where it was with no track: the take's own straight track, as before.
                Some((Err(e), _)) => eprintln!("worldd: a part's way out did not start: {e}"),
                None => {}
            }
        }
        let Some(asm) = self.asm.as_mut() else {
            return;
        };
        match (written, part, audience) {
            (true, Some(part), Some(audience)) => {
                let mut carry = Carry::new(
                    r.activity,
                    part,
                    ground,
                    audience,
                    self.header.clone(),
                    self.rules.clone(),
                );
                if let Some(l) = self.held_load(live, part, admitted) {
                    carry.load = l;
                }
                // A take broken off on its track sets the part back only where it rested on the ground; one taken out
                // of a slot or a stand, already unjoined, goes straight down from where it is.
                carry.back = rested;
                let mut tree = live.frozen();
                let word = (now, Actor::Soul(soul), Cause::Intent(intent));
                // #5067: the take is a track from where the part was into its carriers' hands, said as a lift's is; its
                // carriers' span at the take is kept (a carry they let drift apart breaks off, 0.135 C3).
                // Who holds which grip is said as it is true (#5067): `souls:lift` while the part is on its way into
                // their hands, `souls:carry` once it is there (`souls:lifted`, or at once with no track).
                let mut phase = grips::CARRY;
                let took = carry
                    .take_up(now, from, (at, turn), span, (ground, lay.0, lay.1), !held)
                    .map(|times| {
                        // An unseat's way out of its slot at a set-in's pace (#5067): `distance / 0.4 m/s`, 0.6 s at least.
                        match carry.hoist.as_mut().filter(|_| unseat) {
                            Some(h) => {
                                let d = |a: i64, b: i64| i128::from(a - b).pow(2);
                                let far = (d(h.to.0.x, h.from.0.x)
                                    + d(h.to.0.y, h.from.0.y)
                                    + d(h.to.0.z, h.from.0.z))
                                .isqrt();
                                h.t1 = now
                                    + crate::assembly::set_in_time(
                                        i64::try_from(far).unwrap_or(i64::MAX),
                                    );
                                (times.0, h.t1)
                            }
                            None => times,
                        }
                    });
                match took {
                    Ok(times) => {
                        phase = grips::LIFT;
                        self.take_lifting.insert(r.activity);
                        self.activities.next = tree.next();
                        if let Err(e) = self.activities.carry_track(
                            &mut tree,
                            r.activity,
                            part,
                            "souls:lift",
                            times,
                            None,
                            word,
                        ) {
                            eprintln!("worldd: a take's track was not said: {e}");
                        }
                    }
                    Err(e) => {
                        eprintln!("worldd: a take's track did not start: {e}");
                        carry.track.push((now, at, turn));
                        carry.span = span;
                    }
                }
                self.grip(&mut tree, r.activity, part, &sides, phase, word);
                carry.sides = sides;
                // #8784: the floor it works on is kept on its node from its first tick, as a lift's is.
                if let Err(e) = carry.keep_floor(&mut tree, now) {
                    eprintln!("worldd: a take's floor was not kept: {e}");
                }
                self.lift_contacts.remove(&r.activity);
                if phase == grips::LIFT
                    && let Some(pickup) = controller
                        .and_then(|c| contact::Pickup::capture(self, &tree, c, &carry, now))
                {
                    self.lift_contacts.insert(r.activity, pickup);
                }
                self.carries.insert(r.activity, carry);
                self.collect(Some((intent, soul)));
            }
            _ => asm.written(r.activity, r.step, false),
        }
    }
}
