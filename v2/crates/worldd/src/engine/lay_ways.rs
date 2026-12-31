//! Puts and lifts begun and stopped, ways for a part to be laid, and activities whose kind is added or withdrawn.

use super::*;

impl Engine {
    /// The thing that `body` is handed when it says yes to `offer` at `now`, if it may.
    pub(crate) fn gives_to(&self, offer: Id, body: Id, now: Micros) -> Option<Id> {
        self.activities.gives_to(offer, body, now)
    }

    /// Whether act `id` waits for its way (a lift, [`WayAsk`]): it is answered when the way comes back.
    pub fn waits(&self, id: Id) -> bool {
        self.waiting.contains_key(&id)
            || self
                .carry_commits
                .values()
                .any(|(_, by)| by.is_some_and(|by| by.0 == id))
            || self.held.values().flatten().any(|a| a.id == id)
            || self.coming_down(id)
    }

    /// The end of an explicit fit and its bounded allowance for the walkers' map.
    pub(crate) fn put_started(&mut self, a: &Act) -> Option<(Micros, Micros)> {
        if a.verb != Verb::Put {
            return None;
        }
        let end = self.asm.as_mut()?.explicit_put(a.target?, a.id)?;
        Some((end, end.saturating_add(self.seat_wait)))
    }

    pub(crate) fn current_put(&self, r: &crate::assembly::Ready) -> bool {
        self.asm.as_ref().is_some_and(|asm| asm.current_put(r))
    }

    pub(crate) fn stop_put(&mut self, id: Id, live: &Tree, now: Micros) {
        if let Some(activity) = self.asm.as_mut().and_then(|asm| asm.stop_put(id)) {
            self.seat_since.remove(&activity);
            self.retried.remove(&activity);
            self.stop_refused(&mut live.frozen(), now);
        }
    }

    /// #9477: act `id` has ended. A lift of it that waits for its commit is dropped, as when a member leaves: nothing
    /// of it is written, its map finds no such lift when it comes back ([`Engine::ready_current`]), and what the crew
    /// asked meanwhile runs.
    pub(crate) fn stop_lift(&mut self, id: Id) {
        let crew = self
            .carry_commits
            .iter()
            .find(|(_, (_, by))| by.is_some_and(|by| by.0 == id))
            .map(|(crew, _)| *crew);
        if let Some(crew) = crew {
            self.carry_commits.remove(&crew);
            self.unhold(crew);
        }
    }

    /// #9477: whether `id` is a set-down whose load is on its way down: it is answered when the load rests.
    pub(crate) fn coming_down(&self, id: Id) -> bool {
        self.answering.values().any(|i| *i == id)
    }

    /// #9568: whether the world has begun on set-down `id`: its landing is being judged off the clock (it may still be
    /// refused), or its load is on its way down. One that only waits for the crew's lift to end has not begun.
    pub(crate) fn set_down_begun(&self, id: Id) -> bool {
        self.coming_down(id)
            || self
                .held
                .iter()
                .any(|(crew, acts)| self.probe_out(*crew) && acts.iter().any(|a| a.id == id))
    }

    /// #9477: set-down `id` is answered before its load rests, held up on its way down too long after its deadline. From
    /// here the world brings the load down, as it does one whose landing was refused ([`Engine::landing_written`]):
    /// what is written of it later is the world's, never the act's. A landing still out is prepared again so.
    pub(crate) fn world_sets_down(&mut self, id: Id) {
        let Some(activity) = self
            .answering
            .iter()
            .find(|(_, i)| **i == id)
            .map(|(activity, _)| *activity)
        else {
            return;
        };
        self.answering.remove(&activity);
        if let Some((carry, _)) = self.carry_landings.remove(&activity) {
            self.retried.remove(&activity);
            self.probes.remove(&activity);
            self.fixed.remove(&carry.ground);
            self.carries.insert(activity, carry);
        }
        if let Some(h) = self
            .carries
            .get_mut(&activity)
            .and_then(|c| c.hoist.as_mut())
        {
            h.by = None;
        }
        self.unhold(activity);
    }

    /// The crews' set-downs whose load has come to rest since the last call (#5067), by intent: each answered now.
    pub fn answered(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.answered)
    }

    /// Asks act `a` again at the next tick: its put's search goes on (#9186, [`crate::assembly::SEARCHING`]).
    pub fn ask_again(&mut self, a: Act) {
        self.rerun.push(a);
    }

    /// Asks act `id`, whose deadline passed, no more: whether it was a put whose search goes on (#9186). The search is
    /// kept: the same put sent again goes on with it.
    pub fn put_late(&mut self, id: Id) -> bool {
        let asm = self.asm.as_ref();
        let late = |a: &Act| {
            a.id == id
                && a.verb == Verb::Put
                && a.target
                    .is_some_and(|t| asm.is_some_and(|m| m.searching(t)))
        };
        let before = self.rerun.len();
        self.rerun.retain(|a| !late(a));
        self.rerun.len() < before
    }

    /// The acts held while a carry's node was on a lift's or a set-down's track that has ended since the last call
    /// (#5067), in order: each to be run again and answered then.
    pub fn reruns(&mut self) -> Vec<Act> {
        // #10060: a load whose landing was just written is out of its crew's hands for the acts that waited for it.
        self.ends_over();
        // #7250: a leave waiting for bodies to clear where its load would rest is asked again each tick; one no longer
        // held (answered, or its crew gone) waits no more.
        let held = &mut self.held;
        let rerun = &mut self.rerun;
        let (riding, owed) = (&self.riding, &self.owed);
        self.leave_waits.retain(|intent, activity| {
            let Some(acts) = held.get_mut(activity) else {
                return false;
            };
            // A leave kept across a restart waits while the restart still sets its crew's load down.
            if riding.iter().any(|(r, _)| r == activity) || owed.contains(activity) {
                return true;
            }
            let Some(i) = acts.iter().position(|a| a.id == *intent) else {
                return false;
            };
            rerun.push(acts.remove(i));
            if acts.is_empty() {
                held.remove(activity);
            }
            true
        });
        std::mem::take(&mut self.rerun)
    }

    /// Holds act `a` until carry `activity`'s track ends (#5067).
    pub(super) fn hold(&mut self, activity: Id, a: &Act) {
        self.held.entry(activity).or_default().push(a.clone());
    }

    /// Carry `activity`'s track has ended, or the carry is gone: its held acts run again, and its set-down is answered.
    pub(super) fn unhold(&mut self, activity: Id) {
        if let Some(acts) = self.held.remove(&activity) {
            self.rerun.extend(acts);
        }
        self.answered.extend(self.answering.remove(&activity));
    }

    /// The lifts waiting for their ways, by intent.
    pub fn waiting_ids(&self) -> Vec<Id> {
        self.waiting.keys().copied().collect()
    }

    /// Lifts waiting for ways and ways back not yet read: what the engine keeps between ticks for them (0.135 R2).
    pub fn ways_kept(&self) -> (usize, usize) {
        (self.waiting.len(), self.found.len())
    }

    /// The way searches asked since the last call, in order, to be searched off the clock.
    pub fn ways_asked(&mut self) -> Vec<WayAsk> {
        std::mem::take(&mut self.asked)
    }

    /// A take-apart crew's way come back (#7793), or given up (`way` an error): kept for its next pass, dropped when it
    /// goes elsewhere by now. Whether `ask` was a crew's.
    pub fn lay_way_back(&mut self, ask: &WayAsk, way: Way) -> bool {
        let Some(back) = ask.back_to else {
            return false;
        };
        if let Some(l) = self.lay_ways.get_mut(&ask.intent)
            && l.to == (ask.to, back)
        {
            l.way = Some(way);
        }
        true
    }

    /// The way thread ended: a crew still waiting for its way goes straight.
    pub fn lay_ways_gone(&mut self) {
        for l in self.lay_ways.values_mut() {
            l.way.get_or_insert(Ok(None));
        }
    }

    /// #7793: asks, off the clock, for take-apart crew `crew`'s way with its part from its carriers' feet at `from` to
    /// `to` (each its front and its back), past the ground's fixed things, the parts seated on it and every body on it
    /// that is not of the crew, each where it stands now.
    pub(crate) fn ask_lay_way(
        &mut self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        from: (Vec3, Vec3),
        to: (Vec3, Vec3),
    ) -> R<()> {
        let carry = self
            .carries
            .get(&crew)
            .ok_or_else(|| refusal("part.not-held", show(crew)))?;
        let (load, ground) = (carry.load, carry.ground);
        let (fixed, _) =
            fixed_seated(tree, &self.loads, ground).map_err(|e| refusal("carry-geometry", e))?;
        let hands = self.activities.members(crew).unwrap_or(&[]);
        let floor = (from.0.y + from.1.y) / 2;
        let (mut quads, mut heights) = (Vec::new(), Vec::new());
        for m in c.bodies() {
            if hands.iter().any(|h| h.body == m.id) {
                continue;
            }
            let Ok(p) = stands_on(tree, c, ground, m.id) else {
                continue;
            };
            // As wide as a body is less what the search keeps a carrier's own clear by, so one a body stands close to
            // is not walled in.
            let r = lay_body_half(body_class(c, m.id));
            quads.push([
                [p.x - r, p.z - r],
                [p.x + r, p.z - r],
                [p.x + r, p.z + r],
                [p.x - r, p.z + r],
            ]);
            heights.push([p.y - floor, p.y - floor + sim::ground::BODY_HIGH * 1000]);
        }
        let xz = |v: Vec3| [v.x, v.z];
        let to = (xz(to.0), xz(to.1));
        self.asked.push(WayAsk {
            intent: crew,
            load,
            fixed: Arc::new(fixed.seen_from(floor).with(&quads, &heights)),
            front: xz(from.0),
            back: xz(from.1),
            to: to.0,
            back_to: Some(to.1),
        });
        let next = 0;
        self.lay_ways.insert(
            crew,
            LayWay {
                to,
                way: None,
                next,
            },
        );
        Ok(())
    }

    /// A way come back for `ask`: the lift waiting for it, to be run again, which reads the way; none when the lift
    /// no longer waits (its deadline passed), and the way is dropped.
    pub fn way_back(&mut self, ask: WayAsk, way: Way) -> Option<Act> {
        let act = self.waiting.remove(&ask.intent)?;
        self.found.insert(ask.intent, (ask, way));
        Some(act)
    }

    /// Lift `id`'s deadline passed while it waited for its way: it waits no longer, and whether it was waiting.
    pub fn way_late(&mut self, id: Id) -> bool {
        self.found.remove(&id);
        self.road.late(id);
        self.waiting.remove(&id).is_some()
    }

    /// The engine on the world's own clock `line`, whose beats a dance's moves start on (0.134 T3).
    pub fn with_beats(mut self, line: Timeline) -> Engine {
        self.line = line;
        self
    }

    /// Members turn to face their activity's middle (#423, [`sim::activity::Activities::turns`]): two who begin a
    /// conversation (or any activity with no places) face each other, a group faces its middle as it begins and as
    /// another joins it, and a member of one with places left where it stands faces the middle its places are round.
    pub(super) fn face_middles(&mut self, tree: &Tree, c: &mut Controller, now: Micros) {
        let points = |thing, slot| crate::edit_places::point_of(tree, &self.entries, thing, slot);
        for t in self.activities.turns() {
            face_middle(c, tree, &t.bodies, &t.members, t.middle, (&points, now));
        }
    }

    /// The roles' moves of the activities just started, aimed by each member at the other (0.134 T1). A refused one
    /// is left out, and the member plays its role without it.
    pub(super) fn begin_moves(&mut self, tree: &mut Tree, c: &mut Controller, now: Micros) {
        self.face_middles(tree, c, now);
        let bodies = self.activities.beginning();
        if bodies.is_empty() {
            return;
        }
        let feet = Feet::of(c, tree, &self.entries, bodies, now);
        for (body, r) in self.activities.begin_moves(
            tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            &self.library,
            &feet,
            &self.line,
            now,
        ) {
            eprintln!("worldd: {}'s move was not aimed: {r}", show(body));
        }
    }

    /// The engine seating parts by the joined-part rule `structure` (0.135 A2), when the world's kinds join any.
    /// The joined-part rule of the world's `entries` (B18) also guards the activities' own writes: a holder leaving a
    /// part that would then hang is refused `support.none`, as it is after a restart.
    pub fn with_structure(mut self, entries: &Arc<Json>) -> Engine {
        self.update_structure(entries, sim::structure::Structure::from_entries(entries));
        self
    }

    pub(crate) fn physical(&mut self, tree: &Tree, catalog: &Physical, previous: &[String]) {
        let kinds = replica::kinds::defined::kinds_in(tree);
        for rules in [&mut self.rules, &mut self.activities.rules] {
            for name in previous.iter().filter(|n| !kinds.contains_key(*n)) {
                rules.kinds.remove(name);
            }
            for (name, kind) in &kinds {
                if catalog.entries.get(plain(name)).is_some() {
                    rules
                        .kinds
                        .entry(name.clone())
                        .or_insert_with(|| kind.clone());
                }
            }
        }
        self.update_loads(&catalog.entries, Stated::for_tree(&catalog.entries, tree));
        self.update_structure(&catalog.entries, (*catalog.structure).clone());
    }

    fn update_structure(&mut self, entries: &Arc<Json>, structure: sim::structure::Structure) {
        self.activities.structure = structure.clone();
        // Withdrawing the last plan must not discard an existing loose take or
        // an outstanding lay. The refreshed structure no longer admits that plan.
        if self.asm.is_none() && !structure.has_parts() {
            return;
        }
        if let Some(asm) = self.asm.as_mut() {
            asm.refresh(&self.rules, structure);
        } else {
            self.asm = Some(crate::assembly::Assembly::new(
                self.header.clone(),
                self.rules.clone(),
                structure,
            ));
        }
        let asm = self.asm.as_mut().unwrap();
        asm.held_boxes = crate::assembly::held_box_kinds(entries);
        asm.closed = crate::assembly::closed_kinds(entries);
        asm.symmetric = crate::assembly::symmetric_kinds(entries);
        asm.slot_turns = crate::assembly::slot_turns(entries);
        self.joining = Some(Arc::clone(entries));
    }

    /// The activity kinds the engine writes: the start's and those defined since.
    pub fn activity_kinds(&self) -> Vec<ActivityKind> {
        self.kinds.clone()
    }

    /// #7309: the activities a creator defined after the start (`definitions`, from `tree`), taken as the start takes
    /// its entries' ([`crate::activity_kinds::admit`]): each a kind of the rules, its activities written as theirs.
    /// Returns those it did not have.
    pub fn add_activities(
        &mut self,
        tree: &Tree,
        definitions: &[(String, Json)],
        kinds: Vec<ActivityKind>,
        ground: &str,
    ) -> Vec<ActivityKind> {
        let new: Vec<ActivityKind> = kinds
            .into_iter()
            .filter(|k| !self.activities.has_kind(&k.name))
            .collect();
        if new.is_empty() {
            return new;
        }
        for rules in [&mut self.rules, &mut self.activities.rules] {
            crate::activity_kinds::admit(&mut rules.kinds, Some(tree), definitions, &new, ground);
        }
        for k in &new {
            self.activities.add_kind(k.clone());
            if !self.kinds.iter().any(|x| x.name == k.name) {
                self.kinds.push(k.clone());
            }
        }
        new
    }

    /// #7320: the activity kinds of definitions a creator undid, withdrawn at the commit that undid them: none is
    /// proposed, offered or joined again (`activity-kind-unknown`, as after a restart), and each live one is let go at
    /// the clock's next step ([`Engine::withdraw_members`]). A kind's revision still defined is not withdrawn.
    pub fn withdraw(&mut self, kinds: &[Name]) {
        for k in kinds {
            self.activities.withdraw_kind(k);
        }
    }

    /// Whether an activity of `kind` can be made: known, and not withdrawn (#7320).
    pub fn knows(&self, kind: &Name) -> bool {
        self.activities.has_kind(kind)
    }

    /// Whether a live activity or an open offer of a withdrawn kind is still to be let go
    /// ([`Engine::withdraw_members`]). One kept holding a part alone is not, until its crew changes.
    pub fn withdrawing(&self) -> bool {
        self.activities.offers_withdrawing()
            || self.activities.withdrawing().iter().any(|(a, ms)| {
                let n = self.activities.members(*a).map_or(0, <[_]>::len);
                !self.lowers_first(*a)
                    && (ms.is_empty()
                        || ms
                            .iter()
                            .any(|m| self.withdraw_kept.get(&(*a, m.soul)) != Some(&n)))
            })
    }

    /// Whether crew `activity`, whose claims were not all taken back at a restart (#7773), still has a load in its
    /// hands: its lowering ends before a member is taken out of it.
    fn lowers_first(&self, activity: Id) -> bool {
        self.activities.withdrawing_why(activity) == sim::activity::CLAIMS_NOT_RESTORED
            && (self.riding.iter().any(|(a, _)| *a == activity)
                || self.carries.contains_key(&activity)
                || self.carry_landings.contains_key(&activity)
                || self.raising.contains_key(&activity)
                || self.raise_parked(activity))
    }

    /// #7320: each live activity of a withdrawn kind ends. Each member leaves it as the world takes a Soul out of an
    /// activity ([`Engine::leave_for_world`], as its own leave would: a carry breaks off, a crew's hold is let go or
    /// its share kept), all on one copy of the tree, and is told at its body, `souls:activity-ended` why
    /// `souls:kind-withdrawn`; once none is left, what is left of it goes. A membership change only: the world never
    /// moves a body. One alone holding a part up keeps holding, named once (`souls:hold-kept`), and is asked again
    /// when its crew changes. A leave refused for a passing reason is asked again at the next step, and what was
    /// written before the refusal stays, as at [`Engine::gone`] (#7343): a carry broken off is broken off in the
    /// engine's maps and in the tree alike, so nothing is rolled back. Each open offer of a withdrawn kind ends first
    /// ([`Activities::end_withdrawn_offers`]). The entries are the world's, in [`Engine::out`]. #7773: a crew whose
    /// claims were not all taken back at a restart goes on: only the members without theirs are taken out, once its
    /// load is down ([`Engine::lowers_first`]), told `souls:claims-not-restored`.
    pub fn withdraw_members(&mut self, live: &Tree, c: &mut Controller, now: Micros) {
        let first = self.out.len();
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        self.activities.end_withdrawn_offers(&mut tree, now);
        for (activity, members) in self.activities.withdrawing() {
            // #7728: a load found riding it at the restart is set down at this tick's step first (0.135 C3); its
            // members are let go at the next.
            if self.riding.iter().any(|(a, _)| *a == activity)
                || self.owed.contains(&activity)
                || self.lowers_first(activity)
            {
                continue;
            }
            let why = self.activities.withdrawing_why(activity);
            let mut left = Vec::new();
            for m in &members {
                let n = self.activities.members(activity).map_or(0, <[_]>::len);
                if self.withdraw_kept.get(&(activity, m.soul)) == Some(&n) {
                    continue;
                }
                match self.leave_for_world(
                    &mut tree,
                    c,
                    activity,
                    m.soul,
                    WorldLeave::Withdrawn(why),
                    now,
                ) {
                    Left::Again => {}
                    _ if self
                        .activities
                        .everyone(activity)
                        .is_some_and(|ms| ms.iter().any(|x| x.soul == m.soul)) => {}
                    _ => {
                        self.withdraw_kept.remove(&(activity, m.soul));
                        left.push(m.body);
                    }
                }
            }
            self.activities.next = tree.next();
            self.activities
                .end_withdrawn(&mut tree, c, activity, &left, now);
            if self.activities.members(activity).is_none() {
                self.carries.remove(&activity);
                self.raising.remove(&activity);
                self.withdraw_kept.retain(|(a, _), _| *a != activity);
                if let Some(s) = self.asm.as_mut() {
                    s.ended(activity);
                }
            }
        }
        self.collect(None);
        for e in &mut self.out[first..] {
            if steps::own_leave_row(e) {
                continue;
            }
            e.envelope.cause = Cause::World;
            e.envelope.actor = Actor::World;
        }
    }

    /// The activities `live` holds after a restart (their nodes and membership links are in the log), so a member can
    /// still speak in one and leave it: each started one takes its members' role claims again through `c`.
    /// The things on a course are handed to `slots` with the courses the log left them (#3603).
    pub fn restore(&mut self, live: &Tree, c: &mut Controller, slots: &mut Slots) -> R<()> {
        let kinds = self.kinds.clone();
        let newer = self.activities.newer().clone();
        self.activities =
            Activities::restore(self.header.clone(), self.rules.clone(), kinds, live, c)?;
        self.activities.set_newer(newer);
        // #8935: the activities' rules are now a copy of the engine's, with the hands `held_in_hands` filled there.
        self.held_filled[1] = self.held_filled[0].clone();
        self.activities.set_apart(apart_roles(&self.entries));
        self.activities
            .set_worked(steps::worked_kinds(&self.entries));
        // #6370: an activity that could not take its claims again ends alone at the first tick (#7773: of a crew, only
        // the members without theirs are taken out, [`Engine::withdraw_members`]); a node that did not
        // read is left in the tree, its linked members let go from the first tick as from a withdrawn kind's (#7728,
        // [`Engine::withdraw_members`]). Each is named here.
        for (id, kind, why) in self.activities.take_unrestored() {
            eprintln!(
                "worldd: activity {} of {} not restored: {why}",
                show(id),
                plain(kind.as_str())
            );
            // #7773: a crew does not end by its members' own leaves, which would let go of the part it holds.
            if self.is_crew(live, id) {
                self.activities.reclaim(id, c);
            }
        }
        if let Some(e) = &self.joining {
            self.activities.structure = sim::structure::Structure::from_entries(e);
        }
        // #8844 review: the restored activities give to a seated taker as the built ones did.
        self.activities.slot_points = Some(self.slot_points());
        self.steered = crate::carrier::restore(live, slots)?;
        // 0.135 C3: a carry is not stored, so a load still riding its carry is set down at the first tick.
        for a in self.activities.ids() {
            let Some(h) = live.handle(a) else { continue };
            if steps::clear_after_restart(
                live.node(h)
                    .and_then(|n| n.fields().get(&sim::activity::F_MEMBER_WAIT)),
            ) {
                self.build_waits.insert(a, steps::BuildWait::CheckingRoom);
            }
            for &k in live.children(h).into_iter().flatten() {
                if let Some(n) = live.node(k)
                    && n.slot() == Some(sim::activity::carry::SLOT)
                {
                    self.riding.push((a, n.id()));
                }
            }
            // #5373: a goal kept on its crew's node is watched again; a load riding to it is set down at the first
            // tick, which ends the goal.
            // #8910: whether the crew has held anything since is read from its node: one that has, with nothing in its
            // slot now, set its load down, and its goal ends at the first tick, as it would have.
            if goal_of(live, a).is_some() {
                let riding = self.riding.iter().any(|(r, _)| *r == a);
                self.goals.insert(a, riding || held_since_goal(live, a));
            }
            // #5665: a load the world set down, said on its crew's node, is watched again.
            if set_down_of(live, a).is_some() {
                self.set_down.insert(a);
            }
        }
        // #10060: and it goes on with the ends it had. A raise's holds say who lifts and who foots: no ends.
        for (a, load) in self.riding.clone() {
            let carried = [
                grips::LIFT,
                grips::CARRY,
                grips::SET_IN,
                grips::RETURN,
                grips::SUPPORTED_RETURN,
            ];
            if holds_on(live, a).is_some_and(|h| carried.contains(&h.phase.as_str())) {
                self.keep_ends(live, a, load);
            }
        }
        self.restore_finishing(live);
        self.restore_member_leaves(live);
        Ok(())
    }
}
