//! The clock's tick, its state and its checkpoint.

use super::*;

impl Clock {
    /// The moves [`Bodies::start`] started or refused, each for its intent: a refused one ends with its refusal; a sit,
    /// lie or rise under way is answered accepted.
    pub(super) fn answer_started(&mut self, started: Vec<(Id, R<()>)>, now: Micros) {
        for (id, r) in started {
            match r {
                Ok(()) => {
                    self.note(id, MOVE_STARTED, None, now);
                    // A sit, a lie or a rise under way is answered accepted now, as a walk is once its route is read
                    // (W11): its first answer was its receipt at the move's end, about 0.93 s for a rise (#5019
                    // follow-up). It is due as a form's step of the same move is (`sim::forms::span`).
                    if let Some(b) = self.bodies.as_ref().filter(|b| b.placing(id)) {
                        let limits = acts::limits(Some(b));
                        let span = sim::forms::span(&[skills::form_runner::Step::Rise], &limits);
                        self.run_started(id, now.saturating_add(span), None, now);
                    }
                }
                Err(r) => {
                    if let Some(b) = self.bodies.as_mut() {
                        b.took(id);
                    }
                    self.settle_with(id, Err(r.name.to_owned()), Some(&r), now);
                }
            }
        }
    }

    /// Ends open move `id` as it ended: its entry, then its answer. A move whose act's deadline passed while it
    /// went ends `act.timed-out`, however it ended.
    pub(super) fn settle(&mut self, id: Id, how: Result<(), String>, now: Micros) {
        self.settle_with(id, how, None, now);
    }

    /// [`Self::settle`], a move refused as it started answered with its refusal's words (`said`: a rise from a balloon
    /// away from its stop says when it is back).
    pub(super) fn settle_with(
        &mut self,
        id: Id,
        how: Result<(), String>,
        said: Option<&Refusal>,
        now: Micros,
    ) {
        // A walk that ended as near its goal as the crowd there allows says so (A2-4); taken off first, so a move no
        // longer open leaves nothing behind.
        let short = self.bodies.as_mut().is_some_and(|b| b.short.remove(&id));
        // 0.133: how far from its target a done walk ended, mm, taken however the move ends; not of one in a closed
        // container (#8812: its end is everybody's)
        let tree = self.replica.tree();
        let away = self.bodies.as_mut().and_then(|b| b.away_public(tree, id));
        // #5254: a walk to a point that ended short of it, sent again while bodies moved, never answers as arrived.
        let stopped = self
            .bodies
            .as_mut()
            .and_then(|b| b.stopped_short.remove(&id));
        // #5254: one done at a place moved off its point (that point in a passage's clearance), within its tolerance.
        let moved = self.bodies.as_mut().and_then(|b| b.goal_moved.remove(&id));
        // #8513: a walk that followed a thing as far as it is sent on, and ended away from it.
        let thing = self.bodies.as_mut().and_then(|b| b.thing_moved.remove(&id));
        let held = self.bodies.as_mut().and_then(|b| b.held_off_by.remove(&id));
        let no_spot = self.bodies.as_mut().and_then(|b| b.no_spot.remove(&id));
        let said = said.or(no_spot.as_ref());
        let Some(o) = self.open.get(&id) else { return };
        // #9110: a walk's end is when a crew's member that walked up to its part takes its hold there.
        if self.walks.contains_key(&id) {
            let body = o.body;
            if let Some(e) = self.engine.as_mut() {
                e.walk_ended(body);
            }
        }
        let Some(o) = self.open.get(&id) else { return };
        let stopped_refusal;
        // A walk held off its goal by a crowd standing at it ends done as near as the crowd allows (A2-4, after being
        // sent again while the crowd might move); one with no way nearer is a named stop.
        let (how, said) = match (how, stopped) {
            (Ok(()), Some((mm, by @ (HeldOff::Ground | HeldOff::Wall)))) => {
                stopped_refusal = Refusal {
                    name: "walk.stopped-short",
                    detail: stopped_short_detail(mm, by, thing),
                };
                (Err("walk.stopped-short".to_owned()), Some(&stopped_refusal))
            }
            (how, _) => (how, said),
        };
        let (actor, sequence) = (o.actor, o.sequence);
        match how {
            Ok(()) => {
                let done = if let Some((_, why)) = moved {
                    self.passage_next = why;
                    GOAL_MOVED
                } else if short {
                    self.held_next = held;
                    DONE_SHORT
                } else {
                    "done"
                };
                // 0.133: how far from its target the walk ended, mm, as field 7 of its end (a fact, never a label)
                self.note_away(id, MOVE_ENDED, Some(done), away, now);
                self.end(id, |c| Answer::Receipt {
                    actor,
                    sequence,
                    intent: id,
                    entries: c.receipts.entries(id).to_vec(),
                    names: BTreeMap::new(),
                });
            }
            Err(reason) => {
                self.note(id, MOVE_ENDED, Some(&reason), now);
                match said.filter(|r| r.name == reason) {
                    Some(r) => self.end(id, |c| c.refused(actor, sequence, r)),
                    None => self.end(id, |c| c.refusal(actor, sequence, &reason)),
                }
            }
        }
    }

    /// The zone's state hash now ([`state_hash`]): the tree's nodes changed since the last are hashed again.
    pub(super) fn state(&mut self) -> [u8; 32] {
        let poses = self.bodies.as_ref().map(Bodies::poses).unwrap_or_default();
        self.state_of(&poses)
    }

    /// [`Clock::state`] with the bodies' poses already read (the tick's record reads them once, with what moved).
    fn state_of(&mut self, poses: &[(Id, Pose)]) -> [u8; 32] {
        let tree = self
            .replica
            .tree_for_seal()
            .state_hashes()
            .unwrap_or_default();
        state_hash_kept(&tree, poses, &mut self.pose_rows)
    }

    /// The fields every part has: the effects, answers and moved bodies' rows waiting for it, its tick, and with `poses`
    /// the [`STATE`].
    fn part_fields(
        &mut self,
        moved: Vec<Value>,
        poses: Option<&[(Id, Pose)]>,
    ) -> BTreeMap<u64, Value> {
        let effects = self.effects.drain(..).map(|e| e.to_value()).collect();
        let mut fields = BTreeMap::from([
            (1, Value::Bytes(self.replica.header().hash().to_bytes())),
            (2, Value::Array(effects)),
            (ANSWERED, Value::Array(std::mem::take(&mut self.rows))),
            (BODIES, Value::Array(moved)),
            (TICK, Value::Uint(u64::try_from(self.tick).unwrap_or(0))),
        ]);
        self.unstated = poses.is_none();
        if let Some(poses) = poses {
            fields.insert(STATE, Value::Bytes(self.state_of(poses).to_vec()));
            self.stated = Some(self.tick);
        }
        fields
    }

    /// #11928: the world stops: when its last part holds no [`STATE`], one more that does. `done` hears of it once it is
    /// on the disk.
    pub(super) fn stopping(&mut self, done: Option<Sender<Ran>>) {
        self.state_every = 1;
        let record = self.unstated.then(|| {
            let poses = self.bodies.as_ref().map(Bodies::poses).unwrap_or_default();
            let fields = self.part_fields(Vec::new(), Some(&poses));
            encode(&Value::Map(fields)).unwrap_or_default()
        });
        self.records += u64::from(record.is_some());
        let ran = done.map(|d| (d, self.ran()));
        let size = record.as_ref().map_or(0, |r| r.len() as u64);
        if let Some(m) = &self.measures {
            m.log_waiting.handed(size);
        }
        let _ = self.answers.send(Tick {
            size,
            record,
            inputs: None,
            placed: None,
            replies: Vec::new(),
            started: None,
            handed: None,
            bare: Vec::new(),
            parts: Vec::new(),
            words: 0,
            ran,
            to: None,
        });
    }

    /// A job the edit checker's thread took: outstanding until it is back ([`Clock::edit_job_back`]), or until the
    /// thread ends ([`Event::EditsGone`]).
    pub(super) fn edit_job_out(&mut self) {
        self.outstanding += 1;
        self.edits_out += 1;
    }

    /// A job back from the edit checker's thread.
    pub(super) fn edit_job_back(&mut self) {
        self.outstanding = self.outstanding.saturating_sub(1);
        self.edits_out = self.edits_out.saturating_sub(1);
    }

    /// The job of the line that was with the checker's thread is back ([`EditQueue::turn_over`]).
    pub(super) fn turn_over(&self, turn: Turn) {
        if let Some(q) = &self.edits {
            q.turn_over(turn);
        }
    }

    /// The checker's thread ended: whoever waits in the line for it is refused by name (#10418).
    pub(super) fn line_gone(&mut self) {
        let line = self
            .edits
            .as_ref()
            .map(|q| std::mem::take(&mut q.turns.borrow_mut().line));
        for w in line.into_iter().flatten() {
            self.map_unasked(w.job);
        }
    }

    /// A check came back (O4: its stamp and queues); kept for the next tick.
    pub(super) fn checks_back(&mut self, act: Act, checks: Checks) {
        self.outstanding = self.outstanding.saturating_sub(1);
        if let Some(m) = &self.measures {
            let open = Id::new(self.lineage, act.id).and_then(|id| self.open.get_mut(&id));
            m.checked(act.id, open.map(|o| &mut o.stamps));
        }
        self.checked.push((act, checks));
    }

    /// One tick, `n`, at world time `now` (its start), in the trunk's order (the module's list). With measures on,
    /// each phase is timed on the machine's steady clock ([`measures::PHASES`]; O4, K18c).
    /// Lockstep, between ticks: when the edit checker asked for the bodies and the last snapshot point passed unasked,
    /// they are built now as that tick left them, labelled with it (S10). Nothing moves a body between ticks.
    pub(super) fn offer_asked(&mut self) {
        if let (Some(c), Some(b)) = (&self.edits, &self.bodies)
            && c.walkers.asked()
        {
            let was = c
                .walkers
                .offer_map(b, self.replica.version(), c.offered.get());
            c.done_with(was);
        }
    }

    /// #8822: lockstep, once this tick's copy is published (6) and out (waited for here, as the next tick would wait
    /// for it anyway): its re-checks sent, each pinned to that copy, and the jobs it gave the edit checker sent
    /// ([`EditQueue::held`]), so that each of their waits for "this version or later" meets that copy only. The next
    /// tick runs once all of them are back, so no later copy is out meanwhile. On the live clock, nothing here.
    fn sent_at_end(&mut self) {
        if !self.lockstep {
            return;
        }
        let version = self.replica.version();
        let copy = self.publisher.wait_for(version, PUBLISHED_WAIT);
        for mut act in std::mem::take(&mut self.rechecks) {
            act.recheck = Some(version);
            act.pinned = Some(checkers::Pinned(Arc::clone(&copy)));
            if self.acts.send(act).is_ok() {
                self.outstanding += 1;
            }
        }
        drop(copy);
        self.send_held();
    }

    /// #8822: lockstep, the edit checker's held jobs sent ([`EditQueue::held`]): at a tick's end once its copy is out,
    /// and between ticks, where no copy is published (a job given there, by an event the loop takes as it waits). A
    /// job the checker's thread can no longer take is not coming back: counted back now (it was counted out as it was
    /// held), so the loop does not wait on it.
    pub(super) fn send_held(&mut self) {
        let lost = self.edits.as_ref().map_or(0, EditQueue::send_held);
        for _ in 0..lost {
            self.edit_job_back();
        }
    }

    /// Where the open time of an act taken in the tick that starts at `now` is counted from (#8614): the newest tick
    /// due by the clock, when this one runs late. A clock behind (a slow start, a held clock thread) runs its owed
    /// ticks back to back, each at its own past start: counted from there, the act's deadline was already behind the
    /// machine's clock, the catch-up passed it in milliseconds, and an act that waits on a check off the clock (a
    /// creator's edit) ended `act.timed-out` before its check could come back. On time it is `now`.
    ///
    /// The clock's reading is an input from outside, so a tick that counts from past its own start says so to the
    /// recorder, once ([`Input::Late`]); a replay in lockstep is given it back ([`Config::late`]) and counts from
    /// the same world time, so the act ends at the same tick.
    pub(super) fn opened(&mut self, now: Micros) -> Micros {
        let from = self.newest_due.map_or(now, |due| due.max(now));
        if from > now && !self.late_said {
            self.late_said = true;
            self.inputs.push(Input::Late {
                due: u64::try_from(from).unwrap_or(0),
            });
        }
        from
    }

    pub(super) fn tick(&mut self, n: i64, now: Micros) {
        let on = self.measures.is_some();
        let mark = || on.then(measures::steady_us);
        let mut at = [None; measures::NPHASES + 1];
        at[0] = mark();
        // K5: a checkpoint once enough log has been written since the last, sealed between ticks, here before the
        // tick, and handed to its writer once every record it holds is on the disk (K18c, #5739): it never holds a
        // change the log lacks, and the clock never waits for the log's sync.
        self.checkpoint();
        at[1] = mark();
        self.tick = n;
        // #8614: a replay's tick that ran late live counts its acts' open time from where the live run did.
        self.late_said = false;
        if let Some(e) = self.engine.as_mut() {
            e.work.tick();
            if let Some(left) = self.left_at.as_mut() {
                let n = u64::try_from(n).unwrap_or(0);
                e.replay_left(left.remove(&n).unwrap_or_default());
            }
        }
        if let Some(due) = self.late_at.remove(&n) {
            self.newest_due = Some(due);
        }
        // #9016: where a moving seat or thing stands, for a rise, a board or a leave, is judged by the clock, not at
        // this tick's start when the world runs behind it (`Slots::judged`); read past it, it is this tick's `Late`.
        if let Some(b) = self.bodies.as_mut() {
            b.slots.set_clock(self.newest_due);
            let _ = b.slots.counted_late();
        }
        // A restart finishes prior acceptance, never replays its action or infers physical success (#5911).
        // This follows checkpoint capture and precedes arrivals; replies use the normal tick sync.
        for context in std::mem::take(&mut self.interrupted_setdowns) {
            let answer = self.refused(context.actor, context.sequence, &Refusal {
                name: "act.interrupted",
                detail: "The command was interrupted; physical recovery may continue. Inspect the current world before asking for a new action.".into(),
            });
            self.answered(
                context.key,
                context.sequence,
                Some(context.id),
                None,
                &answer,
                (Vec::new(), Stamps::default()),
            );
        }
        if let Some(r) = self.edits.as_ref().and_then(|c| c.running.as_ref()) {
            r.set(u64::try_from(n).unwrap_or(0));
        }
        // 0. This tick's births (C3) and the intents that waited for them; then what arrived since the last tick, and
        // what a script set for this one, is taken now. The words on the disk as the tick starts are what the
        // directory's notices read by (#4134): in lockstep that is every word queued before it.
        let words_durable = self.text.marks().1;
        // Ended intents' receipt entries go ten minutes after they end (A1-4): nothing reads them once answered.
        let open = &self.open;
        self.receipts.trim(now, |id| open.contains_key(&id));
        self.births(now);
        self.leaves_again(now);
        self.notices(now, words_durable);
        self.tell_states();
        for (bytes, reply, stamps) in std::mem::take(&mut self.pending) {
            self.arrival(&bytes, reply, stamps, now);
        }
        if let Some(due) = self.scheduled.remove(&n) {
            for (bytes, reply) in due {
                self.arrival(&bytes, reply, Stamps::default(), now);
            }
        }
        if let Some(words) = self.scheduled_inputs.remove(&n) {
            self.presence.extend(words);
        }
        self.take_presence(now);
        self.take_withdrawn(now);
        at[2] = mark();
        // #8311: an act a restart found open and that was not sent again before its expiry is never taken again.
        if !self.reopened.is_empty() {
            self.reopened.retain(|_, r| !expired(r.expiry, now));
        }
        if let Some(e) = &self.engine {
            let expired_leaves: Vec<_> = e
                .pending_departures()
                .filter_map(|id| {
                    let o = self.open.get(&id)?;
                    expired(o.expiry, now).then(|| {
                        let why = e.departure_expired(self.replica.tree(), id);
                        (id, o.actor, o.sequence, why)
                    })
                })
                .collect();
            for (id, actor, sequence, why) in expired_leaves {
                self.end(id, |c| match &why {
                    Some(r) => c.refused(actor, sequence, r),
                    None => c.refusal(actor, sequence, "intent.expired"),
                });
            }
        }
        // #11434: a steer whose way is still searched is answered while it waits, with what is known by then.
        if let Some(e) = self.engine.as_ref() {
            let by = now.saturating_add(engine::driven::SAYS);
            e.steers_say(now, |id| self.deadlines.of(id).is_some_and(|due| due <= by));
        }
        // 1. Due timers: acts whose deadline passed. A walk going for one stops in this tick and its end is written
        // by the deadline's name; a sit, a lie or a rise runs to its end, and the act ends with it, as it ended: a body
        // that is seated is never told its act ran out of time. What was only being prepared off the clock is dropped
        // (#9477).
        while let Some(id) = self.deadlines.due(now) {
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence, body) = (o.actor, o.sequence, o.body);
            // A leave kept waiting for its safe moment (the fifth order) is answered when it goes through, never by
            // the act's deadline. Its deadline is dropped here, not set again: every held act runs again when what it
            // waits for ends (`Engine::unhold`) or each tick (`Engine::reruns`), and is answered then.
            if self
                .engine
                .as_ref()
                .is_some_and(|e| e.member_leave_pending(self.replica.tree(), id))
            {
                continue;
            }
            // A lift still waiting for its way (0.135 R2) is refused by name; the way, when it comes, is dropped. So is a
            // steer (#4932), which names a next step.
            let steer = self.engine.as_ref().is_some_and(|e| e.steer_waits(id));
            if self.engine.as_mut().is_some_and(|e| e.way_late(id)) {
                self.end(id, |c| match steer {
                    true => c.refused(actor, sequence, &engine::driven::late()),
                    false => c.refusal(actor, sequence, "carry-way-late"),
                });
                continue;
            }
            // #9477: an act's answer and what the world does are one decision. One done in the tick before is answered
            // so in this one. A crew's load already on its way down comes down, so its set-down is answered as done when
            // it rests, never as ended before; held up on its way for [`DOWN_LATE`], it is handed to the world.
            if self.engine_done.contains(&id) {
                continue;
            }
            if self.engine.as_ref().is_some_and(|e| e.coming_down(id)) {
                let until = self.down_late.get(&id).copied();
                if until.is_none_or(|t| now < t) {
                    let until = until.unwrap_or(now.saturating_add(DOWN_LATE));
                    self.down_late.insert(id, until);
                    self.deadlines.open(body, id, until);
                    continue;
                }
                if let Some(e) = self.engine.as_mut() {
                    e.world_sets_down(id);
                }
                let why = Refusal {
                    name: "carry-setting-down",
                    detail: DOWN_LATE_NEXT.to_owned(),
                };
                self.end(id, |c| c.refused(actor, sequence, &why));
                continue;
            }
            // #9477: a form that has sat its body down is no more told it ran out of time than a bare sit is, nor one
            // that is standing it up as its last step. With only the rest of that move to come its run ends with it,
            // within the step's own deadline, and is answered so; with more to do from a seat it took it is left here,
            // and answered as a stop there is: the body is still seated.
            let seated = self.forms.forms.posture(self.replica.tree(), id);
            if seated == Some(true) {
                continue;
            }
            // #10418: nor is one told so that waits for the walkers' next map. Read before what it waits with is let go.
            if let Some(until) = self.waits_for_a_map(id, now) {
                self.run_started(id, until, None, now);
                continue;
            }
            let late = self.late_words(id);
            // #9344: who stands on its walk's line, read before the walk is let go.
            let by = self
                .bodies
                .as_ref()
                .and_then(|b| b.way_closed(self.replica.tree(), body));
            let held = (self.bodies.as_ref()).and_then(|b| b.sit_held_by(self.replica.tree(), id));
            let cut = self.bodies.as_mut().and_then(|b| b.time_out(id));
            // A form's run whose act timed out is left: it ends at its next stable moment (F3). An act still waiting
            // on its body's run (#4187) is left alone, and never starts.
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(id),
                now,
            );
            match cut {
                Some(Cut::Stopped) => {
                    self.note(id, MOVE_ENDED, Some(TIMED_OUT), now);
                    let why = Refusal {
                        name: TIMED_OUT,
                        detail: by.map_or_else(
                            || TIMED_OUT_NEXT.to_owned(),
                            |by| format!("its walk had not arrived by the act's deadline: {by}"),
                        ),
                    };
                    self.end(id, |c| c.refused(actor, sequence, &why));
                    continue;
                }
                Some(Cut::Finishing) => continue,
                None => {}
            }
            self.stop_put(id, now);
            let detail = match self.engine.as_mut().is_some_and(|e| e.put_late(id)) {
                true => STILL_LOOKING.to_owned(),
                false if seated.is_some() => LATE_IN_PLACE.to_owned(),
                false => held.unwrap_or_else(|| late.to_owned()),
            };
            let why = Refusal {
                name: match seated {
                    Some(_) => acts::STILL_SEATED,
                    None => TIMED_OUT,
                },
                detail,
            };
            self.end(id, |c| c.refused(actor, sequence, &why));
        }
        // 1. The clock's mapping, when this start applies one (E7b, #3516); then the world node's sky: its timers due
        // in this tick, each at its due time (E6, #3369).
        self.put_clock(now);
        self.fire_sky(now);
        // 1. The kinds the release added since the world's header, defined at this start's first tick (#4954).
        self.put_kinds(now);
        // 1. The world's own paces, on its root, when this start's differ (#8641).
        self.put_paces(now);
        // 1. The world's own rule for its weather, on its root, when this start's differs (#10895).
        self.put_addon(now);
        // 1. What the default body is made of, on the world's root, when this start's differs (#5068).
        self.put_family(now);
        // 1. Where the host puts new Souls, on the world's root, when this start's differs (#6723).
        self.put_point(now);
        // 1. That its tiles are in blocks from here on, in a world its operator has turned (#10197).
        self.put_blocks(now);
        // 1. Loose things' ends due in this tick, each at its due time (F10b, #3476).
        self.fire_loose(now);
        // 1. Who holds a seat with links of its own, read back at a start's first tick, before a body leaves one (#9535).
        if let Some(b) = &self.bodies {
            self.forms.read_ties(self.replica.tree(), b);
        }
        at[3] = mark();
        // 1-3. The bodies' own timers, skills through the host, the controller; then their motion on their nodes.
        self.step_bodies(now);
        self.write_motion(now);
        at[4] = mark();
        // 4. Committed acts: the checks back since the last tick, then the moves taken. In the order the acts were
        // taken (their ids), not the order the checker threads finished them in, which no two runs share (#8788).
        let mut back = std::mem::take(&mut self.checked);
        back.sort_by_key(|(act, _)| act.id);
        for (mut act, checks) in back {
            let Some(id) = Id::new(self.lineage, act.id) else {
                continue;
            };
            // Ended already (its deadline passed): the late check is dropped.
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence) = (act.actor, o.sequence);
            if expired(o.expiry, now) {
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            // A described spot is bound here, once; the move then starts with this tick's moves.
            if let Some(s) = act.spot.take() {
                match bind_spot(s, act.body, actor) {
                    Ok(asked) => {
                        if let Some(o) = self.open.get_mut(&id) {
                            o.unheard = true;
                        }
                        self.moving.push((id, asked));
                    }
                    Err(reason) => self.end(id, |c| c.refusal(actor, sequence, &reason)),
                }
                continue;
            }
            if !self.loose.idle() {
                let changes = checks.candidates.iter().flat_map(|c| &c.changes);
                let ends = Ends::unlinking(self.replica.tree(), changes);
                self.unlinked.extend(ends);
            }
            // #3700: the checker read the private marks above the thing outside its read set; a mark committed since
            // still binds, so the candidate this commit would take is asked again on the live tree.
            let soul = match actor {
                Actor::Soul(s) => s,
                _ => act.body,
            };
            let taking = checks.candidates.iter().find(|c| {
                sim::commit::unchanged(&self.replica, &c.reads)
                    && matches!(c.verdict, sim::commit::Verdict::Yes)
            });
            if taking.is_some_and(|c| {
                replica::who_may::kept_from(self.replica.tree(), c.node, (soul, act.body)).is_some()
            }) {
                self.end(id, |c| c.refusal(actor, sequence, "object.private"));
                continue;
            }
            match sim::commit::commit_guarded(&mut self.replica, &checks, now, &self.structure) {
                Outcome::Applied { part, .. } => {
                    self.unsealed = true;
                    self.receipts.index(&part.effects);
                    self.effects.extend(part.effects.iter().cloned());
                    self.keep_part(part);
                    self.end(id, |c| Answer::Receipt {
                        actor,
                        sequence,
                        intent: id,
                        entries: c.receipts.entries(id).to_vec(),
                        names: BTreeMap::new(),
                    });
                }
                Outcome::Recheck { version } => {
                    if let Some(m) = &self.measures {
                        m.left_tick(act.id);
                        m.to_check(act.id, None);
                    }
                    act.recheck = Some(version);
                    // #8822: in lockstep, sent once this tick's copy is out, pinned to that copy (6). Sent now, it
                    // asks for this version or later, which the copy out may meet already or only once this tick's
                    // is published: which one the check reads would be the threads' race.
                    if self.lockstep {
                        self.rechecks.push(act);
                    } else if self.acts.send(act).is_ok() {
                        self.outstanding += 1;
                    }
                }
                Outcome::Refused { reason } => {
                    self.end(id, |c| c.refusal(actor, sequence, &reason));
                }
            }
        }
        // 4b. Checked edits (G1b): committed through `sim::edit`, or refused whole.
        // In a tick that writes no new map of the walkers', what is back with one waits (#10418).
        let kept = match self.ways_first(n) {
            true => self.maps_apart(),
            false => MapsKept::default(),
        };
        self.edits(now);
        self.undos(now);
        self.wears(now);
        // 4c. Set-downs and pick-ups that share one map (#10418), all or none; one that stands no longer goes with the next.
        self.several(&kept.seated, now);
        // 4c. Checked set-downs (#3604): committed with lookups only, or refused by name.
        self.set_downs(&kept.seated, now);
        self.left_put(&kept.seated, now);
        self.helds(now);
        self.crews_parts(now);
        self.owed_maps(now);
        self.maps_kept(kept);
        if let Some(b) = &self.bodies
            && !matches!(&self.last_map, Some((map, _)) if Arc::ptr_eq(map, &b.form_map))
        {
            self.last_map = Some((Arc::clone(&b.form_map), n));
        }
        // #8385: the places of things this tick's commits moved, before a form or a move of this tick reads them.
        self.places_follow();
        self.start_forms(now);
        self.start_moves(now);
        self.holders_there(now);
        self.follow_orders(now);
        self.take_parts(now);
        let failed = self.forms.rule.as_ref().and_then(|r| r.failed());
        self.tell_failed(replica::addons::Question::Act, failed, now);
        self.end_entries(now);
        self.write_forms(now);
        // 4d. Forms' things made where the body stands, asked this tick, to the edit checker's thread (#6520).
        self.makes_out(now);
        // 4. What the tick's acts made loose or kept: its timers, in the same tick (F10b, #3476).
        self.set_loose(now);
        self.set_refills(now);
        // E14b: a body that left the seat or standing place its form put it in, by any act but a form of that same
        // thing, leaves that form's links too, in this tick (a listener who rises is no longer in the lecture's
        // audience; a dancer who steps off the floor is no longer a dancer).
        self.untie(now);
        // The things the world itself moves (#10179), on the ground and among the bodies as the tick leaves them.
        self.roams(now);
        // The doors its walkers go through (#11383), as they stand now.
        self.passes(now);
        // What all of it begins on the things that react (#2853).
        self.set_reactions(now);
        // The bodies as they stand after the tick's steps and starts, for the edit checker (G1d): before the tick's
        // frozen copy (6).
        // The next map the walkers get is looked at on them, and on the ground as this tick leaves it (#10418).
        let next = self.map_turn();
        self.crews_wait(now);
        if let (Some(w), Some(b)) = (&self.walkers, &self.bodies) {
            if next.is_some() || self.owed.waits() {
                w.want();
            }
            let tick = u64::try_from(n).unwrap_or(0);
            let was = w.offer_map(b, self.replica.version(), tick);
            if let Some(c) = &self.edits {
                c.offered.set(tick);
                c.done_with(was);
            }
        }
        if let Some(job) = next {
            self.map_asked(job, now);
        }
        // The rows of kept leaves whose requests ended, cleared in this tick's part with their answers.
        for id in std::mem::take(&mut self.ended_leaves) {
            let cleared = match self.engine.as_mut() {
                Some(e) => e.kept_leave_ended(self.replica.tree(), id, now),
                None => Vec::new(),
            };
            if !cleared.is_empty()
                && let Err(r) = self.commit_forms(cleared)
            {
                eprintln!("worldd: an ended leave's row was not cleared: {r}");
            }
        }
        at[5] = mark();
        tilt::advance(&mut self.turns.0, &mut self.turns.1, &self.effects);
        remember_orders(&mut self.order_records, &self.effects);
        // #8354: the parts this tick's effects turned, which the page draws turning for a while after.
        self.forms.turned(self.replica.tree(), &self.effects, now);
        if let Some(b) = &mut self.bodies {
            self.forms.locks(self.replica.tree(), b);
        }
        // #9464: the loads this start left held and those seen since to be quick to set down, so a replay does the same
        // at the same ticks with neither the note, this build nor a trial.
        for (crew, left) in self.engine.iter_mut().flat_map(|e| e.left_now.drain(..)) {
            self.inputs.push(Input::Edit {
                by: crew,
                node: crew,
                field: sim::activity::carry::F_LEFT_HELD,
                to: left,
            });
        }
        // #8305: a wait the engine counted from past this tick's start read the clock as an act's open time does
        // (`opened`): the same `Late` input, once a tick, in a live run and its replay alike.
        if let Some(due) = self.engine.as_mut().and_then(|e| e.counted_late.take())
            && !self.late_said
        {
            self.late_said = true;
            self.inputs.push(Input::Late {
                due: u64::try_from(due).unwrap_or(0),
            });
        }
        // #9016: and so did a judgement of where a moving seat or thing stands (`Slots::judged`).
        if let Some(due) = self.bodies.as_mut().and_then(|b| b.slots.counted_late())
            && !self.late_said
        {
            self.late_said = true;
            self.inputs.push(Input::Late {
                due: u64::try_from(due).unwrap_or(0),
            });
        }
        // 5. The tick's input record, then its part: effects, answers, the bodies that moved, the tick, the state.
        for i in &self.inputs {
            if let Input::Intent { id, soul, .. } = i {
                self.taken.insert(*soul, (*id, self.tick));
            }
        }
        let oldest = self.listed.values().map(|(.., l)| l.blocked).min();
        let bodies = self.bodies.as_ref();
        keep_taken(&mut self.taken, oldest, |b| {
            bodies.is_some_and(|x| x.runner.controller.body(b).is_some())
        });
        let inputs = match std::mem::take(&mut self.inputs) {
            i if i.is_empty() => None,
            i => recorder::record(u64::try_from(n).unwrap_or(0), &i).ok(),
        };
        let (moved, poses) = self
            .bodies
            .as_mut()
            .map(Bodies::moved_and_poses)
            .unwrap_or_default();
        // #9150: who hears is measured from where a body in a place is, which the log does not say.
        let placed = crate::views::placed::measured(&self.effects).then(|| {
            let engine = self.engine.as_ref();
            let points = engine.map(Engine::slot_points);
            let bodies = self.bodies.iter().flat_map(|b| b.runner.controller.ids());
            let at = self.placed.read(
                self.replica.tree(),
                bodies,
                engine.map(Engine::place_entries).as_ref(),
                points.as_deref(),
                now,
            );
            let round = self.bodies.as_ref().map(|b| b.rounds(&self.effects));
            (at, round.unwrap_or_default())
        });
        let states = self.stated.is_none_or(|at| n - at >= self.state_every);
        let asks = (self.bodies.as_ref()).map(|b| b.unstuck.ladder.asks(&b.runner));
        let asks = asks.unwrap_or_default();
        let asked = crate::unstick::asks_changed(&self.asks, &asks);
        self.asks = asks;
        let says = !self.rows.is_empty()
            || asked.is_some()
            || !self.effects.is_empty()
            || !moved.is_empty()
            || !self.new_setdown_answers.is_empty()
            || (states && self.unstated);
        let record = says.then(|| {
            // #8311: the acts taken since the last part and still open. They wait for a part written for its own
            // sake, so they cost no record: what an act does is logged in a part, which then carries the act first.
            let opened: Vec<Value> = std::mem::take(&mut self.new_opened)
                .iter()
                .filter_map(|id| self.opened.get(id).map(Reopened::to_value))
                .collect();
            let moved = moved
                .iter()
                .map(|(id, p, s, on, from)| match on {
                    Some(on) => bodies::row_on(*id, p, *on),
                    None => bodies::row_from(*id, p, *s, *from),
                })
                .collect();
            let mut fields = self.part_fields(moved, states.then_some(&poses[..]));
            if !self.new_setdown_answers.is_empty() {
                fields.insert(
                    PENDING_SETDOWNS,
                    Value::Array(
                        std::mem::take(&mut self.new_setdown_answers)
                            .iter()
                            .map(SetDownAnswer::to_value)
                            .collect(),
                    ),
                );
            }
            if !opened.is_empty() {
                fields.insert(OPENED, Value::Array(opened));
            }
            fields.extend(asked.map(|asked| (ASKS, asked)));
            encode(&Value::Map(fields)).unwrap_or_default()
        });
        // The next tick's writes start with a whole record's room.
        sim::commit::open_room(sim::commit::TICK_PARTS_MOST);
        if record.is_some() {
            self.unsealed = true;
        }
        at[6] = mark();
        // #8385: and of things the tick's later commits moved (a form's, a landing set down on the clock).
        self.places_follow();
        self.places_followed = 0;
        self.owe_maps(now);
        // 6. The frozen copy, for the checkers and readers.
        let parts = std::mem::take(&mut self.parts);
        if !parts.is_empty() {
            self.note_entry_ends(&parts);
            if self.roots.is_some() {
                self.seal();
                let root = self.replica.tree().node(self.replica.tree().root());
                let hash = root.and_then(|n| n.sealed()).map(|h| h.to_bytes());
                let hex: String = hash
                    .unwrap_or_default()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                let line = format!("{} {hex}\n", self.replica.version());
                if let Some(f) = self.roots.as_mut() {
                    let _ = f.write_all(line.as_bytes());
                }
            }
            #[cfg(test)]
            if let Some((tick, pause)) = self.hold_publish
                && tick == n
            {
                thread::sleep(pause);
            }
            self.publisher.publish(parts.clone());
            measures::FROZEN_KEPT.store(
                self.publisher.counts().kept,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        self.sent_at_end();
        // 7. The answers thread appends, syncs, hands the synced tick to the view tier, then answers.
        let replies = std::mem::take(&mut self.replies);
        let bytes = inputs.as_ref().map_or(0, Vec::len) + record.as_ref().map_or(0, Vec::len);
        let written = u64::from(inputs.is_some()) + u64::from(record.is_some());
        let handed = mark();
        // Framed now, with the tick's last version: every answer of the tick carries that version or an older one.
        let version = self.version();
        let progress: Vec<_> = std::mem::take(&mut self.progress)
            .into_iter()
            .map(|(id, to, actor, sequence, left, expected)| {
                (to, progress(&version, actor, sequence, id, left, expected))
            })
            .collect();
        if written > 0 || !replies.is_empty() || !progress.is_empty() || !parts.is_empty() {
            // While the log is behind (a tick still waits for the disk), this one will wait too: it holds its bytes
            // exactly, not an encoder's room to grow (#5707). A tick the log keeps up with skips the realloc.
            let (mut inputs, mut record) = (inputs, record);
            let behind = self
                .measures
                .as_ref()
                .is_some_and(|m| m.log_waiting.ticks() > 0);
            if behind {
                for b in [&mut inputs, &mut record].into_iter().flatten() {
                    b.shrink_to_fit();
                }
            }
            let parts: Vec<Vec<u8>> = parts.iter().map(|p| p.stored().to_vec()).collect();
            let size = bytes
                + parts.iter().map(Vec::len).sum::<usize>()
                + replies.iter().map(|r| r.1.len()).sum::<usize>()
                + progress.iter().map(|p| p.1.len()).sum::<usize>();
            let size = u64::try_from(size).unwrap_or(u64::MAX);
            if let Some(m) = &self.measures {
                m.log_waiting.handed(size);
            }
            let _ = self.answers.send(Tick {
                inputs,
                record,
                placed,
                replies,
                started: at[0],
                handed,
                bare: progress,
                parts,
                words: self.text.marks().0,
                ran: None,
                size,
                to: Some(handed_after(now)),
            });
        }
        self.records += written;
        self.since += bytes as u64;
        at[7] = mark();
        // 8. A slice of the auditor: faults named, nothing repaired, the clock never stopped.
        // A seat of several places (E16) holds its `most` bodies; a thing slot its entry's `most` things, as its slots
        // field says (#7748: a line's linens, a shelf's books; #7893); every other slot one.
        let slots = self.bodies.as_ref().map(|b| &b.slots);
        let tree = self.replica.tree();
        let most = |thing: Id, slot: u64| {
            let of_places = slots
                .and_then(|s| s.place_in(thing, slot))
                .map(|p| usize::try_from(p.most()).unwrap_or(usize::MAX));
            let things = || {
                let node = tree.node(tree.handle(thing)?)?;
                let m = sim::ground::scene::slot_most(
                    node.fields().get(&sim::ground::scene::F_SLOTS)?,
                    slot,
                )?;
                Some(usize::try_from(m).unwrap_or(usize::MAX))
            };
            of_places.or_else(things).unwrap_or(1)
        };
        // The slice stops at AUDIT_TIME, and its faults are printed on the auditor's own thread (#3422): one write to
        // a loaded stderr blocked for 300 ms. The clock only queues a line, and drops and counts one with no room.
        let until = Instant::now() + AUDIT_TIME;
        let mut cut = false;
        let slice = self
            .auditor
            .slice_within(self.replica.tree(), self.audit, &most, &mut || {
                cut = Instant::now() >= until;
                cut
            });
        AUDIT.slice(cut, self.auditor.passes);
        self.faults += slice.faults.len() as u64;
        // souls#7956: a fault that stands is said once a pass, counted, not once a node a pass
        self.tally.add(&slice.faults);
        if slice.pass_ended {
            for c in self.tally.end() {
                match self.audit_out.try_send((self.auditor.passes, c)) {
                    Ok(()) => AUDIT.sent(),
                    Err(_) => AUDIT.dropped(),
                }
            }
        }
        at[8] = mark();
        if let Some(m) = &self.measures {
            // The Souls embodied now, for `health.json` (the home page's count, 26 Nov): off the tick's phases.
            m.souls(self.life.as_ref().map(|l| l.life.embodied().count()));
            let mut phases = [0; measures::NPHASES];
            for (i, p) in phases.iter_mut().enumerate() {
                if let (Some(a), Some(b)) = (at[i], at[i + 1]) {
                    *p = b.saturating_sub(a);
                }
            }
            m.tick(phases);
        }
    }

    /// K5's checkpoint, when due and the log is on the disk up to every record handed to it (K18c, #3176): the
    /// tree, where the log resumes (K4b) and what a restart needs besides the tree ([`Carry`], in the root's seed).
    /// Nothing in hand (O2, 0.133 S3b): no intent queued or open, no act forming or checking, no body moving for one.
    /// A form's own timers outlive no act, so an open act covers them.
    pub(super) fn still(&self) -> bool {
        self.pending.is_empty()
            && self.scheduled.is_empty()
            && self.outstanding == 0
            && !self.edits.as_ref().is_some_and(|q| q.maps_asked().1)
            && self.open.is_empty()
            && self.in_flight.is_empty()
            && self.moving.is_empty()
            && self.walks.is_empty()
            && self.forming.is_empty()
            && self.engine_acts.is_empty()
            && self.inputs.is_empty()
            && self.presence.is_empty()
            && self.scheduled_inputs.is_empty()
            // #11928: nor before the log holds the state it sleeps with.
            && !self.unstated
            // #5378: a Soul away is freed on time, never after a sleep that forgot it (at most two minutes awake).
            && self.away.next_due().is_none()
            // #7320: a withdrawn kind's live activity is let go before the world sleeps.
            && self.engine.as_ref().is_none_or(|e| !e.withdrawing())
            // #8136: nor before an activity that waited for somebody now free has been looked at.
            && (self.engine.as_ref().zip(self.bodies.as_ref()))
                .is_none_or(|(e, b)| !e.agreed_free(&b.runner.controller))
            // #4932: nor while anything is driven: it looks where it goes at every tick.
            && self.engine.as_ref().is_none_or(|e| !e.driving())
            && self.bodies.as_ref().is_none_or(|b| !b.slots.any_put_down())
            // #10182: nor while what goes from stop to stop could come to a body that stands on its way.
            && self.engine.as_ref().zip(self.bodies.as_ref()).is_none_or(|(e, b)| {
                let live = self.replica.tree();
                !e.lines_awake(
                    live,
                    (&b.runner.controller, &b.slots),
                    b.town.ground,
                    &|body, now| self.away.is_gone(acts::soul_of(live, body), now),
                )
            })
            // #7408: a landing judged off the clock is answered, and the load goes down, before the world sleeps.
            && self.seated.is_empty()
            && self.engine.as_ref().is_none_or(|e| !e.landing_judged())
            // #9493: an accepted leave that waits for its load is done first, or its time is over (LEAVE_WAITS_MOST).
            && self.leaves_waiting.is_empty()
            && self.bodies.as_ref().is_none_or(Bodies::still)
    }

    /// #5378 (T8 of #5269): the gateway's words of whose clients are connected since the last tick, each recorded as
    /// an input and taken ([`crate::away::Away::apply`]); then each Soul whose client has been away
    /// [`crate::away::GONE_AFTER`] leaves its activities ([`Engine::gone`], a membership change only, all on one copy
    /// of the tree); one holding a part alone is asked again when its crew changes ([`Engine::kept_changed`]), one
    /// refused for a passing reason (a part on its way up) shortly ([`crate::away::AGAIN`]).
    /// #7320: each live activity of a kind withdrawn at a commit ends, its members let go as their leaves would
    /// ([`Engine::withdraw_members`]).
    fn take_withdrawn(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        if e.withdrawing() {
            e.withdraw_members(self.replica.tree(), &mut b.runner.controller, now);
        }
    }

    fn take_presence(&mut self, now: Micros) {
        // #10926: the newest tick due, as `opened` has it: what loading took and the ticks owed are over by then.
        let newest = self.newest_due.map_or(now, |due| due.max(now));
        self.away.begins(now, newest);
        let mut told = false;
        for i in std::mem::take(&mut self.presence) {
            let embodied: Vec<Id> = self
                .life
                .as_ref()
                .map(|l| l.life.embodied().map(|(soul, _)| soul).collect())
                .unwrap_or_default();
            let i = self.away.resolve(i, embodied);
            self.away.apply(&i, now);
            self.inputs.push(i);
            told = true;
        }
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        let away = &self.away;
        if told {
            e.kept_retain(|soul| away.since(soul));
        }
        // Due to leave now, and those holding a part alone whose crew changed since (still away since then).
        let tree = self.replica.tree();
        let mut leaving = self.away.leaving(now);
        // #10926: after a restart one who is left alone at a part it holds has the whole time again: nobody waits for it.
        leaving.retain(|&(soul, _)| {
            let body = self.life.as_ref().map_or(Some(soul), |l| {
                let log = || body_in_log(tree, soul).map(|b| b.0);
                l.life.body_of(soul).or_else(log)
            });
            let holds = !self.away.is_gone(soul, now) && body.is_some_and(|b| holds_alone(tree, b));
            if holds {
                self.away.leaves_with_place(soul);
            }
            !holds
        });
        let changed = e.kept_changed();
        leaving.extend(&changed);
        if !leaving.is_empty() {
            for soul in e.gone(tree, &mut b.runner.controller, &leaving, now) {
                self.away.leaves_again(soul, now);
            }
        }
        // And those whose place is another's to take by now.
        let mut gone = self.away.gone(now);
        gone.extend(changed.iter().filter(|g| self.away.is_gone(g.0, now)));
        if gone.is_empty() {
            return;
        }
        // One who has not been back since the world started has its body in the log only.
        if let Some(l) = self.life.as_mut() {
            for &(soul, _) in &gone {
                if l.life.body_of(soul).is_none() {
                    takes_back(&mut l.life, tree, soul);
                }
            }
        }
        // #5759, #5774: one seated by a form on another thing's seat (a lecture's listener, not a sleeper in its own tent),
        // or held standing in a standing slot a form handed it into (a speaker at its lectern), stands up; the form's
        // links end with the seat ([`crate::acts::Acts::untie`]). Other moves its start committed are answered as any
        // start's.
        let mut started = Vec::new();
        for &(soul, _) in &gone {
            let body = self
                .life
                .as_ref()
                .map_or(Some(soul), |l| l.life.body_of(soul));
            // #10926: one who drives what goes from stop to stop keeps their place until that stands at a stop, and is then
            // stood up beside it, so that another can drive. Asked again until they are off.
            if let Some(body) = body
                && let Some(idle) = e.wheel_idle(&b.slots, body)
            {
                if idle {
                    started.extend(b.stand_away(self.replica.tree(), body));
                }
                self.away.again(soul, now);
            }
            // #9143: one who has gone holds no place in a line for a role: those behind it move up.
            if let Some(body) = body {
                crate::orders::gone(b, body, now);
            }
            if let Some(body) = body
                && self
                    .forms
                    .still_seated(self.replica.tree(), Some(&*b), body)
                && self.forms.stands_when_away(self.replica.tree(), body)
            {
                self.forms.stood_away(body);
                started.extend(b.stand_away(self.replica.tree(), body));
                // #12211: with no free ground beside it, or its thing in somebody's hands, it keeps its seat and is
                // asked again later; once off it, that finds nothing to do.
                self.away.later(soul, now);
            } else if let Some(body) = body
                && (self.forms.held_near(self.replica.tree(), Some(&*b), body)
                    || self.forms.held_about(body))
            {
                // #7943: a near role's member standing off its seat has nothing to stand up from: its links end as
                // the seated one's do (`Acts::untie`, stood up as away), so its place is not held by one who has gone.
                self.forms.stood_away(body);
            }
        }
        self.answer_started(started, now);
        // #6485: one holding a link its thing's own leave passes on (a turn) is taken out of that thing as the leave
        // takes it out, the turn going to the next member ([`crate::acts::Acts::away_leaves`]): a dropped agent holds
        // up no round.
        for &(soul, since) in &gone {
            let body = self
                .life
                .as_ref()
                .map_or(Some(soul), |l| l.life.body_of(soul))
                .unwrap_or(soul);
            let out = self
                .forms
                .away_leaves(self.replica.tree(), soul, body, since, now);
            // #7028: a leave the world refuses to write is named and asked again shortly, so the turn is not left
            // with one who has gone; refused too often, the next ask only takes its links down.
            if !out.is_empty() {
                let written = self.try_own(out);
                self.forms
                    .away_leave_answered(&mut self.away, soul, since, now, written);
            }
        }
    }

    /// The earliest due time over the world's due lists (O2): the sky's, the bodies' (moves and the wind-down), the
    /// activities', the loose things' ends and the forms' timers (#3991: a bell's fade, a planter's next stage).
    pub(super) fn next_due(&self) -> Option<Micros> {
        [
            self.sky.as_ref().and_then(|h| h.due.next_due()),
            self.bodies.as_ref().and_then(Bodies::next_due),
            self.engine.as_ref().and_then(Engine::next_due),
            self.loose.next_due(),
            self.forms.next_due(),
            self.away.next_due(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub(super) fn checkpoint(&mut self) {
        let at = self.durable.at();
        self.turned(at.record);
        let Some(c) = self.checkpoints.as_mut() else {
            return;
        };
        // #5739: one sealed while the log was behind is handed to the writer once the log is on the disk up to its
        // record; until then the log after it counts toward the next.
        if let Some(u) = self.unsynced.take() {
            if at.record < u.record || c.hand_held() {
                self.unsynced = Some(u);
                return;
            }
            u.hand(c);
        }
        c.appended(std::mem::take(&mut self.since));
        // #8770: nor one while the last is still being written: the log after it counts toward the next here too.
        if !c.due() || c.busy() {
            return;
        }
        let mut carry = Carry::of(
            &self.sequences,
            self.next_intent,
            self.bodies.as_ref().map(Bodies::placed).unwrap_or_default(),
            self.tick,
            &self.order_records,
            &(self.bodies.iter())
                .flat_map(|b| b.wind.carried())
                .chain(crate::unstick::asks_kept(&self.asks, 0))
                .collect::<Vec<_>>(),
        );
        carry.away = Some(self.away.to_value());
        carry.turns = self.turns.clone();
        carry.pending_setdowns = self.pending_setdowns.values().cloned().collect();
        carry.opened = self
            .opened
            .values()
            .chain(self.reopened.values())
            .cloned()
            .collect();
        carry.held = self
            .bodies
            .as_ref()
            .map(Bodies::held_from)
            .unwrap_or_default();
        let version = Version {
            lineage: self.lineage,
            zone: self.zone,
            epoch: self.epoch,
            sequence: self.replica.version(),
        };
        let minter = Minter::at(self.lineage, self.next_intent);
        let Some(c) = self.checkpoints.as_mut() else {
            return;
        };
        // One seal for both: what the roots file's seals hashed since the last checkpoint, then what changed after.
        let mut sealed = match self.replica.seal() {
            Ok(sealed) => sealed,
            Err(e) => return not_taken(&e),
        };
        self.unsealed = false;
        let mut nodes = std::mem::take(&mut self.fresh);
        nodes.append(&mut sealed.nodes);
        sealed.nodes = nodes;
        let u = Unsynced {
            sealed,
            version,
            record: self.records,
            at,
            minter,
            carry: carry.to_bytes(),
        };
        // K18c: it never holds a change the log lacks. The log behind (a sync slower than a tick under steady load
        // is behind at every tick's start), it is held, never waited for: the clock never waits on the disk (#5739).
        if at.record < self.records || c.hand_held() {
            self.unsynced = Some(u);
        } else {
            u.hand(c);
        }
    }

    pub(super) fn ran(&mut self) -> Ran {
        let panicked = self
            .bodies
            .as_ref()
            .map_or(0, |b| b.runner.units.ended.len() as u64);
        let mut seated: Vec<(Id, Id)> = self
            .bodies
            .as_ref()
            .map(|b| {
                b.slots
                    .seated()
                    .into_iter()
                    .map(|(b, t, _)| (b, t))
                    .collect()
            })
            .unwrap_or_default();
        seated.sort();
        Ran {
            tick: self.tick,
            state: self.state(),
            faults: self.faults,
            panicked,
            seated,
            searched: self.bodies.as_ref().map_or(0, Bodies::searched),
            ways_kept: self.engine.as_ref().map_or((0, 0), Engine::ways_kept),
            still: self.still(),
            due: [
                self.engine.as_ref().and_then(Engine::next_due),
                self.loose.next_due(),
                self.forms.next_due(),
            ]
            .into_iter()
            .flatten()
            .min(),
            answered: Vec::new(),
        }
    }
}
