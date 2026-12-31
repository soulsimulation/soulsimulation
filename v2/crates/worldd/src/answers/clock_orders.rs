//! Standing orders, to follow or to carry, and the moves that begin.

use super::*;

impl Clock {
    /// #7911: the timed things indexed ([`crate::entry_ends::Index`]) kept by the changes of `parts`, as applied.
    pub(super) fn note_entry_ends(&mut self, parts: &[Arc<Part>]) {
        let (ends, kept) = (&self.entry_ends.0, &mut self.entry_ends.1);
        let Some(index) = kept.index.as_mut() else {
            return;
        };
        ends.note(
            index,
            self.replica.tree(),
            parts.iter().flat_map(|p| p.effects.iter()),
        );
    }

    /// 0.135 G2: each follow activity running keeps its follower's own `souls:follow` order on the leader
    /// (`v2/docs/intents.md` rule 5, `sim::orders`): started when the follow starts (or taken up as it is after a
    /// restart), cancelled when the follow ends. An order that ended by itself (displaced by the follower's own act,
    /// expired, its leader gone) ends the follow for both. The orders' entries are written in the same tick.
    pub(super) fn follow_orders(&mut self, now: Micros) {
        self.keep_follow_orders(now);
        self.keep_carry_orders(now);
        // #7183: a follow whose leader stands on another node is walked after it by a planned walk.
        if let Some(b) = self.bodies.as_mut() {
            let (lineage, next) = (self.lineage, &mut self.next_intent);
            self.follow_walks.keep(
                b,
                || {
                    let id = Id::new(lineage, *next);
                    *next += 1;
                    id
                },
                now,
            );
        }
        // In this tick, with the follow's own entries: a stop between two ticks never finds an order without its
        // activity, or an activity without its order (0.135 G2, review R2).
        let orders = self
            .bodies
            .as_mut()
            .map(|b| std::mem::take(&mut b.orders.log))
            .unwrap_or_default();
        if !orders.is_empty() {
            self.write_orders(orders, "follow orders");
        }
    }

    /// The minted order ID (field 1) remains distinct for cancellation and replay.
    /// The follower's own join authorizes both the order start and each physical input.
    pub(super) fn write_orders(&mut self, mut orders: Vec<Effect>, what: &'static str) {
        if !self.carry_follows.is_empty()
            && let Some(e) = &self.engine
        {
            for effect in &mut orders {
                let env = &mut effect.envelope;
                let (Actor::Soul(soul), Cause::Intent(id)) = (env.actor, env.cause) else {
                    continue;
                };
                if effect.events.iter().flatten().any(|v| {
                    matches!(
                        v.name.as_str(),
                        sim::host::restart::ORDER | sim::orders::INPUT
                    )
                }) && let Some((a, join)) = e.follower_join(self.replica.tree(), env.node, soul)
                    && self
                        .carry_follows
                        .get(&(a, env.node))
                        .is_some_and(|v| v.0 == id)
                {
                    env.cause = Cause::Intent(join);
                }
            }
        }
        self.write_own(orders, what);
    }

    fn keep_follow_orders(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        let running = e.following();
        let ids: BTreeSet<Id> = running.iter().map(|f| f.0).collect();
        let basis = Version {
            lineage: self.lineage,
            zone: self.zone,
            epoch: 1,
            sequence: self.replica.version(),
        }
        .to_value();
        let gone: Vec<Id> = self
            .follows
            .keys()
            .filter(|a| !ids.contains(a))
            .copied()
            .collect();
        let mut cancel: Vec<sim::orders::Order> = Vec::new();
        for a in gone {
            let Some((follower, order)) = self.follows.remove(&a) else {
                continue;
            };
            if let Some(o) = b.orders.open(follower).filter(|o| o.intent == order) {
                cancel.push(o.clone());
            }
        }
        // 0.135 R1: a hold does not outlast a restart, so an order beside a leader that the log brought back with no
        // hold walking for it is cancelled, once, at the first tick.
        if !self.besides_checked {
            self.besides_checked = true;
            let followers: BTreeSet<Id> = running.iter().map(|f| f.2).collect();
            cancel.extend(
                b.orders
                    .opened()
                    .filter(|o| {
                        // A carry does not outlast a restart either (its load is set down at the first tick), so
                        // an order keeping a place at a crew's front goes the same way.
                        matches!(
                            o.what,
                            sim::orders::What::Follow {
                                beside: Some(_),
                                ..
                            } | sim::orders::What::Follow { at: Some(_), .. }
                        ) && !followers.contains(&o.body)
                    })
                    .cloned(),
            );
        }
        for o in cancel {
            let follower = o.body;
            let Some(id) = Id::new(self.lineage, self.next_intent) else {
                continue;
            };
            self.next_intent += 1;
            let cancel = Intent {
                actor: o.actor,
                verb: Name::new(replica::intents::CANCEL).unwrap_or_else(|| unreachable!("a name")),
                target: None,
                parameters: BTreeMap::new(),
                sequence: o.sequence.saturating_add(1),
                basis: basis.clone(),
                expiry: now.saturating_add(60_000_000),
                resources: Vec::new(),
                fallbacks: Vec::new(),
                replaces: Some(o.sequence),
                body: None,
                reflex: false,
            };
            let _ = crate::orders::accept(b, &cancel, follower, id, now);
        }
        for (a, leader, follower, soul, beside) in running {
            let open = b.orders.open(follower).cloned();
            let follows_leader = |o: &sim::orders::Order| matches!(o.what, sim::orders::What::Follow { leader: l, beside: w, .. } if l == leader && w == beside);
            match self.follows.get(&a) {
                Some(&(_, order)) => {
                    if open.as_ref().is_none_or(|o| o.intent != order) {
                        self.follows.remove(&a);
                        e.end_follow(self.replica.tree(), &mut b.runner.controller, a, now);
                    }
                }
                // After a restart the order is in the log, open again: taken up as it is.
                None if open.as_ref().is_some_and(follows_leader) => {
                    if let Some(o) = open {
                        self.follows.insert(a, (follower, o.intent));
                    }
                }
                None => {
                    let Some(id) = Id::new(self.lineage, self.next_intent) else {
                        continue;
                    };
                    self.next_intent += 1;
                    let order = Intent {
                        actor: Actor::Soul(soul),
                        verb: Name::new(skills::orders::FOLLOW)
                            .unwrap_or_else(|| unreachable!("a name")),
                        target: Some(Target::Node(leader)),
                        // 0.135 R1: walking hand in hand, a place this wide beside the leader.
                        parameters: beside
                            .map(|w| BTreeMap::from([(3, Value::Uint(w.unsigned_abs()))]))
                            .unwrap_or_default(),
                        sequence: 0,
                        basis: basis.clone(),
                        expiry: now.saturating_add(sim::orders::LONGEST),
                        resources: Vec::new(),
                        fallbacks: Vec::new(),
                        replaces: None,
                        body: None,
                        reflex: false,
                    };
                    match crate::orders::accept_in(
                        b,
                        self.replica.tree(),
                        &order,
                        follower,
                        id,
                        now,
                        false,
                    ) {
                        Ok(()) => {
                            self.follows.insert(a, (follower, id));
                        }
                        Err(r) => {
                            eprintln!(
                                "worldd: {}'s follow order was refused: {r}",
                                replica::world_model::show(follower)
                            );
                            e.end_follow(self.replica.tree(), &mut b.runner.controller, a, now);
                        }
                    }
                }
            }
        }
    }

    /// Carrying together (`v2/docs/moving-group.md` rule 3): while a lifted carry's leader walks (#5373: whoever sent
    /// the walk that names the crew; here "the front" is that leader), each other carrier
    /// that is not moving on its own (no move of its own, no order of its own) walks with it by its own `souls:follow`
    /// order, keeping its place in the carry's frame ([`engine::Keeps`]: the back its span behind the front, a side
    /// where it stood at the lift) as an offset from the front on the plan (parameter 4, `[x, z]` µm). When the front's
    /// walk turns the crew (its heading at the goal named, or a pose of the carry's way, [`engine::Led`]) the order
    /// names the goal and the offset there too (parameter 5): the place swings with the front, so one walk turns the
    /// load square. When that walk ends, wherever the front stood (a spot short of its goal), the order is replaced by
    /// one that turns from the load's heading then to the turned one, its goal where the front stands, so the turn is
    /// finished there (as a pivot, at the skill's swing pace). A loaded carrier never walks its own way (#5373: another
    /// walk is refused `in-a-crew`, or answered already done while the crew walks, `Engine::bound`). A new walk
    /// of the front replaces the orders when it or the walk before turns the crew. An order is cancelled when its
    /// carrier is no longer in the carry, or the carry is over. A carry that broke off (`souls:partner-left`,
    /// `souls:carriers-apart`, `souls:carry-blocked`) stops its front's walk too, ended by that reason: the whole
    /// group stops with one reason. Written in the tick, with the rest.
    fn keep_carry_orders(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        let over = e.led_over();
        // #5441: a crew held up (a carrier half a metre off its place and further off than as the walk began) stops
        // its leader's walk, refused `souls:crew-held-up`, and its carriers' orders, before the carry would break off;
        // the crew keeps holding its load.
        let held = e.held_up(&b.runner.controller, self.replica.tree(), now, |x| {
            b.moving(x)
        });
        let mut cancel: Vec<sim::orders::Order> = Vec::new();
        let mut held_walks = Vec::new();
        for (a, walk, said) in held {
            if self.open.contains_key(&walk) && b.cancel(walk) == Some(Cut::Stopped) {
                held_walks.push((walk, said));
            } else if !self.open.contains_key(&walk) {
                e.stop_member_walk(
                    self.replica.tree(),
                    b,
                    a,
                    walk,
                    Refusal {
                        name: CREW_HELD_UP,
                        detail: said,
                    },
                    now,
                );
            }
            let crew: Vec<(Id, Id)> = self
                .carry_follows
                .keys()
                .filter(|k| k.0 == a)
                .copied()
                .collect();
            for k in crew {
                let Some((order, ..)) = self.carry_follows.remove(&k) else {
                    continue;
                };
                if let Some(o) = b.orders.open(k.1).filter(|o| o.intent == order) {
                    cancel.push(o.clone());
                }
            }
        }
        let running = e.carry_follows();
        if running.is_empty()
            && self.carry_follows.is_empty()
            && over.is_empty()
            && cancel.is_empty()
        {
            self.carry_waits.clear();
            for (walk, detail) in held_walks {
                let said = Refusal {
                    name: CREW_HELD_UP,
                    detail,
                };
                self.settle_with(walk, Err(CREW_HELD_UP.to_owned()), Some(&said), now);
            }
            return;
        }
        let keep: BTreeSet<(Id, Id)> = running.iter().map(|r| (r.activity, r.walker)).collect();
        let gone: Vec<(Id, Id)> = self
            .carry_follows
            .keys()
            .filter(|k| !keep.contains(k))
            .copied()
            .collect();
        for k in gone {
            let Some((order, ..)) = self.carry_follows.remove(&k) else {
                continue;
            };
            if let Some(o) = b.orders.open(k.1).filter(|o| o.intent == order) {
                cancel.push(o.clone());
            }
        }
        // An order ended by itself (the carrier's own act took its legs, or it could not keep its place) is forgotten;
        // its carrier is still in the carry. #8776: one that ended because its place could not be reached is waited on,
        // and so is one that ended by the rule it starts by (#3915).
        let waits = &mut self.carry_waits;
        self.carry_follows
            .retain(|&(a, f), (order, led, .., place)| {
                let open = b.orders.open(f).is_some_and(|o| o.intent == *order);
                // Stopped early in a turn, its place has swung further from it than a follower keeps up with.
                if !open && engine::steps::short_of_its_place(b.orders.ended(f), *order) {
                    let (front, place) = (led.front, *place);
                    let wait = CarryWait {
                        front,
                        place,
                        held: false,
                    };
                    waits.insert((a, f), wait);
                }
                open
            });
        self.carry_waits.retain(|k, _| keep.contains(k));
        let basis = Version {
            lineage: self.lineage,
            zone: self.zone,
            epoch: 1,
            sequence: self.replica.version(),
        }
        .to_value();
        let int = |n: i64| match u64::try_from(n) {
            Ok(u) => Value::Uint(u),
            Err(_) => Value::Nint(n.unsigned_abs() - 1),
        };
        for k in running {
            let (a, walker, walk) = (k.activity, k.walker, k.led.walk);
            let going = b.moving(k.front) == Some(walk);
            let exact = !going
                && e.member_follow_arrival(
                    self.replica.tree(),
                    &b.runner.controller,
                    &mut b.town,
                    &k,
                    now,
                );
            #[cfg(test)]
            let exact = exact || (!going && self.at_approach);
            let was_exact = matches!(
                b.orders.follow_arrival(walker),
                skills::close::FollowArrival::Exact { .. }
            );
            let mut again = None;
            let (replaces, finish) = match self.carry_follows.get(&(a, walker)).copied() {
                Some(_) if exact != was_exact => (true, !going),
                Some((_, prior, turned, ..)) if keep_leg(prior, k.led, turned, going) => continue,
                Some((_, prior, ..)) if prior.walk == walk => (true, !going),
                // The front's new walk: a turn either way takes the places again; a straight one keeps them, unless
                // its place from the front is another (#7181: an end stands beyond its place on this walk).
                Some((order, _, turned, kept, end)) => {
                    // #5373: an order that follows another member (the crew's last leader) is taken again from this
                    // walk's leader.
                    let same = b.orders.open(walker).is_some_and(|o| {
                        o.intent == order && o.source.target == Some(Target::Node(k.front))
                    });
                    let straight = !turned && k.led.turn.is_none() && kept == k.place;
                    if same && (!going || straight) {
                        if going {
                            self.carry_follows
                                .insert((a, walker), (order, k.led, false, kept, end));
                        }
                        continue;
                    }
                    (true, false)
                }
                // #8776: its place could not be reached. With the front standing, it stands where it stopped, holding
                // its end, until a body that stood on its place, or in its way or the load's there, has gone; then it is
                // given the same place again. (One it could not reach with nobody in its way is not asked again until the front
                // walks: no order every 3 s.)
                None => match self.carry_waits.get_mut(&(a, walker)) {
                    Some(w) if !going && w.front == k.front => {
                        let Some((_, here)) = b.pose(k.front) else {
                            continue;
                        };
                        let to = here.plus(Vec3::new(w.place[0], 0, w.place[1]));
                        // Where a body is could not be read: it waits, and is asked again next tick.
                        // A body in the way of the load stops it as well as one in its own way.
                        let held = to.ok().and_then(|to| {
                            let c = &b.runner.controller;
                            let load =
                                e.carrier_way_held(self.replica.tree(), c, a, (walker, to), now)?;
                            Some(load || b.runner.follow_way_held(&b.town, walker, to).ok()?)
                        });
                        w.held |= held == Some(true);
                        if !w.held || held != Some(false) {
                            continue;
                        }
                        again = Some(w.place);
                        (false, true)
                    }
                    _ => (false, exact),
                },
            };
            if (!going && !finish)
                || b.moving(walker).is_some()
                || (!replaces && b.orders.open(walker).is_some())
            {
                continue;
            }
            let (Some((on, here)), Some((own, _))) = (b.pose(k.front), b.pose(walker)) else {
                continue;
            };
            if on != own {
                continue;
            }
            let Some(id) = Id::new(self.lineage, self.next_intent) else {
                continue;
            };
            self.next_intent += 1;
            // Finished where the front stands: from the load's heading now to the turned one, the front at its goal.
            let turn = match (finish, k.led.turn) {
                _ if exact => None,
                (true, Some((_, h))) => Some(([here.x, here.z], h)),
                (_, turn) => turn,
            };
            // #7181: a walk whose ends go beyond their places takes each place from where it begins to where it ends by
            // the share of the way the front has walked to its goal, as a turn does: the crew's node, between its ends,
            // keeps to the front's line.
            let (from, beyond) = match (turn, k.led.goal) {
                (None, Some(g)) if !finish && k.start != k.place => (k.start, Some([g.x, g.z])),
                _ => (k.place, None),
            };
            // A crew's turn is finished as a turn; a straight walk's place is the one it had.
            let at = again
                .filter(|_| turn.is_none())
                .unwrap_or_else(|| engine::on_plan(from, k.heading));
            let mut ends = at;
            let mut parameters = BTreeMap::from([(4, Value::Array(vec![int(at[0]), int(at[1])]))]);
            if let Some(goal) = beyond {
                let end = engine::on_plan(k.place, k.heading);
                ends = end;
                parameters.insert(
                    5,
                    Value::Array(vec![int(goal[0]), int(goal[1]), int(end[0]), int(end[1])]),
                );
            }
            if let Some((goal, h)) = turn {
                let end = engine::on_plan(k.place, h);
                ends = end;
                parameters.insert(
                    5,
                    Value::Array(vec![int(goal[0]), int(goal[1]), int(end[0]), int(end[1])]),
                );
            }
            let order = Intent {
                actor: Actor::Soul(k.soul),
                verb: Name::new(skills::orders::FOLLOW).unwrap_or_else(|| unreachable!("a name")),
                target: Some(Target::Node(k.front)),
                parameters,
                sequence: 0,
                basis: basis.clone(),
                expiry: now.saturating_add(sim::orders::LONGEST),
                resources: Vec::new(),
                fallbacks: Vec::new(),
                // The order this carrier kept for the front's last walk, ended now (it is the Soul's at sequence 0).
                replaces: replaces.then_some(0),
                body: None,
                reflex: false,
            };
            match crate::orders::accept_in(b, self.replica.tree(), &order, walker, id, now, exact) {
                Ok(()) => {
                    self.carry_waits.remove(&(a, walker));
                    self.carry_follows.insert(
                        (a, walker),
                        (
                            id,
                            k.led,
                            (turn.is_some() || beyond.is_some()) && !finish,
                            k.place,
                            ends,
                        ),
                    );
                }
                Err(r) => eprintln!(
                    "worldd: {}'s place in its carry was refused: {r}",
                    replica::world_model::show(walker)
                ),
            }
        }
        for o in cancel {
            let walker = o.body;
            let Some(id) = Id::new(self.lineage, self.next_intent) else {
                continue;
            };
            self.next_intent += 1;
            let cancel = cancel_of(&o, now);
            let _ = crate::orders::accept(b, &cancel, walker, id, now);
        }
        // The front's walk stops where it is, ended by why its carry broke off.
        let mut stopped = Vec::new();
        for (a, walk, why, said) in over {
            if self.open.contains_key(&walk) && b.cancel(walk) == Some(Cut::Stopped) {
                stopped.push((walk, why, said));
            } else if !self.open.contains_key(&walk) {
                e.stop_member_walk(
                    self.replica.tree(),
                    b,
                    a,
                    walk,
                    Refusal {
                        name: why,
                        detail: said.unwrap_or_default(),
                    },
                    now,
                );
            }
        }
        // #5441: a carriers-apart stop names who was off its place, how far, and what was in its way.
        for (walk, why, said) in stopped {
            let said = said.map(|detail| Refusal { name: why, detail });
            self.settle_with(walk, Err(why.to_owned()), said.as_ref(), now);
        }
        for (walk, detail) in held_walks {
            let said = Refusal {
                name: CREW_HELD_UP,
                detail,
            };
            self.settle_with(walk, Err(CREW_HELD_UP.to_owned()), Some(&said), now);
        }
    }

    /// #9470, after the tick's walks have started: a standing part's holder that goes off holds nothing from here on;
    /// one its part needs is stopped where it stands, whatever drives its legs, and its act ends by why
    /// ([`Engine::holders_there`]).
    pub(super) fn holders_there(&mut self, now: Micros) {
        let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_ref()) else {
            return;
        };
        for (body, why) in e.holders_there(self.replica.tree(), b, now) {
            let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) else {
                return;
            };
            // A walk the world gives a crew's member is its crew's to stop.
            let placed: Vec<Id> = b
                .place_walks()
                .into_iter()
                .filter(|w| w.1 == body)
                .map(|w| w.0)
                .collect();
            if let (Some(crew), Some(walk)) = (placed.first(), b.moving(body)) {
                e.stop_member_walk(self.replica.tree(), b, *crew, walk, why, now);
                continue;
            }
            if let Some(o) = b.orders.open(body).cloned() {
                if let Some(id) = Id::new(self.lineage, self.next_intent) {
                    self.next_intent += 1;
                    let _ = crate::orders::accept(b, &cancel_of(&o, now), body, id, now);
                }
                continue;
            }
            let Some(id) = b.moving(body).or_else(|| self.forms.forms.run_intent(body)) else {
                continue;
            };
            let walks = self.walks.contains_key(&id);
            let cut = b.cancel(id);
            if walks && cut == Some(Cut::Stopped) {
                self.settle_with(id, Err(why.name.to_owned()), Some(&why), now);
                continue;
            }
            // A form's own walk: its run is left, as its deadline leaves it. A sit or a lie under way runs to its end.
            if cut == Some(Cut::Finishing) {
                continue;
            }
            self.forms.leave(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                Some(id),
                now,
            );
            if cut == Some(Cut::Stopped) {
                self.note(id, MOVE_ENDED, Some(why.name), now);
            }
            if let Some(o) = self.open.get(&id) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refused(actor, sequence, &why));
            }
        }
    }

    /// Step 4 for moves (I4b): those taken since the last tick start, each refused by name or begun.
    pub(super) fn start_moves(&mut self, now: Micros) {
        let Some(mut b) = self.bodies.take() else {
            return;
        };
        // A served test's panic on the clock, the bodies out: once, while the file `$WORLDD_TEST_PANIC_CLOCK` names is
        // there; a debug build's only (`tests/serve.rs`).
        #[cfg(debug_assertions)]
        if std::env::var_os("WORLDD_TEST_PANIC_CLOCK")
            .is_some_and(|f| std::fs::remove_file(f).is_ok())
        {
            panic!("WORLDD_TEST_PANIC_CLOCK");
        }
        let mut asks = Vec::new();
        for (id, m) in std::mem::take(&mut self.moving) {
            let Some(o) = self.open.get(&id) else {
                self.headings.remove(&id);
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            if expired(o.expiry, now) {
                self.headings.remove(&id);
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
            } else {
                asks.push((id, m));
            }
        }
        // 0.135 R1: a sit or a lie taken lets go of a hold, by either member (`Engine::walked`); it never leads.
        let seated: Vec<(Id, Id)> = asks
            .iter()
            .filter(|(_, a)| {
                matches!(
                    a.ask,
                    replica::move_check::Ask::Sit { .. } | replica::move_check::Ask::Lie { .. }
                )
            })
            .map(|(id, a)| (a.body, *id))
            .collect();
        // #7181: a crew walk that does not turn its crew goes where its walker's place in the crew is ground it may
        // stand on, each end stepped beyond its place on its own line from its hold when that place is not.
        if let Some(e) = self.engine.as_mut() {
            for (id, a) in &mut asks {
                if self.headings.contains_key(id) {
                    continue;
                }
                let replica::move_check::Ask::Walk {
                    node,
                    point: Some(p),
                    ..
                } = &mut a.ask
                else {
                    continue;
                };
                if let Some(to) = e.crew_walk_goal(
                    self.replica.tree(),
                    &b.runner.controller,
                    &b.slots,
                    &b.town,
                    *id,
                    a.body,
                    *node,
                    *p,
                ) {
                    *p = to;
                }
            }
        }
        // #8641: a crew's walk with its load goes at the engine's own pace, whatever its world's.
        if let Some(e) = self.engine.as_ref() {
            e.tell_laden(&mut b);
        }
        // #11543: a rule of the world's own says how fast each of them goes, asked once, as its act starts.
        if b.pace_rule.is_some() {
            for (id, a) in &asks {
                let gait = std::iter::once(&a.ask)
                    .chain(&a.fallbacks)
                    .find_map(|k| match k {
                        replica::move_check::Ask::Walk { gait, .. } => Some(*gait),
                        _ => None,
                    });
                b.ask_pace(self.replica.tree(), (*id, a.body), gait.flatten(), now);
            }
            let failed = b.pace_rule.as_ref().and_then(|r| r.failed());
            self.tell_failed(replica::addons::Question::Pace, failed, now);
        }
        // Each walk's gait, so its deadline is its route at that gait's speed (trial 0.137): the slowest of its ask
        // and its fallbacks, whichever of them starts.
        let gaits: BTreeMap<Id, i64> = asks
            .iter()
            .filter_map(|(id, a)| {
                std::iter::once(&a.ask)
                    .chain(&a.fallbacks)
                    .filter_map(|k| match k {
                        replica::move_check::Ask::Walk { gait, .. } => {
                            Some(b.pace((*id, a.body), *gait))
                        }
                        _ => None,
                    })
                    .min()
                    .map(|s| (*id, s))
            })
            .collect();
        // Each walk's goal, its first ask's node and point (moving-group rule 3: where a carry's front turns its crew).
        let goals: BTreeMap<Id, (Id, Vec3)> = asks
            .iter()
            .filter_map(|(id, a)| match a.ask {
                replica::move_check::Ask::Walk {
                    node,
                    point: Some(p),
                    ..
                } => Some((*id, (node, p))),
                _ => None,
            })
            .collect();
        // #5373: a walk naming a crew another member's walk already leads is answered "already done" and not started.
        if let Some(e) = self.engine.as_mut() {
            let who: Vec<(Id, Id, Id)> = asks
                .iter()
                .filter_map(|(id, a)| match self.open.get(id)?.actor {
                    Actor::Soul(s) => Some((*id, a.body, s)),
                    _ => None,
                })
                .collect();
            let done = e.crew_walks(self.replica.tree(), &who, |w| b.moving(w), now);
            asks.retain(|(id, _)| !done.contains(id));
            for id in &done {
                self.headings.remove(id);
            }
            self.engine_done.extend(done);
        }
        // #8784: a crew's walk to a point of another floor than the one it carries on is refused before it starts.
        // Nothing is planned here (a walk's way is searched off the clock and read later): only the floor the goal is
        // on is read, and only for a walk that would lead a loaded crew.
        let mut off_floor = Vec::new();
        if let Some(e) = self.engine.as_mut() {
            for (id, a) in &asks {
                let (Some((_, on)), Some(&(node, p))) = (e.would_lead(*id, a.body), goals.get(id))
                else {
                    continue;
                };
                // A point said on the crew's own floor is on it.
                if node == on {
                    continue;
                }
                let Some((floor, ..)) = b.town.view().on_floor(node, p) else {
                    continue;
                };
                if let Some(r) = e.goal_off_floor(*id, a.body, floor) {
                    off_floor.push((*id, Err(r)));
                }
            }
        }
        asks.retain(|(id, _)| !off_floor.iter().any(|(i, _)| i == id));
        for (id, _) in &off_floor {
            self.headings.remove(id);
        }
        let mut headings = BTreeMap::new();
        for (id, _) in &asks {
            if let Some(h) = self.headings.remove(id) {
                headings.insert(*id, h);
            }
        }
        // #5605: a walk to a loose load's stand place says whose place it is, before its place is asked at the start:
        // the spot tables keep no room between two places of one thing.
        if let Some(e) = self.engine.as_ref() {
            let of: Vec<(Id, Id)> = asks
                .iter()
                .filter_map(|(id, _)| {
                    let (node, p) = goals.get(id)?;
                    Some((*id, e.place_of(self.replica.tree(), *node, *p)?))
                })
                .collect();
            b.runner.places_of(of);
        }
        // #9242: a walk to an assembly that is still being put up ends beside it, clear of its crews' work and of where
        // others are on their way to.
        if let Some(e) = self.engine.as_ref() {
            let mut ends = BTreeMap::new();
            let mut put_up = BTreeMap::new();
            let going: Vec<(Id, (Id, [i64; 2]))> = (b.runner.asks.iter())
                .map(|(who, (t, _))| (*who, (t.node, [t.point().x, t.point().z])))
                .collect();
            for (id, a) in &asks {
                let replica::move_check::Ask::Walk {
                    node, point: None, ..
                } = a.ask
                else {
                    continue;
                };
                let tree = self.replica.tree();
                let up = put_up
                    .entry(node)
                    .or_insert_with(|| e.put_up(tree, &b.town, node));
                let Some(up) = up else {
                    continue;
                };
                let others = going.iter().filter(|(who, _)| *who != a.body).map(|g| g.1);
                let now = ends.values().map(|(_, to): &(Id, (Id, Vec3))| *to);
                let now = now.map(|(n, p)| (n, [p.x, p.z]));
                let taken: Vec<_> = others.chain(now).collect();
                let on = (&b.runner.controller, &b.town);
                if let Some(to) = e.beside_work(tree, on, a.body, up, &taken) {
                    ends.insert(*id, (node, to));
                }
            }
            b.walks_end_beside(ends);
        }
        // #10315: a rise asked while its body's form still brings it to its place is told to wait until it is in it.
        let rises = |a: &crate::bodies::Asked| {
            a.ask == replica::move_check::Ask::Rise
                && self.forms.forms.to_a_place(a.body)
                && b.slots.held_by(a.body).is_none()
        };
        let early: BTreeSet<Id> = (asks.iter().filter(|(_, a)| rises(a)))
            .map(|(id, _)| *id)
            .collect();
        // #8513: beside the world, so a walk to a thing is sent to where the thing is now.
        let mut started = b.start_committed_in(self.replica.tree(), asks);
        for (_, r) in started.iter_mut().filter(|(id, _)| early.contains(id)) {
            if let Err(e) = r
                && e.name == "not-seated"
            {
                *e = sim::slots::not_seated(Some(sim::slots::ON_ITS_WAY));
            }
        }
        started.extend(off_floor);
        let mut walked = Vec::new();
        for (&body, &(_, id)) in &b.runner.asks {
            if started.iter().any(|(i, r)| *i == id && r.is_ok()) {
                let speed = (gaits.get(&id).copied()).unwrap_or_else(|| b.pace((id, body), None));
                self.walks.insert(id, acts::Walk::new(body, id, speed));
                walked.push((body, id));
            }
        }
        // 0.134 T2: a Soul holding hands that walks lets go, as its leave would (`Engine::walked`).
        if let Some(e) = self.engine.as_mut() {
            for (body, id) in walked {
                e.walked(
                    self.replica.tree(),
                    &mut b.runner.controller,
                    body,
                    id,
                    now,
                    true,
                    goals.get(&id).copied(),
                    headings.get(&id).copied(),
                );
            }
            for (body, id) in seated {
                if !started.iter().any(|(i, r)| *i == id && r.is_err()) {
                    e.walked(
                        self.replica.tree(),
                        &mut b.runner.controller,
                        body,
                        id,
                        now,
                        false,
                        None,
                        None,
                    );
                }
            }
        }
        // A walk a new move replaced stopped in this tick: its end is written now, before the new move's start.
        let replaced = b.replaced();
        self.bodies = Some(b);
        for (id, how) in replaced {
            self.settle(id, how, now);
        }
        self.answer_started(started, now);
    }
}
