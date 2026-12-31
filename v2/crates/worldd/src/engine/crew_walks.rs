//! A crew's walk with its load, and the bodies beside its way.

use super::*;

impl Engine {
    /// The follow `activity` is over (0.135 G2: its follower's order ended): its follower leaves it, as
    /// `activity:leave` does, caused by the intent that joined, and so the leader too. Its entries wait in
    /// [`Engine::out`].
    pub fn end_follow(&mut self, live: &Tree, c: &mut Controller, activity: Id, now: Micros) {
        let Some((_, _, follower, _, _)) = self
            .activities
            .following()
            .into_iter()
            .find(|f| f.0 == activity)
        else {
            return;
        };
        let Some(m) = self
            .activities
            .everyone(activity)
            .and_then(|ms| ms.iter().find(|m| m.body == follower).cloned())
        else {
            return;
        };
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        let ask = Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        };
        if let Err(r) = self.activities.leave(
            &mut tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            ask,
            follower,
            activity,
        ) {
            eprintln!("worldd: {}'s follow did not end: {r}", show(follower));
        }
        self.collect(None);
    }

    /// The crew whose load `body` carries (#5373, T3.2): from the lift (or the take) until the load rests, its landing
    /// being judged included (#9477: a carrier that walked off then left it up with nobody under it), and while its part
    /// is on a seating's track or waits for its commit.
    pub(super) fn loaded_crew(&self, body: Id) -> Option<Id> {
        let a = self.activities.holder(body)?;
        let loaded = self.carries.contains_key(&a)
            || self.riding.iter().any(|(r, _)| *r == a)
            || self.carry_landings.contains_key(&a)
            || self.taking.contains_key(&a)
            || self.asm.as_ref().is_some_and(|s| s.busy(a));
        loaded.then_some(a)
    }

    /// Tells the bodies which of them carry a load with their crew (#8641): their walks keep the engine's own pace
    /// ([`crate::bodies::Bodies::pace`]), which is what [`CREW_PACE`] and the room a carry asks for are reckoned for.
    /// Before every walk a tick starts. A world that goes at the engine's own paces is told nothing: there it makes no
    /// difference.
    pub(crate) fn tell_laden(&self, b: &mut crate::bodies::Bodies) {
        if !b.own_paces() {
            return;
        }
        let members = (self.activities.memberships()).flat_map(|(.., m)| m.iter().map(|m| m.body));
        b.laden = members.filter(|m| self.loaded_crew(*m).is_some()).collect();
    }

    /// #7773: what an intent of `body` (`verb` at `target`) is refused while it holds a part or a load with no claims,
    /// a restart having not given them back: nothing else would stop its walk or its hands, and the part would stand
    /// held by nobody. The crew's own verbs at it, a decline, any `activity:leave` and speech are taken, as
    /// [`Engine::bound`] takes them of a loaded carrier. The part's last holder cannot leave (B18), so the refusal names
    /// what it can do: be relieved by one who joins (the world lets it go then, [`Engine::withdraw_members`]), or lay the
    /// part down.
    fn bound_unclaimed(
        &self,
        live: &Tree,
        body: Id,
        verb: &str,
        target: Option<Id>,
    ) -> Option<Refusal> {
        let a = self.activities.unclaimed_in(body)?;
        let load = crate::assembly::in_slot(live, a, sim::activity::carry::SLOT);
        let held = load.or_else(|| self.opened_on(live, a))?;
        match Verb::of(verb) {
            Some(Verb::Leave | Verb::Decline) => return None,
            Some(v) if target == Some(a) && v.of_crew() => return None,
            _ => {}
        }
        let (who, crew, part) = (show(body), show(a), show(held));
        // `; next: ` keeps the step whole where an answer's words are cut (`replica::intents::answer_detail`).
        let next = if load.is_some() {
            format!("wait, the world sets it down and lets {who} go")
        } else {
            format!(
                "another Soul joins (activity:join {crew}) and {who} is let go, or part:unseat {crew} {part} lays it down \
                 where there is room"
            )
        };
        Some(refusal(
            "in-a-crew",
            format!(
                "{who} holds {part} with crew {crew}, its hold not whole since a restart; next: {next}"
            ),
        ))
    }

    /// Bound while loaded (#5373, T3.2, Gene 28 Nov): what an intent of `body` (`verb` at `target`, `params`) is
    /// refused, if it is. While `body` carries a load with its crew, a walk that does not name that crew (walk
    /// parameter [`CREW_WALK`]) and any act that is not the crew's own are refused `in-a-crew`, try `leave`: the
    /// crew's own verbs (`carry:*`, `part:*` at it), a decline and any `activity:leave` are taken, as speech is
    /// (answered before it reaches here). With the crew's goal (`F_GOAL`), a member who is not its opener may only walk
    /// it to within the load's length and [`GOAL_NEAR`] of the goal's slot. Only a lifted load is walked: while its
    /// part is taken up, set in or lowered, the crew waits. A Soul's own standing order (a follow, a queue) is an act
    /// of its own. Before the lift nothing is bound. The leave the refusal offers is the world's own: while a part is
    /// set in or turned it waits too (`crew.setting-in`, `raise.under-way`).
    pub fn bound(
        &self,
        live: &Tree,
        body: Id,
        verb: &str,
        target: Option<Id>,
        params: &BTreeMap<u64, Value>,
    ) -> Option<Refusal> {
        if let Some(r) = self.bound_unclaimed(live, body, verb, target) {
            return Some(r);
        }
        let named = params.get(&CREW_WALK).and_then(|v| read_id(v).ok());
        // #5665: the world set the crew's load down (a restart), so a walk that still names the crew carries nothing:
        // it is refused, never walked as its Soul's own, whenever it comes.
        let set_down = |a: Id| {
            self.set_down
                .contains(&a)
                .then(|| set_down_of(live, a))
                .flatten()
                .map(|(load, why)| format!("{} was set down by the world ({why})", show(load)))
        };
        let Some(a) = self.loaded_crew(body) else {
            let a = named.filter(|a| self.member(*a, body))?;
            if replica::move_check::form(verb) != Some("walk") {
                return None;
            }
            let said = set_down(a)?;
            return Some(refusal(
                "crew.load-set-down",
                format!(
                    "{said}, so a walk naming crew {} carries nothing and is not taken; try: activity:leave {} \
                     (then walk on your own), or lift it again with the crew",
                    show(a),
                    show(a)
                ),
            ));
        };
        let load = self
            .carries
            .get(&a)
            .map(|c| c.board)
            .or_else(|| crate::assembly::in_slot(live, a, sim::activity::carry::SLOT));
        let what = load.map_or_else(|| "its part".to_owned(), show);
        let bound = |why: String| {
            refusal(
                "in-a-crew",
                format!(
                    "{} carries {what} with crew {}: {why}; try: activity:leave {} (its load is set down where it is)",
                    show(body),
                    show(a),
                    show(a)
                ),
            )
        };
        match Verb::of(verb) {
            Some(Verb::Leave | Verb::Decline) => return None,
            Some(v) if target == Some(a) && v.of_crew() => return None,
            Some(_) => return Some(bound("only the crew's own steps are taken".into())),
            None => {}
        }
        if replica::move_check::form(verb) != Some("walk") {
            return Some(bound(format!("{verb} is not one of the crew's steps")));
        }
        let marked = match params.get(&CREW_WALK) {
            Some(v) => read_id(v).ok(),
            None => None,
        };
        if marked != Some(a) {
            return Some(bound(format!(
                "a walk with the crew names it (walk parameter {CREW_WALK}: `carry to {}`)",
                show(a)
            )));
        }
        if let Some(why) = self.restart_holds(a) {
            return Some(bound(why));
        }
        // #9719: with too few left to carry it on it would stay behind. Nobody joins a crew whose load is up, so what
        // is left to them is to let go: taken at once where no place near takes it, else as soon as that is known.
        if self.without_ground(a) && !self.carries_on(a) {
            return Some(refusal(
                "in-a-crew",
                format!(
                    "{} carries {what} with crew {}: no ground near is found to set it down on, and those left in the \
                     crew cannot carry it on, so this walk is not taken; try: activity:leave {} (you are free then, \
                     and it stays where it is held)",
                    show(body),
                    show(a),
                    show(a)
                ),
            ));
        }
        if self.carries.get(&a).is_none_or(Carry::lowering) {
            // #5665: a load the world is setting down is said so; a part on another track (an assembly's step) keeps
            // main's words.
            if self.carries.get(&a).is_some_and(Carry::lowering)
                && let Some(said) = set_down(a)
            {
                return Some(bound(format!(
                    "{said} and is on its way down, so this walk is not taken"
                )));
            }
            return Some(bound(
                "its part is on its way into or out of its carriers' hands: wait until it is held or down".into(),
            ));
        }
        // With a goal, one who is not the opener walks the crew only to it; the opener may go round anything.
        let opener = self.activities.joined(a).first().copied();
        if opener != Some(body)
            && let Some((bay, slot)) = goal_of(live, a)
        {
            let near = self.goal_near(live, a, bay, slot, target, params.get(&1));
            if near.is_none_or(|ok| !ok) {
                return Some(bound(format!(
                    "its goal is slot {slot} of {}: one who did not open the crew walks it only to within the \
                     load's length and {} m of that slot",
                    show(bay),
                    GOAL_NEAR / 1_000_000
                )));
            }
        }
        None
    }

    /// Walk intent `id` of `body`, taken (#5373): kept until it starts when it names the crew whose lifted load `body`
    /// carries ([`Engine::bound`] admitted it), to lead that crew ([`Engine::crew_walks`], [`Engine::walked`]).
    pub fn mark_walk(&mut self, id: Id, body: Id, params: &BTreeMap<u64, Value>) {
        let named = params.get(&CREW_WALK).and_then(|v| read_id(v).ok());
        if let Some(a) = self.loaded_crew(body).filter(|a| named == Some(*a)) {
            self.marked.insert(id, a);
        }
    }

    /// Whether `body` takes part in a live activity now (#7427): a member of one, or a holder in the holds one keeps on
    /// its node ([`holds_on`]), between moves too. A change to its build waits until it has left.
    pub fn takes_part(&self, live: &Tree, body: Id) -> bool {
        self.activities
            .memberships()
            .any(|(_, _, m)| m.iter().any(|m| m.body == body))
            || self
                .activities
                .ids()
                .into_iter()
                .any(|a| holds_on(live, a).is_some_and(|h| h.holds.iter().any(|h| h.body == body)))
    }

    /// Whether `body` is a member of `activity` now.
    pub(super) fn member(&self, activity: Id, body: Id) -> bool {
        self.activities
            .everyone(activity)
            .is_some_and(|m| m.iter().any(|m| m.body == body))
    }

    /// Whether walk parameter 1 `point` at `target` ends within the load's length and [`GOAL_NEAR`] of slot `slot` of
    /// `bay`, on crew `a`'s ground's plan; None when either cannot be placed there.
    fn goal_near(
        &self,
        live: &Tree,
        a: Id,
        bay: Id,
        slot: u64,
        target: Option<Id>,
        point: Option<&Value>,
    ) -> Option<bool> {
        let ground = self.carries.get(&a).map(|c| c.ground).or_else(|| {
            live.handle(a)
                .and_then(|h| live.node(h))
                .and_then(|n| n.parent())
        })?;
        let gh = live.handle(ground)?;
        let at = sim::ground::scene::slot_points(live, live.handle(bay)?, gh)
            .ok()?
            .into_iter()
            .find(|(n, _)| *n == slot)?
            .1;
        let p = param_point(&BTreeMap::from([(1, point?.clone())]), 1, "walk").ok()??;
        let x = sim::ground::scene::xform_to(live, live.handle(target?)?, gh).ok()?;
        let p = x.point(p).ok()?;
        let length = self.carries.get(&a).map_or(0, |c| 2 * c.load.half_length);
        let (dx, dz) = (i128::from(p.x - at.x), i128::from(p.z - at.z));
        Some(dx * dx + dz * dz <= i128::from(length + GOAL_NEAR).pow(2))
    }

    /// #7181: where crew walk `intent` of `body` (on `node`, to `goal`, µm) goes, when it leads a lifted load and the
    /// last metre ([`BEYOND_NEAR`]) of an end carrier's straight way to its place in the crew where the walk ends is not
    /// ground it may stand on (it passes a body's room round a post beside where the part goes, say). Both ends then go the same
    /// distance beyond their places, each on its own line from its hold, the least at which each one's straight way
    /// there is ground and it reaches its hold ([`crate::assembly::step_beyond`], as a set-in's carrier is stepped): the
    /// crew's node, between its ends, still goes where the walk takes it. Each end is judged with the crew where the walk
    /// ends: its node moved as `body`'s walk moves it, not turned. How far is kept for the walk ([`Led::out`]), so every
    /// carrier keeps its place from it; the walk's own goal, beyond its place, is returned. None leaves the walk as it
    /// was asked: one that turns its crew (its heading named, not asked here), leads no lifted load, or whose ends walk
    /// to their places where they may, or not within reach beyond them either. When `body` is a side carrier, its own
    /// goal is left as asked (None) while both ends still go beyond their places on its walk.
    #[allow(clippy::too_many_arguments)]
    pub fn crew_walk_goal(
        &mut self,
        live: &Tree,
        c: &Controller,
        slots: &Slots,
        town: &sim::walk::town::Town,
        intent: Id,
        body: Id,
        node: Id,
        goal: Vec3,
    ) -> Option<Vec3> {
        let a = *self.marked.get(&intent)?;
        // A walk that turns its crew (to a pose of its lift's way, say) is judged where it turns, not here.
        if self.turn_of(a, body, Some((node, goal)), None).is_some() {
            return None;
        }
        let carry = self
            .carries
            .get(&a)
            .filter(|k| k.ground == node && !k.lowering() && !k.lifting())?;
        let (at, turn) = carry.track.last().map(|(_, p, q)| (*p, *q))?;
        let members = self.activities.members(a)?;
        // #7315: each end's place where the walk ends is measured from the carry's own span about the walker's goal, as
        // its keepers' places are ([`crew_place`]), and the crew's node from those places as the carry holds it
        // ([`Carry::node_at`], off its carriers' middle after a take, #6152), never from where the walker and the ends
        // stand now: after a walk that took them beyond, they stand beyond already, and the next walk in would put the
        // node, and every place and hold judged from it, that much off.
        let (fe, be) = carry.ends().ok()??;
        let heading = [fe[0] - be[0], fe[1] - be[1]];
        if heading == [0, 0] {
            return None;
        }
        let leader = members.iter().position(|m| m.body == body)?;
        let lead = crew_place(carry, leader, body, 0)?;
        // Each member's place where the walk ends, its ends `out` beyond theirs.
        let place_at = |k: usize, e: &crate::assembly::Carrier, out: i64| -> Option<Vec3> {
            let own = crew_place(carry, k, e.body, out)?;
            let d = on_plan([own[0] - lead[0], own[1] - lead[1]], heading);
            Some(Vec3::new(goal.x + d[0], e.feet.y, goal.z + d[1]))
        };
        let place_of = |k: usize, e: &crate::assembly::Carrier| place_at(k, e, 0);
        let holds = holds_on(live, a)?;
        let carriers = self.reaches_of(live, c, slots, a, &holds);
        let ends = [members.first()?.body, members.get(1)?.body]
            .map(|e| carriers.iter().find(|x| x.body == e).copied());
        let [Some(front), Some(back)] = ends else {
            return None;
        };
        let to = {
            let n = carry
                .node_at(place_of(0, &front)?, place_of(1, &back)?)
                .ok()?
                .0;
            Vec3::new(n.x, at.y, n.z)
        };
        // Each end at its place where the walk ends, and the point `least` or more beyond it (within a step of
        // `least`) whose straight way from where it stands is ground and from which it reaches its hold.
        let beyond = |k: usize, e: &crate::assembly::Carrier, least: i64| -> Option<(i64, Vec3)> {
            let place = place_of(k, e)?;
            // Its straight way, as a set-in's carrier's is judged (a way bent round a body's room bends the node), over
            // its last [`BEYOND_NEAR`]: what it passes farther back is the walk's own way round.
            let ground = |p: Vec3| {
                let from = apart(e.feet, p);
                let near = if from > BEYOND_NEAR {
                    let t = |u: i64, v: i64| {
                        v + (i128::from(u - v) * i128::from(BEYOND_NEAR) / i128::from(from)) as i64
                    };
                    Vec3::new(t(e.feet.x, p.x), p.y, t(e.feet.z, p.z))
                } else {
                    e.feet
                };
                way_is_ground(c, town, node, e.body, near, p)
            };
            if least == 0 && ground(place) {
                return Some((0, place));
            }
            let moved = crate::assembly::Carrier { feet: place, ..*e };
            let far = |p: Vec3| apart(place, p) + STEP_EVEN >= least && ground(p);
            let p = crate::assembly::step_beyond(&moved, (to, turn), place, &far)?;
            Some((apart(place, p), p))
        };
        // #7576: how far beyond their places the ends stand as the walk begins: what the last walk took them out to, not
        // how far apart their feet stand now (a crew stretched by an end held up is not beyond its places).
        let from = self.led.get(&a).map_or(0, |l| l.out);
        let (mut f, mut k) = (beyond(0, &front, 0)?, beyond(1, &back, 0)?);
        if (f.0, k.0) == (0, 0) {
            if from == 0 {
                return None;
            }
            // Ends that start beyond come back in to their places only on a straight way that is ground: the keepers
            // ease each end from where it stands to its place at the goal by the share of the way walked, a straight
            // line behind a leader walking straight. Else each keeps the least offset, at most where it stands, whose
            // way is: beside what it passes, as far beyond as it already is, until a later walk from open ground.
            let clear = |out: i64| {
                [(0, &front), (1, &back)].into_iter().all(|(n, e)| {
                    place_at(n, e, out)
                        .is_some_and(|p| way_is_ground(c, town, node, e.body, e.feet, p))
                })
            };
            let out = least_clear(from, clear);
            self.outs.insert(intent, (from, out));
            if out == 0 {
                return None;
            }
            // The walker's own goal: its place, that far beyond, when it is an end.
            let (n, e) = if body == front.body {
                (0, &front)
            } else if body == back.body {
                (1, &back)
            } else {
                return None;
            };
            return place_at(n, e, out).map(|p| Vec3::new(p.x, goal.y, p.z));
        }
        // The farther of the two, for both: each is tried again from it until they agree.
        for _ in 0..4 {
            if (f.0 - k.0).abs() <= STEP_EVEN {
                self.outs.insert(intent, (from, f.0.max(k.0)));
                let own = if body == front.body { f.1 } else { k.1 };
                return (body == front.body || body == back.body)
                    .then_some(Vec3::new(own.x, goal.y, own.z));
            }
            let least = f.0.max(k.0);
            (f, k) = (beyond(0, &front, least)?, beyond(1, &back, least)?);
        }
        None
    }

    /// Of the walks starting now, `asks` (intent, body), those that name a crew already walking (#5373, T3.4): a crew
    /// walk is going when its leader still walks it (`moving`, a body's walk now), or an earlier walk of these leads
    /// it. Each is answered "already done" (`souls:already-done`, why `carry:walk`, written now, caused by its intent)
    /// and does not start: its walker keeps its place with the crew. The leader's own new walk replaces its last.
    pub fn crew_walks(
        &mut self,
        live: &Tree,
        asks: &[(Id, Id, Id)],
        moving: impl Fn(Id) -> Option<Id>,
        now: Micros,
    ) -> Vec<Id> {
        self.marked
            .retain(|_, a| self.activities.members(*a).is_some());
        // #7181: what a walk that never started kept for its ends goes with it.
        let marked = &self.marked;
        self.outs.retain(|id, _| marked.contains_key(id));
        let mut leading: BTreeMap<Id, Id> = self
            .led
            .iter()
            .filter(|(a, l)| moving(l.front) == Some(l.walk) && self.member(**a, l.front))
            .map(|(a, l)| (*a, l.front))
            .collect();
        let mut done = Vec::new();
        let mut tree = None;
        for &(id, body, soul) in asks {
            let Some(&a) = self.marked.get(&id) else {
                continue;
            };
            // One who left the crew since leads nothing.
            if !self.member(a, body) {
                self.marked.remove(&id);
                continue;
            }
            match leading.get(&a) {
                Some(l) if *l != body => {}
                _ => {
                    leading.insert(a, body);
                    continue;
                }
            }
            self.marked.remove(&id);
            let tr = tree.get_or_insert_with(|| live.frozen());
            let load = self.carries.get(&a).map_or(a, |c| c.board);
            self.activities.next = tr.next();
            let by = (now, Actor::Soul(soul), Cause::Intent(id));
            match self
                .activities
                .load_word(tr, a, load, "souls:already-done", "carry:walk", by)
            {
                Ok(()) => done.push(id),
                Err(r) => eprintln!("worldd: {}'s walk was not answered: {r}", show(body)),
            }
        }
        self.collect(None);
        done
    }

    /// `body`'s own agent has begun something that is no word ([`Activities::begins_itself`], #12188).
    pub fn begins_itself(&mut self, body: Id) {
        self.activities.begins_itself(body);
    }

    /// A move `body` started for `intent` (a walk, a sit) at `now` (0.134 T2): if `body` holds hands, or dances on the
    /// beat (T3), it leaves that activity as `activity:leave` does, and both hands come free. Its entries wait in [`Engine::out`].
    /// The walk of a hold's leader (0.135 R1: the first of the two to walk) leads instead: the other walks beside it.
    /// A sit or a lie (`walk` false) never leads: by either member, it lets go.
    /// `goal`, for a walk: the node it goes to and its point there; `heading`, the walk's parameter 3 (moving-group
    /// rule 3: a carry's heading at the goal, from its back toward its front).
    #[allow(clippy::too_many_arguments)]
    pub fn walked(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        body: Id,
        intent: Id,
        now: Micros,
        walk: bool,
        goal: Option<(Id, Vec3)>,
        heading: Option<[i64; 2]>,
    ) {
        // Carrying together (moving-group rule 3): a walk that names a lifted carry's crew (#5373, whoever sent it;
        // else its front's) leads the crew, turning it when the walk names the carry's heading at its goal or goes to
        // a pose of the way the lift found.
        let crew = self.marked.remove(&intent).filter(|a| {
            self.carries.get(a).is_some_and(|c| !c.lowering()) && self.member(*a, body)
        });
        if walk && let Some(a) = crew.or_else(|| self.front_of(body)) {
            // #7408: a carry kept as its landing was judged, or refused, goes on held with its crew's walk: nothing
            // rests where it would cut a Soul off, and the crew can always move on.
            // #9719: so does one no ground was found for: its crew carries it to some.
            if self.no_break_off(a) || self.without_ground(a) && self.carries_on(a) {
                self.kept.remove(&a);
                self.waiting_said.remove(&a);
                self.load_said.remove(&a);
            }
            let turn = self.turn_of(a, body, goal, heading);
            let from = self.off(&*c, live, a, Some(body)).map_or(0, |o| o.over);
            // One crew can walk under the same join more than once.
            // Nothing that stopped a previous walk applies to this one.
            self.held_by.remove(&a);
            self.held_over.remove(&a);
            self.led.insert(
                a,
                Led {
                    front: body,
                    walk: intent,
                    turn,
                    from,
                    // #5571: only a goal on the carry's own ground is a point on its plan.
                    goal: goal
                        .filter(|(n, _)| self.carries.get(&a).is_some_and(|c| c.ground == *n))
                        .map(|(_, g)| g),
                    out: self.outs.get(&intent).map_or(0, |o| o.1),
                    out_from: self.outs.remove(&intent).map_or(0, |o| o.0),
                },
            );
            return;
        }
        if walk && self.activities.lead(&self.moves, body) {
            return;
        }
        let Some(activity) = self.activities.walk_leaves(&self.moves, body) else {
            return;
        };
        let Some(soul) = self
            .activities
            .everyone(activity)
            .and_then(|m| m.iter().find(|m| m.body == body))
            .map(|m| m.soul)
        else {
            return;
        };
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        let ask = Ask {
            soul,
            intent,
            at: now,
        };
        if let Err(r) = self.activities.leave(
            &mut tree,
            c,
            &mut self.moves,
            &mut self.due,
            &mut self.mint,
            ask,
            body,
            activity,
        ) {
            eprintln!("worldd: {}'s walk did not let go: {r}", show(body));
        }
        self.collect(Some((intent, soul)));
    }

    /// The places still to take (0.135 G3, `sim::activity::places`), each activity's frame set from where its members
    /// stand in `c`, on their node (`sim::index::place_of`): `(activity, body, Soul, node, point, facing)`. `moving`
    /// are the bodies a skill runs on: every other body, carried by none, is at rest where it stands, as the spot
    /// tables have it, and a shape that closes up after a leave is laid clear of those that are not its members
    /// (#7111), where `town` says its members can stand and reach. A body whose only walk is a place walk of that
    /// activity (`place_walks`, by activity and body) has left it on its way: that walk ends where it stands this
    /// pass (`Bodies::take_places`), so it is at rest there too.
    pub fn pending_places(
        &mut self,
        c: &Controller,
        moving: &BTreeSet<Id>,
        place_walks: &BTreeSet<(Id, Id)>,
        town: &mut sim::walk::town::Town,
    ) -> Vec<(Id, Id, Id, Id, Vec3, replica::pose::Quat)> {
        let size = |b: Id| {
            c.build(b)
                .map_or(replica::kinds::sizes::Size::Standard, |x| x.size)
        };
        let (town, library) = (std::cell::RefCell::new(town), &self.library);
        self.activities.pending_places(
            |b| {
                c.body(b)
                    .map(|m| (sim::index::place_of(m).0, m.pose.position))
            },
            size,
            |activity, node| {
                c.bodies()
                    .filter(|m| {
                        (!moving.contains(&m.id) || place_walks.contains(&(activity, m.id)))
                            && !c.carried(m.id)
                            && sim::index::place_of(m).0 == node
                    })
                    .map(|m| (m.id, m.pose.position, size(m.id)))
                    .collect()
            },
            |body, node, p| {
                let Some(from) = c
                    .body(body)
                    .map(|m| (sim::index::place_of(m).0, m.pose.position))
                else {
                    return false;
                };
                town.borrow_mut()
                    .view_for(body)
                    .is_ok_and(|v| v.stand_reached(node, p, from).is_some())
            },
            // #11932: the frame's node is the one every member stands on.
            |body, _, p, middle| {
                c.body(body)
                    .is_some_and(|m| town.borrow().leads_from(m, p, middle))
            },
            |kind| step_of(library, kind),
        )
    }

    /// Members whose taking of their places has ended (0.135 G3, [`crate::bodies::Taken`]), by (activity, body):
    /// placed, or left off their places where they stand (#7044), which face their activity's middle as any member
    /// left where it stands does. An activity's moves begin once every member's taking has ended, at `now` on a copy
    /// of `live`. Its entries wait in [`Engine::out`].
    pub fn placed(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        taken: &crate::bodies::Taken,
        now: Micros,
    ) {
        for &(a, b) in &taken.off {
            self.activities.left_off(a, b);
        }
        // #11347: one with no place to go to (its partner sits, or it stands too far off) is left by
        // `pending_places` itself and is not in `taken`. Its activity's moves begin now all the same.
        let left = self.activities.any_left();
        // #423: one left where it stands turns to its activity's middle now.
        self.face_middles(live, c, now);
        if taken.placed.is_empty() && !left {
            return;
        }
        for &(a, b) in &taken.placed {
            self.activities.placed(a, b);
        }
        let mut tree = live.frozen();
        self.activities.next = tree.next();
        self.begin_moves(&mut tree, c, now);
        self.collect(None);
    }

    /// Every follow running (0.135 G2): its activity, the leader's body, the follower's body and Soul, and the width
    /// of a place beside the leader (R1, hand in hand).
    pub fn following(&self) -> Vec<(Id, Id, Id, Id, Option<i64>)> {
        self.activities.following()
    }

    /// The lifted carry whose front is `body`, if any: the first member of a carry being sampled.
    pub(super) fn front_of(&self, body: Id) -> Option<Id> {
        // A carry on its way down (#5067) leads nobody.
        let carried = self.carries.iter().filter(|(_, c)| !c.lowering());
        carried.map(|(a, _)| *a).find(|a| {
            self.activities
                .members(*a)
                .and_then(|m| m.first())
                .is_some_and(|m| m.body == body)
        })
    }

    /// Every member of a live crew on `live` (#5605): the spot tables keep no rest room from a place one of them holds.
    /// Two Souls walking hand in hand (0.135 R1) count as one: each keeps its place beside the other.
    pub fn crew_bodies(&self, live: &Tree) -> BTreeSet<Id> {
        let mut out: BTreeSet<Id> = self
            .activities
            .ids()
            .into_iter()
            .filter(|a| self.is_crew(live, *a))
            .filter_map(|a| self.activities.everyone(a))
            .flat_map(|m| m.iter().map(|m| m.body))
            .collect();
        for (_, leader, follower, _, beside) in self.following() {
            if beside.is_some() {
                out.extend([leader, follower]);
            }
        }
        out
    }

    /// The loose load a walk to `at` on `node` is to a place of (#5605): a part of a load's kind lying on `node` whose
    /// outline on the plan holds `at` once widened by where its carriers stand (its ends [`sim::activity::carry::REACH`]
    /// or [`sim::activity::carry::END_CLEAR`] beyond it, its sides [`sim::activity::carry::SIDE_REACH`] off it) and a
    /// walk's [`crate::assembly::PLACED`]; of several, the one whose middle is nearest. The spot tables keep no room
    /// between two places of one thing, as its def spaced them.
    pub fn place_of(&self, live: &Tree, node: Id, at: Vec3) -> Option<Id> {
        use sim::activity::carry::{END_CLEAR, REACH, SIDE_REACH};
        if self.loads.is_empty() {
            return None;
        }
        let placed = i128::from(crate::assembly::PLACED);
        let children = live.children(live.handle(node)?)?;
        children
            .iter()
            .filter_map(|&c| {
                let n = live.node(c)?;
                let load = self.loads.for_kind(n.kind().as_str())?;
                let p = n.place()?;
                let m = p.orientation.rotate(load.middle).ok()?;
                let d = [
                    i128::from(at.x - p.position.x - m.x),
                    i128::from(at.z - p.position.z - m.z),
                ];
                let far = d[0] * d[0] + d[1] * d[1];
                let near = match load.lies_along(p.orientation).ok()? {
                    Some(a) => {
                        let a = [i128::from(a[0]), i128::from(a[1])];
                        let l = (a[0] * a[0] + a[1] * a[1]).isqrt().max(1);
                        let along = (d[0] * a[0] + d[1] * a[1]).abs() / l;
                        let across = (d[1] * a[0] - d[0] * a[1]).abs() / l;
                        along <= i128::from(load.half_length + REACH.max(END_CLEAR)) + placed
                            && across <= i128::from(load.half_width + SIDE_REACH) + placed
                    }
                    None => far.isqrt() <= i128::from(load.half_length + REACH) + placed,
                };
                near.then(|| (far, n.id()))
            })
            .min()
            .map(|(_, id)| id)
    }

    /// Each load being carried, where its carry's last sample has it, as walkers keep apart from it (moving-group rule
    /// 3, [`sim::host::Carried`]): its outline as it is held, between its ends along the carry, at its carriers' feet,
    /// moving at its last two samples' pace; seen by every walker but its own carriers.
    pub fn carried_loads(&self, tree: &Tree, c: &Controller) -> Vec<sim::host::Carried> {
        let mut out = Vec::new();
        // #7353: a load lowered and waiting for its landing's commit rests where it is: walkers keep off it as off a
        // held one, so nobody walks through it before it is written (or while its landing waits).
        for (a, carry) in self.active_and_pending() {
            let Ok((plan, _)) = carry.load.as_held() else {
                continue;
            };
            // A restart can retain a supported load without its old movement history.
            // Give the route the same stationary obstacle as joint admission.
            let sample = carry.track.last().copied().or_else(|| {
                let (p, q) = carry
                    .staged
                    .map(|s| s.sample)
                    .or_else(|| carry.hoist.map(|h| h.at))
                    .or_else(|| self.kept.get(a)?.1.map(|(pose, _)| pose))?;
                Some((0, p, q))
            });
            let Some((t1, c1, q1)) = sample else {
                continue;
            };
            // A recovered load has no carrier span. Its node still gives the
            // direction of the held plan. Keep the ordinary moving samples intact.
            let (mid, d) = match carry.ends() {
                Ok(Some((f, b))) if f != b => (
                    [(f[0] + b[0]) / 2, (f[1] + b[1]) / 2],
                    [f[0] - b[0], f[1] - b[1]],
                ),
                _ => {
                    let (p, q) = carry.staged.map(|s| s.node).unwrap_or((c1, q1));
                    let Ok(v) = q.rotate(Vec3::new(1 << 20, 0, 0)) else {
                        continue;
                    };
                    ([p.x, p.z], [v.x, v.z])
                }
            };
            let l = (i128::from(d[0]).pow(2) + i128::from(d[1]).pow(2)).isqrt();
            if l == 0 {
                continue;
            }
            let h = |v: i64| {
                i64::try_from(i128::from(v) * i128::from(plan.half_length) / l).unwrap_or(0)
            };
            let ends = (
                [mid[0] + h(d[0]), mid[1] + h(d[1])],
                [mid[0] - h(d[0]), mid[1] - h(d[1])],
            );
            let velocity = match carry
                .track
                .len()
                .checked_sub(2)
                .and_then(|k| carry.track.get(k))
            {
                Some(&(t0, c0, _)) if t1 > t0 && !self.kept.contains_key(a) => {
                    let v = |a: i64, b: i64| {
                        i64::try_from(i128::from(b - a) * 1_000_000 / i128::from(t1 - t0))
                            .unwrap_or(0)
                    };
                    Vec3::new(v(c0.x, c1.x), 0, v(c0.z, c1.z))
                }
                _ => Vec3::ZERO,
            };
            let carriers: Vec<_> = self.walk_carriers(carry, c).collect();
            let outline = (|| {
                let (p, q) = carry
                    .staged
                    .map(|s| s.sample)
                    .or_else(|| carry.hoist.map(|h| h.at))
                    .unwrap_or((c1, q1));
                let (ring, mut band) = held_outline(tree, (*a, carry.board), &carry.load, (p, q))?;
                // Once the load is above its landing the approach sees the
                // remaining descent, even before the underside reaches it.
                if let Some(h) = carry.hoist.filter(|_| carry.lowering())
                    && (p.x, p.z) == (h.to.0.x, h.to.0.z)
                {
                    band[0] = band[0].min(h.floor);
                }
                Some((ring, band))
            })();
            let (ends, width) = match outline {
                Some((ring, _))
                    if velocity == Vec3::ZERO
                        && still_askew(
                            tree,
                            carry,
                            (c1, q1),
                            self.kept.get(a).and_then(|k| k.1),
                        )
                        // walk_carriers omits missing bodies. Do not infer
                        // a stationary crew from an incomplete record.
                        && carriers.len() == 2 + carry.sides.len()
                        && carriers.len() as u64 >= carry.load.crew
                        && self.activities.members(*a).is_some_and(|members| members.len()==carriers.len())
                        && carriers
                            .iter()
                            .all(|&id| c.body(id).is_some_and(|b| b.linear == Vec3::ZERO)) =>
                {
                    material_ends(ring)
                }
                _ => (ends, plan.half_width),
            };
            let mut visible = sim::host::Carried::new(
                carry.board,
                carry.ground,
                ends,
                width,
                c1.y - carry.load.carried,
                velocity,
                carriers,
            );
            visible.outline = outline;
            out.push(visible);
        }
        // #8776: a part being set in, or on its way back from it, is still in its crew's hands, at the pose the step's
        // own check keeps occupied ([`CarryJoint`]). A put that a body in the way turns back is asked again and again:
        // were the part left out while each try lasts, a walker going round the crew would head back at it on every
        // try. It is told as standing: a set-in goes slowly, and the way round is found anew each tick. Its points are
        // its own outline's: a part held across its carriers' line has bounds that reach over a body beside it.
        // A part whose way back is stopped is left out: the body it waits for stands nearer than a walker keeps from
        // a load, and has to be free to walk off. The step's check still keeps every walker outside its crew out of it.
        for (key, s) in self.asm.iter().flat_map(|asm| asm.fitting()) {
            let Some((load, ..)) = self.set_held.get(&key).filter(|_| !s.stopped()) else {
                continue;
            };
            let Some(outline) = held_outline(tree, (key, s.part), load, s.checked.1) else {
                continue;
            };
            let (ends, width) = material_ends(outline.0);
            let mut visible = sim::host::Carried::new(
                s.part,
                s.ground,
                ends,
                width,
                s.checked.1.0.y - load.carried,
                Vec3::ZERO,
                s.workers()
                    .into_iter()
                    .filter(|&id| c.body(id).is_some())
                    .collect(),
            );
            visible.outline = Some(outline);
            out.push(visible);
        }
        out
    }

    // A required side can remain recorded on a kept or lowering load
    // after leaving the activity. Only its current holders get right of way.
    pub(super) fn walk_carriers<'a>(
        &'a self,
        carry: &'a Carry,
        c: &'a Controller,
    ) -> impl Iterator<Item = Id> + Clone + 'a {
        self.activities
            .members(carry.activity)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(move |(i, m)| *i < 2 || carry.sides.iter().any(|s| s.0 == m.body))
            .map(|(_, m)| m.body)
            .filter(move |&id| c.body(id).is_some())
    }

    /// Where carry `a`'s front walk to `goal` turns its crew (moving-group rule 3): the goal on its ground's plan and
    /// the carry's heading there, `heading` when the walk names one (not zero), else the heading of a pose of the
    /// carry's way (0.135 R2) whose leader's own end (`lead`'s: the front's point for the front, the back's for the
    /// back, #5791) is within [`WAY_POSE_NEAR`] of the goal: of several, the one turned least from the carry's heading
    /// now (the next pose of a way differs by one move). A named heading more than a quarter turn from the carry's now
    /// is a quarter turn, on its side: a crew turns at most that much in one walk. None for a walk to another node, or
    /// one that names no heading and goes to no pose of a way (a side's walk goes to none): the crew moves without
    /// turning.
    fn turn_of(
        &self,
        a: Id,
        lead: Id,
        goal: Option<(Id, Vec3)>,
        heading: Option<[i64; 2]>,
    ) -> Option<([i64; 2], [i64; 2])> {
        let carry = self.carries.get(&a)?;
        let (node, p) = goal?;
        if node != carry.ground {
            return None;
        }
        let at = [p.x, p.z];
        let now = carry
            .ends()
            .ok()
            .flatten()
            .map(|(f, b)| [i128::from(f[0] - b[0]), i128::from(f[1] - b[1])])?;
        if let Some(h) = heading.filter(|h| {
            *h != [0, 0]
                && h.iter()
                    .all(|c| c.unsigned_abs() <= HEADING_MOST.unsigned_abs())
        }) {
            // At most a quarter turn a walk: a heading farther round is turned square across the load, on its side.
            let (x, z) = (i128::from(h[0]), i128::from(h[1]));
            if x * now[0] + z * now[1] < 0 {
                let side = if now[0] * z - now[1] * x >= 0 { 1 } else { -1 };
                let c = |v: i128| i64::try_from(v).unwrap_or(0);
                return Some((at, [c(-now[1] * side), c(now[0] * side)]));
            }
            return Some((at, h));
        }
        // #5791: a back's walk to its own point of a pose is matched there, never by another pose's front point.
        let back = match self
            .activities
            .members(a)
            .and_then(|m| m.iter().position(|m| m.body == lead))
        {
            Some(0) => false,
            Some(1) => true,
            _ => return None,
        };
        let unit = |v: [i128; 2]| (v[0] * v[0] + v[1] * v[1]).isqrt().max(1);
        carry
            .way
            .iter()
            .filter(|(f, b)| {
                let end = if back { b } else { f };
                f != b
                    && (i128::from(end[0] - at[0]).pow(2) + i128::from(end[1] - at[1]).pow(2))
                        <= i128::from(WAY_POSE_NEAR).pow(2)
            })
            .map(|(f, b)| [f[0] - b[0], f[1] - b[1]])
            .max_by_key(|h| {
                let v = [i128::from(h[0]), i128::from(h[1])];
                (v[0] * now[0] + v[1] * now[1]) * 1_000_000 / (unit(v) * unit(now))
            })
            .map(|h| (at, h))
    }

    /// Carrying together (`v2/docs/moving-group.md` rule 3): every carrier of a lifted carry whose front has walked,
    /// but the front, that keeps a place from it ([`Keeps`]): the back `span` behind the front, each side at its place
    /// from the carry's middle at the lift or take ([`Carry::sides`]); a member with no place is left out.
    pub fn carry_follows(&self) -> Vec<Keeps> {
        let mut out = Vec::new();
        for (a, led) in &self.led {
            let Some(carry) = self.carries.get(a).filter(|c| !c.lowering()) else {
                continue;
            };
            let Ok(Some((f, b))) = carry.ends() else {
                continue;
            };
            let heading = [f[0] - b[0], f[1] - b[1]];
            if heading == [0, 0] {
                continue;
            }
            // Each place from the carry's middle (#5373: kept from its leader, whoever it is): the front half its span
            // ahead, the back half behind, each side where it stood at the lift or take.
            let members = self.activities.members(*a).unwrap_or(&[]);
            // #7181: both ends stand `out` beyond their places, by the walk's end ([`Led::out`]).
            let from_middle = |k: usize, body: Id, out: i64| crew_place(carry, k, body, out);
            let lead = |out: i64| {
                members
                    .iter()
                    .enumerate()
                    .find(|(_, m)| m.body == led.front)
                    .and_then(|(k, m)| from_middle(k, m.body, out))
            };
            // #7576: each place eases from where the ends stood as the walk began ([`Led::out_from`]).
            let (Some(lead), Some(lead0)) = (lead(led.out), lead(led.out_from)) else {
                continue;
            };
            for (k, m) in members.iter().enumerate() {
                if m.body == led.front {
                    continue;
                }
                let (Some(at), Some(at0)) = (
                    from_middle(k, m.body, led.out),
                    from_middle(k, m.body, led.out_from),
                ) else {
                    continue;
                };
                let place = [at[0] - lead[0], at[1] - lead[1]];
                let start = [at0[0] - lead0[0], at0[1] - lead0[1]];
                out.push(Keeps {
                    activity: *a,
                    front: led.front,
                    walker: m.body,
                    soul: m.soul,
                    place,
                    start,
                    heading,
                    led: *led,
                });
            }
        }
        out
    }

    /// The carrier of carry `activity` furthest off its place as `c` has its carriers stand, `lead` leading (#5441).
    pub(super) fn off(
        &self,
        c: &Controller,
        tree: &Tree,
        activity: Id,
        lead: Option<Id>,
    ) -> Option<Off> {
        let carry = self.carries.get(&activity)?;
        let m = self.activities.members(activity)?;
        let (fb, kb) = (m.first()?.body, m.get(1)?.body);
        // #9122: each read in the carry's own frame.
        let on = |b: Id| stands_on(tree, c, carry.ground, b).ok();
        let (f, k) = (on(fb)?, on(kb)?);
        let at = |b: &Id| Some((*b, on(*b)?));
        let sides = carry.sides.iter().filter_map(|(b, _)| at(b)).collect();
        Some(off_place(
            (
                span_now(carry, self.led.get(&activity), apart(f, k)),
                &carry.sides,
            ),
            [(fb, f), (kb, k)],
            &sides,
            lead,
        ))
    }

    /// A carrier of led carry `activity` about to walk into a part seated on its ground (#5571, [`Seated`]): its body,
    /// a circle of its size class's radius about its feet (#7584), moved on by its velocity for [`SEATED_AHEAD`] (from
    /// rest while its leader's walk is going, `walking`: at [`CREW_PACE`] toward its own place at the walk's goal), no
    /// further than it has left to that place, would meet a seated part's box within a body's height that it does not
    /// meet now, or come nearer one it already meets (so a carrier that starts beside or on one may walk off or along
    /// it, never further into it). The walk is stopped while the body is still clear: its carrier, the part and the
    /// thing that holds it.
    fn walking_into_seated(
        &self,
        c: &Controller,
        activity: Id,
        led: &Led,
        carry: &Carry,
        walking: bool,
    ) -> Option<(Id, Id, Id)> {
        let (_, _, _, seated) = self.fixed.get(&carry.ground)?;
        if seated.parts.is_empty() {
            return None;
        }
        let members = self.activities.members(activity)?;
        // Each carrier's place at the walk's goal: the front's and the back's ends there; any other, the leader's goal.
        let ends = carry.ends().ok().flatten();
        let goal = members
            .first()
            .zip(ends)
            .and_then(|(m, now)| goal_ends(carry, led, m.body, now));
        let place = |k: usize| -> Option<[i64; 2]> {
            match (k, goal) {
                (0, Some((g, _))) => Some(g.0),
                (1, Some((g, _))) => Some(g.1),
                _ => led.goal.map(|g| [g.x, g.z]),
            }
        };
        for (k, m) in members.iter().enumerate() {
            let body = c.body(m.body)?;
            let r = class_radius(c, m.body) * 1000;
            let p = [body.pose.position.x, body.pose.position.z];
            let to = place(k);
            let left = to.map_or(i64::MAX, |t| plan_len([t[0] - p[0], t[1] - p[1]]));
            let v = body.linear;
            let mut ahead = [
                i128::from(v.x) * i128::from(SEATED_AHEAD) / 1_000_000,
                i128::from(v.z) * i128::from(SEATED_AHEAD) / 1_000_000,
            ];
            if ahead == [0, 0]
                && walking
                && let Some(t) = to
            {
                // From rest: its first step, toward its place there.
                let d = [t[0] - p[0], t[1] - p[1]];
                let n = i128::from(plan_len(d).max(1));
                let pace = i128::from(CREW_PACE) * i128::from(SEATED_AHEAD) / 1_000_000;
                ahead = [i128::from(d[0]) * pace / n, i128::from(d[1]) * pace / n];
            }
            let far = (ahead[0] * ahead[0] + ahead[1] * ahead[1]).isqrt();
            if far > i128::from(left) {
                ahead = [
                    ahead[0] * i128::from(left) / far,
                    ahead[1] * i128::from(left) / far,
                ];
            }
            if ahead == [0, 0] {
                continue;
            }
            let q = [p[0] + ahead[0] as i64, p[1] + ahead[1] as i64];
            if let Some((part, holder)) = seated.met(p, q, r) {
                return Some((m.body, part, holder));
            }
        }
        None
    }

    /// Every body on `on`'s ground, or beside its level on another node (#9122, [`beside_in`]), but crew `activity`'s
    /// carriers, as it may be named ([`shown_as`]), and where it stands on that ground's plan, µm (#8998).
    pub(super) fn others_on(
        &self,
        c: &Controller,
        tree: &Tree,
        on: (Id, i64),
        activity: Id,
        now: Micros,
    ) -> Vec<(Id, [i64; 2])> {
        let crew = self.activities.members(activity).unwrap_or(&[]);
        let closed = Some(&self.closed);
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (&Onto::with_places(on.0, places), on.1);
        c.ids()
            .filter(|id| !crew.iter().any(|m| m.body == *id))
            .filter_map(|id| Some((shown_as(tree, closed, id), beside_in(tree, c, on, id)?)))
            .collect()
    }

    /// #9011: where the bodies on `on`'s ground or beside its level (#9122) other than crew `activity`'s stand, those
    /// kept from `viewer`'s Soul left out ([`crate::closed::Closed::sight`], as [`crate::acts::tells_stand`] leaves out
    /// a place in one): the points aside steer by what the crew may see.
    fn seen_others(
        &self,
        c: &Controller,
        tree: &Tree,
        on: (Id, i64),
        activity: Id,
        (viewer, now): (Id, Micros),
    ) -> Vec<[i64; 2]> {
        let crew = self.activities.members(activity).unwrap_or(&[]);
        let closed = crate::closed::Closed::of(self.entries.obj().unwrap_or(&[]));
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let on = (&Onto::with_places(on.0, places), on.1);
        c.ids()
            .filter(|id| !crew.iter().any(|m| m.body == *id))
            .filter(|id| !closed.hidden_from(tree, *id, viewer))
            .filter_map(|id| beside_in(tree, c, on, id))
            .collect()
    }

    /// The led carries held up (#5441): its leader's walk going (`moving`, a body's move now), a carrier more than
    /// [`HELD_UP`] off its place and [`HELD_SLACK`] further off than as that walk began (it presses on something, or has
    /// fallen behind), or (#5571) a carrier about to walk into a part seated on its ground ([`Engine::walking_into_seated`]).
    /// Each: the carry, its leader's walk, and the words of the walk's refusal (`souls:crew-held-up`). Nothing is set
    /// down: the crew keeps holding its load, its carriers free to walk it another way or leave.
    pub fn held_up(
        &mut self,
        c: &Controller,
        tree: &Tree,
        now: Micros,
        moving: impl Fn(Id) -> Option<Id>,
    ) -> Vec<(Id, Id, String)> {
        let mut out = Vec::new();
        let carries = &self.carries;
        self.aside_told.retain(|a, _| carries.contains_key(a));
        let mut told_now = Vec::new();
        let mut held_by = Vec::new();
        for (a, led) in &self.led {
            let Some(carry) = self
                .carries
                .get(a)
                .filter(|c| !c.lowering() && !c.lifting())
            else {
                continue;
            };
            let walking = moving(led.front) == Some(led.walk);
            // #8784: held where a member would step onto another floor: its walk stops, told why and where to go.
            let crossing = self.crossing.get(a).copied().filter(|_| walking);
            if crossing.is_none() && self.crossing.contains_key(a) {
                continue;
            }
            // #5571: a carrier about to walk into a seated part stops the walk (and the crew's orders, a turn finishing
            // after it included) before it does.
            let into = match crossing {
                Some(_) => None,
                None => self.walking_into_seated(c, *a, led, carry, walking),
            };
            let off = match (crossing, into) {
                (Some(_), _) | (_, Some(_)) => None,
                (None, None) if !walking => continue,
                (None, None) => match self.off(c, tree, *a, Some(led.front)) {
                    Some(o) if o.over > HELD_UP.max(led.from + HELD_SLACK) => Some(o),
                    _ => continue,
                },
            };
            let (Ok(l), Ok(Some((f, b)))) =
                (stands_on(tree, c, carry.ground, led.front), carry.ends())
            else {
                continue;
            };
            // #8998: the bodies round it, read only once a carrier is held up, one pass over the controller's.
            let on = (carry.ground, level_of(carry, None));
            let others = self.others_on(c, tree, on, *a, now);
            let stood = self.seen_others(c, tree, on, *a, (led.front, now));
            let told = self.aside_told.get(a).cloned().unwrap_or_default();
            // A metre square to the load either side of where its leader stands; #5533: only those (or one further
            // aside or back) whose way keeps the load clear of every box, when its ground's geometry is read.
            let (dx, dz) = (f[0] - b[0], f[1] - b[1]);
            // #8998: where its ground's geometry is not read, the same search with no boxes, so a point told is never
            // through a body; none clear, none told.
            let unread = Fixed::new(Vec::new());
            let walls_read = self.fixed.contains_key(&carry.ground);
            let aside = Some(
                self.fixed
                    .get(&carry.ground)
                    .map_or(&unread, |(_, _, g, _)| g),
            )
            .map(|g| {
                let bodies = crew_at(&self.activities, tree, c, carry.ground, *a);
                // #5571: points that leave the way on to the walk's goal clear; #8784: none for a goal on another
                // floor, said in that floor's frame.
                let to = crossing
                    .is_none()
                    .then_some(())
                    .and_then(|()| self.activities.members(*a))
                    .and_then(|m| m.first())
                    .and_then(|m| goal_ends(carry, led, m.body, (f, b)))
                    .and_then(|g| held_goal(carry, g));
                let but = carry.began_in.clone().unwrap_or_default();
                clear_aside(
                    g,
                    (&carry.load, &but),
                    (f, b),
                    [dx, dz],
                    (l, &bodies, &stood),
                    to,
                    (&told.0, &told.1),
                )
            })
            .unwrap_or_default();
            let said = match (crossing, into, off) {
                (Some((who, from, to)), _, _) => format!(
                    "{} would step from {} onto {}, another floor; a crew carries on the floor it stands on",
                    show(who),
                    show(from),
                    show(to)
                ),
                (None, Some((who, part, holder)), _) => {
                    held_by.push((*a, HeldBy::Seated(part, holder)));
                    format!(
                        "{} would walk into {}, seated in {}",
                        show(who),
                        show(part),
                        show(holder)
                    )
                }
                (None, None, Some(o)) => {
                    let way = in_the_way(tree, carry.ground, *a, o.at, o.place, &others);
                    // #9201: a body that is not of the crew may go by; a part, the ground or nothing does not.
                    if let Some(id) = way.filter(|id| c.body(*id).is_some()) {
                        let since = match self.held_by.get(a) {
                            Some(HeldBy::Body(who, since)) if *who == id => *since,
                            _ => None,
                        };
                        held_by.push((*a, HeldBy::Body(id, since)));
                    }
                    off_words(&o, way)
                }
                (None, None, None) => continue,
            };
            told_now.push((*a, [l.x, l.z], aside.clone()));
            let words = match (crossing, aside.is_empty()) {
                // #8784: no way on through the door: carried aside on its own floor, or set down there.
                (Some(_), false) => format!(
                    "{said}; still held; next: carry set-down {}, or carry to {} {}",
                    show(*a),
                    show(*a),
                    points(&aside)
                ),
                (_, false) => format!(
                    "{said}; still held; next: carry to {} {}{}, then on",
                    show(*a),
                    points(&aside),
                    if walls_read {
                        ""
                    } else {
                        " (clear of bodies; walls here not read)"
                    }
                ),
                (_, true) => format!(
                    "{said}; still held; no point to carry it to is clear; next: carry set-down {}",
                    show(*a)
                ),
            };
            out.push((*a, led.walk, bounded(words)));
        }
        for (a, held, aside) in told_now {
            let (h, t) = self.aside_told.entry(a).or_default();
            h.push(held);
            t.extend(aside);
        }
        for (a, _, _) in &out {
            self.held_by.remove(a);
        }
        self.held_by.extend(held_by);
        self.held_by.retain(|a, _| carries.contains_key(a));
        out
    }
}
