//! Parts that crews set down and take up, and who is placed again after.

use super::*;

impl Clock {
    /// The tick's checked takes and seatings (0.135 A2): each written as one part, guarded by the joined-part rule,
    /// through the walkers' prepared maps when it has them (`Bodies::commit_map`), so the ground walkers route on is
    /// rebuilt with it; then its intent is answered and the engine told, or refused by name, nothing written.
    pub(super) fn crews_parts(&mut self, now: Micros) {
        let mut kept = Vec::new();
        for (mut r, mut checked, times) in std::mem::take(&mut self.seated) {
            // #9568: read before anything below ends what it names.
            let of = self
                .engine
                .as_ref()
                .map_or((None, None), |e| e.check_is_for(&r));
            // #10427: a check that failed is made once more at once; failed again, or refused without one meanwhile, it
            // is the crew's answer.
            let failed = checked.as_ref().is_err_and(|e| e.name == EDIT_FAILED);
            let once = times.is_some() && self.failed_steps.checked(&r, failed, now) == 1;
            // A cancelled fit's callback belongs to that request alone. Even retry and
            // part_written would act on a replacement fit by the same crew.
            if r.step == crate::assembly::Step::ExplicitPut
                && !(r
                    .answer_intent()
                    .is_some_and(|id| self.open.contains_key(&id))
                    && self.engine.as_ref().is_some_and(|e| e.current_put(&r)))
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                continue;
            }
            // #7353: a landing judged only: its guard's verdict, against the bodies as they stand now, goes back to the
            // engine and nothing is written. Clear unless a body is in its way; stale, asked again.
            if r.step == crate::assembly::Step::Probe {
                let mut proof = None;
                let answer = match &mut checked {
                    Ok(Some(pm)) => {
                        kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                        let verdict = self.bodies.as_ref().map_or(Ok(Vec::new()), |b| {
                            let mut bodies =
                                buildsafe::judged(pm.souls.clone(), &buildsafe::moving(b));
                            bodies.retain(|w| !pm.holders.contains(&w.body));
                            let classes = b.classes();
                            let result = pm.judge(&bodies, &classes);
                            if matches!(&result, Ok(v) if v.is_empty())
                                && let Some(m) = &pm.maps
                                && pm
                                    .ground_check
                                    .is_some_and(|c| self.ground_writes.current(c).is_ok())
                            {
                                proof = Some(engine::LandingProof {
                                    basis: Arc::clone(&m.before),
                                    judged: bodies,
                                    classes,
                                    unmapped: self.ground_writes.unmapped,
                                });
                            }
                            result
                        });
                        match verdict {
                            Ok(v) if !v.is_empty() => Some(Err(v)),
                            Ok(_) => Some(Ok(())),
                            // #7584: a body that took a class the guards were not made for: asked again.
                            Err(u) => {
                                eprintln!("worldd: carry.landing-unjudged: {u}");
                                None
                            }
                        }
                    }
                    Ok(None) => Some(Ok(())),
                    Err(e) if !e.unsafe_bodies.is_empty() => Some(Err(e.unsafe_bodies.clone())),
                    // It could not be worked out: its crew keeps holding it and is told so.
                    Err(_) if failed && !once => Some(Err(Vec::new())),
                    // With no checker, nothing is judged off the clock: its own guard judges it as it lands.
                    Err(_) if self.edits.is_none() => Some(Ok(())),
                    // Not judged (its maps late, or the ground not yet read after a start): asked again.
                    Err(e) => {
                        eprintln!("worldd: carry.landing-unjudged: {}", e.reason.name);
                        None
                    }
                };
                say_checked(
                    &r,
                    of,
                    times.as_ref(),
                    match &answer {
                        Some(Ok(())) => "clear",
                        Some(Err(_)) if failed => EDIT_FAILED,
                        Some(Err(_)) => "body-in-the-way",
                        None => "unjudged",
                    },
                    now,
                );
                if let Some(e) = self.engine.as_mut() {
                    e.probe_answered(&r, answer, proof, now);
                }
                continue;
            }
            // A load going back down to where it was lifted from is prepared again on every tick, and never set down on
            // the clock: while its check is not made again it only waits.
            if failed
                && times.is_none()
                && let Some(e) = self.engine.as_mut()
                && e.goes_back_later(&r)
            {
                continue;
            }
            // #9351: a successful check or a retry can name a rest which
            // is no longer there. No effects or answer from that check.
            if r.step == crate::assembly::Step::GenericLanding
                && self.engine.as_mut().is_none_or(|e| {
                    e.landing_changed(
                        self.replica.tree(),
                        &r,
                        self.bodies
                            .as_ref()
                            .map(|b| (&b.runner.controller, &b.slots)),
                    ) || e.fit_landing_occupied(
                        self.replica.tree(),
                        &r,
                        self.bodies.as_ref().map(|b| &b.runner.controller),
                        now,
                    )
                })
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                say_checked(&r, of, times.as_ref(), "changed-or-occupied", now);
                continue;
            }
            // #7128: a lift written after the tick it was prepared for starts now.
            engine::Engine::lift_from(&mut r.effects, now);
            if let (Ok(Some(pm)), Some(b)) = (&mut checked, &self.bodies)
                && let Some(maps) = &mut pm.maps
                && let Err(e) = b.check_map(maps)
            {
                kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                checked = Err(Refusal {
                    name: e.name,
                    detail: e.detail,
                }
                .into());
            }
            if let Ok(Some(pm)) = &mut checked
                && let Some(maps) = &mut pm.maps
                && let Some(other) = self.held_up_beside(&r, maps)
            {
                kept.push(std::mem::take(&mut maps.surfaces));
                // It stands in the line until that one is done ([`Turns::pick`]).
                if let Some(q) = &self.edits {
                    q.turns.borrow_mut().beside.insert(r.activity, other);
                }
                checked = Err(Refusal {
                    name: "edit.body-stale",
                    detail: HELD_UP_BESIDE.into(),
                }
                .into());
            }
            let ground_check = checked
                .as_ref()
                .ok()
                .and_then(|pm| pm.as_ref()?.ground_check);
            if let (Some(check), Ok(Some(pm))) = (ground_check, &mut checked)
                && let Err(e) = self.ground_writes.current(check)
            {
                kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                checked = Err(e.into());
            }
            // G2's guard, judged again against the bodies as they stand now (lookups only), as a set-down's is.
            if let (Ok(Some(pm)), Some(b)) = (&mut checked, &self.bodies) {
                let mut bodies = buildsafe::judged(pm.souls.clone(), &buildsafe::moving(b));
                bodies.retain(|w| !pm.holders.contains(&w.body));
                if let Err(e) = pm.commit_verdict(&bodies, &b.classes()) {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                    checked = Err(e);
                }
            }
            // #7128: a member may leave while the checker prepares a lift; a cancelled lift is never written.
            let members = if r.step == crate::assembly::Step::Together {
                let key = r.answer_intent().unwrap_or(r.activity);
                self.together.remove(&key).unwrap_or_default()
            } else {
                vec![r.clone()]
            };
            if let Some(engine) = self.engine.as_ref()
                && let Some(reason) = members.iter().find_map(|m| engine.ready_current(m).err())
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(reason.into());
            }
            // #9477: nor is a part's take, raise or lay-down whose own act has ended since. One the world makes for
            // the bay's safety under another act (a holder's leave: the rest lay its part down) goes on whatever became
            // of that act's answer, and is not in `begins`.
            if matches!(
                r.step,
                crate::assembly::Step::Taken | crate::assembly::Step::Laid
            ) && r
                .answer_intent()
                .is_some_and(|id| self.begins.contains(&id) && !self.open.contains_key(&id))
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(Refusal {
                    name: STOPPED,
                    detail: "its act ended before it was written".into(),
                }
                .into());
            }
            // #8800: a carrier may have taken something up since the lift's check.
            if let (Some(engine), Some(b)) = (&self.engine, &self.bodies)
                && let Some(full) = members.iter().find_map(|m| {
                    engine
                        .hands_current(&b.runner.controller, self.replica.tree(), m)
                        .err()
                })
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(full.into());
            }
            // #9493: a load let down with nobody at it: anything may have come under it or to its place since.
            if r.step == crate::assembly::Step::LetDown
                && let (Some(e), Some(b)) = (&self.engine, &self.bodies)
                && let Err(changed) =
                    e.still_lets_down(self.replica.tree(), &b.runner.controller, &r, now)
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(changed.into());
            }
            // The world's own step for a build that stood still: the build may have gone on by itself since.
            if r.step == crate::assembly::Step::Forced
                && let Some(e) = &self.engine
                && let Err(changed) = e.still_forced(self.replica.tree(), &r)
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(changed.into());
            }
            // Whom it would shut in is led clear of it first.
            if r.step == crate::assembly::Step::Forced
                && let (Some(e), Some(b)) = (&mut self.engine, &mut self.bodies)
                && let Ok(Some(pm)) = &mut checked
                && let shut = pm.shuts_in(b)
                && e.shuts_some(r.activity, !shut.is_empty())
            {
                let wait = e.waits_for_shut(r.activity, now);
                let (forms, tree) = (&mut self.forms, self.replica.tree());
                let mut leave = |b: &mut Bodies, body: Id| {
                    let acts = forms.acting(body);
                    if acts {
                        forms.leave(tree, Some(b), body, None, now);
                    }
                    acts
                };
                let late = wait != crate::engine::steps::Shut::Walk;
                let led = pm.leads_out(b, &shut, late, &mut leave);
                if let Some(why) = e.led_out(r.activity, &led, (wait, pm.maps.is_some()), now) {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                    checked = Err(Refusal {
                        name: replica::edit::CUTS_OFF,
                        detail: why,
                    }
                    .into());
                }
            }
            // #8725: a body may have taken a place of what a crew lifts or takes since its check: refused by that name,
            // also where the guard above saw it, so the refusal says the way out.
            let crew: Vec<Id> = members
                .iter()
                .flat_map(|m| m.holders.iter().copied())
                .collect();
            if let Err(used) = self.still_free(&r.effects, &crew) {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(used.into());
            }
            // #8920: the hiding rule asked again of a prepared lift's or take's load: shut away in a closed container
            // while the walkers' maps were prepared, it is not lifted. It ends as a thing not in the world, in the
            // intake's words, and the prepared carry is cancelled as for any refusal here. Asked last (#8969), so no
            // later check's words (hands full, a place taken) are said of a load out of sight.
            if let Some(gone) = members.iter().find_map(|m| self.hidden_prepared(m)) {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(Refusal {
                    name: "thing-missing",
                    detail: acts::gone_words(gone),
                }
                .into());
            }
            // And whose the load of a prepared lift is: made private to somebody outside the crew meanwhile, it stays.
            if checked.is_ok()
                && let Some(r) = members.iter().find_map(|m| self.private_prepared(m))
            {
                if let Ok(Some(pm)) = &mut checked {
                    kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
                }
                checked = Err(r.into());
            }
            // The walkers' map takes the part as they see it (`town_part`), the replica the whole part.
            let town = checked
                .as_ref()
                .ok()
                .and_then(|m| m.as_ref())
                .and_then(|m| m.maps.as_ref())
                .map(|m| Arc::clone(&m.part));
            let lifts = if r.step == crate::assembly::Step::GenericLift {
                tilt::admissions(self.replica.tree(), &r.effects)
            } else {
                Vec::new()
            };
            // #9568: the ground prepared for the part, for the checker's own town to install as it does an edit's: cut
            // again there it would lack the crew's node, and that town would be built whole. Not while a load is owed
            // its map: that town may hold the load already, and the walkers' ground, which this one follows, does not.
            let mut mine = None;
            let none_owed = !self.owed.any();
            let done = checked.and_then(|pm| {
                let mut maps = pm.and_then(|pm| pm.maps);
                mine = maps
                    .as_mut()
                    .and_then(|m| m.checker.take())
                    .filter(|_| none_owed);
                let owner = (r.step == crate::assembly::Step::GenericLanding).then_some(r.activity);
                outside_lowering(self.engine.as_ref(), &self.replica, &r.effects, owner, now)?;
                let (replica, structure) = (&mut self.replica, &self.structure);
                // #5374 review: the bay's waits as this part leaves it, from the world at its commit.
                let mut effects =
                    crate::assembly::waits_at_commit(replica, structure, r.effects.clone());
                for (k, e) in effects.iter_mut().enumerate() {
                    e.envelope.sequence = replica.version() + k as u64;
                    // Preparation may predate intervening ticks; the authoritative effect happens at commit.
                    e.envelope.at = now;
                }
                // The log takes the whole part; the walkers' and the planner's maps the part they were prepared from.
                let mut real = None;
                let shown = town.clone();
                let committed = {
                    let write = || {
                        let part = sim::commit::write_guarded(replica, &effects, structure)
                            .map_err(|r| Refused {
                                op: None,
                                name: r.name,
                                detail: r.detail,
                            })?;
                        real = Some(Arc::clone(&part));
                        Ok(sim::edit::Committed {
                            part: shown.unwrap_or(part),
                            names: BTreeMap::new(),
                        })
                    };
                    match (&mut self.bodies, maps) {
                        (Some(b), Some(mut maps)) => b.commit_map(&mut maps, write),
                        _ => write(),
                    }
                };
                committed
                    .map_err(|r| Refusal {
                        name: r.name,
                        detail: r.detail,
                    })
                    .and_then(|_| {
                        real.ok_or_else(|| Refusal {
                            name: "part-unwritten",
                            detail: String::new(),
                        })
                    })
                    .map_err(crate::setdown::PartRefusal::from)
            });
            // Written without its maps: the walkers' ground follows with the next change. A landing's load is owed its map.
            if let (Ok(part), None, Some(b)) = (&done, &town, &mut self.bodies)
                && r.step != crate::assembly::Step::GenericLanding
            {
                eprintln!(
                    "worldd: carry.ground-behind: a holder of {} has no place on its ground yet: the next change cuts it",
                    replica::world_model::show(r.activity)
                );
                b.town.left_behind(part);
            }
            if done.is_ok() {
                for t in lifts {
                    self.turns.0.insert(t.crew, t);
                }
            }
            // #11574: a part whose seating would leave a body no way out is refused in words that say so.
            let done = done.map_err(|e| {
                let c = self.bodies.as_ref().map(|b| &b.runner.controller);
                match self.engine.as_mut() {
                    Some(g) => g.shut_in_said(self.replica.tree(), &r, e, (c, now)),
                    None => e,
                }
            });
            say_checked(
                &r,
                of,
                times.as_ref(),
                done.as_ref().map_or_else(|e| e.name, |_| "written"),
                now,
            );
            if r.step == crate::assembly::Step::Together {
                self.together_written(members, done, town.map(|t| (t, mine)), now);
                continue;
            }
            // A part whose walkers' maps went stale before its commit is prepared again from the world as it is then
            // (0.135 A2: a retiring holder's set-down, its body leaving; #5067: a raise's or a seating's end, bodies
            // walking meanwhile; #7584: a body of a class its guards were not made for), never refused for it: at
            // most `RETRIES` times, a raise's or a set-in's end for the
            // world's seat wait (`Engine::retry`, FOR-FABLE 15). A take is written with the maps too (#7128), so it is
            // prepared again as well.
            if done.as_ref().is_err_and(|e| prepared_again(e.name))
                && let Some(e) = self.engine.as_mut()
                && e.retry(r.clone(), now, self.replica.tree())
            {
                continue;
            }
            if let Some(id) = r.answer_intent() {
                self.begins.remove(&id);
            }
            // Another crew's occupied lowering, or what a driven thing
            // needs, can change between preparation and commit. Keep the
            // request pending while the clock checks the last step and
            // reports the hold.
            if r.step == crate::assembly::Step::GenericLanding
                && done.as_ref().is_err_and(|e| held_off(e.name))
                && let Some(e) = self.engine.as_mut()
            {
                e.resume_landing(&r);
                continue;
            }
            let written = done.is_ok();
            // #7128: a landing refused for the bodies in its way waits for them, said by the world; #7584: one still
            // stale or of an unchecked class past its retries keeps its carriers holding, prepared again from its last
            // sample; one refused for anything else is set down on the clock, as before.
            if let Err(refused) = &done
                && r.step == crate::assembly::Step::GenericLanding
                && set_down_on_the_clock(refused)
                && let Some(e) = self.engine.as_mut()
                // #9477: a landing another has replaced says nothing of that one: it is judged as any is.
                && e.ready_current(&r).is_ok()
            {
                e.landing_unmapped(r.activity);
            }
            if let Err(refused) = &done {
                let said = self.engine.as_mut().map_or_else(
                    || Ok(Vec::new()),
                    |e| e.landing_wait(&r, now, self.replica.tree(), &refused.unsafe_bodies),
                );
                match said.and_then(|effects| {
                    if effects.is_empty() {
                        Ok(())
                    } else {
                        self.commit_forms(effects)
                    }
                }) {
                    Ok(()) => {}
                    Err(error) => eprintln!("worldd: a landing's wait was not said: {error}"),
                }
            }
            // A kept leave's own safe step (its part laid down first, the fifth order) is not the leave's answer: the
            // leave is answered when it goes through. Read before the commit is told, which lets the leave run again.
            let kept = r.answer_intent().filter(|id| {
                self.engine
                    .as_ref()
                    .is_some_and(|e| e.member_leave_pending(self.replica.tree(), *id))
            });
            if let Some(e) = self.engine.as_mut() {
                e.part_committed(
                    &r,
                    written,
                    now,
                    self.replica.tree(),
                    self.bodies.as_ref().map(|b| &b.runner.controller),
                );
            }
            let open = r
                .answer_intent()
                .filter(|_| kept.is_none())
                .and_then(|id| self.open.get(&id).map(|o| (id, o.actor, o.sequence)));
            match done {
                Ok(part) => {
                    self.unsealed = true;
                    if let Some(check) = ground_check {
                        self.ground_writes.written(check, self.replica.version());
                    }
                    // A lift written without prepared maps (its holder's place left in its footprint) goes to the
                    // checker's town whole. A landing so written is owed its map, and told with it ([`owed_map`]).
                    let town = town.or_else(|| {
                        let generic = !crew_holders(&r).is_empty()
                            && r.step != crate::assembly::Step::GenericLanding;
                        generic.then(|| Arc::clone(&part))
                    });
                    if let (Some(w), Some(town)) = (&self.walkers, town) {
                        w.committed(town, self.replica.version(), mine);
                    }
                    self.receipts.index(&part.effects);
                    self.effects.extend(part.effects.iter().cloned());
                    self.keep_part(part);
                    if let Some(said) = kept.and_then(|id| {
                        let e = self.engine.as_mut()?;
                        e.kept_step_done(self.replica.tree(), id, None, now)
                    }) {
                        self.say_kept(said);
                    }
                    if let Some((id, actor, sequence)) = open {
                        self.end(id, |k| Answer::Receipt {
                            actor,
                            sequence,
                            intent: id,
                            entries: k.receipts.entries(id).to_vec(),
                            names: BTreeMap::new(),
                        });
                    }
                }
                Err(e) => {
                    if let Some(said) = kept.and_then(|id| {
                        let g = self.engine.as_mut()?;
                        g.kept_step_done(self.replica.tree(), id, Some(&e), now)
                    }) {
                        self.say_kept(said);
                    } else {
                        eprintln!("worldd: a crew's part was not written: {e}");
                    }
                    if let Some((id, actor, sequence)) = open {
                        self.end(id, |c| c.refused(actor, sequence, &e));
                    } else if let (Some(g), Some(id)) = (self.engine.as_mut(), r.answer_intent()) {
                        let bodies = self.bodies.as_ref();
                        let c = bodies.map(|b| &b.runner.controller);
                        g.member_refused(self.replica.tree(), id, &e, now, c);
                    }
                }
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    /// The places of things moved by ordinary acts follow them (#8385): each thing a part committed since the last call
    /// gave a new parent or pose (a set-down from a hand, a carried or pushed thing's landing, a form's reparent), and
    /// each thing resting on it, that has places registered has them registered again where it now rests, as a
    /// creator's move of it does ([`crate::edit_places::follow`]). The sit by kind then files it in the rooms it is now
    /// in and no longer in those it left, and its place classes are judged again off the clock, as after an edit.
    /// Asked after the tick's set-downs and crews' parts, before its forms and moves start, and again before the tick's
    /// parts are frozen, so no later tick reads a place where its thing stood before. A part that moves no thing with
    /// places costs one lookup for each node under what it moved.
    ///
    /// #8794: and a place nobody can stand at to take it is no longer offered, and is again once somebody can: those of
    /// the things moved or edited, and those by ground a commit cut again ([`crate::edit_places::judge_ground`]).
    ///
    /// #8933: a place of a thing that an intent starting this tick names is judged before the intent reads it, whatever
    /// its turn: the things the waiting forms and moves name, at every rank, and those of an order at its intake.
    pub(super) fn places_follow(&mut self) {
        let mut asked = std::mem::take(&mut self.ground_asked);
        for (id, act, ..) in &self.forming {
            asked.extend(act.candidates.iter().map(|c| c.this));
            if let Some((ranks, _)) = self.by_kind.get(id) {
                asked.extend(ranks.iter().filter_map(|r| match r {
                    Rank::Named(t, _) => Some(*t),
                    _ => None,
                }));
            }
        }
        for (_, m) in &self.moving {
            asked.extend(
                std::iter::once(&m.ask)
                    .chain(&m.fallbacks)
                    .filter_map(|a| a.target()),
            );
        }
        let from = std::mem::replace(&mut self.places_followed, self.parts.len());
        let Some(b) = self.bodies.as_mut() else {
            return;
        };
        let first = !std::mem::replace(&mut self.carried_read, true);
        if first {
            // The world's first tick, its start's own writes in the tree: what a hand or a crew held as it closed.
            crate::edit_places::withhold_carried(&mut b.slots, self.replica.tree(), b.town.ground);
        }
        let edited = std::mem::take(&mut self.places_edited);
        // #10926: which of them the world gives nobody unasked, as the world opens and wherever an edit laid places anew.
        let every: BTreeSet<Id> = match first {
            true => b.slots.every_place().map(|p| p.thing).collect(),
            false => edited.clone(),
        };
        crate::edit_places::set_by_name(&mut b.slots, self.replica.tree(), &self.boot, every);
        let mut moved = BTreeSet::new();
        for part in self.parts.iter().skip(from) {
            for e in &part.effects {
                match &e.body {
                    Body::Transfer(TransferRec::Leave { node, .. }) => {
                        moved.insert(*node);
                    }
                    Body::Changes(changes) => {
                        moved.extend(changes.iter().filter_map(|c| match &c.change {
                            Change::Reparent { node, .. } => Some(*node),
                            _ => None,
                        }));
                    }
                    _ => {}
                }
            }
        }
        // #8726: a thing that moved while its places could not follow is read again once they can.
        let follow = !moved.is_empty()
            || b.slots.any_put_down()
            || !b.slots.to_read_again(&b.runner.controller).is_empty();
        self.ground_due
            .at_tick(self.tick, crate::edit_places::GROUND_LOOKS);
        let waiting = (!self.ground_due.is_empty() && self.ground_due.left() > 0)
            || asked.iter().any(|t| self.ground_due.waits(*t));
        if !follow && !first && edited.is_empty() && !b.town.was_recut() && !waiting {
            return;
        }
        let tree = self.replica.tree();
        let mut again = BTreeSet::new();
        if follow {
            again = crate::edit_places::follow(
                &mut b.slots,
                &mut b.town,
                &b.runner.controller,
                tree,
                &self.boot,
                (&moved, &edited),
            );
        }
        let judged = again.union(&edited).copied().collect();
        again.extend(crate::edit_places::judge_ground(
            &mut b.slots,
            &mut b.town,
            &b.runner.controller,
            tree,
            &self.boot,
            &judged,
            first,
            &asked,
            &mut self.ground_due,
        ));
        if again.is_empty() {
            return;
        }
        b.refile_seats(tree, &again);
        self.places_again(again);
    }

    /// The tick's checked undos and redos (#3694): each still open is written through the history at this tick, whose
    /// rule finds the very effects checked off the clock and judges G2's guard against the bodies as they stand
    /// (lookups only); with walkers, through their prepared maps as an edit is. Else refused by name, nothing written.
    /// #7688: the world's places and the things an edit or its undo touched, handed to the edit checker's thread,
    /// which judges the place classes again on its own town ([`crate::place_classes::Served::edited`]). Never on the
    /// clock; nothing when the world serves no place classes.
    ///
    /// Counted outstanding until it is back, as every job is (#8788): a lockstep tick waits for it, so two runs read
    /// what was judged at the same tick. A free-running clock never waits.
    pub(super) fn places_again(&mut self, touched: BTreeSet<Id>) {
        let (true, Some(b), Some(q)) = (self.place_classes, &mut self.bodies, &self.edits) else {
            return;
        };
        let now: Vec<sim::slots::PlaceAt> = b.slots.every_place().cloned().collect();
        // #9046: until it is back, the acts do not refuse a thing on its listing that it may list otherwise: one of
        // `touched`, and (#12300) one near the ground this very change cut, as a boat whose shore is free again. Not one
        // elsewhere: somebody who goes on editing there never keeps it from its answer.
        let cut = b.town.take_cut_here();
        let mut sent = crate::place_classes::near_cut(&now, b.town.ground, &cut);
        sent.extend(touched.iter().copied());
        if q.send(CheckJob::PlaceClasses(Box::new((now, touched))))
            .is_ok()
        {
            self.edit_job_out();
            self.forms.places_sent(&sent);
        }
    }
}
