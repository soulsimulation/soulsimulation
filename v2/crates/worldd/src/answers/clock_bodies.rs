//! The bodies' step in the clock's tick, and the forms they are offered.

use super::*;

impl Clock {
    /// After the tick's acts: the doors that open for whoever walks through, and shut behind the last one (#11383).
    pub(super) fn passes(&mut self, now: Micros) {
        let Some(b) = self.bodies.as_mut() else {
            return;
        };
        let written = self.forms.passes(self.replica.tree(), b, now);
        // One the world refuses takes no other's with it.
        for one in written {
            self.write_own(vec![one], "a door opened or shut in passing");
        }
    }

    /// Steps 1 to 3 for the bodies (I4b): their due timers, skills and controller, to world time `now`; each move that
    /// ended is answered: a receipt naming its entries when done, else its reason by name. Each utterance a step
    /// started is written with its hearers (B11, #3369): the speaker's entry, as `sim::speech::entry` makes it.
    pub(super) fn step_bodies(&mut self, now: Micros) {
        let Some(b) = self.bodies.as_mut() else {
            // A world with no bodies still fires its forms' timers (#3991): a form with no steps there sets one (a
            // bell's fade), and one never fired stayed due, so the world never slept and the thing stayed as it was.
            let tick = u64::try_from(self.tick).unwrap_or(0);
            self.forms
                .tick(self.replica.tree(), None, tick, now, |_| false);
            return;
        };
        // The loads being carried, where their last samples have them: walkers keep apart from each (moving-group rule
        // 3), as the walkers' map learns a load's place only when it is set down or seated.
        if let Some(e) = self.engine.as_ref() {
            // An act may have ended a join after the previous place pass, even if the body joined again.
            b.retain_place_walks(|a, body, join| join.is_none_or(|id| e.join_current(a, body, id)));
            let walks = b.place_walks();
            b.runner
                .place_partners(walks.into_iter().filter_map(|(a, body)| {
                    e.place_partner(a, body).map(|partner| (a, body, partner))
                }));
            b.runner
                .carrying(e.carried_loads(self.replica.tree(), &b.runner.controller));
            b.runner.crews(e.crew_bodies(self.replica.tree()));
            // Two walking hand in hand hold each other: a follow with a place beside its leader.
            let beside = e.following().into_iter();
            b.runner.holding_each_other(
                beside.filter_map(|(_, leader, follower, _, w)| w.map(|_| (leader, follower))),
            );
            let mut memberships: BTreeMap<Id, BTreeSet<Id>> = BTreeMap::new();
            let groups = e.activity_groups();
            b.runner
                .holders(actual_holders(self.replica.tree(), &groups));
            for (activity, members) in groups {
                for body in members {
                    memberships.entry(body).or_default().insert(activity);
                }
            }
            b.runner.activity_memberships(memberships);
        } else {
            b.runner.place_partners([]);
            b.runner.holders(BTreeSet::new());
        }
        // #11441: where its open builds work, before anybody lies down in this step.
        if let Some(grounds) =
            (self.engine.as_mut()).and_then(|e| e.grounds_changed(self.replica.tree(), b, now))
        {
            b.work_on(grounds, now);
        }
        for (body, at) in self.silent_from.drain(..) {
            b.took_part(body, at, now);
        }
        let engine = self.engine.as_ref().map(Engine::hand_rules);
        let rules = engine.unwrap_or_else(|| self.forms.forms.rules());
        b.hands_in(self.replica.tree(), rules);
        // #6300: a crew's bodies and the load they carry take each tick of the controller together, or the crew stands.
        let mut ended = match self.engine.as_mut() {
            Some(e) => {
                e.road_ground(self.replica.tree(), &b.town, self.owed.loads());
                let mut joint = e.joint(self.replica.tree(), &b.town.versions);
                // #8513: beside the world, so a walk to a thing ends where the thing is now.
                b.step_jointly_in(self.replica.tree(), now, &mut joint)
            }
            None => b.step_jointly_in(self.replica.tree(), now, &mut sim::controller::Alone),
        };
        self.follow_walks.ended(&ended);
        let orders = std::mem::take(&mut b.orders.log);
        let mut wind = std::mem::take(&mut b.wind_log);
        let sit_waits = std::mem::take(&mut b.sit_waits);
        let stepped = b.stepped();
        let mut deadlines = Vec::new();
        let mut made_way = Vec::new();
        for (id, walk) in &mut self.walks {
            let (planned, blocked) = walk.step(b, now);
            if let Some(p) = planned {
                deadlines.push((*id, p.due, Some(p.expected)));
            }
            // The only way is blocked (0.132 A2-3): the still bodies on it are stepped aside once, by the world, and
            // the walk goes on; a walk that stalls again, or that nothing could be stepped aside for, ends blocked.
            if blocked {
                let aside = if walk.make_way_once() {
                    b.make_way(walk.body())
                } else {
                    Vec::new()
                };
                if !aside.is_empty() {
                    made_way.push((walk.body(), aside));
                } else if b.cancel(*id) == Some(Cut::Stopped) {
                    ended.push((*id, Err(acts::BLOCKED.to_owned())));
                }
            }
        }
        // Where the planner's answers came back late (K18b), for the recorder: a replay takes them at the same tick.
        for (at, taken) in b.late() {
            self.inputs.push(Input::Planned {
                at: u64::try_from(at).unwrap_or(0),
                taken,
            });
        }
        let heard = std::mem::take(&mut b.heard);
        if !orders.is_empty() {
            self.write_orders(orders, "standing orders");
        }
        if !wind.is_empty() {
            skills::wind_down::say(&mut wind, self.replica.tree());
            self.write_own(wind, "the wind-down");
        }
        // #11000: whoever walks sits, kneels or lies no more, before this tick's acts are decided and land.
        let tree = self.replica.tree();
        let stood = self.forms.forms.stood_by_step(tree, &stepped, now);
        if !stood.is_empty() && self.try_own(stood.clone()).is_err() {
            // One the world refuses takes no other's with it.
            for one in stood {
                self.write_own(vec![one], "a posture ended by a step");
            }
        }
        // #8853: a bare sit that began to wait on a body standing still in its way: named once in its receipt, and
        // due a tick after its wait's bound.
        for (id, until, words) in sit_waits {
            if !self.open.contains_key(&id) {
                continue;
            }
            self.words_next = Some(words);
            self.note(id, WAY_WAITS, None, now);
            self.run_started(id, until.saturating_add(50_000), None, now);
        }
        for (speaker, said, at) in heard {
            let e = speech::entry(Clock::own(speaker, at), speaker, &said);
            self.write_own(vec![e], "an utterance");
        }
        for (walker, aside) in made_way {
            let made: Vec<Effect> = aside
                .into_iter()
                .map(|(body, from, to)| made_way_entry(now, walker, body, from, to))
                .collect();
            self.write_own(made, "a still body stepped aside");
        }
        for (id, due, expected) in deadlines {
            self.run_started(id, due, expected, now);
        }
        for (id, how) in ended {
            self.settle(id, how, now);
        }
        self.told_while_carried(now);
        let tick = u64::try_from(self.tick).unwrap_or(0);
        // The places back from the checker (#6520), judged by the forms as the bodies stand now.
        for (key, checked) in std::mem::take(&mut self.made) {
            self.forms.made(key, checked);
        }
        // #4932: a walk that lets something go by does not stall, an act's or one of its own.
        let let_by = self.engine.as_ref().map(Engine::let_by).unwrap_or_default();
        self.forms
            .tick(self.replica.tree(), self.bodies.as_mut(), tick, now, |id| {
                let_by.contains(&id)
            });
        if let Some(b) = self.bodies.as_mut() {
            b.unstuck.ladder.let_by = let_by;
        }
        if let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) {
            e.controller_tick = Some(b.runner.tick);
            // #8305: how far the clock has got, for the waits this tick starts on work done off the clock thread.
            e.newest_due = self.newest_due;
            e.lockstep = self.lockstep;
            // #10182: what goes from stop to stop comes to its stops and leaves them, or waits for whoever gets on.
            let (forms, live) = (&self.forms.forms, self.replica.tree());
            e.lines_asked(live, &b.runner.controller, now);
            e.lines_tick(
                live,
                &mut b.slots,
                &b.town,
                (now, self.tick_us),
                &|thing| forms.coming(thing),
                (&|who| self.closed.tells_of(live, who, None), &|body| {
                    self.away.is_gone(acts::soul_of(live, body), now)
                }),
            );
            e.keep_open_departures(|id, body, soul| {
                self.open.get(&id).is_some_and(|o| {
                    o.body == body
                        && !expired(o.expiry, now)
                        && match o.actor {
                            Actor::Soul(id) => id == soul,
                            Actor::Creator(_) => body == soul,
                            Actor::World => false,
                        }
                })
            });
            // #8136: what was agreed never ends what one of them has ordered since: a walk, a seat, an act, also one taken
            // since the last tick.
            let waited = e.agreed_members();
            if let Some(newest) = Id::new(self.lineage, self.next_intent) {
                let (moving, forming) = (&self.moving, &self.forming);
                e.at_own = self.own_orders.look(&waited, newest, |body| {
                    let moves = moving.iter().filter(|(_, m)| m.body == body);
                    let acts = forming.iter().filter(|(_, act, ..)| act.body == body);
                    let taken = moves.map(|(id, _)| *id).chain(acts.map(|(id, ..)| *id));
                    crate::own_orders::At {
                        order: (taken.chain(b.own_order(body)))
                            .chain(forms.newest_intent(body))
                            .max(),
                        down: forms.is_down(live, body) && b.slots.held_by(body).is_none(),
                        asleep: b.asleep(body),
                    }
                });
            }
            e.tick(
                self.replica.tree(),
                &mut b.runner.controller,
                &mut b.slots,
                &b.town,
                now,
            );
            // 0.135 G3: members of an activity just started walk to their places; its moves begin once all have, or
            // are left off theirs where nothing more would move them (#7044).
            // A walk to a place no longer pending (its member left) ends here too. A member of any activity with
            // places that is already acting on its own (a harvest's pick sent as the offer was accepted, a tea made
            // while a hug is accepted) is placed where it stands: the place walk, a walk of its own Soul, would end
            // that act (`claim-taken`, intents rule 10). Its moves, if any, begin from there or are left out, as for
            // a seated member.
            let moving = b.runner.running_bodies();
            let place_walks = b.place_walks();
            let (acting, mut todo): (Vec<_>, Vec<_>) = e
                .pending_places(&b.runner.controller, &moving, &place_walks, &mut b.town)
                .into_iter()
                .partition(|t| self.forms.acting(t.1));
            // The members of an activity whose entry gives them their steps walk under their joins (the fifth order),
            // each walk said as its step once it is under way.
            let mut joins = e.member_joins(&todo);
            let regular = todo.len();
            e.step_clears_give_way(|body| {
                self.forms.forms.running(body)
                    || self.forming.iter().any(|(_, act, ..)| act.body == body)
            });
            // #11082: an act that somebody in a build's way is at, and one that goes on until they stop it.
            let forms = &self.forms.forms;
            let tree = self.replica.tree();
            e.those_asked(|body| (forms.running(body), forms.is_down(tree, body)));
            e.member_builds(
                self.replica.tree(),
                &self.engine_acts,
                b,
                now,
                &mut todo,
                &mut joins,
                |a, body| {
                    self.forms.acting(body)
                        || self.moving.iter().any(|(_, m)| m.body == body)
                        || self.forming.iter().any(|(_, act, ..)| act.body == body)
                        || (moving.contains(&body) && !place_walks.contains(&(a, body)))
                },
                &place_walks,
            );
            for body in e.acts_to_end() {
                let tree = self.replica.tree();
                self.forms.leave(tree, Some(&mut *b), body, None, now);
            }
            // #8641: a member's step with its load is a crew's walk too.
            e.tell_laden(b);
            let (mut taken, walked) =
                b.take_places_facing(&todo, &joins, regular, |crew, body, join| {
                    e.leads_held_walk(self.replica.tree(), crew, body, join)
                });
            e.build_places_taken(
                self.replica.tree(),
                b,
                &todo[regular..],
                &joins,
                &mut taken,
                now,
            );
            taken.placed.extend(acting.iter().map(|t| (t.0, t.1)));
            e.placed(self.replica.tree(), &mut b.runner.controller, &taken, now);
            if !joins.is_empty() {
                e.member_steps_said(
                    self.replica.tree(),
                    &mut b.runner.controller,
                    &todo,
                    &walked,
                    &joins,
                    now,
                );
            }
        }
    }

    /// The seat a sit by kind takes as its form starts (#3178), on the clock thread, one sit at a time: the thing of the
    /// selector's kind in its node, whose own sit form (a walk to its nearest free slot, then the sit) a named sit runs,
    /// with the free slot nearest the body ([`Bodies::seat_by_kind`]); a seat another run is on its way to and a thing
    /// private to another are not free. Its form then takes the slot as for a named sit, so a burst of sits fills
    /// every seat. None free is refused `place.none-free`, naming the next step: the nearest free seat of another
    /// kind there, else to wait for a seat to be left; no seat of the kind there at all, `place.none-of-kind`, which
    /// waiting never clears.
    ///
    /// From the open ground (the selector's node is the town's ground) a seat in a place on it (a hall, a room of a
    /// building) is named by that place's id ([`Clock::place_named`]), which the client reads as its title as `look`
    /// names places, and how far it is: the bound seat's, in the words its act's end writes (the second of the pair);
    /// none free, the nearest seat of the kind the Soul may use, in the refusal. Elsewhere, and for a seat right on
    /// the open ground, the words are as before.
    fn seat_by_kind(
        &self,
        selector: &Selector,
        asked: &Intent,
        body: Id,
        now: Micros,
    ) -> Result<((Id, String), Option<String>), Refusal> {
        let Selector::FreeSlot { kind, node, .. } = selector;
        let kind = kind.as_str();
        let (tree, room) = (self.replica.tree(), replica::world_model::show(*node));
        let refused = |name, detail: String| Err(Refusal { name, detail });
        let Some(b) = self.bodies.as_ref() else {
            return refused("bodies-off", "the world has no bodies".into());
        };
        if b.runner.controller.body(body).is_none() {
            return refused("body-unknown", replica::world_model::show(body));
        }
        let soul = match asked.actor {
            Actor::Soul(s) => s,
            _ => body,
        };
        // The seat's own sit form, read as a named sit's: the intent aimed at the thing, with no arguments.
        let probe = std::cell::RefCell::new(Intent {
            parameters: BTreeMap::new(),
            ..asked.clone()
        });
        // #8920: hiding before privacy. A seat not everyone may see is sat on by nobody (#8878, #3915), whoever sees it:
        // never bound, named as the nearest, counted as a seat of the kind there, or told how far it is.
        let seen = |t: Id| !self.closed.hidden_from_all(tree, t);
        let mine = |t: Id| seen(t) && replica::who_may::private_to(tree, t, soul).is_none();
        let fits = |t: Id| {
            probe.borrow_mut().target = Some(Target::Node(t));
            mine(t) && self.forms.fixture_sit(tree, &probe.borrow())
        };
        let taken = |t: Id, s: u64| self.forms.seat_reserved(b, t, s, body, now);
        // From the open ground: the place on it holding seat `t`, `gap` µm² away, and how far, in metres to 0.1 m.
        let outdoors = *node == b.town.ground;
        let place = |t: Id, gap: i128| {
            let named = replica::world_model::show(place_of(tree, t, *node)?);
            let dm = (u128::try_from(gap).unwrap_or(0).isqrt() + 50_000) / 100_000;
            Some(format!("in {named}, {}.{} m away", dm / 10, dm % 10))
        };
        if let Some((t, gap)) = b.seat_by_kind(*node, Some(kind), body, &fits, &taken) {
            let form = asked.verb.as_str().split_once(':').map_or("sit", |f| f.1);
            let words = outdoors
                .then(|| place(t, gap))
                .flatten()
                .map(|p| format!("{kind} {} {p}", replica::world_model::show(t)));
            return Ok(((t, form.to_owned()), words));
        }
        // The next step: the nearest free seat of any kind there, else to wait (only where a seat of the kind is).
        let other = b
            .seat_by_kind(*node, None, body, &fits, &taken)
            .map(|(t, _)| {
                let of = tree
                    .handle(t)
                    .and_then(|h| tree.node(h))
                    .map_or(String::new(), |n| {
                        replica::world_model::plain(n.kind().as_str()).to_owned()
                    });
                format!(
                    "the nearest free place to sit there is {} ({of}): sit on it",
                    replica::world_model::show(t)
                )
            });
        if !b.has_kind(*node, kind, &seen) {
            return refused(
                "place.none-of-kind",
                format!(
                    "no {kind} to sit on in {room}{}",
                    other.map_or(String::new(), |o| format!("; {o}"))
                ),
            );
        }
        // From the open ground, the place holding the nearest seat of the kind the Soul may use (each one held).
        let near = outdoors
            .then(|| b.nearest_of_kind(*node, kind, body, &|t| mine(t)))
            .flatten()
            .and_then(|(t, gap)| place(t, gap))
            .map_or(String::new(), |p| format!(" (the nearest {kind} is {p})"));
        refused(
            sim::commit::bind::NONE_FREE,
            match other {
                Some(o) => {
                    format!("no {kind} free in {room}{near}; {o}, or wait for one to be left")
                }
                None => {
                    format!(
                        "every place to sit in {room} is held, or nobody can stand at it{near}: wait for one to be left"
                    )
                }
            },
        )
    }

    /// A sit list holding a sit by kind (#3178), started rank by rank as its form starts: a run of named ranks with
    /// the caller's arguments, as any act's candidates; a selector's seat bound then ([`Clock::seat_by_kind`]), with
    /// no arguments, its form's own pick taking the chosen thing's free slot. The first that starts is the act, and
    /// only a selector's seat has its place named in the act's end; none, the first rank's refusal.
    #[allow(clippy::too_many_arguments)]
    fn start_ranked(
        &mut self,
        id: Id,
        ranks: &[Rank],
        asked: &Intent,
        body: Id,
        args: &acts::Args,
        intent: sim::forms::Intent,
        tick: u64,
        now: Micros,
    ) -> Result<sim::forms::Asked, Refusal> {
        let none = acts::Args::default();
        let mut first = None;
        let mut at = 0;
        while at < ranks.len() {
            let (candidates, args, place) = match &ranks[at] {
                Rank::Kind(selector) => {
                    at += 1;
                    match self.seat_by_kind(selector, asked, body, now) {
                        Ok((c, place)) => (vec![c], &none, place),
                        Err(r) => {
                            first.get_or_insert(r);
                            continue;
                        }
                    }
                }
                Rank::Offered(form) => {
                    at += 1;
                    match self.start_offered(id, form, asked, body, args, intent, tick, now) {
                        Ok(a) => return Ok(a),
                        Err(r) => {
                            first.get_or_insert(r);
                            continue;
                        }
                    }
                }
                Rank::Named(..) => {
                    let mut run = Vec::new();
                    while let Some(Rank::Named(t, form)) = ranks.get(at) {
                        run.push((*t, form.clone()));
                        at += 1;
                    }
                    (run, args, None)
                }
            };
            match self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                &candidates,
                args,
                intent,
                tick,
                now,
            ) {
                Ok(a) => {
                    if let Some(p) = place {
                        self.chosen.insert(id, p);
                    }
                    return Ok(a);
                }
                // A rank's own step is about a thing its Soul did not name: words alone.
                Err(r) => {
                    first.get_or_insert(r.words_only());
                }
            }
        }
        Err(first.unwrap_or_else(|| Refusal {
            name: "no_candidate",
            detail: String::new(),
        }))
    }

    /// A bare act word (#7290): `form` started on what the body holds, where the form needs its thing in the hand
    /// (#12045), else on the nearest thing near that offers it and whose own start admits the
    /// body (its free places, its needs, its reach), trying the nearest [`OFFERED_TRIES`] in order. A thing with places
    /// is near when one is free on the body's own floor. The walk there is the form's own: one blocked on the way ends
    /// the act blocked, and is not handed to the next: only a list of named things goes on ([`Clock::next_listed`]),
    /// as its Soul chose each of them. The act's end names the
    /// thing chosen and how far it was. None admitting it, refused as the nearest refused, naming the nearest
    /// [`OFFERED_NAMED`] that offer it; none offering it, `form-not-offered`.
    #[allow(clippy::too_many_arguments)]
    fn start_offered(
        &mut self,
        id: Id,
        form: &str,
        asked: &Intent,
        body: Id,
        args: &acts::Args,
        intent: sim::forms::Intent,
        tick: u64,
        now: Micros,
    ) -> Result<sim::forms::Asked, Refusal> {
        let refused = |name, detail: String| Err(Refusal { name, detail });
        let Some(b) = self.bodies.as_ref() else {
            return refused("bodies-off", "the world has no bodies".into());
        };
        let tree = self.replica.tree();
        let Some((frame, at)) = b.pose(body) else {
            return refused("body-unknown", replica::world_model::show(body));
        };
        let root = tree.root();
        let from = tree
            .handle(frame)
            .and_then(|h| sim::ground::scene::xform_to(tree, h, root).ok())
            .and_then(|x| x.point(at).ok());
        let soul = self.soul_of(asked.actor, body);
        let c = &b.runner.controller;
        // #8901: a thing kept from the Soul in a closed container is not there for it: never tried, named or counted.
        let may = |t: Id| {
            t != body
                && c.body(t).is_none()
                && (replica::who_may::in_hand(tree, t, body)
                    || replica::who_may::kept_from(tree, t, (soul, body)).is_none())
                && !self.forms.hides_from(tree, t, body)
                && !self.forms.lacks_place(tree, &b.slots, t, form)
        };
        // What offers the form is said first: a world where nothing does refuses it so, wherever the body stands.
        let all = self
            .forms
            .offering(tree, form, (body, from.unwrap_or(Vec3::ZERO)), &may);
        if all.is_empty() {
            return refused("form-not-offered", format!("nothing here offers {form}"));
        }
        if from.is_none() {
            return refused("body-unknown", replica::world_model::show(body));
        }
        // Near: a thing with places has one free on the floor the body stands on (the walk's own floor, as a sit by
        // kind keeps to its room); every place held, or on another floor, it is passed over before any try.
        // A seated or lying body's frame is its seat's thing: its floor is that seat's.
        let floor = b.slots.held_place(body).map_or(frame, |p| p.floor);
        // The thing whose place the body holds stays near: its own form judges a sit asked from it (#7272).
        let held = b.slots.held_by(body);
        let open = |t: Id| match b.slots.place(t) {
            None => true,
            Some(_) if held == Some(t) => true,
            Some(_) => b
                .slots
                .free_unless(c, body, t, &|s| {
                    self.forms.seat_reserved(b, t, s, body, now)
                })
                // #10926: or the place the form names itself is free, one the world gives nobody unasked.
                .or_else(|| {
                    crate::edit_places::named_by(tree, &self.boot, t, form)
                        .filter(|s| !self.forms.seat_reserved(b, t, *s, body, now))
                })
                .and_then(|s| b.slots.place_in(t, s))
                .is_some_and(|p| p.floor == floor),
        };
        let near: Vec<_> = all.iter().filter(|(_, t, _)| open(*t)).cloned().collect();
        let away = |gap: i128| {
            if gap == acts::IN_HAND {
                return "in your hand".to_owned();
            }
            let dm = (u128::try_from(gap).unwrap_or(0).isqrt() + 50_000) / 100_000;
            format!("{}.{} m away", dm / 10, dm % 10)
        };
        let named = |few: &[(i128, Id, String)]| {
            few.iter()
                .map(|(gap, t, kind)| {
                    format!("{kind} {} ({})", replica::world_model::show(*t), away(*gap))
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        if near.is_empty() {
            let few = &all[..all.len().min(OFFERED_NAMED)];
            return refused(
                "form-none-near",
                format!(
                    "nothing free on this floor offers {form}; the nearest that do: {}",
                    named(few)
                ),
            );
        }
        let mut first: Option<Refusal> = None;
        for (gap, t, kind) in near.iter().take(OFFERED_TRIES) {
            match self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                body,
                &[(*t, form.to_owned())],
                args,
                intent,
                tick,
                now,
            ) {
                Ok(a) => {
                    self.chosen.insert(
                        id,
                        format!("{kind} {} {}", replica::world_model::show(*t), away(*gap)),
                    );
                    return Ok(a);
                }
                Err(r) => {
                    first.get_or_insert(r.words_only());
                }
            }
        }
        let r = first.expect("at least one tried");
        let few = &near[..near.len().min(OFFERED_NAMED)];
        Err(Refusal {
            name: r.name,
            detail: format!(
                "{}{}the nearest that offer {form}: {}",
                r.detail,
                if r.detail.is_empty() { "" } else { "; " },
                named(few)
            ),
        })
    }

    /// An act on named things (#8276): the first of its alternatives still to try that can start, best first, each
    /// checked now. None can: the first's refusal, with every other's once a walk of the list was blocked.
    fn start_listed(
        &mut self,
        id: Id,
        act: Act,
        args: acts::Args,
        intent: sim::forms::Intent,
        tick: u64,
        now: Micros,
    ) -> Result<sim::forms::Asked, Told> {
        let mut l = self.listed.remove(&id).map(|(.., l)| l).unwrap_or_default();
        let walked = !l.failed.is_empty();
        // Gone since, or given a later act of its own, the body tries no more of the list: it ends as it would have.
        if walked && (self.later_act(id, act.body, l.blocked) || !self.body_here(act.body)) {
            l.next = act.candidates.len();
        }
        let mut first = None;
        while let Some(c) = act.candidates.get(l.next) {
            l.next += 1;
            match self.forms.start(
                self.replica.tree(),
                self.bodies.as_mut(),
                act.body,
                &[(c.this, c.form.clone())],
                &args,
                intent,
                tick,
                now,
            ) {
                Ok(a) => {
                    if act.candidates.len() > 1 {
                        self.listed.insert(id, (act, intent, args, l));
                    }
                    return Ok(a);
                }
                Err(r) => {
                    first.get_or_insert_with(|| r.clone());
                    l.failed.push((c.clone(), r.words_only()));
                }
            }
        }
        // The first's own step goes with its words (#9480); the whole list's refusal has none.
        let whole = || l.refusal().map(Told::from);
        Err(if walked { whole() } else { first }.unwrap_or_else(|| {
            Told::from(Refusal {
                name: "no_candidate",
                detail: String::new(),
            })
        }))
    }

    /// The walk to the alternative a list had started ended blocked, `why` saying by what, before anything of it was
    /// done (#8276): the next is started at the coming tick, as a new act's is ([`Clock::start_listed`]), within the
    /// same intent's expiry, unless the body has a later act of its own ([`Clock::later_act`]) by then, or is gone. `false` when the act ends here instead:
    /// not such a list, or not such an end; with none left, its refusal is the whole list's.
    pub(super) fn next_listed(
        &mut self,
        id: Id,
        why: &mut Option<String>,
        how: &mut String,
    ) -> bool {
        let Some((act, intent, args, mut l)) = self.listed.remove(&id) else {
            return false;
        };
        if !self.forms.stopped_short(id) {
            return false;
        }
        let Some(at) = l.next.checked_sub(1).and_then(|n| act.candidates.get(n)) else {
            return false;
        };
        l.failed.push((
            at.clone(),
            Refusal {
                name: acts::BLOCKED,
                detail: why.clone().unwrap_or_default(),
            },
        ));
        l.blocked = self.tick;
        if l.next < act.candidates.len() && !self.later_act(id, act.body, l.blocked) {
            self.forming.push((id, act.clone(), intent, args.clone()));
            self.listed.insert(id, (act, intent, args, l));
            return true;
        }
        if let Some(r) = l.refusal() {
            *how = r.name.to_owned();
            *why = Some(r.detail);
        }
        false
    }

    /// Whether `body` was given another intent, by any door (a walk, a sit, a form, a standing order, an engine act
    /// answered at once, even words), after intent `id` and in tick `since` or later, or holds a form run: a list of
    /// `id` then tries no more (#8276). One taken earlier, while the list's run went on, did not end that run: it goes
    /// beside it, unless it is still open (a walk or sit at its checker, a sit, lie or rise waiting for its reach, a
    /// lift waiting for its way). So a list never takes the legs from a later act, and at worst ends where it ended
    /// before #8276.
    fn later_act(&self, id: Id, body: Id, since: i64) -> bool {
        let this_tick = self
            .inputs
            .iter()
            .any(|i| matches!(i, Input::Intent { id: k, soul, .. } if *soul == body && *k > id));
        this_tick
            || self
                .taken
                .get(&body)
                .is_some_and(|(k, at)| *k > id && *at >= since)
            || self.open.iter().any(|(k, o)| *k > id && o.body == body)
            || self.forms.forms.running(body)
    }

    /// Whether `body` is still among the bodies (a Soul that left has none).
    fn body_here(&self, body: Id) -> bool {
        self.bodies
            .as_ref()
            .is_some_and(|b| b.runner.controller.body(body).is_some())
    }

    /// Hands the form acts taken since the last tick to the form runner (C2): each starts its run, joins the one
    /// going for its intent, gets its first receipt again, or is refused by name.
    pub(super) fn start_forms(&mut self, now: Micros) {
        let tick = u64::try_from(self.tick).unwrap_or(0);
        // One snapshot of the bodies for all of this tick's starts: none of them moves a body (S10).
        self.forms.hold_sight();
        for (id, act, intent, args) in std::mem::take(&mut self.forming) {
            let by_kind = self.by_kind.remove(&id);
            let Some(o) = self.open.get(&id) else {
                continue;
            };
            let (actor, sequence, body) = (o.actor, o.sequence, o.body);
            if expired(o.expiry, now) {
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            let again = self.listed.contains_key(&id);
            let r = match by_kind {
                Some((ranks, asked)) => self
                    .start_ranked(id, &ranks, &asked, act.body, &args, intent, tick, now)
                    .map_err(Told::from),
                None => self.start_listed(id, act, args, intent, tick, now),
            };
            // #11276: a vehicle's own steer is the engine's to drive and to answer, with the steers of this tick below.
            if let Some((vehicle, params, nowhere)) = self.forms.steers(id) {
                if let Some((e, said)) = self.engine.as_mut().zip(nowhere) {
                    // #11936: gathered only for one who sits in it while it stands: anybody else is refused all the same.
                    let sits = self.bodies.as_ref().is_some_and(|b| {
                        let seated = b.slots.seated();
                        (seated.iter()).any(|&(who, thing, _)| who == body && thing == vehicle)
                    });
                    let asks = match sits && e.drive_stands(vehicle) {
                        true => (self.forms).drive_places(self.replica.tree(), body, vehicle, now),
                        false => Vec::new(),
                    };
                    e.steers_nowhere(id, engine::driven::Where::new(said, asks));
                }
                self.engine_acts.push(engine::Act {
                    id,
                    soul: match actor {
                        Actor::Soul(s) => s,
                        _ => body,
                    },
                    body,
                    verb: engine::Verb::Steer,
                    target: Some(vehicle),
                    params,
                });
                continue;
            }
            match r {
                Ok(sim::forms::Asked::Applied(_)) => {
                    self.form_ended(id, "done".into(), None, None, Default::default(), now)
                }
                Ok(sim::forms::Asked::Started(run)) => self.form_started(id, run, now),
                Ok(_) => {}
                // A list whose last alternatives cannot start ends as the run before them would have (#8276).
                Err(r) if again => {
                    let r = r.words_only();
                    self.form_ended(
                        id,
                        r.name.to_owned(),
                        Some(r.detail),
                        None,
                        Default::default(),
                        now,
                    )
                }
                Err(r) => self.end(id, |c| c.told(actor, sequence, body, &r)),
            }
        }
        self.forms.release_sight();
        // Lifts whose ways came back run again first, in the order they were asked (0.135 R2); a lift whose deadline
        // passed waits no longer, and its way is dropped, as is the way of a lift ended any other way since.
        let mut acts = Vec::new();
        if let Some(e) = self.engine.as_mut() {
            for (ask, way) in std::mem::take(&mut self.ways_back) {
                // #7793: a take-apart crew's own way, no lift's.
                if ask.back_to.is_some() {
                    e.lay_way_back(&ask, way);
                    continue;
                }
                if !self.open.contains_key(&ask.intent) {
                    e.way_late(ask.intent);
                    continue;
                }
                acts.extend(e.way_back(ask, way));
            }
            // #4932: and the steers whose ways came back; the world's own go to the engine's tick.
            for (ask, found) in std::mem::take(&mut self.drives_back) {
                if let Some(id) = ask.intent.filter(|id| !self.open.contains_key(id)) {
                    e.way_late(id);
                    continue;
                }
                acts.extend(e.drive_back(ask, found));
            }
            // #5067: acts held while a carry's lift or set-down ran, whose track has ended: run again, answered now.
            acts.extend(e.reruns());
            self.engine_done.extend(e.answered());
            // #9223: what the forms have put into a hand this tick is there for the holds and the acts below.
            e.forms_wrote(&self.forms.forms.out);
            // #9110: the members whose walks ended take their holds, once a crew.
            if let Some(b) = self.bodies.as_ref() {
                e.walk_ends_hold(self.replica.tree(), &b.runner.controller, &b.town, now);
            }
        }
        // The way thread ended: every lift still waiting for a way is refused by name, and none waits again.
        if std::mem::take(&mut self.ways_gone) {
            if let Some(e) = self.engine.as_mut() {
                e.lay_ways_gone();
                e.routes_off();
                e.drives_off();
            }
            let waiting = self
                .engine
                .as_ref()
                .map(Engine::waiting_ids)
                .unwrap_or_default();
            for id in waiting {
                let steer = self.engine.as_ref().is_some_and(|e| e.steer_waits(id));
                let why = if steer {
                    "way-search-off"
                } else {
                    "carry-way-off"
                };
                if let Some(e) = self.engine.as_mut() {
                    e.way_late(id);
                }
                if let Some(o) = self.open.get(&id) {
                    let (actor, sequence) = (o.actor, o.sequence);
                    self.end(id, |c| c.refusal(actor, sequence, why));
                }
            }
        }
        // #10932: what the steps offered in this tick is each giver's own give, in the order the steps were done, asked
        // of the same rules as one its client sends. Its entries are its act's: written, or refused, with them.
        for o in self.forms.forms.take_offered() {
            let Some(e) = self.engine.as_ref() else {
                break;
            };
            let live = self.replica.tree();
            let written = e.as_written(live);
            let tree = written.as_ref().unwrap_or(live);
            let Some(a) = e.give_of_step(tree, &o, now) else {
                continue;
            };
            let made = match self.hidden_acted(tree, &a, false) {
                Some(gone) => Err(acts::gone_words(gone)),
                None => match (self.engine.as_mut(), self.bodies.as_mut()) {
                    (Some(e), Some(b)) => e
                        .act_told(
                            self.replica.tree(),
                            &mut b.runner.controller,
                            &mut b.slots,
                            &b.town,
                            &a,
                            now,
                        )
                        .map(|()| e.give_made(o))
                        .map_err(|t| t.refusal.to_string()),
                    _ => continue,
                },
            };
            if let Err(why) = made {
                eprintln!("worldd: a step's offer was not made: {why}");
            }
        }
        acts.append(&mut self.engine_acts);
        for a in acts {
            let Some(o) = self.open.get_mut(&a.id) else {
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            // Earlier acts in the same tick may have replaced the join. Never
            // let an old leave release a new member. From here on the engine
            // owns the usual safe checkpoint and any parked answer.
            if let Some(join) = o.private_leave.take()
                && (self.engine.as_ref().and_then(|e| e.leave_join(&a)) != Some(*join)
                    || self
                        .life
                        .as_ref()
                        .is_some_and(|l| l.life.body_of(a.soul) != Some(a.body)))
            {
                self.end(a.id, |c| c.refusal(actor, sequence, "act.not-written"));
                continue;
            }
            // #8921: the hiding rule asked again as the act runs: a held act run again, or a lift whose way came back,
            // may name a thing shut away since its intake. It ends as not there, as at intake; nothing it names has
            // moved, and the way it waited for is dropped.
            let written = self
                .engine
                .as_ref()
                .and_then(|e| e.as_written(self.replica.tree()));
            let tree = written.as_ref().unwrap_or(self.replica.tree());
            if let Some(gone) = self.hidden_acted(tree, &a, false) {
                if let Some(e) = self.engine.as_mut() {
                    e.way_late(a.id);
                }
                let r = Refusal {
                    name: "thing-missing",
                    detail: acts::gone_words(gone),
                };
                self.end(a.id, |c| c.refused(actor, sequence, &r));
                continue;
            }
            if let Some(t) = self.gift_ruled_out(tree, &a, now) {
                self.end(a.id, |c| c.told(actor, sequence, a.body, &t));
                continue;
            }
            let r = match (self.engine.as_mut(), self.bodies.as_mut()) {
                (Some(e), Some(b)) => {
                    e.controller_tick = Some(b.runner.tick);
                    // #4932: whoever is on the way into what is steered, for its driver to wait for.
                    if let (engine::Verb::Steer, Some(t)) = (a.verb, a.target) {
                        e.steer_leaves(t, self.forms.forms.comers(t).collect());
                    }
                    match e.site_free(self.replica.tree(), b, &a, now) {
                        Err(taken) => Err(taken),
                        Ok(()) => e.act_told(
                            self.replica.tree(),
                            &mut b.runner.controller,
                            &mut b.slots,
                            &b.town,
                            &a,
                            now,
                        ),
                    }
                }
                _ => Err(Told::from(Refusal {
                    name: "engine-acts-off",
                    detail: "the world has no rules or no bodies for them".into(),
                })),
            };
            // A fit can outlast the ordinary act deadline. Allow the final sample, checker
            // dispatch and commit ticks. run_started still caps this at the caller's expiry.
            if r.is_ok()
                && let Some((end, until)) = self.engine.as_mut().and_then(|e| e.put_started(&a))
            {
                let due = until.saturating_add(self.tick_us.saturating_mul(3));
                self.run_started(a.id, due, Some(end), now);
            }
            let waits = self.engine.as_ref().is_some_and(|e| e.waits(a.id));
            // #9568: a set-down's asker hears that the world has begun on it: its landing is being judged, or its load
            // is on its way down. Its deadline stays, nothing is logged, and its own answer follows, done or refused.
            if r.is_ok()
                && self.engine.as_ref().is_some_and(|e| e.set_down_begun(a.id))
                && let Some(o) = self.open.get_mut(&a.id)
                && let Some(due) = o.untold.take()
            {
                let left = due.saturating_sub(now);
                self.progress
                    .push((a.id, o.waiters.clone(), actor, sequence, left, None));
            }
            match r {
                // A take or a seating is answered at its commit through the walkers' maps (0.135 A2); a lift that
                // names where its front goes when its way comes back (0.135 R2).
                Ok(()) if a.verb.deferred() || waits => {}
                Ok(()) => self.engine_done.push(a.id),
                // #9186: a put whose search goes on is asked again at the next tick, and answered when it ends.
                Err(t) if t.refusal.name == crate::assembly::SEARCHING => {
                    if let Some(e) = self.engine.as_mut() {
                        e.ask_again(a);
                    }
                }
                // #8833: with the place to stand its refusal names, when it names one.
                Err(mut t) => {
                    // #11936: and the act a steer that named no place is told to send.
                    if let Some(next) = self.engine.as_mut().and_then(|e| e.where_next(a.id)) {
                        t.next = Some(next);
                    }
                    self.end(a.id, |c| c.told(actor, sequence, a.body, &t));
                }
            }
        }
        // A kept leave outlasts the action deadline (#9559: any crew's, not only a joined build's). Report the wait
        // without moving that deadline or renewing the original intent: its one end is its receipt or a refusal.
        if let Some(e) = self.engine.as_mut() {
            let interval = self.deadline.min(10_000_000);
            for id in e.departure_notices(now, interval) {
                let Some(o) = self.open.get(&id) else {
                    continue;
                };
                if !o.waiters.is_empty()
                    && !expired(o.expiry, now)
                    && !self.progress.iter().any(|p| p.0 == id)
                {
                    self.progress.push((
                        id,
                        o.waiters.clone(),
                        o.actor,
                        o.sequence,
                        LEAVE_SAID_FOR.min(o.expiry.saturating_sub(now)),
                        None,
                    ));
                }
            }
        }
        // The ways the lifts asked for go to the way thread, each outstanding until it comes back, so lockstep waits
        // for it before the next tick as for every check.
        let asked = self
            .engine
            .as_mut()
            .map(Engine::ways_asked)
            .unwrap_or_default();
        for ask in asked {
            let id = ask.intent;
            let crews = ask.back_to.is_some();
            if self
                .ways
                .as_ref()
                .is_some_and(|tx| tx.send(engine::Search::Lift(Box::new(ask))).is_ok())
            {
                self.outstanding += 1;
                self.ways_out += 1;
                continue;
            }
            if let Some(e) = self.engine.as_mut() {
                if crews {
                    e.lay_ways_gone();
                    continue;
                }
                e.way_late(id);
            }
            if let Some(o) = self.open.get(&id) {
                let (actor, sequence) = (o.actor, o.sequence);
                self.end(id, |c| c.refusal(actor, sequence, "carry-way-off"));
            }
        }
        self.send_drives();
        // #6034: the crews' ways go the same way. With no thread to search them the crews go as before.
        let asked = self
            .engine
            .as_mut()
            .map(Engine::routes_asked)
            .unwrap_or_default();
        for ask in asked {
            if self
                .ways
                .as_ref()
                .is_some_and(|tx| tx.send(engine::Search::Crew(Box::new(ask))).is_ok())
            {
                self.outstanding += 1;
                self.ways_out += 1;
            } else if let Some(e) = self.engine.as_mut() {
                e.routes_off();
            }
        }
    }
}
