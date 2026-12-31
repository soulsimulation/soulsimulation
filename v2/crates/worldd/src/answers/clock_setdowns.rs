//! Set-downs the clock plans, and the maps they and the edits wait for.

use super::*;

impl Clock {
    /// The edit, undo or redo `id`, as `job`, to the line of what makes the walkers a new map (#10418), and the edit kept as
    /// it was sent until it is answered; refused at once when there is no checker.
    pub(super) fn ask_edit(
        &mut self,
        job: CheckJob,
        id: Id,
        edit: Option<(Arc<Sent>, Minter, u64)>,
        (actor, sequence): (Actor, u64),
    ) {
        if self.asks_in_turn(job, false) {
            let once = Again {
                edit,
                whole: 0,
                placed: 0,
            };
            self.asked_edits.insert(id, once);
        } else {
            self.end(id, |c| c.edit_refusal(actor, sequence, &no_checker()));
        }
    }

    /// `job` to the line of what makes the walkers a new map ([`EditQueue::in_turn`]): whether there is a checker. In a
    /// world without walkers no map is made, and it goes at once.
    pub(super) fn asks_in_turn(&mut self, job: CheckJob, again: bool) -> bool {
        let Some(q) = &self.edits else {
            return false;
        };
        let (walkers, edits) = (self.bodies.is_some(), job.edits());
        let ends = matches!(job, CheckJob::SetDown(_));
        let taken = match walkers {
            true => q.in_turn(job, again, ends),
            false => q.sent(job),
        }
        .is_ok();
        if taken && edits {
            q.waits_one_more();
        }
        if taken && !walkers {
            self.edit_job_out();
        }
        taken
    }

    /// Whether the edit or undo `id` is looked at once more, whole, since the walkers' map changed while it was (#10418):
    /// [`LOOKED_AGAIN`] times.
    pub(super) fn looks_again(&mut self, id: Id) -> bool {
        self.asked_edits.get_mut(&id).is_some_and(|a| {
            a.whole += 1;
            a.whole <= LOOKED_AGAIN
        })
    }

    /// The edit `id` as it was sent, before the others in the line.
    pub(super) fn edit_again(&mut self, id: Id) -> bool {
        let sent = self.asked_edits.get(&id).and_then(|a| a.edit.clone());
        sent.is_some_and(|(e, reserved, end)| {
            self.asks_in_turn(CheckJob::Edit(id, e, reserved, end), true)
        })
    }

    /// Whether the bodies about the edit or undo `id` are placed once more, since they walked on, came or went while it
    /// was looked at: [`PLACED_AGAIN`] times.
    pub(super) fn places_bodies_again(&mut self, id: Id) -> bool {
        self.asked_edits.get_mut(&id).is_some_and(|a| {
            a.placed += 1;
            a.placed <= PLACED_AGAIN
        })
    }

    /// Whether tick `n` writes no new map of the walkers' (#10418), though one may be back: a form's Soul waits for its
    /// way. A way is asked for on the map as it is, found off the clock, and good for that map alone: from the asking to
    /// the answer is two ticks, in which no new map may come.
    ///
    /// So whoever lost the answer to ten maps in a row ([`acts::Acts::ways_asked`]) and still asks in the tick after the
    /// tenth is answered before the next one is written, [`WAYS_FIRST`] ticks at most: a way that takes longer waits for
    /// ten more maps before one waits for it again ([`acts::Acts::ways_late`]). Nobody loses more whose way is found in
    /// that time, and new askers hold up nothing.
    pub(super) fn ways_first(&mut self, n: i64) -> bool {
        let Some((map, at)) = &self.last_map else {
            return false;
        };
        if n == at + 1 {
            self.ways_first = self.forms.ways_asked(map);
        }
        if n > at + WAYS_FIRST {
            self.forms.ways_late(&std::mem::take(&mut self.ways_first));
        }
        self.ways_first.retain(|w| self.forms.way_waits(w));
        !self.ways_first.is_empty()
    }

    /// What is back with a new map of the walkers' goes apart, in a tick that writes none; what came without one, or was
    /// refused, stays and is done.
    pub(super) fn maps_apart(&mut self) -> MapsKept {
        fn apart<T>(list: &mut Vec<T>, maps: impl Fn(&T) -> bool) -> Vec<T> {
            let (with, without) = std::mem::take(list).into_iter().partition(maps);
            *list = without;
            with
        }
        let written = |r: &crate::assembly::Ready| r.step != crate::assembly::Step::Probe;
        MapsKept {
            edited: apart(&mut self.edited, |(_, k, _)| {
                matches!(k, Ok((_, _, _, _, Some(_), ..)))
            }),
            undone: apart(&mut self.undone, |(_, k)| {
                k.as_ref().is_ok_and(|k| k.maps.is_some())
            }),
            // A change of body makes a new map too: the others go round it as wide as it is then.
            worn: apart(&mut self.worn, |(_, k)| k.is_ok()),
            set_down: apart(&mut self.set_down, |(_, k)| matches!(k, Ok((_, Some(_))))),
            held: apart(&mut self.held_back, |(_, k)| matches!(k, Ok(Some(_)))),
            several: self.several.take(),
            seated: apart(&mut self.seated, |(r, k, _)| {
                written(r) && matches!(k, Ok(Some(pm)) if pm.maps.is_some())
            }),
            owed: std::mem::take(&mut self.owed_back),
        }
    }

    /// Those come back in their places, for the next tick.
    pub(super) fn maps_kept(&mut self, kept: MapsKept) {
        fn first<T>(list: &mut Vec<T>, kept: Vec<T>) -> bool {
            let any = !kept.is_empty();
            let rest = std::mem::replace(list, kept);
            list.extend(rest);
            any
        }
        self.maps_wait = [
            first(&mut self.edited, kept.edited),
            first(&mut self.undone, kept.undone),
            first(&mut self.worn, kept.worn),
            first(&mut self.set_down, kept.set_down),
            first(&mut self.held_back, kept.held),
            kept.several.is_some(),
            first(&mut self.seated, kept.seated),
            first(&mut self.owed_back, kept.owed),
        ]
        .contains(&true);
        if kept.several.is_some() {
            self.several = kept.several;
        }
    }

    /// Whether another crew, on the ground that the take `r` changes with `maps`, raises a part, or holds one up that waits
    /// in the line to be put in its place (#10418). It goes first: the world walks a crew that raises a part, and nothing
    /// is put in its place on ground where the world walks somebody. What lies on the ground can wait; what is held up
    /// can't.
    pub(super) fn held_up_beside(
        &self,
        r: &crate::assembly::Ready,
        maps: &buildsafe::PreparedMaps,
    ) -> Option<Id> {
        let (Some(q), Some(e)) = (&self.edits, &self.engine) else {
            return None;
        };
        if r.step != crate::assembly::Step::Taken {
            return None;
        }
        let near = |b: &Id| maps.rebinds.iter().any(|t| t.before.moved.id == *b);
        let put = |w: &InLine| match &w.job {
            CheckJob::Part(job) => job.0.step.seating().then_some(job.0.activity),
            _ => None,
        };
        let turns = q.turns.borrow();
        let puts = turns.line.iter().filter_map(put);
        puts.chain(e.raises_on_their_way())
            .find(|a| *a != r.activity && e.holders(*a).iter().any(near))
    }

    /// A crew's part that stands in the line (#10418) or is with the checker's thread (#9242) is not back yet: that is none
    /// of the time after which its raise, or the world's own step for a build, is taken for lost. In a large world a check
    /// may take long, and one given up meanwhile was begun again and never written. A thread that ends hands back what it
    /// had ([`Clock::line_gone`]).
    pub(super) fn crews_wait(&mut self, now: Micros) {
        let (Some(q), Some(e)) = (&self.edits, &mut self.engine) else {
            return;
        };
        let turns = q.turns.borrow();
        let line = turns.line.iter().filter_map(|w| w.job.crew());
        for crew in line.chain(turns.crew) {
            e.raise_waits(crew);
            e.step_waits(crew, now);
        }
    }

    /// The next job that makes the walkers a new map, once the last one's is written or refused (#10418): the line's and
    /// an owed map take turns. With a set-down or a pick-up go all those that come next in the line, to share one map
    /// ([`several`]). One whose asker was answered meanwhile (its time was up) is passed over.
    pub(super) fn map_turn(&mut self) -> Option<CheckJob> {
        if self.maps_wait {
            return None;
        }
        let raising = self.engine.iter().flat_map(|e| e.raises_on_their_way());
        let raising: Vec<Id> = raising.collect();
        let mut together: Vec<CheckJob> = Vec::new();
        loop {
            let q = self.edits.as_ref()?;
            let mut turns = q.turns.borrow_mut();
            // An owed map that is back is out no more, though it waits for its tick.
            let owed = self.owed.is_out() && self.owed_back.is_empty();
            if owed || !turns.out.is_empty() || turns.last && self.owed.waits() {
                return None;
            }
            let Some(job) = turns.pick(&raising, !together.is_empty()) else {
                break;
            };
            let asker = match job.turn() {
                Some(Turn::Edit(id) | Turn::Undo(id) | Turn::SetDown(id)) => Some(id),
                _ => None,
            };
            if asker.is_none_or(|id| self.open.contains_key(&id)) {
                let shares = job.shares();
                together.push(job);
                if !shares || turns.most.is_some_and(|most| together.len() >= most) {
                    break;
                }
                continue;
            }
            drop(turns);
            match (job.edits(), asker) {
                (true, _) => q.back(),
                (_, Some(id)) => _ = self.set_down_out.remove(&id),
                _ => {}
            }
        }
        if let (Some(q), Some(true)) = (&self.edits, together.first().map(CheckJob::shares)) {
            q.turns.borrow_mut().most = None;
        }
        match together.len() {
            0 | 1 => together.pop(),
            _ => Some(CheckJob::Several(together)),
        }
    }

    /// Until when act `id` stays open although its time is up, because what it does waits for the walkers' next map
    /// (#10418): that is the world's own work and none of the act's time, which stands still meanwhile. Some acts have two
    /// ticks and no more, and in a crowd each would be told that its time was up before its turn came. In the line it is
    /// asked again as often as need be; with the checker's thread it waits as long as an act stays open from its arrival.
    /// `None` for an act that waits for no map, a creator's ([`EDIT_ANSWERED_WITHIN`]) and one past its intent's expiry.
    pub(super) fn waits_for_a_map(&self, id: Id, now: Micros) -> Option<Micros> {
        let o = self.open.get(&id)?;
        if expired(o.expiry, now) || self.asked_edits.contains_key(&id) {
            return None;
        }
        // Lifts written as one part go by the first one's act.
        let of = |r: &crate::assembly::Ready| r.answer_intent() == Some(id);
        let with = self.together.iter().find(|(_, m)| m.iter().any(of));
        let id = with.map_or(id, |(first, _)| *first);
        // Back, it is written or refused within a few ticks ([`Clock::ways_first`]).
        let back = self.held_back.iter().any(|(k, _)| *k == id)
            || self.set_down.iter().any(|(k, _)| *k == id)
            || self.is_one_of_several(id)
            || self.seated.iter().any(|(r, ..)| Turn::part(r).act() == id);
        let since = match back {
            true => None,
            false => self.edits.as_ref()?.turns.borrow().waits(id)?,
        };
        let until = since.unwrap_or(now).saturating_add(self.deadline);
        (now < until).then_some(until)
    }

    /// What an act that ran out of time is told, beside the name: why, and what next.
    pub(super) fn late_words(&self, id: Id) -> &'static str {
        let mapped = self.held.contains_key(&id) || self.set_down_out.contains_key(&id);
        if self.asked_edits.contains_key(&id) {
            LATE_EDIT
        } else if mapped || self.begins.contains(&id) {
            LATE_MAP
        } else {
            LATE_NEXT
        }
    }

    /// `job`, whose turn it is, to the checker's thread.
    pub(super) fn map_asked(&mut self, job: CheckJob, now: Micros) {
        let Some(q) = &self.edits else { return };
        let out = match &job {
            CheckJob::Several(all) => all.iter().filter_map(CheckJob::turn).collect(),
            one => one.turn().into_iter().collect(),
        };
        let lands = job.lands().cloned().unwrap_or_default();
        let crew = job.crew();
        match q.sent(job) {
            Ok(()) => {
                let mut turns = q.turns.borrow_mut();
                (turns.out, turns.since, turns.last) = (out, now, true);
                (turns.lands, turns.crew) = (lands, crew);
                drop(turns);
                self.edit_job_out();
            }
            Err(e) => self.map_unasked(e.0),
        }
    }

    /// `job` comes back unlooked at, since the checker's thread is gone: refused by name at the next tick.
    pub(super) fn map_unasked(&mut self, job: CheckJob) {
        let gone = || Refusal {
            name: EDIT_NO_CHECKER,
            detail: no_checker().detail,
        };
        match job {
            CheckJob::Edit(id, ..) => self.edited.push((id, Err(no_checker()), None)),
            CheckJob::Undo(job) => self.undone.push((job.0, Err(no_checker()))),
            CheckJob::SetDown(a) => self.set_down.push((a.id, Err(gone().into()))),
            CheckJob::Held(job) => self.held_back.push((job.0, Err(gone()))),
            CheckJob::Several(all) => all.into_iter().for_each(|job| self.map_unasked(job)),
            CheckJob::Part(job) => self.seated.push((job.0, Err(no_map().into()), None)),
            _ => {}
        }
    }

    /// Sends set-down `a` to the checker, planned again `again` times so far; answered at once when there is none. One
    /// of a thing walkers go round makes them a new map, so it goes in its turn (#10418). `behind` all that waits there
    /// goes one whose place is where one of those puts something: planned before that one it would choose the same again.
    pub(super) fn plan_set_down(
        &mut self,
        a: crate::setdown::Ask,
        (again, behind): (u32, bool),
        (actor, sequence): (Actor, u64),
    ) {
        let id = a.id;
        let round = sim::ground::walked_round(self.replica.tree(), a.thing);
        let job = CheckJob::SetDown(a.clone());
        let sent = if behind && let (Some(q), true) = (&self.edits, self.bodies.is_some()) {
            q.in_turn(job, false, false).is_ok()
        } else if round {
            self.asks_in_turn(job, again > 0)
        } else {
            let sent = self.edits.as_ref().is_some_and(|q| q.send(job).is_ok());
            if sent {
                self.edit_job_out();
            }
            sent
        };
        if sent {
            self.set_down_out.insert(id, (a, again));
        } else {
            self.end(id, |c| c.refusal(actor, sequence, EDIT_NO_CHECKER));
        }
    }

    /// The tick's checked set-downs (#3604): each still open, its thing still in the same hand and its new parent
    /// still there, is judged by G2's kept guard against the bodies as they stand now (lookups only) and written as
    /// one part under its intent, answered with one receipt; else refused by name, the thing left in the hand. One
    /// that puts down a thing walkers go round commits through the walkers' prepared maps as an edit does
    /// (`Bodies::commit_map`): the town they route on and the planner's copy take the same part, or nothing is written
    /// (`edit.map-unchecked` when no maps were prepared).
    ///
    /// One whose spot another thing came to rest on since its check is planned again on the world as it is now, before it
    /// is written ([`crate::setdown::came`], which also counts what forms and crews put there and is written after this:
    /// behind one that waits for its map);
    /// one whose maps went stale is refused before that. Of those that chose one spot in one tick the first is written, so
    /// each round there is one fewer; past [`SET_DOWN_AGAIN`] rounds it is refused by name, the thing still in the hand,
    /// and never written into another.
    ///
    /// `crews` are the crews' parts that wait for a tick that writes a new map.
    pub(super) fn set_downs(&mut self, crews: &[PartChecked], now: Micros) {
        let mut kept = Vec::new();
        let landing = match self.set_down.is_empty() {
            true => [Vec::new(), Vec::new()],
            false => self.landing(crews),
        };
        for (id, checked) in std::mem::take(&mut self.set_down) {
            let mut checked = checked;
            let asked = self.set_down_out.remove(&id);
            let mut keep = |c: &mut Result<SetDownChecked, Told>| {
                if let Ok((_, Some(maps))) = c {
                    kept.push(std::mem::take(&mut maps.surfaces));
                }
            };
            let Some(o) = self.open.get(&id) else {
                keep(&mut checked);
                continue;
            };
            let (actor, sequence, asker) = (o.actor, o.sequence, o.body);
            if expired(o.expiry, now) {
                keep(&mut checked);
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            let soul = match actor {
                Actor::Soul(s) => s,
                _ => o.body,
            };
            if let (Ok((_, Some(maps))), Some(b)) = (&mut checked, &self.bodies)
                && let Err(r) = b.check_map(maps)
            {
                keep(&mut checked);
                // #10418: somebody walked by, or the ground changed: planned again on the world as it is now.
                if prepared_again(r.name)
                    && let Some((a, again)) = &asked
                    && *again < self.set_down_again
                {
                    let (mut a, again) = (a.clone(), *again);
                    let clock = self.opened(now);
                    (a.planned, a.at, a.clock) = (self.replica.version(), now, clock);
                    self.plan_set_down(a, (again + 1, false), (actor, sequence));
                    continue;
                }
                // #8744: a stale one with its words, which say why and the next step; any other by its name, as before.
                if matches!(r.name, "edit.stale" | "edit.body-stale") {
                    self.end(id, |c| c.edit_refusal(actor, sequence, &r));
                } else {
                    let name = r.name;
                    self.end(id, |c| c.refusal(actor, sequence, name));
                }
                continue;
            }
            // #8921: the hiding rule asked again at the commit, of what its words named: a thing shut away since its
            // intake is answered as not there, as at intake, and the thing stays in the hand.
            // #8920: whatever its check answered. The checker plans on a copy that may be newer than the intake, so
            // its refusal (out of reach, no room, an overlap) can be about a thing shut away since: the body and the
            // things named are those kept at the intake, and a refusal's words about a hidden thing are never sent.
            let hidden = asked
                .as_ref()
                .map(|(a, _)| (a.body, a.named()))
                .or_else(|| checked.as_ref().ok().map(|(c, _)| (c.body, c.named)))
                .and_then(|(body, named)| {
                    self.first_hidden(self.replica.tree(), body, named.into_iter().flatten(), None)
                });
            if let Some(gone) = hidden {
                keep(&mut checked);
                let r = Refusal {
                    name: "thing-missing",
                    detail: acts::gone_words(gone),
                };
                self.end(id, |c| c.refused(actor, sequence, &r));
                continue;
            }
            // #8906: where a rider's seat is, as the check had it: by the clock, not at a tick the world owes. Read only
            // for a set-down being committed: a tick counted from past its start says so to the recorder.
            let clock = self.opened(now);
            // Whose Soul puts it down, and what it puts: what became of it is said when it is done.
            let puts = self.soul_of(actor, asker);
            let thing = checked.as_ref().ok().map(|(c, _)| c.thing);
            let again_on = checked.as_ref().ok();
            let again_on = again_on.and_then(|(c, _)| self.spot_taken(c, puts, &landing));
            if let (Some(behind), Some((mut a, again))) = (again_on, asked) {
                keep(&mut checked);
                if again < self.set_down_again {
                    (a.planned, a.at, a.clock) = (self.replica.version(), now, clock);
                    self.plan_set_down(a, (again + 1, behind), (actor, sequence));
                } else {
                    let r = Refusal {
                        name: "setdown.place-taken",
                        detail:
                            "others keep putting things down where it would go; next: ask again"
                                .into(),
                    };
                    self.end(id, |c| c.refused(actor, sequence, &r));
                }
                continue;
            }
            let done = checked.and_then(|(c, maps)| {
                let effects = self.set_down_effects((id, soul), &c, clock, now)?;
                outside_lowering(self.engine.as_ref(), &self.replica, &effects, None, now)?;
                let replica = &mut self.replica;
                let write = || {
                    applied(replica, effects)
                        .map(|p| sim::edit::Committed {
                            part: Arc::new(p),
                            names: BTreeMap::new(),
                        })
                        .map_err(|r| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        })
                };
                let done = match (&mut self.bodies, maps, c.walk) {
                    (Some(b), Some(mut maps), _) => b
                        .commit_map(&mut maps, write)
                        .map(|c| (c, Some(maps.checker.take()))),
                    // A thing walkers go round never reaches the world without its maps.
                    (Some(_), None, true) => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the set-down".into(),
                    }),
                    // With no walkers the checker's town cuts the ground for it itself.
                    (_, _, walk) => write().map(|c| (c, walk.then_some(None))),
                };
                done.map_err(|r| {
                    Told::from(Refusal {
                        name: r.name,
                        detail: r.detail,
                    })
                })
            });
            match done {
                Ok((c, made)) => {
                    self.unsealed = true;
                    // The edit checker's town takes it too, with the ground made for it, as an edit's commit (G1e).
                    if let Some(w) = &self.walkers {
                        w.moved(&c.part, self.replica.version(), made);
                    }
                    self.receipts.index(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    self.keep_part(c.part);
                    if let Some(thing) = thing {
                        self.set_down_done(id, thing);
                    }
                }
                // #8833: with the place to stand its refusal names, when it names one.
                Err(t) => self.end(id, |c| c.told(actor, sequence, asker, &t)),
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    /// Whether another thing came to rest since where the set-down `c` goes, or the place was made private to someone else
    /// than `puts` ([`crate::setdown::came`], [`crate::setdown::shut`]): then it is planned again, behind all that waits
    /// in the line when that is said, since what comes there is written after this (`landing`: [`Clock::landing`]).
    fn spot_taken(
        &self,
        c: &crate::setdown::Checked,
        puts: Id,
        [lands, waiting]: &[Vec<crate::setdown::Landing>; 2],
    ) -> Option<bool> {
        let (tree, rules) = (self.replica.tree(), self.engine.as_ref()?.hand_rules());
        let now =
            crate::setdown::came(tree, rules, c, lands) || crate::setdown::shut(tree, c, puts);
        let again = now || crate::setdown::came(tree, rules, c, waiting);
        again.then_some(!now)
    }

    /// What the set-down `c`, of act `id` by `soul`, writes as the world is now, its thing still in the same hand and G2's
    /// guard judged against the bodies as they stand; or why it is refused.
    fn set_down_effects(
        &self,
        (id, soul): (Id, Id),
        c: &crate::setdown::Checked,
        clock: Micros,
        now: Micros,
    ) -> Result<Vec<Effect>, Told> {
        let (tree, bodies) = (self.replica.tree(), self.bodies.as_ref());
        crate::setdown::still_held(tree, c)?;
        crate::setdown::still_near(tree, &self.boot, bodies, c, clock)?;
        let judged = match bodies {
            Some(b) => buildsafe::judged(c.souls.clone(), &buildsafe::moving(b)),
            None => c.souls.clone(),
        };
        crate::setdown::verdict(&c.guard.judge(&judged))?;
        let header = self.replica.header();
        let (cause, entries) = (Cause::Intent(id), c.entries.clone());
        Ok(sim::setdown::part(header, 0, now, soul, cause, entries)?.effects)
    }

    /// The same for one that shares its map ([`several`]). `None` when it is to be planned again; a refusal's words are
    /// [`Clock::set_downs`]'s, which both are given to.
    pub(super) fn set_down_writes(
        &mut self,
        id: Id,
        c: &crate::setdown::Checked,
        landing: &[Vec<crate::setdown::Landing>; 2],
        now: Micros,
    ) -> Option<Result<Vec<Effect>, Told>> {
        let over = |name| {
            let detail = String::new();
            Some(Err(Refusal { name, detail }.into()))
        };
        let Some(o) = self.open.get(&id) else {
            return over("intent.expired");
        };
        let (actor, asker) = (o.actor, o.body);
        if expired(o.expiry, now) {
            return over("intent.expired");
        }
        let named = match self.set_down_out.get(&id) {
            Some((a, _)) => (a.body, a.named()),
            None => (c.body, c.named),
        };
        let given = named.1.into_iter().flatten();
        let hidden = self.first_hidden(self.replica.tree(), named.0, given, None);
        if hidden.is_some() {
            return over("thing-missing");
        }
        let clock = self.opened(now);
        let puts = self.soul_of(actor, asker);
        if self.spot_taken(c, puts, landing).is_some() {
            return None;
        }
        let soul = match actor {
            Actor::Soul(s) => s,
            _ => asker,
        };
        Some(self.set_down_effects((id, soul), c, clock, now))
    }

    /// The set-down of `thing` for act `id` is written: its receipt, with whose the thing counts as where it lies.
    pub(super) fn set_down_done(&mut self, id: Id, thing: Id) {
        let Some(o) = self.open.get(&id) else { return };
        let (actor, sequence, asker) = (o.actor, o.sequence, o.body);
        let puts = self.soul_of(actor, asker);
        let whose = replica::who_may::counts_as(self.replica.tree(), thing, puts);
        self.end(id, |k| {
            let (intent, names) = (id, BTreeMap::new());
            let entries = k.receipts.entries(id).to_vec();
            match whose {
                Some(words) => Answer::ReceiptLeft {
                    actor,
                    sequence,
                    intent,
                    entries,
                    names,
                    left: vec![name(crate::setdown::COUNTS_AS)],
                    words,
                    stays: Vec::new(),
                    went: None,
                    next: None,
                },
                None => Answer::Receipt {
                    actor,
                    sequence,
                    intent,
                    entries,
                    names,
                },
            }
        });
    }

    /// The forms' asks for the places of things made where a body stands (#6520), each to the edit checker's thread as
    /// one job, counted outstanding until it comes back (lockstep waits for it, as for a set-down). With no checker
    /// each is refused at once (`edit.no-checker`); one that places nothing (a world without the engine's rules)
    /// refuses it `setdown-off`.
    pub(super) fn makes_out(&mut self, now: Micros) {
        let asks = self.forms.make_asks();
        // #8906: where a maker's ride has it is read by the clock, not at a tick the world owes. Only when one asks:
        // a tick counted from past its start says so to the recorder.
        let clock = match asks.is_empty() {
            true => now,
            false => self.opened(now),
        };
        for (key, pose, kinds) in asks {
            let soul = match self.open.get(&key.intent).map(|o| o.actor) {
                Some(Actor::Soul(s)) => s,
                _ => key.body,
            };
            let ask = crate::setdown::MakeAsk {
                id: key.intent,
                soul,
                body: key.body,
                pose: Some(pose),
                kinds,
                planned: self.replica.version(),
                at: now,
                clock,
            };
            let sent = self
                .edits
                .as_ref()
                .is_some_and(|tx| tx.send(CheckJob::Make(Box::new((key, ask)))).is_ok());
            if sent {
                self.edit_job_out();
            } else {
                self.forms.made(
                    key,
                    Err(Refusal {
                        name: EDIT_NO_CHECKER,
                        detail: String::new(),
                    }),
                );
            }
        }
    }

    /// The engine's takes and seatings (0.135 A2) to the edit checker's thread, each to have the walkers' maps prepared
    /// from its part as a set-down's are; a seating refused at its track's end is answered here.
    pub(super) fn parts_out(
        &mut self,
        (ready, refused): (Vec<crate::assembly::Ready>, Vec<(Id, Id, Refusal)>),
        now: Micros,
    ) {
        use crate::assembly::Step;
        for (id, _, r) in refused {
            // A kept leave's own safe step refused is not the leave's answer: the leave waits, says why once, and is
            // asked again.
            if let Some(said) = self
                .engine
                .as_mut()
                .and_then(|e| e.kept_step_done(self.replica.tree(), id, Some(&r), now))
            {
                self.say_kept(said);
                continue;
            }
            if let Some(o) = self.open.get(&id) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refused(actor, sequence, &r));
            } else if let Some(e) = self.engine.as_mut() {
                let bodies = self.bodies.as_ref();
                let c = bodies.map(|b| &b.runner.controller);
                e.member_refused(self.replica.tree(), id, &r, now, c);
            }
        }
        let mut together = Vec::new();
        for mut r in ready {
            if matches!(r.step, Step::Taken | Step::Laid)
                && let Some(id) = r.answer_intent()
                && self.open.get(&id).is_some_and(asks_a_part)
            {
                self.begins.insert(id);
            }
            // Resolve resting geometry on the exact post-part state before the checker cuts its maps. The
            // resulting facts join the canonical part as well; neither reader invents a second geometry state.
            let geometry = (|| {
                let Some(engine) = self.engine.as_ref() else {
                    return Ok(Vec::new());
                };
                let mut tree = self.replica.tree().frozen();
                let mut effects = r.effects.clone();
                for (k, effect) in effects.iter_mut().enumerate() {
                    effect.envelope.sequence = tree.next() + k as u64;
                }
                tree.apply(
                    self.replica.header(),
                    &part_of(self.replica.header(), &effects)?,
                )?;
                let at = effects.last().map_or(0, |effect| effect.envelope.at);
                engine.resting_geometry(&tree, at)
            })();
            match geometry {
                Ok(effects) => r.effects.extend(effects),
                Err(reason) => {
                    self.seated.push((r, Err(reason.into()), None));
                    continue;
                }
            }
            // #7128: a tick's lifts are prepared and written as one part, so no one of them makes the others' maps
            // stale; one that part refused is prepared alone. A lift only takes a load off the ground; a landing,
            // which puts one down, is judged alone, with only its own holders not judged.
            if r.step == Step::GenericLift && !self.alone.remove(&r.activity) {
                together.push(r);
                continue;
            }
            self.part_job(r, now);
        }
        if together.len() > 1 {
            let r = crate::assembly::Ready {
                by: together[0].by,
                activity: together[0].activity,
                step: Step::Together,
                effects: together.iter().flat_map(|r| r.effects.clone()).collect(),
                // Every body is judged for a batch: one crew's holder is a stranger to another's lift. A batch so
                // refused is prepared again member by member, each with its own holders not judged.
                holders: Vec::new(),
            };
            // By that lift's act, not its crew: one ended meanwhile may be asked again before this is back (#9477).
            let key = r.answer_intent().unwrap_or(r.activity);
            self.together.insert(key, together);
            self.part_job(r, now);
        } else if let Some(r) = together.pop() {
            self.part_job(r, now);
        }
    }

    /// A crew's part to the edit checker's thread, to have the walkers' maps prepared from it; refused by name, with
    /// nothing written, when there is no checker, or when its check has failed twice and is not made again yet (#10427):
    /// that one is refused before it takes a turn.
    fn part_job(&mut self, r: crate::assembly::Ready, now: Micros) {
        if self.failed_steps.waits(&r, now) {
            let refused = check_jobs::failed(check_jobs::of_step(r.step));
            self.seated.push((r, Err(refused.into()), None));
            return;
        }
        // A landing judged only makes no map: it waits for nobody's.
        let probe = r.step == crate::assembly::Step::Probe;
        // One prepared again goes behind the others: what it waits for (a body that walks near it) may take a while.
        let first = |e: &Engine| e.first_try(r.activity);
        let ends = r.step.ends() && self.engine.as_ref().is_some_and(first);
        let job = CheckJob::Part(Box::new((
            r,
            self.replica.version(),
            check_times::Times::asked(),
        )));
        let unsent = match &self.edits {
            Some(q) if probe || self.bodies.is_none() => q.send(job).err().map(|e| e.0),
            Some(q) => q.in_turn(job, false, ends).err().map(|e| e.0),
            None => Some(job),
        };
        match unsent {
            Some(job) => self.map_unasked(job),
            None if probe || self.bodies.is_none() => self.edit_job_out(),
            None => {}
        }
    }

    /// What a kept leave's step said on its crew ([`engine::Engine::kept_step_done`]), written.
    pub(super) fn say_kept(&mut self, said: Vec<Effect>) {
        if !said.is_empty()
            && let Err(error) = self.commit_forms(said)
        {
            eprintln!("worldd: why a leave waits was not said: {error}");
        }
    }

    /// Several crews' lifts written as one part (#7128), or refused. Written, each is told to the engine
    /// and its intent answered with its own entries. Refused, each is prepared again: alone, unless only the walkers'
    /// maps went stale, so the one that cannot be written is found and the others are written.
    pub(super) fn together_written(
        &mut self,
        members: Vec<crate::assembly::Ready>,
        done: Result<Arc<Part>, crate::setdown::PartRefusal>,
        town: Option<(Arc<Part>, Option<sim::walk::town::Rebuilt>)>,
        now: Micros,
    ) {
        match done {
            Ok(part) => {
                self.unsealed = true;
                let (town, mine) = town.unwrap_or_else(|| (Arc::clone(&part), None));
                if let Some(w) = &self.walkers {
                    w.committed(town, self.replica.version(), mine);
                }
                self.receipts.index(&part.effects);
                self.effects.extend(part.effects.iter().cloned());
                self.keep_part(part);
                for m in members {
                    if let Some(e) = self.engine.as_mut() {
                        e.part_committed(
                            &m,
                            true,
                            now,
                            self.replica.tree(),
                            self.bodies.as_ref().map(|b| &b.runner.controller),
                        );
                    }
                    let open = m
                        .answer_intent()
                        .and_then(|id| self.open.get(&id).map(|o| (id, o.actor, o.sequence)));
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
            }
            Err(refused) => {
                let stale = prepared_again(refused.name);
                for m in members {
                    if !stale {
                        self.alone.insert(m.activity);
                    }
                    if self
                        .engine
                        .as_mut()
                        .is_some_and(|e| e.retry(m.clone(), now, self.replica.tree()))
                    {
                        continue;
                    }
                    self.alone.remove(&m.activity);
                    if let Some(e) = self.engine.as_mut() {
                        e.part_written(&m, false, now, self.replica.tree());
                    }
                    let open = m
                        .answer_intent()
                        .and_then(|id| self.open.get(&id).map(|o| (id, o.actor, o.sequence)));
                    if let Some((id, actor, sequence)) = open {
                        self.end(id, |c| c.refused(actor, sequence, &refused));
                    }
                }
            }
        }
    }
}
