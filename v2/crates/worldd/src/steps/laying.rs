//! A part laid down on the way and taken up again.

use super::*;

impl Engine {
    pub(in crate::engine) fn member_recovery_word(
        &self,
        tree: &Tree,
        crew: Id,
        body: Id,
        now: Micros,
    ) -> (Micros, Actor, Cause) {
        let current = || {
            let parent = member_parent(tree, crew)?;
            let ms = self.activities.everyone(crew)?;
            let soul = ms.iter().find(|m| m.body == body)?.soul;
            let (_, join) = self
                .follower_join(tree, body, soul)
                .filter(|x| x.0 == crew)?;
            let leave = [parent, crew]
                .into_iter()
                .find_map(|a| self.departures(tree, a, body, soul).first().map(|x| x.id));
            Some((soul, leave.unwrap_or(join)))
        };
        current().map_or((now, Actor::World, Cause::World), |(soul, id)| {
            (now, Actor::Soul(soul), Cause::Intent(id))
        })
    }

    /// Who holds a part for crew `a` of `parent` (`holds`) keeps the place they were sent to it at no longer than they
    /// stand there.
    fn leave_pickups(
        &self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, a): (Id, Id),
        holds: &[grips::Hold],
    ) {
        for hand in holds {
            let of = self.activities.everyone(a);
            let worker = of.and_then(|ms| ms.iter().find(|w| w.body == hand.body));
            if let Some(w) = worker
                && self.follower_join(tree, w.body, w.soul) == Some((a, w.intent))
            {
                b.release_vacated_pickup(parent, w.body, w.intent);
            }
        }
    }

    /// The membership rule itself decides how many grips are still needed.
    /// Try a single departure on a disposable tree. A needed holder stays, with no unseat request.
    pub(super) fn release_workers(
        &mut self,
        tree: &mut Tree,
        b: &mut crate::bodies::Bodies,
        parent: Id,
        now: Micros,
        queued: &[Act],
    ) -> bool {
        for a in self.activities.ids() {
            // Leave a completed child in place for a direct request addressed to it this tick.
            if member_parent(tree, a) != Some(parent)
                || queued.iter().any(|act| act.target == Some(a))
                || goal_of(tree, a).is_some()
                || named_load(tree, a).is_some()
                || self.working(&b.runner.controller, a, now)
                || self.carries.contains_key(&a)
                || self.raising.contains_key(&a)
            {
                continue;
            }
            // Those apart from the crew joined it last and go first (#9142).
            let Some(m) = self
                .activities
                .everyone(a)
                .and_then(|ms| ms.last())
                .cloned()
            else {
                continue;
            };
            let holds = holds_on(tree, a);
            // #7793: a take-apart keeps as many on a part that stands as hold it: its braces are about to leave.
            let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
            if let Some(h) = holds.as_ref().filter(|h| h.phase == grips::HELD)
                && node(a).and_then(|n| n.parent()) == Some(h.load)
                && node(parent).is_some_and(|n| self.member_takes_apart(n.kind()))
                && let Some(part) = node(h.load)
                && (h.holds.len() <= self.hold_count(part.kind().as_str())
                    // #7794: nor does one leave a part that keeps no other up any more: it is their next work.
                    || part.parent().zip(part.slot()).is_some_and(|(plan, slot)| {
                        (self.asm.as_ref())
                            .and_then(|asm| asm.structure().keeps(tree, plan))
                            .is_some_and(|k| k.get(&slot).is_some_and(Vec::is_empty))
                    }))
            {
                // #9142: they stay, but not where they came to it: another may be sent to the place they stepped from.
                self.leave_pickups(tree, b, (parent, a), &h.holds);
                continue;
            }
            if self.follower_join(tree, m.body, m.soul) != Some((a, m.intent))
                || self.kept.contains_key(&a)
                || holds
                    .as_ref()
                    .is_some_and(|h| !matches!(h.phase.as_str(), grips::HELD | grips::RELEASED))
            {
                continue;
            }
            if let Some(h) = holds.filter(|h| h.phase == grips::HELD)
                && let Some(load) = tree.handle(h.load).and_then(|n| tree.node(n))
                && load.slot().is_some()
                && load.parent() == self.build_parent(tree, parent)
            {
                // A seated part may still need its holder. Leave the hold and
                // its physical footprint alone, even if departure below fails.
                self.leave_pickups(tree, b, (parent, a), &h.holds);
            }
            let mut tr = tree.frozen();
            let from = self.activities.stream.len();
            let ask = Ask {
                soul: m.soul,
                intent: m.intent,
                at: now,
            };
            if self
                .leave_member(&mut tr, &mut b.runner.controller, ask, m.body, a)
                .is_ok()
            {
                let by = (now, Actor::Soul(m.soul), Cause::Intent(m.intent));
                self.drop_grip(&mut tr, a, m.body, now, by);
                self.collect(None);
                *tree = tr;
                return true;
            }
            self.activities.stream.truncate(from);
            self.activities.next = tree.next();
        }
        false
    }

    /// Use the very same foot and orientation admission as the actual raise.
    pub(super) fn raise_here(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        part: Id,
        feet: Vec3,
    ) -> R<Option<Raise>> {
        let node = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .ok_or_else(|| refusal("part-missing", show(part)))?;
        let kind = plain(node.kind().as_str());
        let Some(&spec) = self.raise_specs.get(kind) else {
            return Ok(None);
        };
        let pose = node.place().ok_or_else(invalid_station)?;
        if self
            .loads
            .get(kind)
            .ok_or_else(invalid_station)?
            .lies_along(pose.orientation)?
            .is_none()
        {
            return Ok(None);
        }
        let geo = up(spec, (pose.position, pose.orientation), feet)?;
        match self.raise_slot(tree, ground, plan, slot, &geo, part) {
            Ok(_) => Ok(Some(geo)),
            Err(r) if r.name == "raise.not-at-slot" => Ok(None),
            Err(r) => Err(r),
        }
    }

    /// What `plan`'s entry says of its place `slot`.
    fn place_entry(&self, plan: &str, slot: u64) -> Option<&Json> {
        let places = self.entries.get(plain(plan))?.get("slots")?.obj()?;
        Some(&places.get(usize::try_from(slot.checked_sub(1)?).ok()?)?.1)
    }

    /// #9142: the open place of `ready` that place `slot` of `plan` waits for, if any: the inner places of a row go
    /// first. A place whose entry names the side its part is raised from (`approach_mdeg`) waits for one behind it that
    /// names none and is nearer than the part raised there is long.
    pub(super) fn inner_first(
        &self,
        tree: &Tree,
        plan: Id,
        ready: &BTreeMap<u64, Vec<u64>>,
        slot: u64,
    ) -> Option<u64> {
        let ph = tree.handle(plan)?;
        let row = tree.node(ph)?;
        let kind = row.kind().as_str();
        let side = |n| self.place_entry(kind, n)?.get("approach_mdeg");
        let Some(&Json::Int(yaw)) = side(slot) else {
            return None;
        };
        let turn = crate::assembly::slot_turn(&self.asm.as_ref()?.slot_turns, kind, slot).ok()?;
        let raised = laid(turn, i64::try_from(yaw).ok()?).ok()?;
        let toward = raised.rotate(Vec3::new(0, 1 << 20, 0)).ok()?;
        let point = |n| sim::ground::scene::slot_point(tree, ph, n);
        let at = point(slot)?;
        let admits = &self.rules.kinds.get(kind)?.slots;
        ready
            .iter()
            .filter(|(n, needs)| **n != slot && needs.is_empty() && side(**n).is_none())
            .find_map(|(&n, _)| {
                let raises = admits.get(&n)?.iter();
                let raises = raises.filter_map(|k| self.raise_specs.get(plain(k.as_str())));
                let long = raises.map(|s| s.height).max()?;
                behind((at, toward), point(n)?, long).then_some(n)
            })
    }

    /// #9142: the open places of `ready` that lie farther out than place `slot` of `plan` in its row, the outermost first:
    /// of those that take the same kinds and join the same parts, by how far each lies from the middle of them all.
    pub(super) fn outer_of(
        &self,
        tree: &Tree,
        plan: Id,
        ready: &BTreeMap<u64, Vec<u64>>,
        slot: u64,
    ) -> Vec<u64> {
        let row = || {
            let ph = tree.handle(plan)?;
            let site = tree.node(ph)?;
            let kind = site.kind().as_str();
            let admits = &self.rules.kinds.get(kind)?.slots;
            let joins = |n| -> Option<BTreeSet<&str>> {
                let to = self.place_entry(kind, n)?.get("joins")?.arr()?.iter();
                Some(to.filter_map(|j| j.get("to")?.str()).collect())
            };
            let (own, takes) = (joins(slot)?, admits.get(&slot)?);
            let like = admits
                .iter()
                .filter(|(n, k)| *k == takes && joins(**n).as_ref() == Some(&own));
            let at = |n| sim::ground::scene::slot_point(tree, ph, n);
            let all: Vec<(u64, Vec3)> = like.filter_map(|(n, _)| Some((*n, at(*n)?))).collect();
            let of = i64::try_from(all.len()).ok().filter(|n| *n > 1)?;
            let mean = |v: fn(&Vec3) -> i64| all.iter().map(|(_, p)| v(p)).sum::<i64>() / of;
            let middle = Vec3::new(mean(|p| p.x), 0, mean(|p| p.z));
            let out = |p: Vec3| apart(p, middle) / 1_000;
            let own = out(at(slot)?);
            let mut outer: Vec<(i64, u64)> = (all.iter())
                .filter(|(n, _)| ready.get(n).is_some_and(Vec::is_empty))
                .map(|(n, p)| (-out(*p), *n))
                .filter(|(far, _)| -far > own)
                .collect();
            outer.sort_unstable();
            Some(outer.into_iter().map(|(_, n)| n).collect())
        };
        row().unwrap_or_default()
    }

    /// Whether another open place of `ready` waits for place `slot` of `plan`: one behind it ([`Self::inner_first`]), or
    /// one nearer the middle of its row where its part is handed up ([`Self::outer_of`]).
    pub(super) fn awaited(
        &self,
        tree: &Tree,
        plan: Id,
        ready: &BTreeMap<u64, Vec<u64>>,
        slot: u64,
    ) -> bool {
        let handed = self.hand_up_plans.handed(plan, slot);
        ready.keys().any(|&other| {
            self.inner_first(tree, plan, ready, other) == Some(slot)
                || handed && self.outer_of(tree, plan, ready, other).contains(&slot)
        })
    }

    pub(super) fn member_raise_lay(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        kind: &str,
        spec: Spec,
        load: &Load,
    ) -> R<RaiseLay> {
        let (ph, gh) = tree
            .handle(plan)
            .zip(tree.handle(ground))
            .ok_or_else(invalid_station)?;
        let node = tree.node(ph).ok_or_else(invalid_station)?;
        let pk = node.kind().as_str();
        let entry = self
            .place_entry(pk, slot)
            .ok_or_else(|| refusal("slot.unknown", slot.to_string()))?;
        let yaw = match entry.get("approach_mdeg") {
            None | Some(Json::Int(0)) => 0,
            Some(Json::Int(180_000)) if spec.symmetric => 180_000,
            _ => return Err(refusal("raise.approach", "a reverse lay needs symmetry")),
        };
        let world =
            sim::ground::scene::xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
        let rot = crate::assembly::slot_turn(
            &self.asm.as_ref().ok_or_else(invalid_station)?.slot_turns,
            pk,
            slot,
        )?;
        let at = sim::ground::scene::slot_points(tree, ph, gh)
            .map_err(|e| refusal("part-pose", e))?
            .into_iter()
            .find(|x| x.0 == slot)
            .ok_or_else(invalid_station)?
            .1;
        let lie = world
            .rot
            .then(rot)
            .and_then(|q| laid(q, yaw))
            .map_err(|_| invalid_station())?;
        let foot = station_distance(self.entries.get(kind), "member_raise_foot_mm")?.unwrap_or(0);
        let off = lie
            .rotate(Vec3::new(0, foot, 0))
            .map_err(|_| invalid_station())?;
        let p = at
            .plus(Vec3::new(off.x, spec.half_thick, off.z))
            .map_err(|_| invalid_station())?;
        check_delta(at, p)?;
        let normal = ((p, lie), None, None);
        // A symmetric part can stand either way. Keep a declared approach
        // and any balanced lay unchanged. Otherwise try its opposite on
        // clear floor before asking the crew to walk and turn (#9306).
        if !spec.symmetric || entry.get("approach_mdeg").is_some() {
            return Ok(normal);
        }
        // This is a proposed walk only. The joint carry already reads the
        // current walls and seated parts. Check afresh at set-down below.
        let read;
        let fixed = if let Some((_, _, fixed, _)) = self.fixed.get(&ground) {
            fixed
        } else {
            read = fixed_seated(tree, &self.loads, ground)
                .map_err(|_| invalid_station())?
                .0;
            &read
        };
        let at_lay = load.lying((p, lie))?;
        let here = fixed.seen_from(at.y);
        let top = sim::activity::carry::rest_top(&here, load, at_lay, &[])?;
        if top == 0
            || sim::activity::carry::borne_at_top(
                &here,
                top,
                sim::activity::carry::resting_outline(load, at_lay)?,
            )
        {
            return Ok(normal);
        }
        let other = at
            .plus(Vec3::new(-off.x, spec.half_thick, -off.z))
            .map_err(|_| invalid_station())?;
        let reverse = Quat::from_yaw_mdeg(180_000)
            .and_then(|q| q.then(lie))
            .map_err(|_| invalid_station())?;
        let geo = up(spec, (other, reverse), at)?;
        if !geo.clear_to(&here, at) {
            return Ok((normal.0, None, Some((geo, at))));
        }
        Ok(((other, reverse), Some(at), None))
    }

    /// Whether take-apart crew `crew`, bound for `point` with its first member at `feet`, has been bound there from
    /// the same place for more than [`TOLD_WALK_WAIT`]. Another place or another point starts the count again, and so
    /// does a minute of being held up there: it is tried again.
    fn takes_held_up(&mut self, crew: Id, point: Vec3, feet: Vec3, now: Micros) -> bool {
        let (_, _, since) = *self
            .told_walks
            .entry(crew)
            .and_modify(|t| {
                if t.0 != point
                    || apart(t.1, feet) > crate::bodies::ON_PLACE
                    || now - t.2 > TOLD_WALK_WAIT + crate::assembly::STALLED_CLEARABLE
                {
                    *t = (point, feet, now);
                }
            })
            .or_insert((point, feet, now));
        now - since > TOLD_WALK_WAIT
    }

    /// #7793: take-apart crew `crew`'s walk to where its part is laid is given up, for `why`: the way there is searched
    /// once more from where it stands, then the place is given up.
    fn lay_way_over(&mut self, crew: Id, why: Option<Refusal>) {
        let kept = self.lay_tries.entry(crew).or_default();
        let (tried, again) = (kept.tried, !std::mem::replace(&mut kept.again, true));
        if again {
            kept.why = why.or_else(|| kept.why.take());
            self.told_walks.remove(&crew);
            self.lay_ways.remove(&crew);
            self.led_stalls.remove(&crew);
        } else {
            self.next_lay_place(crew, tried, why);
        }
    }

    /// #7793: take-apart crew `crew` gives up the place it was to lay its part at, the `tried`th, for `why`.
    pub(super) fn next_lay_place(&mut self, crew: Id, tried: usize, why: Option<Refusal>) {
        let kept = self.lay_tries.entry(crew).or_default();
        kept.tried = tried + 1;
        kept.again = false;
        kept.why = why.or_else(|| kept.why.take());
        self.told_walks.remove(&crew);
        self.lay_ways.remove(&crew);
        self.led_stalls.remove(&crew);
    }

    /// #7793: what stands or lies on `ground` within [`LAY_NEAR`] of `at`, each where it is: things on it, and bodies
    /// other than the crew `hands`.
    fn lies_round(
        &self,
        tree: &Tree,
        c: &Controller,
        ground: Id,
        at: Vec3,
        hands: &[Member],
    ) -> Vec<(Id, Vec3)> {
        let things = tree.handle(ground).and_then(|g| tree.children(g));
        let things = things.unwrap_or(&[]).iter().filter_map(|h| {
            let n = tree.node(*h)?;
            let body = c.body(n.id()).is_some();
            let still = !body && n.slot().is_none() && self.activities.everyone(n.id()).is_none();
            still.then_some((n.id(), n.place()?.position))
        });
        let bodies = c
            .bodies()
            .filter(|m| m.pose.frame.node == ground && hands.iter().all(|h| h.body != m.id))
            .map(|m| (m.id, m.pose.position));
        things
            .chain(bodies)
            .filter(|(_, p)| apart(*p, at) <= LAY_NEAR)
            .collect()
    }

    /// #7794: whether take-apart crew `crew` goes on with `part`, out of its place and out of its hands: it lies on
    /// the ground it came from, farther from where it lay than a part is laid beside its pile ([`LAY_BESIDE`]), and has
    /// not been taken up again [`TAKEN_ON`] times already.
    pub(super) fn taken_on(&self, tree: &Tree, crew: Id, part: Id) -> bool {
        let on = || {
            let n = tree.node(tree.handle(part)?)?;
            let o = sim::activity::carry::origin(tree, part)?;
            let load = self.loads.get(plain(n.kind().as_str()))?;
            let middle = |at: Vec3, q: Quat| at.plus(q.rotate(load.middle).ok()?).ok();
            let here = n.place()?;
            let off = apart(
                middle(here.position, here.orientation)?,
                middle(o.position, o.orientation)?,
            );
            let beside = LAY_BESIDE.iter().copied().max()? * 1000;
            let crewed = self.activities.members(crew)?.len() as u64 >= load.crew;
            let times = self.lay_tries.get(&crew).map_or(0, |t| t.taken_on);
            Some(
                crewed
                    && times < TAKEN_ON
                    && n.slot().is_none()
                    && o.frame.slot.is_none()
                    && n.parent() == Some(o.frame.node)
                    && off > beside + sim::activity::carry::ORIGIN_NEAR,
            )
        };
        on().unwrap_or(false)
    }

    /// #9142: why crew `crew` does not take its part up again now: whoever it was let down beside still stands there.
    fn lies_beside(&self, tree: &Tree, c: &Controller, crew: Id, now: Micros) -> Option<Refusal> {
        let (who, stood) = self.lay_tries.get(&crew)?.kept_by?;
        let at = stands_at(tree, &self.entries, c, who, now);
        if crate::assembly::moved_off(stood, at) {
            return None;
        }
        let part = show(named_load(tree, crew)?);
        let name = "member.part-blocked";
        let said = crate::assembly::in_the_way(name, tree, &self.closed, who, |who| {
            format!(
                "{part} lies where it was let down, for {who} stands in its way; it is carried on \
                 once {who} has moved"
            )
        });
        Some(said.refusal)
    }

    /// #9142: take-apart crew `crew` was given a way to its part (`goes`), or refused it. One that lies out of its place
    /// already, and that they have no way to take up again, stays where it lies ([`LayTries::left_lying`]). #11082: one
    /// still in its place in `plan`, that they cannot take out of it for a minute, stays there a minute more, `why` said,
    /// and they are free for another. One that the world does not take while somebody is up there (`up`, and where)
    /// stays at once, for as long as they stand there. One that stands is held.
    pub(super) fn tried_where_it_is(
        &mut self,
        (tree, plan): (&Tree, Id),
        crew: Id,
        (why, up): (Option<&Refusal>, Option<(Id, Vec3)>),
        now: Micros,
    ) {
        let part = named_load(tree, crew).filter(|_| !self.carries.contains_key(&crew));
        let Some(n) = part.and_then(|p| tree.node(tree.handle(p)?)) else {
            return;
        };
        let slot = n.slot();
        if slot.is_some() && self.part_stands(tree, n.id()) {
            return;
        }
        let tries = self.lay_tries.entry(crew).or_default();
        let Some(slot) = slot else {
            if tries.left_lying(why.is_none(), now) {
                tries.taken_on = TAKEN_ON;
            }
            return;
        };
        let Some(why) = why else { return };
        let since = *tries.kept_since.get_or_insert(now);
        if up.is_some() || now - since >= crate::assembly::STALLED_CLEARABLE {
            let (until, why) = (now + STATION_AGAIN, why.clone());
            (self.takes_left).insert((plan, slot), TakeLeft { until, why, up });
        }
    }

    /// #9142: where one of the two goes who are to take `part` up again off `ground`, where crew `crew` laid it down on
    /// its way: to its ends, each to the nearer. Laid by its foot, its middle comes to lie farther from where they stood
    /// for that than anybody takes a part from, and then no grip of it says where to stand. None with both there, or with
    /// one of them no nearer for ten seconds.
    fn led_to_its_ends(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (crew, part, ground): (Id, Id, Id),
        hands: &[Member],
        now: Micros,
    ) -> Option<ApproachWalk> {
        let node = tree.node(tree.handle(part)?)?;
        let load = self.loads.get(plain(node.kind().as_str()))?;
        let at = node.place()?;
        let axis = load.lies_along(at.orientation).ok()??;
        let middle = at.orientation.rotate(load.middle).ok()?;
        let middle = at.position.plus(middle).ok()?;
        let entry = self.entries.get(plain(node.kind().as_str()));
        let ways = takers(load, entry, ([middle.x, middle.z], axis), false).ok()?;
        // Its front and its back, as the take reads them.
        let bodies: Vec<Id> = hands.iter().map(|h| h.body).collect();
        let first = grips::holders_first(&bodies, holds_on(tree, crew).as_ref(), part);
        let mut two = Vec::new();
        for body in first.iter().take(2) {
            let (on, feet) = stands(&b.runner.controller, *body).ok()?;
            let who = hands.iter().find(|h| h.body == *body)?;
            two.push((who, feet, (on == ground).then_some(())?));
        }
        let [(a, from_a, ()), (z, from_z, ())] = two[..] else {
            return None;
        };
        let point = |[x, z]: [i64; 2], feet: Vec3| Vec3::new(x, feet.y, z);
        let (to_a, to_z) = (ways.iter())
            .flat_map(|&[one, other]| [(one, other), (other, one)])
            .map(|(one, other)| (point(one, from_a), point(other, from_z)))
            .min_by_key(|(one, other)| apart(from_a, *one).max(apart(from_z, *other)))?;
        for (who, feet, to) in [(a, from_a, to_a), (z, from_z, to_z)] {
            if apart(feet, to) <= crate::bodies::ON_PLACE {
                continue;
            }
            if self.takes_held_up(crew, to, feet, now) {
                return None;
            }
            let face = sim::activity::carry::yaw_toward([middle.x - to.x, middle.z - to.z]).ok()?;
            return Some(ApproachWalk::Lead(who.clone(), ground, to, face));
        }
        None
    }

    /// #7794: a take-apart crew's part that stands and that its entry says is turned is laid down where it stands, as
    /// its members would ask it: toward where it lay when it was stood up there, or the other way. One who does not
    /// reach walks to its place beside the part; every other refusal is the build's wait.
    fn member_lays_down(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        crew: Id,
        (plan, slot, part): (Id, u64, Id),
        hands: &[Member],
        now: Micros,
    ) -> R<Option<ApproachWalk>> {
        let stale = || refusal("member.work-changed", show(crew));
        let (ground, _) = stands(&b.runner.controller, hands.first().ok_or_else(stale)?.body)?;
        let gh = tree.handle(ground).ok_or_else(stale)?;
        let ph = tree.handle(part).ok_or_else(stale)?;
        let node = tree.node(ph).ok_or_else(stale)?;
        let kind = plain(node.kind().as_str());
        let grips = self.grips.get(kind).cloned().unwrap_or_default();
        let (spec, [x, z]) = self.down_way(tree, ground, (plan, slot), part)?;
        let at = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| stale())?;
        // Each way: why it is refused, and where each of them stands for it.
        let mut refused = Vec::new();
        for way in [[x, z], [-x, -z]] {
            let c = &b.runner.controller;
            let who = hands
                .iter()
                .map(|h| Ok((body_class(c, h.body), stands(c, h.body)?.1, false)))
                .collect::<R<Vec<_>>>()?;
            let mut places =
                raise::down_stations((spec, &grips), (part, at.pos, at.rot), way, &who)?;
            // #9142: with two at a side, where they hold it from until it turns.
            if places.len() > 2 {
                let held = held_from(at, &spec, &places, |k| who[k].0).ok_or_else(stale)?;
                for ((_, p), (.., near)) in places.iter_mut().zip(held) {
                    *p = Vec3::new(near.x, p.y, near.z);
                }
            }
            // Either of two may ask; of more, the one at the lead's place.
            let ask = if places.len() > 2 { 1 } else { places.len() };
            let mut first = None;
            for &(k, _) in &places[..ask] {
                let toward = Value::Array([way[0], 0, way[1]].map(replica::sky::int).to_vec());
                let params = BTreeMap::from([(1, part.to_value()), (3, toward)]);
                let a = at_member(&hands[k], crew, Verb::Lower, params);
                let c = &mut b.runner.controller;
                match self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                    Ok(()) => {
                        self.told_walks.remove(&crew);
                        return Ok(None);
                    }
                    Err(r) => _ = first.get_or_insert(r),
                }
            }
            refused.push((first.ok_or_else(stale)?, places));
        }
        // #9142: more than two stand on the side the part is laid toward. They go round to its other side once that one
        // has been refused for ten seconds from their places there, and back the same way: never to and fro.
        let afar = |r: &Refusal| {
            let afar = ["part.grip-out-of-reach", "raise.crew-out-of-order"];
            afar.contains(&r.name)
        };
        let tries = self.lay_tries.entry(crew).or_default();
        let mut way = usize::from(tries.other_way);
        if !afar(&refused[way].0) {
            let since = *tries.way_shut.get_or_insert(now);
            if !afar(&refused[1 - way].0) || now - since <= TOLD_WALK_WAIT {
                return Err(refused.swap_remove(way).0);
            }
            way = 1 - way;
            tries.other_way = !tries.other_way;
        }
        tries.way_shut = None;
        let (why, places) = refused.swap_remove(way);
        // Whoever is farthest from its place goes there first, or if one stands in its way who has to go as well, that one.
        let c = &b.runner.controller;
        let mut goes: Vec<(i64, usize, Vec3, Vec3)> = Vec::new();
        for (k, to) in places {
            let here = stands(c, hands[k].body)?.1;
            let point = Vec3::new(to.x, here.y, to.z);
            goes.push((apart(here, point), k, here, point));
        }
        goes.sort_by_key(|(far, ..)| std::cmp::Reverse(*far));
        let class = |k: usize| body_class(c, hands[k].body);
        let is_shut = |&(_, k, here, point): &(i64, usize, Vec3, Vec3)| {
            goes.iter().any(|&(far, o, at, _)| {
                let room = class(k).apart_mm(class(o)) * 1000;
                o != k && far > skills::route::AT_SPOT && bars(here, point, at, room)
            })
        };
        let first = goes
            .iter()
            .find(|g| !is_shut(g) && g.0 > skills::route::AT_SPOT);
        let (far, k, here, point) = *first.or(goes.first()).ok_or_else(stale)?;
        if far <= skills::route::AT_SPOT {
            return Err(why);
        }
        check_delta(here, point)?;
        if self.takes_held_up(crew, point, here, now) {
            return Err(why);
        }
        let face = sim::activity::carry::yaw_toward([at.pos.x - point.x, at.pos.z - point.z])?;
        Ok(Some(ApproachWalk::Lead(
            hands[k].clone(),
            ground,
            point,
            face,
        )))
    }

    /// #7793, a take-apart crew's next step, asked as its members would ask it. Its part still seated: the unseat,
    /// asked as each member in turn; one told where to stand walks there, and the refusal is the build's wait
    /// otherwise. Its part in hand: the crew walks to where the part lay ([`sim::activity::carry::origin`]) and
    /// puts it on the ground there. The withdrawal and the put are the engine's own, judged as any crew's.
    pub(super) fn member_takes(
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
        if self.working(c, crew, now) || self.kept.contains_key(&crew) {
            return Ok(None);
        }
        let parent = member_parent(tree, crew).ok_or_else(stale)?;
        let (plan, _) = self.scope(tree, parent).ok_or_else(stale)?;
        let hands = self.activities.members(crew).ok_or_else(stale)?.to_vec();
        let m = hands.first().ok_or_else(stale)?.clone();
        let (ground, front) = stands(c, m.body)?;
        let stock = self
            .carries
            .get(&crew)
            .map(|k| k.board)
            .or_else(|| named_load(tree, crew))
            .ok_or_else(stale)?;
        if self
            .activities
            .members(parent)
            .ok_or_else(stale)?
            .iter()
            .any(|h| private(tree, plan, stock, h.soul))
        {
            return Err(refusal("object.private", ""));
        }
        if hands.iter().any(|h| {
            self.follower_join(tree, h.body, h.soul) != Some((crew, h.intent)) || c.carried(h.body)
        }) {
            return Err(stale());
        }
        // #11485: with a part it gets no further with, it is on its way to set it down elsewhere.
        if let Some(step) = self.walks_aside(tree, b, (parent, crew), now, busy) {
            return step;
        }
        let c = &b.runner.controller;
        // #9201's count, for a walk with the part in hand: its leader no nearer for [`LED_SAID`] is said, and for
        // [`LED_GIVEN_UP`] the walk is given up, as it is once the place walker gives it up or it is held up.
        let mut over = None;
        if self.carries.contains_key(&crew) {
            let goal = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
                .and_then(|l| l.goal)
                .filter(|g| apart(front, *g) > skills::route::AT_SPOT);
            match goal {
                Some(goal) => {
                    let was = self.led_stalls.get(&crew).copied();
                    let seen = led_seen(was, goal, apart(front, goal), now);
                    self.led_stalls.insert(crew, seen);
                    if led_stalled(seen.2, now) == Stalled::GivenUp {
                        over = Some(led_held_up(m.body, goal, LED_GIVEN_UP / 1_000_000));
                    }
                }
                None => {
                    self.led_stalls.remove(&crew);
                }
            }
            if let Some(wait @ (BuildWait::Held(join, ..) | BuildWait::Off { join, .. })) =
                self.build_waits.get(&crew)
                && *join == m.intent
            {
                over = Some(wait.said().0);
            }
        } else {
            self.led_stalls.remove(&crew);
        }
        if let Some(r) = over {
            let mut tr = tree.frozen();
            self.build_wait(&mut tr, crew, None, now);
            self.lay_way_over(crew, Some(r.clone()));
            return Err(r);
        }
        if walking.contains(&(crew, m.body))
            && let Some(led) = self
                .led
                .get(&crew)
                .filter(|l| l.walk == m.intent && l.front == m.body)
            && let Some(goal) = led.goal
        {
            let (_, axis) = led.turn.ok_or_else(stale)?;
            let face = sim::activity::carry::yaw_toward(axis)?;
            for h in hands.iter().skip(1) {
                b.release_pickup(parent, h.body, h.intent);
            }
            return Ok(Some(ApproachWalk::Lead(m, ground, goal, face)));
        }
        // One told where to stand for its part is on its way there: its walk is its crew's only as long as each pass asks
        // for it (`Bodies::retain_place_walks`). No nearer for ten seconds, it ends, and what the act is refused for is
        // said.
        if !self.carries.contains_key(&crew)
            && let Some((point, ..)) = self.told_walks.get(&crew).copied()
            && let Some(h) = hands
                .iter()
                .find(|h| walking.contains(&(crew, h.body)))
                .cloned()
            && let Ok((_, feet)) = stands(c, h.body)
            && !self.takes_held_up(crew, point, feet, now)
        {
            let gh = tree.handle(ground).ok_or_else(stale)?;
            let middle = tree
                .handle(stock)
                .and_then(|p| sim::ground::scene::xform_to(tree, p, gh).ok())
                .ok_or_else(stale)?
                .pos;
            let face = sim::activity::carry::yaw_toward([middle.x - point.x, middle.z - point.z])?;
            return Ok(Some(ApproachWalk::Lead(h, ground, point, face)));
        }
        let asked = hands
            .iter()
            .any(|h| busy(crew, h.body) || b.asking(h.body) || b.moving(h.body).is_some());
        if asked
            || hands.iter().any(|h| {
                c.body(h.body).is_none_or(|p| p.linear != Vec3::ZERO)
                    || c.input(h.body).is_none_or(|v| v.velocity != Vec3::ZERO)
            })
        {
            // Its part in hand, no walk of it under way, and its first member no nearer anything for ten seconds
            // (one of it is kept from its place in the carry): the crew sets the part down where it is. The engine
            // judges where it lands as for any crew, and a refusal is the build's wait. Never a crew standing with
            // a part in hand and no word.
            if !asked
                && self.carries.contains_key(&crew)
                && self.takes_held_up(crew, Vec3::ZERO, front, now)
            {
                let a = at_member(&m, crew, Verb::SetDown, BTreeMap::new());
                let c = &mut b.runner.controller;
                if let Err(no) = self.may_leave(tree, c, crew, now) {
                    let why = crate::assembly::Stated {
                        refusal: no.clone(),
                        tested: None,
                    };
                    let cause = Because::Refused(0);
                    self.looks_aside(tree, b, (parent, crew), (why, None), cause, now);
                    return Err(no);
                }
                self.act(tree, c, &mut b.slots, &b.town, &a, now)?;
                self.told_walks.remove(&crew);
            }
            return Ok(None);
        }
        let n = tree
            .handle(stock)
            .and_then(|h| tree.node(h))
            .ok_or_else(stale)?;
        let Some(carry) = self.carries.get(&crew) else {
            // #8500: laid down as far as somebody in the way let it be: asked again, refused while they are.
            if self.raise_parked(crew) {
                let part = BTreeMap::from([(1, stock.to_value())]);
                let a = at_member(&m, crew, Verb::Lower, part);
                let c = &mut b.runner.controller;
                self.act(tree, c, &mut b.slots, &b.town, &a, now)?;
                return Ok(None);
            }
            let seated = n.parent() == Some(plan) && n.slot().is_some();
            if !seated && (n.parent() != Some(ground) || n.slot().is_some()) {
                return Err(stale());
            }
            if let Some(slot) = n.slot().filter(|_| seated)
                && self.raise_specs.contains_key(plain(n.kind().as_str()))
                && self.part_stands(tree, stock)
            {
                return self.member_lays_down(tree, b, crew, (plan, slot, stock), &hands, now);
            }
            // What is carried out standing is taken by its ends: one who held it may have stepped in from its own, to
            // let another part by.
            if let Some(slot) = n.slot().filter(|_| seated)
                && self.part_stands(tree, stock)
                && let Some(on) = holds_on(tree, crew).filter(|h| h.load == stock)
            {
                for h in &hands {
                    let Some(x) = on.holds.iter().find(|x| x.body == h.body) else {
                        continue;
                    };
                    let other = Some(-x.hands[0].x.signum());
                    let (c, at) = (&b.runner.controller, (ground, plan));
                    let places = self.holder_places(tree, c, at, (stock, slot), &[h], other)?;
                    let feet = stands(c, h.body)?.1;
                    if let Some(&(_, point, face)) = places.first()
                        && apart(feet, point) > crate::bodies::ON_PLACE
                        && !self.takes_held_up(crew, point, feet, now)
                    {
                        return Ok(Some(ApproachWalk::Lead(h.clone(), ground, point, face)));
                    }
                }
            }
            // #9142: what stopped it would stop it again, and it would be held over them. Down safely it waits for them to
            // go, for a minute at most.
            if !seated && let Some(r) = self.lies_beside(tree, &b.runner.controller, crew, now) {
                return Err(r);
            }
            // Out of its place and not yet back where it lay (it was laid down first, or set down on the way), it is
            // taken up again.
            let verb = if seated { Verb::Unseat } else { Verb::Take };
            let gh = tree.handle(ground).ok_or_else(stale)?;
            let middle = tree
                .handle(stock)
                .and_then(|h| sim::ground::scene::xform_to(tree, h, gh).ok())
                .map(|x| x.pos)
                .ok_or_else(stale)?;
            // Refused, it is asked again once a second while the crew stands where it stood, as a refused put is (#9186).
            let feet: Vec<Vec3> = (hands.iter())
                .map(|h| stands(&b.runner.controller, h.body).map(|s| s.1))
                .collect::<R<_>>()?;
            if let Some((at, was, why)) = self
                .lay_tries
                .get(&crew)
                .and_then(|t| t.unseat_refused.as_ref())
                && now - at < UNSEAT_AGAIN
                && *was == feet
            {
                return Err(why.clone());
            }
            let mut first = None;
            for h in &hands {
                let a = at_member(h, crew, verb, BTreeMap::from([(1, stock.to_value())]));
                let c = &mut b.runner.controller;
                let told = match self.act_told(tree, c, &mut b.slots, &b.town, &a, now) {
                    Ok(()) => {
                        if !seated {
                            self.lay_tries.entry(crew).or_default().took_up_again();
                        }
                        return Ok(None);
                    }
                    Err(told) => told,
                };
                let feet = stands(&b.runner.controller, h.body)?.1;
                if let Some(place) = &told.place
                    && place.stand.on == ground
                    && !place.stand.carried
                {
                    let [x, y, z] = place.stand.at;
                    let point = Vec3::new(x, y, z);
                    if apart(feet, point) > crate::bodies::ON_PLACE {
                        check_delta(feet, point)?;
                        // Told the same place for ten seconds and no nearer it: the build says so, by the refusal
                        // that names who stands where. Never a walk asked over and over with no word.
                        if self.takes_held_up(crew, point, feet, now) {
                            return Err(told.refusal);
                        }
                        let face = sim::activity::carry::yaw_toward([middle.x - x, middle.z - z])?;
                        return Ok(Some(ApproachWalk::Lead(h.clone(), ground, point, face)));
                    }
                }
                first.get_or_insert(told.refusal);
            }
            if !seated
                && let Some(walk) =
                    self.led_to_its_ends(tree, b, (crew, stock, ground), &hands, now)
            {
                return Ok(Some(walk));
            }
            let why = first.unwrap_or_else(stale);
            let tries = self.lay_tries.entry(crew).or_default();
            tries.unseat_refused = Some((now, feet, why.clone()));
            return Err(why);
        };
        let lay = sim::activity::carry::origin(tree, stock)
            .filter(|o| o.frame.node == ground && o.frame.slot.is_none())
            .ok_or_else(|| {
                refusal(
                    "member.origin-missing",
                    format!("{} has no place on this ground it lay at", show(stock)),
                )
            })?;
        let (center, mut turn) = carry.load.lying((lay.position, lay.orientation))?;
        let c = &b.runner.controller;
        let radius = hands.iter().map(|h| class_radius(c, h.body) * 1000).max();
        let past_them = comes_down_past(carry.span, carry.load.half_length, radius.unwrap_or(0));
        // A put on bare ground turns a part as the ground is. One that lay turned otherwise, on its side say, is set down
        // as its crew holds it, which is as it took it up. #9142: so is one whose crew stands as near to it as whoever
        // took it from a floor above: a put would bring it down on its own carriers.
        let is_put = turned_as_its_ground(lay.orientation) && past_them;
        // #9142: what is set down covers the same ground either way round, so its crew lays it the way it comes.
        let other = |h: &Member| -> R<bool> {
            let (at, behind) = ends_at(carry, center, turn)?;
            Ok(the_other_way([front, stands(c, h.body)?.1], [at, behind]))
        };
        let comes = hands.get(1).filter(|_| !is_put);
        let comes = comes.map_or(Ok(false), other)?;
        let tries = self.lay_tries.entry(crew).or_default();
        if *tries.other_way_round.get_or_insert(comes) {
            let half = Quat::from_yaw_mdeg(180_000).and_then(|half| half.then(turn));
            turn = half.map_err(|_| invalid_station())?;
        }
        let (at, face) = guide(carry, center, turn)?;
        let (_, behind) = ends_at(carry, center, turn)?;
        let here = self.lays_it_here(tree, &b.runner.controller, (parent, crew), now);
        // Where it lay, or beside it: a place the crew is not getting to in ten seconds (another part lies there
        // now, or beside it) is given up for the next one across the part's line, 250 mm further each side in turn; one
        // where it would come to lie on something is given up at once.
        // All given up, the first is tried again once something that was there has moved or gone. A minute on the crew
        // sets the part down where it stands, and where it cannot, farther off (#7794): nobody is left holding it.
        let tries = self.lay_tries.entry(crew).or_default();
        tries.pile = Some([at, behind]);
        let tried = tries.tried;
        let (farther, places) = (tries.kept_down.is_some(), lay_places(tries));
        // #11082: or somebody who stays keeps it from there: down where it stands, at once.
        let here = here && !farther;
        let Some(off) = places.get(tried).copied().filter(|_| !here) else {
            let c = &b.runner.controller;
            let round = self.lies_round(tree, c, ground, lay.position, &hands);
            let kept = self.lay_tries.entry(crew).or_default();
            let (since, was) = kept.blocked.get_or_insert_with(|| (now, round.clone()));
            let there = |(id, p): &(Id, Vec3)| {
                let same =
                    |(o, q): &(Id, Vec3)| o == id && apart(*q, *p) < crate::assembly::MOVED_OFF;
                round.iter().any(same)
            };
            let over = here || now - *since >= crate::assembly::STALLED_CLEARABLE;
            if !was.iter().all(there) || (over && farther) {
                self.lay_tries.remove(&crew);
                self.told_walks.remove(&crew);
                self.lay_ways.remove(&crew);
            } else if over {
                // Where it is laid now it stays: the crew does not take it up again for the same pile.
                kept.taken_on = TAKEN_ON;
                let a = at_member(&m, crew, Verb::SetDown, BTreeMap::new());
                let c = &mut b.runner.controller;
                match self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                    Ok(()) => return Ok(None),
                    // Neither there nor here: farther off.
                    Err(r) => {
                        let kept = self.lay_tries.entry(crew).or_default();
                        (kept.blocked, kept.kept_down) = (None, Some(r));
                        (kept.tried, kept.again) = (0, false);
                    }
                }
            }
            let why = match self.lay_tries.get(&crew).and_then(|t| t.why.as_ref()) {
                Some(r) => format!(" ({}: {})", r.name, r.detail),
                None => String::new(),
            };
            let here = match self.lay_tries.get(&crew).and_then(|t| t.kept_down.as_ref()) {
                Some(r) => format!(
                    "or a minute on; it cannot be set down where they stand either ({}: {})",
                    r.name, r.detail
                ),
                None => "and a minute on sets it down where they stand or farther off".to_owned(),
            };
            return Err(refusal(
                "member.lay-blocked",
                format!(
                    "{} cannot be laid where it lay, nor up to {} mm beside it: its crew holds it, tries again once \
                     something there has moved, {here}{why}",
                    show(stock),
                    places.iter().copied().max().unwrap_or(0)
                ),
            ));
        };
        let along = [at.x - center.x, at.z - center.z];
        let long = (i128::from(along[0]).pow(2) + i128::from(along[1]).pow(2))
            .isqrt()
            .max(1);
        let across = |d: i64| (i128::from(d) * i128::from(off) * 1000 / long) as i64;
        let shift = [across(-along[1]), across(along[0])];
        let at = Vec3::new(at.x + shift[0], front.y, at.z + shift[1]);
        let behind = Vec3::new(behind.x + shift[0], front.y, behind.z + shift[1]);
        if apart(front, at) <= skills::route::AT_SPOT {
            let point = [
                lay.position.x + shift[0],
                front.y,
                lay.position.z + shift[1],
            ]
            .map(replica::sky::int);
            let a = if is_put {
                let put =
                    BTreeMap::from([(1, ground.to_value()), (3, Value::Array(point.to_vec()))]);
                at_member(&m, crew, Verb::Put, put)
            } else {
                at_member(&m, crew, Verb::SetDown, BTreeMap::new())
            };
            let c = &mut b.runner.controller;
            if let Err(r) = self.act(tree, c, &mut b.slots, &b.town, &a, now) {
                // #11474: what lies under the part there is at rest, so waiting opens nothing: the next place at once.
                let tips = r.name == sim::activity::carry::UNBALANCED;
                if tips || self.takes_held_up(crew, at, front, now) {
                    self.next_lay_place(crew, tried, Some(r.clone()));
                }
                return Err(r);
            }
            return Ok(None);
        }
        // The way there with the part in hand: straight, or pose by pose round what stands between, searched off the
        // clock. Searched anew for another place, and after a walk that came no nearer.
        let there = ([at.x, at.z], [behind.x, behind.z]);
        if self.lay_ways.get(&crew).is_none_or(|l| l.to != there) {
            let c = &b.runner.controller;
            let back = stands(c, hands.get(1).ok_or_else(stale)?.body)?.1;
            self.ask_lay_way(tree, c, crew, (front, back), (at, behind))?;
            return Ok(None);
        }
        let Some(l) = self.lay_ways.get_mut(&crew) else {
            return Err(stale());
        };
        let (at, face) = match &l.way {
            None => return Ok(None),
            Some(Err(r)) => {
                let r = r.clone();
                self.next_lay_place(crew, tried, Some(r));
                return Ok(None);
            }
            Some(Ok(None)) => (at, face),
            Some(Ok(Some(way))) => {
                let on = |(f, _): &([i64; 2], [i64; 2])| Vec3::new(f[0], front.y, f[1]);
                while way
                    .get(l.next)
                    .is_some_and(|p| apart(front, on(p)) <= crate::bodies::ON_PLACE)
                {
                    l.next += 1;
                }
                match way.get(l.next) {
                    Some(p) => {
                        let axis = [p.0[0] - p.1[0], p.0[1] - p.1[1]];
                        (on(p), sim::activity::carry::yaw_toward(axis)?)
                    }
                    None => (at, face),
                }
            }
        };
        check_delta(front, at)?;
        let params = BTreeMap::from([(CREW_WALK, crew.to_value())]);
        if let Some(r) = self.bound(tree, m.body, "carry:walk", Some(ground), &params) {
            return Err(r);
        }
        if self.takes_held_up(crew, at, front, now) {
            self.lay_way_over(crew, None);
            return Ok(None);
        }

        Ok(Some(ApproachWalk::Lead(m, ground, at, face)))
    }
}
