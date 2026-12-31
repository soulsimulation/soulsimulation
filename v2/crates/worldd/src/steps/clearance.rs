//! Clearances: a landing, the stock beside it, the ground under a part, a crossing of two ways.

use super::*;

impl Engine {
    /// The same final cut as Put, for each idle worker's own size. Only a destination
    /// is proposed here. The ordinary place walker still owns the route and every step.
    pub(super) fn member_landing_clearance(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        child: Id,
        free: &mut [&Member],
        now: Micros,
    ) -> R<Stations> {
        use sim::ground::scene::{cut_at, xform_to};
        let c = &b.runner.controller;
        let Some((load, hands, (plan, slot))) = self.working_part(tree, c, child, now) else {
            return Ok(vec![]);
        };
        if free.is_empty()
            || hands
                .iter()
                .any(|m| c.body(m.body).is_none_or(|b| b.linear != Vec3::ZERO))
        {
            return Ok(vec![]);
        }
        let (part, ground) = (load.board, load.ground);
        let invalid = || refusal("member.clearance-unread", show(part));
        let handle = |a| tree.handle(a).ok_or_else(invalid);
        let site = handle(plan)?;
        let target = xform_to(tree, site, handle(ground)?).map_err(|_| invalid())?;
        let material = tree.node(handle(part)?).ok_or_else(invalid)?;
        let held = material.place().ok_or_else(invalid)?;
        let current = load
            .track
            .last()
            .ok_or_else(invalid)?
            .2
            .then(held.orientation)
            .map_err(|_| invalid())?;
        let turn = self.asm.as_ref().ok_or_else(invalid)?.seating_turn(
            material.kind().as_str(),
            tree.node(site).ok_or_else(invalid)?.kind().as_str(),
            Some(slot),
            current,
            target.rot,
        )?;
        let frame = replica::pose::Frame {
            node: plan,
            slot: Some(slot),
        };
        for i in 0..free.len() {
            let id = free[i].body;
            let Some(body) = c.body(id).filter(|b| b.pose.frame.node == ground) else {
                continue;
            };
            let at = body.pose.position;
            let room = body_room(c, id);
            let inside = |p| {
                cut_at(tree, ground, part, frame, Vec3::ZERO, turn, room, p).map_err(|_| invalid())
            };
            if !inside(at)? {
                continue;
            }
            if let Some(place) = clear_place(b, ground, id, inside)? {
                free.swap(i, 0);
                return Ok(vec![place]);
            }
            return Err(refusal("member.clearance-waiting", show(id)));
        }
        Ok(vec![])
    }

    /// Whether the build itself sends its member `m` out of the way of `part`: it stands with nothing in hand, and its
    /// Soul may know of the part. It joined once and was told to decide nothing, so nothing else sends it anywhere.
    pub(super) fn may_send(
        &self,
        tree: &Tree,
        c: &Controller,
        (plan, part): (Id, Id),
        m: &Member,
    ) -> bool {
        // One who sits or sleeps there is not got up.
        c.input(m.body)
            .is_some_and(|v| v.stance == sim::controller::Stance::Stand)
            && c.claims(m.body)
                .is_some_and(|held| clearance_hands_free(tree, &self.rules, m.body, held))
            && !private(tree, plan, part, m.soul)
    }

    /// The first of `free` who is `there`, in the way of `part`, whom the build sends off itself ([`Engine::may_send`])
    /// and who has a place to walk to that `cut` does not take: brought to the front of `free`, with the nearest such
    /// place. Where none of them has one, the first of them alone. The one step for a part about to be lifted (#9257, #8774: a floor among them) and one set down (#9197).
    fn send_off(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (ground, plan, part): (Id, Id, Id),
        free: &mut [&Member],
        there: impl Fn(Id) -> bool,
        cut: impl Fn(Id, Vec3) -> R<bool>,
    ) -> R<Option<(Id, Option<Spot>)>> {
        let c = &b.runner.controller;
        let mut stuck = None;
        for i in 0..free.len() {
            let m = free[i];
            if !there(m.body) || !self.may_send(tree, c, (plan, part), m) {
                continue;
            }
            if let Some(place) = clear_place(b, ground, m.body, |p| cut(m.body, p))? {
                free.swap(i, 0);
                return Ok(Some((m.body, Some(place))));
            }
            stuck.get_or_insert((m.body, None));
        }
        Ok(stuck)
    }

    /// A part a crew of this build is about to take, with an idle member of the build on it (#8774) or where it would
    /// rise (#9257): the member is sent off ([`Engine::send_off`]) and the part taken once it is clear. A part with a
    /// floor is taken from under nobody (`part.stood-on`): anybody else on it, a member at other work or asleep among
    /// them, is given [`CROSSING`] to go by, and so is an idle one with nowhere to walk to. A walk off that never gets
    /// there ends too. Then the place is passed over,
    /// naming who is there, and its crew let go, so the build works on its other places until a stranger has moved, or
    /// for a minute where it is a member. Anybody else where a part without a floor would rise is named by the lift.
    pub(super) fn member_stock_clearance(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (parent, plan, crew): (Id, Id, Id),
        free: &mut [&Member],
        walking: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> R<Stations> {
        use crate::assembly::{STALLED_CLEARABLE, Stall};
        use sim::activity::{Tested, carry};
        use sim::ground::scene::{floors_held, on_floor_of, stood_on};
        let c = &b.runner.controller;
        let (Some(stock), Some((_, slot))) = (named_load(tree, crew), goal_of(tree, crew)) else {
            return Ok(vec![]);
        };
        let lies = tree.handle(stock).and_then(|h| tree.node(h));
        let Some(ground) = lies
            .filter(|n| n.slot().is_none())
            .and_then(|n| n.parent())
            // (its crew has it: in a carry, or in a raise, one stopped on its way among them)
            .filter(|_| !self.carries.contains_key(&crew) && !self.raising.contains_key(&crew))
        else {
            return Ok(vec![]);
        };
        let floors = floors_held(tree, stock, ground);
        let passed = |a: &crate::assembly::Assembly| a.skipped_with(plan, slot, stock).is_some();
        if self.asm.as_ref().is_none_or(passed) {
            return Ok(vec![]);
        }
        let up = lies_above(tree, stock, (plan, ground)) || on_build(tree, plan, ground);
        // Where the part passes as it is lifted: none where that is not known, as on another floor than its crew's.
        let front = self.activities.members(crew).and_then(|m| m.first());
        let rise = || {
            let n = tree.node(tree.handle(stock)?)?;
            let at = n.place()?;
            let (on, feet) = stands(c, front?.body).ok()?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let way = lift_room::rise(load, (at.position, at.orientation), feet.y)?;
            let way = carry_room::Sweep::new(load, load.held().ok()?, way)?;
            (on == ground && !up).then_some(way)
        };
        let rise = rise();
        // (nobody free is in a place)
        let places_at = carry_room::PlacesAt::new();
        let met = |id, at| {
            rise.as_ref()
                .is_some_and(|way| !lift_room::clear_at(tree, c, ground, way, &places_at, id, at))
        };
        let there = |id: Id| {
            let Some(m) = c.body(id).filter(|m| m.pose.frame.node == ground) else {
                return false;
            };
            // One already on its way off goes on until its whole body is clear; any other who walks goes by.
            let sent = walking.contains(&(parent, id));
            let room = if sent { class_radius(c, id) * 1000 } else { 0 };
            stood_on(&floors, m.pose.position, room)
                || (sent || m.linear == Vec3::ZERO) && met(id, None)
        };
        let cut = |id, p| Ok(stood_on(&floors, p, class_radius(c, id) * 1000) || met(id, Some(p)));
        let sent = self.send_off(tree, b, (ground, plan, stock), free, there, cut)?;
        let bodies = |ms: Option<&[Member]>| {
            let members = ms.unwrap_or_default();
            members.iter().map(|m| m.body).collect::<Vec<_>>()
        };
        // The crew's hands, and every member of the build (#5434: those apart from a crew too).
        let (hands, members) = (
            bodies(self.activities.members(crew)),
            bodies(self.activities.everyone(parent)),
        );
        let others = c.ids().filter(|id| !hands.contains(id));
        let foot = |id| stands(c, id).ok().map(|(node, at)| (id, node, at));
        let on = sent
            .map(|(id, _)| id)
            .or_else(|| on_floor_of(tree, stock, others.filter_map(foot)));
        let clear = sent.and_then(|(_, place)| place);
        let kept_off = self.fetches.gives_up(crew, now);
        let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
        if on.is_none()
            && let Some(refusal) = kept_off
        {
            let empty = Value::Array(vec![]);
            let clear = vec![(carry::F_GOAL, empty.clone()), (carry::F_LOAD, empty)];
            self.set_goal(tree, now, crew, clear)?;
            self.collect(None);
            let reason = crate::assembly::Stated {
                refusal,
                tested: None,
            };
            let joins = self.build_joins(parent);
            let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
            return Err(asm.skip(tree, (plan, slot), reason, joins, None, now));
        }
        let Some(on) = on else {
            // Its hands are empty until the take, so nothing else is counted of this crew yet.
            asm.unstalled(crew);
            return Ok(vec![]);
        };
        // Counted from when it was first found there: a walk off that never gets there ends too. The part is not in
        // hand, so it has no distance from its place.
        let cause = match clear {
            Some(_) => (Stall::Unstated, STALLED_CLEARABLE),
            None => (Stall::Body, CROSSING),
        };
        let up = asm.stalls(crew, now, cause, i64::MAX, 0);
        if let Some(place) = clear.filter(|_| !up) {
            return Ok(vec![place]);
        }
        let on_stock = on_floor_of(tree, stock, foot(on).into_iter());
        let refusal = match on_stock {
            Some(_) => sim::structure::on_part(tree, stock, on, false),
            None => part_blocked(tree, &self.closed, on, stock, "lifted"),
        };
        if !up {
            return Err(refusal);
        }
        // One not everyone may see is not named: its place is tried again a minute on.
        let seen = tree
            .handle(on)
            .and_then(|h| tree.node(h))
            .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone);
        let reason = crate::assembly::Stated {
            refusal,
            tested: seen.then_some(Tested::Body(on)),
        };
        let joins = self.build_joins(parent);
        // Nothing sends a member off it, so its move is not waited for.
        let stood = c
            .body(on)
            .filter(|_| !members.contains(&on))
            .map(|m| m.pose.position);
        let empty = Value::Array(vec![]);
        let clear = vec![(carry::F_GOAL, empty.clone()), (carry::F_LOAD, empty)];
        self.set_goal(tree, now, crew, clear)?;
        self.collect(None);
        let asm = self.asm.as_mut().ok_or_else(invalid_station)?;
        asm.unstalled(crew);
        let refusal = asm.skip(tree, (plan, slot), reason, joins, stood, now);
        if on_stock.is_some() && seen && stood.is_some() {
            asm.keep_floor(tree, (plan, slot), parent, stock);
        }
        Err(refusal)
    }

    /// #9197: crew `crew`'s set-down was refused `why`. Where that is for a body the part would come down on, and the body
    /// is a member of the build who stands there idle, it is sent off ([`Engine::send_off`]), and the set-down is asked
    /// again on the next pass. For anybody else there, a member at other work, asleep or holding something among them, or
    /// with no clear place, `why` stands.
    pub(super) fn member_under_clearance(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (crew, now): (Id, Micros),
        why: Refusal,
        free: &mut [&Member],
    ) -> R<Stations> {
        let c = &b.runner.controller;
        let hands = self.activities.members(crew).unwrap_or_default();
        let (true, Some(k), [f, h, ..], Some((plan, _))) = (
            why.name == replica::edit::BURIES,
            self.carries.get(&crew),
            hands,
            goal_of(tree, crew),
        ) else {
            return Err(why);
        };
        let f = stands_on(tree, c, k.ground, f.body)?;
        let h = stands_on(tree, c, k.ground, h.body)?;
        let outline = k.landing(f, h)?;
        let holders: Vec<Id> = hands.iter().map(|m| m.body).collect();
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (k.ground, (f.y + h.y) / 2);
        let there = under(c, tree, on, &outline, &holders, places);
        match self.send_from_under(tree, b, (k, plan), (&outline, &there), free)? {
            Some(place) => Ok(vec![place]),
            None => Err(why),
        }
    }

    /// Where the first of `free` who is `there`, inside the `outline` part `k` would come down on, walks to be clear of
    /// it ([`Engine::send_off`]).
    fn send_from_under(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (k, plan): (&Carry, Id),
        (outline, there): (&sim::activity::carry::Quad, &BTreeSet<Id>),
        free: &mut [&Member],
    ) -> R<Option<Spot>> {
        let cut = |id, p: Vec3| {
            let r = class_radius(&b.runner.controller, id) * 1000;
            Ok(stands_in(outline, [p.x, p.z], r))
        };
        let there = |id| there.contains(&id);
        let sent = self.send_off(tree, b, (k.ground, plan, k.board), free, there, cut)?;
        Ok(sent.and_then(|s| s.1))
    }

    /// #9242: a member of the build who stands idle where crew `crew`'s part, its carry broken off and kept held, would
    /// come down is sent off as from under any set-down (#9197): the world then sets the part down by itself.
    pub(super) fn member_under_kept(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        free: &mut [&Member],
    ) -> R<Stations> {
        let there = self.kept_from(crew).unwrap_or_default();
        let (false, Some(k), Some((plan, _))) = (
            there.is_empty(),
            self.carries.get(&crew),
            goal_of(tree, crew),
        ) else {
            return Ok(vec![]);
        };
        let outline = match k.release_landing(None)? {
            Some(outline) => outline,
            // One whose lift was ended goes back along it.
            None => match k.back_landing()? {
                Some(outline) => outline,
                None => return Ok(vec![]),
            },
        };
        let place = self.send_from_under(tree, b, (k, plan), (&outline, &there), free)?;
        Ok(place.into_iter().collect())
    }

    /// Recheck the authority behind the request, even when only retaining
    /// a walk already underway. No step or station wait may disclose a hidden job.
    pub(super) fn crossing_current(
        &self,
        tree: &Tree,
        c: &Controller,
        (parent, plan): (Id, Id),
        free: &[&Member],
        need: &Crossing,
        now: Micros,
    ) -> Option<()> {
        let child = need.child;
        let (other_plan, others) = self.scope(tree, need.other)?;
        let members = self.activities.everyone(parent)?;
        let hands = self.activities.members(child)?;
        let m = free.iter().find(|m| m.intent == need.join)?;
        let stock = tree.node(tree.handle(need.stock)?)?;
        let at = stock.place()?;
        let public = |id| {
            tree.handle(id).and_then(|h| tree.node(h)).is_some_and(|n| {
                n.audience() == replica::world_model::Audience::Everyone
                    && shown_as(tree, Some(&self.closed), id) == id
                    && !matches!(replica::who_may::ownership(tree, id), Some((_, true, _)))
            })
        };
        let visible = [
            parent, need.other, child, plan, other_plan, need.stock, need.load,
        ]
        .into_iter()
        .chain(members.iter().chain(others).map(|m| m.body))
        .all(public);
        let asm = self.asm.as_ref()?;
        (visible
            && now < need.until
            && plan == need.plan
            && other_plan == need.goal.0
            && member_parent(tree, child) == Some(need.other)
            && !self.scope_leaving(tree, need.other)
            && goal_of(tree, child) == Some(need.goal)
            && crate::assembly::in_slot(tree, child, sim::activity::carry::SLOT) == Some(need.load)
            && self.activities.holder(need.walk.body) == Some(child)
            && members
                .iter()
                .map(|m| m.intent)
                .eq(need.members.iter().copied())
            && hands
                .iter()
                .map(|m| m.intent)
                .eq(need.joins.iter().copied())
            && hands.iter().all(|h| others.iter().any(|m| same_join(h, m)))
            && stock.parent() == Some(need.ground)
            && stock.slot().is_none()
            && (at.position, at.orientation) == need.pose
            && self.may_send(tree, c, (plan, need.stock), m)
            && c.body(m.body)
                .is_some_and(|p| p.pose.frame.node == need.ground)
            && asm
                .goal_admits(tree, &self.rules, plan, need.slot, Some(need.stock))
                .is_ok()
            && asm
                .goal_admits(tree, &self.rules, other_plan, need.goal.1, Some(need.load))
                .is_ok()
            && !self
                .activities
                .ids()
                .into_iter()
                .any(|a| named_load(tree, a) == Some(need.stock)))
        .then_some(())
    }

    /// A worker cannot lift a floor while a carrier stands on it, and that
    /// carrier needs to walk past this worker. Only the worker's own build
    /// considers moving them, after exhausting its ordinary assignments.
    fn crossed_passage(
        &self,
        tree: &Tree,
        c: &Controller,
        (parent, plan): (Id, Id),
        free: &[&Member],
        now: Micros,
    ) -> Option<(usize, Id, Crossing)> {
        use sim::{activity::Tested, ground::scene::on_floor_of};
        if free.is_empty() {
            return None;
        }
        let asm = self.asm.as_ref()?;
        let members = self.activities.everyone(parent)?;
        asm.occupied_floors(tree, parent, plan, members)
            .find_map(|(slot, stock, foot, until)| {
                let child = self.activities.holder(foot)?;
                let other = member_parent(tree, child)?;
                if other == parent {
                    return None;
                }
                let (carry, _, goal) = self.working_part(tree, c, child, now)?;
                let hint = asm.approaches.get(&child)?;
                let crate::assembly::Approach::Passage(walk) = hint.approach else {
                    return None;
                };
                let BuildWait::Refused(r, Some(Tested::Body(id))) = self.build_waits.get(&other)?
                else {
                    return None;
                };
                let index = free.iter().position(|m| m.body == *id)?;
                let m = free[index];
                let ground = carry.ground;
                let current = stands(c, foot).ok()?;
                if walk.body != foot
                    || current != (ground, walk.from)
                    || hint.part != carry.board
                    || hint.goal != goal
                    || asm.tested(child, r) != Some(Tested::Body(m.body))
                    || on_floor_of(tree, stock, [(foot, ground, walk.from)].into_iter())
                        != Some(foot)
                {
                    return None;
                }
                let at = tree.node(tree.handle(stock)?)?.place()?;
                let need = Crossing {
                    plan,
                    other,
                    child,
                    pose: (at.position, at.orientation),
                    members: members.iter().map(|m| m.intent).collect(),
                    walk,
                    until,
                    slot,
                    ground,
                    stock,
                    join: m.intent,
                    load: carry.board,
                    goal,
                    joins: hint.joins.clone(),
                };
                self.crossing_current(tree, c, (parent, plan), free, &need, now)?;
                Some((index, child, need))
            })
    }

    /// The first 100 mm of an admitted carrier walk can already trigger
    /// the ordinary stock retry. Try it, but do not send the worker back
    /// onto the rest of that passage. Other stations remain candidates.
    pub(super) fn crossing_station(
        &self,
        c: &Controller,
        parent: Id,
        free: &[&Member],
        work: &Work,
    ) -> Option<crate::assembly::Stated> {
        let record = self.joined_clearances.get(&parent)?;
        let need = record.crossing.as_ref()?;
        record.walk.as_ref()?;
        let carrier = need.walk.body;
        if work.0 != Some((need.stock, need.slot))
            || !self
                .asm
                .as_ref()?
                .passing(record.child, need.load, need.ground, need.walk)
        {
            return None;
        }
        let (m, (ground, point, _)) = free
            .iter()
            .zip(&work.1)
            .find(|(m, _)| m.intent == need.join)?;
        let (on, at) = stands(c, carrier).ok()?;
        let room = crate::assembly::passing_room(class_radius(c, carrier), class_radius(c, m.body));
        if *ground != need.ground
            || on != *ground
            || at == need.walk.to
            || crate::assembly::pass_clear(at, need.walk.to, *point, room)
        {
            return None;
        }
        Some(crate::assembly::way_blocked(
            Some(sim::activity::Tested::Body(carrier)),
            format!("{} is passing the pickup place", show(carrier)),
        ))
    }

    pub(super) fn clear_crossing(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        scope: (Id, Id),
        free: &[&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> Option<(usize, Spot)> {
        let parent = scope.0;
        let c = &b.runner.controller;
        let old = self.joined_clearances.remove(&parent);
        // Reaching the edge of the passage can already let the carrier
        // through. Keep only a walk still in progress under this same join.
        // A displaced grant or a second attempt needs new evidence below.
        if let Some(record) = old.as_ref()
            && let (Some(need), Some(walk)) = (&record.crossing, &record.walk)
            && walks.contains(&(parent, walk.body))
            && b.moving(walk.body) == Some(walk.join)
            && let Some(index) = free
                .iter()
                .position(|m| (m.body, m.intent) == (walk.body, walk.join))
            && c.body(walk.body)
                .is_some_and(|p| p.pose.frame.node == walk.ground)
            && self.may_send(tree, c, (scope.1, need.stock), free[index])
        {
            let spot = (walk.ground, walk.point, walk.face);
            self.joined_clearances.insert(parent, old?);
            return Some((index, spot));
        }
        if let Some(r) = old.as_ref()
            && let Some(need) = &r.crossing
            && now < need.until
            && free.iter().any(|m| m.intent == need.join)
            && self
                .asm
                .as_ref()?
                .passing(r.child, need.load, need.ground, need.walk)
        {
            self.joined_clearances.insert(parent, old?);
            return None;
        }
        let (index, child, need) =
            self.crossed_passage(tree, &b.runner.controller, scope, free, now)?;
        let path = ClearancePath::Passage(need.walk);
        let mut record = old
            .filter(|p| p.child == child && p.crossing.as_deref() == Some(&need))
            .unwrap_or_else(|| JoinedClearance {
                child,
                crossing: Some(Box::new(need)),
                walk: None,
                boxed: None,
                rejected: BTreeMap::new(),
            });
        let place = self.joined_clearance_place(
            tree,
            b,
            parent,
            path,
            &mut [free[index]],
            walks,
            now,
            &mut record,
        );
        self.joined_clearances.insert(parent, record);
        place.ok().flatten().map(|p| (index, p))
    }

    /// Let a joined idle member clear a suspended part's translation before it walks.
    /// The actual walk and the resumed carry still go through ordinary admission.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn joined_approach_clearance(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, child): (Id, Id),
        path: ClearancePath,
        free: &mut [&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
    ) -> R<Option<(Id, Vec3, Quat)>> {
        let mut clearance = self
            .joined_clearances
            .remove(&parent)
            .filter(|p| p.child == child && p.crossing.is_none())
            .unwrap_or_else(|| JoinedClearance {
                crossing: None,
                child,
                walk: None,
                boxed: None,
                rejected: BTreeMap::new(),
            });
        let next =
            self.joined_clearance_place(tree, b, parent, path, free, walks, now, &mut clearance);
        if clearance.walk.is_some() || !clearance.rejected.is_empty() || clearance.boxed.is_some() {
            self.joined_clearances.insert(parent, clearance);
        }
        next
    }

    #[allow(clippy::too_many_arguments)]
    fn joined_clearance_place(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        parent: Id,
        path: ClearancePath,
        free: &mut [&Member],
        walks: &BTreeSet<(Id, Id)>,
        now: Micros,
        clearance: &mut JoinedClearance,
    ) -> R<Option<(Id, Vec3, Quat)>> {
        let c = &b.runner.controller;
        let Some((carry, hands, (plan, _))) = self.working_part(tree, c, clearance.child, now)
        else {
            clearance.walk = None;
            return Ok(None);
        };
        let (ground, passage) = match path {
            ClearancePath::Continue => (carry.ground, None),
            ClearancePath::Travel(_, g, _) | ClearancePath::Leg(_, g, ..) => (g, None),
            ClearancePath::Passage(w) => (carry.ground, Some(w)),
        };
        let eligible = |m: &Member| {
            !private(tree, plan, carry.board, m.soul)
                && c.claims(m.body)
                    .is_some_and(|claims| clearance_hands_free(tree, &self.rules, m.body, claims))
        };
        let ground_version = b.town.versions.of(ground);
        let body_blocks = |m, at, point| {
            let Some(build) = c.build(m) else { return true };
            c.bodies().any(|other| {
                let frame = other.pose.frame;
                other.id != m
                    && frame.node == ground
                    && frame.slot.is_none()
                    && c.build(other.id).is_none_or(|other_build| {
                        let room = build.size.apart_mm(other_build.size) * 1000;
                        bars(at, point, other.pose.position, room)
                    })
            })
        };
        let members = self.activities.everyone(parent).unwrap_or_default();
        let present = |join| members.iter().any(|m| m.intent == join);
        clearance.retain(ground, present);
        if let Some(old) = clearance.walk.take()
            && old.ground == ground
            && present(old.join)
        {
            if matches!(self.build_waits.get(&parent), Some(BuildWait::Off { join, body, node, at, .. })
                if (*join, *body, *node, *at) == (old.join, old.body, old.ground, old.point))
            {
                let key = (old.join, old.ground, old.point);
                clearance
                    .rejected
                    .entry(key)
                    .or_insert_with(|| ClearanceRejection {
                        ground_version,
                        body_blocked: c.body(old.body).is_some_and(|body| {
                            body_blocks(old.body, body.pose.position, old.point)
                        }),
                        tried_again: false,
                    });
            } else if (walks.contains(&(parent, old.body))
                || b.retrying_place(parent, old.body, old.point))
                && let Some(i) = free
                    .iter()
                    .position(|m| (m.body, m.intent) == (old.body, old.join) && eligible(m))
            {
                let place = (ground, old.point, old.face);
                free.swap(0, i);
                clearance.walk = Some(old);
                return Ok(Some(place));
            }
        }
        if free.is_empty() {
            return Ok(None);
        }
        // A routed turn or changing support has no single translating approach to predict.
        if !carry.way.is_empty()
            || carry.ground != ground
            || hands.len() < 2
            || matches!(path, ClearancePath::Travel(leader, ..) | ClearancePath::Leg(leader, ..) if hands[0].body != leader)
        {
            return Ok(None);
        }
        let position = |id| {
            let q = c.body(id)?;
            (q.pose.frame.node == ground && q.pose.frame.slot.is_none()).then_some(q.pose.position)
        };
        let Some(crew) = hands
            .iter()
            .map(|m| Some((m.body, position(m.body)?)))
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(None);
        };
        let front = crew[0].1;
        let back = crew[1].1;
        let boxed = Boxed {
            ground_version,
            walk: match path {
                ClearancePath::Travel(_, _, at) | ClearancePath::Leg(_, _, at, _) => [at; 2],
                ClearancePath::Passage(w) => [w.from, w.to],
                ClearancePath::Continue => [front; 2],
            },
            face: match path {
                ClearancePath::Leg(.., q) => Some(q),
                _ => None,
            },
            stood: (crew.iter().map(|&(id, at)| (id, Some(at))))
                .chain(free.iter().map(|m| (m.body, position(m.body))))
                .collect(),
        };
        if let Some((body, was, at)) = &clearance.boxed
            && *was == boxed
            && now - at < BOXED_AGAIN
        {
            return Err(refusal("member.clearance-waiting", show(*body)));
        }
        clearance.boxed = None;
        // The crew's walk in straight pieces, one where its heading stays.
        let pieces = match path {
            ClearancePath::Travel(_, _, goal) => {
                let delta = goal.minus(front).map_err(|_| invalid_station())?;
                if delta.y != 0 || delta == Vec3::ZERO {
                    return Ok(None);
                }
                let (centre, face) = carry.node_at(front, back)?;
                let goal_centre = centre.plus(delta).map_err(|_| invalid_station())?;
                let samples = carry.step_samples(now, (goal_centre, face))?;
                let moved = |&(id, at): &(Id, Vec3)| Some((id, [at, at.plus(delta).ok()?]));
                let crew = crew.iter().map(moved).collect::<Option<Vec<_>>>();
                vec![(crew.ok_or_else(invalid_station)?, samples)]
            }
            ClearancePath::Leg(_, _, goal, face) => {
                super::super::route::pieces(carry, &crew, goal, face).ok_or_else(invalid_station)?
            }
            ClearancePath::Passage(w) if crew.contains(&(w.body, w.from)) => {
                let samples = carry.step_samples(now, carry.node_at(front, back)?)?;
                vec![(
                    crew.iter().map(|&(id, at)| (id, [at; 2])).collect(),
                    samples,
                )]
            }
            ClearancePath::Passage(_) | ClearancePath::Continue => return Ok(None),
        };
        let (Some(first), Some(last)) = (pieces.first(), pieces.last()) else {
            return Ok(None);
        };
        let still: carry_room::Piece = (
            crew.iter().map(|&(id, at)| (id, [at; 2])).collect(),
            [first.1[0]; 2],
        );
        let still = carry_room::swept(tree, carry, still);
        let ends = last.0.clone();
        let pieces: Vec<_> = (pieces.into_iter())
            .map(|p| carry_room::swept(tree, carry, p))
            .collect();
        // Whether every piece leaves the worker room, read up to the first that does not or that is not known.
        let passed = |id, feet| {
            (pieces.iter())
                .map(|piece| carry_room::walk_clearance(c, carry, piece, (id, feet)))
                .find(|clear| *clear != Some(true))
                .unwrap_or(Some(true))
        };
        let current = |id, feet| carry_room::walk_clearance(c, carry, &still, (id, feet));
        let mut waiting = None;
        for i in 0..free.len() {
            let m = free[i];
            if !eligible(m) {
                continue;
            }
            let Some(body) = c.body(m.body).filter(|q| {
                q.linear == Vec3::ZERO
                    && b.moving(m.body).is_none()
                    && c.input(m.body).is_some_and(|input| {
                        input.velocity == Vec3::ZERO
                            && input.stance == sim::controller::Stance::Stand
                    })
            }) else {
                continue;
            };
            let Some(at) = position(m.body) else { continue };
            let Some(build) = c.build(m.body) else {
                continue;
            };
            // A worker waiting through the ensuing Put also leaves room for the
            // crew to approach its holds and retreat after release.
            let room_to_fit = |point| {
                ends.iter().all(|&(id, [_, end])| {
                    c.build(id).is_some_and(|carrier| {
                        apart(end, point)
                            >= crate::assembly::PUT_REACH + build.size.apart_mm(carrier.size) * 1000
                    })
                })
            };
            let rejected = clearance
                .rejected
                .keys()
                .any(|(join, node, _)| (*join, *node) == (m.intent, ground));
            // After a displaced grant, clearing the translation alone may still
            // leave the worker in the way of the final fit.
            let clears_passage = |point| {
                passage.is_none_or(|w| {
                    let apart = crate::assembly::passing_room(
                        class_radius(c, w.body),
                        class_radius(c, m.body),
                    );
                    crate::assembly::pass_clear(w.from, w.to, point, apart)
                })
            };
            if passage.is_some() {
                if clears_passage(at) {
                    continue;
                }
            } else if passed(m.body, [at; 2]) != Some(false) && (!rejected || room_to_fit(at)) {
                continue;
            }
            // The very first search can already be boxed in.
            waiting.get_or_insert(m.body);
            let Some(surface) = b.town.surfaces_for(build.size).and_then(|m| m.get(&ground)) else {
                continue;
            };
            let retry_points: Vec<_> = clearance
                .retry_points(m.intent, ground, ground_version)
                .collect();
            let search = (1..=sim::spots::RINGS).flat_map(|ring| {
                let d = ring * sim::spots::PITCH;
                [(d, 0), (-d, 0), (0, d), (0, -d)]
            });
            let candidates = search.filter_map(|(dx, dz)| at.plus(Vec3::new(dx, 0, dz)).ok());
            for point in candidates.chain(retry_points) {
                check_delta(at, point)?;
                let at_capacity = clearance.full(m.intent, ground);
                let rejection = clearance.rejected.get_mut(&(m.intent, ground, point));
                if at_capacity && rejection.is_none() {
                    continue;
                }
                if rejection
                    .as_ref()
                    .is_some_and(|r| !r.can_retry(ground_version))
                {
                    continue;
                }
                if !clears_passage(point)
                    || !room_to_fit(point)
                    || surface.check_level_chord(body, point).is_err()
                    || body_blocks(m.body, at, point)
                    || current(m.body, [at, point]) != Some(true)
                    || passed(m.body, [point; 2]) != Some(true)
                {
                    continue;
                }
                if let Some(rejection) = rejection {
                    rejection.tried_again = true;
                }
                let face = sim::controller::facing_toward(at, point).unwrap_or(Quat::IDENTITY);
                clearance.walk = Some(ClearanceWalk {
                    body: m.body,
                    join: m.intent,
                    ground,
                    point,
                    face,
                });
                free.swap(i, 0);
                return Ok(Some((ground, point, face)));
            }
        }
        if let Some(body) = waiting {
            clearance.boxed = Some((body, boxed, now));
            return Err(refusal("member.clearance-waiting", show(body)));
        }
        Ok(None)
    }
}
