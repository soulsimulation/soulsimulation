//! What a build has its members do next.

use super::*;

impl Engine {
    /// An act of its Soul's own ends a step clear ([`StepClear`]), a held dance too, since the step's walk would end the
    /// act or go on after it. `acts`: whether a body's Soul has one begun.
    pub fn step_clears_give_way(&mut self, acts: impl Fn(Id) -> bool) {
        self.step_clears.retain(|&id, _| !acts(id));
    }

    /// #9201: the places of the Souls stepping clear ([`StepClear`]), added to the build's place walks, each under
    /// its join. One whose Soul's body does anything else is dropped.
    fn step_clear_places(
        &mut self,
        live: &Tree,
        queued: &[Act],
        b: &crate::bodies::Bodies,
        now: Micros,
        todo: &mut Vec<Place>,
        joins: &mut BTreeMap<(Id, Id), Id>,
    ) {
        let c = &b.runner.controller;
        let mut steps = std::mem::take(&mut self.step_clears);
        steps.retain(|&id, s| {
            let Some(body) = c.body(id) else {
                return false;
            };
            let frame = body.pose.frame;
            // #9142: one who comes down is on a floor of the build first, then on its ladder.
            let on_way = s.down && b.moving(id) == Some(s.join);
            let starts = s.down && !c.carried(id);
            if !(frame.node == s.ground && !c.carried(id) || on_way || starts)
                || frame.slot.is_some()
                || self.activities.holder(id).is_some()
                || b.asking(id)
                || b.moving(id).is_some_and(|m| m != s.join)
                || queued.iter().any(|q| q.body == id && !s.goes_on_through(q))
            {
                return false;
            }
            if now <= s.since {
                return true;
            }
            let (to, face) = s.to;
            // The move itself names its join as the cause, as every move the world gives a member does: said once, as
            // the walk is given.
            if !s.said {
                s.said = true;
                let far = apart(body.pose.position, to);
                let by = (now, Actor::Soul(s.soul), Cause::Intent(s.join));
                match self.member_tree(live) {
                    Ok(mut tree) => {
                        let at = (s.ground, to, far);
                        match self.say_stepping_clear(&mut tree, s.build, id, at, by) {
                            Ok(()) => self.collect(None),
                            Err(r) => eprintln!("worldd: a step clear was not said: {r}"),
                        }
                    }
                    Err(r) => eprintln!("worldd: a step clear was not said: {r}"),
                }
            }
            todo.push((s.build, id, s.soul, s.ground, to, face));
            joins.insert((s.build, id), s.join);
            true
        });
        self.step_clears = steps;
    }

    /// The joins of everyone in build `parent`, one in a role apart from its crew too (#5434): what a place is passed
    /// over with. It is tried again once the build has a join that is not among these, and that reading is of everyone.
    pub(super) fn build_joins(&self, parent: Id) -> BTreeSet<Id> {
        let all = self.activities.everyone(parent).unwrap_or_default();
        all.iter().map(|m| m.intent).collect()
    }

    /// The plan is the actual parent. An activity of the same kind on open ground is an ordinary crew.
    pub(super) fn build_parent(&self, tree: &Tree, activity: Id) -> Option<Id> {
        let plan = tree.node(tree.handle(activity)?)?.parent()?;
        let parent = tree.node(tree.handle(plan)?)?;
        self.asm
            .as_ref()?
            .structure()
            .is_assembly(parent.kind().as_str())
            .then_some(plan)
    }

    /// Start the parent under the opening member's join and append only the places that still need a walk.
    /// A regular start owns its roles and never becomes a membership scope.
    #[allow(clippy::too_many_arguments)]
    pub fn member_builds(
        &mut self,
        live: &Tree,
        queued: &[Act],
        b: &mut crate::bodies::Bodies,
        now: Micros,
        todo: &mut Vec<Place>,
        joins: &mut BTreeMap<(Id, Id), Id>,
        busy: impl Fn(Id, Id) -> bool,
        walking: &BTreeSet<(Id, Id)>,
    ) {
        b.stand_by.clear();
        self.asked_aside.next_pass(&mut b.runner);
        self.carries_off(b);
        self.hand_up_plans.next_pass();
        self.step_clear_places(live, queued, b, now, todo, joins);
        let candidates: Vec<_> = self
            .activities
            .memberships()
            .filter(|(_, kind, m)| !m.is_empty() && self.member_mode(kind) == Some("assembly"))
            .map(|(a, k, m)| (a, k.clone(), m.to_vec()))
            .collect();
        let active = |a: &Id| candidates.iter().any(|(id, _, _)| id == a);
        // #8717: a build its last member left waits no more; its wait is taken back on its node, not only forgotten.
        let left: Vec<Id> = self
            .build_waits
            .keys()
            .copied()
            .filter(|a| {
                !active(a)
                    || (!self.room_checks.contains_key(a)
                        && matches!(self.build_waits.get(a), Some(BuildWait::CheckingRoom)))
            })
            .collect();
        if !left.is_empty()
            && let Ok(mut tree) = self.member_tree(live)
        {
            for a in left {
                self.build_wait(&mut tree, a, None, now);
            }
        }
        self.build_waits.retain(|a, _| active(a));
        self.room_checks.retain(|a, _| active(a));
        self.told_walks.retain(|a, _| self.activities.started(*a));
        self.take_round.retain(|a, _| self.activities.started(*a));
        self.lay_tries.retain(|a, _| self.activities.started(*a));
        self.lay_ways.retain(|a, _| self.activities.started(*a));
        self.joined_clearances.retain(|a, _| active(a));
        self.stations_off.retain(|a, _| active(a));
        self.choices.0.retain(|a, _| active(a));
        self.choices.1.retain(|a, _| active(a));
        let c = &b.runner.controller;
        self.takes_left.retain(|_, left| match left.up {
            Some((id, at)) => !crate::assembly::moved_off(at, c.body(id).map(|m| m.pose.position)),
            None => now < left.until,
        });
        self.hand_ups.retain(|a, _| active(a));
        self.failed.retain(live, now);
        self.fetches.retain(|a| self.activities.started(*a), now);
        let loose = |part| {
            let n = live.handle(part).and_then(|h| live.node(h));
            n.is_some_and(|n| n.slot().is_none())
        };
        self.own_way.retain(|a| self.activities.started(*a), loose);
        self.hand_up_plans
            .retain(|plan| live.handle(*plan).is_some());
        self.beside.retain(|a, _| self.carries.contains_key(a));
        self.counted.retain(|a, _| active(a));
        self.bracing.retain(|a, _| active(a));
        self.unfinished.retain(active);
        self.asked_aside.retain(active);
        let joined = |b: &Id| {
            let mut all = candidates.iter().flat_map(|(_, _, m)| m);
            all.any(|m| m.body == *b)
        };
        self.turns.retain(|b, _| joined(b));
        self.let_pass.retain(|b, _| joined(b));
        self.routes_kept();
        if candidates.is_empty() {
            return;
        }
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        let mut assigned = BTreeSet::new();
        for (activity, kind, members) in candidates {
            let Some(plan) = self.build_parent(&tree, activity) else {
                continue;
            };
            for m in &members {
                let crew = self.activities.holder(m.body);
                let crew = crew.filter(|&a| member_parent(&tree, a) == Some(activity));
                let turn = self.turns.entry(m.body).or_default();
                turn.part = crew.and_then(|a| named_load(&tree, a)).or(turn.part);
                turn.stays &= crew.is_none();
                let part = turn.part.and_then(|p| tree.node(tree.handle(p)?));
                if part.is_some_and(|n| n.parent() == Some(plan)) {
                    turn.ended = Some(now);
                    turn.stays = crew.is_none();
                    turn.part = turn.part.filter(|_| crew.is_some());
                }
            }
            if !self.activities.started(activity) {
                let first = &members[0];
                self.activities.next = tree.next();
                let ask = Ask {
                    soul: first.soul,
                    intent: first.intent,
                    at: now,
                };
                if self
                    .activities
                    .start_members(&mut tree, &mut b.runner.controller, ask, activity)
                    .is_err()
                {
                    let build = (activity, &kind, members.as_slice());
                    self.count_missing(&mut tree, b, build, plan, now);
                    continue;
                }
                self.collect(None);
            }
            if tree
                .handle(activity)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.fields().get(&sim::activity::F_MEMBER_SCOPE))
                != Some(&Value::Uint(1))
            {
                continue;
            }

            self.decide_bracing(&tree, activity, now);
            self.asks_aside(&tree, b, (activity, plan), now, &busy);
            // A retained support may have no remaining placement goal. Its departure
            // still owns the scope until the physical checkpoint and leave have committed.
            let explicit = |act: &Act| {
                let owner = self
                    .activities
                    .holder(act.body)
                    .and_then(|a| member_parent(&tree, a));
                (act.target == Some(activity) || owner == Some(activity))
                    && self.member(activity, act.body)
            };
            if queued.iter().any(explicit) {
                continue;
            }
            if self.scope_leaving(&tree, activity) {
                // #7794: the crew's own way goes on, or back, before the leave: an idle member in it is still sent clear.
                if let Some(a) = self.crew_at_work(&tree, activity) {
                    let taken = |id: Id| {
                        assigned.contains(&id)
                            || busy(activity, id)
                            || todo.iter().any(|t| t.1 == id)
                    };
                    let free = self.idle(b, &members, taken, |_| false);
                    self.clear_pass(&tree, b, (activity, plan, a), &free, now);
                }
                // A crew whose load cannot rest where it stands is led back to where it lay (one walk a pass).
                if let Some((place, join)) =
                    self.rest_before_leave(&mut tree, b, activity, now, &busy)
                {
                    joins.insert((place.0, place.1), join);
                    todo.push(place);
                }
                continue;
            }
            if members.len() > 1 && self.release_workers(&mut tree, b, activity, now, queued) {
                continue;
            }
            let c = &b.runner.controller;
            let taken = |id: Id| {
                assigned.contains(&id) || busy(activity, id) || todo.iter().any(|t| t.1 == id)
            };
            // #9142: one on a ladder, on its way to a place of the build, is still at its work.
            let climbs = |id: Id| walking.contains(&(activity, id));
            let mut free = self.idle(b, &members, taken, climbs);
            // #9142: those on the plan's ground first, or in the order in which they are on their way to hand a part up.
            let site = tree.handle(plan).and_then(|h| tree.node(h)?.parent());
            let up = |m: &Member| {
                c.body(m.body)
                    .is_none_or(|b| Some(sim::index::place_of(b).0) != site)
            };
            free.sort_by_key(|m| up(m));
            if let Some(p) = self.hand_ups.get(&activity)
                && !p.first(&mut free)
            {
                self.hand_ups.remove(&activity);
            }
            let stepping = members
                .iter()
                .filter(|m| (self.step_clears.get(&m.body)).is_some_and(|s| s.build == activity))
                .count();
            let child = self.crew_at_work(&tree, activity);
            if child.is_some() {
                self.unfinished.insert(activity);
                self.choices.0.remove(&activity);
                self.hand_ups.remove(&activity);
            }
            // #9142: read on every pass, at work or not: a lift and a set-down can both fall between two looks below.
            let has = child.and_then(|a| {
                let held = self.carries.get(&a).map(|k| k.board);
                held.or_else(|| named_load(&tree, a))
            });
            if let (Some(asm), Some(part)) = (self.asm.as_mut(), has) {
                asm.lifted(plan, part);
            }
            if let Some(k) = child.and_then(|a| self.carries.get(&a)) {
                let at = |id| tree.handle(id);
                let lies = at(k.board).zip(at(k.ground));
                let lies = lies.and_then(|(p, g)| sim::ground::scene::xform_to(&tree, p, g).ok());
                if let Some(lies) = lies {
                    let had = self.choices.1.entry(activity).or_default();
                    had.entry(k.board).or_insert(lies.pos);
                }
            }
            // #8500: a part that waits on its way for a body in its arc is still its crew's work, and the build's wait
            // while it lasts, naming the body.
            let arc = child.and_then(|a| self.raise_waits_for(&tree, a));
            if arc.is_some() || self.waits_for_arc(activity, plan) {
                let wait = arc.map(|s| BuildWait::Refused(s.refusal, s.tested));
                self.build_wait(&mut tree, activity, wait, now);
            }
            let c = &b.runner.controller;
            let out = self.member_takes_apart(&kind);
            // #7793: a crew whose part is out of its place and out of its hands has done its work: its part's name
            // is taken off it, and it is released as a build's crew is. #9142: so is that of a crew too few for a part
            // that still stands: it holds on, and others come to it again.
            if out
                && let Some(a) = child
                && !self.carries.contains_key(&a)
                && !self.working(c, a, now)
                && !self.raise_parked(a)
                && let Some(part) = named_load(&tree, a)
                && (self.too_few_left(&tree, plan, a, part)
                    || self.left_there(&tree, plan, part)
                    || tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .is_none_or(|n| n.parent() != Some(plan)))
                && !self.taken_on(&tree, a, part)
            {
                let empty = Value::Array(vec![]);
                if let Err(r) = self.set_goal(
                    &mut tree,
                    now,
                    a,
                    vec![(sim::activity::carry::F_LOAD, empty)],
                ) {
                    eprintln!("worldd: a part taken down was not taken off its crew: {r}");
                }
                self.lay_tries.remove(&a);
                self.lay_ways.remove(&a);
                self.told_walks.remove(&a);
                self.collect(None);
                continue;
            }
            if let Some(a) = child {
                self.clear_pass(&tree, b, (activity, plan, a), &free, now);
                if self.working(c, a, now) {
                    self.lift_waits(&mut tree, c, (activity, a), now);
                    // One who steps clear already is sent nowhere else.
                    free.retain(|m| !self.step_clears.contains_key(&m.body));
                    // #9242: a lift that was ended waits for whoever stands beneath it, too.
                    let off = self.member_under_kept(&tree, b, a, &mut free);
                    for (m, (node, point, facing)) in free.iter().zip(off.unwrap_or_default()) {
                        let key = (activity, m.body);
                        assigned.insert(m.body);
                        if walking.contains(&key)
                            || c.body(m.body).is_some_and(|b| {
                                apart(b.pose.position, point) > crate::bodies::ON_PLACE
                            })
                        {
                            todo.push((activity, m.body, m.soul, node, point, facing));
                            joins.insert(key, m.intent);
                        }
                    }
                    continue;
                }
            }
            // #8717 part 1b: a passed-over place is tried again when what was in its way has moved or a member has joined,
            // or a minute on where its reason names nothing.
            if let Some(asm) = self.asm.as_mut() {
                let joins = members.iter().map(|m| m.intent).collect();
                let body_at = |id| stands_at(&tree, &self.entries, c, id, now);
                asm.retry_skipped(&tree, plan, &joins, &body_at, now);
            }
            // #9185: a working place a member was kept off is worth a try again once what kept it has changed, or a
            // member has joined or left.
            if let Some(off) = self.stations_off.get_mut(&activity) {
                let joins: BTreeSet<Id> = members.iter().map(|m| m.intent).collect();
                off.retain(|s| {
                    let leads = || leads_to(b, s.body, s.node, s.at);
                    let at = |id| stands_at(&tree, &self.entries, c, id, now);
                    joins == s.joins
                        && !s.kept.changed(leads, at)
                        && !(matches!(s.kept.until, Until::Near(..))
                            && s.kept.by.is_some_and(|w| {
                                !Self::visible_to_build(
                                    &tree,
                                    &self.closed,
                                    self.activities.everyone(activity),
                                    w.body,
                                )
                            }))
                });
            }
            // A grant or rejection is evidence about one particular pair of
            // jobs. Discard it before choosing work or continuing a walk
            // whenever either scope or its visibility has changed.
            if let Some(need) = self
                .joined_clearances
                .get(&activity)
                .and_then(|r| r.crossing.as_deref())
                && (child.is_some()
                    || self
                        .crossing_current(&tree, c, (activity, plan), &free, need, now)
                        .is_none())
            {
                self.joined_clearances.remove(&activity);
            }
            // #9142: whether others go to a place now that some had no way to.
            let mut others_go = false;
            // The places of which nobody can go to the part's working place, and who stands in the way of that.
            let left_for = std::cell::RefCell::new(BTreeMap::new());
            let work = match child {
                Some(a) => self
                    .member_landing_clearance(&tree, b, a, &mut free, now)
                    .and_then(|p| match p.is_empty() {
                        true => self.member_stock_clearance(
                            &mut tree,
                            b,
                            (activity, plan, a),
                            &mut free,
                            walking,
                            now,
                        ),
                        false => Ok(p),
                    })
                    .and_then(|p| {
                        if !p.is_empty() {
                            return Ok((None, p));
                        }
                        // The first clear sample during a walk does not end the
                        // worker's order. Keep its existing grant through arrival
                        // or refusal before a new placement can start.
                        if self
                            .joined_clearances
                            .get(&activity)
                            .is_some_and(|r| r.child == a && r.walk.is_some())
                            && let Some(place) = self.joined_approach_clearance(
                                &tree,
                                b,
                                (activity, a),
                                ClearancePath::Continue,
                                &mut free,
                                walking,
                                now,
                            )?
                        {
                            return Ok((None, vec![place]));
                        }
                        let next = match out {
                            true => {
                                let next = self.member_takes(&tree, b, a, now, &busy, walking);
                                let why = next.as_ref().err();
                                self.tried_where_it_is((&tree, plan), a, (why, None), now);
                                next
                            }
                            false => self.member_part(&tree, b, a, now, &busy, walking),
                        };
                        tree = self.member_tree(live)?;
                        let next = match next {
                            Ok(next) => next,
                            Err(r) => {
                                let off =
                                    self.member_under_clearance(&tree, b, (a, now), r, &mut free)?;
                                return Ok((None, off));
                            }
                        };
                        if next.is_none() && self.kept.contains_key(&a) {
                            return Ok((None, self.member_under_kept(&tree, b, a, &mut free)?));
                        }
                        if let Some(next) = next {
                            let path = match &next {
                                ApproachWalk::Lead(m, ground, at, _) => {
                                    ClearancePath::Travel(m.body, *ground, *at)
                                }
                                ApproachWalk::Passage(w, _) => ClearancePath::Passage(*w),
                                ApproachWalk::Leg(m, ground, at, q) => {
                                    ClearancePath::Leg(m.body, *ground, *at, *q)
                                }
                            };
                            let request = self.joined_approach_clearance(
                                &tree,
                                b,
                                (activity, a),
                                path,
                                &mut free,
                                walking,
                                now,
                            )?;
                            if let Some(place) = request {
                                return Ok((None, vec![place]));
                            }
                            let (m, ground, at, face) = match next {
                                ApproachWalk::Lead(m, g, p, q) => (m, g, p, q),
                                ApproachWalk::Leg(m, g, p, q) => (m, g, p, q),
                                ApproachWalk::Passage(_, r) => return Err(r),
                            };
                            todo.push((a, m.body, m.soul, ground, at, face));
                            joins.insert((a, m.body), m.intent);
                        }
                        Ok((None, p))
                    })
                    .map_err(crate::assembly::Stated::from),
                None if out => {
                    self.joined_clearances.remove(&activity);
                    let ground = site;
                    let site = (activity, plan);
                    self.hand_up_plans.found_none();
                    self.hand_up_plans.for_taller();
                    let mut work =
                        self.take_stations(&tree, b, site, &kind, (&members, &free), now);
                    // #9142: what those who come first find no way to hand down is asked for with others of them in their
                    // stead, as what goes up is.
                    if work.is_err()
                        && let Some((all, orders)) = self.other_orders(b, plan, &free, now)
                    {
                        let mut other = None;
                        for order in orders {
                            if self.hand_up_plans.waits() {
                                break;
                            }
                            let order: Vec<_> = order.into_iter().map(|k| free[k]).collect();
                            let found =
                                self.take_stations(&tree, b, site, &kind, (&members, &order), now);
                            if found.is_ok() {
                                other = Some((found, order));
                                break;
                            }
                        }
                        match other {
                            Some(other) => (work, free) = other,
                            None if self.hand_up_plans.waits() => {}
                            None => self.hand_up_plans.no_other(plan, all, now),
                        }
                    }
                    // #9142: a part handed down is taken by those who stand on the build's floors already, as one handed
                    // up is.
                    let below = |work: &Work| {
                        let on = work.1.iter().filter(|p| Some(p.0) == ground).count();
                        (on < work.1.len()).then_some(on)
                    };
                    if let Ok(found) = &work
                        && let Some(hands) = below(found)
                        && !self.hand_ups.contains_key(&activity)
                    {
                        let (on, off): (Vec<&Member>, Vec<&Member>) =
                            free.iter().copied().partition(|m| !up(m));
                        let (hands, rest) = on.split_at(hands.min(on.len()));
                        let order: Vec<_> = hands.iter().chain(&off).chain(rest).copied().collect();
                        let again =
                            self.take_stations(&tree, b, site, &kind, (&members, &order), now);
                        if !off.is_empty()
                            && let Ok(again) = again
                            && again.0 == found.0
                            && again.1.len() == found.1.len()
                        {
                            (work, free) = (Ok(again), order);
                        }
                    }
                    // With a plan for one of its places still to be made, it goes on as it is, in this pass.
                    if self.hand_up_plans.put_off() {
                        continue;
                    }
                    match &work {
                        Ok((Some((part, slot)), places))
                            if below(&(None, places.clone())).is_some() =>
                        {
                            let who = free.iter().take(places.len()).map(|m| m.body).collect();
                            let was = self.hand_ups.remove(&activity);
                            let planned = ground.and_then(|ground| {
                                hand_up::Planned::out((*part, *slot), (&tree, ground), who, places)
                            });
                            if let Some(mut planned) = planned {
                                if let Some(was) = was.filter(|was| was.is((*part, *slot))) {
                                    planned.follows(was);
                                }
                                self.hand_ups.insert(activity, planned);
                            }
                        }
                        _ => {
                            self.hand_ups.remove(&activity);
                        }
                    }
                    // One place for several who are free: the nearest goes, so nobody else stands on it.
                    let near = match &work {
                        Ok((_, places)) if places.len() == 1 => {
                            let off = |m: &Member| {
                                c.body(m.body)
                                    .map_or(i64::MAX, |b| apart(b.pose.position, places[0].1))
                            };
                            (0..free.len()).min_by_key(|&k| off(free[k])).unwrap_or(0)
                        }
                        _ => 0,
                    };
                    if near != 0 {
                        free.swap(0, near);
                        work = self.take_stations(&tree, b, site, &kind, (&members, &free), now);
                    }
                    // #9142: one who found no room past the others to its place finds none while they stand where they
                    // do. Another goes there in its stead, the one in its way or one at the same part first, and it to
                    // that one's place.
                    let off = |e: &Self, m: &Member, (node, at, _): &Spot| {
                        let off = e.stations_off.get(&activity)?;
                        off.iter().position(|s| s.lets_another(m.body, *node, *at))
                    };
                    let kept = match &work {
                        Ok((Some(_), places)) => (free.iter())
                            .zip(places)
                            .enumerate()
                            .find_map(|(k, (m, place))| Some((k, off(self, m, place)?))),
                        _ => None,
                    };
                    if let Some((k, n)) = kept {
                        let by = (self.stations_off.get(&activity))
                            .and_then(|off| off.get(n)?.kept.by)
                            .map(|w| w.body);
                        let floor = |j: usize| {
                            let there = c.body(free[j].body);
                            there.map(|b| sim::index::place_of(b).0)
                        };
                        let mut others: Vec<usize> = (0..free.len()).filter(|j| *j != k).collect();
                        others.sort_by_key(|j| (Some(free[*j].body) != by, floor(*j) != floor(k)));
                        for j in others {
                            if self.hand_up_plans.waits() {
                                break;
                            }
                            let mut order = free.clone();
                            order.swap(k, j);
                            // One handed down goes by its plan: that is as good for two alike on the same floor,
                            // whichever of them stands where. For two who are not it is planned anew.
                            let down = work.as_ref().ok().filter(|found| below(found).is_some());
                            let alike = down.is_some_and(|found| {
                                let on = |n: usize| found.1.get(n).map(|p| Some(p.0) == ground);
                                let of = |n: usize| {
                                    let who = free[n].body;
                                    (hand_up::is_short(b, who), hand_up::frame_of(c, who))
                                };
                                on(k) == on(j) && of(k) == of(j)
                            });
                            let other = match &work {
                                Ok(found) if alike => Ok(found.clone()),
                                _ => self.take_stations(
                                    &tree,
                                    b,
                                    site,
                                    &kind,
                                    (&members, &order),
                                    now,
                                ),
                            };
                            let Ok(other) = other else {
                                continue;
                            };
                            let same = (work.as_ref())
                                .is_ok_and(|w| w.0 == other.0 && w.1.len() == other.1.len());
                            let go = order.iter().zip(&other.1).all(|(m, place)| {
                                off(self, m, place).is_none()
                                    && comes_to(b, m.body, place.0, place.1)
                            });
                            if same && go {
                                // Whoever stood in its way goes now: that does not send them back.
                                if let Some(off) = self.stations_off.get_mut(&activity) {
                                    off[n].kept.by = None;
                                }
                                if let Some(planned) = self.hand_ups.get_mut(&activity)
                                    && alike
                                {
                                    planned.trade(free[k].body, free[j].body);
                                } else if let Some(job) = other.0
                                    && below(&other).is_some()
                                    && let Some(ground) = ground
                                {
                                    let who = order.iter().take(other.1.len());
                                    let who = who.map(|m| m.body).collect();
                                    let mut planned =
                                        hand_up::Planned::out(job, (&tree, ground), who, &other.1);
                                    if let (Some(planned), Some(was)) =
                                        (&mut planned, self.hand_ups.remove(&activity))
                                    {
                                        planned.follows(was);
                                    }
                                    self.hand_ups.extend(planned.map(|p| (activity, p)));
                                }
                                (work, free) = (Ok(other), order);
                                break;
                            }
                        }
                        // With a plan for one of them still to be made, it goes on as it is, in this pass.
                        if self.hand_up_plans.put_off() {
                            continue;
                        }
                    }
                    // #9142: a floor, or the way up to one, is taken once nobody is up there. Members with nothing to do
                    // come down for it by themselves; the build waits for anybody else, and says so.
                    let up = match (&work, ground) {
                        (Ok((Some((part, _)), _)), Some(ground)) => {
                            let mut who = lies_above::up_there(&tree, c, (plan, ground), *part);
                            // #11082: who had their time to come and stay up there lose neither, and are not waited for.
                            who.retain(|id| !self.asked_aside.does_without(activity, *id, now));
                            who.first().map(|first| (*part, *first, who.clone()))
                        }
                        _ => None,
                    };
                    if let Some((part, first, who)) = up {
                        let mut over = free.clone();
                        over.retain(|m| {
                            who.contains(&m.body)
                                && !c.carried(m.body)
                                && self.fetches.asked_off(m.body, now)
                        });
                        if !over.is_empty() {
                            let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                            self.step_clears.extend(steps);
                        }
                        let who = seen_as(&tree, &self.closed, first);
                        let part = show(part);
                        let said = format!(
                            "{who} is up there still, and {part} is what they stand on or climb down by; it is taken \
                             once nobody is up there"
                        );
                        Err(crate::assembly::in_the_way(
                            "member.floor-in-use",
                            &tree,
                            &self.closed,
                            first,
                            |_| said,
                        ))
                    } else {
                        work.map_err(crate::assembly::Stated::from)
                    }
                }
                None => {
                    let off = self.stations_off.get(&activity);
                    // #8145: a place under the edge of what hangs too low for the one who is to stand there is
                    // beside that edge.
                    let beside = |(job, mut places): Work, free: &[&Member]| {
                        for (m, (node, at, _)) in free.iter().zip(&mut places) {
                            if let Some(body) = c.body(m.body) {
                                *at = b.town.beside_low(body, *node, *at);
                            }
                        }
                        (job, places)
                    };
                    // Whether work was passed over for a place too low for the one it would send there.
                    let passed_low = std::cell::Cell::new(false);
                    let work = |free: &[&Member]| {
                        around_stations(
                            off.map_or(&[][..], Vec::as_slice),
                            &free.iter().map(|m| m.body).collect::<Vec<_>>(),
                            now,
                            |avoid| {
                                self.build_stations(
                                    &tree,
                                    (&*b, now),
                                    (activity, plan),
                                    &kind,
                                    (&members, free),
                                    (avoid, self.goes_on_with(activity)),
                                )
                                .map(|work| beside(work, free))
                            },
                            |work| self.crossing_station(c, activity, free, work),
                            |s, slot| {
                                passed_low.set(passed_low.get() || s.low());
                                if let Some(by) = s.kept.by {
                                    left_for.borrow_mut().insert(slot, by.body);
                                }
                            },
                        )
                    };
                    let low = |of: &dyn Fn(&StationOff) -> bool| {
                        off.is_some_and(|off| off.iter().any(|s| s.low() && of(s)))
                    };
                    // Whether each of `order` comes to its place in `work`; `fresh`: and none of those was too low for
                    // it once.
                    let go = |order: &[&Member], work: &Work, fresh: bool| {
                        order.iter().zip(&work.1).all(|(m, (node, at, _))| {
                            let was =
                                |s: &StationOff| (s.body, s.node, s.at) == (m.body, *node, *at);
                            !(fresh && low(&was)) && comes_to(b, m.body, *node, *at)
                        })
                    };
                    self.hand_up_plans.found_none();
                    self.hand_up_plans.for_others();
                    self.hand_up_plans.for_taller();
                    // No order of them has any of the work there is.
                    let mut nobody = false;
                    let mut next = work(&free);
                    if let Some((all, orders)) = self.other_orders(b, plan, &free, now) {
                        let mut other = None;
                        for order in orders {
                            if self.hand_up_plans.waits() {
                                break;
                            }
                            let order: Vec<_> = order.into_iter().map(|k| free[k]).collect();
                            let work = work(&order);
                            let none = self.hand_up_plans.found_none();
                            if work.is_ok() && (!none || next.is_err() && other.is_none()) {
                                other = Some((work, order));
                            }
                            if other.is_some() && !none {
                                break;
                            }
                        }
                        match other {
                            Some(other) => (next, free) = other,
                            None if self.hand_up_plans.waits() => {}
                            None => {
                                nobody = true;
                                self.hand_up_plans.no_other(plan, all, now);
                            }
                        }
                    }
                    // #8145: where all that is left needs a place that one was kept off for its head alone, another goes
                    // there in its stead: one with nothing to do, the lowest head first, else the one whose place is
                    // nearest to it, for that.
                    if next.is_err() && passed_low.get() {
                        let who = |still: bool| -> Vec<bool> {
                            let kept = |m: &&Member| {
                                low(&|s| s.body == m.body && !(still && s.kept.due(now)))
                            };
                            free.iter().map(kept).collect()
                        };
                        let late = low(&|s| s.kept.due(now));
                        let ask = |(swap, order): &StandIn, fresh: bool| {
                            let order: Vec<_> = order.iter().map(|&k| free[k]).collect();
                            let work = work(&order).ok()?;
                            let best = match *swap {
                                Some((i, j)) => {
                                    let at = c.body(free[i].body)?.pose.position;
                                    let far = work.1.get(j).map_or(-1, |(_, p, _)| apart(at, *p));
                                    (far, body_room(c, free[j].body).high)
                                }
                                None => (i64::MAX, 0),
                            };
                            go(&order, &work, fresh).then_some((best, (order, work)))
                        };
                        if let Some((order, work)) = instead((&who(false), &who(true)), late, ask) {
                            (next, free) = (Ok(work), order);
                        }
                    }
                    // #9142: a part handed up is taken over by those who stand on the build's floors already.
                    let handed = |next: &Result<Work, _>| {
                        let (job, places) = next.as_ref().ok()?;
                        let (part, slot) = (*job)?;
                        let below = places.iter().filter(|p| Some(p.0) == site).count();
                        let who: Vec<Id> = free.iter().take(places.len()).map(|m| m.body).collect();
                        let goes = self.handed_up(&tree, b, (plan, slot), part, (below, &who))?;
                        Some((goes.lies, below))
                    };
                    let hung = handed(&next);
                    if let Some((_, below)) = hung
                        && !self.hand_ups.contains_key(&activity)
                    {
                        let (on, off): (Vec<&Member>, Vec<&Member>) =
                            free.iter().copied().partition(|m| !up(m));
                        let (hands, rest) = on.split_at(below.min(on.len()));
                        let order: Vec<_> = hands.iter().chain(&off).chain(rest).copied().collect();
                        if !off.is_empty()
                            && let Ok(work) = work(&order)
                            && next
                                .as_ref()
                                .is_ok_and(|n| n.0 == work.0 && n.1.len() == work.1.len())
                        {
                            (next, free) = (Ok(work), order);
                        }
                    }
                    // Whole crews take turns. Nobody waits for one: with no such work for those whose turn it is, or no
                    // ground that leads one of them to its place, the others go.
                    if let Ok((_, places)) = &next
                        && hung.is_none()
                    {
                        let crew = places.len();
                        let ask = |turn: &[&Member], fresh: bool| {
                            let work = work(turn).ok()?;
                            (work.1.len() == crew && go(turn, &work, fresh)).then_some(work)
                        };
                        if let Some((turn, work)) = in_turn(&free, crew, stepping, &self.turns, ask)
                        {
                            (next, free) = (Ok(work), turn);
                        }
                    }
                    // #9142: with a plan for one of its places still to be made, the build goes on as it is, in this pass.
                    if self.hand_up_plans.put_off() {
                        continue;
                    }
                    if nobody {
                        self.failed.no_turn(plan);
                    }
                    match (&next, hung) {
                        (Ok((Some(job), places)), Some((lies, _))) => {
                            let who = free.iter().take(places.len()).map(|m| m.body).collect();
                            let mut planned =
                                hand_up::Planned::new(*job, lies, who, places.clone());
                            if let Some(was) = self.hand_ups.remove(&activity)
                                && was.is(*job)
                            {
                                planned.down = was.down;
                            }
                            self.hand_ups.insert(activity, planned);
                        }
                        _ => {
                            self.hand_ups.remove(&activity);
                        }
                    }
                    // #9142: the part a crew is to lift is its choice until a crew has it.
                    if let Ok((Some((part, slot)), places)) = &next
                        && let Some(at) = (tree.handle(*part))
                            .and_then(|h| tree.node(h))
                            .and_then(|n| n.place())
                    {
                        // By the way each takes: before it has one, how far it is to go is not known.
                        let left = |(m, (node, p, _)): (&&Member, &Spot)| {
                            let body = c.body(m.body)?;
                            // On its way to another floor: the two are not in one frame.
                            if body.pose.frame.node != *node {
                                return None;
                            }
                            let mut from = body.pose.position;
                            let who = (m.body, [p.x, p.z]);
                            if apart(from, *p) <= crate::bodies::ON_PLACE {
                                return Some((who, 0));
                            }
                            let corners = b.town.corners_left(m.body)?.1;
                            let mut far = 0i64;
                            for q in corners.iter().map(|q| Vec3::new(q[0], 0, q[1])).chain([*p]) {
                                far = far.saturating_add(apart(from, q));
                                from = q;
                            }
                            Some((who, far))
                        };
                        let left: Vec<_> = free.iter().zip(places).filter_map(left).collect();
                        let joins: BTreeSet<Id> = members.iter().map(|m| m.intent).collect();
                        let job = ((*slot, *part), at.position);
                        self.choices.seen((activity, joins), job, &left, now);
                        let who: Vec<_> = (free.iter())
                            .map(|m| hand_up::frame_of(c, m.body))
                            .collect();
                        let place = (plan, *slot);
                        let passed =
                            (self.asm.as_ref()).is_some_and(|a| a.skipped(plan, *slot).is_some());
                        let whose = self.failed.whose(place, &who, passed);
                        if passed && matches!(whose, Whose::Theirs) {
                            self.failed.has_turn(place, &who, now);
                        }
                        if let Some(asm) = self.asm.as_mut() {
                            // Those who had no way there make room, as those do whose turn is over.
                            if matches!(whose, Whose::Theirs) && asm.others_go(plan, *slot) {
                                for m in free.iter().skip(places.len()) {
                                    self.turns.entry(m.body).or_default().stays = true;
                                    others_go = true;
                                }
                            }
                            asm.taken_up(plan, *slot, *part, now);
                        }
                    }
                    next
                }
            };
            let before = work.as_ref().err().and_then(|r| match r.tested {
                Some(sim::activity::Tested::Body(who)) if child.is_none() => Some(who),
                _ => None,
            });
            self.asked_aside.chooses_past(activity, before);
            let c = &b.runner.controller;
            if child.is_none() && work.is_ok() {
                self.joined_clearances.remove(&activity);
            }
            let (job, places) = match work {
                Ok(v) => v,
                Err(r) => {
                    if child.is_none()
                        && let Some((index, (node, point, face))) =
                            self.clear_crossing(&tree, b, (activity, plan), &free, walking, now)
                    {
                        let m = free[index];
                        assigned.insert(m.body);
                        todo.push((activity, m.body, m.soul, node, point, face));
                        joins.insert((activity, m.body), m.intent);
                    }
                    let wait = match r.tested {
                        Some(tested) => {
                            let said = self.with_asked(activity, r.refusal, Some(tested));
                            BuildWait::Refused(said, Some(tested))
                        }
                        None => {
                            let by = self.under_crew(&tree, b, activity, &r.refusal, now);
                            let said = self.with_asked(activity, r.refusal.clone(), by);
                            match self.refused_wait(&tree, activity, r.refusal) {
                                BuildWait::Refused(_, None) => BuildWait::Refused(said, None),
                                wait => wait,
                            }
                        }
                    };
                    // #11082: nothing to begin with, and somebody who stays is why: whether all that is left waits for them.
                    let wait = match wait {
                        BuildWait::Refused(mut said, Some(sim::activity::Tested::Body(who)))
                            if child.is_none() =>
                        {
                            said.detail.push_str(&self.rest_waits(
                                &tree,
                                (activity, plan),
                                who,
                                &left_for.borrow(),
                            ));
                            BuildWait::Refused(said, Some(sim::activity::Tested::Body(who)))
                        }
                        wait => wait,
                    };
                    self.build_wait(&mut tree, activity, Some(wait), now);
                    continue;
                }
            };
            // Those whose turn is over stand back from the build while others go: nobody is in the way of the next part.
            let turns = others_go || free.len() + stepping >= 2 * places.len();
            if child.is_none() && job.is_some() && turns {
                let mut over = free[places.len()..].to_vec();
                over.retain(|m| {
                    let turn = self.turns.get_mut(&m.body);
                    turn.is_some_and(|t| std::mem::take(&mut t.stays))
                });
                if !over.is_empty() {
                    let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                    self.step_clears.extend(steps);
                }
            }
            // #9142: those up on the build with no part in what is handed up now come down, each asked once for it: its
            // floors are narrow, and nobody goes past another there.
            if child.is_none()
                && let Some(planned) = self.hand_ups.get(&activity)
            {
                let mut over: Vec<&Member> = free.iter().skip(places.len()).copied().collect();
                over.retain(|m| {
                    let up = stands(c, m.body).is_ok_and(|(on, _)| on_build(&tree, plan, on));
                    up && !c.carried(m.body) && !planned.down.contains(&m.body)
                });
                if !over.is_empty() {
                    let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                    self.step_clears.extend(steps);
                    if let Some(planned) = self.hand_ups.get_mut(&activity) {
                        planned.down.extend(over.iter().map(|m| m.body));
                    }
                }
            }
            // Nor is anybody idle up there in the way of a part that lies there and is fetched down.
            if child.is_none()
                && let Some((part, _)) = job
                && let Some(ground) = site
                && lies_above(&tree, part, (plan, ground))
            {
                let mut over: Vec<&Member> = free.iter().skip(places.len()).copied().collect();
                over.retain(|m| {
                    let up = stands(c, m.body).is_ok_and(|(on, _)| on_build(&tree, plan, on));
                    up && !c.carried(m.body) && self.fetches.sent_down(part, m.body)
                });
                if !over.is_empty() {
                    let steps = self.stand_back(&tree, b, (activity, plan), &over, now);
                    self.step_clears.extend(steps);
                }
            }
            // No place left to fill and nobody in a crew of it any more: the build is finished, and its members stand
            // back from it.
            let crewed = |&a: &Id| member_parent(&tree, a) == Some(activity);
            if job.is_none()
                && places.is_empty()
                && self.unfinished.contains(&activity)
                && !self.activities.ids().iter().any(crewed)
            {
                self.unfinished.remove(&activity);
                let steps = self.stand_back(&tree, b, (activity, plan), &free, now);
                self.step_clears.extend(steps);
            }
            // A take-down with nothing left in its places and nobody at work is over: its members are told so and may go.
            let bare = || {
                let parts = tree.handle(plan).and_then(|h| tree.children(h));
                parts.is_some_and(|parts| {
                    (parts.iter()).all(|h| tree.node(*h).is_none_or(|n| n.slot().is_none()))
                })
            };
            let over = out
                && job.is_none()
                && places.is_empty()
                && bare()
                && !self.activities.ids().iter().any(crewed);
            // A member at its station is still working for this scope, even without a pending walk.
            assigned.extend(free.iter().take(places.len()).map(|m| m.body));
            if let Some(BuildWait::Off {
                join,
                body,
                node,
                at,
                kept,
            }) = self.build_waits.get(&activity)
                // A build with nothing in its hands goes by the places it was kept off, which a join opens again too.
                && match child {
                    Some(_) => {
                        let leads = || leads_to(b, *body, *node, *at);
                        let stands = |id| stands_at(&tree, &self.entries, c, id, now);
                        !kept.changed(leads, stands) && !kept.due(now)
                    }
                    None => self.stations_off.get(&activity).is_some_and(|off| {
                        off.iter().any(|s| {
                            (s.node, s.at) == (*node, *at)
                                && s.shuts(Some(*body))
                                && !s.kept.due(now)
                        })
                    }),
                }
                && free
                    .iter()
                    .zip(&places)
                    .any(|(m, (n, p, _))| m.intent == *join && n == node && p == at)
            {
                continue;
            }
            // #9142: whoever stands only beside its place for a part that comes out goes onto it first. #11082: also where
            // the two who carry it take it from the ground: that far off, one would not reach its grip.
            let taken =
                job.filter(|(part, _)| out && child.is_none() && !self.part_stands(&tree, *part));
            let steps_on = |plans: &BTreeMap<Id, hand_up::Planned>,
                            turn: Option<&Turn>,
                            who: Id,
                            (at, to): (Vec3, Vec3)| {
                let off = apart(at, to);
                match plans.get(&activity).filter(|_| child.is_none()) {
                    Some(p) => p.steps_on(who, off),
                    None => {
                        off > skills::route::AT_SPOT
                            && taken.is_some()
                            && turn.is_none_or(|t| t.onto != taken)
                    }
                }
            };
            if let Some((stock, slot)) = job
                && free.iter().zip(&places).all(|(m, (node, point, _))| {
                    !walking.contains(&(activity, m.body))
                        && b.moving(m.body).is_none()
                        && c.body(m.body).is_some_and(|body| {
                            let at = body.pose.position;
                            body.linear == Vec3::ZERO
                                && body.pose.frame.node == *node
                                && apart(at, *point) <= crate::bodies::ON_PLACE
                                && !steps_on(
                                    &self.hand_ups,
                                    self.turns.get(&m.body),
                                    m.body,
                                    (at, *point),
                                )
                        })
                })
            {
                let crews = self.member_crew_kind(&kind);
                // #7793: a take-apart's crew on a part that stands holds it where it stands: it is formed on the part.
                let holds = out && self.part_stands(&tree, stock);
                let formed = holds
                    .then(|| self.holding_crew(&tree, activity, stock))
                    .flatten();
                let below = places.iter().filter(|p| p.0 == places[0].0).count();
                let hands = &free[..places.len()];
                let result = match formed {
                    // #7794: one that is held already is given the hands its way out needs.
                    Some((crew, _)) => {
                        let hands: Vec<Member> = hands.iter().map(|m| (*m).clone()).collect();
                        self.fill_crew(&mut tree, b, (crew, stock), &hands, now)
                    }
                    None => self.start_work(
                        &mut tree,
                        (&mut b.runner.controller, &b.town),
                        &crews,
                        (
                            activity,
                            if holds { stock } else { places[0].0 },
                            plan,
                            (!out).then_some(slot),
                            stock,
                        ),
                        hands.split_at(below),
                        now,
                    ),
                };
                self.build_wait(
                    &mut tree,
                    activity,
                    result.err().map(|r| BuildWait::Refused(r, None)),
                    now,
                );
                continue;
            }
            // #8717: a crew with a carrier still on its way to its place by the part says so while it goes on.
            // #9201: a crew whose leader has come no nearer its place for [`LED_SAID`] says so too, no fact stated.
            let led = child.and_then(|a| {
                // #11082: on its way aside with its part it says that, and not in turns why it goes aside.
                if let Some(said) = self.asides.get(&a).and_then(Aside::goes) {
                    return Some(said);
                }
                let (goal, _, since) = *self.led_stalls.get(&a)?;
                let front = self.activities.members(a)?.first()?.body;
                if out {
                    return (led_stalled(since, now) >= Stalled::Said)
                        .then(|| led_held_up(front, goal, LED_SAID / 1_000_000));
                }
                let stalled = now - since;
                if stalled < LED_SAMPLE {
                    return None;
                }
                // A stopped lead settles like a stopped follower if the same
                // bystander stays beside the way. A passing body or an empty
                // sample must not mask a later arrival at the ordinary notice.
                let stationary = |e: &Self, id, at| {
                    c.body(id).is_some_and(|p| {
                        p.linear == Vec3::ZERO && apart(at, p.pose.position) < LED_NEARER
                    }) && e.visible_beside(&tree, activity, id)
                };
                if !(SETTLING_SAID..LED_SAID).contains(&stalled) && !self.led_near.contains_key(&a)
                {
                    let near = self
                        .beside_way(&tree, c, a, activity)
                        .filter(|&(id, at)| stationary(self, id, at));
                    self.led_near.insert(
                        a,
                        Beside {
                            named: near,
                            ..Beside::default()
                        },
                    );
                }
                let near = self
                    .led_near
                    .get(&a)
                    .and_then(|s| s.named)
                    .filter(|&(id, at)| stationary(self, id, at));
                let why = if stalled >= LED_SAID {
                    led_held_up(front, goal, LED_SAID / 1_000_000)
                } else if stalled >= SETTLING_SAID {
                    if near.is_none() {
                        self.led_near.remove(&a);
                        return None;
                    }
                    unsettled(front, SETTLING_SAID)
                } else {
                    return None;
                };
                let near = near.map(|p| p.0);
                let by = near.map(sim::activity::Tested::Body);
                Some(self.with_asked(activity, beside_its_way(why, near), by))
            });
            // A change of route can restart the count for a goal while the carrier has stood still throughout.
            // Keep the parent informed across those searches, without interrupting the walker or guessing a cause.
            let stood = child.filter(|_| out).and_then(|a| {
                let part = self.carries.get(&a)?.board;
                let first = self.activities.members(a)?.first()?.body;
                let feet = c.body(first)?.pose.position;
                let tries = self.lay_tries.entry(a).or_default();
                let (at, since) = tries.stood.get_or_insert((feet, now));
                if apart(*at, feet) >= LED_NEARER {
                    *at = feet;
                    *since = now;
                }
                (now - *since >= LED_SAID).then(|| {
                    refusal(
                        "member.crew-held-up",
                        format!(
                            "{} leads its crew carrying {} back to its pile and has stood within {} mm of the same place for {} s",
                            show(first), show(part), LED_NEARER / 1000, LED_SAID / 1_000_000,
                        ),
                    )
                })
            });
            // The route search can reject a place before any walker is sent. If the crew
            // has to try beside the pile, say who occupies its original positions while
            // that is still true. This reports the obstruction without delaying a detour.
            let held_up = led.or(stood).map(|mut why| {
                let by = child.filter(|_| out);
                let by = by.and_then(|crew| self.step_held_by(crew, now));
                if let Some(by) = by.filter(|by| self.visible_beside(&tree, activity, *by)) {
                    why.detail += &format!("; {} is in the way of its next step", show(by));
                }
                why
            });
            let occupied = child.filter(|_| out).and_then(|a| {
                let tries = self.lay_tries.get(&a)?;
                if tries.tried == 0 && held_up.is_none() {
                    return None;
                }
                let positions = tries.pile?;
                let carry = self.carries.get(&a)?;
                let hands = self.activities.members(a)?;
                let who = c
                    .ids()
                    .filter_map(|id| {
                        let body = c.body(id)?;
                        if hands.iter().any(|h| h.body == id) {
                            return None;
                        }
                        let (g, [x, z]) = feet_of(&tree, &self.entries, &body.pose, now);
                        if g != carry.ground {
                            return None;
                        }
                        let p = Vec3::new(x, 0, z);
                        let h = hands
                            .iter()
                            .zip(positions)
                            .find(|(h, at)| {
                                apart(*at, p)
                                    < body_class(c, h.body).apart_mm(body_class(c, id)) * 1000
                            })?
                            .0;
                        (shown_as(&tree, Some(&self.closed), id) == id
                            && !members
                                .iter()
                                .any(|m| replica::who_may::private_to(&tree, id, m.soul).is_some()))
                        .then_some((id, h.body))
                    })
                    .min()?;
                Some((who.0, who.1, carry.board))
            });
            let stopped = match (held_up, occupied) {
                (why, Some((who, hand, part))) => {
                    let mut r = why
                        .unwrap_or_else(|| refusal("member.lay-beside", "trying beside the pile"));
                    r.detail += &format!(
                        "; {} stands where {} needs to stand to lay {} at its pile",
                        show(who),
                        show(hand),
                        show(part)
                    );
                    Some(BuildWait::Refused(
                        r,
                        Some(sim::activity::Tested::Body(who)),
                    ))
                }
                (why, None) => why.map(|r| BuildWait::Refused(r, None)),
            };
            // Several sent at once: one whose place would shut another's way lets it pass first ([`lets_pass`]), for
            // [`LETS_PASS`] in all, whatever becomes of the other. One place alone is in nobody's way.
            let sent: Vec<(Id, Sent)> = free
                .iter()
                .zip(&places)
                .filter(|_| places.len() > 1)
                .filter_map(|(m, (node, to, _))| {
                    let under_way = walking.contains(&(activity, m.body));
                    let feet = c.body(m.body)?.pose.position;
                    let way = b.town.corners_left(m.body).filter(|(on, _)| on == node);
                    let way = way.map(|(_, line)| {
                        let line = line.into_iter().map(|[x, z]| Vec3::new(x, to.y, z));
                        line.collect::<Vec<_>>()
                    });
                    // A line kept from another walk leads elsewhere.
                    let way = way
                        .filter(|w| {
                            w.last()
                                .is_some_and(|e| apart(*e, *to) <= skills::route::AT_SPOT)
                        })
                        .or_else(|| {
                            let straight = b.town.walks_straight(c.body(m.body)?, *to);
                            straight.then(|| vec![*to])
                        });
                    Some((
                        m.body,
                        Sent {
                            feet,
                            to: *to,
                            under_way,
                            climbs: c.carried(m.body),
                            way,
                        },
                    ))
                })
                .collect();
            let (bodies, sent): (Vec<Id>, Vec<Sent>) = sent.into_iter().unzip();
            let (mut waits, mut passing) = (BTreeSet::new(), None);
            for i in 0..sent.len() {
                let size = |o: usize| body_class(c, bodies[o]);
                let room = |o: usize, n: usize| size(n).apart_mm(size(o)) * 1000;
                let ground = |o: usize, at: Vec3| {
                    c.body(bodies[o]).is_none_or(|m| b.town.may_walk_to(m, at))
                };
                let (who, to) = (bodies[i], sent[i].to);
                let before = lets_pass(&sent, i, &waits, room, ground);
                let was = self.let_pass.remove(&who).filter(|w| w.to == to);
                if apart(sent[i].feet, to) <= crate::bodies::ON_PLACE
                    || was.is_none() && before.is_none()
                {
                    continue;
                }
                let mut pass = was.unwrap_or(LetPass::new(to));
                if pass.stands(before.is_some(), now) {
                    waits.insert(i);
                    b.stand_by.insert((activity, who));
                    if pass.spent >= SETTLING_SAID && passing.is_none() {
                        passing = before.map(|o| lets_by(who, bodies[o]));
                    }
                }
                self.let_pass.insert(who, pass);
            }
            let waits: BTreeSet<Id> = waits.into_iter().map(|i| bodies[i]).collect();
            let parts_out = || {
                let words = "nothing is left that it may take out";
                BuildWait::Refused(refusal("member.parts-out", words), None)
            };
            let short = child
                .and_then(|a| self.asm.as_ref()?.short(a))
                .map(|s| BuildWait::Refused(s.refusal.clone(), s.tested))
                .or(stopped)
                .or_else(|| self.kept_lift(&tree, (activity, child?)).flatten())
                .or_else(|| self.still_beneath(&tree, b, activity, now))
                .or_else(|| {
                    self.room_checks
                        .get(&activity)?
                        .waiting(now)
                        .then_some(BuildWait::CheckingRoom)
                })
                .or(passing.map(|r| BuildWait::Refused(r, None)))
                .or_else(|| over.then(parts_out))
                .or_else(|| self.quiet_said(activity));
            self.build_wait(&mut tree, activity, short, now);
            for (m, (node, point, facing)) in free.iter().zip(places) {
                let key = (activity, m.body);
                if waits.contains(&m.body) {
                    continue;
                }
                let beside = c.body(m.body).filter(|b| {
                    b.pose.frame.node == node
                        && apart(b.pose.position, point) <= crate::bodies::ON_PLACE
                });
                if let Some(b) = beside.filter(|_| !walking.contains(&key)) {
                    let turn = self.turns.get(&m.body);
                    if !steps_on(&self.hand_ups, turn, m.body, (b.pose.position, point)) {
                        continue;
                    }
                    if let Some(planned) = self.hand_ups.get_mut(&activity) {
                        planned.sent(m.body);
                    } else {
                        self.turns.entry(m.body).or_default().onto = taken;
                    }
                }
                todo.push((activity, m.body, m.soul, node, point, facing));
                joins.insert(key, m.intent);
            }
        }
        // A leave or another step can bypass the usual update above. Withdraw only this
        // provisional notice, never a reason the new step has supplied in its place.
        let ended: Vec<_> = self
            .room_checks
            .iter()
            .filter_map(|(&a, check)| (check.last != now).then_some(a))
            .collect();
        for a in ended {
            self.room_checks.remove(&a);
            if matches!(self.build_waits.get(&a), Some(BuildWait::CheckingRoom)) {
                self.build_wait(&mut tree, a, None, now);
            }
        }
        self.quiet_builds(&mut tree, b, &busy, walking, now);
    }
}
