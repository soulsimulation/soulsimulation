//! What a running form does with each answer that reaches it, up to its end.

use super::*;

impl Forms {
    pub(super) fn handle<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        next: Next,
        now: Micros,
    ) {
        // What the asker named may have gone out of its sight since (#3915): asked as each step begins, until the act
        // has landed, which may itself have put it there. A walk to one that is gone never begins, and says no more.
        let begins = match &next {
            Next::Walk(_) | Next::Planning | Next::Move { .. } | Next::Sit { .. } => true,
            Next::End(how) => how.as_str() == "node-gone",
            _ => false,
        };
        if begins
            && self.runs.get(&run).is_some_and(|fr| !fr.runner.landed())
            && let Some(r) = self.lost_sight(w, run)
        {
            return self.end_refused(w, run, r, now);
        }
        let Some(fr) = self.runs.get_mut(&run) else {
            return;
        };
        let body = fr.body;
        let long = fr.long.is_some();
        // The route claim a plan was awaited with (`Next::Planning`) belongs to the walk: a step that is not a walk
        // (an approach with no way goes straight to its move) gives it back, so a Soul's own walk during that move
        // leaves the run at the move's phase end, as rule 10 says, and a move that moves the body is not its own rival
        // (S11 review).
        if !matches!(next, Next::Walk(_) | Next::Planning | Next::Sleep)
            && !self.walks.iter().any(|r| r.body == body)
            && let Some(d) = fr.walk.take()
        {
            let _ = w.controller.release(body, d);
        }
        match next {
            Next::Sleep => {}
            Next::Planning => {
                // Claim the same walk resources at the original step start. An older walk is cancelled/neutralized
                // now, so it cannot keep moving the sampled body while this form awaits its plan.
                if fr.walk.is_none() {
                    match w
                        .controller
                        .claim(body, &skills::route::Route::sent(0, 0).shape())
                    {
                        Ok(driver) => fr.walk = Some(driver),
                        Err(r) => return self.end_refused(w, run, r, now),
                    }
                }
                self.planning.insert(run);
            }
            Next::End(how) if long && how.as_str() == "done" => self.stage_done(w, run, now),
            Next::End(how) => self.finish(w, run, how, now),
            Next::Walk(skill) => match fr
                .walk
                .take()
                .map_or_else(|| w.controller.claim(body, &skill.shape()), Ok)
            {
                Ok(driver) => {
                    fr.walk = Some(driver);
                    self.marks.push(WalkMarks::Began(body));
                    self.walks.push(Run {
                        body,
                        driver,
                        skill,
                    });
                }
                Err(r) => self.woken_by(w, run, r, now, |n| Woke::Walked(Progress::Failed(n))),
            },
            // A standing slot (C33, #3598) is taken by the same hand-off on the body's feet: B2's rise move (the body
            // stays upright; its contact hands it into the slot) held in the standing stance.
            Next::Sit {
                node,
                slot,
                lie,
                stand,
            } => {
                // #9214: what the act needs of the thing was decided as the walk began; the thing may have changed since.
                if fr.walked
                    && self.asks_arrivals
                    && let Some((form, args)) = fr.noted.asked.clone()
                {
                    // (asked once for this walk)
                    fr.walked = false;
                    let view = amounts::View {
                        tree: w.tree,
                        out: &self.out,
                    };
                    let touch = fr.noted.touch.as_ref();
                    let moved = touch.map_or_else(BTreeSet::new, |t| {
                        t.moved(&view, &fr.noted.seen, body, w.controller)
                    });
                    self.arrivals.push(Arrival {
                        run,
                        body,
                        node: fr.node,
                        form,
                        args,
                        empty: fr
                            .noted
                            .touch
                            .as_ref()
                            .map_or_else(BTreeSet::new, |t| t.empty().clone()),
                        moved,
                        sit: (node, slot, lie, stand),
                    });
                    return;
                }
                let mv = name(match (stand, lie) {
                    (true, _) => "souls:rise",
                    (false, true) => "souls:lie",
                    (false, false) => "souls:sit",
                });
                let (Some(found), Some(places)) =
                    (w.library.iter().find(|m| m.name == mv), w.places.as_mut())
                else {
                    return self.wake(w, run, Woke::Moved(name("place-unknown")), now);
                };
                // (of one that moves with its cabin, at the stop the body was walked to: #12107)
                let stands = places.slots.asks_by(w.controller, body, node);
                let place = places.slots.place_by(node, slot, stands);
                if place.is_none() {
                    return self.wake(w, run, Woke::Moved(name("place-unknown")), now);
                }
                let mut geo = seat_reach(w.reach, w.controller, places.slots, body, place);
                // #5883: a standing seat of several places is reached at the place the body takes, not the seat's
                // middle, so each dancer is handed in at its own place.
                if stand
                    && let (Some(to), Some(p)) = (
                        places
                            .slots
                            .place_stand(w.controller, places.floors, body, node, slot),
                        geo.place.as_mut(),
                    )
                {
                    p.1 = to;
                }
                let request = Request {
                    body,
                    thing: node,
                    slot: Some(slot),
                    mv: found,
                    stance: match (stand, lie) {
                        (true, _) => crate::controller::Stance::Stand,
                        (false, true) => crate::controller::Stance::Lie,
                        (false, false) => crate::controller::Stance::Sit,
                    },
                };
                let taken = places
                    .slots
                    .commit(
                        w.controller,
                        w.due,
                        w.mint,
                        w.moves,
                        &geo,
                        places.floors,
                        &[request],
                        now,
                    )
                    .pop()
                    .map(|(_, r)| r);
                // #11813: its cabin is not at the platform: who walked there waits for it, when it comes soon.
                let comes = matches!(&taken, Some(Err(r)) if r.name == "boarding-frame-away")
                    .then(|| places.slots.cabin_comes(node, slot, stands, now))
                    .flatten();
                if let Some(comes) = comes {
                    self.seat_way.insert(run, (node, slot, lie, stand));
                    // (once for each time it is to come: it may leave before the way to it is clear)
                    if self.cabins.insert(run, comes) == Some(comes) {
                        return;
                    }
                    fr.due = comes
                        .saturating_add(span(fr.runner.ahead(), fr.runner.limits()))
                        .min(fr.intent.expiry);
                    // Its deadline's timer moves with it, as that of a sit held by a body in its way does.
                    if let Some((&id, _)) = self.by_timer.iter().find(|(_, r)| **r == run)
                        && w.due.clear(body, id).is_ok()
                    {
                        let _ = w.due.set(crate::timers::Timer {
                            node: body,
                            id,
                            due: fr.due,
                            name: name("souls:form-deadline"),
                        });
                    }
                    self.waits.push((
                        run,
                        Refusal {
                            name: CABIN_WAITS,
                            detail: format!(
                                "{}: your place on it is at the platform in {} s; you wait for it there and get in \
                                 by yourself",
                                show(node),
                                secs_to(comes, now)
                            ),
                        },
                    ));
                    return;
                }
                match taken {
                    Some(Ok(n)) => {
                        // #8853: a sit that waited on a still body has its whole step from now, and its act is due
                        // again by it, as a leave whose way out cleared.
                        if self.still_way.remove(&run).is_some() {
                            self.still_told.remove(&run);
                            fr.due = now
                                .saturating_add(span(fr.runner.ahead(), fr.runner.limits()))
                                .min(fr.intent.expiry);
                            self.late.push(run);
                            if let Some((&id, _)) = self.by_timer.iter().find(|(_, r)| **r == run)
                                && w.due.clear(body, id).is_ok()
                            {
                                let _ = w.due.set(crate::timers::Timer {
                                    node: body,
                                    id,
                                    due: fr.due,
                                    name: name("souls:form-deadline"),
                                });
                            }
                        }
                        // #11089: a sit that has begun is not cut on its way, however late it began (somebody crossed
                        // it) and however long it is: where its move ends past its timer, the timer goes behind it and
                        // its act is due as much later. Where it ends in time nothing changes; nothing is due earlier.
                        let ends = w.moves.record(n).and_then(|r| r.ends.last().copied());
                        if let Some(until) = ends.map(|e| e.saturating_add(OWN_MARGIN))
                            && let Some((&id, _)) = self.by_timer.iter().find(|(_, r)| **r == run)
                            && let Ok(mut timer) = w.due.clear(body, id)
                        {
                            let later = until.min(fr.intent.expiry).saturating_sub(timer.due);
                            if later > 0 {
                                timer.due = timer.due.saturating_add(later);
                                let due = fr.due.saturating_add(later).min(fr.intent.expiry);
                                fr.due = fr.due.max(due);
                                self.late.push(run);
                            }
                            let _ = w.due.set(timer);
                        }
                        self.crowded.remove(&run);
                        self.ended_short.remove(&run);
                        fr.mv = Some(n);
                        // A sit, lie or standing slot's move is a record for viewers, as a move's is (P4d D6).
                        if let Some(r) = w.moves.record(n) {
                            self.out.push(seat_move(run, fr, body, r, now));
                        }
                    }
                    // #8853: a wait on a still body that reached its bound ends by the refusal of before, whatever is
                    // in the way now.
                    Some(Err(r))
                        if (r.name == crate::slots::WAY_CROSSING
                            || r.name == "place-way-taken")
                            && self.still_way.get(&run).is_some_and(|(end, _)| now >= *end) =>
                    {
                        self.still_way.remove(&run);
                        self.still_told.remove(&run);
                        if let Some((by, _)) = places.slots.way_body(w.controller, body, node, slot)
                        {
                            self.way_named.insert(run, by);
                        }
                        self.refused(w, run, way_waited(r), now)
                    }
                    Some(Err(r)) if r.name == crate::slots::WAY_CROSSING => {
                        self.seat_way.insert(run, (node, slot, lie, stand));
                    }
                    // #8853: a body standing still in the way holds the sit as a crossing one does. It is told once,
                    // and so is the one who waits (again only when the body in the way changes); one clock, begun
                    // the first tick the way was found so taken.
                    Some(Err(r)) if r.name == "place-way-taken" => {
                        let by = places
                            .slots
                            .way_body(w.controller, body, node, slot)
                            .map(|(by, _)| by);
                        let Some(by) = by else {
                            return self.refused(w, run, r, now);
                        };
                        let begun = self.still_way.get(&run).copied();
                        let end = begun.map_or(now.saturating_add(WAY_WAIT), |(end, _)| end);
                        if begun.is_none() {
                            fr.due = fr
                                .intent
                                .expiry
                                .min(end.saturating_add(fr.runner.limits().tick));
                            // Its deadline's timer moves with it, as a leave's does when its way out clears.
                            if let Some((&id, _)) = self.by_timer.iter().find(|(_, r)| **r == run)
                                && w.due.clear(body, id).is_ok()
                            {
                                let _ = w.due.set(crate::timers::Timer {
                                    node: body,
                                    id,
                                    due: fr.due,
                                    name: name("souls:form-deadline"),
                                });
                            }
                        }
                        if begun.is_none_or(|(_, old)| old != by) {
                            self.in_way.push(InWay {
                                waiter: body,
                                intent: fr.intent.id,
                                by,
                                thing: node,
                                until: end,
                                first: begun.is_none(),
                                tell: self.still_told.entry(run).or_default().insert(by),
                                at: now,
                                to: places.slots.way_to(node, slot),
                            });
                            self.waits.push((
                                run,
                                Refusal {
                                    name: WAY_WAITS,
                                    detail: format!(
                                        "{}: {} stands in the way and is told so; your sit waits, at most {} s, and \
                                         starts by itself once the way is clear",
                                        show(node),
                                        show(by),
                                        WAY_WAIT / 1_000_000
                                    ),
                                },
                            ));
                        }
                        self.still_way.insert(run, (end, by));
                        self.seat_way.insert(run, (node, slot, lie, stand));
                    }
                    // #8746: a sit out of reach names the body in its way, so the hiding rule is asked of it too.
                    Some(Err(r)) => {
                        let by = (r.name == "out-of-reach")
                            .then(|| places.slots.way_body(w.controller, body, node, slot))
                            .flatten();
                        // #10315: out of reach only because the crowd ended its walk short: it walks on.
                        let short = self.ended_short.remove(&run);
                        if short && r.name == "out-of-reach" {
                            let held = by.and_then(|(by, moving)| {
                                if moving {
                                    return None;
                                }
                                let (_, to) = places.slots.way_to(node, slot)?;
                                Some(HeldWay {
                                    by,
                                    at: w.controller.body(by)?.pose.position,
                                    to,
                                    left: crate::spots::flat(
                                        w.controller.body(body)?.pose.position,
                                        to,
                                    ),
                                })
                            });
                            if self.walks_on(run, now, held) {
                                return self.wake(w, run, Woke::Crowded, now);
                            }
                        }
                        if let Some((by, _)) = by {
                            self.way_named.insert(run, by);
                        }
                        self.refused(w, run, r, now);
                    }
                    None => self.wake(w, run, Woke::Moved(name("place-unknown")), now),
                }
            }
            // A ground posture where the body stands (C25, SA-G3): its legs held in that stance until a rise or a walk.
            Next::Settle { lie } => {
                // #11864: a body lies down on free ground, as for a move on it.
                if lie && !self.goes_down(w, run, free_ground::Down::Lies, now) {
                    return;
                }
                let stance = if lie {
                    crate::controller::Stance::Lie
                } else {
                    crate::controller::Stance::Sit
                };
                if let Some(d) = self.settled.remove(&body) {
                    let _ = w.controller.release(body, d);
                }
                let held = w.controller.claim(body, &settled_shape()).and_then(|d| {
                    w.controller
                        .set(body, d, crate::controller::Part::Stance(stance))
                        .map(|()| d)
                });
                match held {
                    Ok(d) => {
                        self.settled.insert(body, d);
                        self.wake(w, run, Woke::Moved(name("done")), now);
                    }
                    Err(r) => self.refused(w, run, r, now),
                }
            }
            // Out of a seat by B3's rise (its end wakes the run, [`Forms::fire`]); up from a ground posture, or a body
            // standing, at once (C25).
            Next::Rise => {
                let seated = w.places.as_ref().and_then(|p| p.slots.held_by(body));
                // A body in a seat rises from it (0.135 E21): a ground posture it settled into before was ended by the
                // walk to the seat, which claimed its legs, so the record of it is dropped, not released.
                if let Some(d) = self.settled.remove(&body)
                    && seated.is_none()
                {
                    let _ = w.controller.release(body, d);
                    return self.wake(w, run, Woke::Moved(name("done")), now);
                }
                let Some(_) = seated else {
                    return self.wake(w, run, Woke::Moved(name("done")), now);
                };
                let (Some(found), Some(places)) = (
                    w.library.iter().find(|m| m.name.as_str() == "souls:rise"),
                    w.places.as_mut(),
                ) else {
                    return self.wake(w, run, Woke::Moved(name("move-unknown")), now);
                };
                // A body held standing in a place whose every exit spot is taken, by bodies or solids (#7472), is never
                // refused its leave (#7973): the leave is taken at once, every effect but the body's own move `here`
                // written now (the member let go, so no move its join caused is asked again; a field it sets, set),
                // the body standing in its place. Only the step out waits, named once ([`WAY_OUT_BLOCKED`], with what
                // blocks it and what follows), asked again each tick until a spot clears, for at most
                // [`WAY_OUT_WAIT`] (never its intent's expiry, which a client may leave unbounded): then the leave
                // ends `done`, the body in its place, the reason its words. A body a running skill holds by a hand (a
                // load it carries with others) has nothing written early: what it holds goes out with it, so its
                // effects wait for its step out, and a wait that reaches the bound ends by
                // [`WAY_OUT_BLOCKED`], nothing written. Any other refusal is the rise's own, as before.
                if let Err(r) = places.slots.way_out(w.controller, places.floors, body, now)
                    && r.name == "off-surface"
                {
                    match self.blocked.get(&run).map(|(end, ..)| *end) {
                        None => {
                            let early = !hand_held(w.controller, body);
                            let thing = fr.node;
                            // its act is due a tick after its wait ends, so the wait's end ends it, not the deadline
                            let end = now.saturating_add(WAY_OUT_WAIT);
                            fr.due = fr
                                .intent
                                .expiry
                                .min(end.saturating_add(fr.runner.limits().tick));
                            let wait = WAY_OUT_WAIT / 1_000_000;
                            let words = if early {
                                format!(
                                    "{}; the leave is taken, its role let go now; it steps out of its place once a \
                                     spot clears, waiting at most {wait} s, else it stays standing there, and once a \
                                     way is open its own `rise`, or a walk, steps it out",
                                    r.detail
                                )
                            } else {
                                format!(
                                    "{}; it holds something, so the leave waits to step out with it, at most {wait} \
                                     s; ask again once a way is open",
                                    r.detail
                                )
                            };
                            self.blocked.insert(run, (end, words.clone(), early));
                            self.waits.push((
                                run,
                                Refusal {
                                    name: WAY_OUT_BLOCKED,
                                    detail: words,
                                },
                            ));
                            let (geometry, slots) =
                                (w.geometry, w.places.as_ref().map(|p| &*p.slots));
                            let within = move |thing: Id| in_hand(geometry, body, thing);
                            let body_place = move |thing: Id, slot: u64| {
                                slots.is_some_and(|s| s.place_in(thing, slot).is_some())
                            };
                            let used = move |c: &Controller| {
                                slots.map(|s| s.in_use(c)).unwrap_or_default()
                            };
                            // What sets a state that its thing's boxes follow waits for the end (#11564): only there
                            // the walkers' map is made with it.
                            let not_here = |e: &form_runner::Effect| match e {
                                form_runner::Effect::Here => false,
                                form_runner::Effect::Set { field, .. } => {
                                    !w.reach.followed(thing, *field)
                                }
                                _ => true,
                            };
                            if early
                                && let Err(r) = self.emit(
                                    w.tree,
                                    w.controller,
                                    w.mint,
                                    &within,
                                    &|out: &[Effect], going: hands::Going<'_>| {
                                        w.reach.pushed(out, going)
                                    },
                                    &body_place,
                                    &used,
                                    &not_here,
                                    run,
                                    now,
                                )
                            {
                                return self.end_refused(w, run, r, now);
                            }
                        }
                        Some(end) if now >= end => return self.way_out_waited(w, run, now),
                        Some(_) => {}
                    }
                    self.rise_way.insert(run);
                    return;
                }
                // A way out cleared (#7472): the rise is given its whole step from now, and its act is due again by
                // it (#7973: published again, however late in the wait it cleared).
                if self.blocked.remove(&run).is_some() {
                    fr.due = now
                        .saturating_add(span(fr.runner.ahead(), fr.runner.limits()))
                        .min(fr.intent.expiry);
                    self.late.push(run);
                    if let Some((&id, _)) = self.by_timer.iter().find(|(_, r)| **r == run)
                        && w.due.clear(body, id).is_ok()
                    {
                        let _ = w.due.set(crate::timers::Timer {
                            node: body,
                            id,
                            due: now.saturating_add(fr.runner.limits().step_move),
                            name: name("souls:form-deadline"),
                        });
                    }
                }
                // #12300: who stands in its way makes room first.
                if (places.slots).waits_for_room(w.controller, places.floors, body, now) {
                    self.rise_way.insert(run);
                    return;
                }
                let geo = seat_reach(
                    w.reach,
                    w.controller,
                    places.slots,
                    body,
                    places.slots.held_place(body),
                );
                match places.slots.rise(
                    w.controller,
                    w.due,
                    w.mint,
                    w.moves,
                    &geo,
                    body,
                    found,
                    now,
                ) {
                    Ok(n) => {
                        // A run that goes on at the thing it rises from measures from the stand point: its rise ends
                        // there as before; the last step there, or a bare leave, steps clear of the place (#8853).
                        let goes_on = !self.left.contains(&run)
                            && fr.runner.ahead().iter().skip(1).any(|s| match s {
                                Step::WalkTo { on, .. }
                                | Step::Move { on, .. }
                                | Step::Sit { on, .. } => Some(on.unwrap_or(fr.node)) == seated,
                                _ => false,
                            });
                        places.slots.rise_stays(body, goes_on);
                        fr.mv = Some(n);
                        // A rise is a record for viewers, as a move is (P4d D6).
                        if let Some(r) = w.moves.record(n) {
                            self.out.push(seat_move(run, fr, body, r, now));
                        }
                    }
                    Err(r) if r.name == crate::slots::WAY_CROSSING => {
                        self.rise_way.insert(run);
                    }
                    Err(r) => self.refused(w, run, r, now),
                }
            }
            Next::Move { name: mv, node, at } => {
                let Some(found) = named(w.library, w.tree, &mv) else {
                    return self.wake(w, run, Woke::Moved(name("move-unknown")), now);
                };
                let mut found = found.into_owned();
                if let Some(at) = at {
                    found.contact = at;
                }
                // #8300: a move that turns a part of the run's own thing (a door's leaf as it opens) is not made while
                // a body stands where the part sweeps: the world never moves a part through a body, nor the body.
                if node == fr.node
                    && let Some(r) = swing_refusal(w, body, node, &landing_sets(fr))
                {
                    return self.refused(w, run, r, now);
                }
                // A move made from a seat (`Move::seated`: a stretch, a slump) by a body in a seat, a bed or a standing
                // slot leaves its legs where the slot holds them (#4143): it neither claims nor blocks them, which the
                // slot's hold would refuse `resource-held` while the client's form rules say yes. Every other move of a
                // body seated or lying (a jump, a bow) still claims the legs, and the seat's hold refuses it: a gateway
                // sit writes no `posture`, so a form's posture need alone would let it play through the seat.
                // A body the slot holds standing (handed in on its feet, #5430), once it is in the slot, makes any move
                // so: a move changes no place and no support, the slot keeps it on its place and standing, and its
                // legs stay the slot's.
                let held = w.places.as_ref().and_then(|p| {
                    p.slots.held_by(body)?;
                    Some(p.slots.stance(body))
                });
                let in_slot = w
                    .controller
                    .body(body)
                    .is_some_and(|b| b.pose.support == replica::pose::Support::Slot);
                // A move done on the ground (`Move::ground`: push-ups, yoga) is refused a body the slot holds standing
                // (#5729): the slot keeps it on its feet, so it would lie down where it is held standing.
                let standing = in_slot && held == Some(Some(crate::controller::Stance::Stand));
                if found.ground && standing {
                    let thing = w.places.as_ref().and_then(|p| p.slots.held_by(body));
                    let r = Refusal {
                        name: "move-needs-ground",
                        detail: format!(
                            "{} is done on the ground; {} is held standing in a slot of {}",
                            found.name.as_str(),
                            show(body),
                            thing.map_or_else(|| "a thing".to_owned(), show),
                        ),
                    };
                    return self.refused(w, run, r, now);
                }
                // #11864: nor is it made where another body or a thing takes the ground its body needs: the body walks to
                // free ground close by first.
                if node == body {
                    fr.goes = fr.goes.filter(|_| found.ground);
                    if let Some(down) = free_ground::Down::of(&found).filter(|_| !in_slot)
                        && !self.goes_down(w, run, down, now)
                    {
                        return;
                    }
                }
                // #11884: others keep off the ground its body takes, for as long as it is there.
                if let Some(down) = free_ground::Down::of(&found).filter(|_| !in_slot) {
                    free_ground::takes(w.controller, body, Some(down));
                }
                let Some(fr) = self.runs.get_mut(&run) else {
                    return;
                };
                // A move that is made lying on a thing too (`Move::lying`: sit-ups on a bench, the sky from a hammock)
                // by a body lying in a slot, whatever thing that is: the same, its legs stay the slot's. One who sits
                // there gets nothing by it.
                if held.is_some_and(|stance| crate::moves::legs_left(&found, in_slot, stance)) {
                    use replica::bodies::{Class, Want};
                    found.claims.retain(|c| {
                        !matches!(
                            c,
                            Want::All(Class::Locomotion) | Want::One(Class::Locomotion)
                        )
                    });
                    found.blocks.retain(|c| *c != Class::Locomotion);
                }
                // #5608: the body's hands that hold nothing, as the tree stands at the tick's start, so a one-hand move
                // is given one of them. A move whose form needs a thing in the hand (a planter's `pour` from the can
                // held, a book slid back onto its shelf) or at a thing the body holds (a `consume`) uses what its hand
                // holds: it is given none.
                // #10386: it is made with the hand that holds what the form needs, not the first that is free: the run's
                // own thing when the body holds it, else the thing the move is at, else the thing an argument of its
                // form names (a sink's `wash`), else a thing of a kind it needs.
                // #10933: a movement of a creator's kind that does not say it uses what is held is made with an empty hand.
                let bare = hands::needs_empty(&found);
                let holding = w.controller.claims(body).filter(|_| !bare).and_then(|b| {
                    let all = hands::hands(b.family());
                    let holder = |t: Id| {
                        all.iter()
                            .find(|h| hands::in_slot(w.tree, body, h.slot) == Some(t))
                    };
                    let of_kind = |k: &String| {
                        all.iter().find(|h| {
                            hands::in_slot(w.tree, body, h.slot)
                                .and_then(|t| w.tree.handle(t))
                                .and_then(|t| w.tree.node(t))
                                .is_some_and(|n| plain(n.kind().as_str()) == k)
                        })
                    };
                    let at = w.reach.aimed(body, &found.contact).unwrap_or(node);
                    holder(fr.node)
                        .or_else(|| holder(node))
                        .or_else(|| holder(at))
                        .or_else(|| fr.noted.held.iter().copied().find_map(holder))
                        .or_else(|| fr.noted.holds.iter().find_map(of_kind))
                        .map(|h| h.resource.clone())
                });
                let empty: Vec<Name> = w
                    .controller
                    .claims(body)
                    .map(|b| {
                        let all = hands::hands(b.family());
                        let in_hand = |t: Id| {
                            let n = w.tree.handle(t).and_then(|h| w.tree.node(h));
                            n.is_some_and(|n| {
                                n.parent() == Some(body)
                                    && all.iter().any(|h| n.slot() == Some(h.slot))
                            })
                        };
                        let at = w.reach.aimed(body, &found.contact).unwrap_or(node);
                        if !bare && (fr.noted.uses_held || in_hand(node) || in_hand(at)) {
                            Vec::new()
                        } else {
                            hands::free_hands(w.tree, &self.hand_rules, body, &all)
                        }
                    })
                    .unwrap_or_default()
                    .into_iter()
                    .map(|h| h.resource)
                    .collect();
                let kept = hands::empty_for(w.tree, &self.hand_rules, w.controller, body, &found);
                let kept = match kept {
                    Ok(kept) => kept,
                    Err(r) => return self.refused(w, run, r, now),
                };
                let with = holding
                    .and_then(|h| hands::one_hand(&found, h))
                    .or_else(|| hands::as_written(w.tree, w.controller, body, &found, &kept));
                let mut start = |mv: &Move| {
                    w.moves.start_with_empty(
                        w.controller,
                        w.due,
                        w.mint,
                        w.reach,
                        body,
                        mv,
                        node,
                        now,
                        &empty,
                    )
                };
                // Refused so (that hand is in another move, or out of reach), it is made as before.
                let begun = match with {
                    Some(with) => start(&with).or_else(|_| start(&found)),
                    None => start(&found),
                };
                match begun {
                    Ok(n) => {
                        fr.mv = Some(n);
                        fr.round = found.round.clone().map(|r| (r, found.reach));
                        // #8300: a contact on a moving part of the run's thing rides it; the record says where.
                        if node == fr.node
                            && let Some((at, to)) =
                                w.reach.touch(node, &found.contact, &sets_of(&fr.effects))
                        {
                            w.moves.touch(n, replica::moves::Touch { on: node, at, to });
                        }
                        if let Some(words) = w.moves.afar(n) {
                            fr.afar = Some(words.to_owned());
                        }
                        // A repeated move (a dance for a minute) is a record for viewers at its first move and again
                        // every `REWRITE_US` (a viewer who comes in mid-dance draws it from the next), each planned to
                        // the latest its step can end (its start, its length and one more move); the other repeats
                        // write nothing, and the run's end (`souls:form-ended`) is where it stopped (0.135).
                        let repeat = fr.runner.repeat();
                        if let Some(r) = w
                            .moves
                            .record(n)
                            .filter(|_| !repeat.is_some_and(|(_, _, again)| again))
                        {
                            let mut r = r.clone();
                            let one = r.ends.last().map_or(0, |l| l.saturating_sub(r.start));
                            if let (Some((since, length, _)), Some(last)) =
                                (repeat, r.ends.last_mut())
                            {
                                *last = since.saturating_add(length).saturating_add(one);
                            }
                            if let Some(t) = w.reach.aimed(body, &r.contact) {
                                r.target = t;
                            }
                            let o = Open {
                                run,
                                body,
                                node: fr.node,
                                intent: fr.intent.id,
                                actor: fr.intent.actor,
                                link: None,
                            };
                            let fields = BTreeMap::from([
                                (1, Value::Uint(run)),
                                (2, body.to_value()),
                                (3, as_bytes(r.to_value())),
                            ]);
                            self.out
                                .push(entry(&o, now, Vec::new(), name(MOVED), fields));
                        }
                    }
                    Err(r) => self.refused(w, run, r, now),
                }
            }
        }
    }

    /// A long form's stage ended (F11): one entry writes its effects and the stage field, keyed (intent, stage number),
    /// unless that key is written or waiting to be; then the next stage's runner starts, or after the last the run
    /// ends `done`.
    fn stage_done<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        now: Micros,
    ) {
        let Some(fr) = self.runs.get_mut(&run) else {
            return;
        };
        let Some(long) = fr.long.as_mut() else {
            return;
        };
        let at = long.at;
        let last = at + 1 == long.stages.list.len();
        let key = (fr.intent.id, at as u64);
        let written = self
            .applied
            .get(&key.0)
            .is_some_and(|k| k.entries.contains_key(&key.1));
        // #8354: a stage's effects land as a form's do: not while a body stands where a part they turn would sweep.
        if !written
            && let Some(r) =
                swing_refusal(w, fr.body, fr.node, &sets_of(&long.stages.list[at].effects))
        {
            return self.end_refused(w, run, r, now);
        }
        if !written && self.pending.insert(key) {
            let stage = &long.stages.list[at];
            let next = if last { 0 } else { at as u64 + 1 };
            let sets = stage
                .effects
                .iter()
                .filter_map(|e| match e {
                    form_runner::Effect::Set { field, to } => Some((*field, to.clone())),
                    _ => None,
                })
                .chain([(long.stages.field, Value::Uint(next))]);
            let changes: Vec<ChangeRec> = sets
                .map(|(field, to)| ChangeRec {
                    change: Change::Set {
                        node: fr.node,
                        field,
                        to,
                        by: None,
                    },
                    rest: Rest::new(),
                })
                .collect();
            let fields = BTreeMap::from([
                (1, Value::Uint(key.1)),
                (2, int(fr.intent.expiry)),
                (3, Value::Bytes(fr.intent.digest.to_vec())),
            ]);
            let open = Open {
                run,
                body: fr.body,
                node: fr.node,
                intent: fr.intent.id,
                actor: fr.intent.actor,
                link: None,
            };
            self.out.push(entry(&open, now, changes, name(KEY), fields));
        }
        if last {
            return self.finish(w, run, name("done"), now);
        }
        long.at += 1;
        let next = &long.stages.list[at + 1];
        fr.runner = Runner::new(next.steps.clone(), fr.node, long.limits);
        fr.runner.puts(&next.effects);
        // The body may have taken or left a place in the stage before: measured as it is held now (#8860).
        fr.runner.held(held_as(w, fr.body));
        self.wake(w, run, Woke::Start, now);
    }

    /// Ends run `run` as `how`: its walk stopped and its driver released, its move cancelled, its timers cleared.
    /// Starts the round of run `run`'s move `instance` at its contact (#7374): the round's legs ([`skills::round`])
    /// run as a walk under the move's own driver, which holds the legs and the hand, from where the world says the
    /// contact lies ([`Reach::round`]), with what is left of the move's `reach` to that point alone as its slack.
    /// Refused `round-unknown` when the world does not say, or the move holds nothing; `out-of-reach` when the point
    /// itself is beyond the reach (a thing's box may be in reach while the point it is held by is not).
    pub(super) fn go_round<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        instance: Instance,
        round: replica::moves::Round,
        reach: i64,
    ) -> Result<(), Name> {
        let unknown = || name("round-unknown");
        let fr = self.runs.get_mut(&run).ok_or_else(unknown)?;
        let (driver, rec) = (w.moves.driver(instance), w.moves.record(instance));
        let (Some(driver), Some(rec)) = (driver, rec) else {
            return Err(unknown());
        };
        let (offset, edge) = w
            .reach
            .round(fr.body, rec.target, &rec.contact)
            .ok_or_else(unknown)?;
        let slack = reach - (skills::round::flat(offset) - edge);
        if slack < 0 {
            return Err(name("out-of-reach"));
        }
        let body = fr.body;
        fr.walk = Some(driver);
        fr.rounding = true;
        fr.round_held = Some(rec.target);
        self.marks.push(WalkMarks::Began(body));
        self.walks.push(Run {
            body,
            driver,
            skill: Box::new(skills::round::Round::new(
                offset,
                round.side,
                round.length,
                slack,
            )),
        });
        Ok(())
    }

    /// A leave whose way out stayed shut for [`WAY_OUT_WAIT`] (#7973) ends `done`: every effect but `here` was written
    /// when it began to wait, the body stays standing in its place, and its words say why. One whose body held
    /// something wrote nothing early and ends by [`WAY_OUT_BLOCKED`].
    pub(super) fn way_out_waited<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        now: Micros,
    ) {
        match self.blocked.remove(&run) {
            Some((_, words, true)) => {
                self.refusal = Some((
                    run,
                    name("done"),
                    format!("{WAY_OUT_BLOCKED}: {words}"),
                    Stated::default(),
                ));
                self.finish(w, run, name("done"), now);
            }
            // nothing was written early (it holds something): it ends by the reason, nothing written
            Some((_, words, false)) => {
                self.refusal = Some((run, name(WAY_OUT_BLOCKED), words, Stated::default()));
                self.finish(w, run, name(WAY_OUT_BLOCKED), now);
            }
            None => self.finish(w, run, name("done"), now),
        }
    }

    pub(super) fn finish<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        how: Name,
        now: Micros,
    ) {
        self.planning.remove(&run);
        self.committing.remove(&run);
        self.landing.remove(&run);
        self.settling.remove(&run);
        self.seat_way.remove(&run);
        self.still_way.remove(&run);
        self.still_told.remove(&run);
        self.cabins.remove(&run);
        self.ended_short.remove(&run);
        let kept = self.crowded.remove(&run).is_some();
        self.rise_way.remove(&run);
        self.left.remove(&run);
        self.blocked.remove(&run);
        let Some(fr) = self.runs.get_mut(&run) else {
            return;
        };
        let body = fr.body;
        // #10315: refused where the crowd kept it, it stays there: the caller sees that it stands apart (#9248).
        if kept && self.apart && self.refusal.as_ref().is_some_and(|r| r.0 == run) {
            self.walk_ended.push(body);
        }
        if let Some(d) = fr.walk.take() {
            Self::drop_walk(&mut self.walks, &mut self.marks, body);
            let _ = w.controller.release(body, d);
        }
        // A seat's move ends through the places (E11b), as a cancel under it does in `Slots::fire`: a sit not yet in
        // the slot gives the seat back, a body in the slot is left seated, never half sat with its seat held.
        if let Some(n) = fr.mv.take() {
            let sitting = matches!(fr.runner.step(), Some(Step::Sit { .. }));
            let held = w.places.as_mut().and_then(|p| {
                p.slots.cancel(
                    w.controller,
                    w.due,
                    w.moves,
                    p.floors,
                    body,
                    n,
                    now,
                    name("form-ended"),
                )
            });
            match held {
                Some(true) if sitting => self.seat_posture(w.tree, run, now),
                Some(_) => {}
                None => {
                    w.moves
                        .cancel(w.controller, w.due, n, now, name("form-ended"));
                }
            }
        }
        let Some(fr) = self.runs.remove(&run) else {
            return;
        };
        let down = self.stays_down(w, &fr, how.as_str() == "done");
        free_ground::takes(w.controller, fr.body, down);
        self.by_body.remove(&fr.body);
        self.by_intent.remove(&fr.intent.id);
        let mine: Vec<Id> = self
            .by_timer
            .iter()
            .filter(|(_, r)| **r == run)
            .map(|(id, _)| *id)
            .collect();
        for id in mine {
            self.by_timer.remove(&id);
            let _ = w.due.clear(fr.body, id);
        }
        self.unreserve(run, fr.held, &fr.slots_held);
        // A removal this tick (a run's own effect, F4) took the thing and its link: the ending has no unlink, and the
        // body writes it. So does one the log holds already (#9680), of a thing that was there as the run started: the
        // run's own, written in a part of its own with the walkers' maps (#7820), or a creator's meanwhile. Which it
        // was is `how`'s to say, not asked here.
        let removed = (fr.kinds.contains_key(&fr.node) && w.tree.handle(fr.node).is_none())
            || amounts::View {
                tree: w.tree,
                out: &self.out,
            }
            .removed(fr.node);
        // #10068: an act that changes nothing is done where its thing is: with the thing taken out of the world while it
        // waited there, its answer says that, as one that would have changed it does. A leave is done all the same.
        // Where its asker named the thing, it is done where its asker sees it (#3915), but for a body in a place of it:
        // a sit goes on once the body is there.
        let changes = fr.long.is_some() || !fr.effects.is_empty();
        let lost = if how.as_str() != "done" || changes || fr.noted.leave {
            None
        } else {
            let in_it = w.places.as_ref().and_then(|p| p.slots.held_by(fr.body)) == Some(fr.node);
            let own = fr.noted.named.get(&fr.node).filter(|_| !in_it);
            let own: BTreeSet<Id> = own.copied().into_iter().collect();
            let unseen = w.reach.out_of_sight(&self.out, fr.body, &own);
            let kind = fr.kinds.get(&fr.node).map(Name::as_str);
            unseen.or_else(|| removed.then(|| crate::slots::gone(fr.node, kind)))
        };
        let how = match lost {
            Some(r) => {
                self.refusal = Some((run, name(r.name), r.detail, Stated::default()));
                name(r.name)
            }
            None => how,
        };
        let o = Open {
            run,
            body: fr.body,
            node: if removed { fr.body } else { fr.node },
            intent: fr.intent.id,
            actor: fr.intent.actor,
            link: fr.held.filter(|_| !removed).map(|(_, l)| l),
        };
        self.write_end(&o, now, how.clone());
        let (why, (next, said)) = self
            .refusal
            .take()
            .filter(|(r, n, ..)| *r == run && *n == how)
            .map_or_else(Default::default, |(.., why, stated)| (Some(why), stated));
        let why = why
            .or_else(|| fr.afar.clone().filter(|_| how.as_str() == "done"))
            .or_else(|| fr.runner.words(&how).map(str::to_owned));
        self.ended.push(Ended {
            run,
            body: fr.body,
            at: now,
            how,
            why,
            next,
            said,
        });
        if let Some(p) = self.waiting.remove(&fr.body) {
            let (body, run) = (fr.body, p.run);
            // What its asker named may have gone out of its sight while it waited (#3915): then it never starts, and
            // the body doesn't get up for it.
            let opened = match self.lost_to(w, body, &p.noted, p.long.is_some()) {
                Some(r) => Err(r),
                None => self.open(
                    w,
                    body,
                    p.node,
                    p.intent,
                    p.steps,
                    p.effects,
                    p.long,
                    p.limits,
                    now,
                    Some(run),
                    p.noted,
                ),
            };
            match opened {
                Ok(_) => self.late.push(run),
                Err(r) => self.ended.push(Ended {
                    run,
                    body,
                    at: now,
                    how: name(r.name),
                    why: Some(r.detail).filter(|d| !d.is_empty()),
                    next: None,
                    said: None,
                }),
            }
        }
    }
}
