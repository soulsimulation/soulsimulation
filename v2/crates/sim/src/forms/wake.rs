//! A form that waits: what wakes it, whether it is still needed, and when it gives up.

use super::*;

impl Forms {
    /// Whether this intent still waits at its effect boundary; a leave or replacement cancels that wait.
    pub fn committing(&self, intent: Id) -> bool {
        self.by_intent
            .get(&intent)
            .is_some_and(|r| self.committing.contains_key(r))
    }

    /// The run of `intent`, if it goes on, due `by` later: it waited that long for the host's commit (#10418).
    pub fn later(&mut self, intent: Id, by: Micros) -> Option<RunId> {
        let run = *self.by_intent.get(&intent)?;
        let fr = self.runs.get_mut(&run)?;
        fr.due = fr.due.saturating_add(by);
        Some(run)
    }

    /// Resume only after the host committed all effects and their prepared maps, or end by its refusal.
    pub fn committed<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        intent: Id,
        result: Result<(), Refusal>,
        now: Micros,
    ) {
        let Some(&run) = self.by_intent.get(&intent) else {
            return;
        };
        let Some(held) = self.committing.remove(&run) else {
            return;
        };
        if let Err(r) = result {
            self.end_refused(w, run, r, now);
            return;
        }
        self.handle(w, run, held.next, now);
        for why in held.wakes {
            self.wake(w, run, why, now);
        }
    }

    pub(super) fn wake<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        why: Woke,
        now: Micros,
    ) {
        if let Some(held) = self.committing.get_mut(&run) {
            held.wakes.push(why);
            return;
        }
        // #11864: an act that ends with its body down on the ground ends on ground that is free.
        if why == Woke::Walked(Progress::Done)
            && let Some(fr) = self.runs.get(&run)
            && fr.runner.next_step().is_none()
            && let Some(down) = self.ends_down(w, fr)
        {
            let step = fr.runner.begun().len();
            match self.before_down(w, run, (step, down)) {
                free_ground::Before::Down => {}
                free_ground::Before::Refused(r) => return self.end_refused(w, run, r, now),
                free_ground::Before::Walk(walk) => {
                    if let Some(fr) = self.runs.get_mut(&run) {
                        fr.runner.walk_next(walk);
                    }
                    self.due_again(run, now);
                }
            }
        }
        let emitted = self.out.len();
        let Some(fr) = self.runs.get_mut(&run) else {
            return;
        };
        let mut staged = Staged::default();
        // The runner drives nothing: it is lent the host under no driver.
        let next = lend(
            w.tree,
            w.geometry,
            now,
            w.seed,
            w.mint,
            (fr.body, 0),
            &mut staged,
            |h| fr.runner.wake(h, why),
        );
        let (lands, body, node) = (fr.runner.take_effect(), fr.body, fr.node);
        let sets = sets_of(&fr.effects);
        let theirs = lands
            .then(|| {
                let own = [node];
                let own: &[Id] = if fr.noted.lets_go { &[] } else { &own };
                anothers(w.tree, &fr.effects, (node, body), own, fr.noted.leave)
            })
            .flatten();
        let effect = match lands {
            // #8300: checked again as the effects commit, a part turning as they land (a door's leaf, once its open's
            // swing is played): a body that came into its sweep while the move played stops it as one there at the
            // move's start does, and the thing stays as it was.
            // #9214: and what the act needs of its thing, when another has changed it since; and whose the things are
            // that it uses, its own thing's too, which may have been made private since.
            true => match self
                .lost_sight(w, run)
                .or_else(|| swing_refusal(w, body, node, &sets))
                .or_else(|| Some(self.theirs(w, body, theirs?)))
                .map(Told::from)
                .or_else(|| self.still_needed(w, run))
            {
                Some(r) => Err(r),
                None => {
                    let geometry = w.geometry;
                    let within = move |thing: Id| in_hand(geometry, body, thing);
                    // #7898: the seats the world holds, which no thing is put or made into
                    let slots = w.places.as_ref().map(|p| &*p.slots);
                    let body_place = move |thing: Id, slot: u64| {
                        slots.is_some_and(|s| s.place_in(thing, slot).is_some())
                    };
                    let used = move |c: &Controller| slots.map(|s| s.in_use(c)).unwrap_or_default();
                    self.emit(
                        w.tree,
                        w.controller,
                        w.mint,
                        &within,
                        &|out: &[Effect], going: hands::Going<'_>| w.reach.pushed(out, going),
                        &body_place,
                        &used,
                        &|_| true,
                        run,
                        now,
                    )
                    .map_err(Told::from)
                }
            },
            false => Ok(()),
        };
        // What stands of the things it changed, in the same part (#11564).
        let effect = effect.and_then(|()| match w.reach.follows(&self.out, emitted) {
            Ok(stands) => {
                self.out.extend(stands);
                Ok(())
            }
            Err(r) => {
                self.out.truncate(emitted);
                Err(r.into())
            }
        });
        for t in &staged.timers {
            self.by_timer.insert(t.id, run);
        }
        for (_, id) in &staged.cleared {
            self.by_timer.remove(id);
        }
        if !w.due.apply(&staged).is_empty() {
            return self.finish(w, run, name("timer-refused"), now);
        }
        if let Err(r) = effect {
            return self.end_refused(w, run, r, now);
        }
        if self.defer_solids && crate::ground::moves_solid(w.tree, &self.out[emitted..]) {
            let intent = self.runs[&run].intent.id;
            let effects = self.out.split_off(emitted);
            let moved = effects
                .iter()
                .flat_map(|e| match &e.body {
                    Body::Changes(changes) => changes
                        .iter()
                        .filter_map(|c| match c.change {
                            Change::Remove { node } | Change::Reparent { node, .. } => Some(node),
                            _ => None,
                        })
                        .collect::<Vec<_>>(),
                    Body::Transfer(replica::effects::TransferRec::Leave { node, .. }) => {
                        vec![*node]
                    }
                    _ => Vec::new(),
                })
                .collect();
            self.map_effects.push((intent, effects));
            self.committing.insert(
                run,
                Committing {
                    moved,
                    next,
                    wakes: Vec::new(),
                },
            );
            return;
        }
        // A run a new act waits on is left once its posture step is done (#4187).
        if !matches!(next, Next::End(_))
            && let Some(fr) = self.runs.get(&run)
            && self.waiting.contains_key(&fr.body)
            && !fr.runner.step().is_some_and(posture)
        {
            return self.finish(w, run, name("left"), now);
        }
        self.handle(w, run, next, now);
    }

    /// Whether run `run`'s body goes down as `down` where it stands, for the step it is at (#11864); else it was sent to
    /// free ground close by first, or its act is refused.
    pub(super) fn goes_down<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        down: free_ground::Down,
        now: Micros,
    ) -> bool {
        let at = self.runs.get(&run).and_then(|fr| fr.runner.at());
        let Some(step) = at.filter(|step| !self.is_down_for(run, *step)) else {
            return true;
        };
        match self.before_down(w, run, (step, down)) {
            free_ground::Before::Down => return true,
            free_ground::Before::Refused(r) => self.refused(w, run, r, now),
            free_ground::Before::Walk(walk) => {
                self.wake(w, run, Woke::First(walk), now);
                self.due_again(run, now);
            }
        }
        false
    }

    /// Run `run` was given a walk it had not when its act was due: due again by all it has ahead.
    fn due_again(&mut self, run: RunId, now: Micros) {
        if let Some(fr) = self.runs.get_mut(&run) {
            let ahead = span(fr.runner.ahead(), fr.runner.limits());
            fr.due = now.saturating_add(ahead).min(fr.intent.expiry);
            self.late.push(run);
        }
    }

    /// Why run `run`'s effects may not land now (#9214): what its act needs of its thing was decided when it was asked, or
    /// as its walk ended, and somebody has changed it since so that it no longer holds. Asked only when what the needs
    /// read differs from then, the entries written this tick counted, or when another is in a place of the thing the act
    /// needs empty and does not take itself. Never of a leave, which is always taken, nor of an
    /// act on the body itself, whose one run is its own. An act that ties its thing to another is always asked (#9211).
    pub(super) fn still_needed<G: Geometry, R: Reach>(
        &self,
        w: &World<'_, G, R>,
        run: RunId,
    ) -> Option<Told> {
        let fr = self.runs.get(&run)?;
        let (form, args) = fr.noted.asked.as_ref()?;
        let touch = fr.noted.touch.as_ref();
        // #9211: a thing the act ties this one to may be gone since, or out of the Soul's sight: always asked.
        let ties = ties(&fr.effects);
        if fr.node == fr.body || !ties && touch.is_none_or(touch::Touch::gives_up) {
            return None;
        }
        let view = amounts::View {
            tree: w.tree,
            out: &self.out,
        };
        let none = BTreeSet::new();
        let empty = touch.map_or(&none, touch::Touch::empty);
        let others = others_in(w, &view, empty, fr.node, fr.body);
        let moved = touch.map_or_else(BTreeSet::new, |t| {
            t.moved(&view, &fr.noted.seen, fr.body, w.controller)
        });
        if !ties
            && touch.is_some_and(|t| t.seen(&view, fr.node) == fr.noted.seen)
            && others.values().all(Vec::is_empty)
            && moved.is_empty()
        {
            return None;
        }
        let asked = (form.as_str(), args);
        w.reach
            .still_needed(&self.out, fr.body, fr.node, asked, &others, &moved)
            .err()
    }

    /// Whether run `run`, kept from the place it walks to by others in its way, walks on to it (#10315): they are no
    /// reason to be left out. For [`WAY_WAIT`] in all from the first time, and its act is due after it; what keeps it
    /// from its place then ends it as before. Kept from it a second time, its Soul is told so, once: it may go on
    /// waiting, or stop and take another place.
    pub(super) fn walks_on(&mut self, run: RunId, now: Micros, held: Option<HeldWay>) -> bool {
        let Some(fr) = self.runs.get_mut(&run) else {
            return false;
        };
        // One that holds its thing whole would keep everybody from it meanwhile: it ends at once.
        if fr.runner.place_walk().is_none() || self.reserved.get(&fr.node) == Some(&run) {
            return false;
        }
        let from = now.saturating_add(WALK_ON_AFTER);
        let kept = self.crowded.get(&run).map(|c| c.until);
        if kept.is_some_and(|until| now >= until) {
            return false;
        }
        let until = kept.unwrap_or_else(|| now.saturating_add(WAY_WAIT));
        // Pushed off while its sit waited for its way (#10423), that wait is over, and so is the deadline it set.
        if self.still_way.remove(&run).is_some() || kept.is_none() {
            // A last walk planned just before then has its whole time, and ends by what stops it, not by the deadline.
            fr.due = until
                .saturating_add(fr.runner.limits().walk)
                .saturating_add(span(fr.runner.ahead(), fr.runner.limits()))
                .min(fr.intent.expiry);
            self.late.push(run);
        }
        let Some(c) = self.crowded.get_mut(&run) else {
            let told = false;
            let mut wait = Crowded::new(until, from, told);
            wait.last = held;
            self.crowded.insert(run, wait);
            return true;
        };
        c.from = from;
        c.note(held);
        if !std::mem::replace(&mut c.told, true) {
            let words = format!(
                "{}: others stand in the way to your place; you walk on to it by yourself, and no new way is begun after \
                 {} s; a stop or a walk frees you at once",
                show(fr.node),
                secs_to(c.until, now)
            );
            let told = Refusal {
                name: WAY_WAITS,
                detail: words,
            };
            self.waits.push((run, told));
        }
        true
    }

    /// The walk of `body`'s run stalled (C21): one the crowd kept from its place before ends short there, as near as it
    /// came (#10315). What its act needs of the thing is asked again, then its place: in it, on its way again
    /// ([`Forms::walks_on`]), or refused by the place. Whether it was such a run; if not, [`Forms::stall`] ends it: the
    /// first walk to a place that stalls ends there and then, as every walk, since its act may name another thing to go
    /// on to (#8276).
    pub fn stalled_in_crowd<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        body: Id,
        now: Micros,
    ) -> bool {
        let Some(&run) = self.by_body.get(&body) else {
            return false;
        };
        if !self.crowded.contains_key(&run) {
            return false;
        }
        let Some(fr) = self.runs.get_mut(&run) else {
            return false;
        };
        if fr.runner.place_walk().is_none() {
            return false;
        }
        let Some(d) = fr.walk.take() else {
            return false;
        };
        fr.walked = true;
        self.ended_short.insert(run);
        Self::drop_walk(&mut self.walks, &mut self.marks, body);
        let _ = w.controller.release(body, d);
        self.wake(w, run, Woke::Walked(Progress::Done), now);
        true
    }

    /// The world refused run `run`'s step as it started it (a move out of reach, a seat taken): the run is woken by
    /// the refusal's name, and an end by that name in this wake keeps its words for the act's answer.
    pub(super) fn refused<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        r: Refusal,
        now: Micros,
    ) {
        self.woken_by(w, run, r, now, Woke::Moved);
    }

    /// Run `run` is woken by the world's refusal `r` as `woke` (a move refused, a walk whose legs are held by another
    /// run, #7192): an end by that name in this wake keeps the refusal's words for the act's answer.
    pub(super) fn woken_by<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        r: Refusal,
        now: Micros,
        woke: fn(Name) -> Woke,
    ) {
        let how = name(r.name);
        self.refusal = Some((run, how.clone(), r.detail, Stated::default()));
        self.wake(w, run, woke(how), now);
        self.refusal = None;
    }

    /// Run `run` ends by the world's refusal `r` (its effect refused, its walk's legs held by another run), its words
    /// kept for the act's answer (#7192), and its step (#9480).
    pub(super) fn end_refused<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        run: RunId,
        r: impl Into<Told>,
        now: Micros,
    ) {
        let Told {
            refusal,
            next,
            said,
            ..
        } = r.into();
        let how = name(refusal.name);
        self.refusal = Some((run, how.clone(), refusal.detail, (next, said)));
        self.finish(w, run, how, now);
        self.refusal = None;
    }
}
