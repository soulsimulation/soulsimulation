//! What the clock does with an intent that arrives.

use super::*;

impl Clock {
    /// Seals the tree if the world changed since the last seal (the roots file, R5b's relay test).
    pub(super) fn seal(&mut self) {
        if !self.unsealed {
            return;
        }
        if let Ok(sealed) = self.replica.seal() {
            if self.checkpoints.is_some() {
                self.fresh.extend(sealed.nodes);
            }
            self.unsealed = false;
        }
    }

    pub(super) fn arrival(&mut self, bytes: &[u8], reply: Reply, stamps: Stamps, now: Micros) {
        self.arrival_as(bytes, None, reply, stamps, now);
    }

    /// An intent's arrival, numbered under `key` when given (the directory's, W11b), else its actor's. A check-only
    /// edit's ids are taken from [`Clock::check_next`], never the world's (#8271).
    pub(super) fn arrival_as(
        &mut self,
        bytes: &[u8],
        key: Option<Vec<u8>>,
        reply: Reply,
        stamps: Stamps,
        now: Micros,
    ) {
        self.arrival_taken(bytes, key, reply, stamps, now);
        if self.checking {
            std::mem::swap(&mut self.next_intent, &mut self.check_next);
            self.checking = false;
        }
    }

    fn arrival_taken(
        &mut self,
        bytes: &[u8],
        key: Option<Vec<u8>>,
        reply: Reply,
        stamps: Stamps,
        now: Micros,
    ) {
        let mut intent = match Intent::read(bytes) {
            Ok(i) => i,
            Err(r) => {
                let unread = Answer::Unread {
                    reason: name(r.name),
                };
                let f = self.frame(&unread, &[]);
                self.replies.push((vec![reply], f, stamps));
                return;
            }
        };
        let Some(key) = key.or_else(|| actor_key(bytes)) else {
            return;
        };
        let (actor, sequence) = (intent.actor, intent.sequence);
        // #8271: a creator's edit marked check only: answered to its asker alone, refused or not ([`Clock::answered_as`]).
        // #8862: so is the question which edits the world still keeps for undo.
        let edits = intent.verb.as_str() == edit::wire::VERB;
        let kept = edits
            .then(|| edit::wire::kept_asked(&intent.parameters))
            .flatten();
        let tried = edits
            .then(|| edit::wire::try_asked(&intent.parameters))
            .flatten();
        let question = kept.is_some() || tried.is_some();
        let check = edits && (question || edit::wire::check_only(&intent.parameters) == Ok(true));
        if check {
            std::mem::swap(&mut self.next_intent, &mut self.check_next);
            self.checking = true;
        }
        // #11637: a cancel that names itself: its client asks what became of the act it sent under this number.
        let asks = intent.verb.as_str() == "souls:cancel" && intent.replaces == Some(sequence);
        // Sent again while still open (a gateway's resend after a reconnect): answered once, to both.
        if let Some(t) = &mut self.trying
            && (&t.key, t.sequence) == (&key, sequence)
        {
            return t.waiters.push(reply);
        }
        if let Some(&id) = self.in_flight.get(&(key.clone(), sequence)) {
            if let Some(o) = self.open.get_mut(&id) {
                o.waiters.push(reply.clone());
                // Asked after (#11637): it is under way, and goes on.
                if asks
                    && !self.progress.iter().any(|p| p.0 == id)
                    && let Some(due) = self.deadlines.of(id)
                {
                    self.progress.push((
                        id,
                        vec![reply],
                        actor,
                        sequence,
                        (due - now).max(0),
                        None,
                    ));
                }
            }
            return;
        }
        let mut waiting = self.leaves_waiting.iter_mut();
        if let Some(w) = waiting.find(|w| w.key == key && w.intent.sequence == sequence) {
            return w.waiters.push(reply);
        }
        match self.sequences.seen(&key, sequence) {
            Seen::Kept(f) => return self.replies.push((vec![reply], f, stamps)),
            Seen::Stale => {
                let f = self.frame(&self.refusal(actor, sequence, "intent.stale-seq"), &[]);
                return self.replies.push((vec![reply], f, stamps));
            }
            Seen::Fresh => {}
        }
        let mut ids = Vec::new();
        replica::unnamed::ids(&intent.to_value(), &mut |id| ids.push(id));
        self.arriving = Some((key.clone(), sequence, ids));
        // Before anything reads them: a number no world holds is refused here, whatever the command.
        if let Err(r) = crate::far_numbers::within(&intent) {
            let a = self.refused(actor, sequence, &r);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #11637: asked after, and it never came: the number is closed here, before anybody is born or woken for a
        // question. While acts wait for their Soul's birth, the question waits behind them: answered now, it would make
        // those with a lower number stale. One a restart found open is told as any other request under its number.
        if asks
            && !self.reopened.contains_key(&(key.clone(), sequence))
            && !self.waits_for_birth(actor)
        {
            let a = self.refusal(actor, sequence, "order-not-open");
            return self.answered(key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #8271: a check-only edit from anyone but a creator is refused here, before a Soul's act asks for its birth or
        // wakes its body: a check writes nothing.
        if check && !matches!(actor, Actor::Creator(_)) {
            let a = self.refusal(actor, sequence, "edit.not-the-creator");
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #11555: tried in a process of its own, to the world's creator alone; one try at a time.
        if let Some((acts, again)) = tried {
            let why = match self.creator.is(actor) {
                Some(true) => match self.ask_try(actor, acts, again) {
                    Ok(()) => {
                        self.trying = Some(Trying {
                            key,
                            sequence,
                            actor,
                            waiters: vec![reply],
                            stamps,
                        });
                        return;
                    }
                    Err(why) => why,
                },
                Some(false) => "edit.not-the-creator",
                None => "edit.creator-not-read-yet",
            };
            let a = self.refusal(actor, sequence, why);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #8862: read from memory and answered at once, to the world's creator alone.
        if let Some(before) = kept {
            let a = match self.creator.is(actor) {
                Some(true) => {
                    let (mut edits, older) = self.history.told(before, edit::kept::EDITS_MOST);
                    // An operator of the site is not told what is in a closed container, only that there is more.
                    if replica::operator::acts(actor) {
                        edits
                            .iter_mut()
                            .for_each(edit::kept::Edit::leave_closed_out);
                    }
                    Answer::Kept {
                        actor,
                        sequence,
                        edits,
                        older,
                    }
                }
                Some(false) => self.refusal(actor, sequence, "edit.not-the-creator"),
                None => self.refusal(actor, sequence, "edit.creator-not-read-yet"),
            };
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // A Soul with no body here waits for its birth (C3); a leave has nothing to retire.
        if let Some(soul) = self.unborn(&intent) {
            if intent.verb.as_str() == LEAVE {
                let a = self.refusal(actor, sequence, "soul-not-embodied");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            // A Soul its owner retired is never born again (W11b).
            if self
                .directory
                .as_ref()
                .is_some_and(|(d, _)| d.retired.contains(&soul))
            {
                let a = self.refusal(actor, sequence, "soul-retired");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            // A join's look that is not one (#7565): refused by name, never dropped.
            if intent.verb.as_str() == JOIN
                && intent.parameters.contains_key(&JOIN_LOOK)
                && join_look(&intent.parameters).is_none()
            {
                let a = self.refusal(actor, sequence, "look.malformed");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            // And a join's body that is not one of this world's (#11034).
            if intent.verb.as_str() == JOIN
                && let Err(why) = self.asked_body(&intent.parameters)
            {
                let a = self.refusal(actor, sequence, why);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            if let Some(l) = self.life.as_mut() {
                let entry = l.entry;
                // Refused `soul-embodied` only when a birth is already waiting: this intent waits with it.
                let _ = l.life.ask(Birth {
                    soul,
                    entry,
                    asked: now,
                });
                l.unborn.push((soul, bytes.to_vec(), reply, stamps));
            }
            return;
        }
        if let Some(f) = self.arrivals.as_mut() {
            // One write per line, unbuffered, so a killed world leaves every line it took.
            let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
            // A reflex (#3764) is named: its Soul's client sent it, not its agent.
            let reflex = if intent.reflex { " reflex" } else { "" };
            let _ = f.write_all(format!("{hex} {sequence}{reflex}\n").as_bytes());
        }
        if intent.verb.as_str() == skills::wear::VERB {
            return self.wear(&intent, key, (reply, stamps), now);
        }
        if intent.verb.as_str() == skills::wear::LOOK_VERB {
            return self.look(&intent, key, (reply, stamps), now);
        }
        let mut value = intent.to_value();
        keep_arg_names(&mut value);
        // Every text the intent would be logged with must be a name the log's reader takes (#3765). A malformed word
        // (an act's `sit_down:undefined`, a form argument, an edit's or a set-down's) is a backstop: the intent's own
        // checks keep their names, and one that passes them all is refused `intent.text-not-a-name` where it would be
        // taken, before anything is written, logged without its intent. Words are bytes (T8), so none is a text.
        let unnamed = replica::effects::not_a_name(&value).is_some();
        let form = words::form(&intent);
        // A turn into an activity is its members' alone: refused before its words are kept when the speaker is not one.
        let mut members = BTreeSet::new();
        if let words::Form::Members(activity) = form {
            match self
                .body_of(&intent)
                .and_then(|b| words::members(self.replica.tree(), activity, b))
            {
                Ok(m) => members = m,
                Err(reason) => {
                    let a = self.refusal(actor, sequence, reason);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
        }
        // #8719: a line said to what is no body is refused before its words are kept too, by one name whatever it is.
        if let Err(reason) = words::to_a_body(self.replica.tree(), form, &intent) {
            let reason = if unnamed { TEXT_NOT_A_NAME } else { reason };
            let a = self.refusal(actor, sequence, reason);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // A line with nothing to see in it is refused before its words are kept too.
        if let Err(r) = words::something_said(form, &intent) {
            let a = self.refused(actor, sequence, &r);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        let mut kept = Vec::new();
        // #8271: a check-only edit writes nothing, so it keeps no words: one that carries some is refused by name.
        if check && has_words(&value) {
            let a = self.refusal(actor, sequence, CHECK_WORDS);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        if has_words(&value) {
            // The words go to the store and the intent is logged with their references (V1b); refused, it is logged
            // without its intent.
            // A creator's edit with no body (#3699: an event's words) keeps them for everyone, as its author. Words a
            // form writes into a field everyone reads are everyone's (#3712).
            let author = match (self.body_of(&intent), intent.actor) {
                (Ok(b), _) => {
                    let public =
                        match (form, &intent.target) {
                            (words::Form::Other, Some(Target::Node(node))) => self
                                .forms
                                .public_words(self.replica.tree(), *node, intent.verb.as_str()),
                            _ => false,
                        };
                    let audience = match public {
                        true => Audience::Everyone,
                        false => words::audience(form, b),
                    };
                    Ok((b, audience))
                }
                (Err(_), Actor::Creator(c)) => Ok((c, Audience::Everyone)),
                (Err(e), _) => Err(e),
            };
            let r = author.and_then(|(b, seen_by)| {
                words::keep(value, &self.text, seen_by, b, &mut kept).map_err(|r| r.name)
            });
            value = match r {
                Ok(v) => v,
                Err(reason) => {
                    let a = self.refusal(actor, sequence, reason);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            };
            // The edit is read from the intent as logged, so it holds the words' references, never their bytes.
            if matches!(intent.actor, Actor::Creator(_)) {
                let read = encode(&value)
                    .map_err(|_| "intent.unread")
                    .and_then(|b| Intent::read(&b).map_err(|r| r.name));
                match read {
                    Ok(i) => intent = i,
                    Err(reason) => {
                        let a = self.refusal(actor, sequence, reason);
                        return self.answered_as(
                            check,
                            key,
                            sequence,
                            None,
                            None,
                            &a,
                            (vec![reply], stamps),
                        );
                    }
                }
            }
        }
        if expired(intent.expiry, now) {
            let a = self.refusal(actor, sequence, "intent.expired");
            return self.answered_as(
                check,
                key,
                sequence,
                None,
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
        // #8311: an act a restart found open, never answered, is taken again under the id it had: the same bytes only.
        // Another request under its key and sequence is refused `intent-key-reused`, as a form's is, and never takes
        // that id. One refused after taking it is answered under it ([`Clock::reopening`]), so its receipt ends.
        let reopened = match check {
            true => None,
            false => self.reopened.remove(&(key.clone(), sequence)),
        };
        if let Some(r) = &reopened
            && r.digest != replica::ids::sha256(bytes)
        {
            let a = self.refused(
                actor,
                sequence,
                &Refusal {
                    name: "intent-key-reused",
                    detail: replica::world_model::show(r.id),
                },
            );
            return self.answered(key, sequence, None, Some(value), &a, (vec![reply], stamps));
        }
        let kept_until = reopened.as_ref().map(|r| r.expiry);
        let reopened = reopened.map(|r| r.id);
        self.reopening = reopened.map(|id| (key.clone(), sequence, id));
        let Some(id) = reopened.or_else(|| Id::new(self.lineage, self.next_intent)) else {
            let a = self.refusal(actor, sequence, "intent.ids-exhausted");
            return self.answered_as(
                check,
                key,
                sequence,
                None,
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        };
        // B16: an agent's act (never a reflex, #3764) wakes a body the wind-down holds, on this tick; the act then runs.
        if let (true, Ok(body)) = (intent.agent_act(), self.body_of(&intent))
            && let Some(b) = self.bodies.as_mut()
        {
            b.agent_acted(body, now);
            // #11082: a word goes with a walk. Anything else it does ends one that the world has it take, and the world's
            // tries to bring the two of a dance together (#12188).
            if crate::words::form(&intent) == crate::words::Form::Other {
                b.ends_lead(body);
                (self.engine.iter_mut()).for_each(|e| e.begins_itself(body));
            }
            // #5774: and ends the away step off's hold on its links (its step back is dropped in `agent_acted`).
            self.forms.acted(body);
        }
        // A leave retires the Soul's body (C3).
        if let (Actor::Soul(soul), true) =
            (actor, intent.verb.as_str() == LEAVE && self.life.is_some())
        {
            if unnamed {
                let a = self.refusal(actor, sequence, TEXT_NOT_A_NAME);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            let earlier = self.leaves_waiting.iter().find(|w| w.soul == soul);
            let until = earlier
                .map_or(now + LEAVE_WAITS_MOST, |w| w.until)
                .min(intent.expiry)
                .min(kept_until.unwrap_or(Micros::MAX));
            if self.leave_waits(soul, until, now) {
                // Recorded, so its number is never given again (#5911).
                if let (None, Ok(body)) = (kept_until, self.body_of(&intent)) {
                    self.next_intent += 1;
                    self.inputs.push(Input::Intent {
                        id,
                        soul: body,
                        verb: intent.verb.clone(),
                        words: None,
                    });
                }
                self.reopening = None;
                let row = Reopened {
                    id,
                    key: key.clone(),
                    sequence,
                    expiry: until,
                    digest: replica::ids::sha256(bytes),
                };
                self.opened.insert(id, row);
                self.new_opened.push(id);
                // Accepted now, with how long it can take at most; the crew says what it waits for.
                self.progress
                    .push((id, vec![reply.clone()], actor, sequence, until - now, None));
                let asked = (now, self.holds_alone(soul));
                self.leaves_waiting.push(LeaveWaiting {
                    asked,
                    soul,
                    id,
                    key,
                    value,
                    intent,
                    until,
                    waiters: vec![reply],
                    stamps,
                });
                return;
            }
            return self.leave(
                soul,
                (id, kept_until.is_none()),
                (key, sequence, value),
                &intent,
                (vec![reply], stamps),
                now,
            );
        }
        // A say, a whisper or a describe writes its entry now and is answered after its tick's sync (V1b).
        if form != words::Form::Other {
            let entry = match self.body_of(&intent) {
                Ok(b) if self.replica.node(b).is_some() => {
                    let env = words::envelope(self.replica.version(), now, id, actor, b);
                    words::entry(form, &value, &kept, b, members, env)
                }
                Ok(_) => Some(Err("intent.no-body")),
                Err(e) => Some(Err(e)),
            };
            if let Some(entry) = entry {
                if unnamed && entry.is_ok() {
                    let a = self.refusal(actor, sequence, TEXT_NOT_A_NAME);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
                let reason = match entry {
                    Ok(e) => {
                        // A private turn's public record goes in the same part (#3775).
                        let public = words::public_record(form, &e);
                        let all = std::iter::once(e).chain(public).collect();
                        self.write_all(all).err().map(|r| r.name)
                    }
                    Err(r) => Some(r),
                };
                if reason.is_none() && form == words::Form::Say {
                    self.said_to(&intent, &value);
                }
                let a = match reason {
                    None => {
                        self.next_intent += 1;
                        Answer::Receipt {
                            actor,
                            sequence,
                            intent: id,
                            entries: self.receipts.entries(id).to_vec(),
                            names: BTreeMap::new(),
                        }
                    }
                    Some(r) => self.refusal(actor, sequence, r),
                };
                let id = matches!(a, Answer::Receipt { .. }).then_some(id);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    id,
                    Some(value),
                    &a,
                    (vec![reply], stamps),
                );
            }
        }
        // #3705 (today's `stop`): a cancel naming an open act of the same actor ends it where the body stands, as its
        // deadline would: a walk stops in this tick (`act.stopped`), a form's run is left, and a sit, a lie or a rise,
        // short, runs to its end. The cancel is answered with a receipt and recorded as an input, so a replay agrees.
        if intent.verb.as_str() == "souls:cancel"
            && let Some((&open, o)) = self
                .open
                .iter()
                .find(|(_, o)| o.actor == actor && Some(o.sequence) == intent.replaces)
        {
            let (stopped, body) = (o.sequence, o.body);
            // E14b: stopped after its form sat the body on another thing's seat and linked it, it is still seated.
            let how = match self
                .forms
                .still_seated(self.replica.tree(), self.bodies.as_ref(), body)
            {
                true => acts::STILL_SEATED,
                false => STOPPED,
            };
            // #9477: a load on its way down comes down, and its act is answered as done when it rests.
            let down = self.engine.as_ref().is_some_and(|e| e.coming_down(open));
            let cut = match down {
                true => Some(Cut::Finishing),
                false => self.bodies.as_mut().and_then(|b| b.cancel(open)),
            };
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(open),
                now,
            );
            if cut == Some(Cut::Stopped) {
                self.note(open, MOVE_ENDED, Some(STOPPED), now);
            }
            if cut != Some(Cut::Finishing) {
                self.stop_put(open, now);
                self.end(open, |c| c.refusal(actor, stopped, how));
            }
            self.next_intent += 1;
            self.inputs.push(Input::Intent {
                id,
                soul: body,
                verb: intent.verb.clone(),
                words: None,
            });
            let a = Answer::Receipt {
                actor,
                sequence,
                intent: id,
                entries: Vec::new(),
                names: BTreeMap::new(),
            };
            return self.answered(
                key,
                sequence,
                Some(id),
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
        // #5373: bound while loaded, a carrier's walk that does not name its crew, its own standing order, and any
        // act not the crew's own are refused `in-a-crew` (`Engine::bound`); a cancel is always taken. An edit drives
        // no body.
        let at = match &intent.target {
            Some(Target::Node(n)) => Some(*n),
            _ => None,
        };
        if intent.verb.as_str() != "souls:cancel"
            && !matches!(intent.kind(), Ok(Kind::Edit))
            && let Ok(body) = self.body_of(&intent)
            && let Some(r) = self.engine.as_ref().and_then(|e| {
                let (tree, verb) = (self.replica.tree(), intent.verb.as_str());
                e.bound(tree, body, verb, at, &intent.parameters)
                    .or_else(|| {
                        // #9470: a standing part's holder that it needs does not walk away from it.
                        let c = &self.bodies.as_ref()?.runner.controller;
                        e.holder_stays(tree, c, body, verb, at, &intent.parameters)
                    })
            })
        {
            let a = self.refused(actor, sequence, &r);
            return self.answered_as(
                check,
                key,
                sequence,
                None,
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
        // Standing orders are accepted once and recorded now; their later inputs and named ends are logged.
        if matches!(intent.kind(), Ok(Kind::Order)) || intent.verb.as_str() == "souls:cancel" {
            // #8920: the hiding rule at an order's intake. A cancel is never asked: a Soul may always let go.
            let hidden = match (&intent.target, self.body_of(&intent), intent.actor) {
                (Some(Target::Node(t)), Ok(body), Actor::Soul(_)) => {
                    self.forms.hides_from(self.replica.tree(), *t, body)
                }
                _ => false,
            };
            // #8933: an order is answered here, so the places of the thing it names are judged now if they wait.
            // Not at the world's first tick, before its places are first read: they are then judged later that tick.
            if let (Some(Target::Node(t)), true) = (&intent.target, self.carried_read) {
                self.ground_asked.insert(*t);
                self.places_follow();
            }
            // #9143: an order to wait in line for a role names the role's link and how many it takes; both are checked
            // against the thing's entry here, where the entries are, before the order is read. A thing that is not there has
            // no entry to check against: the order itself answers that (#3915).
            let there = |t: Id| !hidden && self.replica.tree().handle(t).is_some();
            let role = match (
                intent.verb.as_str(),
                &intent.target,
                intent.parameters.get(&2),
            ) {
                ("souls:queue", Some(Target::Node(t)), Some(Value::Text(link))) if there(*t) => {
                    let most = self.forms.role_most(self.replica.tree(), *t, link.as_str());
                    match (most, intent.parameters.get(&3)) {
                        (Some(m), Some(Value::Uint(n))) if m == *n => Ok(()),
                        (Some(m), _) => Err(Refusal {
                            name: "order-queue-role",
                            detail: format!("{} takes {m}: parameter 3", link.as_str()),
                        }),
                        (None, _) => Err(Refusal {
                            name: "order-queue-role",
                            detail: format!("{} is no link of this thing", link.as_str()),
                        }),
                    }
                }
                _ => Ok(()),
            };
            let result = role
                .and_then(|()| {
                    self.body_of(&intent).map_err(|name| Refusal {
                        name,
                        detail: String::new(),
                    })
                })
                .and_then(|body| match self.bodies.as_mut() {
                    Some(_) if unnamed => Err(Refusal {
                        name: TEXT_NOT_A_NAME,
                        detail: String::new(),
                    }),
                    Some(b) => crate::orders::accept_asked(
                        b,
                        self.replica.tree(),
                        &intent,
                        body,
                        id,
                        now,
                        hidden,
                    ),
                    None => Err(Refusal {
                        name: "orders-off",
                        detail: String::new(),
                    }),
                });
            let effects = self
                .bodies
                .as_mut()
                .map(|b| std::mem::take(&mut b.orders.log))
                .unwrap_or_default();
            let result = result.and_then(|()| self.write_all(effects));
            let answer = match result {
                Ok(()) => {
                    self.next_intent += 1;
                    self.inputs.push(Input::Intent {
                        id,
                        soul: self.body_of(&intent).unwrap_or(self.zone),
                        verb: intent.verb.clone(),
                        words: None,
                    });
                    Answer::Receipt {
                        actor,
                        sequence,
                        intent: id,
                        entries: self.receipts.entries(id).to_vec(),
                        names: BTreeMap::new(),
                    }
                }
                Err(r) => self.refused(actor, sequence, &r),
            };
            let accepted = matches!(answer, Answer::Receipt { .. }).then_some(id);
            return self.answered(
                key,
                sequence,
                accepted,
                Some(value),
                &answer,
                (vec![reply], stamps),
            );
        }
        // #9143: a place others wait in line for goes to the head of their line: an act that would take that role is
        // refused to anyone else while the role has no more room than those waiting.
        // The head it is offered to sends that act itself: its order is done, and the role is kept for it.
        if let (Some(Target::Node(t)), Some(b), Ok(body)) =
            (&intent.target, self.bodies.as_ref(), self.body_of(&intent))
            && let Some(link) = crate::orders::role_at(b, *t)
            && self
                .forms
                .takes_role(self.replica.tree(), *t, intent.verb.as_str(), link.as_str())
            // A thing kept from this body is refused by the hiding rule, which says nothing of who waits there.
            && !self.forms.hides_from(self.replica.tree(), *t, body)
        {
            if let Some((_, r)) = crate::orders::line_refuses(b, self.replica.tree(), body, *t) {
                let answer = self.refused(actor, sequence, &r);
                return self.answered(
                    key,
                    sequence,
                    None,
                    Some(value),
                    &answer,
                    (vec![reply], stamps),
                );
            }
            if let Some(b) = self.bodies.as_mut() {
                crate::orders::took(b, body, *t, now);
            }
        }
        // A sit by kind (#3178) is a seat's own form, its seat bound when it starts.
        let mut by_kind = match self.bodies {
            Some(_) => {
                kind_sit(&intent).or_else(|| bare_form(&intent).map(|f| Ok(vec![Rank::Offered(f)])))
            }
            None => None,
        };
        // A move goes to the bodies when the world has them (I4b); anything else is a form's act.
        let moved = match self.bodies {
            Some(_) if by_kind.is_some() => None,
            Some(_) if !self.forms.fixture_sit(self.replica.tree(), &intent) => self
                .body_of(&intent)
                .ok()
                .and_then(|b| bodies::read(&intent, b)),
            _ => None,
        };
        let spotted = match self.bodies {
            Some(_) => spot_of(
                &intent,
                self.body_of(&intent),
                id.counter(),
                Cause::Intent(id),
            ),
            None => None,
        };
        let verb = engine::Verb::of(intent.verb.as_str());
        // The build's step an edit is, kept once the edit is open: one refused before leaves nothing.
        let mut named_step = None;
        let taken = match (spotted, moved, verb, intent.kind()) {
            _ if by_kind.is_some() => match by_kind.as_ref().map(Result::as_ref) {
                Some(Err(r)) => Err(*r),
                _ => self.body_of(&intent).map(|body| {
                    Taken::Form(Act {
                        id: id.counter(),
                        cause: Cause::Intent(id),
                        actor,
                        body,
                        candidates: Vec::new(),
                        recheck: None,
                        pinned: None,
                        spot: None,
                    })
                }),
            },
            (Some(a), _, _, _) => a.map(Taken::Form),
            (None, Some(m), _, _) => m.map(Taken::Move),
            // The engine's own acts (C2): activities, offers and carrying, by verb.
            (None, None, Some(v), _) => self.body_of(&intent).map(|body| {
                Taken::Engine(engine::Act {
                    id,
                    soul: match actor {
                        Actor::Soul(s) => s,
                        _ => body,
                    },
                    body,
                    verb: v,
                    target: match &intent.target {
                        Some(Target::Node(n)) => Some(*n),
                        _ => None,
                    },
                    params: intent.parameters.clone(),
                })
            }),
            // An edit (G1b): checked off the clock thread, committed at a tick through `sim::edit`.
            (None, None, None, Ok(Kind::Edit)) => {
                match (self.editing, edit::wire::asked(&intent.parameters)) {
                    (false, _) => Err("edit.not-the-creator"),
                    (true, Ok(edit::wire::Asked::Undo)) => Ok(Taken::Undo(false, None)),
                    (true, Ok(edit::wire::Asked::Redo)) => Ok(Taken::Undo(true, None)),
                    (true, Ok(edit::wire::Asked::UndoOf(f))) => Ok(Taken::Undo(false, Some(f))),
                    (true, Ok(edit::wire::Asked::RedoOf(f))) => Ok(Taken::Undo(true, Some(f))),
                    (true, Ok(edit::wire::Asked::Batch(_, step))) => {
                        match edit::wire::edit_of(&intent, id) {
                            Some(edit) => {
                                named_step = step;
                                let stood = edit::wire::stood(&intent.parameters);
                                let through = edit::Through {
                                    ops: edit::wire::through(&intent.parameters)
                                        .unwrap_or_default(),
                                    sent: edit.ops.len() as u64,
                                };
                                Ok(Taken::Edit(Sent {
                                    edit,
                                    stood: stood.unwrap_or_default(),
                                    through,
                                }))
                            }
                            None => Err("intent.not-an-edit"),
                        }
                    }
                    // The questions were answered as they came (#8862, #11555).
                    (
                        true,
                        Ok(edit::wire::Asked::Kept(_) | edit::wire::Asked::Try(..)) | Err(_),
                    ) => Err("intent.not-an-edit"),
                }
            }
            // A Soul puts its held thing down (E4, #3604): checked off the clock thread, committed at a tick.
            (None, None, None, _) if intent.verb.as_str() == crate::setdown::VERB => {
                match (self.edits.is_some(), self.body_of(&intent)) {
                    (false, _) => Err("setdown-off"),
                    (true, Err(e)) => Err(e),
                    (true, Ok(body)) => {
                        // #8906: where its ride has it is read by the clock, not at a tick the world owes.
                        let clock = self.opened(now);
                        let planned = self.replica.version();
                        // Whose Soul the body is, as whose a thing is asks it, also when the creator drives it.
                        let soul = self.soul_of(actor, body);
                        crate::setdown::read(&intent, id, body, planned, (now, clock))
                            .map(|a| Taken::SetDown(crate::setdown::Ask { soul, ..a }))
                    }
                }
            }
            (None, None, None, _) => self.body_of(&intent).and_then(|body| {
                act_of(&intent, body, id.counter(), Cause::Intent(id)).map(Taken::Form)
            }),
        };
        let taken = match taken {
            Ok(t) => t,
            Err(reason) => {
                let a = self.refusal(actor, sequence, reason);
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    Some(value),
                    &a,
                    (vec![reply], stamps),
                );
            }
        };
        let form_args = if matches!(&taken, Taken::Form(a) if self.bodies.is_some() && a.spot.is_none())
        {
            match thing_args(&value) {
                Ok(args) => args,
                Err(reason) => {
                    let a = self.refusal(actor, sequence, reason);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
        } else {
            acts::Args::default()
        };
        // #7246: a form's put that names a place, not a slot (a body's `put thing=.. at=..`), is the set-down E4
        // checks, taken here as `hands:set-down` is: the same check, the same commit, one receipt. A put is aimed only
        // at what its Soul may see: aimed at anything else it goes to its start, which answers for a thing not there.
        let set_down = match &taken {
            Taken::Form(a) if self.bodies.is_some() && a.spot.is_none() => {
                let tree = self.replica.tree();
                let by_soul = matches!(intent.actor, Actor::Soul(_));
                (a.candidates.first())
                    .filter(|c| !(by_soul && self.forms.hides_from(tree, c.this, a.body)))
                    .and_then(|c| (self.forms).set_down_of(tree, c.this, &c.form, &form_args))
            }
            _ => None,
        };
        let taken = match (set_down, taken) {
            (None, taken) => taken,
            (Some(Err(reason)), taken) => {
                // #9990: an argument left out is said with what it takes.
                let left_out = match &taken {
                    Taken::Form(f) if reason == "arg-missing" => f.candidates.first().map(|c| {
                        let (tree, bodies) = (self.replica.tree(), self.bodies.as_ref());
                        let act = (f.body, c.this, c.form.as_str());
                        let told = self.forms.put_left_out(tree, bodies, act, &form_args, now);
                        self.told(actor, sequence, f.body, &told)
                    }),
                    _ => None,
                };
                let a = left_out.unwrap_or_else(|| self.refusal(actor, sequence, reason));
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            (Some(Ok(_)), _) if self.edits.is_none() => {
                let a = self.refusal(actor, sequence, "setdown-off");
                return self.answered_as(
                    check,
                    key,
                    sequence,
                    None,
                    None,
                    &a,
                    (vec![reply], stamps),
                );
            }
            (Some(Ok((thing, word, anchor))), Taken::Form(a)) => {
                // #8906: where its ride has it is read by the clock, not at a tick the world owes.
                let clock = self.opened(now);
                Taken::SetDown(crate::setdown::Ask {
                    id,
                    soul: self.soul_of(intent.actor, a.body),
                    body: a.body,
                    thing,
                    word,
                    anchor,
                    facing: replica::kinds::place::Facing::AsItWas,
                    planned: self.replica.version(),
                    at: now,
                    clock,
                })
            }
            (Some(Ok(_)), taken) => taken,
        };
        if unnamed {
            let a = self.refusal(actor, sequence, TEXT_NOT_A_NAME);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        let body = match &taken {
            Taken::Form(a) => a.body,
            Taken::Move(m) => m.body,
            // An edit drives no body: its deadline is kept under its actor.
            Taken::Edit(e) => match e.actor {
                Actor::Soul(a) | Actor::Creator(a) => a,
                Actor::World => self.zone,
            },
            Taken::Undo(..) => match actor {
                Actor::Soul(a) | Actor::Creator(a) => a,
                Actor::World => self.zone,
            },
            Taken::Engine(a) => a.body,
            Taken::SetDown(a) => a.body,
        };
        // #3700: a private thing is its owner's alone, whatever reaches it: a bare sit or lie, a fixture's seat, an
        // engine act (a lift's thing too) or a form. Checked once here, on the intent's target, before any dispatch.
        // A walk up to it uses nothing, an edit is the creator's, and letting go is nobody's to forbid. One's own body
        // and what is in its hand are one's own, whoever's the place is.
        let uses = match &taken {
            Taken::Edit(_) => false,
            Taken::Move(m) if matches!(m.ask, replica::move_check::Ask::Walk { .. }) => false,
            taken => !self.lets_go(&intent, taken),
        };
        // #8901: a thing kept from the Soul in a closed container is answered as a thing not in the world, as a form's
        // is (#8878), on the paths that do not start in the form runner: a set-down, a put that names a place, an
        // engine act. Asked before whose a thing is: `object.private` would say it is there.
        if let Some(gone) = self.hidden_named(&taken) {
            let r = Refusal {
                name: "thing-missing",
                detail: acts::gone_words(gone),
            };
            let a = self.refused(actor, sequence, &r);
            return self.answered_as(check, key, sequence, None, None, &a, (vec![reply], stamps));
        }
        // #8920: hiding before privacy on every path. A private thing that is also kept from the Soul in a closed
        // container is never answered `object.private`, which would say it is there and somebody's. A form the runner
        // starts, a move and an engine act go on to their own hiding rule (the runner's and the walk's answer for a
        // thing not in the world; an engine act that reaches here lets go, which is never refused); any other path
        // answers here as for a thing not in the world.
        let mut private_leave = None;
        match self
            .private_to(&intent, &taken, actor, body)
            .filter(|_| uses)
        {
            None => {}
            Some(Private::Hidden(gone)) => {
                let own_rule = match &taken {
                    Taken::Form(a) => self.bodies.is_some() && a.spot.is_none(),
                    Taken::Move(_) | Taken::Engine(_) => true,
                    _ => false,
                };
                if !own_rule {
                    let r = Refusal {
                        name: "thing-missing",
                        detail: acts::gone_words(gone),
                    };
                    let a = self.refused(actor, sequence, &r);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
            Some(Private::Seen(words)) => {
                // Access to a plan can change after joining. A Soul still owns its
                // departure. A generic reopened request has no proof of which join
                // was meant. Parked departures resume from their own rows instead.
                if let (Actor::Soul(_), Taken::Engine(a), None) = (actor, &taken, reopened)
                    && let Some(join) = self.engine.as_ref().and_then(|e| e.leave_join(a))
                {
                    private_leave = Some(Box::new(join));
                } else {
                    let r = Refusal {
                        name: "object.private",
                        detail: words,
                    };
                    let a = self.refused(actor, sequence, &r);
                    return self.answered_as(
                        check,
                        key,
                        sequence,
                        None,
                        None,
                        &a,
                        (vec![reply], stamps),
                    );
                }
            }
        }
        if reopened.is_none() {
            self.next_intent += 1;
        }
        // #8271: a check-only edit leaves no input record either.
        // The recorder's input (K12): the intent by id and verb; its words, were there any, by reference only.
        if !check {
            self.inputs.push(Input::Intent {
                id,
                soul: body,
                verb: intent.verb.clone(),
                words: None,
            });
        }
        // A creator's edit, undo or redo is answered while its creator still waits (#6285, [`EDIT_ANSWERED_WITHIN`]).
        // A bulk edit (over the agents' frame limit, a landform) is waited for 120 s: it keeps the act's deadline.
        let edit =
            matches!(&taken, Taken::Edit(_) | Taken::Undo(..)) && bytes.len() as u64 <= INTENT_MOST;
        let due = intent.expiry.min(
            self.opened(now)
                .saturating_add(open_for(edit, self.deadline)),
        );
        // (`opened` records this tick's `Late` input once, at its first call: here, after the intent's own, unless a
        // set-down's or a form's intake read the clock above (#8906), which puts it before. A live run and its replay
        // take the same path, so they record the same order.)
        self.deadlines.open(body, id, due);
        self.in_flight.insert((key.clone(), sequence), id);
        if matches!(&taken, Taken::Engine(a) if matches!(a.verb, engine::Verb::SetDown | engine::Verb::Put))
        {
            let context = SetDownAnswer {
                id,
                key: key.clone(),
                actor,
                sequence,
            };
            self.pending_setdowns.insert(id, context.clone());
            self.new_setdown_answers.push(context);
        } else if !check {
            // #8311: kept until it is answered, so a restart before then knows its id.
            self.opened.insert(
                id,
                Reopened {
                    id,
                    key: key.clone(),
                    sequence,
                    expiry: intent.expiry,
                    digest: replica::ids::sha256(bytes),
                },
            );
            self.new_opened.push(id);
        }
        self.reopening = None;
        let untold =
            matches!(&taken, Taken::Engine(a) if a.verb == engine::Verb::SetDown).then_some(due);
        let unheard = matches!(&taken, Taken::Move(_));
        if let Some((build, name)) = named_step {
            self.steps.insert(id, sim::edit::undo::Step { build, name });
        }
        self.open.insert(
            id,
            Open {
                private_leave,
                actor,
                key,
                sequence,
                body,
                expiry: intent.expiry,
                intent: value,
                waiters: vec![reply],
                stamps,
                check,
                untold,
                unheard,
            },
        );
        // #5373: a loaded carrier's walk that names its crew is kept until it starts, to lead the crew.
        if let (Taken::Move(m), Some(e)) = (&taken, self.engine.as_mut()) {
            e.mark_walk(id, m.body, &intent.parameters);
        }
        // Moving-group rule 3: a walk's parameter 3, a carry's heading at its goal (`[x, z]`), kept until it starts.
        if let (Taken::Move(_), Some(Value::Array(h))) = (&taken, intent.parameters.get(&3))
            && let [Some(x), Some(z)] = [
                h.first().and_then(acts::int_of),
                h.get(1).and_then(acts::int_of),
            ]
            && h.len() == 2
        {
            self.headings.insert(id, [x, z]);
        }
        match taken {
            // A move aimed at a described spot (E2) is resolved by a checker even with bodies, and bound at commit.
            Taken::Form(act) if self.bodies.is_none() || act.spot.is_some() => {
                if let Some(m) = &self.measures {
                    m.to_check(id.counter(), stamps.0[1]);
                }
                // #8822: in lockstep, checked on the copy out now, which every lockstep tick waits for before it runs
                // (the live version as the tick began): never on this tick's, published (6) while a thread may or
                // may not have taken it yet.
                let mut act = act;
                if self.lockstep {
                    act.pinned = Some(checkers::Pinned(self.publisher.latest()));
                }
                // Counted once a checker can answer it (#8788): a pool with no thread left takes nothing.
                if self.acts.send(act).is_ok() {
                    self.outstanding += 1;
                }
            }
            Taken::Move(m) => self.moving.push((id, m)),
            // With bodies, a form's act goes to the form runner at the next tick (C2), not to the checkers.
            Taken::Form(act) => {
                if let Some(Ok(ranks)) = by_kind.take() {
                    self.by_kind.insert(id, (ranks, intent.clone()));
                }
                let i = acts::intent(id, intent.expiry, actor, bytes);
                self.forming.push((id, act, i, form_args));
            }
            Taken::Engine(a) => self.engine_acts.push(a),
            // #10197: who asks is looked at before the line, as for a check-only edit: a creator or a creator's helper.
            Taken::Edit(_) | Taken::Undo(..) if !matches!(actor, Actor::Creator(_)) => {
                // In the checker's words.
                let detail = match &taken {
                    Taken::Undo(..) => "only the world's creator undoes",
                    _ => "only the world's creator edits it, or a claim's helper under that claim",
                };
                let r = Refused {
                    op: None,
                    name: "edit.not-the-creator",
                    detail: detail.into(),
                };
                self.end(id, |c| c.edit_refusal(actor, sequence, &r));
            }
            // #5216: the checker's line has its own limit; past it an edit, an undo or a redo is refused by name, never
            // left to wait. Nothing of it is kept, so it is sent again as it was.
            Taken::Edit(_) | Taken::Undo(..)
                if self.edits.as_ref().is_some_and(EditQueue::full) =>
            {
                measures::EDIT_CHECKS.refused();
                let r = Refused {
                    op: None,
                    name: EDIT_BUSY,
                    detail: format!(
                        "{EDITS_WAITING_MOST} edits or undos are waiting to be checked: send it again"
                    ),
                };
                self.end(id, |c| c.edit_refusal(actor, sequence, &r));
            }
            Taken::Edit(e) => match reserve_edit(
                &e,
                self.lineage,
                &mut self.next_intent,
                self.edits.as_ref().map_or(0, |q| {
                    buildsafe::parts_ids(&e, &q.parts, self.replica.tree())
                        .saturating_add(crate::edit_joins::live_joint_ids(&e, &self.replica))
                }),
            ) {
                Ok(reserved) => {
                    let (e, end) = (Arc::new(e), self.next_intent);
                    let job = CheckJob::Edit(id, Arc::clone(&e), reserved.clone(), end);
                    self.ask_edit(job, id, Some((e, reserved, end)), (actor, sequence));
                }
                Err(r) => self.end(id, |c| c.edit_refusal(actor, sequence, &r)),
            },
            // Previewed on the history here (lookups only), judged and mapped off the clock, written at a tick.
            Taken::Undo(redo, of) => {
                let world = edit::World {
                    creator: match actor {
                        Actor::Creator(c) => c,
                        _ => self.zone,
                    },
                    kinds: BTreeMap::new(),
                };
                let history = &self.history;
                let would = history.preview(redo, of, &self.replica, &world, actor, now);
                let open = |w: &sim::edit::undo::Preview| {
                    let tree = self.replica.tree();
                    self.closed.open_to_operator(actor, tree, &w.effects, true)
                };
                match would.and_then(|w| open(&w).map(|()| w)) {
                    Ok(would) => {
                        let job = CheckJob::Undo(Box::new((id, actor, redo, would)));
                        self.ask_edit(job, id, None, (actor, sequence));
                    }
                    Err(r) => self.end(id, |c| c.edit_refusal(actor, sequence, &r)),
                }
            }
            Taken::SetDown(a) => self.plan_set_down(a, (0, false), (actor, sequence)),
        }
    }
}
