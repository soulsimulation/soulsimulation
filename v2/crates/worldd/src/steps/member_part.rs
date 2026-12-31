//! The next step of a member of a part.

use super::*;

impl Engine {
    pub(super) fn member_part(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        now: Micros,
        busy: &impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) -> R<Option<ApproachWalk>> {
        let c = &b.runner.controller;
        let stale = || refusal("member.work-changed", show(crew));
        let parent = member_parent(tree, crew).ok_or_else(stale)?;
        // #9144: a part whose raise was given up and stopped held where it leans (a body stood where it would lie) is
        // laid down by the build, since no joined Soul asks it: asked on each pass as its first member would. Refused
        // while the body still stands there (`raise.lower-blocked`), that is the build's wait.
        if let Some(part) = self.raise_given_up_held(crew) {
            let m = self
                .activities
                .members(crew)
                .and_then(|ms| ms.first().cloned())
                .ok_or_else(stale)?;
            let ask = |e: &mut Self, b: &mut crate::bodies::Bodies, verb| {
                let a = at_member(&m, crew, verb, BTreeMap::from([(1, part.to_value())]));
                let c = &mut b.runner.controller;
                e.act(tree, c, &mut b.slots, &b.town, &a, now)
            };
            let Err(no) = ask(self, b, Verb::Lower) else {
                return Ok(None);
            };
            // #9242: over somebody who stays, it is stood up again where it was going.
            let over = no.name == raise::LOWER_BLOCKED_REFUSAL;
            if over
                && self.rises_again(tree, &b.runner.controller, crew, now)?
                && ask(self, b, Verb::Raise).is_ok()
            {
                return Ok(None);
            }
            return Err(no);
        }
        if self.working(c, crew, now) || self.raise_parked(crew) || self.kept.contains_key(&crew) {
            // #8717: nothing is asked of this crew on this pass, so nothing is said of its settling either. A crew
            // whose carry is broken off and kept is not counted either: that break-off sets the part down (part 1b).
            let broken_off = self.kept.contains_key(&crew);
            // Its leader's walk is over: the build says who stands beneath, not how long that walk has stood still (#9242).
            if broken_off {
                self.led_stalls.remove(&crew);
            }
            if let Some(asm) = self.asm.as_mut() {
                asm.settled(crew);
                if broken_off {
                    asm.unstalled(crew);
                }
            }
            return Ok(None);
        }
        // #9242: held because of somebody who stands beneath its part or whom it keeps from walking on, it carries the
        // part aside, sets it down there and takes it up again once they have gone.
        if let Some(step) = self.walks_aside(tree, b, (parent, crew), now, busy) {
            return step;
        }
        self.lets_by(tree, b, (parent, crew), now);
        let c = &b.runner.controller;
        let (plan, _) = self.scope(tree, parent).ok_or_else(stale)?;
        let hands = self.activities.members(crew).ok_or_else(stale)?;
        let (goal, slot) = goal_of(tree, crew).ok_or_else(stale)?;
        // #8717 part 1b: the world has asked this crew's part set down and its place is passed over. Nothing more is
        // asked of the crew for that place while it is: no put, no second set-down as the part goes down, and the part
        // is not taken up again. The build says why.
        let carry = self.carries.get(&crew);
        let stock = carry.map(|k| k.board).or_else(|| named_load(tree, crew));
        if let Some(asm) = &self.asm
            && let Some(said) = match stock {
                Some(part) => asm.skipped_with(plan, slot, part),
                None => asm.skipped(plan, slot),
            }
        {
            return Err(said.refusal.clone());
        }
        let stock = stock.ok_or_else(stale)?;
        let m = hands.first().ok_or_else(stale)?.clone();
        let (ground, front) = stands(c, m.body)?;
        if hands.iter().any(|h| private(tree, plan, stock, h.soul)) {
            return Err(refusal("object.private", ""));
        }
        let node = |id| tree.node(tree.handle(id)?);
        let n = node(stock).ok_or_else(stale)?;
        let kind = plain(n.kind().as_str());
        let load = self.loads.get(kind).ok_or_else(stale)?;
        let asm = self.asm.as_ref().ok_or_else(stale)?;
        // #11574: a part that is only taken aside is not raised where it lies.
        let raise = if carry.is_none() && !self.own_way.has(crew) {
            self.raise_here(tree, ground, (plan, slot), stock, front)?
        } else {
            None
        };
        let takes = step_crew(load, raise.as_ref());
        if plan != goal
            || hands.len() as u64 != takes
            || node(plan).and_then(|n| n.parent()) != Some(ground)
            || hands.iter().any(|h| {
                self.follower_join(tree, h.body, h.soul) != Some((crew, h.intent))
                    || c.carried(h.body)
                    || c.body(h.body).is_none_or(|body| {
                        body.pose.frame.node != ground || body.pose.frame.slot.is_some()
                    })
            })
        {
            return Err(stale());
        }
        asm.goal_admits(tree, &self.rules, plan, slot, Some(stock))?;
        let waits = asm.structure().waits(tree, plan).ok_or_else(stale)?;
        // #11574: or it lies in the way of another of the build and is only taken aside.
        let ready = waits.get(&slot).is_some_and(Vec::is_empty);
        if !ready && !self.own_way.has(crew) {
            return Err(refusal(WAITS_FOR, show(stock)));
        }
        if carry.is_some() && self.working_part(tree, c, crew, now).is_none() {
            return Err(stale());
        }
        if carry.is_some() && !ready {
            return Err(self.lays_clear(tree, b, (parent, crew), stock, now));
        }
        // #9142: what lies on a floor of the build is taken off it and set down first.
        if carry.is_none() && lies_above(tree, stock, (plan, ground)) {
            return self
                .fetches_down(tree, b, (crew, stock), now)
                .map(|()| None);
        }
        if carry.is_some() && self.fetches.took(crew) {
            return self
                .lays_fetched(tree, b, (parent, crew), now)
                .map(|()| None);
        }
        // #9201: the leader's walk with the part lifted, counted while it comes no nearer its place. Given up (by this
        // count, by the place walker, or held up), nothing more walks: the world asks the ordinary set-down below.
        let led_goal = self
            .led
            .get(&crew)
            .filter(|l| l.walk == m.intent && l.front == m.body)
            .and_then(|l| l.goal);
        let ended_off = led_goal.filter(|g| b.retrying_place(crew, m.body, *g));
        let mut given_up = None;
        // A failed station walk records the person on that walk. None inside Some means that
        // no outside body may be named. Neither case can fall back to a nearer bystander.
        let mut off_walk = None;
        let mut fixed_stop = false;
        // #9242: given up while a carrier still tries to come to its place, not on the leader's walk.
        let mut unsettles = false;
        if carry.is_some() {
            // The count starts only while the walk is going or waits to be tried again: a leader that has arrived, or
            // whose crew waits on a refused put (#8717 counts that), is not stalled on its way. Once the build has said
            // it, the count runs on through the pause between a walk given up and the next.
            let said = self
                .led_stalls
                .get(&crew)
                .is_some_and(|l| led_stalled(l.2, now) > Stalled::Going);
            match led_goal.filter(|g| {
                let walks = walking.contains(&(crew, m.body)) || b.retrying_place(crew, m.body, *g);
                led_on(apart(front, *g), walks || said)
            }) {
                Some(goal) => {
                    let seen = led_seen(
                        self.led_stalls.get(&crew).copied(),
                        goal,
                        apart(front, goal),
                        now,
                    );
                    self.led_stalls.insert(crew, seen);
                }
                None => {
                    self.led_stalls.remove(&crew);
                }
            }
            match self.build_waits.get(&crew) {
                Some(BuildWait::Held(join, at, r)) if *join == m.intent => {
                    // Held up by a body that is not of the crew, the crew holds: such a body may go by. The way clear
                    // of it, the walk is asked again; after [`LED_SAID`] it is given up as any other. Held up by what
                    // does not leave by itself (a seated part, the ground, one of the crew), it is given up at once.
                    let by = self.held_by.get(&crew).copied();
                    let clear = |(id, at): (Id, Vec3)| {
                        hands.iter().all(|h| {
                            c.body(h.body).is_none_or(|p| {
                                apart(p.pose.position, at)
                                    > (class_radius(c, h.body) + class_radius(c, id)) * 1000
                                        + HELD_CLEAR
                            })
                        })
                    };
                    // Given up only once the walk asked again from where the crew stands is the same walk (below):
                    // another approach from here is walked first.
                    match by {
                        Some(HeldBy::Body(id, _))
                            if c.body(id).is_none_or(|p| clear((id, p.pose.position))) =>
                        {
                            self.held_by.remove(&crew);
                            self.held_over.remove(&crew);
                            self.build_waits.remove(&crew);
                        }
                        _ if self.held_over.remove(&crew) => {
                            // Keep the original cause across a refused or pending
                            // landing. A passing body never becomes a fixed stop.
                            fixed_stop = self.seated_stop(tree, crew);
                            given_up = Some((*at, r.clone()));
                        }
                        _ => {}
                    }
                }
                // #11082: nobody is in the leader's own way, but by the way of what it leads stands one whom the build has
                // named: the count goes on to its end, and the place is passed over for them.
                Some(BuildWait::Off { join, kept, .. })
                    if *join == m.intent
                        && kept.by.is_none()
                        && matches!(kept.until, Until::At(_))
                        && (self.led_stalls.get(&crew))
                            .is_some_and(|l| led_stalled(l.2, now) > Stalled::Going)
                        && (self.led_near.get(&crew).and_then(|s| s.named)).is_some_and(
                            |(id, was)| {
                                (c.body(id))
                                    .is_some_and(|p| apart(was, p.pose.position) < LED_NEARER)
                                    && self.visible_beside(tree, parent, id)
                            },
                        ) => {}
                Some(BuildWait::Off { join, at, kept, .. }) if *join == m.intent => {
                    let (why, named) = off_given_up(kept, |id| {
                        self.open_obstacle(tree, id) && self.visible_beside(tree, parent, id)
                    });
                    off_walk = Some(named);
                    given_up = Some((*at, why));
                }
                _ => {}
            }
            if given_up.is_none()
                && let Some(&(goal, _, since)) = self.led_stalls.get(&crew)
                && led_stalled(since, now) == Stalled::GivenUp
            {
                given_up = Some((goal, led_held_up(m.body, goal, LED_GIVEN_UP / 1_000_000)));
            }
        } else {
            self.led_stalls.remove(&crew);
        }
        if self
            .led_stalls
            .get(&crew)
            .is_none_or(|l| now - l.2 < LED_SAMPLE)
            && given_up.is_none()
        {
            self.led_near.remove(&crew);
        }
        if given_up.is_none()
            && walking.contains(&(crew, m.body))
            && let Some(led) = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
            && let Some(goal) = led.goal
        {
            let (_, axis) = led.turn.ok_or_else(stale)?;
            let face = sim::activity::carry::yaw_toward(axis)?;
            // The child actually started this lead under the current join.
            // Its followers move with the part, leaving the pickup behind.
            // A failed start or a holder of another support keeps its spot.
            for h in hands.iter().skip(1) {
                b.release_pickup(parent, h.body, h.intent);
            }
            if let Some(asm) = self.asm.as_mut() {
                asm.settled(crew);
            }
            return Ok(Some(ApproachWalk::Lead(m, ground, goal, face)));
        }
        let failed = |body, order| short_of_its_place(b.orders.ended(body), order);
        if let Some(asm) = self.asm.as_mut() {
            asm.failed_follow(crew, failed, |body, goal| {
                let from = c.body(body)?.pose.position;
                let radius = class_radius(c, body);
                let members = self.activities.everyone(parent).unwrap_or_default();
                c.bodies()
                    .filter(|o| o.pose.frame.node == ground && o.pose.frame.slot.is_none())
                    .filter(|o| !members.iter().any(|m| m.body == o.id))
                    .map(|o| {
                        (
                            off_way(o.pose.position, [from, goal]),
                            o.id,
                            o.pose.position,
                        )
                    })
                    .filter(|(off, id, _)| *off <= (radius + class_radius(c, *id)) * 1000)
                    .min_by_key(|(off, id, _)| (*off, *id))
                    .map(|(_, id, at)| (id, at))
            });
        }
        let occupied = |body| busy(crew, body) || b.asking(body) || b.moving(body).is_some();
        let waiting = hands.iter().any(|h| {
            occupied(h.body)
                || c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
                || c.input(h.body).is_none_or(|v| v.velocity != Vec3::ZERO)
        });
        if given_up.is_none() && waiting {
            // Only the crew's own Follow names a place to wait for. A carrier at its
            // offset, or busy with an act of its own, cannot hold up this count.
            let mut gaps = Vec::new();
            if carry.is_some() && !walking.contains(&(crew, m.body)) {
                for h in hands.iter().skip(1) {
                    if let Some(order) = b.orders.open(h.body)
                        && let Some((gap, goal)) = follow_gap(
                            &order.what,
                            m.body,
                            front,
                            c.body(h.body).ok_or_else(stale)?.pose.position,
                            occupied(h.body),
                        )
                    {
                        gaps.push((h.body, order.intent, gap, goal));
                    } else if !occupied(h.body)
                        && b.orders.open(h.body).is_none()
                        && let Some((order, gap, goal)) =
                            self.asm.as_ref().and_then(|a| a.last_follow(crew, h.body))
                        && failed(h.body, order)
                    {
                        gaps.push((h.body, order, gap, goal));
                    }
                }
            }
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            if let Some((mover, waited)) = asm.settling(crew, &gaps, LED_NEARER, now) {
                if waited >= SETTLING_SAID && asm.short(crew).is_none() {
                    let near = self
                        .beside_way(tree, c, crew, parent)
                        .filter(|&(id, _)| self.visible_beside(tree, parent, id));
                    let refusal = beside_its_way(unsettled(mover, waited), near.map(|p| p.0));
                    self.asm.as_mut().ok_or_else(stale)?.say_short(
                        crew,
                        mover,
                        near,
                        crate::assembly::Stated {
                            refusal,
                            tested: None,
                        },
                    );
                }
                if waited >= LED_GIVEN_UP {
                    given_up = Some((front, unsettled(mover, waited)));
                    unsettles = true;
                }
            }
            if given_up.is_none() {
                // The leader's walk ended short of its place and is to go again: it stays on that walk while its
                // carriers come to theirs, or each time they do its tries would count from none, for good.
                if led_goal.is_some_and(|g| b.retrying_place(crew, m.body, g)) {
                    b.stand_by.insert((crew, m.body));
                }
                return Ok(None);
            }
        }
        if given_up.is_some() {
            let mut seen = self.led_near.get(&crew).copied().unwrap_or_default();
            seen.give_up(|| self.beside_way(tree, c, crew, parent));
            self.led_near.insert(crew, seen);
        }
        let back = stands(&b.runner.controller, hands.get(1).ok_or_else(stale)?.body)?.1;
        // #9142: with some of the crew on a floor above, the part is raised beside its place, where they reach it.
        let beside = match carry {
            Some(k) => match self.beside.get(&crew) {
                Some(to) => *to,
                None => {
                    // Its look round is one of those that a pass makes one of ([`super::super::hand_up::Plans`]).
                    let up =
                        (self.activities.everyone(crew)).is_some_and(|m| m.len() > hands.len());
                    if up && given_up.is_none() && !self.hand_up_plans.turn(plan) {
                        return Ok(None);
                    }
                    let lies = k.node_at(front, back)?.1.then(k.load.turn);
                    let lies = lies.map_err(|_| invalid_station())?;
                    let to = self.raises_beside(tree, b, crew, (plan, slot), (stock, k, lies));
                    self.beside.insert(crew, to);
                    to
                }
            },
            None => None,
        };
        let c = &mut b.runner.controller;
        let standing = hands
            .iter()
            .map(|h| (h.body, h.intent, stands(c, h.body).ok().map(|s| s.1)))
            .collect();
        let mut act = |e: &mut Self, c: &mut Controller, verb, params| {
            let a = at_member(&m, crew, verb, params);
            e.act_at(tree, c, &mut b.slots, &b.town, (&a, fixed_stop), now)
                .map_err(Told::words_only)
                .map_err(would_tip)
        };
        // #9201: the walk given up, the part is set down where it is and its place passed over, as a stalled put's is
        // (#8717 part 1b). A set-down refused (a body where the part would rest) leaves the crew holding: that refusal
        // is the build's wait, asked again each pass.
        if let Some((_, why)) = given_up {
            let left = self.may_leave(tree, c, crew, now);
            if let Err(r) = left.and_then(|()| act(self, c, Verb::SetDown, BTreeMap::new())) {
                // An upright stalled over a single edge still needs its hands.
                // Once the recorded obstruction really clears, retry the walk
                // from here under all the ordinary checks, with those same hands.
                if r.name == sim::activity::carry::UNBALANCED
                    && !unsettles
                    && self.raise_specs.contains_key(kind)
                    && self.led_stalls.contains_key(&crew)
                    && let Some((id, was)) = self.led_near.get(&crew).and_then(|s| s.obstruction)
                    && retry_after_clearance(was, c.body(id).map(|p| p.pose.position), || {
                        // If the way is still occupied, watch that position.
                        // Only another move triggers another route scan.
                        let next = self.beside_way(tree, c, crew, parent);
                        self.led_near.entry(crew).or_default().obstruction = next;
                        next.is_none()
                    })
                {
                    self.led_stalls.remove(&crew);
                    self.led_near.remove(&crew);
                    self.led.remove(&crew);
                }
                // #9242: over somebody, or where it would tip, it is carried aside and set down there.
                if carried_aside::rests_elsewhere(&r) {
                    let c = &b.runner.controller;
                    let near = off_walk.unwrap_or_else(|| {
                        self.beside_way(tree, c, crew, parent)
                            .filter(|&(id, _)| self.visible_beside(tree, parent, id))
                    });
                    let why = crate::assembly::Stated {
                        refusal: beside_its_way(why, near.map(|n| n.0)),
                        tested: near.map(|n| sim::activity::Tested::Body(n.0)),
                    };
                    let stood = near.map(|n| n.1);
                    let cause = Because::Refused(carried_aside::goes_by(&r));
                    self.looks_aside(tree, b, (parent, crew), (why, stood), cause, now);
                }
                return Err(r);
            }
            if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                // Its landing is judged for the very pose it was asked at ([`Engine::judge_landing`]). A carrier that
                // walks on the spot moves the part a little each tick, and no verdict would ever fit (#9242): it stops.
                if unsettles {
                    self.led.remove(&crew);
                }
                if let Some(named) = off_walk {
                    let tested = named.map(|(body, _)| sim::activity::Tested::Body(body));
                    let asm = self.asm.as_mut().ok_or_else(stale)?;
                    return Err(asm.keep_stated(
                        crew,
                        crate::assembly::Stated {
                            refusal: why,
                            tested,
                        },
                    ));
                }
                return Err(why);
            }
            self.led_stalls.remove(&crew);
            self.led.remove(&crew);
            let old = self.led_near.remove(&crew).and_then(|s| s.named);
            // The settling sample may no longer be the person beside the crew.
            // Read the way once at the actual set-down. Keep a recorded
            // position for immediate retry when that person has already gone.
            let mut why = why;
            let near = if let Some(named) = off_walk {
                named
            } else {
                let current = self.beside_way(tree, c, crew, parent);
                match current {
                    Some((id, at))
                        if self.visible_beside(tree, parent, id)
                            && c.body(id).is_some_and(|p| p.linear == Vec3::ZERO) =>
                    {
                        why = beside_its_way(why, Some(id));
                        Some((id, at))
                    }
                    // The same body can start walking away between the request
                    // and the landing verdict. Keep where it stood for the retry,
                    // never the moving position or a different person's name.
                    _ => old
                        .filter(|&(id, at)| {
                            current.is_none_or(|(now, _)| now == id)
                                && self.visible_beside(tree, parent, id)
                                && c.body(id).is_some_and(|p| {
                                    p.linear != Vec3::ZERO
                                        || apart(at, p.pose.position) >= LED_NEARER
                                })
                        })
                        .inspect(|(id, _)| {
                            why.detail.push_str(&format!(
                                "; {} stood beside its way while the crew waited",
                                show(*id)
                            ));
                        }),
                }
            };
            let joins = self.build_joins(parent);
            self.asm.as_mut().ok_or_else(stale)?.settled(crew);
            let reason = crate::assembly::Stated {
                refusal: why,
                tested: near.map(|(body, _)| sim::activity::Tested::Body(body)),
            };
            let (place, stood) = ((plan, slot), near.map(|(_, at)| at));
            let (c, who) = (&b.runner.controller, (parent, crew));
            return Err(self.went_there(tree, c, who, place, reason, now, |asm, r| {
                asm.skip(tree, place, r, joins, stood, now)
            })?);
        }
        let Some(carry) = carry else {
            if n.parent() != Some(ground) || n.slot().is_some() {
                return Err(stale());
            }
            let mut params = BTreeMap::from([(1, stock.to_value())]);
            let verb = if raise.is_some() {
                params.extend([(4, plan.to_value()), (5, Value::Uint(slot))]);
                Verb::Raise
            } else {
                Verb::Take
            };
            act(self, c, verb, params)?;
            return Ok(None);
        };
        let errand = Errand {
            part: stock,
            goal: (plan, slot),
            lifted: carry.track.first().map_or(0, |s| s.0),
        };
        let (c, at) = (&b.runner.controller, (front, back));
        // #9142: from where its walk ended off a pose of its way, it goes on to the next.
        if let Some(pose) = ended_off {
            self.past_off(tree, c, (crew, now), errand, at, pose);
        }
        match self.on_route(tree, c, crew, errand, at, now) {
            Next::Free => {}
            Next::Wait => return Ok(None),
            Next::Go(point, face) => return Ok(Some(ApproachWalk::Leg(m, ground, point, face))),
            Next::Turn(h) => {
                let v = [h[0], 0, h[1]].map(replica::sky::int).to_vec();
                let turn = BTreeMap::from([(3, Value::Array(v))]);
                let a = at_member(&m, crew, Verb::Turn, turn);
                let c = &mut b.runner.controller;
                let turned = self.act(tree, c, &mut b.slots, &b.town, &a, now);
                if turned.is_err() || !self.turning_crew(&b.runner.controller, crew) {
                    self.route_over(crew);
                }
                return Ok(None);
            }
            Next::Blocked(reason, stood) => {
                return Err(self.no_way_there(
                    tree,
                    b,
                    (parent, crew),
                    &m,
                    (plan, slot),
                    reason,
                    stood,
                    now,
                )?);
            }
        }
        let c = &mut b.runner.controller;
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
        let (center, turn) = carry.node_at(front, back)?;
        let load = &carry.load;
        let orientation = turn.then(load.turn).map_err(|_| invalid_station())?;
        let pos = center
            .minus(Vec3::new(0, load.carried, 0))
            .and_then(|p| p.plus(Vec3::new(0, load.rest, 0)))
            .and_then(|p| p.minus(orientation.rotate(load.middle)?))
            .map_err(|_| invalid_station())?;
        let actual = (pos, orientation);
        let (point, face) = if let Some(&spec) = self.raise_specs.get(kind)
            && load.lies_along(actual.1)?.is_some()
        {
            let laid = Laid {
                spec,
                actual,
                front,
            };
            match self.lays_to_raise(tree, b, crew, &m, (ground, plan, slot), &laid, now) {
                Ok(Some(to)) => to,
                Ok(None) => return Ok(None),
                Err(r) => {
                    let place = (plan, slot);
                    return Err(self.refused_there(tree, b, (parent, crew), &m, place, r, now));
                }
            }
        } else if let Some((at, q)) = beside {
            let (at, face) = guide(carry, at, q)?;
            if apart(front, at) <= skills::route::AT_SPOT {
                // Led there once: from here on the put says where it goes, as for any part.
                if !crate::assembly::turned_as_seated(turn, q)? {
                    let axis = face
                        .rotate(Vec3::new(1_000_000, 0, 0))
                        .map_err(|_| invalid_station())?;
                    let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
                    act(self, c, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
                    if self.turning_crew(c, crew) {
                        return Ok(None);
                    }
                }
                self.beside.insert(crew, None);
                return Ok(None);
            }
            (at, face)
        } else {
            let asked = crate::assembly::Asked {
                part: stock,
                goal: (plan, slot),
                held: actual.0,
                crew: standing,
            };
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            asm.approaches.remove(&crew);
            // #8717: a put let begin and turned back each time is not asked for ever.
            let given_up = asm.given_up(crew);
            let r = if let Some((why, _)) = &given_up {
                why.refusal.clone()
            } else {
                asm.unstate(crew);
                // #9186: a put refused after a search is asked again once a second while its crew is where it was, and
                // while that search goes on the build says what the last one ended with. A first search that goes on
                // reports progress separately, without counting a refusal or starting a stall.
                if let Some(r) = asm.kept_put(crew, &asked, now, false) {
                    r
                } else {
                    let put = BTreeMap::from([(1, plan.to_value()), (2, Value::Uint(slot))]);
                    let r = act(self, c, Verb::Put, put);
                    let asm = self.asm.as_mut().ok_or_else(stale)?;
                    match r {
                        Ok(()) => {
                            asm.let_begin(crew, now);
                            return Ok(None);
                        }
                        Err(r) if r.name == crate::assembly::SEARCHING => {
                            match asm.kept_put(crew, &asked, now, true) {
                                Some(r) => r,
                                None => {
                                    RoomCheck::observe(
                                        &mut self.room_checks,
                                        parent,
                                        crew,
                                        asked,
                                        now,
                                    );
                                    return Ok(None);
                                }
                            }
                        }
                        Err(r) => {
                            asm.keep_put(crew, asked, &r, now);
                            r
                        }
                    }
                }
            };
            // #8717 part 1b: a put refused for what is at rest and cannot be carried away is counted from its first
            // refusal, and again only when the part is nearer its place than it has been. When its time is up the
            // world asks the ordinary set-down, and the place is passed over once the part is on its way down. A
            // set-down that is refused leaves the crew holding: that refusal is then the build's wait, asked again
            // each pass.
            let off = tree
                .handle(plan)
                .zip(tree.handle(ground))
                .and_then(|(th, gh)| sim::ground::scene::slot_points(tree, th, gh).ok())
                .and_then(|v| v.into_iter().find(|(k, _)| *k == slot))
                .map_or(i64::MAX, |(_, p)| apart(actual.0, p));
            // #8717 part 2: a body in the way, or a thing that can be carried away, is counted the same way for a
            // minute ([`crate::assembly::STALLED_CLEARABLE`]): the body may walk off or a Soul take the thing. So is a
            // refusal that states no fact: what would clear it is not known, and no crew holds its part for good.
            let asm = self.asm.as_mut().ok_or_else(stale)?;
            let tested = match &given_up {
                Some((why, _)) => why.tested,
                None => asm.tested(crew, &r),
            };
            let cause = crate::assembly::Stall::of(tested);
            let up = asm.stalls(crew, now, cause, off, skills::route::AT_SPOT);
            let continued = asm.after_follow(
                crew,
                tested,
                |id| c.body(id).map(|p| p.pose.position),
                LED_GIVEN_UP,
                now,
            );
            if given_up.is_some() || up || continued {
                // Refused where it is, the crew holds on: a put given up may have its way clear by now, so it is asked
                // again. Not while its landing is still being judged, which is no refusal.
                let left = self.may_leave(tree, c, crew, now);
                let down = left.and_then(|()| act(self, c, Verb::SetDown, BTreeMap::new()));
                if let Err(why) = down {
                    if let Some(asm) = self.asm.as_mut() {
                        asm.ask_again(crew);
                    }
                    if carried_aside::rests_elsewhere(&why) {
                        let stood = self.stood_in_way(tree, b, parent, (tested, given_up), now);
                        let held = crate::assembly::Stated { refusal: r, tested };
                        let cause = Because::Refused(0);
                        self.looks_aside(tree, b, (parent, crew), (held, stood), cause, now);
                    }
                    return Err(why);
                }
                // Taken is not yet going down: where the part would rest is judged off the clock first, and a member's
                // join is no open request, so nothing runs that set-down again but this pass, which asks it again.
                if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
                    return Err(r);
                }
                let joins = self.build_joins(parent);
                let stood = self.stood_in_way(tree, b, parent, (tested, given_up), now);
                let reason = crate::assembly::Stated { refusal: r, tested };
                let (c, place) = (&b.runner.controller, (plan, slot));
                let who = (parent, crew);
                return Err(self.went_there(tree, c, who, place, reason, now, |asm, r| {
                    asm.skip(tree, place, r, joins, stood, now)
                })?);
            }
            let Some(hint) = self
                .asm
                .as_ref()
                .and_then(|a| a.approaches.get(&crew))
                .filter(|h| h.part == stock && h.goal == (plan, slot))
            else {
                return Err(r);
            };
            let (hint, mut across) = (hint.approach.clone(), false);
            let (at, face) = match hint {
                crate::assembly::Approach::Passage(w) => {
                    return Ok(Some(ApproachWalk::Passage(w, r)));
                }
                crate::assembly::Approach::Straight(at) => {
                    let d = front.minus(back).map_err(|_| invalid_station())?;
                    (at, sim::activity::carry::yaw_toward([d.x, d.z])?)
                }
                crate::assembly::Approach::Feed(at, q) => {
                    across = !crate::assembly::turned_as_seated(turn, q)?;
                    guide(self.carries.get(&crew).ok_or_else(stale)?, at, q)?
                }
            };
            if apart(front, at) <= skills::route::AT_SPOT {
                // #9172: a crew's walk turns its load a quarter turn at most ([`Engine::turn_of`]), so a crew that set
                // out facing the other way arrives with it still across. It turns the load where it stands, and is
                // led on from there.
                if across {
                    let axis = face
                        .rotate(Vec3::new(1_000_000, 0, 0))
                        .map_err(|_| invalid_station())?;
                    let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
                    act(self, c, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
                    if self.turning_crew(&b.runner.controller, crew) {
                        return Ok(None);
                    }
                }
                return Err(r);
            }
            (at, face)
        };
        match self.build_waits.get(&crew) {
            // #9185: tried again once what stood in the way has moved, and a minute on while it has not.
            Some(BuildWait::Off {
                join,
                node,
                at,
                kept,
                ..
            }) if (*join, *node, *at) == (m.intent, ground, point)
                && !(kept.changed(
                    || leads_to(b, m.body, ground, point),
                    |id| stands_at(tree, &self.entries, &b.runner.controller, id, now),
                ) || kept.due(now)) =>
            {
                return Ok(None);
            }
            Some(BuildWait::Held(join, at, _)) if (*join, *at) == (m.intent, point) => {
                self.held_again(crew, now);
                return Ok(None);
            }
            _ => {}
        }
        check_delta(front, point)?;
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
            return Err(r);
        }
        match self.way_there(
            tree,
            &b.runner.controller,
            (crew, now),
            errand,
            (front, back),
            (point, face),
        ) {
            Next::Blocked(reason, stood) => Err(self.no_way_there(
                tree,
                b,
                (parent, crew),
                &m,
                (plan, slot),
                reason,
                stood,
                now,
            )?),
            Next::Wait => {
                // What keeps it standing is no longer what refused its put.
                if let Some(asm) = self.asm.as_mut() {
                    asm.unstalled(crew);
                }
                Ok(None)
            }
            _ => Ok(Some(ApproachWalk::Lead(m, ground, point, face))),
        }
    }

    /// `crew` carries a part that is raised at its place, lying: where it is led to lay it down for that, and how the part
    /// then lies. None when it is there and turns it or lays it down now.
    #[allow(clippy::too_many_arguments)]
    fn lays_to_raise(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        m: &Member,
        (ground, plan, slot): (Id, Id, u64),
        &Laid {
            spec,
            actual,
            front,
        }: &Laid,
        now: Micros,
    ) -> R<Option<(Vec3, Quat)>> {
        let stale = || refusal("member.work-changed", show(crew));
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
        let stock = carry.board;
        let node = tree.handle(stock).and_then(|h| tree.node(h));
        let node = node.ok_or_else(stale)?;
        let kind = plain(node.kind().as_str());
        let load = &carry.load;
        let (lay, opposite, _) =
            self.member_raise_lay(tree, ground, (plan, slot), kind, spec, load)?;
        let proposed = up(spec, lay, front)?;
        self.raise_slot(tree, ground, plan, slot, &proposed, stock)?;
        lay.1
            .rotate(load.middle)
            .and_then(|v| lay.0.plus(v))
            .map_err(|_| invalid_station())?;
        let (center, turn) = load.lying(lay)?;
        let (at, face) = guide(carry, center, turn)?;
        let geo = up(spec, actual, front)?;
        let admitted = self.raise_slot(tree, ground, plan, slot, &geo, stock);
        let mut act = |e: &mut Self, verb, params| {
            let a = at_member(m, crew, verb, params);
            let c = &mut b.runner.controller;
            e.act(tree, c, &mut b.slots, &b.town, &a, now)
                .map_err(would_tip)
        };
        if apart(actual.0, lay.0) <= skills::route::AT_SPOT
            && actual.0.y == lay.0.y
            && admitted.is_ok()
            && (opposite.is_none() || geo.same_approach(&proposed))
        {
            if let Some(slot) = opposite
                && !fixed_seated(tree, &self.loads, ground)
                    .is_ok_and(|(fixed, _)| geo.clear_to(&fixed.seen_from(geo.foot.y), slot))
            {
                return Err(refusal(
                    "raise.way-blocked",
                    "the opposite approach needs clear ground through the turn",
                ));
            }
            act(self, Verb::SetDown, BTreeMap::new())?;
            return Ok(None);
        }
        if apart(front, at) > skills::route::AT_SPOT {
            return Ok(Some((at, face)));
        }
        let axis = face
            .rotate(Vec3::new(1_000_000, 0, 0))
            .map_err(|_| invalid_station())?;
        let v = [axis.x, 0, axis.z].map(replica::sky::int).to_vec();
        act(self, Verb::Turn, BTreeMap::from([(3, Value::Array(v))]))?;
        if self.turning_crew(&b.runner.controller, crew) {
            return Ok(None);
        }
        Err(admitted
            .err()
            .unwrap_or_else(|| refusal("raise.not-at-slot", show(stock))))
    }

    /// #9242: `crew`, with its part where it is to turn it or lay it down to be raised, is refused that as `r` says. It is
    /// counted as a refused put is (#8717): something loose can lie in the way of the turn, which nobody else knows to
    /// take away. Past its time the part is set down where it is and its place passed over, so that the crew's hands
    /// are free; over somebody, or where it would tip, it is carried aside. Where it would tip that is after half a minute
    /// (#6503): what lies there does not walk off, and the build names it from the first. What the build says.
    #[allow(clippy::too_many_arguments)]
    fn refused_there(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        m: &Member,
        place: (Id, u64),
        r: Refusal,
        now: Micros,
    ) -> Refusal {
        let mut tested = self.asm.as_ref().and_then(|a| a.tested(crew, &r));
        let tips = r.name == sim::activity::carry::UNBALANCED;
        let r = match tips {
            true => self.tips_there(tree, crew, place, r, now),
            false => r,
        };
        if tested.is_none() && r.name == replica::edit::BURIES {
            tested = (self
                .beneath(tree, &b.runner.controller, crew, now)
                .into_iter())
            .find(|id| self.visible_beside(tree, parent, *id))
            .map(sim::activity::Tested::Body);
        }
        let Some(asm) = self.asm.as_mut() else {
            return r;
        };
        let cause = match tips {
            true => (crate::assembly::Stall::Loose, LED_GIVEN_UP),
            false => crate::assembly::Stall::of(tested),
        };
        if !asm.stalls(crew, now, cause, i64::MAX, 0) {
            return r;
        }
        let stood = self.stood_in_way(tree, b, parent, (tested, None), now);
        let reason = crate::assembly::Stated {
            refusal: r.clone(),
            tested,
        };
        let a = at_member(m, crew, Verb::SetDown, BTreeMap::new());
        let c = &mut b.runner.controller;
        let left = self.may_leave(tree, c, crew, now);
        if let Err(no) = left.and_then(|()| self.act(tree, c, &mut b.slots, &b.town, &a, now)) {
            if carried_aside::rests_elsewhere(&no) {
                let cause = Because::Refused(0);
                self.looks_aside(tree, b, (parent, crew), (reason, stood), cause, now);
            }
            return if tips { r } else { would_tip(no) };
        }
        // Taken is not yet going down: where it would rest is judged off the clock first, and asked again meanwhile.
        if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
            return reason.refusal;
        }
        self.passes_over(tree, (parent, crew), place, (reason, stood), now)
    }

    /// Where the body in the way of a put stood at the refusal `tested`, when the reason names one (#8717 part 2): as it
    /// was read then (`given_up`), else as it stands now. One of the build's own members, in this crew or not, is not
    /// waited for: the world itself walks one with empty hands out of the way where it can, and nothing sends another
    /// anywhere.
    fn stood_in_way(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        parent: Id,
        (tested, given_up): (
            Option<sim::activity::Tested>,
            Option<(crate::assembly::Stated, Option<Vec3>)>,
        ),
        now: Micros,
    ) -> Option<Vec3> {
        let members = self.activities.everyone(parent).unwrap_or_default();
        match (tested, given_up) {
            (Some(sim::activity::Tested::Body(body)), _)
                if members.iter().any(|m| m.body == body) =>
            {
                None
            }
            (_, Some((_, stood))) => stood,
            (Some(sim::activity::Tested::Body(body)), None) => {
                stands_at(tree, &self.entries, &b.runner.controller, body, now)
            }
            _ => None,
        }
    }

    pub(in crate::engine) fn seated_stop(&self, tree: &Tree, crew: Id) -> bool {
        matches!(self.held_by.get(&crew), Some(HeldBy::Seated(part,site))
            if tree.handle(*part).and_then(|h|tree.node(h))
                .is_some_and(|n|n.parent()==Some(*site) && n.slot().is_some()))
    }

    /// #9201: the walk `crew` was held up on, asked again, would be held up again. For a body that may go by the crew
    /// holds up to [`LED_SAID`]; else, and after that, the walk is given up on the next pass.
    pub(in crate::engine) fn held_again(&mut self, crew: Id, now: Micros) {
        match self.held_by.get_mut(&crew) {
            Some(HeldBy::Body(_, since)) if now - since.unwrap_or(now) < LED_SAID => {
                since.get_or_insert(now);
            }
            _ => {
                self.held_over.insert(crew);
            }
        }
    }

    /// The world sets `crew`'s part down and passes its place over, there being no way to it (#6034): what the build says
    /// of it from now on. The `reason` itself while the set-down is asked and not yet begun: where the part would rest is
    /// judged off the clock first, and a member's join is no open request, so nothing runs that set-down again but the
    /// next pass.
    #[allow(clippy::too_many_arguments)]
    fn no_way_there(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        m: &Member,
        place: (Id, u64),
        reason: crate::assembly::Stated,
        stood: Option<Vec3>,
        now: Micros,
    ) -> R<Refusal> {
        let a = at_member(m, crew, Verb::SetDown, BTreeMap::new());
        let c = &mut b.runner.controller;
        let fixed = matches!(
            reason.tested,
            Some(sim::activity::Tested::AtRest { loose: false, .. })
        );
        let asked = self.may_leave(tree, c, crew, now).and_then(|()| {
            let asked = self.act_at(tree, c, &mut b.slots, &b.town, (&a, fixed), now);
            asked.map_err(Told::words_only)
        });
        if let Err(no) = asked {
            // #9242: where it would tip, or come to rest on somebody, it goes aside first, as one refused at its place.
            if carried_aside::rests_elsewhere(&no) {
                let cause = Because::Refused(0);
                self.looks_aside(tree, b, (parent, crew), (reason, stood), cause, now);
            }
            return Err(no);
        }
        if !self.carries.get(&crew).is_some_and(|k| k.lowering()) {
            return Ok(reason.refusal);
        }
        let joins = self.build_joins(parent);
        let about = self.about_way(tree, &b.runner.controller, crew, (m.body, place.0), now)?;
        let ready = (self.asm.as_ref()).and_then(|a| a.structure().waits(tree, place.0));
        let awaited = ready.is_some_and(|ready| self.awaited(tree, place.0, &ready, place.1));
        let about = about.before(awaited);
        let c = &b.runner.controller;
        self.went_there(tree, c, (parent, crew), place, reason, now, |asm, r| {
            asm.skip_no_way(tree, place, r, joins, stood, about)
        })
    }

    /// What may shut the ways between `crew`, its leader's body `front`, and `plan`: every thing at rest on their ground as
    /// near the plan as the crew is, or up to [`ABOUT_WAY`] further, whatever its kind (a table that one body carries off
    /// shuts a way as a crate does), and the bodies there that stand holding something.
    pub(in crate::engine) fn about_way(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        (front, plan): (Id, Id),
        now: Micros,
    ) -> R<crate::assembly::About> {
        let stale = || refusal("member.work-changed", show(crew));
        let carry = self.carries.get(&crew).ok_or_else(stale)?;
        let (ground, part) = (carry.ground, carry.board);
        let place = |id| Some(tree.node(tree.handle(id)?)?.place()?.position);
        let site = place(plan).ok_or_else(stale)?;
        let far = apart(stands(c, front)?.1, site) + ABOUT_WAY;
        let gh = tree.handle(ground).ok_or_else(stale)?;
        let things = (tree.children(gh).unwrap_or(&[]).iter())
            .filter_map(|h| tree.node(*h))
            .filter(|n| n.slot().is_none() && n.id() != plan)
            .filter(|n| c.body(n.id()).is_none() && self.activities.everyone(n.id()).is_none())
            .filter(|n| n.place().is_some_and(|p| apart(p.position, site) <= far))
            .map(|n| n.id());
        let bodies = (self.standing(tree, c, (crew, now), ground).into_iter())
            .map(|(id, s)| (id, Vec3::new(s.at[0], 0, s.at[1])))
            .collect();
        let members = member_parent(tree, crew).and_then(|b| self.activities.everyone(b));
        let members = (members.unwrap_or_default().iter())
            .map(|m| (m.body, m.intent))
            .collect();
        Ok(crate::assembly::About::new(tree, part, things, bodies, now).of(members))
    }
}
