//! A part that cannot go on: its pause, its way back and what it waits for.

use super::*;

impl Assembly {
    pub(crate) fn blocked_fits(&self) -> Vec<(Id, Stated, Id, Vec<Walk>)> {
        self.setting
            .iter()
            .filter_map(|(&key, s)| Some((key, s.blocked.clone()?, s.ground, s.paths().collect())))
            .collect()
    }

    /// #9169: crew `activity`'s way back holds this tick where its last sample has it, for `why` (asked again each
    /// tick it still holds): both its clocks are delayed, as for a body in its way ([`Assembly::keep_returns`]).
    pub(crate) fn hold_return(&mut self, activity: Id, why: Refusal) {
        if let Some((s, ..)) = self.returning.get_mut(&activity) {
            s.blocked.get_or_insert(why.into());
        }
    }

    pub(crate) fn paused_fit(&self, key: Id) -> Option<(Id, Micros)> {
        let (s, ..) = self.returning.get(&key)?;
        Some((s.by.0, s.refused_return.as_ref()?.0))
    }

    pub(crate) fn explicit_return(&mut self, key: Id) -> Option<&mut Setting> {
        let (s, ..) = self.returning.get_mut(&key)?;
        s.explicit.then_some(s)
    }

    /// Transfer the stationary pose only after the landing and every track to stop
    /// have been checked. A failed write leaves the return and its deadline intact.
    pub(crate) fn stage_return(&mut self, tree: &mut Tree, key: Id, now: Micros) -> R<Vec<Effect>> {
        let s = self.explicit_return(key).expect("current explicit return");
        let (ground, here) = (s.ground, s.checked.1);
        self.hand_off(
            tree,
            now,
            key,
            ground,
            (Owner::Mover, Owner::Mover),
            here,
            Vec3::ZERO,
        )
    }

    pub(crate) fn pause_return(&mut self, activity: Id, now: Micros, stopped: Vec<Walk>) {
        if let Some((s, ..)) = self.returning.get_mut(&activity) {
            s.paused.get_or_insert((now, Vec::new())).1.extend(stopped);
        }
    }

    /// #7794: crew `activity`'s pause goes on for `by`, who stands in the way, or for its ground.
    pub(crate) fn paused_for(&mut self, activity: Id, by: Option<Id>) {
        if let Some((s, ..)) = self.returning.get_mut(&activity) {
            s.paused_by = by;
        }
    }

    /// #7794: crew `crew`'s part while its way is paused for somebody who stands in it: its ground, who that is, and
    /// the two walks beside it.
    pub(crate) fn paused_pass(&self, crew: Id) -> Option<PausedPass> {
        let (s, ..) = self.returning.get(&crew)?;
        s.paused.as_ref()?;
        let by = s.paused_by?;
        let mut passes = self.wide_passes(true).into_iter();
        let (_, ground, walks) = passes.find(|p| p.0 == crew)?;
        Some(PausedPass {
            part: s.part,
            ground,
            by,
            walks,
        })
    }

    /// #9142: crew `crew`'s part while its way back, or out of its place, is held for a body it would meet itself, or
    /// that stands where one of its carriers steps: that body.
    pub(crate) fn held_up(&self, crew: Id) -> Option<HeldUp> {
        let (s, ..) = self.returning.get(&crew)?;
        let (_, why) = s.refused_return.as_ref().filter(|_| s.paused.is_none())?;
        let Some(Tested::Body(by)) = why.tested else {
            return None;
        };
        Some(HeldUp {
            part: s.part,
            ground: s.ground,
            by,
            node: s.checked.1,
            walks: s.paths().collect(),
        })
    }

    pub(crate) fn resume_return(&mut self, activity: Id) -> Vec<Walk> {
        self.returning
            .get_mut(&activity)
            .and_then(|(s, ..)| {
                s.paused_by = None;
                s.paused.take()
            })
            .map(|(_, v)| v)
            .unwrap_or_default()
    }

    /// Keep the load, hold transitions and scheduled return of the second
    /// carrier on one sample until the controller can move both again.
    pub(super) fn keep_returns(&mut self, now: Micros) {
        for (s, end, _, start) in self.returning.values_mut() {
            // A blocked step delays both clocks. Shifting only the end of a straight
            // return changes its interpolation fraction and the load creeps ahead.
            // #9142: why it is held is kept for every way back and way out, with who stands there: that one is sent
            // clear ([`Assembly::held_up`]) and the crew is told.
            let blocked = if s.paused.is_some() {
                Some(Stated {
                    refusal: refusal(
                        "part.way-back-held",
                        "a carrier cannot walk back beside the part. Clear the path or restore the footing",
                    ),
                    tested: s.paused_by.map(Tested::Body),
                })
            } else {
                s.blocked.clone()
            };
            let since = s.refused_return.as_ref().map_or(now, |r| r.0);
            if s.refused_return.is_none() {
                s.retry_rest = 0;
            }
            s.refused_return = blocked.map(|why| (since, why));
            let delay = if let Some((last, _)) = &mut s.paused {
                std::mem::replace(last, now)
            } else if s.blocked.take().is_some() {
                s.checked.0
            } else {
                continue;
            };
            let dt = now.saturating_sub(delay).max(0);
            *end = end.saturating_add(dt);
            *start = start.saturating_add(dt);
            s.checked.0 = now;
        }
    }

    /// The two paths of each fed pass. Until the aside has started back, it
    /// can still be walking out. Include that destination until it turns.
    pub(crate) fn wide_passes(&self, back: bool) -> Vec<(Id, Id, [Walk; 2])> {
        let pair = |id: Id, s: &Setting| {
            let [aside] = s.asides.as_slice() else {
                return None;
            };
            let [along] = s.walks.as_slice() else {
                return None;
            };
            let towards = |mut w: Walk, reverse| {
                if reverse {
                    std::mem::swap(&mut w.from, &mut w.to);
                }
                w
            };
            Some((
                id,
                s.ground,
                [
                    towards(*along, back),
                    towards(aside.walk, aside.back || (back && !aside.out)),
                ],
            ))
        };
        if back {
            self.returning
                .iter()
                .filter_map(|(&id, (s, ..))| pair(id, s))
                .collect()
        } else {
            self.setting
                .iter()
                .filter_map(|(&id, s)| pair(id, s))
                .collect()
        }
    }

    /// A mid-slide reversal can change the speed. Keep the exact track for
    /// cancellation if a body walks into its path on the way back.
    pub(crate) fn wide_return(&mut self, activity: Id, w: &Walk) -> bool {
        let Some((s, ..)) = self.returning.get_mut(&activity) else {
            return false;
        };
        if s.asides.len() != 1 || s.walks.len() != 1 {
            return false;
        }
        if s.walks[0].body == w.body {
            s.walks[0].speed = w.speed;
        }
        true
    }

    /// The walks beside fed parts whose slide starts by `now`, each once: the caller's to start, on the ground given.
    pub fn slides(&mut self, now: Micros) -> Vec<(Id, Vec<Walk>)> {
        self.setting
            .values_mut()
            .filter(|s| !s.walked && s.via.is_some_and(|(_, t)| t <= now))
            .map(|s| {
                s.walked = true;
                (s.ground, s.walks.clone())
            })
            .collect()
    }

    /// The steps off a fed part's line due by `now` ([`STEP_ASIDE`]), each once, by crew, on the ground given, and
    /// whether it is a step back: on the way in,
    /// from where a carrier let go; on a way back, onto the line again from wherever its body is, set off as the way
    /// back passes the time it was there and paced to be back by the time it stepped off. The caller's to start (a
    /// step back takes the place of a step still under way).
    pub fn asides(&mut self, now: Micros) -> Vec<(Id, Id, Walk, bool)> {
        let mut out = Vec::new();
        for (a, s) in self.setting.iter_mut() {
            for w in steps_out(&mut s.asides, now) {
                out.push((*a, s.ground, w, false));
            }
        }
        for (a, (s, end, _, _)) in self.returning.iter_mut() {
            if s.via.is_none() {
                continue;
            }
            // The way back replays the way in: at `now` it is where the way in was at `replay`.
            let replay = s.t0 + (*end - now).max(0);
            for w in steps_back(&mut s.asides, replay) {
                out.push((*a, s.ground, w, true));
            }
        }
        out
    }

    /// Whether crew `activity`'s part is being fed in, or is on its way back from a feed.
    pub fn feeding(&self, activity: Id) -> bool {
        let fed = |s: &Setting| s.via.is_some();
        self.setting.get(&activity).is_some_and(fed)
            || self.committing.get(&activity).is_some_and(fed)
            || self.returning.get(&activity).is_some_and(|r| fed(&r.0))
    }

    /// How long from `now` crew `activity`'s fed part, on its way back, is still on its slide: its walkers walk back
    /// in that time. None for a part not fed, or not on its way back.
    pub fn slide_back(&self, activity: Id, now: Micros) -> Option<Micros> {
        let (s, end, _, _) = self.returning.get(&activity)?;
        let (_, tm) = s.via?;
        // The way back replays the way in: at `now` it is where the way in was at `s.t0 + (end - now)`.
        let replay = s.t0 + (end - now);
        Some(match s.lowers {
            true => (replay.min(tm) - s.t0).max(0),
            false => (replay - tm).max(0),
        })
    }

    /// Whether crew `activity`'s part, on its way back, is still to be raised out of the height it was lowered to
    /// before it slides: those who walked beside it stand by it until then ([`Assembly::slides_back`]).
    pub(crate) fn raised_first(&self, activity: Id) -> bool {
        self.returning.get(&activity).is_some_and(|r| !r.0.walked)
    }

    /// The walks back beside parts lowered after their slide whose slide back starts by `now`, each once: the
    /// caller's to start, by crew, on the ground given.
    pub(crate) fn slides_back(&mut self, now: Micros) -> Vec<(Id, Id, Vec<Walk>)> {
        self.returning
            .iter_mut()
            .filter(|(_, (s, end, ..))| {
                !s.walked && s.via.is_none_or(|(_, tm)| s.t0 + (*end - now) <= tm)
            })
            .map(|(a, (s, ..))| {
                s.walked = true;
                (*a, s.ground, s.walks.clone())
            })
            .collect()
    }

    /// A straight put interrupted short of its seat has less walk left
    /// than planned. Use the time left on that same return (#9398).
    pub(crate) fn straight_back(&self, activity: Id, now: Micros) -> Option<Micros> {
        let (s, end, from, _) = self.returning.get(&activity)?;
        (s.explicit && s.via.is_none() && *from != s.end && now < *end).then_some(*end - now)
    }

    /// #9131: the members apart from crew `activity` who take hold on its part's way in, each with the grip it takes
    /// (the node's frame, µm).
    pub fn taking(&self, activity: Id) -> Vec<(Id, Vec3)> {
        self.setting
            .get(&activity)
            .map(|s| s.taken.iter().map(|t| (t.0, t.1)).collect())
            .unwrap_or_default()
    }

    /// #9274: the members apart from crew `activity` who hold its part on its way in at `now` or are due to later.
    pub fn due_to_hold(&self, activity: Id, now: Micros) -> Vec<Id> {
        let still = |t: &&(Id, Vec3, Micros, Option<Micros>)| t.3.is_none_or(|until| now < until);
        self.setting
            .get(&activity)
            .map(|s| s.taken.iter().filter(still).map(|t| t.0).collect())
            .unwrap_or_default()
    }

    /// #9274: crew `activity`'s part goes on its way in from `now` without `gone`, apart from its crew `carriers`, who
    /// holds it no more: the way is judged again without it ([`crate::held_way::without`]; `bears`: whether the part,
    /// its node there, rests on a fixed part). Where it holds, `gone` is off the way. Else refused `part.unheld`, saying
    /// where the part would be held by too few, and the way is as it was.
    pub fn goes_on_without(
        &mut self,
        activity: Id,
        gone: Id,
        carriers: &[Id],
        now: Micros,
        bears: &dyn Fn((Vec3, Quat)) -> bool,
    ) -> R<()> {
        let Some(s) = self.setting.get_mut(&activity) else {
            return Ok(());
        };
        let holds = s.dues(carriers);
        let borne = |t: Micros| bears(s.on(t));
        crate::held_way::without(&holds, gone, carriers.len(), s.ticks_from(now), &borne).map_err(
            |(t, n)| {
                let at = s.on(t).0;
                refusal(
                    crate::held_way::UNHELD,
                    format!(
                        "{} holds the part no more; without it, with the part at ({}, {}, {}) mm, {n} of the {} it needs \
                         would hold it",
                        show(gone),
                        at.x / 1000,
                        at.y / 1000,
                        at.z / 1000,
                        carriers.len()
                    ),
                )
            },
        )?;
        s.drop_hold(gone);
        Ok(())
    }

    /// #9142: whether `body`, apart from crew `activity`, holds its part on its way in at `now` and has to go on holding
    /// it: without it too few would hold the part somewhere on the rest of the way, and somewhere on the way back too.
    /// The crew is `carriers`, and only `members` hold (one may have left since the last tick); `bears` as for
    /// [`Assembly::goes_on_without`].
    pub fn has_to_hold(
        &self,
        activity: Id,
        body: Id,
        (carriers, members): (&[Id], &[Id]),
        now: Micros,
        bears: &dyn Fn((Vec3, Quat)) -> bool,
    ) -> bool {
        let Some(s) = self.setting.get(&activity) else {
            return false;
        };
        if !s.takes(now).contains(&body) {
            return false;
        }
        let mut holds = s.dues(carriers);
        holds.retain(|h| members.contains(&h.body));
        let borne = |t: Micros| bears(s.on(t));
        let fails = |times: Vec<Micros>| {
            crate::held_way::without(&holds, body, carriers.len(), times, &borne).is_err()
        };
        let tick = sim::activity::carry::HOIST_TICK;
        let back = (0..).map(|k| now - k * tick).take_while(|t| *t >= s.t0);
        fails(back.collect()) && fails(s.ticks_from(now).collect())
    }

    /// #9142: whether crew `activity`'s part is on its way back from a way in on which members apart took hold.
    pub(crate) fn handed_back(&self, activity: Id) -> bool {
        self.returning.get(&activity).is_some_and(|r| r.0.handed())
    }

    /// #9142: the part of crew `activity` on its way back, or out of its place, and where the crew's node is now.
    pub(crate) fn on_way_back(&self, activity: Id) -> Option<(Id, (Vec3, Quat))> {
        let (s, ..) = self.returning.get(&activity)?;
        Some((s.part, s.checked.1))
    }

    /// #9142: ends crew `activity`'s way back where its part is now, its node handed over there, at rest: what the
    /// caller does with the part is its own. None when it is on no way back, or that could not be written.
    pub(crate) fn end_return(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        now: Micros,
    ) -> Option<(Setting, Vec<Effect>)> {
        let (s, ..) = self.returning.get(&activity)?;
        let (ground, here) = (s.ground, s.checked.1);
        let owners = (Owner::Mover, Owner::Mover);
        match self.hand_off(tree, now, activity, ground, owners, here, Vec3::ZERO) {
            Ok(effects) => {
                let (s, ..) = self.returning.remove(&activity)?;
                self.ended(activity);
                Some((s, effects))
            }
            Err(r) => {
                eprintln!("worldd: a way back was not ended: {r}");
                self.seating.parts.clear();
                None
            }
        }
    }

    /// Where crew `activity`'s part, on its way in or back, was held as its track started, and the ground and the node
    /// it is set in on.
    pub fn way_from(&self, activity: Id) -> Option<(Vec3, Id, Id)> {
        let back = || self.returning.get(&activity).map(|r| &r.0);
        let s = self.setting.get(&activity).or_else(back)?;
        Some((s.start.0, s.ground, s.target.to.node))
    }

    /// The ground crew `activity`'s part is set in on, on its way in or back or waiting for its commit: the one its
    /// carriers stand on, in whose frame its track runs (#9963).
    pub fn set_in_ground(&self, activity: Id) -> Option<Id> {
        let on = |m: &BTreeMap<Id, Setting>| m.get(&activity).map(|s| s.ground);
        let back = || self.returning.get(&activity).map(|r| r.0.ground);
        on(&self.setting)
            .or_else(|| on(&self.committing))
            .or_else(back)
    }

    /// Crew `activity` sets `part` in on `ground`, for a test of what is read on the way.
    #[cfg(test)]
    pub(crate) fn sets_in_on(&mut self, activity: Id, part: Id, ground: Id) {
        let here = (Vec3::ZERO, Quat::IDENTITY);
        let target = Target {
            to: Frame {
                node: ground,
                slot: None,
            },
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
            at: Vec3::ZERO,
            joins: Vec::new(),
            hold: false,
        };
        let by = (activity, activity);
        let way = ((here, 0), (here, 1));
        let s = Setting::new(part, target, by, ground, 0, way.0, way.1, 0, Vec::new());
        self.setting.insert(activity, s);
    }

    /// Crew `activity`'s `part` on its way back over `ground`, stopped at `here` by `why` since `since`, `apart` having
    /// taken hold of it on its way in: for a test of how such a way ends.
    #[cfg(test)]
    pub(crate) fn stopped_on_its_way_back(
        &mut self,
        (activity, part, ground): (Id, Id, Id),
        apart: Option<Id>,
        here: (Vec3, Quat),
        (since, why): (Micros, Stated),
    ) {
        let target = Target {
            to: Frame {
                node: ground,
                slot: None,
            },
            place: Vec3::ZERO,
            turn: Quat::IDENTITY,
            at: Vec3::ZERO,
            joins: Vec::new(),
            hold: false,
        };
        let (by, way) = ((activity, activity), (here, since));
        let s = Setting {
            explicit: true,
            refused_return: Some((since, why)),
            taken: (apart.iter())
                .map(|b| (*b, Vec3::ZERO, since, None))
                .collect(),
            ..Setting::new(part, target, by, ground, 0, way, way, 0, Vec::new())
        };
        self.returning.insert(activity, (s, since, here, since));
    }

    /// Where each crew's node is on its set-in track or its way back at `now` (#5067 item 3).
    pub fn tracks(&self, now: Micros) -> Vec<OnTrack<'_>> {
        let on = |from, to, times| between(from, to, times, now).unwrap_or(to);
        let going = self.setting.iter().map(|(a, s)| OnTrack {
            activity: *a,
            node: s.on(now),
            until: s.due,
            back: false,
            holding: &s.holding,
            by: s.by,
            let_go: s.let_go(now),
            taken: s.takes(now),
        });
        let back = self
            .returning
            .iter()
            .map(|(a, (s, end, from, t0))| OnTrack {
                activity: *a,
                // A fed part goes back the way it came, at the pace it came.
                node: match s.via {
                    Some(_) => s.on(s.t0 + (*end - now).max(0)),
                    None => on(*from, s.start, (*t0, *end)),
                },
                until: *end,
                back: true,
                holding: &s.holding,
                by: s.by,
                let_go: match s.via {
                    Some(_) => s.let_go(s.t0 + (*end - now).max(0)),
                    None => Vec::new(),
                },
                taken: match s.via {
                    Some(_) => s.takes(s.t0 + (*end - now).max(0)),
                    None => Vec::new(),
                },
            });
        going.chain(back).collect()
    }
}
