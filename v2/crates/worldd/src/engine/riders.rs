//! Bodies that ride on what others carry.

use super::*;

impl Engine {
    /// Restore this crew before a retirement or expired client can
    /// remove its last member and the slot with it. Consume exactly
    /// this rider. The first motion step still owns the others.
    pub(super) fn rider_before_departure(
        &mut self,
        tr: &mut Tree,
        c: &Controller,
        activity: Id,
        now: Micros,
    ) {
        if let Some(i) = self.riding.iter().position(|(a, _)| *a == activity) {
            let (_, load) = self.riding.remove(i);
            self.resume_rider(tr, c, activity, load, now);
        } else if self.owed.contains(&activity) {
            // #9464: held since the first tick, its turn brought forward.
            self.rider_down(tr, c, activity, now);
        }
    }

    /// Recover from the actual slot and start the ordinary restart
    /// release. This takes no motion sample.
    pub(super) fn resume_rider(
        &mut self,
        tr: &mut Tree,
        c: &Controller,
        activity: Id,
        load: Id,
        now: Micros,
    ) {
        if self.rider_held(tr, c, (activity, load), now, None, RESTARTED) {
            self.rider_down(tr, c, activity, now);
        }
    }

    /// The first half of [`Engine::resume_rider`] (#9464): the crew's carry as the restart found it, held where it is
    /// and owed a set-down ([`Engine::rider_down`]). Reads nothing of its ground's fixed geometry. False when there
    /// is nothing more to do for it: a raise or a lift goes on down its own track, and with `live_slots` a crew whose
    /// required leave still waits holds on, its rest found as before the restart (#9428). `why` it is set down.
    pub(super) fn rider_held(
        &mut self,
        tr: &mut Tree,
        c: &Controller,
        (activity, load): (Id, Id),
        now: Micros,
        live_slots: Option<&Slots>,
        why: &'static str,
    ) -> bool {
        let found = tr.handle(activity).and_then(|h| tr.node(h)).and_then(|n| {
            Some((
                n.parent()?,
                n.audience(),
                n.place().map(|p| (p.position, p.orientation))?,
            ))
        });
        let Some((ground, audience, here)) = found else {
            return false;
        };
        // #8784: a crew whose carry worked on a floor has its load set down there, from where the node is, said in
        // that floor's frame: the floor its carry kept on its node, never guessed from where its members stand.
        let kept = tr.handle(activity).and_then(|h| tr.node(h)).and_then(|n| {
            match n.fields().get(&sim::activity::carry::F_FLOOR) {
                Some(Value::Array(v)) => v.first().and_then(|v| read_id(v).ok()),
                _ => None,
            }
        });
        let (ground, here) = kept
            .and_then(|f| {
                let (_, x) = sim::activity::carry::node_frame(tr, activity, f)?;
                let at = sim::activity::carry::back_onto(&x, here.0, here.1).ok()?;
                Some((f, at))
            })
            .unwrap_or((ground, here));
        let carry = Carry::new(
            activity,
            load,
            ground,
            audience,
            self.header.clone(),
            self.rules.clone(),
        );
        // #5067: a raise part way goes on down its own track until the part lies; never set down leaning.
        let Some(mut carry) = self.raise_resumed(tr, activity, load, ground, here, carry, c, now)
        else {
            return false;
        };
        // 0.135 C4: set down the way it is held, as its entry states it.
        if let Some((l, at, held)) = tr.handle(load).and_then(|h| tr.node(h)).and_then(|n| {
            let p = n.place()?;
            Some((
                self.loads.for_kind(n.kind().as_str())?,
                p.position,
                p.orientation,
            ))
        }) {
            carry.load = l.held_at(at, held).unwrap_or(Load { turn: held, ..*l });
        }
        // #5067: from where the node is, down a set-down's track to rest on its carriers' floor (a lift cut off
        // by the restart left the node between the floor and carrying height).
        let floor = self
            .activities
            .members(activity)
            .unwrap_or(&[])
            .iter()
            .filter_map(|m| c.body(m.body))
            .find(|m| {
                m.pose.frame.node == ground
                    && m.pose.frame.slot.is_none()
                    && matches!(m.pose.support, replica::pose::Support::Surface { .. })
            })
            .and_then(feet)
            .map(|at| at.y);
        // A restarted load can be partway through a lift or lowering. Its actual held
        // clearance decides which boxes can support it and where it can slide aside.
        let [_, x, _, z] = here.1.parts();
        let recorded = self.turn_origins.remove(&activity);
        let announced = self.turn_notices.remove(&activity) == Some(load);
        if x != 0 || z != 0 {
            let Some(h) =
                self.interrupted_lift(tr, c, &carry, (here, floor), recorded.as_ref(), now)
            else {
                carry.hoist = Some(sim::activity::carry::Hoist::unverified(
                    now, ground, here, announced,
                ));
                self.carries.insert(activity, carry);
                return false;
            };
            carry.back = true;
            carry.hoist = Some(h);
            if carry.lowering() {
                // The return is already admitted. Each step, including
                // this one, still needs the ordinary descent checks.
                self.carries.insert(activity, carry);
                return false;
            }
        } else if let Some(floor) = floor {
            carry.load = carry.load.at_height(here.0.y, floor);
            carry.check_released_box(tr, &self.entries, here.1);
            if let Some(slots) = live_slots
                && self
                    .restore_departure(tr, c, slots, &mut carry, here, now)
                    .is_some()
            {
                self.carries.insert(activity, carry);
                return false;
            }
        }
        self.carries.insert(activity, carry);
        self.kept.insert(activity, (why, Some((here, floor))));
        // A set-down its crew asks meanwhile waits for this one ([`Engine::waits_for_break_off`]).
        self.kept_judged.insert(activity);
        self.owed.insert(activity);
        true
    }

    /// The second half of [`Engine::resume_rider`] (#9464): sets the load of `activity`, held since the restart, down.
    pub(super) fn rider_down(&mut self, tr: &mut Tree, c: &Controller, activity: Id, now: Micros) {
        self.owed.remove(&activity);
        // Set down otherwise since.
        let Some((why, here)) = self.kept.remove(&activity) else {
            return;
        };
        let Some(carry) = self.carries.remove(&activity) else {
            return;
        };
        self.settling = Some(activity);
        self.waiting_said.remove(&activity);
        self.load_said.remove(&activity);
        let load = carry.board;
        let work = self.work.clone();
        let _on = work.on(activity, load);
        // #7259: never onto a body outside the crew: kept held while one stands there.
        let world = (now, Actor::World, Cause::World);
        let Some(mut carry) = self.kept_or_down(c, tr, carry, here, why, world) else {
            // Held on, and no verdict is out: a set-down asked of its crew waits for nothing.
            if !self.probe_out(activity) {
                self.no_break_off(activity);
            }
            return;
        };
        self.kept_judged.remove(&activity);
        match self.broke_off(c, &mut carry, tr, now, here, why, None) {
            Ok(()) => {
                if carry.lowering() {
                    self.carries.insert(activity, carry);
                }
                self.set_down_by_world(tr, now, activity, load, why);
            }
            Err(r) => {
                eprintln!("worldd: {} was not set down ({why}): {r}", show(load));
                self.unhold(activity);
            }
        }
    }

    /// #9464: takes what a start read beside the log: this `build`, and the note of the run before, when it ended
    /// itself on a load ([`crate::stalled`]).
    pub fn with_note(
        mut self,
        build: String,
        note: Option<crate::stalled::Note>,
        replayed: Option<BTreeMap<Id, crate::stalled::Left>>,
        work: Arc<crate::stalled::Work>,
    ) -> Self {
        self.build = build;
        self.note = note;
        self.replayed = replayed;
        self.work = work;
        self
    }

    /// #9464, the first tick after a start: every load found riding is held where it is and owed a set-down, except one
    /// a run of this build ended itself on: that one is left held, which is written on its crew's node, so that the next
    /// restart needs no note to know it.
    pub(super) fn hold_riders(
        &mut self,
        tr: &mut Tree,
        c: &Controller,
        slots: &Slots,
        note: Option<crate::stalled::Note>,
        now: Micros,
    ) {
        let note = note.filter(|n| n.build == self.build);
        for (activity, load) in std::mem::take(&mut self.riding) {
            let before = crate::stalled::Left::of(tr, activity);
            let told = note
                .as_ref()
                .filter(|n| (n.crew, n.load) == (activity, load))
                .filter(|n| before.as_ref().is_none_or(|b| b.at != n.at));
            let held = before
                .clone()
                .filter(|b| b.load == Some(load) && b.build == self.build);
            let replayed = self.replayed.as_ref().map(|r| r.get(&activity).cloned());
            let left = replayed.unwrap_or_else(|| match (told, held) {
                (Some(n), held) => Some(crate::stalled::Left {
                    load: Some(load),
                    build: n.build.clone(),
                    tried: held.map_or(Tried::No, |h| h.tried.at_start(true)),
                    at: n.at,
                }),
                (None, held) => held.map(|h| crate::stalled::Left {
                    tried: h.tried.at_start(false),
                    ..h
                }),
            });
            // One left held is not taken up again by a leave that waits: that would work it out unseen.
            let live_slots = left.is_none().then_some(slots);
            let owed = self.rider_held(tr, c, (activity, load), now, live_slots, RESTARTED);
            let Some(left) = left.filter(|_| owed) else {
                continue;
            };
            self.owed.remove(&activity);
            self.no_break_off(activity);
            self.left_now.push((activity, left.to_value()));
            if before.as_ref() != Some(&left) {
                let set = vec![(sim::activity::carry::F_LEFT_HELD, left.to_value())];
                if let Err(r) = self.set_goal(tr, now, activity, set) {
                    eprintln!("worldd: {} left held was not written: {r}", show(load));
                }
            }
            eprintln!(
                "worldd: {}: {} stays held by {}: this build ended itself while it was being set down{}",
                crate::stalled::TOO_LONG,
                show(load),
                show(activity),
                match left.tried {
                    Tried::No => "; tried again when its crew asks or leaves, or by another build",
                    Tried::Ended =>
                        ", also once it had been seen to be quick; tried again by another build only",
                    _ =>
                        ", and again when its crew asked; tried again beside the clock when its last holder leaves, or \
                         by another build",
                }
            );
            let world = (now, Actor::World, Cause::World);
            let rule = (crate::stalled::TOO_LONG, RESTARTED);
            self.say_waiting(
                tr,
                (activity, load),
                rule,
                (None, None),
                BTreeSet::new(),
                world,
            );
            self.left.insert(activity, left);
        }
        self.count_left();
    }

    /// #9464: the loads left held, for `health.json`.
    fn count_left(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        let good = self.left.values().filter(|l| l.tried.for_good()).count();
        crate::stalled::LEFT.store(self.left.len() as u64, Relaxed);
        crate::stalled::FOR_GOOD.store(good as u64, Relaxed);
    }

    /// #9464: a replay's word of the loads left held at the tick about to run ([`crate::answers::Config::left_held`]).
    pub(crate) fn replay_left(&mut self, left: BTreeMap<Id, crate::stalled::Left>) {
        self.replayed = Some(left);
    }

    /// #9464: a leave is always taken, so a load left held is no end: while a leave of its crew waits, its
    /// set-down is worked out beside the clock on a copy, once a minute, where it can hold up nobody. Quick there, it is
    /// owed again and set down from the next tick on as any other, its landing judged as ever, and the leave is done
    /// once it lies. That it was quick is on the crew's node first, so a run that still ends itself on it is the last.
    pub(super) fn trials(&mut self, tr: &mut Tree, now: Micros) {
        let left = &self.left;
        self.trials
            .retain(|a, _| left.get(a).is_some_and(|l| l.tried.trial()));
        let waiting: Vec<(Id, Id, Tried)> = self
            .left
            .iter()
            .filter(|(_, l)| l.tried != Tried::Fits)
            .filter_map(|(a, l)| Some((*a, self.waiting_leave(*a)?, l.tried)))
            .collect();
        for (a, leave, tried) in &waiting {
            let why = refusal(
                crate::stalled::TOO_LONG,
                format!(
                    "working out where its load can rest has ended the world, so the leave of a carrier it cannot be \
                     held without waits until {}",
                    leave_waits_for(*tried)
                ),
            );
            self.say_leave_wait(tr, *a, *leave, Some(&why), now);
        }
        let mut quick: Vec<Id> = Vec::new();
        if let Some(r) = &self.replayed {
            quick.extend(r.iter().filter(|r| r.1.tried == Tried::Fits).map(|r| *r.0));
        } else {
            for (a, _, tried) in waiting {
                if !tried.trial() {
                    continue;
                }
                match self
                    .trials
                    .get_mut(&a)
                    .map(|t| (t.answer(), t.out(), t.again))
                {
                    Some((Some(true), ..)) => quick.push(a),
                    Some((Some(false), ..)) => {
                        if let Some(load) = self.carries.get(&a).map(|k| k.board) {
                            eprintln!(
                                "worldd: {}: {} is still too slow to set down, so the leave of its carrier waits; \
                                 tried again beside the clock in a minute, or by another build",
                                crate::stalled::TOO_LONG,
                                show(load)
                            );
                        }
                    }
                    Some((None, true, _)) => {
                        if self.trials.get_mut(&a).is_some_and(|t| t.overdue(now)) {
                            eprintln!(
                                "worldd: {}: the set-down of crew {}'s load tried beside the clock has not come back \
                                 in a minute; no other is begun for it",
                                crate::stalled::TOO_LONG,
                                show(a)
                            );
                        }
                    }
                    Some((None, false, again)) if now < again => {}
                    _ => {
                        if let (Some(k), Ok(transfer)) =
                            (self.carries.get(&a), self.mint.clone().mint())
                        {
                            let here = self.kept.get(&a).and_then(|k| k.1);
                            let (carry, tree) = (k.planning_copy(), tr.frozen());
                            let t = crate::stalled::Trial::begin(carry, tree, here, now, transfer);
                            self.trials.insert(a, t);
                        }
                    }
                }
            }
        }
        for a in quick {
            let Some(l) = self.left.get_mut(&a) else {
                continue;
            };
            l.tried = Tried::Fits;
            let to = l.to_value();
            self.trials.remove(&a);
            self.owed.insert(a);
            self.left_now.push((a, to.clone()));
            let set = vec![(sim::activity::carry::F_LEFT_HELD, to)];
            if let Err(r) = self.set_goal(tr, now, a, set) {
                eprintln!("worldd: {}'s load was not said to be quick: {r}", show(a));
            }
            self.count_left();
        }
        let late = self.trials.values().filter(|t| t.late()).count();
        crate::stalled::TRIALS_LATE.store(late as u64, std::sync::atomic::Ordering::Relaxed);
    }

    /// #9464: the leave of a member of crew `a` that waits, named to the crew or to the work it is part of.
    pub(super) fn waiting_leave(&self, a: Id) -> Option<Id> {
        let members = self.activities.everyone(a)?;
        self.held
            .values()
            .flatten()
            .find(|x| x.verb == Verb::Leave && members.iter().any(|m| m.body == x.body))
            .map(|x| x.id)
    }

    /// #9464: whether crew `a`'s load is one the clock leaves alone unless asked.
    pub(super) fn left_out(&self, a: &Id) -> bool {
        self.left.get(a).is_some_and(|l| l.tried != Tried::Fits)
    }

    /// #9464: the one kept load judged at this tick, so that however many are held a tick's work is one's: first one
    /// whose landing came back clear, then those a restart owes, the lowest first, then the others in turn. One left
    /// held is never judged unasked, and one whose verdict is still out is not judged again before it comes.
    pub(super) fn kept_turn(&mut self, tr: &mut Tree, c: &Controller, now: Micros) -> Option<Id> {
        let clear = self.kept.keys().copied().find(|a| {
            !self.left_out(a)
                && !self.probe_out(*a)
                && self.probes.get(a).is_some_and(|p| {
                    p.iter()
                        .any(|x| matches!(x.answer, Some((t, Ok(()))) if now < t + PROBE_KEPT))
                })
        });
        if clear.is_some() {
            return clear;
        }
        let height = |a: &Id| {
            self.kept
                .get(a)
                .and_then(|k| k.1)
                .map_or(i64::MIN, |h| h.0.0.y)
        };
        // The next owed one is taken once the last lies, so what a slow one cost is on the log before the next is
        // begun; a load that waits for someone under it holds up no other.
        let settling = self.settling.is_some_and(|a| {
            self.goes_down(a) && !self.carries.get(&a).is_some_and(Carry::descent_waiting)
        });
        let mut owed: Vec<Id> = if settling {
            Vec::new()
        } else {
            self.owed.iter().copied().collect()
        };
        owed.sort_by_key(|a| (height(a), *a));
        for a in owed {
            match self.held_below(a) {
                None => return Some(a),
                // The lower one is on its way down, or its turn is still to come: this one waits for it.
                Some(b) if self.goes_down(b) => {}
                // It stays where it is: this one is held above it, and its crew told, then judged in turn.
                Some(_) => {
                    self.owed.remove(&a);
                    self.no_break_off(a);
                    if let Some(load) = self.carries.get(&a).map(|k| k.board) {
                        let world = (now, Actor::World, Cause::World);
                        let rule = (OVER_HELD, RESTARTED);
                        self.say_waiting(tr, (a, load), rule, (None, None), BTreeSet::new(), world);
                    }
                }
            }
        }
        let (tr, grounds) = (&*tr, lowering::Grounds::default());
        let ready = |a: &Id| {
            let why = self.kept.get(a).map(|k| k.0);
            !self.owed.contains(a)
                && !self.left_out(a)
                && self.slow_due(tr, c, *a, now, &grounds)
                && (why == Some(LIFT_RETURN) || !self.probe_out(*a))
                && (why != Some(RESTARTED) || self.held_below(*a).is_none())
        };
        let last = self.kept_last;
        let next = |after: bool| {
            self.kept
                .keys()
                .copied()
                .find(|a| (!after || Some(*a) > last) && ready(a))
        };
        next(true).or_else(|| next(false))
    }

    /// Whether crew `a`'s held load is going down, or still will without being asked.
    fn goes_down(&self, a: Id) -> bool {
        self.owed.contains(&a)
            || self.probe_out(a)
            || self.carry_landings.contains_key(&a)
            || self.carries.get(&a).is_some_and(Carry::lowering)
    }

    /// #9464: the crew whose load is held lower than crew `a`'s, on the same ground, where that one would come down.
    /// Nothing held is fixed ground, so no landing check sees it: a load is never set down through or onto one that
    /// still has to move.
    pub(super) fn held_below(&self, a: Id) -> Option<Id> {
        let at = |a: Id| {
            let k = self
                .carries
                .get(&a)
                .or_else(|| self.carry_landings.get(&a).map(|l| &l.0))?;
            let p = match (k.hoist, k.track.last()) {
                (Some(h), _) => h.at,
                (None, Some(t)) => (t.1, t.2),
                (None, None) => self.kept.get(&a)?.1?.0,
            };
            let on_plan = sim::activity::carry::outline_at(&k.load, p, 0).ok()?.0;
            Some((k.ground, p.0.y, on_plan))
        };
        let (ground, y, over) = at(a)?;
        self.carries
            .keys()
            .chain(self.carry_landings.keys())
            .copied()
            .filter(|b| *b != a)
            .find(|b| {
                at(*b).is_some_and(|(g, by, q)| {
                    g == ground && (by, *b) < (y, a) && sim::activity::carry::overlap(&over, &q)
                })
            })
    }

    /// #9464: the loads left held that are out of their crews' slots now: each crew's node says so, keeping only which
    /// note it was, and the crew is as any other.
    pub(super) fn left_over(&mut self, tr: &mut Tree, now: Micros) {
        let gone: Vec<Id> = self
            .left
            .iter()
            .filter(|(a, l)| {
                crate::assembly::in_slot(tr, **a, sim::activity::carry::SLOT) != l.load
            })
            .map(|(a, _)| *a)
            .collect();
        for a in gone {
            let Some(l) = self.left.remove(&a) else {
                continue;
            };
            self.count_left();
            if tr.handle(a).is_none() {
                continue;
            }
            let set = vec![(sim::activity::carry::F_LEFT_HELD, l.over().to_value())];
            if let Err(r) = self.set_goal(tr, now, a, set) {
                eprintln!("worldd: {}'s load left held was not cleared: {r}", show(a));
            }
        }
    }

    /// #9464: whether a restart still owes a load its first try: anything else that would set one down waits, so that a
    /// tick's work stays one load's.
    pub(crate) fn restart_owes(&self) -> bool {
        !self.riding.is_empty() || !self.owed.is_empty()
    }

    /// #9464: why a walk of crew `a` is not taken while a restart still holds its load: its set-down is to come or being
    /// judged, waits for room or for a load held under it, or was left out as too slow. #5665: a restart sets a crew's
    /// load down and its old walk is refused. Let through here, that walk would take the load out of the restart's
    /// hands, to be worked out wherever it ends, beside other crews' or again where it ended the world before.
    pub(super) fn restart_holds(&self, a: Id) -> Option<String> {
        if let Some(left) = self.left.get(&a).filter(|_| self.left_out(&a)) {
            let next = match left.tried {
                Tried::No => "carry:set-down tries once more",
                Tried::Ended => "only another build of the world tries again",
                _ => {
                    "it is tried again beside the clock when its last holder leaves, or by another build of the world"
                }
            };
            return Some(format!(
                "it was not set down after a restart, as that took too long, and is left held: {next}"
            ));
        }
        if self.kept.get(&a).is_none_or(|k| k.0 != RESTARTED) {
            return None;
        }
        // #9719: every place it could go to was looked at and none takes it: only its crew can bring it to one that does.
        if self.no_ground.contains(&a) {
            return None;
        }
        let when = match self.held_below(a) {
            Some(_) => "after another crew's load held under it",
            None if self.owed.contains(&a) => "in its turn",
            None => "once it can rest there",
        };
        Some(format!(
            "it is to be set down by the world ({RESTARTED}) {when}, so this walk is not taken"
        ))
    }

    /// #9464: whether crew `a`'s load is held whatever its crew asks, until another build starts the world.
    pub(crate) fn held_for_good(&self, a: Id) -> bool {
        self.left.get(&a).is_some_and(|l| l.tried.for_good())
    }
}
