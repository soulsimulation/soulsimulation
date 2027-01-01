//! What the engine does in a tick, and what follows when a goal is over or a body has gone.

use sim::activity::WaitSaid;
use sim::activity::offer::Agreed;

use super::*;

impl Engine {
    /// #8136: what some have agreed to begins once the last of them is free, whatever let go of them: looked at after the
    /// tick's leaves and ends, when somebody it waits for has come free, or it waits for something else than before. Why
    /// one waits is told to its members, from the first tick on, once for each reason and whom it names.
    fn begin_agreed(
        &mut self,
        live: &Tree,
        (c, slots, town): (&mut Controller, &Slots, &sim::walk::town::Town),
        tree: &mut Option<Tree>,
        now: Micros,
    ) {
        let at_own = std::mem::take(&mut self.at_own);
        let (library, entries) = (&self.library, &self.entries);
        let mut ready = |tree: &Tree, c: &Controller, what: Agreed<'_>| {
            near_enough::agreed(
                (c, slots),
                (&library[..], tree, &**entries),
                what,
                &at_own,
                now,
            )
        };
        let seen = tree.as_ref().unwrap_or(live);
        if !self.activities.agreed_free(c) && !self.activities.agreed_changed(seen, c, &mut ready) {
            self.activities.none_waited(c);
            return;
        }
        let tr = tree.get_or_insert_with(|| live.frozen());
        self.activities.next = tr.next();
        let (begun, waits) = (self.activities).begin_agreed(tr, c, &mut self.due, now, &mut ready);
        for (activity, w) in waits {
            let w = near_enough::told(w);
            let said = WaitSaid {
                kept: false,
                summary: None,
                somebody: false,
                leaving: &[],
                who: &w.who,
            };
            let told = (self.activities).member_wait(tr, activity, now, (&w.why, None), said);
            if let Err(r) = told {
                eprintln!("worldd: why {} waits was not told: {r}", show(activity));
            }
        }
        for (activity, ask) in begun {
            // As a start by a yes does ([`Engine::act`]): whose hands are on the part, and the kept holds on it end.
            let who: Vec<Id> = (self.activities.members(activity).unwrap_or_default().iter())
                .map(|m| m.body)
                .collect();
            let by = (now, Actor::Soul(ask.soul), Cause::Intent(ask.intent));
            let part = (tr.handle(activity).and_then(|h| tr.node(h))).and_then(|n| n.parent());
            let done = (self.hold_on_part(tr, (c, town), activity, &who, true, by))
                .and_then(|()| part.map_or(Ok(()), |p| self.unkeep(tr, p, activity, ask)));
            if let Err(r) = done {
                eprintln!("worldd: the holds of {} were not said: {r}", show(activity));
            }
        }
        self.activities.next = tr.next();
        self.begin_moves(tr, c, now);
    }

    /// The engine's part of a tick at `now`: its due timers (a leave let go, an offer or a pair lapsed), then one
    /// sample of each carry between its carriers, checked against the fixed geometry of its ground as the walkers'
    /// ground `versions` have it (0.135 C7).
    pub fn tick(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        now: Micros,
    ) {
        let versions = &town.versions;
        let seen = (town.ground, versions.of(town.ground));
        if self.passages.0 != Some(seen) {
            self.passages = (Some(seen), town.passages_on_ground());
        }
        // #9440: read whole once, at the start's first tick, before anybody is here to wait for it: a carry's readings
        // from then on read only what has changed.
        if !std::mem::replace(&mut self.ground_read, true)
            && let Err(e) = Fixed::of(live, town.ground)
        {
            eprintln!("worldd: the ground's fixed geometry was not read: {e}");
        }
        self.landed.clear();
        self.ends_over();
        self.retain_departures();
        self.settle_departures(live, c);
        self.say_back(live, now);
        self.feeds_kept.retain(|_, k| now - k.at < FEED_KEPT);
        if !self.steered.is_empty() {
            let home = crate::carrier::settle(live, slots, &mut self.steered, now);
            self.out.extend(home);
        }
        let home = |t: Id| Some(live.node(live.handle(t)?)?.place()?.position);
        slots.near_on_the_way(c, &home, now);
        self.drives_tick(live, c, slots, town, now);
        // #5374: at the start's first tick, each assembly's facts where they are absent or not what they are now; E209:
        // again after a creator's edit.
        if let Some(asm) = self.asm.as_mut() {
            self.waits.extend(asm.start_waits(live, now));
            if std::mem::take(&mut self.edited) {
                self.waits.extend(asm.facts(live, now));
            }
        }
        // #11169: the courses of what an edit put down, and of what the start found with none (Eden's launch balloon on a
        // world seeded before its rides flew).
        for given in slots.courses_given() {
            self.out
                .extend(crate::carrier::begin(live, slots, given, now));
        }
        // N14: the courses of the rides whose runs were registered (a start) or registered again (a god edit).
        let changed = slots.runs_changed();
        if !changed.is_empty() {
            self.out.extend(slot_courses(live, slots, &changed, now));
        }
        // N14: a ride's trip ends when its seats next come to a stop: what its start form set goes back (a cable car's
        // `under_way`), so a ride set off once is boarded again.
        for (thing, ends) in slots.trip_ended(now) {
            self.out.extend(trip_end(live, thing, &ends, now));
        }
        let mut tree = None;
        self.count_in_the_air(live, &mut tree, now);
        self.let_down(live, c, now);
        self.activities.walk_up_again(now);
        self.start_member_moves(live, c, now, &mut tree);
        while let Some(t) = self.due.fire(now) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            // A role's move (0.134 T1): its phases end here, and at contact its reach is asked again.
            let aimed = self
                .moves
                .instance_of(&t)
                .and_then(|n| self.moves.record(n));
            if let Some((body, target)) = aimed.map(|r| (r.body, r.target)) {
                let feet = Feet::of(c, tr, &self.entries, [body, target], now);
                let _ = self.moves.fire(c, &mut self.due, &mut self.mint, &feet, &t);
                continue;
            }
            if self
                .activities
                .fire(c, &mut self.moves, &mut self.due, &t)
                .is_none()
            {
                let _ = self.activities.lapse(tr, &t);
            }
        }
        // #11349: a dance goes on by itself after a restart, from the next beat. #11547: after a rest in a round, its next
        // movement starts, though nothing else happens now.
        let (resumed, due) = (self.activities.resumed(), self.activities.start_due(now));
        if resumed || due {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
        }
        if let Some(tr) = tree.as_mut() {
            self.begin_moves(tr, c, now);
        }
        // B10: a creator's edit that removed a thing took the activity bound to it: its members are let go at once.
        if self.activities.stranded(live) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            for a in self.activities.release_gone(tr, c, now) {
                self.carries.remove(&a);
                // A raise's crew gone (review of #5264): its raise is over, never waited on.
                self.raising.remove(&a);
                self.unhold(a);
            }
        }
        // B10: an unstarted activity past its expiry that no offer or pair waits on (a proposal, or an offer a restart
        // did not keep) ends, with its role links.
        if self.activities.expiring(now) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            self.activities.expire(tr, now);
        }
        let _ = self.activities.settle(c, &self.moves, &mut self.due);
        // A handshake, a hug or a high-five whose moves have ended ends: both arms free (0.134 T1).
        if self.activities.finishing() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            for (body, r) in
                self.activities
                    .finish(tr, c, &mut self.moves, &mut self.due, &mut self.mint, now)
            {
                eprintln!("worldd: {} did not leave its touch: {r}", show(body));
            }
            // #10932: the next movement of a list begins as the one before it has ended for all.
            if self.activities.goes_on() {
                self.begin_moves(tr, c, now);
            }
        }
        self.begin_agreed(live, (c, slots, town), &mut tree, now);
        // 0.135 C3: loads found riding at a restart are set down where their carry last had them.
        // #9464: all are held at the first tick, and one is set down a tick, the first at once: each tick is saved
        // before the next begins, so a start cut short leaves less for the one after it.
        let first = !self.riding.is_empty();
        if let Some(n) = &self.note
            && !(n.build == self.build && self.riding.contains(&(n.crew, n.load)))
        {
            eprintln!(
                "worldd: the note of {} is of another build or a load no longer held, and is ignored",
                show(n.load)
            );
        }
        let note = self.note.take();
        if first {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.hold_riders(tr, c, slots, note, now);
        }
        if !self.left.is_empty() {
            self.left_over(tree.get_or_insert_with(|| live.frozen()), now);
        }
        // One set down otherwise is owed nothing more.
        let (held, kept) = (&self.carries, &self.kept);
        self.owed
            .retain(|a| held.contains_key(a) && kept.contains_key(a));
        // None at a first tick that left a load held: that is on the disk before another's work can end the process.
        let told = first && !self.left_now.is_empty();
        let turn = if told || self.kept.is_empty() || self.carries.is_empty() {
            None
        } else {
            self.kept_turn(tree.get_or_insert_with(|| live.frozen()), c, now)
        };
        // Found quick, one is owed from the next tick on: that is on the disk first.
        if !self.left.is_empty() {
            self.trials(tree.get_or_insert_with(|| live.frozen()), now);
        }
        let mut judged = turn;
        if let Some(a) = turn {
            self.kept_last = Some(a);
            if self.owed.contains(&a) {
                let tr = tree.get_or_insert_with(|| live.frozen());
                self.rider_down(tr, c, a, now);
                // Judged at this tick already.
                judged = None;
            }
        }
        // Those still waiting for their turn are told so, once.
        for a in self.owed.clone() {
            if !self.waiting_said.contains_key(&a)
                && let Some(load) = self.carries.get(&a).map(|k| k.board)
            {
                let tr = tree.get_or_insert_with(|| live.frozen());
                let world = (now, Actor::World, Cause::World);
                let rule = (OWED, RESTARTED);
                self.say_waiting(tr, (a, load), rule, (None, None), BTreeSet::new(), world);
            }
        }
        self.retain_contacts(tree.as_ref().unwrap_or(live), c);
        let mut pending_loss = BTreeSet::new();
        let mut pickups = std::mem::take(&mut self.lift_contacts);
        pickups.retain(|a, h| {
            self.carries
                .get(a)
                .or_else(|| self.carry_landings.get(a).map(|r| &r.0))
                .is_some_and(|k| {
                    let t = tree.as_ref().unwrap_or(live);
                    h.current(self, t, c, k)
                        || (h.awaiting_loss(self, t, c, k, now) && pending_loss.insert(*a))
                })
        });
        self.lift_contacts = pickups;
        // #9914: who stood in the way, and what a crew was told of its load, end with that carry, also when nothing else
        // is carried: its next load is another wait. Told stays while the landing is written, so [`Engine::say_owed`]
        // says once that it is not judged yet, whoever stood in the way before.
        let (carries, landings) = (&self.carries, &self.carry_landings);
        self.waiting_said.retain(|a, _| carries.contains_key(a));
        self.slow.retain(|a, _| carries.contains_key(a));
        self.load_said
            .retain(|a, _| carries.contains_key(a) || landings.contains_key(a));
        if !self.carries.is_empty() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            let mut gone = Vec::new();
            let mut apart = Vec::new();
            let mut offs = BTreeMap::new();
            let mut step = Vec::new();
            let mut lower = Vec::new();
            let mut again = Vec::new();
            // A carry that ended any other way (set down when asked, its crew gone) is no longer kept.
            let carries = &self.carries;
            self.kept.retain(|a, _| carries.contains_key(a));
            // Of the place it is held at: a crew that carried its load on is looked for anew.
            let kept = &self.kept;
            self.no_ground.retain(|a| kept.contains_key(a));
            let without = &self.no_ground;
            self.unworked.retain(|a| without.contains(a));
            self.between.retain(|a, _| kept.contains_key(a));
            self.elsewhere
                .retain(|a, _| carries.contains_key(a) || self.carry_landings.contains_key(a));
            self.unjudged.retain(|a, _| carries.contains_key(a));
            self.refused.retain(|a| carries.contains_key(a));
            let kept = &self.kept;
            self.kept_judged.retain(|a| kept.contains_key(a));
            self.kept_more.retain(|a, _| kept.contains_key(a));
            // #7353: an ended carry's verdicts go; one still out is kept, so its answer finds it (one out at a time, in
            // the order sent).
            self.probes.retain(|a, p| {
                if !carries.contains_key(a) && !self.carry_landings.contains_key(a) {
                    p.retain(|x| x.fit.is_some() || x.answer.is_none());
                }
                !p.is_empty()
            });
            for (activity, carry) in &self.carries {
                // Never act on a proposed grip change. Next tick even
                // a failed write faces the complete live check again.
                if pending_loss.contains(activity) {
                    continue;
                }
                // #5067: a load on its way down keeps to its track, whoever has gone.
                if carry.lowering() {
                    lower.push(*activity);
                    continue;
                }
                // #9464: of those kept, one is judged at a tick ([`Engine::kept_turn`]).
                if self.kept.contains_key(activity) && judged != Some(*activity) {
                    continue;
                }
                let carriers = self
                    .activities
                    .members(*activity)
                    .map(|m| m.iter().map(|m| m.body).collect::<Vec<_>>());
                let (f, k) = match carriers.as_deref() {
                    // A single survivor may only keep the checked
                    // emergency return. Never promote a side to an end
                    // or authorize another lift or walk.
                    Some([sole])
                        if self.waiting_at_pickup(carry)
                            && self.activities.holder(*sole) == Some(*activity)
                            && stands_on(tr, c, carry.ground, *sole).is_ok()
                            && carry.sides.iter().all(|(b, _)| b == sole) =>
                    {
                        again.push(*activity);
                        continue;
                    }
                    Some([f, k, ..]) => (*f, *k),
                    _ => {
                        gone.push(*activity);
                        continue;
                    }
                };
                // A carrier with no body (retired, or gone from the world) has left (0.135 A2's review).
                let (fb, kb) = (f, k);
                // #9122: each read in the carry's own frame, wherever it stands.
                let (Ok(f), Ok(k)) = (
                    stands_on(tr, c, carry.ground, f),
                    stands_on(tr, c, carry.ground, k),
                ) else {
                    gone.push(*activity);
                    continue;
                };
                // 0.135 C5: a side carrier with no body has left, as its ends.
                let mut sides = BTreeMap::new();
                for (b, _) in &carry.sides {
                    if let Ok(at) = stands_on(tr, c, carry.ground, *b) {
                        sides.insert(*b, at);
                    }
                }
                if sides.len() < carry.sides.len() {
                    gone.push(*activity);
                    continue;
                }
                // #7259: a carry kept from a break-off never steps; it is judged again (a carrier gone, above, is not
                // kept: nobody holds its end).
                if self.kept.contains_key(activity) {
                    again.push(*activity);
                    continue;
                }
                // 0.135 C3: one stopped (or its connection is gone) while the other walked on; C5, a side carrier
                // drifted from its place.
                let forced = self.test_apart && self.asides.contains_key(activity);
                if carry.stretched(f, k) || carry.side_apart(f, k, &sides).is_some() || forced {
                    apart.push(*activity);
                    // #5441: who is off its place, how far, and what is in its way.
                    let lead = self.led.get(activity).map(|l| l.front);
                    let span = span_now(carry, self.led.get(activity), super::apart(f, k));
                    let o = off_place((span, &carry.sides), [(fb, f), (kb, k)], &sides, lead);
                    let on = (carry.ground, level_of(carry, None));
                    let others = self.others_on(c, tr, on, *activity, now);
                    let thing = in_the_way(tr, carry.ground, *activity, o.at, o.place, &others);
                    offs.insert(*activity, (o, thing));
                } else {
                    step.push((*activity, [fb, kb], f, k));
                }
            }
            self.test_apart &= apart.is_empty();
            for (list, why, keep) in [
                (gone, "souls:partner-left", false),
                (apart, "souls:carriers-apart", true),
            ] {
                for a in list {
                    let Some(mut carry) = self.carries.remove(&a) else {
                        continue;
                    };
                    let work = self.work.clone();
                    let _on = work.on(a, carry.board);
                    // #6300: a step its crew took with it at an earlier tick of the controller is its last sample.
                    self.joint_held.remove(&a);
                    write_before_break(&mut carry, tr, now);
                    // #7259: never onto a body outside the crew: kept held while one stands there. A carrier gone from
                    // the world leaves nobody holding its end: that carry is not kept.
                    let world = (now, Actor::World, Cause::World);
                    // #7270: a carrier gone is never kept while the load can come down: on clear ground beside.
                    let kept_here = self.kept.get(&a).and_then(|k| k.1);
                    let kept = match keep {
                        true => self.kept_over(c, tr, carry, None, why, world),
                        false => self.gone_down(c, tr, carry, kept_here, why, world, true),
                    };
                    let Some(mut carry) = kept else {
                        // #7408: a led carry kept while its landing is judged stops its walk now, said as it would be.
                        if keep
                            && self.led.contains_key(&a)
                            && self.kept_judged.contains(&a)
                            && let (Some((o, t)), Some(k)) = (offs.remove(&a), self.carries.get(&a))
                        {
                            self.broke.insert(a, why);
                            let rest = k.track.last().map_or(Vec3::ZERO, |s| s.1);
                            let next =
                                apart_next(rest, " if clear", a, k.board, self.asm.is_some());
                            self.broke_said
                                .insert(a, format!("{}; {next}", off_words(&o, t)));
                            self.kept_more.insert(a, off_fields(&o, t));
                        }
                        continue;
                    };
                    let off = offs.remove(&a);
                    let more = off.map_or_else(BTreeMap::new, |(o, t)| off_fields(&o, t));
                    // A carry kept since a restart has no sample: it comes down from where it was found, and the
                    // crew's node says so (#5665).
                    let found = self.kept.get(&a).copied().filter(|k| k.1.is_some());
                    let here = found.and_then(|k| k.1);
                    let load = carry.board;
                    match self.broke_off_with(c, &mut carry, tr, now, here, why, None, more) {
                        // A crew's part set down is no longer its own (0.135 A2).
                        Ok(()) => {
                            if let Some((o, t)) = off {
                                let rest = carry.track.last().map_or(Vec3::ZERO, |s| s.1);
                                let next = apart_next(rest, "", a, carry.board, self.asm.is_some());
                                self.broke_said
                                    .insert(a, format!("{}; {next}", off_words(&o, t)));
                            }
                            if carry.lowering() {
                                self.carries.insert(a, carry);
                            }
                            if let Some((was, _)) = found {
                                self.set_down_by_world(tr, now, a, load, was);
                            }
                            if self.led.contains_key(&a) {
                                self.broke.insert(a, why);
                            }
                            if let Some(s) = self.asm.as_mut() {
                                s.ended(a);
                            }
                        }
                        Err(r) => {
                            eprintln!("worldd: a carry was not set down: {r}");
                            self.unhold(a);
                        }
                    }
                }
            }
            // #7259: each carry kept from a break-off is judged again; once the place is clear it breaks off as it would
            // have (a restart's, from where the node was found, and said on the crew's node, #5665).
            for a in again {
                let (Some(carry), Some((why, here))) =
                    (self.carries.remove(&a), self.kept.get(&a).copied())
                else {
                    continue;
                };
                let work = self.work.clone();
                let _on = work.on(a, carry.board);
                let world = (now, Actor::World, Cause::World);
                self.barred = None;
                let Some(mut carry) = self.kept_or_down(c, tr, carry, here, why, world) else {
                    if !self.probe_out(a) {
                        let barred = self.barred.take();
                        self.slow_judged(tr, c, a, barred, now);
                    }
                    continue;
                };
                let load = carry.board;
                let more = self.kept_more.remove(&a).unwrap_or_default();
                match self.broke_off_with(c, &mut carry, tr, now, here, why, None, more) {
                    Ok(()) => {
                        if carry.lowering() {
                            self.carries.insert(a, carry);
                        }
                        if here.is_some() {
                            self.set_down_by_world(tr, now, a, load, why);
                        }
                        if self.led.contains_key(&a) {
                            self.broke.insert(a, why);
                        }
                        if let Some(s) = self.asm.as_mut() {
                            s.ended(a);
                        }
                    }
                    Err(r) => {
                        eprintln!("worldd: a kept carry was not set down: {r}");
                        self.unhold(a);
                    }
                }
            }
            // 0.135 C7: every step is checked against its ground's fixed geometry, read again only when the walkers'
            // ground has changed since (`versions`, G3's) or a carry on it has begun or ended (a load taken, lifted or
            // set down, which no walker's map sees); each carry by its activity and when it began, as a crew's id
            // outlives its carry (set down, then taking another part). A step into it stops the carry, its load set
            // down where its last sample had it.
            let unread = self.read_fixed(tr, versions);
            let points = self.slot_points();
            // Read when a carry is first checked here: most are checked in the controller's tick.
            let mut places_at = None;
            let mut blocked = Vec::new();
            for (activity, ends, f, k) in step {
                // #6300: why a tick of the controller held its crew where it stood, if one did: it stops from there.
                let held = self.joint_held.remove(&activity);
                // A carry no tick of the controller asked about (none ran, or it began since) is checked here, as
                // ever: its bodies took no step with it. One it asked about is never checked again after they moved.
                let fresh = !self.joint_asked.contains(&activity);
                let Some(carry) = self.carries.get_mut(&activity) else {
                    continue;
                };
                // The lift's track it was on before this tick's steps, taken already or not: its end is said once.
                let lifting = match carry.staged {
                    Some(s) => s.lift,
                    None => carry.hoist.filter(|_| carry.lifting()),
                };
                // The sample of the steps its crew took with it is written first, whatever stopped it after.
                let wrote = carry.write_staged(tr, now);
                let (stop, done) = if let Some(e) = unread.get(&carry.ground) {
                    let said = format!("its ground's geometry could not be read ({e})");
                    (Some(Held { said, way: None }), wrote)
                } else if !fresh {
                    (held, wrote)
                } else {
                    // #5533: where its carriers had it, and where this step would take it; #6152: the held outline's
                    // ends there, about the node its carriers hold off their middle.
                    let from = carry.ends().ok().flatten();
                    let to = ([f.x, f.z], [k.x, k.z]);
                    let to = carry.held_ends(to).unwrap_or(to);
                    let places_at = &*places_at
                        .get_or_insert_with(|| carry_room::places_at(tr, c, Some(&*points), now));
                    let done = match self.fixed.get(&carry.ground) {
                        Some((_, _, g, _)) => {
                            // A new lift, or a tick without controller motion, can still move material.
                            let next = carry
                                .node_at(f, k)
                                .and_then(|node| carry.step_samples(now, node));
                            let met = next.map_or(Ok(()), |s| {
                                carry_room::met(
                                    tr,
                                    c,
                                    &|id| Some([*c.body(id)?; 2]),
                                    carry,
                                    ends,
                                    Some(&s),
                                    (&self.loads, &self.grips),
                                    places_at,
                                )
                            });
                            match met {
                                Ok(()) => carry.step(tr, now, f, k, g),
                                Err(by) => {
                                    lift_held(&mut self.lift_holds, activity, by, now);
                                    carry.hold_lift(now);
                                    Ok(())
                                }
                            }
                        }
                        None => Err(refusal("carry-geometry", show(carry.ground))),
                    };
                    match done {
                        Err(r) if r.name == "carry-load-blocked" || r.name == "carry-geometry" => {
                            let way = from.map(|from| (from, to, f.y));
                            (
                                Some(Held {
                                    said: r.detail,
                                    way,
                                }),
                                Ok(()),
                            )
                        }
                        done => (None, done),
                    }
                };
                // Every entry leaves in the order it was written: the carries' samples with the words between them.
                let (board, ended) = (carry.board, lifting.is_some() && !carry.lifting());
                self.activities
                    .stream
                    .extend(carry.log.parts.drain(..).flatten());
                // A lift waiting on body clearance stays on the same track. Say why once,
                // with the interval from the lift's start to this first blocked write.
                if let Some(start) = carry.lift_wait() {
                    self.activities.next = tr.next();
                    // #9219: naming the body, as the world shows it.
                    let by = self.lift_holds.get(&activity).and_then(|h| h.2);
                    let by = by.map(|id| shown_as(tr, Some(&self.closed), id));
                    if let Err(r) = self.activities.carry_track_naming(
                        tr,
                        activity,
                        board,
                        "souls:lift-waiting",
                        (start, now),
                        (Some("souls:body-in-way"), by),
                        (now, Actor::World, Cause::World),
                    ) {
                        eprintln!("worldd: a lift's wait was not said: {r}");
                    }
                }
                if let (Some(h), true) = (lifting, ended) {
                    // #5067: the lift's track ended, the load in its carriers' hands.
                    self.activities.next = tr.next();
                    let w = (now, Actor::World, Cause::World);
                    if let Err(r) = self.activities.carry_track(
                        tr,
                        activity,
                        board,
                        "souls:lifted",
                        (h.t0, now),
                        None,
                        w,
                    ) {
                        eprintln!("worldd: a lift's end was not said: {r}");
                    }
                    // #5067: a take's holds are carried now, the part in its carriers' hands.
                    if self.take_lifting.remove(&activity)
                        && let Err(r) =
                            regrip(&mut self.activities, tr, activity, grips::CARRY, None, w)
                    {
                        eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                    }
                    self.unhold(activity);
                }
                if let Err(r) = done {
                    eprintln!("worldd: a carry's sample was not written: {r}");
                }
                if let Some(Held { said, way }) = stop {
                    eprintln!("worldd: the carry {} stopped: {said}", show(activity));
                    blocked.push((activity, said, way));
                }
            }
            for (a, said, way) in blocked {
                let Some(carry) = self.carries.remove(&a) else {
                    continue;
                };
                // #7259: never onto a body outside the crew: kept held while one stands there.
                let world = (now, Actor::World, Cause::World);
                let why = "souls:carry-blocked";
                // #5533: what the load meets, and a way a metre or two aside that is clear, for its leader.
                let lead = self
                    .led
                    .get(&a)
                    .and_then(|l| stands_on(tr, c, carry.ground, l.front).ok())
                    .map(|at| (at, crew_at(&self.activities, tr, c, carry.ground, a)));
                let g = self.fixed.get(&carry.ground).map(|(_, _, g, s)| (g, s));
                // #5571: the leader's walk's goal, so the points named leave the way on to it clear.
                let goal = match (self.led.get(&a), way) {
                    (Some(led), Some((from, _, _))) => self
                        .activities
                        .members(a)
                        .and_then(|m| m.first())
                        .and_then(|m| goal_ends(&carry, led, m.body, from))
                        .and_then(|g| held_goal(&carry, g)),
                    _ => None,
                };
                let (thing, aside) = match (way, g) {
                    (Some(w), Some((g, s))) => {
                        blocked_by(tr, (g, s), &carry, w, lead.as_ref(), goal)
                    }
                    _ => (None, Vec::new()),
                };
                let Some(mut carry) = self.kept_over(c, tr, carry, None, why, world) else {
                    // #7408: a led carry kept while its landing is judged stops its walk now, said as it would be.
                    if self.led.contains_key(&a)
                        && self.kept_judged.contains(&a)
                        && let Some(k) = self.carries.get(&a)
                    {
                        self.broke.insert(a, why);
                        let rest = k.track.last().map_or(Vec3::ZERO, |s| s.1);
                        // The refusal's detail is at its length already: its words are the break-off's own; a refused
                        // landing is said on the crew (`souls:set-down-waiting`, `edit.would-cut-off`).
                        let words =
                            blocked_words(k, thing, &said, rest, &aside, self.asm.is_some());
                        self.broke_said.insert(a, words);
                        let more = thing
                            .map_or_else(BTreeMap::new, |t| BTreeMap::from([(6, t.to_value())]));
                        self.kept_more.insert(a, more);
                    }
                    continue;
                };
                let more =
                    thing.map_or_else(BTreeMap::new, |t| BTreeMap::from([(6, t.to_value())]));
                match self.broke_off_with(
                    c,
                    &mut carry,
                    tr,
                    now,
                    None,
                    "souls:carry-blocked",
                    None,
                    more,
                ) {
                    // A crew's part set down is no longer its own (0.135 A2).
                    Ok(()) => {
                        let rest = carry.track.last().map_or(Vec3::ZERO, |s| s.1);
                        self.broke_said.insert(
                            a,
                            blocked_words(&carry, thing, &said, rest, &aside, self.asm.is_some()),
                        );
                        if carry.lowering() {
                            self.carries.insert(a, carry);
                        }
                        if self.led.contains_key(&a) {
                            self.broke.insert(a, "souls:carry-blocked");
                        }
                        if let Some(s) = self.asm.as_mut() {
                            s.ended(a);
                        }
                    }
                    Err(r) => {
                        eprintln!("worldd: a carry was not set down: {r}");
                        self.unhold(a);
                    }
                }
            }
            self.lifts_given_up(c, tr, now);
            // #5067: each load on its way down, one sample a tick; at its track's end it rests, out of the crew's slot,
            // and the carry is over.
            let mut changed = false;
            for a in lower {
                if changed {
                    // A preceding unmapped release changed the tree in
                    // this very tick, without a new walking map.
                    self.read_fixed(tr, versions);
                    changed = false;
                }
                // #9351: a lowering owns its live slot until its final
                // transfer. A support can change after the order began.
                let Some(carry) = self.carries.get(&a) else {
                    continue;
                };
                let change = self
                    .fixed
                    .get(&carry.ground)
                    .ok_or_else(|| refusal("carry-geometry", "ground unavailable"))
                    .and_then(|(_, _, fixed, _)| {
                        carry.check_box_current(tr)?;
                        carry.descent_at(fixed, now)
                    });
                // A deeper descent may reach a body below the originally
                // reserved path. Existing holders remain subject to the
                // same independent map and body checks at the transfer.
                // #9563: how far down it met somebody, and whom.
                let (mut met, mut in_way) = (None, Vec::new());
                let change = change.and_then(|shift| {
                    self.return_room(tr, Some(c), carry, now)?;
                    self.release_descent_clear(tr, carry, Some(c), now, shift)
                        .inspect_err(|_| met = Some(shift))?;
                    if shift < 0 {
                        let h = carry.hoist.unwrap();
                        let (outline, band) =
                            sim::activity::carry::outline_at(&carry.load, h.to, 0)?;
                        let blocked = crate::setdown::landing_blockers(
                            tr,
                            (&self.entries, now),
                            c,
                            carry.ground,
                            &outline,
                            [band[0] + shift, band[1]],
                        )?;
                        if !blocked.is_empty() {
                            in_way = blocked;
                            return Err(refusal(replica::edit::BURIES, "the way down is occupied"));
                        }
                    }
                    if shift == 0 && carry.hoist.is_some_and(|h| now >= h.t1) {
                        self.direct_landing_clear(tr, carry, now, false)?;
                    }
                    Ok(shift)
                });
                let change = change
                    .and_then(|shift| {
                        let (_, _, fixed, seated) =
                            self.fixed.get(&carry.ground).expect("checked descent");
                        self.slide_holds(tr, carry, (fixed, seated), shift, Some((c, slots)))
                            .map(|active| (shift, active))
                    })
                    .and_then(|(shift, active)| {
                        if let Some(mut holds) = active {
                            holds.since = now;
                            self.activities.next = tr.next();
                            self.activities.carry_grips(
                                tr,
                                a,
                                &holds,
                                (now, Actor::World, Cause::World),
                            )?;
                        }
                        Ok(shift)
                    });
                let carry = self.carries.get_mut(&a).expect("current lowering");
                let reason = change.as_ref().err().map(|r| r.name);
                let renew = carry.descent_waiting() || change.as_ref().is_ok_and(|d| *d != 0);
                if !carry.adjust_descent(now, change) {
                    // #9914: told as a kept load is, by the one rule, however often it stops and goes on again.
                    let stops = carry.lift_wait().is_some();
                    // #9665: one that is due to look for another place does at once, not at its next look at who stops it.
                    let elsewhere = self.elsewhere_due(tr, a, now);
                    if !self.looks_who_stops(a, stops, now) && !elsewhere {
                        continue;
                    }
                    let carry = &self.carries[&a];
                    if let Some(shift) = met {
                        in_way = self.in_way_of_release(tr, carry, c, now, shift);
                    }
                    let who: Vec<_> = in_way.iter().map(|b| self.as_told(tr, a, *b)).collect();
                    let (board, name) = (carry.board, reason.unwrap_or("carry-geometry"));
                    if self.load_wait_due(a, name, &who, now) {
                        self.activities.next = tr.next();
                        if let Err(e) = self.activities.set_down_waiting_for(
                            tr,
                            a,
                            board,
                            (name, "souls:rest-blocked"),
                            (None, None),
                            &who,
                            (now, Actor::World, Cause::World),
                        ) {
                            eprintln!("worldd: could not say why lowering waits: {e}");
                        }
                    }
                    if elsewhere {
                        if let Some(shift) = met.filter(|_| in_way.is_empty()) {
                            in_way = self.in_way_of_release(tr, &self.carries[&a], c, now, shift);
                        }
                        self.look_elsewhere(c, tr, a, now, in_way.into_iter().collect());
                    }
                    continue;
                }
                let hoist = carry.hoist;
                self.load_goes_on(a);
                let carry = &self.carries[&a];
                if renew && let Some(h) = hoist {
                    // Same order, freshly timed leg. This clears the
                    // previous wait just as the original lowering did.
                    self.activities.next = tr.next();
                    let why = match h.phase {
                        sim::activity::carry::Phase::Release(why) => Some(why),
                        _ => None,
                    };
                    if let Err(e) = self.activities.carry_track(
                        tr,
                        a,
                        carry.board,
                        "souls:set-down",
                        (now, h.t1),
                        why,
                        (now, Actor::World, Cause::World),
                    ) {
                        eprintln!("worldd: the resumed lowering was not said: {e}");
                    }
                }
                // #7128: at its track's end the load's landing is written with the walkers' maps, judged against
                // the bodies as they stand then; until it is, the carry holds the load at its last sample.
                // It is prepared on the tick before the track's end, so it is written as the track ends.
                // One that could not be prepared, or was refused for a reason other than bodies in its way, is set
                // down on the clock as before (its recovery below), never left hanging.
                // A refused return cannot fall back to an unmapped write.
                let mapped = carry
                    .hoist
                    .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
                    || !self.landings_unmapped.contains(&a);
                // #9665: a landing refused for somebody who is still there looks for another place too.
                let waits = self.landing_waits.get(&a);
                let waits: BTreeSet<Id> = waits.into_iter().flatten().map(|u| u.soul).collect();
                if !waits.is_empty()
                    && self.elsewhere_due(tr, a, now)
                    && (self.physical_descent_clear(tr, &self.carries[&a], c, now, 0)).is_err()
                    && self.look_elsewhere(c, tr, a, now, waits)
                {
                    continue;
                }
                let end = self
                    .carries
                    .get(&a)
                    .and_then(|c| c.hoist)
                    .map(|h| h.t1)
                    .filter(|_| mapped);
                if end.is_some_and(|t1| now >= t1) {
                    let carry = self.carries.remove(&a).expect("carry checked above");
                    if let Err(error) = self.prepare_landing(tr, a, carry, now) {
                        eprintln!("worldd: a landing was not prepared: {error}");
                        self.landings_unmapped.insert(a);
                    }
                    continue;
                }
                let last = end.is_some_and(|t1| now + sim::activity::carry::HOIST_TICK >= t1);
                let Some(carry) = self.carries.get_mut(&a) else {
                    continue;
                };
                let h = carry.hoist;
                let mint = &mut self.mint;
                let landed = carry.lower(tr, now, || {
                    mint.mint()
                        .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
                });
                let by = h.and_then(|h| h.by);
                let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
                let board = carry.board;
                for mut e in effects {
                    if let Some((intent, soul)) = by {
                        e.envelope.cause = Cause::Intent(intent);
                        e.envelope.actor = Actor::Soul(soul);
                    }
                    self.activities.stream.push(e);
                }
                match landed {
                    Ok(false) if last => {
                        let carry = self.carries.remove(&a).expect("a carry lowering");
                        if let Err(error) = self.prepare_landing(tr, a, carry, now) {
                            eprintln!("worldd: a landing was not prepared: {error}");
                            self.landings_unmapped.insert(a);
                        }
                    }
                    Ok(false) => {}
                    Ok(true) => {
                        self.probes.remove(&a);
                        self.landings_unmapped.remove(&a);
                        self.fixed.remove(&carry.ground);
                        changed = true;
                        self.carries.remove(&a);
                        self.landed.insert(a);
                        self.unhold(a);
                        let Some(h) = h else { continue };
                        self.activities.next = tr.next();
                        let w = match by {
                            Some((intent, soul)) => (now, Actor::Soul(soul), Cause::Intent(intent)),
                            None => (now, Actor::World, Cause::World),
                        };
                        if let Err(r) = self.activities.carry_track(
                            tr,
                            a,
                            board,
                            "souls:released",
                            (h.t0, now),
                            None,
                            w,
                        ) {
                            eprintln!("worldd: a set-down's end was not said: {r}");
                        }
                        let_go(&mut self.activities, tr, a, w);
                    }
                    Err(r) => {
                        // Never stuck: a set-down whose floor is gone (a creator's edit) rests on the carry's own
                        // ground next tick; one that still cannot be written is ended, its load where it is.
                        eprintln!("worldd: a carry's set-down was not written: {r}");
                        let ground = self.carries.get(&a).map(|c| c.ground);
                        match self.carries.get_mut(&a).and_then(|c| c.hoist.as_mut()) {
                            Some(h) if Some(h.rest.0) != ground => {
                                h.rest.0 = ground.unwrap_or(h.rest.0);
                            }
                            _ => {
                                self.probes.remove(&a);
                                self.landings_unmapped.remove(&a);
                                self.carries.remove(&a);
                                self.unhold(a);
                                let_go(
                                    &mut self.activities,
                                    tr,
                                    a,
                                    (now, Actor::World, Cause::World),
                                );
                            }
                        }
                    }
                }
            }
            // #9123: handed over last, after this tick's steps are written: a crew that walks on has a step staged at
            // every tick's start, and a handover takes a carry with none unwritten. Then the new floors' fixed
            // geometry, before the next step is judged on them (one that does not read is read again by the next tick).
            if self.hand_over(tr, c, now) {
                self.read_fixed(tr, versions);
            }
        }
        // #5067 item 3: a carrier held to its reach who moves out of it stops its crew's set-in by name: the put is refused
        // and the part goes back, as a refused seating's does, to where the set-in started; there its carry goes on, or
        // breaks off when its carriers have gone (`Engine::came_back`). The way back only returns the part toward where
        // every carrier who stood could reach it.
        // #5067 item 3: each crew's node on its set-in track or its way back, one sample a tick.
        if let Some(s) = self.asm.as_mut()
            && s.setting_in()
        {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // A world tick can contain zero controller steps or end between them.
            let mut places_at = None;
            for key in s.fitting().map(|(key, _)| key).collect::<Vec<_>>() {
                if let Some((load, ..)) = self.set_held.get(&key)
                    && let Some(step) = s.fit_step(key, now)
                {
                    let places_at = places_at.get_or_insert_with(|| {
                        let points = Arc::clone(&self.seat_entries);
                        let points = move |t: &Tree, thing, slot| {
                            let entries =
                                Arc::clone(&points.read().unwrap_or_else(|e| e.into_inner()));
                            crate::edit_places::point_of(t, &entries, thing, slot)
                        };
                        carry_room::places_at(tr, c, Some(&points), now)
                    });
                    fit_room::Fit::new(tr, c, key, load, places_at, &self.closed).advance(
                        &|id| Some([*c.body(id)?; 2]),
                        step,
                        now,
                        true,
                    );
                }
            }
            for (key, why, ground, paths) in s.blocked_fits() {
                fit_room::stop_paths(c, town, ground, paths);
                s.refuse_set_in(key, why);
            }
            let samples = s.step(tr, now);
            self.send(samples);
        }
        if self.asm.as_ref().is_some_and(|s| s.setting_in()) {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // FOR-FABLE 6: a fed part's walkers set off as its slide starts.
            for (ground, walks) in self.asm.as_mut().map(|s| s.slides(now)).unwrap_or_default() {
                for w in walks {
                    if let Err(r) =
                        walk_track(c, ground, &w).and_then(|track| c.carry(w.body, track))
                    {
                        eprintln!("worldd: {} did not walk beside its part: {r}", show(w.body));
                    }
                }
            }
            // E102 (found on #5386): one who let go steps off the part's line before a walker comes near; on a way
            // back, onto it again.
            // Review of the step (#5386, 5): judged again from where the body is, on its ground as it is now. A step
            // off that is no longer clear stops the set-in by name before the walker comes near; a step back that is
            // not clear is left, the part coming back without that carrier's hold (`came_back`).
            for (activity, ground, w, back) in
                self.asm.as_mut().map(|s| s.asides(now)).unwrap_or_default()
            {
                if back
                    && self
                        .asm
                        .as_mut()
                        .is_some_and(|s| start_wide_return(s, c, town, activity, ground, w, now))
                {
                    continue;
                }
                let at = c
                    .body(w.body)
                    .filter(|m| m.pose.frame.slot.is_none() && sim::index::place_of(m).0 == ground)
                    .and_then(feet);
                if !at.is_some_and(|at| way_is_ground(c, town, ground, w.body, at, w.to)) {
                    // #8717: judged against the walkers' ground alone, never a body; nothing is stated of a carrier
                    // who is no longer on it.
                    let tested = at.map(|at| {
                        let room = class_radius(c, w.body) + sim::ground::CUT_ROOM;
                        let meets = |fx: &sim::activity::carry::Fixed| {
                            !crate::assembly::walk_clear(fx, at, w.to, room)
                        };
                        let met = crate::assembly::met_at_rest(tr, ground, &meets);
                        sim::activity::Tested::AtRest {
                            thing: met.map(|m| m.0),
                            loose: met.is_some_and(|m| m.1),
                        }
                    });
                    let why = crate::assembly::way_blocked(
                        tested,
                        format!(
                            "{} could not step {} mm off its part's line: no ground there now",
                            show(w.body),
                            apart(w.from, w.to) / 1000
                        ),
                    );
                    eprintln!("worldd: {}", why.refusal.detail);
                    if !back && let Some(s) = self.asm.as_mut() {
                        s.refuse_set_in(activity, why);
                    }
                    continue;
                }
                if let Err(r) = walk_track(c, ground, &w).and_then(|track| {
                    if back {
                        fit_return::walk(self.asm.as_mut(), c, activity, w.body, track)
                    } else {
                        c.carry_on(w.body, track)
                    }
                }) {
                    eprintln!(
                        "worldd: {} did not step off its part's line: {r}",
                        show(w.body)
                    );
                }
            }
            if let Some(asm) = self.asm.as_mut() {
                guard_wide_passes(asm, c, tr, town, false, now);
            }
            let tracks: Vec<_> = self
                .asm
                .as_ref()
                .map(|s| {
                    s.tracks(now)
                        .into_iter()
                        .map(|t| {
                            (
                                t.activity,
                                t.node,
                                t.holding.to_vec(),
                                (t.let_go, t.taken),
                                t.until,
                                t.back,
                                t.by,
                            )
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut hanging = Vec::new();
            for (activity, node, holding, (let_go, taken), until, back, by) in tracks {
                // FOR-FABLE 6: a fed part's holds are said without a carrier who has let go, and with it again when
                // the part is back within its reach.
                // Review of #5386: one who let go is said again only where it reaches its hold from where it stands
                // now, and one who has left the crew meanwhile never.
                let mut awaited = None;
                // #9131: each member apart who has taken its grip where the part is now: a member still, its hands
                // free for the grip as it takes it (on the part from then on), within reach of it where it stands now.
                // #9142: on a way back one who has it goes on holding it until the crew does, whatever the way's clock
                // says.
                let has = holds_on(tr, activity).filter(|_| back);
                let has = |body: Id| has.as_ref().is_some_and(|h| h.of(body).is_some());
                let mut takers: Vec<(crate::held_way::Grip, grips::Hold)> = self
                    .fed_takes
                    .get(&activity)
                    .into_iter()
                    .flatten()
                    .filter(|(_, h)| taken.contains(&h.body) || has(h.body))
                    .filter(|(_, h)| {
                        let all = self.activities.everyone(activity).unwrap_or_default();
                        let load = holds_on(tr, activity).map_or(activity, |s| s.load);
                        let hand = std::iter::once((h.body, h.needs()));
                        all.iter().any(|m| m.body == h.body)
                            && hands_free(c, tr, &self.rules, load, hand).is_ok()
                    })
                    .filter(|(g, h)| {
                        self.apart_reach(tr, c, slots, activity, h.body, g)
                            .is_some_and(|k| crate::assembly::out_of_reach(&[k], node).is_ok())
                    })
                    .cloned()
                    .collect();
                if let Some(mut said) = holds_on(tr, activity) {
                    let mut changed = false;
                    if let Some(full) = self.fed_holds.get(&activity) {
                        let members: Vec<Id> = self
                            .activities
                            .members(activity)
                            .map(|m| m.iter().map(|m| m.body).collect())
                            .unwrap_or_default();
                        let near = self.reaches_of(tr, c, slots, activity, full);
                        let reaches = |body: Id| {
                            near.iter().any(|k| {
                                k.body == body && crate::assembly::out_of_reach(&[*k], node).is_ok()
                            })
                        };
                        let mut holds = fed_said(full, &said, &let_go, &members, &reaches);
                        if holds.len() >= full.holds.len() {
                            takers.retain(|(_, h)| taken.contains(&h.body));
                        }
                        holds.extend(takers.iter().map(|(_, h)| h.clone()));
                        // #9169: fed out, one whose hold is due again and who is not within reach of it.
                        if back && self.fed_outs.contains(&activity) {
                            awaited = full.holds.iter().map(|h| h.body).find(|b| {
                                !let_go.contains(b) && !holds.iter().any(|x| x.body == *b)
                            });
                        }
                        // #9142: held by too few on its way back, it goes back no further (below).
                        if back
                            && now < until
                            && self.asm.as_ref().is_some_and(|s| s.handed_back(activity))
                            && !self.held_by_enough(
                                tr,
                                activity,
                                holds.len(),
                                full.holds.len(),
                                node,
                            )
                        {
                            hanging.push(activity);
                        }
                        let bodies =
                            |h: &[grips::Hold]| h.iter().map(|x| x.body).collect::<Vec<_>>();
                        if bodies(&holds) != bodies(&said.holds) {
                            said.holds = holds;
                            said.since = now;
                            changed = true;
                        }
                    }
                    // A pause extends straight and fed returns alike. A later deadline
                    // preserves the contact start and the hands still holding the part.
                    if back && said.phase == grips::RETURN && said.until != Some(until) {
                        said.until = Some(until);
                        changed = true;
                    }
                    if changed {
                        self.activities.next = tr.next();
                        let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
                        if let Err(r) = self.activities.carry_grips(tr, activity, &said, word) {
                            eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                        }
                    }
                }
                if back {
                    // #9169: the part waits where it is, borne and held by the rest, until that one has its hold.
                    if let (Some(body), Some(s)) = (awaited, self.asm.as_mut()) {
                        s.hold_return(
                            activity,
                            refusal(
                                "part.grip-out-of-reach",
                                format!("{} is not within reach of its hold", show(body)),
                            ),
                        );
                    }
                    continue;
                }
                let mut carriers = self.reaches(tr, c, slots, activity);
                carriers.retain(|c| holding.contains(&c.body) && !let_go.contains(&c.body));
                // #9131: and each member apart who has taken its grip: its reach is checked from where it stands now,
                // in the crew's ground's frame, as a carrier's is.
                carriers.extend(
                    takers
                        .iter()
                        .filter_map(|(g, h)| self.apart_reach(tr, c, slots, activity, h.body, g)),
                );
                // #9131, #9274: one apart who holds by the way's judgment, now or later on it, and does not (it is no
                // member now, its hands are full as it holds, or it stepped out of reach): the way is judged again
                // without it, from here to its end. Where the rest hold the part it goes on; else it goes back. #9142:
                // so it is of one whose leave waits: the part goes back with it still holding.
                let mut gone = None;
                let everyone = self.activities.everyone(activity).unwrap_or_default();
                let leaving = self.leaving_the_way(tr, activity);
                let crew = self.way_crew(activity);
                let due = self.asm.as_ref().map(|s| s.due_to_hold(activity, now));
                for body in due.unwrap_or_default() {
                    let holds = !taken.contains(&body)
                        || carriers.iter().any(|c| {
                            c.body == body && crate::assembly::out_of_reach(&[*c], node).is_ok()
                        });
                    if holds && everyone.iter().any(|m| m.body == body) && !leaving.contains(&body)
                    {
                        continue;
                    }
                    let bears = self.way_bears(tr, activity);
                    let Some(asm) = self.asm.as_mut() else {
                        continue;
                    };
                    match asm.goes_on_without(activity, body, &crew, now, &bears) {
                        Ok(()) => carriers.retain(|c| c.body != body),
                        Err(why) => {
                            gone.get_or_insert(why);
                        }
                    }
                }
                let reach = crate::assembly::out_of_reach(&carriers, node).err();
                if let Some(why) = reach.or(gone)
                    && let Some(s) = self.asm.as_mut()
                {
                    s.refuse_set_in(activity, why);
                }
            }
            for activity in hanging {
                self.way_let_down(tr, c, activity, now);
            }
        }
        if let Some(s) = self.asm.as_mut()
            && s.setting_in()
        {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // #7566: each body judged by its own size class, as the put and the walkers' map judge it.
            s.due(tr, &self.activities, &mut self.mint, now, &|b| {
                body_room(c, b)
            });
        }
        if let Some(tr) = tree.as_mut() {
            self.stop_refused(tr, now);
            self.came_back(tr, c, now);
            self.blocked_returns(tr, c, slots, town, now);
            self.fetches_end(tr, c, now);
        }
        self.expire_return_probes();
        if !self.fed_holds.is_empty() {
            let asm = self.asm.as_ref();
            self.fed_holds
                .retain(|a, _| asm.is_some_and(|s| s.busy(*a)));
            self.fed_takes
                .retain(|a, _| asm.is_some_and(|s| s.busy(*a)));
            self.fed_outs.retain(|a| asm.is_some_and(|s| s.busy(*a)));
        }
        // A part lowered after its slide is raised again before it slides back, its walkers standing by it until then.
        if let Some(asm) = self.asm.as_mut() {
            for (activity, ground, walks) in asm.slides_back(now) {
                let span = asm.slide_back(activity, now).unwrap_or(0);
                self.walk_back
                    .extend(walks.iter().map(|w| (activity, ground, w.back(span))));
            }
        }
        // #5067: those who walked beside a part whose seating was refused walk back beside it, from where each is, while
        // the part is on its way back.
        for (activity, ground, w) in std::mem::take(&mut self.walk_back) {
            if !self.asm.as_ref().is_some_and(|s| s.busy(activity)) {
                continue;
            }
            // From where its body is now, and only over ground it stands on (review of #5206): it may have stepped off
            // its line since its walk ended, or the ground may have been rebuilt since the put. One not standing on the
            // crew's ground, or with no such way back, stays where it stands; its carry breaks off as its part comes
            // back without it (`came_back`).
            let here = c
                .body(w.body)
                .filter(|m| m.pose.frame.slot.is_none() && sim::index::place_of(m).0 == ground)
                .and_then(feet);
            // Measure the walk back from the feet now. A feed keeps its remaining slide
            // time (#5386). A straight fit stopped partway keeps its return time (#9398).
            let mut w = w;
            if let (Some(span), Some(at)) = (
                self.asm.as_ref().and_then(|s| {
                    s.slide_back(activity, now)
                        .or_else(|| s.straight_back(activity, now))
                }),
                here,
            ) {
                w.speed = crate::assembly::pace(at, w.to, span);
            }
            if self
                .asm
                .as_mut()
                .is_some_and(|s| start_wide_return(s, c, town, activity, ground, w, now))
            {
                continue;
            }
            if !here.is_some_and(|at| way_is_ground(c, town, ground, w.body, at, w.to)) {
                eprintln!(
                    "worldd: {} stays where it stands: no ground straight back beside its part",
                    show(w.body)
                );
                continue;
            }
            if let Err(r) = walk_track(c, ground, &w)
                .and_then(|track| fit_return::walk(self.asm.as_mut(), c, activity, w.body, track))
            {
                eprintln!(
                    "worldd: {} did not walk back beside its part: {r}",
                    show(w.body)
                );
            }
        }
        if let Some(asm) = self.asm.as_mut() {
            guard_wide_passes(asm, c, live, town, true, now);
        }
        // #5067, E209: the holders of a part just held standing walk to their stances beside its ends and
        // face it once there.
        if !self.stances.is_empty()
            || !self.stance_face.is_empty()
            || !self.carries.is_empty()
            || !self.approaching.is_empty()
            || !self.holders_due(live, now).is_empty()
        {
            self.stance_walks(live, c, town, now);
        }
        self.holders_give_way(live, c, town, now);
        // #5067: each part on its way up or down turns as far as its lifter has walked.
        if !self.raising.is_empty() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.raise_tick(tr, c, town, now);
        }
        // #7757: a raise's crew's hands go on to where a standing part is held, sampled until they are there.
        if !self.finishing_holds.is_empty() {
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.finish_holds(tr, c, slots, now);
        }
        // #5067: while it holds a load, each carrier faces its hold: through the lift, the walk, every stop, the set-in
        // and the way back. Where the crew's node is: its last sample, or where its seating's track has it now.
        let mut nodes: Vec<(Id, (Vec3, replica::pose::Quat))> = self
            .carries
            .iter()
            .filter(|(_, carry)| !carry.lowering())
            .filter_map(|(a, carry)| carry.track.last().map(|(_, p, q)| (*a, (*p, *q))))
            .collect();
        if let Some(asm) = self.asm.as_ref() {
            nodes.extend(asm.tracks(now).into_iter().map(|t| (t.activity, t.node)));
        }
        for (activity, node) in nodes {
            let carriers = self.reaches(live, c, slots, activity);
            face_holds(c, &carriers, node);
        }
        // #5373: a crew's goal is set to `[]` once a part is seated in its slot, or once the load the crew held is
        // set down (it leaves the crew's slot): T3.3.
        let (over, took) = self.goals_over(live);
        for a in over {
            let tr = tree.get_or_insert_with(|| live.frozen());
            // #5412: the crew's load field goes with its goal.
            let mut sets = vec![(sim::activity::carry::F_GOAL, Value::Array(Vec::new()))];
            if named_load(live, a).is_some() {
                sets.push((sim::activity::carry::F_LOAD, Value::Array(Vec::new())));
            }
            if let Err(r) = self.set_goal(tr, now, a, sets) {
                eprintln!("worldd: the goal of {} was not cleared: {r}", show(a));
            }
        }
        // #5412: a crew's load field is cleared once the crew holds anything (its lift or its take): from then its load
        // is the part it holds. #8910: and its node says it has held since its goal was named.
        for a in took {
            let tr = tree.get_or_insert_with(|| live.frozen());
            let mut sets = vec![(
                sim::activity::carry::F_HELD,
                Value::Array(vec![Value::Uint(1)]),
            )];
            if named_load(live, a).is_some() {
                sets.push((sim::activity::carry::F_LOAD, Value::Array(Vec::new())));
            }
            if let Err(r) = self.set_goal(tr, now, a, sets) {
                eprintln!("worldd: the first hold of {} was not written: {r}", show(a));
            }
        }
        // #5665: a crew the world set its load down for says so until it holds anything again (a lift or a take), or
        // its node is gone.
        // Read on this tick's own tree, where a set-down said in this tick already is.
        let said = tree.as_ref().unwrap_or(live);
        self.set_down.retain(|a| set_down_of(said, *a).is_some());
        let again: Vec<Id> = self
            .set_down
            .iter()
            .copied()
            .filter(|a| {
                self.carries.get(a).is_some_and(|c| !c.lowering())
                    || self.taking.contains_key(a)
                    || self.asm.as_ref().is_some_and(|s| s.busy(*a))
            })
            .collect();
        for a in again {
            let tr = tree.get_or_insert_with(|| live.frozen());
            let sets = vec![(sim::activity::carry::F_SET_DOWN, Value::Array(Vec::new()))];
            match self.set_goal(tr, now, a, sets) {
                Ok(()) => {
                    self.set_down.remove(&a);
                }
                Err(r) => eprintln!("worldd: the set-down of {} was not cleared: {r}", show(a)),
            }
        }
        self.ready_tick(live, &mut tree, c, slots, now);
        self.collect(None);
    }

    /// The crews whose goal is over on `live` (#5373): its slot holds a part, or the load the crew held since its goal
    /// was named is no longer in its hands. Each is forgotten here; a crew whose node or goal is gone is too. And
    /// (#5412) the crews that hold a load for the first time since their goal was named.
    fn goals_over(&mut self, live: &Tree) -> (Vec<Id>, Vec<Id>) {
        let (mut over, mut took) = (Vec::new(), Vec::new());
        self.goals.retain(|a, held| {
            let Some((bay, slot)) = goal_of(live, *a) else {
                return false;
            };
            let holds = crate::assembly::in_slot(live, *a, sim::activity::carry::SLOT).is_some();
            let first = holds && !*held;
            *held |= holds;
            let done = crate::assembly::in_slot(live, bay, slot).is_some() || (*held && !holds);
            if done {
                over.push(*a);
            } else if first {
                took.push(*a);
            }
            !done
        });
        (over, took)
    }

    /// The seatings refused at their track's end or at their commit (0.135 A2): each crew's node handed back from its
    /// track to its mover where the track ended, and its carry started again from there, the part still in its slot.
    pub(super) fn stop_refused(&mut self, tree: &mut Tree, now: Micros) {
        let Some(asm) = self.asm.as_mut() else { return };
        let mut written = std::mem::take(&mut asm.moved);
        for (activity, s) in std::mem::take(&mut asm.stopped) {
            let by = s.by;
            let (walks, walked_on) = (s.walks.clone(), s.ground);
            match asm.stop(tree, now, activity, s) {
                Ok(effects) => {
                    written.push((by, effects));
                    // #5067: its holds on the way back, until it gets there.
                    let until = asm
                        .tracks(now)
                        .into_iter()
                        .find(|t| t.activity == activity)
                        .map(|t| t.until);
                    // Those who walked beside the part walk back beside it.
                    self.walk_back.retain(|(a, _, _)| *a != activity);
                    // A fed part's walkers are back when its slide is, before it is lowered.
                    let span = asm
                        .slide_back(activity, now)
                        .unwrap_or(until.map_or(0, |u| u - now));
                    let ground = walked_on;
                    if !asm.raised_first(activity) {
                        self.walk_back
                            .extend(walks.iter().map(|w| (activity, ground, w.back(span))));
                    }
                    let word = (now, Actor::Soul(by.1), Cause::Intent(by.0));
                    if let Err(r) = regrip(
                        &mut self.activities,
                        tree,
                        activity,
                        grips::RETURN,
                        until,
                        word,
                    ) {
                        eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                    }
                }
                Err(r) => eprintln!(
                    "worldd: a refused seating was not stopped: {}: {r}",
                    show(activity)
                ),
            }
        }
        self.send(written);
        self.collect(None);
    }

    pub(super) fn send(&mut self, written: Vec<((Id, Id), Vec<Effect>)>) {
        for ((intent, soul), effects) in written {
            for mut e in effects {
                e.envelope.cause = Cause::Intent(intent);
                e.envelope.actor = Actor::Soul(soul);
                self.out.push(e);
            }
        }
    }

    /// The crews' nodes back where their refused set-in started (0.135 A2): each crew's carry starts again there when
    /// its carriers' middle is still within [`BACK_SLACK`] of it; else (they walked off meanwhile) it breaks off there
    /// and the part is set down where it is (C3), never pulled to where they went.
    fn came_back(&mut self, tree: &mut Tree, c: &Controller, now: Micros) {
        let Some(asm) = self.asm.as_mut() else { return };
        let back = asm.returned(tree, now);
        for (activity, s, effects) in back {
            self.send(vec![(s.by, effects)]);
            self.held_by_crew_alone(tree, activity, s.by, now);
            let Some(audience) = tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .map(|n| n.audience())
            else {
                continue;
            };
            let mut carry = Carry::new(
                activity,
                s.part,
                s.ground,
                audience,
                self.header.clone(),
                self.rules.clone(),
            );
            carry.track.push((now, s.start.0, s.start.1));
            carry.span = s.span;
            // Its side carriers keep their places, as they kept their grips (#5067).
            carry.sides = self.set_sides.remove(&activity).unwrap_or_default();
            // #6152: held off its carriers as it was before the set-in.
            if let Some((load, held, across)) = self.set_held.remove(&activity) {
                carry.load = load;
                carry.held = held;
                carry.across = across;
            } else if let Some(l) = self.held_load(tree, s.part, None) {
                carry.load = l;
            }
            let middle = match self.activities.members(activity) {
                Some([f, k, ..]) => match (
                    stands_on(tree, c, carry.ground, f.body),
                    stands_on(tree, c, carry.ground, k.body),
                ) {
                    (Ok(f), Ok(k)) => carry.node_at(f, k).ok().map(|n| [n.0.x, n.0.z]),
                    _ => None,
                },
                _ => None,
            };
            let near =
                middle.is_some_and(|m| apart(Vec3::new(m[0], 0, m[1]), s.start.0) <= BACK_SLACK);
            if near {
                self.carries.insert(activity, carry);
                let word = (now, Actor::Soul(s.by.1), Cause::Intent(s.by.0));
                if let Err(r) = regrip(
                    &mut self.activities,
                    tree,
                    activity,
                    grips::CARRY,
                    None,
                    word,
                ) {
                    eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
                }
                continue;
            }
            // #7259: never onto a body outside the crew: kept held while one stands there.
            let w = (now, Actor::Soul(s.by.1), Cause::Intent(s.by.0));
            let why = "souls:carriers-apart";
            let Some(mut carry) = self.kept_over(c, tree, carry, None, why, w) else {
                continue;
            };
            match self.broke_off(c, &mut carry, tree, now, None, why, Some(s.by)) {
                Ok(()) => {
                    if carry.lowering() {
                        self.carries.insert(activity, carry);
                    }
                    if let Some(asm) = self.asm.as_mut() {
                        asm.ended(activity);
                    }
                }
                Err(r) => {
                    eprintln!("worldd: a crew's part was not set down: {r}");
                    self.unhold(activity);
                }
            }
        }
    }

    /// Body `body` leaves the world (C3's retire, at `now`, for `intent` of `soul`): it leaves every activity it is a
    /// member of, as a leave (a carry it was in breaks off, `souls:partner-left`, its part set down where it is), so its
    /// partners are free to lay a part down, take it over or leave. The entries, to be written before the body goes.
    #[allow(clippy::too_many_arguments)]
    pub fn retiring(
        &mut self,
        live: &replica::apply::Replica,
        bodies: &mut crate::bodies::Bodies,
        unmapped: u64,
        body: Id,
        intent: Id,
        soul: Id,
        now: Micros,
    ) -> Vec<Effect> {
        let mut tree = live.tree().frozen();
        let ask = Ask {
            soul,
            intent,
            at: now,
        };
        let loss = self.before_lift_loss(&tree, &bodies.runner.controller, soul, Some(body));
        for activity in self.activities.ids() {
            let member = self
                .activities
                .everyone(activity)
                .is_some_and(|m| m.iter().any(|m| m.body == body));
            if !member {
                continue;
            }
            self.rider_before_departure(&mut tree, &bodies.runner.controller, activity, now);
            if let Err(r) = self.carrier_leaves(
                &bodies.runner.controller,
                &mut tree,
                activity,
                body,
                now,
                (intent, soul),
                Departure::Forced(Some(lowering::Retirement {
                    body,
                    live,
                    bodies,
                    unmapped,
                })),
            ) {
                eprintln!("worldd: a carry was not set down at a retire: {r}");
            }
            let c = &mut bodies.runner.controller;
            let left = self.leave_carrier(&mut tree, c, ask, body, activity);
            // The last holder of a part B18 would leave hanging: the part is set down as its retire's first step
            // (laid beside its bay, or where it stands), each part that hangs by it laid down before it, all checked by
            // B18 together; when that cannot be done whole, the structure is kept as it stands, its hold left for
            // another crew to take over. Named in the retire's entries; B18 is never broken by a Soul going.
            if left.as_ref().is_err_and(|r| r.name == "support.none")
                && let Some(part) = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent())
            {
                match self.holder_left(&mut tree, c, body, activity, part, now, (intent, soul)) {
                    Ok(()) => continue,
                    Err(r) => eprintln!("worldd: a retiring holder's hold was not kept: {r}"),
                }
            }
            // One of a crew whose other holders do not hold the part up alone (`support.holders`, N4): it leaves the
            // crew at once, the member list and the tree agreeing, and the part is laid down beside its bay by the
            // rest, as a lone holder lays it ([`Engine::holder_retired`]).
            if left.as_ref().is_err_and(|r| r.name == "support.holders")
                && let Some(part) = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.parent())
            {
                match self.holder_retired(&mut tree, c, ask, body, activity, part, now) {
                    Ok(()) => continue,
                    Err(r) => eprintln!("worldd: a retiring holder did not leave its crew: {r}"),
                }
            }
            if let Err(r) = left {
                eprintln!(
                    "worldd: {} did not leave {} as it retired: {r}",
                    show(body),
                    show(activity)
                );
            }
            if self.activities.members(activity).is_none() {
                self.raising.remove(&activity);
                if let Some(s) = self.asm.as_mut() {
                    s.ended(activity);
                }
            }
        }
        self.after_lift_loss(&tree, &bodies.runner.controller, loss, now);
        self.activities
            .stream
            .drain(..)
            .map(|mut e| {
                if steps::own_leave_row(&e) || said_to_one(&e) {
                    return e;
                }
                e.envelope.cause = Cause::Intent(intent);
                e.envelope.actor = Actor::Soul(soul);
                e
            })
            .collect()
    }

    /// Crew `activity`, holding its part with no carry, loses `body`'s hold (#5067): its side place and its grip.
    pub(super) fn drop_grip(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        body: Id,
        now: Micros,
        word: (Micros, Actor, Cause),
    ) {
        if let Some(s) = self.set_sides.get_mut(&activity) {
            s.retain(|(b, _)| *b != body);
        }
        if let Some(mut h) = holds_on(tree, activity)
            && h.phase != grips::RELEASED
            && h.holds.iter().any(|x| x.body == body)
        {
            h.holds.retain(|x| x.body != body);
            h.since = now;
            self.activities.next = tree.next();
            // #9084: the last hold refused by B18 is a holder's leave that is kept (the fifth order), asked again each
            // tick and said on the crew why it waits: nothing to say here.
            if let Err(r) = self.activities.carry_grips(tree, activity, &h, word)
                && !matches!(r.name, "support.none" | "support.holders")
            {
                eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
            }
        }
    }

    /// #5378 (T8 of #5269): each of `souls` (a Soul, and since when its client has been away, at least
    /// [`replica::activity::GONE_AFTER`] before `now`) leaves each activity its body is a member of, all on one copy
    /// of the tree, as its own leave would (a carry it is in breaks off, its load set down where it is, as today), and
    /// the rest are told (`souls:member-gone`). A membership change only: the world never moves the body or acts for
    /// it. Where letting go would drop a part the crew holds up and others hold it too (B18's `support.holders`), its
    /// share of the hold is kept on the crew's node ([`sim::structure::F_KEPT`]) and it leaves; where it is the part's
    /// only holder (`support.none`) it stays holding until its crew changes ([`Engine::kept_changed`]). Either way the
    /// world says the hold is kept and names the Soul missing (`souls:hold-kept`, once). The entries are the world's,
    /// in [`Engine::out`]. Returns the Souls to ask again shortly: a part of theirs was on its way up or down, or a
    /// leave was refused for another reason.
    pub fn gone(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        souls: &[(Id, Micros)],
        now: Micros,
    ) -> Vec<Id> {
        let first = self.out.len();
        let mut tree = live.frozen();
        let later = souls
            .iter()
            .filter(|(soul, since)| !self.gone_one(&mut tree, c, *soul, *since, now))
            .map(|(soul, _)| *soul)
            .collect();
        self.collect(None);
        for e in &mut self.out[first..] {
            if steps::own_leave_row(e) {
                continue;
            }
            e.envelope.cause = Cause::World;
            e.envelope.actor = Actor::World;
        }
        later
    }

    /// The Souls kept holding a part alone ([`Engine::gone`]) whose crew's members changed since (another holder
    /// joined, or one left), and those holding on to a load no place took whose load is down since (#9493), with since when each has been away: to be asked again. Kept holds whose crew ended are
    /// forgotten.
    pub fn kept_changed(&mut self) -> Vec<(Id, Micros)> {
        let acts = &self.activities;
        self.kept_named
            .retain(|(a, _), _| acts.members(*a).is_some());
        let mut out = Vec::new();
        for ((a, soul), (since, n)) in &mut self.kept_named {
            let now = acts.members(*a).map_or(0, <[_]>::len);
            if now != *n {
                *n = now;
                out.push((*soul, *since));
            }
        }
        // #9493: one holding on to a load no place took, once the load is down or its crew changed.
        let held_on = std::mem::take(&mut self.held_on);
        for ((a, soul), (since, n)) in held_on {
            let Some(now) = self.activities.members(a).map(<[_]>::len) else {
                continue;
            };
            let up = self.carries.contains_key(&a) || self.carry_landings.contains_key(&a);
            if up && now == n {
                self.held_on.insert((a, soul), (since, n));
            } else {
                out.push((soul, since));
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Forgets the kept holds of the Souls `away` no longer says have been away since then (their clients came back).
    pub fn kept_retain(&mut self, away: impl Fn(Id) -> Option<Micros>) {
        self.held_on
            .retain(|(_, soul), (since, _)| away(*soul) == Some(*since));
        self.kept_named
            .retain(|(_, soul), (since, _)| away(*soul) == Some(*since));
        let missing = std::mem::take(&mut self.missing).into_iter();
        let (missing, back): (_, BTreeMap<_, _>) =
            missing.partition(|((_, soul), _)| away(*soul).is_some());
        self.missing = missing;
        self.back.extend(back);
    }

    /// Tells the members that hold a crew's part that one said to be missing from the crew is back (#9552,
    /// [`replica::activity::MEMBER_BACK`]), once. Nothing when its share is kept no more, when the part has left the
    /// place it was held in or that crew ([`Engine::holds_in_place`]), or when its body has left the world meanwhile.
    fn say_back(&mut self, live: &Tree, now: Micros) {
        if self.back.is_empty() {
            return;
        }
        let back = std::mem::take(&mut self.back);
        let said = self.member_tree(live).and_then(|mut tree| {
            for ((activity, soul), (body, part)) in back {
                if kept_of(&tree, activity) == 0
                    || !self.holds_in_place(&tree, activity, part)
                    || tree.handle(body).is_none()
                {
                    continue;
                }
                let who = self.told_of(&tree, activity, body).then_some(soul);
                let why = (replica::activity::MEMBER_BACK, Some(who));
                let world = (now, Actor::World, Cause::World);
                self.say_hold_kept(&mut tree, activity, part, why, None, world)?;
            }
            Ok(())
        });
        if let Err(r) = said {
            eprintln!("worldd: that one missing is back was not said: {r}");
        }
        self.collect(None);
    }

    /// Whether crew `activity` holds `part` where it stands in its assembly: the part in it, the crew's node under it.
    fn holds_in_place(&self, tree: &Tree, activity: Id, part: Id) -> bool {
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let over = node(part).and_then(|n| n.parent()).and_then(node);
        let assembly = self.asm.as_ref().zip(over);
        node(activity).and_then(|n| n.parent()) == Some(part)
            && assembly.is_some_and(|(asm, n)| asm.is_bay(n.kind().as_str()))
    }

    /// [`Engine::gone`] for one Soul, on `tree`: whether it is done with (it left, or stays holding a part alone).
    pub(super) fn gone_one(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        soul: Id,
        since: Micros,
        now: Micros,
    ) -> bool {
        let mut done = true;
        let loss = self.before_lift_loss(tree, c, soul, None);
        for activity in self.activities.ids() {
            done &= self.leave_for_world(tree, c, activity, soul, WorldLeave::Gone(since), now)
                != Left::Again;
        }
        self.after_lift_loss(tree, c, loss, now);
        done
    }
}
