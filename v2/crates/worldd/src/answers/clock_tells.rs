//! What the clock tells a body and those near it.

use super::*;

impl Clock {
    /// G2 (0.133, from #3998): a Soul's look put on its default body, one write of [`skills::wear::LOOK`] by the
    /// body, answered with a receipt after its tick's sync, as a describe is. Refused `look.wears-body` while it wears
    /// a hash, `look.worn` when it already carries these params, `look.malformed` for anything but one JSON object of
    /// at most 2 KiB.
    pub(super) fn look(
        &mut self,
        intent: &Intent,
        key: Vec<u8>,
        (reply, stamps): (Reply, Stamps),
        now: Micros,
    ) {
        let (actor, sequence) = (intent.actor, intent.sequence);
        let value = intent.to_value();
        let written = (|| {
            let params = skills::wear::look_params(&intent.parameters)?;
            if expired(intent.expiry, now) {
                return Err("intent.expired");
            }
            let body = self.body_of(intent)?;
            let tree = self.replica.tree();
            let node = tree.handle(body).and_then(|h| tree.node(h));
            match skills::wear::look(node.ok_or("intent.no-body")?.fields(), params) {
                skills::wear::Look::WearsBody => return Err("look.wears-body"),
                skills::wear::Look::Worn => return Err("look.worn"),
                skills::wear::Look::Write => {}
            }
            // The world reads the look's height (#7427): the body's standing reach follows it from this write on.
            let build = skills::wear::look_build(params);
            if let Some(b) = &self.bodies {
                b.check_height(body, build).map_err(|r| r.name)?;
                // A new height never shrinks a body under a hold it keeps or a part it plays (leave is always accepted).
                if b.height_changes(body, build)
                    && self
                        .engine
                        .as_ref()
                        .is_some_and(|e| e.takes_part(tree, body))
                {
                    return Err("body-change-in-use");
                }
            }
            let id = Id::new(self.lineage, self.next_intent).ok_or("intent.ids-exhausted")?;
            let env = words::envelope(self.replica.version(), now, id, actor, body);
            let effect = Effect {
                envelope: Envelope {
                    audience: Audience::Everyone,
                    ..env
                },
                body: Body::Changes(vec![ChangeRec {
                    change: skills::wear::look_change(body, params),
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            self.write_all(vec![effect]).map_err(|r| r.name)?;
            if let Some(b) = &mut self.bodies {
                // Checked above, on this same thread, before the write.
                let _ = b.admit_height(body, build);
            }
            Ok(id)
        })();
        let a = match written {
            Ok(id) => {
                self.next_intent += 1;
                Answer::Receipt {
                    actor,
                    sequence,
                    intent: id,
                    entries: self.receipts.entries(id).to_vec(),
                    names: BTreeMap::new(),
                }
            }
            Err(r) => self.refusal(actor, sequence, r),
        };
        let id = written.ok();
        self.answered(key, sequence, id, Some(value), &a, (vec![reply], stamps));
    }

    /// B15's existing hash-only record, checked off-clock and committed without mutating refused actors.
    pub(super) fn wear(
        &mut self,
        intent: &Intent,
        key: Vec<u8>,
        (reply, stamps): (Reply, Stamps),
        now: Micros,
    ) {
        let (actor, sequence) = (intent.actor, intent.sequence);
        let preset = match (&self.wear, skills::wear::asked(&intent.parameters)) {
            (None, _) => Err("wear.off"),
            (Some(w), Some(name)) => w.catalogue.find(&name).cloned().ok_or("body-unknown"),
            _ => Err("body-unknown"),
        };
        let mut logged = intent.clone();
        logged.parameters.clear();
        if let Ok(p) = &preset {
            logged.parameters.insert(1, Value::Bytes(p.hash.to_vec()));
        } else {
            logged.parameters.remove(&1);
        }
        let value = logged.to_value();
        let prepared = preset.and_then(|preset| {
            if expired(intent.expiry, now) {
                return Err("intent.expired");
            }
            let body = self.body_of(intent)?;
            let record = wear_record(&self.replica, body)?;
            let w = self.wear.as_ref().ok_or("wear.off")?;
            let old = skills::wear::built(Some(&w.catalogue), &record.fields)?;
            let b = self.bodies.as_ref().ok_or("intent.no-body")?;
            let basis = b.wear_basis(body).map_err(|r| r.name)?;
            if basis.build != old {
                return Err("body-change-stale");
            }
            b.town
                .surfaces_for(preset.build.size)
                .ok_or("body-class-unprepared")?;
            let id = Id::new(self.lineage, self.next_intent).ok_or("intent.ids-exhausted")?;
            Ok(WearRequest {
                id,
                version: self.replica.version(),
                ground: b.town.ground,
                map: Arc::clone(&b.form_map),
                surfaces: b.town.basis(),
                basis,
                record,
                preset,
            })
        });
        let request = match prepared {
            Ok(r) => r,
            Err(reason) => {
                let answer = self.refusal(actor, sequence, reason);
                return self.answered(
                    key,
                    sequence,
                    None,
                    Some(value),
                    &answer,
                    (vec![reply], stamps),
                );
            }
        };
        let id = request.id;
        let body = request.basis.moved.id;
        self.next_intent += 1;
        let due = intent
            .expiry
            .min(self.opened(now).saturating_add(self.deadline));
        self.deadlines.open(body, id, due);
        self.inputs.push(Input::Intent {
            id,
            soul: body,
            verb: intent.verb.clone(),
            words: None,
        });
        self.in_flight.insert((key.clone(), sequence), id);
        self.open.insert(
            id,
            Open {
                private_leave: None,
                actor,
                key,
                sequence,
                body,
                expiry: intent.expiry,
                intent: value,
                waiters: vec![reply],
                stamps,
                check: false,
                untold: None,
                unheard: false,
            },
        );
        if let Some(tx) = &self.edits
            && tx.send(CheckJob::Wear(Box::new(request))).is_ok()
        {
            self.edit_job_out();
        } else {
            self.end(id, |c| c.refusal(actor, sequence, "size-not-checked"));
        }
    }

    pub(super) fn wears(&mut self, now: Micros) {
        for (request, checked) in std::mem::take(&mut self.worn) {
            let id = request.id;
            let Some(open) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence) = (open.actor, open.sequence);
            let result = checked.and_then(|moved| {
                let error = |name| Refusal {
                    name,
                    detail: String::new(),
                };
                if expired(open.expiry, now) {
                    return Err(error("intent.expired"));
                }
                if wear_record(&self.replica, request.basis.moved.id).map_err(error)?
                    != request.record
                {
                    return Err(error("body-change-stale"));
                }
                let bodies = self
                    .bodies
                    .as_mut()
                    .ok_or_else(|| error("intent.no-body"))?;
                if !Arc::ptr_eq(&bodies.form_map, &request.map) {
                    return Err(error("body-change-stale"));
                }
                bodies.wear_basis(request.basis.moved.id)?;
                shut_in(&bodies.town, &request)?;
                let effect = Effect {
                    envelope: words::envelope(
                        self.replica.version(),
                        now,
                        id,
                        actor,
                        request.basis.moved.id,
                    ),
                    body: Body::Changes(vec![ChangeRec {
                        change: skills::wear::change(request.basis.moved.id, &request.preset.hash),
                        rest: Rest::new(),
                    }]),
                    events: None,
                    rest: Rest::new(),
                };
                let live = &mut self.replica;
                bodies.commit_wear(&request.basis, request.preset.build, moved, || {
                    sim::commit::write(live, &[effect])
                })
            });
            match result {
                Ok(part) => {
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
                Err(r) => self.end(id, |c| c.refused(actor, sequence, &r)),
            }
        }
    }

    /// Refuses a join whose parameters name a body this world cannot give it ([`JOIN_BODY`]).
    pub(super) fn asked_body(&self, join: &BTreeMap<u64, Value>) -> Result<(), &'static str> {
        let town = self.bodies.as_ref().map(|b| &b.town);
        worn::asked_body(&worn::Known {
            join: Some(join),
            paired: None,
            wearing: self.wear.as_ref(),
            fits: &|build| town.is_some_and(|t| t.surfaces_for(build.size).is_some()),
        })
        .map(|_| ())
    }

    /// The body an intent drives: with joins (C3), a Soul's born body, else as [`body_of`] says.
    /// Whether the intent's target, or a lift's thing, is private to someone other than its Soul (#3700): a Soul
    /// actor is its own Soul; a body driven by the creator counts as the Soul it is linked to by `souls:body-of`.
    /// The Soul an act of `actor` on `body` is for: the actor's own, else the Soul whose body it is.
    pub(super) fn soul_of(&self, actor: Actor, body: Id) -> Id {
        let tree = self.replica.tree();
        match actor {
            Actor::Soul(s) => s,
            _ => tree
                .links_at(body)
                .iter()
                .find(|e| replica::world_model::plain(tree.ty(e).as_str()) == "souls:body-of")
                .map_or(body, |e| e.other),
        }
    }

    /// Whether a thing `intent` uses (its target, and what a crew's step names: [`Clock::crew_step`]) is private to
    /// someone other than its Soul (#3700; `body` and what it holds are its own),
    /// and (#8920) whether the Soul sees it: [`Private::Hidden`] when every such thing is kept from a Soul's body in a
    /// closed container, by the one rule every act asks ([`acts::Acts::hides_from`]).
    pub(super) fn private_to(
        &self,
        intent: &Intent,
        taken: &Taken,
        actor: Actor,
        body: Id,
    ) -> Option<Private> {
        let tree = self.replica.tree();
        let step = match taken {
            Taken::Engine(a) => self.crew_step(tree, a),
            _ => None,
        };
        let target = match &intent.target {
            Some(Target::Node(n)) => vec![*n],
            _ => Vec::new(),
        };
        let (names, crew, joins) = step.unwrap_or((target, Vec::new(), None));
        // A crew that the owner is in now has the owner's yes.
        let souls = std::iter::once(self.soul_of(actor, body)).chain(crew);
        let souls: Vec<Id> = souls.collect();
        let by_soul = matches!(actor, Actor::Soul(_));
        let mut hidden = None;
        for n in names {
            // (what else than let go of it a form does with a thing in the hand, the forms ask)
            let own = replica::who_may::in_hand(tree, n, body);
            let whose = |s: &Id| match *s == souls[0] {
                true => replica::who_may::kept_from(tree, n, (*s, body)),
                false => replica::who_may::private_to(tree, n, *s),
            };
            if own || souls.iter().any(|s| whose(s).is_none()) {
                continue;
            }
            if !(by_soul && self.forms.hides_from(tree, n, body)) {
                let marks = replica::who_may::ownership(tree, n);
                let words = match (joins, whose(&souls[0]), marks) {
                    (Some(joins), Some(words), Some((owner, _, marked))) => {
                        let of_a_soul = matches!(owner, Some(replica::who_may::Owner::Soul(_)));
                        crew_words(marked, &words, of_a_soul, joins)
                    }
                    _ => String::new(),
                };
                return Some(Private::Seen(words));
            }
            hidden.get_or_insert(n);
        }
        hidden.map(Private::Hidden)
    }

    /// Whether `taken` only lets go of something or leaves it: never refused for whose a thing is, whatever marks it or
    /// the place has got since. A rise, whatever it is aimed at; a set-down of what is in the hand, aimed at that thing
    /// or at the asker's own body; a form that leaves or puts down ([`sim::forms::lets_go`]). An engine act that lets go
    /// ([`engine::Verb::lets_go`]) names nothing to ask about, and an activity's leave has its own way, by its join.
    pub(super) fn lets_go(&self, intent: &Intent, taken: &Taken) -> bool {
        let tree = self.replica.tree();
        match taken {
            Taken::Move(m) => m.ask == replica::move_check::Ask::Rise,
            Taken::SetDown(a) => match intent.target {
                Some(Target::Node(n)) => {
                    n == a.body || n == a.thing && replica::who_may::in_hand(tree, n, a.body)
                }
                _ => false,
            },
            Taken::Form(a) => {
                !a.candidates.is_empty()
                    && (a.candidates.iter())
                        .all(|c| self.forms.lets_go(tree, c.this, a.body, &c.form))
            }
            // (an engine act that lets go names nothing: [`Clock::crew_step`])
            Taken::Engine(_) | Taken::Edit(_) | Taken::Undo(..) => false,
        }
    }

    /// What engine act `a` uses, for whose a thing is: what its parameters name, then the crew (the load of a lift or a
    /// take; a put's place and the parts it joins; the part raised and the bay it is raised into; a goal's site and
    /// load), by the one list [`engine::Act::named`] keeps for the hiding rule. What a crew itself holds is not asked of
    /// its members, but to put it in for good: one whose owner has left the crew is set down, not built in. One that
    /// only lets go ([`engine::Verb::lets_go`]) of what its asker has a part in names nothing: that is always allowed,
    /// whoever's the place. With it the Souls who are in the crew now, when the asker is, and for a crew's step how its
    /// owner can join. `None` for any other act, a leave among them ([`engine::Engine::leave_join`]).
    fn crew_step(
        &self,
        tree: &replica::tree::Tree,
        a: &engine::Act,
    ) -> Option<(Vec<Id>, Vec<Id>, Option<Joins>)> {
        use engine::Verb;
        let uses = matches!(
            a.verb,
            Verb::Lift | Verb::Take | Verb::Put | Verb::Raise | Verb::Goal
        );
        if !(uses || a.verb.lets_go()) {
            return None;
        }
        let e = self.engine.as_ref()?;
        let held = a
            .target
            .and_then(|crew| e.held_by_crew_of(tree, crew, a.body));
        let crew = a.target.filter(|_| held.is_some());
        let load =
            crew.and_then(|crew| crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT));
        let (mut names, aimed) = a.named(held.as_deref(), self.has_part(tree, a));
        names.extend(load.filter(|_| a.verb == Verb::Put));
        names.extend(aimed);
        let souls = crew.map_or(Vec::new(), |crew| e.souls_in(crew));
        let alone = matches!(a.verb, Verb::Decline | Verb::Land | Verb::Stop);
        let joins = match a.verb {
            _ if load.is_some() => Joins::OnceDown,
            Verb::Lift | Verb::Take | Verb::Raise => Joins::Taking,
            _ => Joins::Now,
        };
        Some((names, souls, (!alone).then_some(joins)))
    }

    /// Whether the asker of engine act `a` has a part in what it is aimed at ([`engine::Engine::has_part_in`]), or is
    /// aboard the carrier it steers, lands or stops.
    fn has_part(&self, tree: &replica::tree::Tree, a: &engine::Act) -> bool {
        let part = self.engine.as_ref().is_none_or(|e| e.has_part_in(tree, a));
        let steers = matches!(
            a.verb,
            engine::Verb::Steer | engine::Verb::Land | engine::Verb::Stop
        );
        part || steers
            && self.bodies.as_ref().is_some_and(|b| {
                b.slots
                    .seated()
                    .iter()
                    .any(|&(body, thing, _)| body == a.body && Some(thing) == a.target)
            })
    }

    /// #8901: the first thing `taken` names that is not in the world its body's Soul sees: one a closed container
    /// keeps from it by the one rule every act asks ([`acts::Acts::hides_from`]), or one not in the tree, so the two
    /// are told alike. A set-down's place word's thing and the thing it faces ([`crate::setdown::Ask::named`]; what it
    /// puts is in its own hand, never hidden from it), and an engine act's ([`Clock::hidden_acted`]).
    pub(super) fn hidden_named(&self, taken: &Taken) -> Option<Id> {
        match taken {
            Taken::SetDown(a) => self.first_hidden(
                self.replica.tree(),
                a.body,
                a.named().into_iter().flatten(),
                None,
            ),
            Taken::Engine(a) => self.hidden_acted(self.replica.tree(), a, true),
            _ => None,
        }
    }

    /// The first thing engine act `a` names that is not in the world its body's Soul sees ([`Clock::hidden_named`]),
    /// of those [`engine::Act::named`] lists: a lift's, a take's or a goal's crew and load, and a goal's bay; the place
    /// an activity is proposed or offered at; and (#8920) the activity joined or started, the offer accepted, where a
    /// part is put and what it joins, the part raised, and a part lowered or unseated that its crew does not hold yet.
    /// Leaving, declining, a crew's set-down, and a holder's lower or unseat of the part its crew holds are never
    /// asked: a Soul may always let go. Asked at intake and again each time the act runs (#8921): a held act run
    /// again, a lift whose way came back.
    ///
    /// #8969: a leave, a decline, a crew's set-down and turn, and a carrier's steering are asked of one who has no part
    /// in what they aim at (no member, not asked, not aboard), at `intake` only: such a Soul holds nothing there, and
    /// a hidden thing answers it as one that never was. One with a part in it is never asked, nor is an act that runs
    /// again (its asker may have let go since).
    ///
    /// #9223: asked of `tree`, the world the act itself reads: as it runs, with what its tick has written so far, so a
    /// thing shut away in that tick is not judged where it was put.
    pub(super) fn hidden_acted(
        &self,
        tree: &replica::tree::Tree,
        a: &engine::Act,
        intake: bool,
    ) -> Option<Id> {
        let held = a.target.and_then(|crew| {
            self.engine
                .as_ref()
                .and_then(|e| e.held_by_crew_of(tree, crew, a.body))
        });
        let part = self.has_part(tree, a);
        let (given, aimed) = a.named(held.as_deref(), !intake || part);
        // The engine's own answer comes first for an activity or an offer it knows that has no node: an open offer
        // without one, or one ended with its withdrawn kind (`kind-withdrawn`, a fact its Soul needs). One with a node
        // is asked the hiding rule first, and an id nothing knows is a thing not in the world.
        // #8969: an offer with no node is where it was made, and the rule is asked of that place; one ended with its
        // kind is not there for a body it never asked. A join and a start are of activities, which have nodes.
        let aimed = aimed.filter(|t| {
            let known = tree.handle(*t).is_none()
                && self.engine.as_ref().is_some_and(|e| e.knows_activity(*t));
            if !known {
                return true;
            }
            if matches!(a.verb, engine::Verb::Join | engine::Verb::Start) {
                return false;
            }
            let at = self.engine.as_ref().and_then(|e| e.offered_at(*t));
            match at {
                Some(place) => {
                    tree.handle(place).is_none() || self.forms.hides_from(tree, place, a.body)
                }
                None => !part,
            }
        });
        self.first_hidden(tree, a.body, given, aimed)
    }

    /// #8920: the load of prepared lift or take `m` when it is not in the world its asker's Soul sees: shut away in a
    /// closed container, or gone, while the walkers' maps were prepared. Asked just before its commit.
    pub(super) fn hidden_prepared(&self, m: &crate::assembly::Ready) -> Option<Id> {
        let load = self.engine.as_ref()?.prepared_load(m)?;
        let body = self.open.get(&m.answer_intent()?)?.body;
        self.first_hidden(self.replica.tree(), body, [load], None)
    }

    /// The refusal of prepared lift `m` whose load is private by now to somebody who is not in its crew, as the intake
    /// refuses it.
    pub(super) fn private_prepared(&self, m: &crate::assembly::Ready) -> Option<Refusal> {
        if m.step != crate::assembly::Step::GenericLift {
            return None;
        }
        let e = self.engine.as_ref()?;
        let load = e.prepared_load(m)?;
        let open = self.open.get(&m.answer_intent()?)?;
        let tree = self.replica.tree();
        let words = |s: Id| replica::who_may::private_to(tree, load, s);
        let whose = words(self.soul_of(open.actor, open.body))?;
        if e.souls_in(m.activity)
            .into_iter()
            .any(|s| words(s).is_none())
        {
            return None;
        }
        let (owner, _, marked) = replica::who_may::ownership(tree, load)?;
        let of_a_soul = matches!(owner, Some(replica::who_may::Owner::Soul(_)));
        Some(Refusal {
            name: "object.private",
            detail: crew_words(marked, &whose, of_a_soul, Joins::Taking),
        })
    }

    /// The first of `given`, then `aimed`, not in the tree or kept from the Soul of `body` in a closed container.
    pub(super) fn first_hidden(
        &self,
        tree: &replica::tree::Tree,
        body: Id,
        given: impl IntoIterator<Item = Id>,
        aimed: Option<Id>,
    ) -> Option<Id> {
        let gone = |t: &Id| tree.handle(*t).is_none() || self.forms.hides_from(tree, *t, body);
        given.into_iter().find(gone).or(aimed.filter(gone))
    }

    /// A line said to a Soul by name turns that Soul's body to who speaks (#12088), but one in the middle of an act.
    pub(super) fn said_to(&mut self, intent: &Intent, value: &Value) {
        let (Ok(speaker), Some(to)) = (self.body_of(intent), words::addressee(value)) else {
            return;
        };
        if let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_ref())
            && !self.forms.acting(to)
        {
            e.spoken_to(self.replica.tree(), &b.runner.controller, (speaker, to));
        }
    }

    pub(super) fn body_of(&self, intent: &Intent) -> Result<Id, &'static str> {
        match (intent.actor, &self.life) {
            (Actor::Soul(s), Some(l)) => l.life.body_of(s).ok_or("intent.no-body"),
            _ => body_of(intent),
        }
    }

    /// Whether anything `actor` sent waits here for its Soul's birth.
    pub(super) fn waits_for_birth(&self, actor: Actor) -> bool {
        let Actor::Soul(soul) = actor else {
            return false;
        };
        (self.life.as_ref()).is_some_and(|l| l.unborn.iter().any(|h| h.0 == soul))
    }

    /// The Soul of `intent` when it has no body here yet (C3). A body the log has for it (its `souls:body-of` link,
    /// after a restart) is taken back first.
    pub(super) fn unborn(&mut self, intent: &Intent) -> Option<Id> {
        let Actor::Soul(soul) = intent.actor else {
            return None;
        };
        let l = self.life.as_mut()?;
        if l.life.body_of(soul).is_some() {
            return None;
        }
        (!takes_back(&mut l.life, self.replica.tree(), soul)).then_some(soul)
    }

    /// #3784: each embodied Soul's wind-down word, compared with what the gateways were last told; only a change is
    /// sent, as one frame ([`states_frame`]), to every gateway connection still open. A Soul now awake, or gone, is
    /// told `awake`.
    pub(super) fn tell_states(&mut self) {
        let (Some(l), Some(b)) = (self.life.as_ref(), self.bodies.as_ref()) else {
            return;
        };
        let mut now = BTreeMap::new();
        for (soul, body) in l.life.embodied() {
            let word = match b.wind.word(body) {
                Some(skills::wind_down::Word::Idle) => "idle",
                Some(skills::wind_down::Word::Zombie) => "zombie",
                Some(skills::wind_down::Word::Asleep) => "asleep",
                _ => continue,
            };
            now.insert(soul, word);
        }
        if now == self.states {
            return;
        }
        let mut changed: Vec<(Id, &'static str)> = now
            .iter()
            .filter(|(s, w)| self.states.get(s) != Some(w))
            .map(|(s, w)| (*s, *w))
            .collect();
        changed.extend(
            self.states
                .keys()
                .filter(|s| !now.contains_key(s))
                .map(|s| (*s, "awake")),
        );
        self.states = now;
        let frame = states_frame(&changed);
        self.states_to.retain(|r| r.send(frame.clone()).is_ok());
    }

    /// The directory's word, at a tick's start after its births (W11b): each Soul told of since the last tick that has
    /// a body here is retired when the directory retired it, or given its saved words when its body's differ, by an
    /// intent of its own taken as any intent is, under [`notice_key`]. A Soul with no body here is left alone. A Soul
    /// paired with a look whose body wears none yet (born before the line came) is given it by `life:look` (#7565).
    ///
    /// A body's words are compared as the store reads them, which is once they are on the disk (#4134): each Soul
    /// waits, a tick at a time, until the words queued when it was first put off (its own birth's name among them)
    /// are on the disk as the tick started, `durable`, rather than be given words it holds. Words queued later never
    /// hold it up, and a Soul told of later waits for its own.
    pub(super) fn notices(&mut self, now: Micros, durable: u64) {
        let told = std::mem::take(&mut self.told);
        let Some((d, reply)) = self.directory.as_ref().map(|(d, r)| (d.clone(), r.clone())) else {
            return;
        };
        if self.life.is_none() {
            return;
        }
        let queued = self.text.marks().0;
        let mut ready = Vec::new();
        for soul in told {
            let mark = *self.put_off.entry(soul).or_insert(queued);
            if mark <= durable {
                self.put_off.remove(&soul);
                ready.push(soul);
            } else {
                self.told.insert(soul);
            }
        }
        for soul in ready {
            let mut told: Vec<(&str, BTreeMap<u64, Value>)> = Vec::new();
            if d.retired.contains(&soul) {
                told.push((LEAVE, BTreeMap::new()));
            } else {
                if let Some(w) = d.words.get(&soul) {
                    let said = |n: &Option<Vec<u8>>| {
                        n.as_ref().map(|b| {
                            Value::Map(BTreeMap::from([(words::WORDS, Value::Bytes(b.clone()))]))
                        })
                    };
                    let p: BTreeMap<u64, Value> = [(1, said(&w.name)), (2, said(&w.description))]
                        .into_iter()
                        .filter_map(|(k, v)| Some((k, v?)))
                        .collect();
                    told.push((DESCRIBE, p));
                }
                // #7565: a Soul born before its paired look came takes it now, once, by the change its own `life:look`
                // makes; a body that wears a look or a preset already is left as it is.
                if let Some(look) = d.looks.get(&soul) {
                    told.push((
                        skills::wear::LOOK_VERB,
                        BTreeMap::from([(1, Value::Bytes(look.clone()))]),
                    ));
                }
            }
            for (verb, parameters) in told {
                self.notice(soul, verb, parameters, &d, &reply, now);
            }
        }
    }

    /// One word of the directory's for `soul`, taken as an intent of its own under [`notice_key`]; passed over when
    /// `soul` has no body here or its body already agrees.
    fn notice(
        &mut self,
        soul: Id,
        verb: &str,
        parameters: BTreeMap<u64, Value>,
        d: &Directory,
        reply: &Reply,
        now: Micros,
    ) {
        let Some(verb) = Name::new(verb) else {
            return;
        };
        let mut intent = Intent {
            actor: Actor::Soul(soul),
            verb,
            target: None,
            parameters,
            sequence: 0,
            basis: self.version(),
            expiry: now.saturating_add(self.deadline),
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        // Only a Soul with a body here (its link after a restart included); the directory never births one.
        if self.unborn(&intent).is_some() {
            return;
        }
        let body = self.life.as_ref().and_then(|l| l.life.body_of(soul));
        match intent.verb.as_str() {
            DESCRIBE => {
                if intent.parameters.is_empty()
                    || body.is_some_and(|b| self.says(b, &d.words[&soul]))
                {
                    return;
                }
            }
            skills::wear::LOOK_VERB => {
                // A body born by another first act than a join wears births.json's look for it, if any: the paired
                // look takes its place, as at a join.
                let births = self.wear.as_ref().and_then(|w| w.looks.get(&soul));
                let tree = self.replica.tree();
                let wears = body
                    .and_then(|b| tree.handle(b).and_then(|h| tree.node(h)))
                    .is_none_or(|n| {
                        let look = n.fields().get(&skills::wear::LOOK);
                        let from_births =
                            births.is_some_and(|b| look == Some(&Value::Bytes(b.clone())));
                        n.fields().contains_key(&skills::wear::BODY)
                            || look == intent.parameters.get(&1)
                            || (look.is_some() && !from_births)
                    });
                if wears {
                    return;
                }
            }
            _ => {}
        }
        let key = notice_key(soul);
        intent.sequence = self
            .sequences
            .kept()
            .find(|(k, _, _)| *k == key.as_slice())
            .map_or(1, |(_, last, _)| last + 1);
        let Ok(bytes) = encode(&intent.to_value()) else {
            return;
        };
        self.arrival_as(&bytes, Some(key), reply.clone(), Stamps::default(), now);
    }

    /// Whether `body`'s public name and description already read as the saved words `w` (a word not saved agrees).
    pub(super) fn says(&self, body: Id, w: &crate::directory::Words) -> bool {
        let tree = self.replica.tree();
        let Some(n) = tree.handle(body).and_then(|h| tree.node(h)) else {
            return false;
        };
        let reads = |field: u64, want: &Option<Vec<u8>>| {
            let Some(want) = want else { return true };
            let r = match n.fields().get(&field) {
                Some(Value::Map(m)) => m.get(&replica::audience::REFERENCE),
                _ => None,
            };
            r.and_then(|r| replica::effects::read_id(r).ok())
                .and_then(|r| self.text.read(r, &[]).ok())
                .is_some_and(|got| &got == want)
        };
        reads(words::NAME, &w.name) && reads(words::DESCRIPTION, &w.description)
    }

    /// `words`, a refusal's, with each of `bodies` they name called by the name everyone reads of it (#11564).
    pub(super) fn called(&self, mut words: String, bodies: impl Iterator<Item = Id>) -> String {
        let tree = self.replica.tree();
        for body in bodies {
            if !words.contains(&replica::world_model::show(body)) {
                continue;
            }
            let n = tree.handle(body).and_then(|h| tree.node(h));
            let name =
                n.and_then(|n| replica::audience::reference(n.fields().get(&crate::words::NAME)?));
            let name = name.and_then(|r| String::from_utf8(self.text.read(r, &[]).ok()?).ok());
            // A name that would read as more of the refusal than a name leaves the id.
            let fits = |n: &String| {
                let odd = |c: char| c.is_control() || ";:`".contains(c);
                !n.trim().is_empty() && n.chars().count() <= 60 && !n.contains(odd)
            };
            if let Some(name) = name.filter(fits) {
                words = crate::unstick::said_as(&words, body, name.trim());
            }
        }
        words
    }
}
