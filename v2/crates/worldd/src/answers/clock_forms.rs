//! Forms in the clock's tick: what they write, hold and end.

use super::*;

impl Clock {
    /// #4932: the driven things' ways go to the way thread like the lifts'.
    pub(super) fn send_drives(&mut self) {
        let asked = self
            .engine
            .as_mut()
            .map(Engine::drives_asked)
            .unwrap_or_default();
        for ask in asked {
            let intent = ask.intent;
            if self
                .ways
                .as_ref()
                .is_some_and(|tx| tx.send(engine::Search::Drive(Box::new(ask))).is_ok())
            {
                self.outstanding += 1;
                self.ways_out += 1;
                continue;
            }
            if let Some(e) = self.engine.as_mut() {
                e.drives_off();
                if let Some(id) = intent {
                    e.way_late(id);
                }
            }
            if let Some((id, o)) = intent.and_then(|id| Some((id, self.open.get(&id)?))) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refusal(actor, sequence, "way-search-off"));
            }
        }
    }

    /// Numbers and applies what the forms wrote (F2's log hook: each entry handed back as logged), then answers the
    /// intents whose runs ended. One part for the tick; when the world refuses it, each intent's entries go in a part
    /// of their own, and an act whose entries are refused is refused by that name, its run left and nothing of it
    /// written but the end of a run that started in an earlier part, which names the refusal ([`refused_ends`]).
    pub(super) fn write_forms(&mut self, now: Micros) {
        let held = std::mem::take(&mut self.forms.forms.map_effects);
        let mut effects = self.forms.out();
        let mut assembled = (Vec::new(), Vec::new());
        if let Some(e) = self.engine.as_mut() {
            effects.extend(e.out());
            assembled = e.assembled();
        }
        let counted = self.recounted(&mut effects, now);
        // #5730: a run's entries keep the time their step was due (#3991: a timer's at its own due time, even after a
        // late wake), but that can be before what this tick already wrote (a place's hand-off of the body at `now`,
        // then the form's link stamped a tick earlier). There the effect happens at its commit, as a delayed part's
        // does (`crews_parts`): never before an entry the log already holds, so its world time never runs backward.
        // ([`Clock::commit_forms`]: so is each part of its own when the acts are written one by one, and a refused
        // one's end.)
        if !effects.is_empty() && self.commit_free(counted).is_err() {
            // Whose intent an effect belongs to, or, #4932, the thing on its way whose own the world writes it for: what is
            // written of one such thing stands or falls by itself.
            type Of = (Option<Id>, Option<Id>);
            let whose = (self.engine.as_ref()).map(|e| e.each_on_its_way(&effects));
            let whose = whose.unwrap_or_else(|| vec![None; effects.len()]);
            let mut groups: Vec<(Of, Vec<Effect>)> = Vec::new();
            for (e, thing) in effects.into_iter().zip(whose) {
                let of = match e.envelope.cause {
                    Cause::Intent(id) => (Some(id), None),
                    _ => (None, thing),
                };
                match groups.iter_mut().find(|(g, _)| *g == of) {
                    Some((_, g)) => g.push(e),
                    None => groups.push((of, vec![e])),
                }
            }
            for ((of, _), group) in groups {
                // #10484: a count is worked out without what a refused act before this one would have made of it.
                let counted = (self.forms.forms).recount(self.replica.tree(), &group);
                let Err(r) = (counted.map_err(|(_, r)| r)).and_then(|c| self.commit_free(c)) else {
                    continue;
                };
                // #8867: a give refused here keeps its offer.
                if let (Some(id), Some(e)) = (of, self.engine.as_mut()) {
                    e.give_unwritten(id);
                }
                self.group_refused(of, group, &r, false, now);
            }
        }
        self.forms.forms.counts_written();
        if let Some(e) = self.engine.as_mut() {
            e.gives_written(|b| self.forms.acting(b));
        }
        // #11331: what acts begun before the start still reserve, each in a part of its own as below.
        for e in self.forms.freed(self.replica.tree(), now) {
            if let Err(r) = self.commit_forms(vec![e]) {
                eprintln!("worldd: a reservation from before the start was not freed: {r}");
            }
        }
        // #5374: the start's bay waits, each in a part of its own: a refusal takes nothing else with it.
        let waits = self
            .engine
            .as_mut()
            .map(Engine::start_waits)
            .unwrap_or_default();
        for w in waits {
            let w = crate::assembly::waits_at_commit(&self.replica, &self.structure, vec![w]);
            if !w.is_empty()
                && let Err(r) = self.commit_forms(w)
            {
                eprintln!("worldd: a bay's waits were not written: {r}");
            }
        }
        for id in std::mem::take(&mut self.engine_done) {
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            let entries = self.receipts.entries(id).to_vec();
            let not_in_it = || {
                let (Some(left), Some(e)) = (asks_to_leave(o), self.engine.as_ref()) else {
                    return false;
                };
                let tree = self.replica.tree();
                !e.still_in(tree, left, (o.body, self.soul_of(actor, o.body)))
            };
            if entries.is_empty() && not_in_it() {
                let why = Refusal {
                    name: "not-a-member",
                    detail: NOT_IN_IT.to_owned(),
                };
                self.end(id, |c| c.refused(actor, sequence, &why));
            } else if entries.is_empty() {
                self.end(id, |c| c.refusal(actor, sequence, "act.not-written"));
            } else {
                self.end(id, |_| Answer::Receipt {
                    actor,
                    sequence,
                    intent: id,
                    entries,
                    names: BTreeMap::new(),
                });
            }
        }
        // The run's start/reservation must be published before its transfer is prepared. In the line of the walkers' maps
        // (#10418) a form's entries go before a crew's part of the same tick, as they are written.
        self.hold_solids(held, now);
        self.parts_out(assembled, now);
        for (id, mut how, mut why) in
            self.forms
                .ended(self.replica.tree(), self.bodies.as_ref(), now)
        {
            self.role_parts.2.ended(id, how == "done", now);
            if self.next_listed(id, &mut why, &mut how) {
                continue;
            }
            // #8833: no step of a form names its place as a fact yet (a hand move out of reach, a swing: the
            // follow-up's); the answer is ready for the one that does.
            let stated = self.forms.stated(id);
            self.form_ended(id, how, why, None, stated, now);
        }
        // An act that waited on its body's posture step gets its run's deadline and progress answer as it starts.
        for (id, run) in self.forms.started_late() {
            self.form_started(id, run, now);
        }
        // A leave whose every exit spot is taken is taken at once, never refused (#7472, #7973): its role let go, its
        // receipt names why its step out waits, with the words of what is in the way and what follows, and its act is
        // due a tick after that wait's bound (`sim::forms::WAY_OUT_WAIT`), or by its step out once a spot clears.
        for (id, run, why, words) in self.forms.waits(self.replica.tree()) {
            if !self.open.contains_key(&id) {
                continue;
            }
            self.words_next = Some(words);
            let event = match why {
                sim::forms::WAY_WAITS | sim::forms::CABIN_WAITS => WAY_WAITS,
                _ => WAY_OUT_BLOCKED,
            };
            self.note(id, event, None, now);
            self.form_started(id, run, now);
        }
    }

    /// The forms' `effects` as they are to be written, each count they move worked out again where it was changed since
    /// ([`sim::forms::Forms::recount`]); an act its count has no room for any more is refused, and taken out of `effects`.
    fn recounted(&mut self, effects: &mut Vec<Effect>, now: Micros) -> Vec<Effect> {
        loop {
            let (id, r) = match (self.forms.forms).recount(self.replica.tree(), effects) {
                Ok(counted) => return counted,
                Err(refused) => refused,
            };
            let its = |e: &Effect| e.envelope.cause == Cause::Intent(id);
            let (group, rest) = std::mem::take(effects).into_iter().partition(its);
            *effects = rest;
            if let Some(e) = self.engine.as_mut() {
                e.give_unwritten(id);
            }
            self.group_refused(Some(id), group, &r, false, now);
        }
    }

    /// #7820: the forms' entries of each intent whose entries move a thing walkers go round
    /// ([`sim::ground::moves_solid`]: a form's take of it from the ground, its put of it) are held, and its walkers'
    /// maps prepared from them off the clock ([`CheckJob::Held`]), as a set-down's are; they are written at a later tick
    /// through those maps ([`Clock::helds`]), so the ground walkers route on is cut again with them. The form stays
    /// at its effect boundary until this commit; a leave cancels it without moving the thing.
    fn hold_solids(&mut self, groups: Vec<(Id, Vec<Effect>)>, now: Micros) {
        for (id, group) in groups {
            if !self.forms.forms.committing(id) {
                continue;
            }
            if self.held_job(id, group.clone(), false) {
                self.held.insert(
                    id,
                    Held {
                        first: group,
                        tries: 0,
                        since: now,
                    },
                );
            } else {
                self.forms.committed(
                    self.replica.tree(),
                    self.bodies.as_mut(),
                    id,
                    Err(Refusal {
                        name: EDIT_NO_CHECKER,
                        detail: "the form's map checker stopped".into(),
                    }),
                    now,
                );
            }
        }
    }

    /// One intent's held entries (#7820) to the line of what makes the walkers a new map ([`Turns`]).
    fn held_job(&mut self, id: Id, effects: Vec<Effect>, again: bool) -> bool {
        let job = CheckJob::Held(Box::new((id, effects, self.replica.version())));
        self.asks_in_turn(job, again)
    }

    /// #7820: the held entries whose walkers' maps came back, each intent's written as one part through them
    /// (`Bodies::commit_map`), as a set-down's are, then its paused form resumes. Maps gone stale while
    /// they were prepared (the map moved on, or a body walked out of its prepared triangle) are prepared again, up to
    /// [`HELD_TRIES`] times; past that, or refused, the entries are refused as a form's unwritten entries are.
    pub(super) fn helds(&mut self, now: Micros) {
        let mut kept = Vec::new();
        for (id, checked) in std::mem::take(&mut self.held_back) {
            let mut checked = checked;
            let Some(mut h) = self.held.remove(&id) else {
                if let Ok(Some(m)) = &mut checked {
                    kept.push(std::mem::take(&mut m.surfaces));
                }
                continue;
            };
            if !self.forms.forms.committing(id) {
                self.forms.unwritten(&h.first);
                if let Ok(Some(m)) = &mut checked {
                    kept.push(std::mem::take(&mut m.surfaces));
                }
                continue;
            }
            let mut effects = Vec::new();
            if checked.is_ok() {
                let still = |maps: &buildsafe::PreparedMaps| match (&maps.standing, &self.bodies) {
                    (Some(j), Some(b)) => j.still(b, &|body, by| {
                        let world = (self.replica.tree(), Some(b), &h.first[..]);
                        self.forms.opens(world, id, body, by, now)
                    }),
                    _ => Ok(()),
                };
                let standing = checked.iter().flatten().try_for_each(still);
                match standing.and_then(|()| self.held_lands(id, &h.first, now)) {
                    Ok(landing) => effects = landing,
                    Err(r) => {
                        if let Ok(Some(m)) = &mut checked {
                            kept.push(std::mem::take(&mut m.surfaces));
                        }
                        checked = Err(r);
                    }
                }
            }
            let stale = match (&mut checked, &self.bodies) {
                (Ok(Some(maps)), Some(b)) => b.check_map(maps).err().map(|r| Refusal {
                    name: r.name,
                    detail: r.detail,
                }),
                (Err(r), _) if prepared_again(r.name) => Some(r.clone()),
                _ => None,
            };
            if let Some(r) = stale {
                if let Ok(Some(m)) = &mut checked {
                    kept.push(std::mem::take(&mut m.surfaces));
                }
                // What stands of its things then (#11564), as the world is now.
                let tree = self.replica.tree();
                if let Ok((again, _)) = crate::follows::with(&self.boot, tree, &h.first) {
                    h.first = again;
                }
                if h.tries < HELD_TRIES && self.held_job(id, h.first.clone(), true) {
                    h.tries += 1;
                    self.held.insert(id, h);
                    continue;
                }
                checked = Err(r);
            }
            let first = std::mem::take(&mut h.first);
            let done = checked.and_then(|maps| {
                outside_lowering(self.engine.as_ref(), &self.replica, &first, None, now)?;
                let (replica, structure) = (&mut self.replica, &self.structure);
                for (k, e) in effects.iter_mut().enumerate() {
                    e.envelope.sequence = replica.version() + k as u64;
                }
                let write = || {
                    sim::commit::write_guarded(replica, &effects, structure)
                        .map(|part| sim::edit::Committed {
                            part,
                            names: BTreeMap::new(),
                        })
                        .map_err(|r| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        })
                };
                let done = match (&mut self.bodies, maps) {
                    (Some(b), Some(mut maps)) => b
                        .commit_map(&mut maps, write)
                        .map(|c| (c, maps.checker.take())),
                    // A thing walkers go round never moves without its maps.
                    _ => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the form's entries".into(),
                    }),
                };
                done.map_err(|r| Refusal {
                    name: r.name,
                    detail: r.detail,
                })
            });
            match done {
                Ok((c, checker)) => {
                    self.unsealed = true;
                    // The edit checker's town takes it too, as a set-down's (G1e).
                    if let Some(w) = &self.walkers {
                        w.committed(Arc::clone(&c.part), self.replica.version(), checker);
                    }
                    self.receipts.index(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    self.keep_part(Arc::clone(&c.part));
                    self.held_written(id, h.since, &c.part.effects, now);
                }
                Err(mut r) => {
                    // Who is in the way is named to one who may see it.
                    if let Some(b) = &self.bodies {
                        let bodies = buildsafe::moving(b);
                        let bodies = || bodies.iter().map(|w| w.body);
                        r = self.forms.named_to(self.replica.tree(), id, r, bodies());
                        r.detail = self.called(r.detail, bodies());
                    }
                    self.forms.unwritten(&first);
                    self.forms.committed(
                        self.replica.tree(),
                        self.bodies.as_mut(),
                        id,
                        Err(r),
                        now,
                    );
                }
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    /// What act `id`'s held entries `first` write as the world is now: held over ticks they happen at their commit, as a
    /// delayed part's do (`crews_parts`). #8725: taken by a body while the maps were prepared they are refused, not prepared
    /// again; so is one whose thing no longer has what the act needs of it. A count it moves is the one there is now
    /// (`Forms::landing`).
    fn held_lands(&mut self, id: Id, first: &[Effect], now: Micros) -> R<Vec<Effect>> {
        let mut effects = first.to_vec();
        for e in &mut effects {
            e.envelope.at = e.envelope.at.max(now);
        }
        self.still_free(first, &[])?;
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_mut());
        let lands = self.forms.landing(tree, bodies, id, &effects, now)?;
        if !crate::follows::changes_what_stands(first) {
            return Ok(lands);
        }
        // Another act or an edit may have changed the state or the size meanwhile (#11564): then the map is cut again.
        match crate::follows::with(&self.boot, self.replica.tree(), &lands)? {
            (lands, true) => Ok(lands),
            _ => Err(Refusal {
                name: "edit.stale",
                detail: "what stands of it changed since its map was cut".into(),
            }),
        }
    }

    /// The same for one that shares its map ([`several`]); `None` when nobody waits for it any more.
    pub(super) fn held_writes(&mut self, id: Id, now: Micros) -> Option<R<Vec<Effect>>> {
        let first = self.held.get(&id)?.first.clone();
        let waits = self.forms.forms.committing(id);
        waits.then(|| self.held_lands(id, &first, now))
    }

    /// Act `id`'s held entries are written, as `effects`: its form goes on. It waited `since` then.
    pub(super) fn held_written(&mut self, id: Id, since: Micros, effects: &[Effect], now: Micros) {
        for e in effects {
            self.forms.forms.logged(e);
        }
        self.forms.effect_timers(effects);
        #[cfg(any(test, debug_assertions))]
        if let (Some(hook), Some(b)) = (&self.form_committed, &self.bodies) {
            hook(b);
        }
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_mut());
        self.forms.committed(tree, bodies, id, Ok(()), now);
        // #10418: what is left of its run has the time it had before the wait. A few ticks are in its own
        // (`sim::forms::span`).
        let waited = now.saturating_sub(since);
        if waited > self.tick_us.saturating_mul(4)
            && let Some(run) = self.forms.forms.later(id, waited)
        {
            self.form_started(id, run, now);
        }
    }

    /// One intent's form entries the world refused as `r` (`of`: its intent; none for a timer's run): a timer's refusal
    /// written on its thing, the ends of runs it carried written on their own, naming the refusal, then its act
    /// refused. Unless its run has ended (`ran`, or an end among them), the body leaves it.
    fn group_refused(
        &mut self,
        of: Option<Id>,
        group: Vec<Effect>,
        r: &Refusal,
        ran: bool,
        now: Micros,
    ) {
        // #4932: what a driven thing does is written again at the next tick, and said once.
        let known = |e: &mut Engine| e.drives_unwritten(&group, r);
        if !self.engine.as_mut().is_some_and(known) {
            eprintln!("worldd: a form's entries were not written: {r}");
        }
        // A timer's run has no intent to answer (#3991): its refusal is written on its thing, by name.
        let at = group.first().map_or(now, |e| e.envelope.at);
        if let Some(e) = of.and_then(|id| self.forms.timer_unwritten(id, r, at))
            && let Err(e) = self.commit_forms(vec![e])
        {
            eprintln!("worldd: a refused timer's entry was not written: {e}");
        }
        // A run that ended with them still ends (0.133 F1b): its end, which unlinks its reservation, goes in a
        // part of its own and names the refusal, so a refused effect never leaves its thing reserved.
        let (ends, group) = refused_ends(group, r.name, self.replica.tree());
        // The intent's run ended in this tick: there is nothing of it left to leave, and the body's run now may
        // be another act's, started as this one ended (#4187).
        let ended = ran || !ends.is_empty() || group.iter().any(ends_run);
        self.forms.unwritten(&group);
        if !ends.is_empty()
            && let Err(e) = self.commit_forms(ends)
        {
            eprintln!("worldd: a refused run's end was not written: {e}");
        }
        let Some(o) = of.and_then(|id| self.open.get(&id).map(|o| (id, o))) else {
            return;
        };
        let (id, actor, sequence, body) = (o.0, o.1.actor, o.1.sequence, o.1.body);
        if !ended {
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(id),
                now,
            );
        }
        self.stop_put(id, now);
        self.end(id, |c| c.refused(actor, sequence, r));
    }

    /// #8725: whether what `effects` move is still free, asked where they are written ([`sim::slots::Slots::still_free`]):
    /// a direct sit can commit between a take's check and its write.
    pub(super) fn still_free(&self, effects: &[Effect], by: &[Id]) -> R<()> {
        self.bodies.as_ref().map_or(Ok(()), |b| {
            let (c, tree) = (&b.runner.controller, self.replica.tree());
            // #4932, #10182: what the world puts down has its riders in it: they stay where they are.
            let e = self.engine.as_ref();
            let down = |n: Id| e.is_some_and(|e| e.puts_down(n));
            let puts = |e: &Effect| match &e.body {
                Body::Transfer(TransferRec::Leave { node, .. }) => down(*node),
                Body::Changes(all) => (all.iter())
                    .any(|c| matches!(&c.change, Change::Reparent { node, .. } if down(*node))),
                _ => false,
            };
            let taken: Vec<Effect> = effects.iter().filter(|e| !puts(e)).cloned().collect();
            b.slots.still_free(c, tree, &taken, by)?;
            // #8800: nor is anything put into a hand that a crew's load has taken since.
            self.engine
                .as_ref()
                .map_or(Ok(()), |e| e.still_off_load(c, tree, effects))
        })
    }

    /// [`Clock::commit_forms`] for what is still free ([`Clock::still_free`]), never before what the tick already wrote
    /// ([`Clock::never_back`]).
    pub(super) fn commit_free(&mut self, mut effects: Vec<Effect>) -> R<()> {
        self.never_back(&mut effects);
        self.forms
            .record_membership(self.replica.tree(), &mut effects);
        self.still_free(&effects, &[])?;
        self.commit_forms(effects)
    }

    /// `effects` numbered from the replica's next sequence and applied as one part, each handed to the forms as
    /// logged; or the world's refusal, nothing written. None is before what the tick already wrote, a refused run's
    /// end too ([`Clock::never_back`]).
    pub(super) fn commit_forms(&mut self, mut effects: Vec<Effect>) -> R<()> {
        // A kept leave's answer is part of its acceptance: written in the same part that keeps it.
        engine::steps::append_member_leave_answers(&mut effects, |intent| {
            let open = self.open.get(&intent)?;
            Some(engine::steps::PendingLeaveAnswer {
                intent,
                body: open.body,
                key: open.key.clone(),
                request: Intent::read(&encode(&open.intent).ok()?).ok()?,
            })
        })?;
        self.never_back(&mut effects);
        for (k, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = self.replica.version() + k as u64;
        }
        support_facts::refresh(&self.replica, &self.structure, &mut effects)?;
        let part = sim::commit::write_guarded(&mut self.replica, &effects, &self.structure)?;
        self.unsealed = true;
        for e in &part.effects {
            self.forms.forms.logged(e);
        }
        self.receipts.index(&part.effects);
        self.effects.extend(part.effects.iter().cloned());
        self.keep_part(part);
        Ok(())
    }

    /// A form's run started (C20, #3469): its act's deadline becomes the run's own, its start plus its steps' span
    /// (`sim::forms::span`: its walk, its moves and its pauses), written as an [`ACT_DEADLINE`] entry its receipt
    /// names, and the act is answered in progress then ([`Clock::run_started`]).
    pub(super) fn form_started(&mut self, id: Id, run: sim::forms::RunId, now: Micros) {
        let Some(due) = self.forms.forms.due(run) else {
            return;
        };
        self.run_started(id, due, None, now);
    }

    /// C20's deadline entry and single progress answer also serve a planned gateway walk (C29). The progress answer
    /// goes now, with this tick's answers, so an act that starts a walk is answered accepted the tick after its commit
    /// (its place asked as it starts, #4974) rather than at its arrival deadline (W11, #4087), and the act is due at
    /// its run's own deadline from here on. One whose act ends in this tick is dropped, as its answer says more. A list
    /// that goes on to its next alternative says so again as that one's run starts (#8276), with the new deadline. A walk
    /// also says when it is expected to end (#6621: its route at its gait, [`EXPECTED`]), beside its deadline.
    pub(super) fn run_started(
        &mut self,
        id: Id,
        due: Micros,
        expected: Option<Micros>,
        now: Micros,
    ) {
        let Some(o) = self.open.get_mut(&id) else {
            return;
        };
        o.unheard = false;
        let due = due.min(o.expiry);
        let body = o.body;
        let answer = (
            id,
            o.waiters.clone(),
            o.actor,
            o.sequence,
            due.saturating_sub(now),
            expected.map(|e| e.min(due).saturating_sub(now)),
        );
        self.progress.retain(|p| p.0 != id);
        self.progress.push(answer);
        self.deadlines.close(body, id);
        self.deadlines.open(body, id, due);
        self.note_with(id, ACT_DEADLINE, None, Some(due), now);
    }

    /// #11967: a move sent to a body the world carries over a link (a stair, a ladder) gets its place once the body has
    /// landed (#4171), up to 8 s later on Eden's longest stairs. Its asker hears at once that it is taken, as a
    /// set-down's does (#9568): its deadline stays and nothing is logged; how long it takes is told when its way is known
    /// ([`Clock::run_started`]).
    pub(super) fn told_while_carried(&mut self, now: Micros) {
        let Some(b) = &self.bodies else { return };
        for (id, o) in self.open.iter_mut().filter(|(_, o)| o.unheard) {
            if b.runner.controller.carrying(o.body).is_some()
                && let Some(due) = self.deadlines.of(*id)
            {
                o.unheard = false;
                let left = due.saturating_sub(now);
                self.progress
                    .push((*id, o.waiters.clone(), o.actor, o.sequence, left, None));
            }
        }
    }

    /// That nobody drives what `body` sits in, one that goes from stop to stop only while somebody does (#10926), in words
    /// for the entry that ends the act that put it there: how the place it is driven from is taken, or who sits there and
    /// is away.
    fn nobody_drives(&self, body: Id) -> Option<String> {
        let slots = &self.bodies.as_ref()?.slots;
        let on = slots.held_by(body)?;
        let place = self.engine.as_ref()?.alone(on)?;
        let ask = match slots.holder_in(on, place) {
            Some(away) => format!(
                "{}, who sits where it is driven from, is away",
                replica::world_model::show(away)
            ),
            None => crate::edit_places::asked_by(self.replica.tree(), &self.boot, on, place)?,
        };
        Some(format!(
            "nobody drives {} now, and it stands at its stop until somebody does: {ask}",
            replica::world_model::show(on)
        ))
    }

    /// A form's run ended: an entry naming how (and for a walk that stalled, what blocked it: C21), then its intent's
    /// answer, a receipt when `done`, else a refusal with `why` as its words (what blocked the walk; a move out of
    /// reach: how far and the reach, #5019 follow-up), which only a blocked walk's entry carries too.
    /// #8122: a done one's entry says which act it was and at what thing (fields 12 and 13), or neither.
    /// #8833: `place` is the place to stand `why` names, when the step that refused named one: answered as
    /// [`Clock::told`] answers an engine act's, the fact beside the words or neither. #9480: `step` is the step `why`
    /// names last, as a fact, and `parts` those words in their parts.
    pub(super) fn form_ended(
        &mut self,
        id: Id,
        how: String,
        why: Option<String>,
        place: Option<Box<replica::effects::Place>>,
        (step, parts): sim::forms::Stated,
        now: Micros,
    ) {
        // #8122: which act it was and at what thing, when all of it is everyone's; an act not done changed nothing to
        // tell of. Asked first, so what is kept of a run nobody waits for (one the world started) goes with it.
        let told = self.forms.tellable(self.replica.tree(), id);
        let told = told.filter(|_| how == "done");
        let given = self.forms.given_seat(self.replica.tree(), id);
        let Some(o) = self.open.get(&id) else { return };
        let (actor, sequence, body) = (o.actor, o.sequence, o.body);
        let noted = match &why {
            Some(w) if how == acts::BLOCKED => format!("{how}: {w}"),
            _ => how.clone(),
        };
        // #5063: a done act whose move was made from afar says so on its end (field 8), which its receipt names.
        self.words_next = why.clone().filter(|_| how == "done");
        if how == "done" && self.words_next.is_none() {
            // #9767: the seat it was given of several equally near, when the act's own thing was named.
            let given = self.chosen.remove(&id).or(given);
            // #10926: and that nobody drives what it has got into, which stands until somebody does.
            let alone = self.nobody_drives(body);
            self.words_next = match (given, alone) {
                (Some(given), Some(alone)) => Some(format!("{given}; {alone}")),
                (given, alone) => given.or(alone),
            };
        }
        self.act_next = told;
        self.note(id, FORM_ENDED, Some(&noted), now);
        if how == "done" {
            self.end(id, |c| Answer::Receipt {
                actor,
                sequence,
                intent: id,
                entries: c.receipts.entries(id).to_vec(),
                names: BTreeMap::new(),
            });
        } else {
            self.end(id, |c| {
                let mut a = c.refusal(actor, sequence, &how);
                if let Answer::Refused {
                    detail,
                    stand,
                    next,
                    said: told,
                    ..
                } = &mut a
                {
                    let tell = place
                        .as_deref()
                        .filter(|p| c.forms.tells_stand(c.replica.tree(), p, body));
                    let words = match (&place, tell) {
                        (Some(p), None) => Some(p.bare.as_str()),
                        _ => why.as_deref(),
                    };
                    *detail = said(&how, words.unwrap_or_default());
                    *stand = tell.map(|p| p.stand);
                    *next = step;
                    in_parts(parts, words.unwrap_or_default(), detail, told);
                }
                a
            });
        }
    }

    /// #6482: each role part due on the tree ([`crate::parts::Parts::due`]) is kept running. A body that holds a role
    /// whose part's `while` holds, and stands in the role's place, is started on the part's act whenever it does
    /// nothing else: no form run, no open intent, no standing order. It is the lowest order: the Soul's own next act
    /// ends it, and it starts again once that act is done. The act is the body's own form, started through the forms'
    /// one start as the body's Soul, under an intent minted from the role link and the tick
    /// ([`crate::parts::intent_id`]), so every entry it writes names the link as its cause. A part `on_beat` starts
    /// only on a tick that crossed a beat of the world's line. A refused start is silent: nothing is answered, and it
    /// is asked again no sooner than [`crate::parts::AGAIN`]. An act the world started whose part is no longer due
    /// (its `while` turned false, its link went) is ended as a Soul's stop ends its run. A part `on` the thing (#8301) is
    /// the thing's form, started with the point the member's own place works at.
    pub(super) fn take_parts(&mut self, now: Micros) {
        let (parts, line, kept) = &mut self.role_parts;
        if parts.is_empty() {
            return;
        }
        let Some(b) = self.bodies.as_ref() else {
            return;
        };
        let tree = self.replica.tree();
        let due = parts.due(tree, b.runner.controller.ids());
        // A beat of the world's line fell in this tick: derived from the tick's own span, so a restart agrees.
        let beat = |t: Micros| line.beat_of(t).ok();
        let crossed = beat(now.saturating_sub(self.tick_us)) != beat(now);
        // A run that is no longer the one the part started (done, or ended by the Soul's own act) is forgotten once
        // its end is read (the forms name it at the latest as this tick's runs are written; until then it is kept).
        // One that ended at once, or short of its end within [`crate::parts::AGAIN`] of its start, waits as a refused
        // start does ([`crate::parts::waits`]); a short act done starts again at once. One still running whose part is
        // no longer due is stopped.
        let held: BTreeSet<(Id, Id)> = due.iter().map(|d| (d.body, d.link)).collect();
        let forms = &self.forms.forms;
        let tick_us = self.tick_us;
        let mut stop = Vec::new();
        let mut short = Vec::new();
        let ended = &mut kept.ended;
        kept.started.retain(|body, (intent, link, at)| {
            if forms.run_intent(*body) != Some(*intent) {
                let Some((done, end)) = ended.remove(intent) else {
                    return true;
                };
                if crate::parts::waits(*at, end, done, tick_us) {
                    short.push(*body);
                }
                return false;
            }
            if held.contains(&(*body, *link)) {
                return true;
            }
            stop.push((*body, *intent));
            false
        });
        kept.refused
            .extend(short.into_iter().map(|body| (body, now)));
        kept.refused
            .retain(|_, at| now.saturating_sub(*at) < crate::parts::AGAIN);
        let open = &self.open;
        let starts: Vec<_> = due
            .into_iter()
            .filter(|d| {
                d.placed
                    && (crossed || !d.on_beat)
                    && !kept.started.contains_key(&d.body)
                    && !kept.refused.contains_key(&d.body)
                    && !forms.running(d.body)
                    && b.orders.open(d.body).is_none()
                    && !open.values().any(|o| o.body == d.body)
            })
            .collect();
        for (body, intent) in stop {
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(intent),
                now,
            );
        }
        if starts.is_empty() {
            return;
        }
        let tick = u64::try_from(self.tick).unwrap_or(0);
        // One snapshot of the bodies for every start of the tick (S10), as the Souls' own form starts take.
        self.forms.hold_sight();
        for d in starts {
            // A second due part of the same body this tick (two roles held at once) waits for this one to end.
            if self.role_parts.2.started.contains_key(&d.body) {
                continue;
            }
            let Some(id) = crate::parts::intent_id(d.link, tick) else {
                continue;
            };
            let bytes = encode(&Value::Array(vec![d.link.to_value(), Value::Uint(tick)]))
                .unwrap_or_default();
            let intent = acts::intent(
                id,
                now.saturating_add(crate::parts::LASTS),
                Actor::Soul(d.soul),
                &bytes,
            );
            // #8301: the body's own form, or the thing's, with the point its place works at as the form's argument.
            let mut args = acts::Args::default();
            if let Some((arg, point)) = &d.reach {
                args.values
                    .insert(arg.clone(), skills::form_runner::Arg::Name(point.clone()));
            }
            let started = self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                d.body,
                &[(d.on, d.act.clone())],
                &args,
                intent,
                tick,
                now,
            );
            let kept = &mut self.role_parts.2;
            match started {
                Ok(_) => {
                    kept.started.insert(d.body, (id, d.link, now));
                }
                Err(_) => {
                    kept.refused.insert(d.body, now);
                }
            }
        }
        self.forms.release_sight();
    }

    /// #7911: what is held at a timed thing's place ends when its time does ([`crate::entry_ends`]). The timed things
    /// are read from the tree once, at the first tick, and kept by each tick's changes ([`Clock::note_entry_ends`]);
    /// an end over by more than [`crate::entry_ends::GRACE`] then is written without acting. Each tick only the ends
    /// due are read: each holder of a role at the thing the end is tied to is told at its own node, once, and its
    /// role's exit form is started as the body's own Soul under an intent minted from the timed thing and its role
    /// link, through the forms' one start. A start refused twice running is told at the body's node by its name; a
    /// refused start is asked again, as a run that ended with the role still held is, no sooner than
    /// [`crate::entry_ends::AGAIN`]. Once nobody holds
    /// a role there, or [`crate::entry_ends::GRACE`] after the world first acted on it, the end is written on the timed
    /// thing, and each member still holding is told why.
    pub(super) fn end_entries(&mut self, now: Micros) {
        use crate::entry_ends as ee;
        if self.entry_ends.0.is_empty() {
            return;
        }
        let tree = self.replica.tree();
        let (ends, kept) = (&self.entry_ends.0, &mut self.entry_ends.1);
        let mut out = Vec::new();
        let mut index = match kept.index.take() {
            Some(i) => i,
            None => {
                let mut index = ends.index(tree);
                for (timed, end) in index.due(now.saturating_sub(ee::GRACE)) {
                    let place = ends.place(tree, timed);
                    if place.is_some()
                        && let Some(e) = ee::ended(tree, timed, end, place, true, now)
                    {
                        out.push(e);
                    }
                    index.done(timed);
                }
                index
            }
        };
        let mut starts = Vec::new();
        for (timed, end) in index.due(now) {
            let Some(place) = ends.place(tree, timed) else {
                // Tied to nothing: it ends nothing.
                index.done(timed);
                continue;
            };
            let holders = ends.holders(tree, place);
            let first = *kept.first.entry((timed, end)).or_insert(now);
            if holders.is_empty() || now.saturating_sub(first) >= ee::GRACE {
                for h in &holders {
                    let (why, words) = kept
                        .refused
                        .get(&(timed, h.link))
                        .map_or((ee::STILL_HELD, ""), |(why, words, _)| (why, words));
                    out.extend(ee::not_released(tree, timed, h, why, words, now));
                }
                out.extend(ee::ended(tree, timed, end, Some(place), false, now));
                kept.first.remove(&(timed, end));
                kept.keep(timed, &BTreeSet::new());
                index.done(timed);
                continue;
            }
            let held: BTreeSet<Id> = holders.iter().map(|h| h.link).collect();
            kept.keep(timed, &held);
            for h in holders {
                if kept.told.insert((timed, h.link)) {
                    out.extend(ee::told(tree, timed, &h, now));
                }
                starts.push((timed, h));
            }
        }
        let open: BTreeSet<(Id, Micros)> = index.due(now).into_iter().collect();
        kept.first.retain(|k, _| open.contains(k));
        kept.index = Some(index);
        if !out.is_empty() {
            self.write_own(out, "an entry's end");
        }
        if starts.is_empty() {
            return;
        }
        let tick = u64::try_from(self.tick).unwrap_or(0);
        let mut refusals = Vec::new();
        // One exit per body at a time: a body holding two roles there leaves one, then the other, never both at once
        // (a body running an exit this clock started, or one started this tick, waits).
        let ours: BTreeSet<Id> = self
            .entry_ends
            .1
            .started
            .values()
            .map(|(i, _)| *i)
            .collect();
        let mut busy = BTreeSet::new();
        self.forms.hold_sight();
        for (timed, h) in starts {
            let key = (timed, h.link);
            let run = self.forms.forms.run_intent(h.body);
            if let Some(i) = run.filter(|i| ours.contains(i)) {
                // A run of this clock's is still going: a re-ask waits from its end, not its start.
                if let Some(s) = self.entry_ends.1.started.get_mut(&key).filter(|s| s.0 == i) {
                    s.1 = now;
                }
                continue;
            }
            if busy.contains(&h.body) {
                continue;
            }
            if let Some((intent, at)) = self.entry_ends.1.started.get(&key) {
                let running = self.forms.forms.run_intent(h.body) == Some(*intent);
                if running || now.saturating_sub(*at) < ee::AGAIN {
                    continue;
                }
            }
            let Some(id) = ee::intent_id(timed, h.link, tick) else {
                continue;
            };
            let bytes = encode(&Value::Array(vec![
                timed.to_value(),
                h.link.to_value(),
                Value::Uint(tick),
            ]))
            .unwrap_or_default();
            let intent = acts::intent(
                id,
                now.saturating_add(ee::LASTS),
                Actor::Soul(h.soul),
                &bytes,
            );
            let started = self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                h.body,
                &[(h.thing, h.form.clone())],
                &acts::Args::default(),
                intent,
                tick,
                now,
            );
            let kept = &mut self.entry_ends.1;
            kept.started.insert(key, (id, now));
            busy.insert(h.body);
            if let Err(r) = started.map_err(Told::words_only) {
                // #10487: as everybody may read it, for the note is for everybody.
                let words = self.unsaid_to_all(&r.detail).unwrap_or(r.detail);
                // Told once for each reason, at its second refusal running.
                if self.entry_ends.1.refuse(key, r.name, &words) {
                    refusals.push((timed, h, (r.name, words)));
                }
            }
        }
        self.forms.release_sight();
        let tree = self.replica.tree();
        let out: Vec<Effect> = refusals
            .iter()
            .filter_map(|(timed, h, (why, words))| {
                ee::not_released(tree, *timed, h, why, words, now)
            })
            .collect();
        if !out.is_empty() {
            self.write_own(out, "an exit's refusal at an entry's end");
        }
    }
}
