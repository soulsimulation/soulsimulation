//! A move asked of a body, from the ask to its start.

use super::*;

impl Bodies {
    /// Turns `body`, standing at `at`, to face `to` (both in its frame's axes); nothing when there is nowhere to face or
    /// it is already on it ([`sim::controller::facing_toward`]).
    pub(super) fn turn_to(&mut self, body: Id, at: Vec3, to: Option<Vec3>) {
        let Some(facing) = to.and_then(|to| sim::controller::facing_toward(at, to)) else {
            return;
        };
        let c = &mut self.runner.controller;
        if let Ok(d) = c.claim(body, &face_skill()) {
            let _ = c.set(body, d, Part::Facing(facing));
            let _ = c.release(body, d);
        }
    }

    /// The candidate intent `id` took when it started, its rank in its ranked list and its target, read once.
    pub fn took(&mut self, id: Id) -> Option<(usize, Option<Id>)> {
        self.took.remove(&id)
    }

    /// Starts one tick's moves, each for its intent, at body time: refused ones come back with their reason by name.
    /// A ranked list is bound first, the move taken is checked as a client checks it (`replica::move_check`), then
    /// started (C14). A walk starts now (its place and legs come from the planner, asked at its next body tick); a sit
    /// or a rise waits for its reach, and comes back from the first call after the planner found it (K18b).
    pub fn start(&mut self, asks: Vec<(Id, Asked)>) -> Vec<(Id, R<()>)> {
        self.start_with(None, asks, false)
    }

    /// How fast a walk, a jog and a run go in this world from now on (#8641): set once, at its start, before any walk or
    /// follow begins.
    pub fn set_paces(&mut self, paces: Paces) {
        self.orders.set_paces(&paces);
        self.paces = paces;
    }

    /// How fast a walk, a jog and a run go in this world.
    pub fn paces(&self) -> &Paces {
        &self.paces
    }

    /// Whether the world has paces that are not the engine's own, for everybody (#8641) or by a rule (#11543).
    pub(crate) fn own_paces(&self) -> bool {
        self.pace_rule.is_some() || self.paces != Paces::default()
    }

    /// #11543: asks the world's own rule, if it has one, how fast `body` goes on the walks of the act `id` that starts at
    /// `now` in `tree`: once, before the first of them is sent. What it says holds for that act alone, however often its
    /// walk is sent again ([`Bodies::pace`]); a walk the world itself sends has an id of its own and goes at the world's
    /// pace. A crew with its load is not asked for.
    pub(crate) fn ask_pace(
        &mut self,
        tree: &Tree,
        (id, body): (Id, Id),
        gait: Option<&str>,
        now: Micros,
    ) {
        let Some(rule) = &self.pace_rule else { return };
        let said = match self.laden.contains(&body) {
            true => None,
            false => {
                let hands = (self.runner.controller.claims(body))
                    .map(|c| sim::slots::hands::hands(c.family()))
                    .unwrap_or_default();
                rule.per_cent(&crate::addons::pace::asked(tree, body, &hands, gait, now))
            }
        };
        let live = self.live.get(&body).map(|(id, _)| *id);
        self.own_pace.keep((id, body), said, live);
    }

    /// The speed of a walk of `body` at `gait` for the act `id`, µm a second: its world's, as much faster or slower as a
    /// rule of the world's own said when the act started ([`Bodies::ask_pace`]), or the engine's own while the body
    /// carries a load with its crew. The room and the time a carry keeps are reckoned for that pace
    /// (`crate::engine::CREW_PACE`), so no world makes a loaded crew faster or slower (#8641). Every walk sent over the
    /// ground asks here.
    pub(crate) fn pace(&self, (id, body): (Id, Id), gait: Option<&str>) -> i64 {
        if self.laden.contains(&body) {
            return speed(gait);
        }
        let own = self.paces.speed(gait);
        let said = self.own_pace.of((id, body));
        said.map_or(own, |per_cent| crate::addons::pace::at(own, per_cent))
    }

    /// [`Bodies::start`] for a move the world sends inside a tick (a queue's take, the wind-down's, a follower's walk
    /// after its leader, one stood up as away): nothing else is committed with it, as with a place's own walk
    /// ([`Bodies::take_places`]). The sits and rises that wait are left to the tick's own commit
    /// ([`Bodies::start_committed_in`]), which reads the world and answers each.
    pub fn start_own(&mut self, asks: Vec<(Id, Asked)>) -> Vec<(Id, R<()>)> {
        self.start_asks(None, asks, false, false)
    }

    /// The world's commit of one tick's gateway moves (step 4, after the bodies stepped): as [`Bodies::start`], and
    /// the new walks' place questions go to the planner now, with the bodies as the tick left them (#4974): the next
    /// tick reads their place and legs, so each walk is planned and its act answered a tick after it starts, not two.
    /// Moves started inside a body step (the wind-down's walks) are asked with that step's own wants already.
    pub fn start_committed(&mut self, asks: Vec<(Id, Asked)>) -> Vec<(Id, R<()>)> {
        self.start_with(None, asks, true)
    }

    /// The walks about to start, by their intents, that each end at this point of a floor (µm, its frame) and not at the
    /// thing they name (#9242): read by the next [`Bodies::start_committed_in`] alone.
    pub fn walks_end_beside(&mut self, ends: BTreeMap<Id, (Id, (Id, Vec3))>) {
        self.beside = (ends.into_iter())
            .map(|(id, (thing, (floor, p)))| (id, (thing, Target::new(floor, p))))
            .collect();
    }

    /// [`Bodies::start_committed`] beside the world (#8513): a walk that names a thing is sent to where `world` has it.
    pub fn start_committed_in(&mut self, world: &Tree, asks: Vec<(Id, Asked)>) -> Vec<(Id, R<()>)> {
        let closed = Arc::clone(&self.closed);
        let world = World {
            tree: world,
            closed: &closed,
        };
        self.start_with(Some(&world), asks, true)
    }

    pub(super) fn start_with(
        &mut self,
        world: Option<&World<'_>>,
        asks: Vec<(Id, Asked)>,
        ask_now: bool,
    ) -> Vec<(Id, R<()>)> {
        self.start_asks(world, asks, ask_now, true)
    }

    /// Starts `asks`, and with `commit` the sits and rises that wait from earlier ticks.
    fn start_asks(
        &mut self,
        world: Option<&World<'_>>,
        asks: Vec<(Id, Asked)>,
        ask_now: bool,
        commit: bool,
    ) -> Vec<(Id, R<()>)> {
        let mut out = Vec::new();
        let mut asked = Vec::new();
        let mut walked = Vec::new();
        let mut beside = std::mem::take(&mut self.beside);
        for (id, a) in asks {
            if self.runner.controller.body(a.body).is_none() {
                out.push((id, Err(refusal("body-unknown", a.body))));
                continue;
            }
            let (rank, ask) = match self.bind(world, &a) {
                Ok(t) => t,
                Err(r) => {
                    out.push((id, Err(r)));
                    continue;
                }
            };
            if let Ask::Sit { thing } | Ask::Lie { thing } = &ask
                && let Some(r) = self.no_rest_on(world, a.actor, a.body, *thing)
            {
                out.push((id, Err(r)));
                continue;
            }
            if let Ask::Lie { thing } = &ask
                && let Err(r) = self.slots.may_lie(a.body, *thing, None)
            {
                out.push((id, Err(r)));
                continue;
            }
            if let Verdict::No(n) = move_check::check(&ask, &self.seen(world, a.body, &ask)) {
                // #8933: a sit or a lie on a thing with no free place because nobody can stand at it is said so
                // (#8794), not told the place is taken; nor where the one left is a place taken by name only (#10926).
                let ground = match &ask {
                    Ask::Sit { thing } | Ask::Lie { thing } if n == "place-taken" => {
                        (self.slots.ground_refused(a.body, *thing, None))
                            .or_else(|| self.slots.only_by_name(*thing))
                    }
                    _ => None,
                };
                // #10315: a rise says what to do next, as the seats word it, also while its own sit walks or waits to start.
                let why = ground.unwrap_or_else(|| match &ask {
                    Ask::Rise if n == "not-seated" => {
                        let sits = |w: &Waiting| w.body == a.body && w.stance.is_some();
                        let on_way = self.waiting.iter().chain(self.approach.values()).any(sits);
                        sim::slots::not_seated(on_way.then_some(sim::slots::ON_ITS_WAY))
                    }
                    _ => {
                        let mut r = refusal(n, ask.target().unwrap_or(a.body));
                        // And a walk asked of a body in a place, that the place holds its legs until it rises.
                        if n == "resource-held"
                            && let Some(words) =
                                crate::needs::legs_held(&self.slots, a.body, self.runner.now)
                        {
                            r.detail = words;
                        }
                        // #12048: and a sit or a lie asked of a body in a place, that it is in one already.
                        let rest = match &ask {
                            Ask::Sit { thing } => Some((*thing, false)),
                            Ask::Lie { thing } => Some((*thing, true)),
                            _ => None,
                        };
                        if n == "place-already-held"
                            && let Some(asked) = rest
                            && let Some(words) = crate::needs::place_held(
                                &self.slots,
                                a.body,
                                asked,
                                self.runner.now,
                            )
                        {
                            r.detail = words;
                        }
                        // One that somebody else has names who, as the seats word it.
                        if n == "place-taken"
                            && let Some((thing, _)) = rest
                        {
                            let show = replica::world_model::show;
                            let by: Vec<_> =
                                self.slots.holders(thing).into_iter().map(show).collect();
                            if !by.is_empty() {
                                r.detail = format!("{}: held by {}", show(thing), by.join(", "));
                            }
                        }
                        r
                    }
                });
                out.push((id, Err(why)));
                continue;
            }
            self.took.insert(id, (rank, ask.target()));
            if let (Ask::Walk { point, .. }, Some(t)) = (&ask, ask.target()) {
                self.walked_to.insert(id, (t, *point));
            }
            match ask {
                Ask::Walk { node, point, gait } => {
                    // #11675: what stands at a point of the open ground is read once, with the walk's goal.
                    let (mut goal, by) = match point {
                        Some(p) if node == self.town.ground => {
                            // One the world itself sends (`commit` is a tick's own orders) knows its target's floor.
                            match self.ground_point(a.body, p, world.is_some(), !commit) {
                                Ok((to, by)) => (Ok(to), by),
                                Err(why) => (Err(why), None),
                            }
                        }
                        _ => (self.goal(world, a.body, node, point), None),
                    };
                    // #9242: one that would end where others put `node` up ends beside it.
                    let mut beside_it = false;
                    if let Some((thing, to)) = beside.remove(&id)
                        && goal.is_ok()
                        && (thing, None) == (node, point)
                    {
                        goal = Ok(to);
                        beside_it = true;
                    }
                    // #8513: the thing's own place this walk is sent to, to be read again where the walk ends.
                    let aimed = match point {
                        None => self.thing_spot(world, a.body, node),
                        Some(_) => None,
                    };
                    // #8354: never sent to end where a part the page is still drawing turning sweeps.
                    let turning = goal.as_ref().ok().and_then(|g| {
                        crate::swing::holding(
                            &self.turning,
                            &self.town.tree,
                            g.node,
                            g.point(),
                            self.runner.now,
                        )
                    });
                    // #11383: only one that would be there before that turn is over; one from farther off sets out.
                    let turning = turning.filter(|(_, until)| {
                        let left = until - self.runner.now;
                        let from = self.runner.controller.body(a.body).map(|b| b.pose);
                        let ends = goal.as_ref().ok().map(|g| (g.node, g.point()));
                        from.zip(ends).is_none_or(|(p, to)| {
                            let from = (p.frame.node, p.position);
                            let pace = self.pace((id, a.body), gait);
                            crate::swing::there_in(&self.town.tree, from, to, pace, left)
                        })
                    });
                    if let Some((thing, until)) = turning {
                        let ms = (until - self.runner.now + 999) / 1000;
                        out.push((
                            id,
                            Err(Refusal {
                                name: sim::forms::IN_THE_SWING,
                                detail: format!(
                                    "{} is turning through where the walk would end; next: walk there again in {ms} ms, \
                                     once it has turned, or to a place clear of its swing",
                                    replica::world_model::show(thing)
                                ),
                            }),
                        ));
                        self.walked_to.remove(&id);
                        continue;
                    }
                    // A point on the open ground walked to on a floor above it (FOR-FABLE 14) is that floor's point:
                    // how far from it the walk ends, and its resends, are read there.
                    if let (Ok(g), Some(_)) = (&goal, point) {
                        self.walked_to.insert(id, (g.node, Some(g.point())));
                    }
                    self.replace(a.body);
                    let walk =
                        Box::new(Route::sent(self.pace((id, a.body), gait), self.runner.tick));
                    let r = goal.and_then(|g| self.runner.send(a.body, walk, g, id));
                    if r.is_ok() {
                        self.live.insert(a.body, (id, Live::Walk));
                        walked.push((a.body, id));
                        if let Some(at) = aimed {
                            self.aimed.insert(id, at);
                        }
                        if beside_it {
                            self.beside_it.insert(id);
                        }
                        if let Some(by) = by {
                            self.by_thing.insert(id, by);
                        }
                    } else {
                        self.walked_to.remove(&id);
                    }
                    out.push((id, r));
                }
                Ask::Sit { thing } => {
                    self.replace(a.body);
                    asked.push(Waiting {
                        id,
                        actor: a.actor,
                        body: a.body,
                        place: Some(thing),
                        stance: Some(Stance::Sit),
                    });
                }
                Ask::Lie { thing } => {
                    self.replace(a.body);
                    asked.push(Waiting {
                        id,
                        actor: a.actor,
                        body: a.body,
                        place: Some(thing),
                        stance: Some(Stance::Lie),
                    });
                }
                Ask::Rise => {
                    self.replace(a.body);
                    let place = self.slots.held_by(a.body);
                    // #11972: one who was asleep there. Its agent's own act has woken it before this.
                    self.wind.got_up(a.body, self.runner.now);
                    asked.push(Waiting {
                        id,
                        actor: a.actor,
                        body: a.body,
                        place,
                        stance: None,
                    });
                }
            }
        }
        // The asks waiting from earlier ticks whose reach is back are committed; the new asks' reach goes to the
        // planner, for a later tick.
        if commit {
            out.extend(self.commit_waiting(world));
        }
        walked.append(&mut self.approach_sent);
        let pairs: Vec<(Id, Id, Id)> = asked
            .iter()
            .filter_map(|w| Some((w.body, w.place?, w.id)))
            .collect();
        self.reached
            .retain(|(body, _, _, _), _| !asked.iter().any(|w| w.body == *body));
        // Committed by the world's step 4, the new walks' place questions go with them, now (#4974).
        let mut wants = if ask_now {
            self.runner.ask_places(&walked, self.sent)
        } else {
            Wants::default()
        };
        if !pairs.is_empty() || !wants.places.is_empty() {
            if wants.places.is_empty() {
                wants.classes = self.town.body_classes.clone();
            }
            if !pairs.is_empty() {
                wants.reach = self.reach_of(pairs);
            }
            wants.form_map = Some(Arc::clone(&self.form_map));
            self.send(wants);
        }
        self.waiting.extend(asked);
        out
    }

    /// `words` of a sit of `body` refused, with the body in its way to `thing`'s place named by the hiding rule the
    /// wait's words follow (#8941): with either kept from the other, "somebody".
    fn way_unnamed(
        &self,
        tree: &Tree,
        body: Id,
        (thing, slot): (Id, Option<u64>),
        words: String,
    ) -> String {
        let by = match slot {
            Some(s) => self.slots.way_body(&self.runner.controller, body, thing, s),
            None => self.slots.way_of(&self.runner.controller, body, thing),
        };
        match by {
            Some((by, _)) if !self.closed.tells_both(tree, by, body) => {
                crate::unstick::unnamed(&words, by)
            }
            _ => words,
        }
    }

    /// Refusal `r` as the Soul of `body` may read it: another body that Soul may not be told of ([`Closed::tells_of`]) is
    /// "somebody" in its words.
    ///
    /// [`Closed::tells_of`]: crate::closed::Closed::tells_of
    pub(super) fn told_to(&self, tree: &Tree, body: Id, r: &Refusal) -> Refusal {
        let detail = crate::closed::said_as(&r.detail, &mut |scope, n| {
            let mut said =
                (self.runner.controller.ids()).filter(|id| crate::closed::is_said(id, scope, n));
            said.any(|id| !self.closed.tells_of(tree, id, Some(body)))
                .then_some("somebody")
        });
        Refusal {
            name: r.name,
            detail,
        }
    }

    /// #10423: who is in the way of the bare sit or lie that act `id` still waits to begin, with what to do next, named by
    /// the hiding rule of the wait's own words. None for any other act, or with nobody in its way.
    pub fn sit_held_by(&self, tree: &Tree, id: Id) -> Option<String> {
        let w = self
            .waiting
            .iter()
            .find(|w| w.id == id && w.stance.is_some())?;
        let r = (self.slots).way_refused(&self.runner.controller, w.body, w.place?)?;
        let words = sim::forms::way_waited(r).detail;
        Some(self.way_unnamed(tree, w.body, (w.place?, None), words))
    }

    /// Commits the sits and rises whose reach the planner has found since they were asked: the rises in the order
    /// asked, then the sits together in B3's stable order. A sit that waits on a body in its way reads who may see whom
    /// in `world`, the world's tree now, else in the walking map's (#8941: a body in a closed container now, not only
    /// when the map was made). A sit is asked again by the rule it was asked by at its start (#3915): it may have walked
    /// or waited since.
    pub(super) fn commit_waiting(&mut self, world: Option<&World<'_>>) -> Vec<(Id, R<()>)> {
        let now = self.runner.now;
        let mut out = Vec::new();
        let (ready, still): (Vec<Waiting>, Vec<Waiting>) = std::mem::take(&mut self.waiting)
            .into_iter()
            // Ready: its reach is back, or there is none to ask (no such seat or body: B3 refuses it by name).
            .partition(|w| {
                w.place.is_none_or(|t| {
                    self.slots
                        .places_of(t)
                        .filter(|p| p.stand().is_ok())
                        .all(|p| self.reached.contains_key(&(w.body, t, p.place.slot, w.id)))
                        || self.reach_of(vec![(w.body, t, w.id)]).is_empty()
                })
            });
        self.waiting = still;
        let mut sits = Vec::new();
        for w in ready {
            if let (Some(stance), Some(thing)) = (w.stance, w.place) {
                sits.push((w, thing, stance));
                continue;
            }
            // #12300: who stands in its way makes room first.
            let c = &mut self.runner.controller;
            if (self.slots).waits_for_room(c, &self.town, w.body, now) {
                self.waiting.push(w);
                continue;
            }
            let reach = Reached {
                cache: &self.reached,
                order: Some(w.id),
                slot: self.slots.held_place(w.body).map(|p| p.place.slot),
                more: reach_more(&self.runner.controller, w.body),
                on: None,
            };
            let r = self.slots.rise(
                &mut self.runner.controller,
                &mut self.due,
                &mut self.mint,
                &mut self.moves,
                &reach,
                w.body,
                &self.rise,
                now,
            );
            // P4e: a body moving across the stand point holds the rise in place; it is asked again the next tick.
            if r.as_ref()
                .is_err_and(|e| e.name == sim::slots::WAY_CROSSING)
            {
                self.waiting.push(w);
                continue;
            }
            // #8853: a body the world lifts to walk it back (#5774) steps off onto the slot's own point, as before: its
            // walk back is what leaves the place clear, and is measured from that point, away from the slot's thing.
            if r.is_ok() && self.step_back.contains_key(&w.body) {
                self.slots.rise_stays(w.body, true);
            }
            out.push((w.id, self.started(w.id, w.body, r)));
        }
        // Preserve C19's stable request order and nearest currently free slot; each distance is keyed to that slot.
        sits.sort_by_key(|s| (s.0.body, s.1));
        for (ask, thing, stance) in sits {
            let (id, body) = (ask.id, ask.body);
            if let Some(r) = self.no_rest_on(world, ask.actor, body, thing) {
                self.still_sit.remove(&id);
                self.sit_told.remove(&id);
                self.approach.remove(&id);
                out.push((id, Err(r)));
                continue;
            }
            // A slot whose cabin is away from the stop the body is by is not free now (N14).
            let slots = &self.slots;
            let stands = self.stands_by(body, thing);
            let slot = slots.free_unless(&self.runner.controller, body, thing, &|s| {
                !slots.at_stop(thing, s, stands, now)
            });
            let reach = Reached {
                cache: &self.reached,
                order: Some(id),
                slot,
                more: reach_more(&self.runner.controller, body),
                on: Some((world.map_or(&self.town.tree, |w| w.tree), self.town.ground)),
            };
            let request = Request {
                body,
                thing,
                slot,
                mv: if stance == Stance::Lie {
                    &self.lie
                } else {
                    &self.sit
                },
                stance,
            };
            let r = self
                .slots
                .commit(
                    &mut self.runner.controller,
                    &mut self.due,
                    &mut self.mint,
                    &mut self.moves,
                    &reach,
                    &self.town,
                    &[request],
                    now,
                )
                .pop()
                .map_or_else(|| Err(refusal("place-unknown", thing)), |(_, r)| r);
            // #8853: a wait on a still body that reached its bound ends by the refusal of before, whatever is in the
            // way now.
            let r = match r {
                Err(e)
                    if (e.name == sim::slots::WAY_CROSSING || e.name == "place-way-taken")
                        && self.still_sit.get(&id).is_some_and(|(end, _)| now >= *end) =>
                {
                    let tree = world.map_or(&self.town.tree, |w| w.tree);
                    let e = sim::forms::way_waited(e);
                    Err(Refusal {
                        detail: self.way_unnamed(tree, body, (thing, slot), e.detail),
                        ..e
                    })
                }
                // #8746: a sit out of reach names the body in its way by the same rule.
                Err(e) if e.name == "out-of-reach" => {
                    let tree = world.map_or(&self.town.tree, |w| w.tree);
                    Err(Refusal {
                        detail: self.way_unnamed(tree, body, (thing, slot), e.detail),
                        ..e
                    })
                }
                // #8853: a body standing still in the way holds the sit as a crossing one does. It is told once, and
                // so is the one who waits (again only when the body in the way changes); one clock.
                Err(e) if e.name == "place-way-taken" => {
                    let by = match slot {
                        Some(s) => self.slots.way_body(&self.runner.controller, body, thing, s),
                        None => self.slots.way_of(&self.runner.controller, body, thing),
                    };
                    if let Some((by, _)) = by {
                        let begun = self.still_sit.get(&id).copied();
                        let end =
                            begun.map_or(now.saturating_add(sim::forms::WAY_WAIT), |(e, _)| e);
                        if begun.is_none_or(|(_, old)| old != by) {
                            let w = sim::forms::InWay {
                                waiter: body,
                                intent: id,
                                by,
                                thing,
                                until: end,
                                first: begun.is_none(),
                                tell: self.sit_told.entry(id).or_default().insert(by),
                                at: now,
                                to: slot
                                    .or_else(|| {
                                        self.slots.free(&self.runner.controller, body, thing)
                                    })
                                    .and_then(|s| self.slots.way_to(thing, s)),
                            };
                            // Nobody learns of a body it may not see (the closed kinds' one rule): with either kept
                            // from the other, no entry is written and the one who waits reads "somebody".
                            let tree = world.map_or(&self.town.tree, |w| w.tree);
                            let told = self.closed.tells_both(tree, by, body);
                            if w.tell && told {
                                let thing =
                                    crate::unstick::thing_shown(&self.closed, tree, w.thing);
                                let shown =
                                    crate::unstick::place_shown(&self.closed, tree, w.thing, w.to);
                                self.wind_log.push(crate::unstick::in_way(&w, thing, shown));
                            }
                            self.sit_waits.push((
                                id,
                                end,
                                crate::unstick::way_waits(thing, told.then_some(by)),
                            ));
                        }
                        self.still_sit.insert(id, (end, by));
                        self.waiting.push(ask);
                        continue;
                    }
                    Err(e)
                }
                r => r,
            };
            // P4e: a body moving across the sit's way holds it in place; it is asked again the next tick.
            if r.as_ref()
                .is_err_and(|e| e.name == sim::slots::WAY_CROSSING)
            {
                self.waiting.push(ask);
                continue;
            }
            self.still_sit.remove(&id);
            self.sit_told.remove(&id);
            // #7253: out of its place's reach where it stands, a bare sit or lie walks to the place's stand point
            // first, once, as a form's sit walks to its seat; it is asked again where that walk ends.
            if r.as_ref().is_err_and(|e| e.name == "out-of-reach")
                && !self.approach.contains_key(&id)
                && self.walk_to_place(id, body, thing, slot)
            {
                self.approach.insert(id, ask);
                self.approach_sent.push((body, id));
                // Started: the world watches it as it does a gateway walk, to its route's own deadline.
                out.push((id, Ok(())));
                continue;
            }
            self.approach.remove(&id);
            out.push((id, self.started(id, body, r)));
        }
        out
    }

    /// #7253: sends `body` under intent `id` to the stand point of `thing`'s place `slot` (its first place when none is
    /// bound), a walk as an intent's to a point. Whether it was sent.
    fn walk_to_place(&mut self, id: Id, body: Id, thing: Id, slot: Option<u64>) -> bool {
        let from = self.stands_by(body, thing);
        let Some((floor, to)) = self
            .slots
            .places_of(thing)
            .find(|p| slot.is_none_or(|s| p.place.slot == s))
            .and_then(|p| self.slots.place_by(thing, p.place.slot, from))
            .and_then(|p| Some((p.floor, p.stand().ok()?)))
        else {
            return false;
        };
        let goal = self.goal(None, body, floor, Some(to));
        self.replace(body);
        let walk = Box::new(Route::sent(self.pace((id, body), None), self.runner.tick));
        if goal
            .and_then(|g| self.runner.send(body, walk, g, id))
            .is_err()
        {
            return false;
        }
        self.live.insert(body, (id, Live::Walk));
        self.walked_to.insert(id, (floor, Some(to)));
        true
    }

    pub(super) fn started(&mut self, id: Id, body: Id, r: R<Instance>) -> R<()> {
        let n = r?;
        self.live.insert(body, (id, Live::Place(n)));
        // A sit, lie or rise is a record for viewers, as a form's move is (P4d D6).
        if let Some(r) = self.moves.record(n) {
            self.wind_log.push(seat_move(self.runner.now, body, r));
        }
        Ok(())
    }

    /// Whether `body` has a sit, a lie or a rise asked and waiting for its reach (#7183: a move of its own).
    pub fn asking(&self, body: Id) -> bool {
        self.waiting.iter().any(|w| w.body == body)
    }

    /// Whether act `act`'s sit, lie or rise move is under way (#5019 follow-up: its act is answered accepted then).
    pub fn placing(&self, act: Id) -> bool {
        self.live
            .values()
            .any(|(id, l)| *id == act && matches!(l, Live::Place(_)))
    }
}
