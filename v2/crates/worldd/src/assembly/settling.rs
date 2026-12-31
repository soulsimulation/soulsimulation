//! A part on its way in: its steps, its end, and what is kept of it.

use super::*;

impl Assembly {
    /// One tick `now` of every crew's set-in track and way back (#5067 item 3): one motion sample of each crew's node
    /// where its track has it, written on `tree`, by the put's intent and Soul. A track's last sample is written at its
    /// end ([`Assembly::due`], [`Assembly::returned`]).
    pub fn step(&mut self, tree: &mut Tree, now: Micros) -> Vec<((Id, Id), Vec<Effect>)> {
        self.keep_returns(now);
        #[allow(clippy::type_complexity)]
        let on: Vec<(Id, (Id, Id), Id, (Vec3, Quat))> = self
            .tracks(now)
            .into_iter()
            .filter(|t| now < t.until)
            .filter_map(|t| {
                let s = self
                    .setting
                    .get(&t.activity)
                    .or_else(|| self.returning.get(&t.activity).map(|r| &r.0))?;
                Some((t.activity, s.by, s.ground, t.node))
            })
            .collect();
        let mut out = Vec::new();
        for (activity, by, ground, node) in on {
            match self.hand_off(
                tree,
                now,
                activity,
                ground,
                (Owner::Mover, Owner::Mover),
                node,
                Vec3::ZERO,
            ) {
                Ok(e) => out.push((by, e)),
                Err(r) => eprintln!("worldd: a set-in's sample was not written: {r}"),
            }
        }
        out
    }

    /// Claim only the track this request actually started. An already-satisfied put owns no track.
    pub(crate) fn explicit_put(&mut self, activity: Id, intent: Id) -> Option<Micros> {
        let s = self
            .setting
            .get_mut(&activity)
            .filter(|s| s.by.0 == intent)?;
        s.explicit = true;
        Some(s.due)
    }

    pub(crate) fn current_put(&self, r: &Ready) -> bool {
        self.committing
            .get(&r.activity)
            .is_some_and(|s| s.explicit && Some(s.by) == r.by)
    }

    /// A stopped request keeps the part held, just as a refusal at the end of the track does.
    pub(crate) fn stop_put(&mut self, intent: Id) -> Option<Id> {
        for active in [&mut self.setting, &mut self.committing] {
            if let Some((&activity, _)) =
                active.iter().find(|(_, s)| s.explicit && s.by.0 == intent)
            {
                let s = active.remove(&activity)?;
                self.stopped.push((activity, s));
                return Some(activity);
            }
        }
        None
    }

    /// When crew `activity`'s set-in track began and ended, while its seating waits for its commit (#5067).
    pub fn set_in_times(&self, activity: Id) -> Option<(Id, Micros, Micros)> {
        self.committing
            .get(&activity)
            .map(|s| (s.part, s.t0, s.due))
    }

    /// Stops crew `activity`'s set-in by `why` (#5067 item 3: a carrier out of reach of its grip): refused to the put's
    /// intent and stopped as a seating refused at its track's end is ([`Assembly::stop`]).
    pub fn refuse_set_in(&mut self, activity: Id, why: impl Into<Stated>) {
        if let Some(s) = self.setting.remove(&activity) {
            let why = Self::state(&mut self.stated, activity, why.into());
            self.refused.push((s.by.0, s.by.1, why));
            self.stopped.push((activity, s));
        }
    }

    /// Where crew `activity`'s part is being set in, while it is on its set-in track or waits for its commit (#5373):
    /// the node and the slot its put named.
    pub fn setting_to(&self, activity: Id) -> Option<(Id, Option<u64>)> {
        let s = self
            .setting
            .get(&activity)
            .or_else(|| self.committing.get(&activity))?;
        Some((s.target.to.node, s.target.to.slot))
    }

    /// Whether a crew is setting a part in.
    pub fn setting_in(&self) -> bool {
        !self.setting.is_empty() || !self.returning.is_empty()
    }

    /// An interrupted fit can wait indefinitely for a safe path back.
    pub(crate) fn returning(&self, activity: Id) -> bool {
        self.returning.contains_key(&activity)
    }

    /// Whether crew `activity`'s part is on its way in or back, or its seating waits for its commit: then the crew is
    /// not left and does not put again.
    pub fn busy(&self, activity: Id) -> bool {
        self.setting.contains_key(&activity)
            || self.committing.contains_key(&activity)
            || self.returning.contains_key(&activity)
    }

    /// The seatings whose track has ended by `now`, written on `tree`: each waits in [`Assembly::ready`], or is refused
    /// into [`Assembly::refused`], the part left in its crew's slot. A body where the part goes is judged by its
    /// `room` (its size class's: #7566; to its own head: #8145), as the put judged it.
    pub fn due(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &mut Minter,
        now: Micros,
        room: &dyn Fn(Id) -> Room,
    ) {
        let ended: Vec<Id> = self
            .setting
            .iter()
            .filter(|(_, s)| s.due <= now)
            .map(|(a, _)| *a)
            .collect();
        for activity in ended {
            let Some(s) = self.setting.remove(&activity) else {
                continue;
            };
            // The node's last sample at its track's end, the part exactly where it is seated, whatever its seating's
            // fate: no track runs on past it.
            match self.hand_off(
                tree,
                s.due,
                activity,
                s.ground,
                (Owner::Mover, Owner::Mover),
                s.end,
                Vec3::ZERO,
            ) {
                Ok(effects) => self.moved.push((s.by, effects)),
                Err(r) => eprintln!("worldd: a set-in track was not ended: {r}"),
            }
            // Checked again as the world is now: another crew may have filled the slot, or a Soul stepped in.
            let done = self.aim(tree, activity, s.ground).and_then(|()| {
                self.seating
                    .check_by(
                        tree,
                        acts,
                        &mut mint.clone(),
                        activity,
                        s.part,
                        &s.target,
                        (s.feet, s.reach_at_end()),
                        &[],
                        room,
                    )
                    .map_err(|r| {
                        let at = (activity, s.part);
                        let stated = self.place_refused(tree, at, &s.target, room, &[], r);
                        Self::state(&mut self.stated, activity, stated)
                    })?;
                self.seating
                    .put(tree, acts, mint, s.due, activity, s.part, &s.target)
            });
            match done {
                Ok(()) => {
                    self.drain(
                        tree,
                        s.due,
                        s.by,
                        activity,
                        if s.explicit {
                            Step::ExplicitPut
                        } else {
                            Step::Seated
                        },
                        Some(s.target.to.node),
                    );
                    self.committing.insert(activity, s);
                }
                Err(r) => {
                    self.seating.parts.clear();
                    self.refused.push((s.by.0, s.by.1, r));
                    self.stopped.push((activity, s));
                }
            }
        }
    }

    /// A take's or a seating's commit was written (`written`) or refused: a refused take's crew holds nothing; a
    /// seated part leaves its crew; a refused seating is stopped ([`Assembly::stop`]).
    pub fn written(&mut self, activity: Id, step: Step, written: bool) {
        match (step, written) {
            (Step::Taken, false) => {
                self.approaches.remove(&activity);
                self.held.remove(&activity);
            }
            (Step::Seated | Step::ExplicitPut, true) => {
                self.committing.remove(&activity);
                self.approaches.remove(&activity);
                self.held.remove(&activity);
            }
            (Step::Seated | Step::ExplicitPut, false) => {
                if let Some(s) = self.committing.remove(&activity) {
                    self.stopped.push((activity, s));
                }
            }
            (Step::Taken, true)
            | (Step::Laid, _)
            | (Step::Retired, _)
            | (Step::LetDown, _)
            | (Step::Forced, _)
            | (Step::GenericLift, _)
            | (Step::GenericLanding, _)
            | (Step::Probe, _)
            | (Step::Together, _) => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn hand_off(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        ground: Id,
        (from, to): (Owner, Owner),
        (position, orientation): (Vec3, Quat),
        linear: Vec3,
    ) -> R<Vec<Effect>> {
        self.aim(tree, activity, ground)?;
        let support = match to {
            Owner::Mover => Support::Surface {
                surface: ground,
                height: 0,
            },
            _ => Support::Track,
        };
        let mut pose = Pose {
            frame: Frame {
                node: ground,
                slot: None,
            },
            position,
            orientation,
            support,
        };
        let mut linear = linear;
        // #8784: a crew's node lives on the open ground; a carry on a floor works in the floor's frame, and its node's
        // samples are said in its parent's ([`sim::activity::carry::onto`]).
        if let Some((parent, x)) = sim::activity::carry::node_frame(tree, activity, ground) {
            pose = sim::activity::carry::onto(&x, parent, pose)?;
            linear = x
                .rot
                .rotate(linear)
                .map_err(|e| refusal("carry-pose", format!("{e:?}")))?;
        }
        let change = replica::effects::Change::Motion(HandOff {
            node: activity,
            at: now,
            from,
            to,
            pose,
            linear,
            angular: Vec3::ZERO,
        });
        let body = replica::effects::Body::Changes(vec![replica::effects::ChangeRec {
            change,
            rest: replica::effects::Rest::new(),
        }]);
        let audience = self.seating.audience;
        self.seating
            .write(tree, now, vec![(activity, audience, body)])?;
        Ok(self.seating.parts.drain(..).flatten().collect())
    }

    /// Stops crew `activity`'s refused seating `s` at `now`, writing on `tree`: its node, where its set-in track has it
    /// now, handed to a straight track back to where the set-in started, the part still in its slot
    /// ([`Assembly::returned`] hands it back to the carry there). Never a jump.
    pub fn stop(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        s: Setting,
    ) -> R<Vec<Effect>> {
        // From where its track has it now, back to where it started, a sample a tick (#5067: blended as the set-in is).
        let mut s = s;
        let (at, here) = s.checked;
        s.checked.0 = now;
        s.blocked = None;
        let span = match s.via {
            // A fed part goes back the way it came, at the pace it came.
            Some(_) => (at.min(s.due) - s.t0).max(0),
            None => set_in_time(dist(here.0, s.start.0)),
        };
        // One stopped on its way down is raised again before anybody walks back beside it.
        s.walked = !(s.lowers && s.via.is_some_and(|(_, tm)| at.min(s.due) > tm));
        let effects = self.hand_off(
            tree,
            now,
            activity,
            s.ground,
            (Owner::Mover, Owner::Mover),
            here,
            Vec3::ZERO,
        )?;
        self.returning.insert(activity, (s, now + span, here, now));
        Ok(effects)
    }

    /// A part's way out of its place (#8511): crew `activity` has just taken `w.part` where it was seated, its node at
    /// `w.place`, and `w.legs` is the planned track from there into its carriers' hands (`sim::assembly::out`: two or
    /// three legs, the last pose their hands'). It runs on the track a refused set-in goes back on ([`Assembly::stop`]):
    /// the same samples, body checks, holds and hand-back to the crew's carry ([`Assembly::returned`]), so a part leaves
    /// its place exactly as one that was never seated comes back from it. Each leg takes a set-in's time.
    pub(crate) fn withdraw(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        w: Withdrawal,
    ) -> R<Vec<Effect>> {
        // The way in, which the way back replays: from the hands through the turns to the place.
        let Some((&hands, turns)) = w.legs.split_last() else {
            return Err(refusal("part-pose", "a way out with no legs"));
        };
        if let Some(f) = &w.fed {
            // The feed in, as a put would have set it going at `now` and brought it to its end: stopped there, it
            // goes back the way it came, its walkers beside it, those who let go back at their holds as it comes
            // within their reach.
            let slid = now + f.rise;
            let due = slid + f.slide;
            let walking: Vec<Id> = f.walks.iter().map(|w| w.body).collect();
            let asides = f
                .asides
                .iter()
                .map(|(walk, t)| {
                    let far = i128::from(dist(walk.from, walk.to));
                    let takes = far * 1_000_000 / i128::from(walk.speed.max(1));
                    Aside {
                        walk: *walk,
                        at: slid + t,
                        there: slid + t + Micros::try_from(takes).unwrap_or(Micros::MAX / 4),
                        out: true,
                        back: false,
                    }
                })
                .collect();
            let holding = w.holding.iter().copied();
            let holding = holding.filter(|b| !walking.contains(b)).collect();
            let s = Setting {
                pre: f.before.iter().map(|(p, t)| (*p, now + t)).collect(),
                via: Some((f.via, slid)),
                fed: f.lets.iter().map(|(b, t)| (*b, slid + t)).collect(),
                // #9142: those above who hand it down have it in its place and until its crew does.
                taken: (f.takes.iter())
                    .map(|(b, grip, t, until)| (*b, *grip, slid + t, until.map(|u| slid + u)))
                    .collect(),
                asides,
                walks: f.walks.clone(),
                ..Setting::out(&w, (hands, now), due, holding)
            };
            return self.stop(tree, now, activity, s);
        }
        let mut at = now;
        let mut from = hands;
        let mut stops = Vec::new();
        for turn in turns.iter().rev() {
            at += set_in_time(dist(from.0, turn.0));
            stops.push((*turn, at));
            from = *turn;
        }
        let due = at + set_in_time(dist(from.0, w.place.0));
        let via = stops.pop();
        let holding = w.holding.clone();
        let s = Setting {
            via,
            pre: stops,
            ..Setting::out(&w, (hands, now), due, holding)
        };
        self.stop(tree, now, activity, s)
    }

    /// The crews' nodes back where their set-in started by `now`, written on `tree`: each handed from its return track
    /// to its mover there, with the setting it came back from, so the engine starts its carry again.
    pub fn returned(&mut self, tree: &mut Tree, now: Micros) -> Vec<(Id, Setting, Vec<Effect>)> {
        let due: Vec<Id> = self
            .returning
            .iter()
            .filter(|(_, (_, at, _, _))| *at <= now)
            .map(|(a, _)| *a)
            .collect();
        let mut out = Vec::new();
        for activity in due {
            let Some((s, at, _, _)) = self.returning.remove(&activity) else {
                continue;
            };
            match self.hand_off(
                tree,
                at,
                activity,
                s.ground,
                (Owner::Mover, Owner::Mover),
                s.start,
                Vec3::ZERO,
            ) {
                Ok(effects) => out.push((activity, s, effects)),
                Err(r) => {
                    eprintln!("worldd: a crew's node did not come back: {r}");
                    self.seating.parts.clear();
                }
            }
        }
        out
    }

    /// Whether crew `activity`'s put for `goal`, its part held at `from` by `carriers`, has nothing to do at `now` but
    /// wait: its search goes on, with the crew where it was, and it is another's turn ([`Turns`]). Any other put is
    /// worked on at once.
    pub(crate) fn waits_turn(
        &mut self,
        activity: Id,
        goal: (Id, Option<u64>),
        from: Vec3,
        carriers: &[Carrier],
        now: Micros,
    ) -> bool {
        let mut both = [&self.searches, &self.feeds]
            .into_iter()
            .filter_map(|s| s.get(&activity));
        let going = both.any(|s| {
            (s.checking || s.found.is_none())
                && s.sought.goal == goal
                && unshifted(s.sought.from.0, from)
                && same_carriers(&s.sought.stood, carriers)
        });
        going && !self.turns.take(activity, now)
    }

    /// Whether crew `activity`'s search has no answer yet.
    pub(crate) fn searching(&self, activity: Id) -> bool {
        [&self.searches, &self.feeds]
            .into_iter()
            .filter_map(|s| s.get(&activity))
            .any(|s| s.checking || s.found.is_none())
    }

    /// Crew `activity`'s put came back with the refusal named `name` (none: it goes in).
    pub(crate) fn put_ended(&mut self, activity: Id, name: Option<&str>) {
        if name != Some(SEARCHING) {
            self.turns.answered(activity);
        }
        if name.is_none() {
            self.searches.remove(&activity);
            self.feeds.remove(&activity);
            self.kept.remove(&activity);
        }
    }

    /// Goes on with crew `activity`'s search for `sought` at `now`, when it is its turn, for the tries this tick has
    /// left: its answer once it has one (the first place in order that `try_at` admits, or that there is none), else
    /// none yet. A search under way goes on whatever else changes, so one always ends; ended, it is made again only when
    /// what it read is not as it was.
    pub(super) fn look(
        searches: &mut BTreeMap<Id, Search>,
        turns: &mut Turns,
        (activity, now): (Id, Micros),
        sought: Sought,
        reads: &dyn Fn() -> Option<Reads>,
        (tries, try_at): (&Tries, &TryAt),
    ) -> Option<Option<Vec3>> {
        // The comparison itself may have to read installed material or a new
        // walking surface. Only the crew whose turn this is pays that cost.
        if tries.current.is_some()
            && let Some(s) = searches.get_mut(&activity).filter(|s| s.found.is_some())
        {
            s.checking = true;
            if !turns.take(activity, now) {
                return None;
            }
        }
        let stood = sought.stood.clone();
        let mut same_pose = true;
        let same = searches.get_mut(&activity).is_some_and(|s| {
            if !s.sought.same(&sought) {
                return false;
            }
            same_pose = s.sought == sought;
            if s.found.is_none() {
                return true;
            }
            match tries.current {
                Some(c) => same_pose && s.evidence.reusable(c),
                None => s.reads == reads(),
            }
        });
        if !same {
            let spots = (tries.spots)(&sought);
            let search = Search {
                sought,
                evidence: search::Evidence::default(),
                checking: false,
                reads: if tries.current.is_none() {
                    reads()
                } else {
                    None
                },
                spots,
                next: 0,
                tried: Tried::default(),
                round: None,
                found: None,
                unfed: false,
            };
            searches.insert(activity, search);
        }
        let s = searches.get_mut(&activity)?;
        // The crew may have walked since, its places by the part the same.
        s.sought.stood = stood;
        let (most, leave) = match same {
            true => (TRIES, tries.leave),
            false => (TRIES_BEGUN, 0),
        };
        if let Some(c) = tries.current {
            if let Some(Some(at)) = s.found {
                // A completed positive is only a hint. Check it again on this turn,
                // including a blocked walk held to explain why nothing else worked.
                if turns.left <= leave {
                    return None;
                }
                let trial = Tried::default();
                let fallback = s.tried.blocked_walk.get() == Some(at);
                if !fallback && s.next == 1 && turns.left - leave < tries.first_cost {
                    return None;
                }
                let n = s.spots.len();
                let k = if fallback {
                    [at.x, at.z]
                } else {
                    s.spots[(s.next - 1) % n]
                };
                // The cursor names the original start, even when its opposite won.
                trial
                    .budget
                    .set((!fallback && s.next == 1).then_some(turns.left - leave));
                let result = try_at(k, !fallback && s.next > n, &trial);
                turns.left = turns.left.saturating_sub(1 + trial.more.get());
                if trial.deferred.get() {
                    s.tried.deferred.set(true);
                    s.found = None;
                    s.next -= 1;
                    return None;
                }
                if result == Some(at) || fallback && trial.blocked_walk.get() == Some(at) {
                    s.checking = false;
                    return s.found;
                }
                s.evidence.invalidate();
                return None;
            }
            s.checking = false;
            c.begin();
        }
        let result = Self::advance(s, turns, activity, now, tries, try_at, most, leave);
        if let Some(c) = tries.current {
            s.evidence.finish(c, !same || same_pose);
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn advance(
        s: &mut Search,
        turns: &mut Turns,
        activity: Id,
        now: Micros,
        tries: &Tries,
        try_at: &TryAt,
        most: usize,
        leave: usize,
    ) -> Option<Option<Vec3>> {
        let earlier = s.tried.blocked_walk.get();
        while s.found.is_none() {
            let n = s.spots.len();
            let round = s.next >= n && n > 0 && *s.round.get_or_insert_with(tries.rounds);
            let Some(&p) = s.spots.get(if round { s.next - n } else { s.next }) else {
                // The first blocked walk may have been seen many turns ago.
                // Check that exact position again before offering it. A position
                // found on this turn has already been checked in this world.
                if let Some(at) = earlier
                    && tries.current.is_some()
                {
                    if !turns.take(activity, now) || turns.left <= leave {
                        return None;
                    }
                    let check = Tried::default();
                    let place = try_at([at.x, at.z], false, &check);
                    turns.left = turns.left.saturating_sub(1 + check.more.get());
                    s.found = Some(place.or_else(|| check.blocked_walk.get()));
                } else {
                    s.found = Some(s.tried.blocked_walk.get());
                }
                break;
            };
            if !turns.take(activity, now) {
                return None;
            }
            turns.left = turns.left.min(most);
            if turns.left <= leave || s.next == 0 && turns.left - leave < tries.first_cost {
                return None;
            }
            // An overfull evidence area can force a new straight search every
            // time, leaving the same short turn for the feed forever. Keep the
            // final place of this pass for the next turn in that case. Judge
            // it first, so a straight answer still wins. No extra tries.
            if tries.pair_waiting
                && most == TRIES
                && s.next + 1 == (if round { 2 * n } else { n })
                && turns.left <= 2 * (FEED_JUDGED + 1)
            {
                return None;
            }
            s.tried.more.set(0);
            s.tried
                .budget
                .set((s.next == 0).then_some(turns.left - leave));
            let retried = s.tried.deferred.replace(false);
            let found = try_at(p, round, &s.tried);
            turns.left = turns.left.saturating_sub(1 + s.tried.more.get());
            if s.tried.deferred.get() {
                if !retried {
                    return None;
                }
                s.tried.deferred.set(false);
            }
            s.next += 1;
            s.found = found.map(Some);
        }
        s.found
    }

    /// Whether crew `activity`, whose search goes on, goes to a place to feed its part from instead (#9239): asked of
    /// `place` until it knows (none: not yet), once a search, which ends if there is one.
    pub(super) fn fed_instead(
        searches: &mut BTreeMap<Id, Search>,
        activity: Id,
        place: &mut dyn FnMut() -> Option<bool>,
    ) -> bool {
        let Some(s) = searches.get_mut(&activity).filter(|s| !s.unfed) else {
            return false;
        };
        let there = place();
        s.unfed = there == Some(false);
        if there != Some(true) {
            return false;
        }
        searches.remove(&activity);
        true
    }

    /// The refusal kept for crew `activity`'s put as `asked`, with what it was tested against and the place it names,
    /// each as it was given: while it stands at `now`, or, with `late`, while the put asked again has no answer yet.
    pub(crate) fn kept_put(
        &mut self,
        activity: Id,
        asked: &Asked,
        now: Micros,
        late: bool,
    ) -> Option<Refusal> {
        let k = self
            .kept
            .get(&activity)
            .filter(|k| k.asked.same(asked) && (late || now < k.until))?;
        if let Some(a) = &k.approach {
            self.approaches.insert(activity, a.clone());
        }
        Some(Self::state(&mut self.stated, activity, k.stated.clone()))
    }

    /// Keeps `refusal` of crew `activity`'s put as `asked`: made again [`ASKED_AGAIN`] later when it searched.
    pub(crate) fn keep_put(&mut self, activity: Id, asked: Asked, refusal: &Refusal, now: Micros) {
        // One that searched nothing costs no search: it is asked again as soon as it is the crew's turn.
        let searched = self.searched == Some(activity);
        let kept = Kept {
            asked,
            until: now.saturating_add(if searched { ASKED_AGAIN } else { 0 }),
            stated: Stated {
                refusal: refusal.clone(),
                tested: self.tested(activity, refusal),
            },
            approach: self.approaches.get(&activity).cloned(),
        };
        self.kept.insert(activity, kept);
    }

    /// Keeps what crew `activity`'s refusal was tested against, with the refusal it belongs to, and gives the
    /// refusal back (#8717).
    pub(super) fn state(kept: &mut BTreeMap<Id, Stated>, activity: Id, stated: Stated) -> Refusal {
        let refusal = stated.refusal.clone();
        match stated.tested {
            Some(_) => kept.insert(activity, stated),
            None => kept.remove(&activity),
        };
        refusal
    }

    /// What `refusal`, given to crew `activity`, was tested against (#8717): the fact kept with exactly that refusal,
    /// name and words. None for any other: a refusal that came back from another check, or with other words, states
    /// no fact.
    pub fn tested(&self, activity: Id, refusal: &Refusal) -> Option<Tested> {
        Self::stated_with(&self.stated, activity, refusal)
    }

    pub(super) fn stated_with(
        kept: &BTreeMap<Id, Stated>,
        activity: Id,
        refusal: &Refusal,
    ) -> Option<Tested> {
        kept.get(&activity)
            .filter(|s| &s.refusal == refusal)
            .and_then(|s| s.tested)
    }

    /// A crew awaiting its landing still owns the delivery even when no
    /// obstacle can be named. Keep that refusal until its next ask or exit.
    pub(crate) fn keep_stated(&mut self, activity: Id, stated: Stated) -> Refusal {
        let refusal = stated.refusal.clone();
        self.stated.insert(activity, stated);
        refusal
    }

    pub(crate) fn stated_by(&self, activity: Id, reason: &Refusal) -> bool {
        self.stated
            .get(&activity)
            .is_some_and(|s| &s.refusal == reason)
    }

    /// Forgets what crew `activity`'s last refusal was tested against, before its next put is asked (#8717).
    pub(crate) fn unstate(&mut self, activity: Id) {
        self.stated.remove(&activity);
    }

    /// The carrier that has waited longest without coming nearer, and for how long (#9242).
    pub(crate) fn settling(
        &mut self,
        activity: Id,
        gaps: &[(Id, Id, i64, Vec3)],
        nearer: i64,
        now: Micros,
    ) -> Option<(Id, Micros)> {
        let s = self.sent.entry(activity).or_default();
        s.failures
            .retain(|order, _| gaps.iter().any(|g| g.1 == *order));
        s.orders.clear();
        let current: Vec<_> = gaps
            .iter()
            .map(|&(body, order, gap, goal)| {
                s.orders.insert(body, (order, goal));
                (body, gap)
            })
            .collect();
        s.observe(&current, nearer, now)
    }

    pub(crate) fn last_follow(&self, activity: Id, body: Id) -> Option<(Id, i64, Vec3)> {
        let s = self.sent.get(&activity)?;
        let &(order, goal) = s.orders.get(&body)?;
        Some((order, s.gaps.get(&body)?.0, goal))
    }

    /// Record who stood across the remaining step when the observed order failed.
    /// A put may be judged later, after somebody else has come along.
    pub(crate) fn failed_follow(
        &mut self,
        activity: Id,
        failed: impl Fn(Id, Id) -> bool,
        in_way: impl Fn(Id, Vec3) -> Option<(Id, Vec3)>,
    ) {
        let Some(s) = self.sent.get_mut(&activity) else {
            return;
        };
        if s.said.is_some() {
            return;
        }
        for (&body, &(order, goal)) in &s.orders {
            if failed(body, order) {
                s.failures
                    .entry(order)
                    .or_insert_with(|| in_way(body, goal));
            }
        }
    }

    pub(crate) fn say_short(
        &mut self,
        activity: Id,
        mover: Id,
        near: Option<(Id, Vec3)>,
        said: Stated,
    ) {
        if let Some(s) = self.sent.get_mut(&activity) {
            s.said = Some(SettlingWait {
                mover,
                since: s.gaps[&mover].1,
                near,
                statement: said,
            });
        }
    }

    pub(crate) fn short(&self, activity: Id) -> Option<&Stated> {
        Some(&self.sent.get(&activity)?.said.as_ref()?.statement)
    }

    pub(crate) fn settled(&mut self, activity: Id) {
        self.sent.remove(&activity);
    }

    /// A put refused by the very body the crew just waited beside continues that wait, provided
    /// the body has not moved off. An unrelated refusal keeps its own limit (#8717).
    pub(crate) fn after_follow(
        &mut self,
        activity: Id,
        tested: Option<Tested>,
        at: impl Fn(Id) -> Option<Vec3>,
        limit: Micros,
        now: Micros,
    ) -> bool {
        let Some(s) = self.sent.remove(&activity) else {
            return false;
        };
        let Some(Tested::Body(blocker)) = tested else {
            return false;
        };
        let same = |(id, was)| blocker == id && !moved_off(was, at(id));
        // An order can fail before the five-second notice. Only count its wait if
        // the same body stood across its remaining path when that order failed.
        let since = match s.said {
            Some(w) => w.near.filter(|p| same(*p)).map(|_| w.since),
            None => s
                .orders
                .iter()
                .filter_map(|(body, (order, _))| {
                    let seen = (*s.failures.get(order)?)?;
                    same(seen).then_some(s.gaps[body].1)
                })
                .min(),
        };
        let Some(since) = since else { return false };
        let Some(stall) = self.stalls.stalled.get_mut(&activity) else {
            return false;
        };
        stall.since = stall.since.min(since);
        stall.bound = stall.bound.min(limit);
        stall.up(now)
    }
}
