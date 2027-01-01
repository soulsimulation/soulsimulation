//! One step of the bodies: what each does in it and what it writes.

use super::*;

impl Bodies {
    /// Steps the bodies to world time `now`, a tick at a time, firing each move's phase timers as they fall due.
    /// Returns the intents whose moves ended: done, or the reason by name.
    pub fn step(&mut self, now: Micros) -> Vec<(Id, Result<(), String>)> {
        self.step_jointly(now, &mut sim::controller::Alone)
    }

    /// The bodies that moved on their own legs since this was last asked (#11000), or made way for somebody: none of them
    /// sits or lies any more ([`sim::forms::Forms::stood_by_step`]).
    pub fn stepped(&mut self) -> BTreeSet<Id> {
        std::mem::take(&mut self.stepped)
    }

    /// [`Bodies::step`] with `joint`'s crews (#6300): at every tick it catches up, each crew's bodies step together
    /// with what they hold, or stand ([`sim::controller::Controller::step_jointly`]).
    pub fn step_jointly(
        &mut self,
        now: Micros,
        joint: &mut dyn sim::controller::Joint,
    ) -> Vec<(Id, Result<(), String>)> {
        self.step_with(None, now, joint)
    }

    /// [`Bodies::step_jointly`] beside the world (#8513): a walk to a thing ends `done` only where `world` has the
    /// thing as the walk ends, is sent on to its new place when it moved meanwhile, and tells the distance to there.
    pub fn step_jointly_in(
        &mut self,
        world: &Tree,
        now: Micros,
        joint: &mut dyn sim::controller::Joint,
    ) -> Vec<(Id, Result<(), String>)> {
        let closed = Arc::clone(&self.closed);
        let world = World {
            tree: world,
            closed: &closed,
        };
        self.step_with(Some(&world), now, joint)
    }

    /// #9282: which of each body's hands hold something in `world`, by the hands `rules` say a thing takes, for the holds
    /// a climb gives its hands: said before each step, and before [`Bodies::begin`] for a climb a restart carries on.
    pub fn hands_in(&mut self, world: &Tree, rules: &replica::tree::Rules) {
        let c = &self.runner.controller;
        let full = c
            .families()
            .filter_map(|(b, family)| {
                let full = sim::slots::hands::full_hands(world, rules, b, family);
                (!full.is_empty()).then_some((b, full))
            })
            .collect();
        self.runner.controller.set_full_hands(full);
    }

    fn step_with(
        &mut self,
        world: Option<&World<'_>>,
        now: Micros,
        joint: &mut dyn sim::controller::Joint,
    ) -> Vec<(Id, Result<(), String>)> {
        let mut out = std::mem::take(&mut self.ended);
        // What the restart did with each body it could not leave where the log had it: written with the first tick.
        let at = self.runner.now;
        for (body, how, node, from, to, holds) in std::mem::take(&mut self.restarts) {
            let why = self.restart_why.remove(&body);
            self.wind_log.push(crate::unstick::restarted(
                at,
                body,
                how,
                node,
                from,
                to,
                holds.as_ref(),
                why.as_deref(),
            ));
        }
        while self.runner.now + self.runner.tick <= now {
            // The planner's answers to the last tick's wants (K18b): this tick reads them.
            self.take();
            if !self.on_holds.is_empty() {
                self.down_when_clear(self.runner.now);
            }
            // The tick's order (K18, #3160): due timers first, at the tick's start, then the skills through the
            // host and the controller.
            let at = self.runner.now;
            while let Some(t) = self.due.fire(at + 1) {
                let reach = Reached {
                    cache: &self.reached,
                    order: self.live.get(&t.node).map(|(id, _)| *id),
                    slot: self.slots.held_place(t.node).map(|p| p.place.slot),
                    more: reach_more(&self.runner.controller, t.node),
                    on: None,
                };
                let fired = self.slots.fire(
                    &mut self.runner.controller,
                    &mut self.due,
                    &mut self.mint,
                    &mut self.moves,
                    &reach,
                    &self.town,
                    &t,
                );
                // A seat move whose contact began a glide of its body (a step off its seat) is written again with
                // where and when the glide lands (#6951): the page times its clip by the world's step, not its own.
                if let Some((Fired::Phase { instance, phase: 1 }, Some(Ok(_)))) = &fired
                    && let Some(r) = self.moves.record(*instance).filter(|r| r.land.is_some())
                {
                    self.wind_log.push(seat_move(at, t.node, r));
                }
                // A seat move cut short (a walk took its legs) is written again with how it ended, whatever its act
                // is now: the page cuts its clip there (P4d D6).
                if let Some((Fired::Cancelled(r), _)) = &fired
                    && r.ended.as_ref().is_some_and(|e| e.how.as_str() != "done")
                {
                    self.wind_log.push(seat_move(at, t.node, r));
                }
                let Some(&(id, Live::Place(n))) = self.live.get(&t.node) else {
                    continue;
                };
                if self.moves.record(n).is_some() {
                    continue;
                }
                let how = match &fired {
                    Some((Fired::Done(r) | Fired::Cancelled(r), _)) => r
                        .ended
                        .as_ref()
                        .map_or("cancelled".into(), |e| e.how.as_str().to_owned()),
                    // Refused at its contact (a rise with nowhere to stand, a sit its slot would not take): its words
                    // are its answer's.
                    Some((_, Some(Err(r)))) => {
                        let tree = world.map_or(&self.town.tree, |w| w.tree);
                        let said = self.told_to(tree, t.node, r);
                        self.no_spot.insert(id, said);
                        r.name.to_owned()
                    }
                    _ => "cancelled".into(),
                };
                self.live.remove(&t.node);
                out.push((id, if how == "done" { Ok(()) } else { Err(how) }));
            }
            // A refusal of one body's input is the controller's and leaves the others going; its walk ends by name.
            // A skill that panics is ended by K11's wrapper in the runner (`unit-panicked`); the tick goes on.
            let order_lines = crate::orders::step(self, at, world.map(|w| w.tree));
            self.wind_step(at);
            self.sleepers_aside(at);
            self.step_back_now();
            let mut planned = std::mem::take(&mut self.planned);
            planned.batches = Some(Batches {
                taken: self.taken,
                next: self.sent,
            });
            self.town
                .answers_past(&self.runner.controller, &mut planned);
            self.unstuck.planned(&self.runner, &planned);
            // Observe immediately before each controller step, not at publication: a single call may catch up
            // many ticks, and the first moving sample already contains a whole step of displacement.
            let before: Vec<_> = self
                .runner
                .controller
                .ids()
                .filter_map(|id| {
                    let b = self.runner.controller.body(id)?;
                    Some((id, b.pose, b.linear))
                })
                .collect();
            let (mut wants, _) =
                self.runner
                    .tick_planned_jointly(&mut self.town, &planned, &mut *joint);
            let mut walked = Vec::new();
            for (id, pose, linear) in before {
                let Some(b) = self.runner.controller.body(id) else {
                    self.motion_starts.remove(&id);
                    continue;
                };
                // Never one the world or another carries: a passenger, a step off a seat. But whoever is asked to make way
                // gets up for it: nobody is slid along the ground as they sit or lie.
                let c = &self.runner.controller;
                let makes_way = c.carried(id) && self.unstuck.ladder.stepping_aside(id);
                if b.linear != Vec3::ZERO
                    && (c.crossing(id).is_some()
                        || makes_way
                        || (!c.carried(id)
                            && c.input(id).is_some_and(|i| i.velocity != Vec3::ZERO)))
                {
                    walked.push(id);
                }
                if b.pose.frame != pose.frame || b.pose.support != pose.support {
                    self.motion_starts.remove(&id);
                } else if linear == Vec3::ZERO
                    && b.linear != Vec3::ZERO
                    && matches!(pose.support, Support::Surface { .. })
                {
                    self.motion_starts.entry(id).or_default().push((at, pose));
                }
            }
            for id in walked {
                self.stepped.insert(id);
                // #12027: nor does it lie there any more for those who come by, wherever it stops next.
                self.runner.controller.goes_down(id, None);
            }
            self.sunk_after_tick();
            // A queue's approach whose straight way was not clear asks the same planner batch for its line (B7c), and
            // as a walker's, asks again only once the batch it went in has been taken without it (S8).
            if let Some(batch) = planned.batches {
                let out = &mut self.order_out;
                out.retain(|_, (_, sent)| *sent >= batch.taken);
                wants
                    .lines
                    .extend(order_lines.into_iter().filter(|(body, to)| {
                        if out.get(&body.id).is_some_and(|(t, _)| t == to) {
                            return false;
                        }
                        out.insert(body.id, (*to, batch.next));
                        true
                    }));
            }
            // The never-stuck ladder (0.133 N1): walk-outs, then each walker's rungs; its records are the world's.
            self.keep_in_place();
            let rungs = self.unstuck.after(&mut self.runner, &mut self.town);
            self.wind_log.extend(rungs);
            wants.lines.append(&mut self.unstuck.ladder.way_asks);
            // A body on a ladder link: its line of holds, once as it steps on (#5563).
            let climbed = self.climbs.after(&self.runner, &self.town);
            let at = self.runner.now;
            self.wind_log
                .extend(climbed.iter().map(|r| seat_move(at, r.body, r)));
            // Every body in a seat move, with its seat: its reach for the next tick's phase timers.
            let mut seated: Vec<(Id, Id, Id)> = self
                .live
                .iter()
                .filter(|(_, (_, l))| matches!(l, Live::Place(_)))
                .filter_map(|(b, (id, _))| Some((*b, self.slots.held_by(*b)?, *id)))
                .collect();
            // A discarded obsolete reach is asked again for the same still-waiting move and exact slot.
            seated.extend(
                self.waiting
                    .iter()
                    .filter_map(|w| Some((w.body, w.place?, w.id))),
            );
            wants.reach = self.reach_of(seated);
            // One metadata snapshot per map revision, shared by all form questions in the batch.
            if *self.form_map != self.town.versions {
                self.form_map = Arc::new(self.town.versions.clone());
                self.form_answers.clear();
            }
            wants.form_map = Some(Arc::clone(&self.form_map));
            wants.forms = fresh_forms(
                &mut self.forms_out,
                std::mem::take(&mut self.form_questions),
                &self.form_answers,
                self.taken,
                self.sent,
            );
            debug_assert_eq!(planned.batches.map(|b| b.next), Some(self.sent));
            self.send(wants);
            // Who hears each utterance the step started, as the bodies stand after it (B11, #3369): every body in the
            // zone, a seated or lying one included (#3393).
            let said = std::mem::take(&mut self.runner.said);
            let c = &self.runner.controller;
            let ids: Vec<Id> = c.ids().collect();
            let at = self.runner.now;
            for (speaker, s) in speech::heard(&mut self.hearing, c.near(), ids, &said) {
                self.heard.push((speaker, s, at));
            }
            let walks: Vec<(Id, Id)> = self
                .live
                .iter()
                .filter(|(_, (_, l))| matches!(l, Live::Walk))
                .map(|(b, (id, _))| (*b, *id))
                .collect();
            let mut on_line = std::mem::take(&mut self.unstuck.ladder.closed);
            for (body, id) in walks {
                let mut how = match self.runner.ended.get(&body) {
                    Some((_, Progress::Done)) => {
                        // As near as the crowd allows (A2-4): named in the walk's `done`, then taken off the body.
                        if self
                            .runner
                            .fields
                            .get_mut(&body)
                            .and_then(|f| f.remove(&replica::host::F_SHORT))
                            .is_some()
                        {
                            self.short.insert(id);
                        }
                        Ok(())
                    }
                    // A walk whose legs a newer claim took (its Soul's bow or dance: the controller cancels the walk's
                    // driver) is replaced, and says so as [`Self::replace`] does (#4171), not `resource-not-held`.
                    Some((_, Progress::Failed(n))) if n.as_str() == "resource-not-held" => {
                        Err("claim-taken".to_owned())
                    }
                    Some((_, Progress::Failed(n))) => Err(n.as_str().to_owned()),
                    Some((_, Progress::Going)) => continue,
                    None if self.runner.running(body) => continue,
                    None => Err("claim-taken".to_owned()),
                };
                // #7115: a walk to a point that the never-stuck ladder ends `goal-unreachable` while another body holds
                // that point, the walker held beside it ([`Self::beside_taken`]), is done as near as the crowd allows
                // (A2-4), at once: the way on is the other body, so it is not sent again. The point as its goal reads it:
                // on the level the walk went to (a raised floor's, #5596).
                let mut held = false;
                if matches!(&how, Err(n) if n == "goal-unreachable")
                    && self.runner.controller.carrying(body).is_none()
                    && let Some(&(t, Some(p))) = self.walked_to.get(&id)
                    && let Ok(to) = self.goal(world, body, t, Some(p))
                    && self.beside_taken(body, to.node, to.point())
                {
                    self.short.insert(id);
                    held = true;
                    how = Ok(());
                }
                if let Err(name) = &how
                    && let Some(said) = self.no_spot_said(world, id, body, &planned, name)
                {
                    self.no_spot.insert(id, said);
                }
                // #9344: one the ladder ended says who stands on the line it had, as an act's walk does.
                if matches!(&how, Err(n) if n == "goal-unreachable")
                    && let Some(w) = world
                    && let Some((by, placed)) = on_line.remove(&id)
                    && let Some(by) = self.closed_said(w.closed, w.tree, body, by, placed)
                {
                    let detail = format!("its walk came no nearer: {by}");
                    self.no_spot.insert(
                        id,
                        Refusal {
                            name: "goal-unreachable",
                            detail,
                        },
                    );
                }
                // One that came to a place a wall divides from its target ([`sim::spots::Granted::behind`]): no arrival,
                // however near.
                let behind = how.is_ok() && self.runner.behind.contains(&body);
                // #5254: a walk to a point that ended short of it is sent again while bodies may be moving off its way,
                // [`WALK_AGAIN`] times (some three seconds); then it answers how far short it stopped, and why.
                // #5254: one that came to the place it was granted off the point it was sent to is done there and says
                // so (`goal_moved`): that point in a doorway's or a stair's clearance, moved out to [`sim::spots::CLEAR`]
                // off the passage (A3), at most [`PASSAGE_MOST_MM`]; or off its ground, nearer than a walker's goal
                // tolerance.
                if how.is_ok()
                    && !behind
                    && !self.short.contains(&id)
                    && let Some(&(t, Some(p))) = self.walked_to.get(&id)
                    && let Some(g) = self.runner.granted.get(&body).copied()
                    && let (Some(asked), Some(there)) =
                        (self.gap_to(body, t, p), self.gap_to(body, t, g))
                    && asked > 50
                    && there <= 50
                {
                    match self.town.passage_at(t, p) {
                        Some((thing, kind)) if asked <= PASSAGE_MOST_MM => {
                            self.goal_moved
                                .insert(id, (asked, Some((thing, Some(kind)))));
                        }
                        Some(_) => {}
                        // #7483: a point another body keeps (its place, or it stands there, within both radii) on ground
                        // the walker may stand on and reach (`View::stand_reached`, as the crowd below; a point off its
                        // ground is moved by the ground, not the crowd), the walk at a fine place beside it
                        // (`sim::spots::NEAR_MOST` off, reached within `AT_SPOT`): done as near as the crowd allows at
                        // once, naming that body (below), not sent again (`held`).
                        None if i64::try_from(asked).is_ok_and(|mm| {
                            mm * 1_000 <= sim::spots::NEAR_MOST + skills::route::AT_SPOT
                        }) && self.taken_by(body, t, p).is_some()
                            && self.pose(body).is_some_and(|from| {
                                self.town
                                    .view_for(body)
                                    .is_ok_and(|v| v.stand_reached(t, p, from).is_some())
                            }) =>
                        {
                            self.short.insert(id);
                            held = true;
                        }
                        None if asked <= STOPPED_SHORT_MM => {
                            self.goal_moved.insert(id, (asked, None));
                        }
                        None => {}
                    }
                }
                if how.is_ok()
                    && !behind
                    && !self.goal_moved.contains_key(&id)
                    && let Some(&(t, Some(p))) = self.walked_to.get(&id)
                    && let Some(mm) = self.gap_to(body, t, p).filter(|mm| *mm > STOPPED_SHORT_MM)
                {
                    let n = if held {
                        WALK_AGAIN
                    } else {
                        self.walked_again.get(&id).copied().unwrap_or(0)
                    };
                    // Sent again half a second after it stopped, so bodies in its way have time to move off.
                    let since = self
                        .runner
                        .ended
                        .get(&body)
                        .map_or(Micros::MAX, |(at, _)| self.runner.now.saturating_sub(*at));
                    if n < WALK_AGAIN && since < WALK_AGAIN_AFTER {
                        // #5808: its place is let go while it waits (released at the next tick), so the walk sent again
                        // is granted afresh from where it stands: the nearer place a body has since moved off, not
                        // the one granted while that body stood there.
                        self.runner.end_order(body);
                        continue;
                    }
                    if n < WALK_AGAIN {
                        self.walked_again.insert(id, n + 1);
                        let goal = self.goal(world, body, t, Some(p));
                        let walk =
                            Box::new(Route::sent(self.pace((id, body), None), self.runner.tick));
                        if goal
                            .and_then(|g| self.runner.send(body, walk, g, id))
                            .is_ok()
                        {
                            self.short.remove(&id);
                            continue;
                        }
                    }
                    // Held off its point by others (A2-4): ended short as near as the crowd allows, or at the place it
                    // was granted while another body has taken the point (#5619, [`Self::taken_by`]: its place is
                    // there, or it stands there at rest; one walking past does not count) and the point itself is
                    // ground it may stand on and reach, clear of every doorway and stair (`View::stand_reached`), or
                    // it stands beside that body ([`Self::beside_taken`]: also where nobody can stand on the point).
                    // Done as near as the crowd allows, never `walk.stopped-short`.
                    let crowd =
                        self.short.contains(&id)
                            || (self.runner.granted.get(&body).is_some_and(|g| {
                                self.gap_to(body, t, *g).is_some_and(|mm| mm <= 50)
                            }) && (self.beside_taken(body, t, p)
                                || self.taken_by(body, t, p).is_some()
                                    && self.pose(body).is_some_and(|from| {
                                        self.town
                                            .view_for(body)
                                            .is_ok_and(|v| v.stand_reached(t, p, from).is_some())
                                    })));
                    if crowd {
                        self.short.insert(id);
                    }
                    self.stopped_short.insert(
                        id,
                        (
                            mm,
                            if crowd {
                                HeldOff::Crowd
                            } else {
                                HeldOff::Ground
                            },
                        ),
                    );
                }
                // #8513: a walk to a thing's own place is done only where the world has the thing as the walk ends. Its
                // place read again: moved (to another node, or more than a walker's goal tolerance on the level; taken
                // into a hand; put where it offers a place), the walk is sent on to where it is now, at once, at most
                // [`WALK_AGAIN`] times; after that it ends stopped short, with how far from the thing it stands. Gone
                // out of sight or out of the world, it ends by the name a walk to such a node is refused by.
                if how.is_ok()
                    && let Some(&was) = self.aimed.get(&id)
                    && let Some(&(t, None)) = self.walked_to.get(&id)
                {
                    let is = self.thing_spot(world, body, t);
                    let near = i128::from(STOPPED_SHORT_MM) * 1000;
                    let same = is.is_some_and(|(node, p)| {
                        node == was.0
                            && (i128::from(p.x - was.1.x).pow(2) + i128::from(p.z - was.1.z).pow(2))
                                .isqrt()
                                <= near
                    });
                    if !same {
                        let n = self.walked_again.get(&id).copied().unwrap_or(0);
                        // #9242: one that ended beside it goes as far on as the thing did, never into it; where there
                        // is no ground for that, it stays.
                        let moved = (self.beside_it.contains(&id).then_some(is).flatten())
                            .zip(self.pose(body))
                            .filter(|((node, _), (on, _))| node == on && *on == was.0);
                        let goal = match moved {
                            Some(((node, now), (_, at))) => {
                                let (dx, dz) = (now.x - was.1.x, now.z - was.1.z);
                                let to = Vec3::new(at.x + dx, at.y, at.z + dz);
                                let to = self.goal(world, body, node, Some(to));
                                Ok(to.unwrap_or_else(|_| Target::new(node, at)))
                            }
                            None => self.goal(world, body, t, None),
                        };
                        match goal {
                            Ok(g) => {
                                let walk = Box::new(Route::sent(
                                    self.pace((id, body), None),
                                    self.runner.tick,
                                ));
                                if n < WALK_AGAIN && self.runner.send(body, walk, g, id).is_ok() {
                                    self.walked_again.insert(id, n + 1);
                                    match is {
                                        Some(at) => self.aimed.insert(id, at),
                                        None => self.aimed.remove(&id),
                                    };
                                    self.short.remove(&id);
                                    continue;
                                }
                                let mm = self.gap_of(world, t, body);
                                self.thing_moved.insert(id, mm);
                                self.stopped_short
                                    .insert(id, (mm.unwrap_or(0), HeldOff::Ground));
                            }
                            Err(r) => {
                                how = Err(r.name.to_owned());
                                self.no_spot.insert(id, r);
                            }
                        }
                    }
                }
                // #12433: a walk to a place (a lawn, a square, a lake) is done only where it can come no nearer it. One that
                // can is sent on, at most [`WALK_AGAIN`] times; then it ends stopped short, unless others stand there.
                if how.is_ok()
                    && !behind
                    && !self.short.contains(&id)
                    && !self.stopped_short.contains_key(&id)
                    && let Some(&(t, None)) = self.walked_to.get(&id)
                    && let Some(to) = self.place_goes_on(world, body, t)
                {
                    let n = self.walked_again.get(&id).copied().unwrap_or(0);
                    let (on, at) = (to.node, to.point());
                    if n < WALK_AGAIN {
                        self.walked_again.insert(id, n + 1);
                        let walk =
                            Box::new(Route::sent(self.pace((id, body), None), self.runner.tick));
                        if self.runner.send(body, walk, to, id).is_ok() {
                            continue;
                        }
                    }
                    let crowd =
                        self.beside_taken(body, on, at) || self.taken_by(body, on, at).is_some();
                    let by = if crowd {
                        self.short.insert(id);
                        HeldOff::Crowd
                    } else {
                        HeldOff::Ground
                    };
                    let mm = self.gap_of(world, t, body).unwrap_or(0);
                    self.stopped_short.insert(id, (mm, by));
                }
                // #11914: a walk to a Soul in a place, or to a thing with every place taken, that ended nearer whoever
                // is in one than two bodies keep (it sat down meanwhile) goes on to a point beside it; with none, it is
                // done as near as the others allow.
                if how.is_ok()
                    && !behind
                    && !self.thing_moved.contains_key(&id)
                    && let Some(&(t, None)) = self.walked_to.get(&id)
                    && self.in_sitters(body, t)
                {
                    let n = self.walked_again.get(&id).copied().unwrap_or(0);
                    if n < WALK_AGAIN
                        && let Ok(goal) = self.goal(world, body, t, None)
                    {
                        self.walked_again.insert(id, n + 1);
                        let walk =
                            Box::new(Route::sent(self.pace((id, body), None), self.runner.tick));
                        if self.runner.send(body, walk, goal, id).is_ok() {
                            self.short.remove(&id);
                            continue;
                        }
                    }
                    self.short.insert(id);
                    self.stopped_short.insert(
                        id,
                        (self.gap_of(world, t, body).unwrap_or(0), HeldOff::Crowd),
                    );
                }
                if behind
                    && how.is_ok()
                    && !self.thing_moved.contains_key(&id)
                    && let Some(&(t, p)) = self.walked_to.get(&id)
                {
                    let mm = p
                        .and_then(|p| self.gap_to(body, t, p))
                        .or_else(|| self.gap_of(world, t, body));
                    self.short.remove(&id);
                    self.stopped_short
                        .insert(id, (mm.unwrap_or(0), HeldOff::Wall));
                }
                self.aimed.remove(&id);
                self.walked_again.remove(&id);
                self.live.remove(&body);
                self.steps_out_refused(world, id, body, &how);
                // 0.133: its target goes however it ended; a done walk keeps how far from it it ended, for its end,
                // and ends facing it (0.135)
                if let Some((t, point)) = self.walked_to.remove(&id).filter(|_| how.is_ok()) {
                    // From the point it was sent to (a grip's place on the ground), not from the ground node it named; a walk
                    // that ended in another frame (overflowed from a floor onto the open ground) as before.
                    let gap = point
                        .and_then(|p| self.gap_to(body, t, p))
                        .or_else(|| self.gap_of(world, t, body));
                    // #11675: beside what stands at the point it was sent to, it says so, and how far from that point.
                    let by = self.by_thing.get(&id).copied().filter(|by| {
                        by.node == t
                            && !self.short.contains(&id)
                            && !self.stopped_short.contains_key(&id)
                    });
                    let gap = match by {
                        Some(by) => self.gap_to(body, by.node, by.asked),
                        None => gap,
                    };
                    if let (Some(by), Some(mm)) = (by, gap) {
                        let told = |thing: &Id| {
                            world.is_none_or(|w| w.closed.tells_of(w.tree, *thing, None))
                        };
                        let thing = by.thing.filter(told).map(|thing| (thing, None));
                        self.goal_moved.insert(id, (mm, thing));
                    }
                    if let Some(mm) = gap {
                        self.away_of.insert(id, (t, mm));
                        // A2-4: the body that has taken its point (#5619), else the other body nearest it, for its end
                        // beside how far short it stood.
                        if self.short.contains(&id)
                            && let Some(by) = point.and_then(|p| {
                                self.taken_by(body, t, p)
                                    .or_else(|| self.nearest_other(body, t, p))
                            })
                            && world.is_none_or(|w| w.closed.tells_of(w.tree, by, None))
                        {
                            self.held_off_by.insert(id, by);
                        }
                    }
                    self.face(world, body, by.and_then(|by| by.thing).unwrap_or(t));
                }
                self.by_thing.remove(&id);
                // #7253: a bare sit's walk to its place, ended: done (or as near as the crowd allows), the sit is asked
                // again from there; ended otherwise, the sit is answered with how its walk ended.
                if let Some(ask) = self.approach.get(&id).copied() {
                    self.short.remove(&id);
                    self.stopped_short.remove(&id);
                    self.goal_moved.remove(&id);
                    self.away_of.remove(&id);
                    self.held_off_by.remove(&id);
                    if how.is_ok() {
                        // Its reach is asked afresh from where the walk ended, not read from where it began.
                        self.reached.retain(|k, _| k.3 != id);
                        self.waiting.push(ask);
                        continue;
                    }
                    self.approach.remove(&id);
                }
                out.push((id, how));
            }
        }
        // A walk sent again that was then replaced, cancelled or retired keeps no count (review of #5268).
        let live: BTreeSet<Id> = self.live.values().map(|(id, _)| *id).collect();
        self.walked_again.retain(|id, _| live.contains(id));
        self.aimed.retain(|id, _| live.contains(id));
        self.beside_it.retain(|id| live.contains(id));
        self.by_thing.retain(|id, _| live.contains(id));
        out
    }

    /// The moves that ended between steps (a walk replaced by a new move, `claim-taken`), taken now, so the world
    /// writes each ending in the tick its walk stopped.
    pub fn replaced(&mut self) -> Vec<(Id, Result<(), String>)> {
        std::mem::take(&mut self.ended)
    }
}
