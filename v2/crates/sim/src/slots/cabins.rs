//! Places that ride: a thing's course and its stops, and when a body may get on or off.

use super::*;

impl Slots {
    /// Thing `thing`, whose kind has a course of its own (a ride that flies a loop from its stop, a boat at its mooring),
    /// is to be given `course`, or to go on none: put down by an edit, or found at a start with none in the tree. The
    /// world's next tick takes it ([`Slots::courses_given`]), starts it from that tick at its home, writes it into the
    /// tree and moves the thing on it ([`Slots::moving`]). Until then it stands. The last one given to a thing counts.
    pub fn give_course(&mut self, thing: Id, course: Option<crate::courses::Course>) {
        self.given.retain(|(t, _)| *t != thing);
        self.given.push((thing, course));
    }

    /// The courses given since this was last asked ([`Slots::give_course`]), each with its thing.
    pub fn courses_given(&mut self) -> Vec<(Id, Option<crate::courses::Course>)> {
        std::mem::take(&mut self.given)
    }

    /// The slot `slot` of `thing` moves with its cabin on `course` (N14, the thing's frame), standing where riders get on
    /// and off as `stops` says (each a station of the course and the place there, in the floor's frame); it is boarded at
    /// the stations `own` names (where a form walks its rider). Called again when its thing is registered again. A
    /// course that does not load is refused by its own name.
    pub fn run(
        &mut self,
        thing: Id,
        slot: u64,
        course: &crate::courses::Course,
        stops: Vec<(usize, PlaceAt)>,
    ) -> R<()> {
        let table = course.load()?;
        self.runs.insert(
            (thing, slot),
            Run {
                course: course.clone(),
                table,
                stops: stops.into_iter().collect(),
            },
        );
        self.runs_changed.insert(thing);
        Ok(())
    }

    /// Every slot that moves with its cabin (N14), by thing and slot, with its course in the thing's frame.
    pub fn slot_courses(&self) -> impl Iterator<Item = (Id, u64, &crate::courses::Course)> {
        self.runs.iter().map(|(k, r)| (k.0, k.1, &r.course))
    }

    /// `thing` holds courses of its slots an earlier start wrote (#10108): it is among the changed, so that where its
    /// slots run no more (an entry a release changed) those are cleared, and where they do nothing is written.
    pub fn runs_written(&mut self, thing: Id) {
        self.runs_changed.insert(thing);
    }

    /// The things whose runs were registered or retired (a start, a god edit) since this was last asked, and those with
    /// courses written before ([`Slots::runs_written`]): the world writes their courses again (N14).
    pub fn runs_changed(&mut self) -> std::collections::BTreeSet<Id> {
        std::mem::take(&mut self.runs_changed)
    }

    /// What the end of a trip of ride `thing` sets back (N14, `crate::courses::rides::trip_ends`): each field by number
    /// and its default. Called with its seats' runs.
    pub fn trip_ends(&mut self, thing: Id, ends: Vec<(u64, replica::encode::Value)>) {
        self.trips.insert(thing, (ends, false));
    }

    /// The rides whose seats came to a stop since this was last asked at an earlier `now` (N14): a trip ends there.
    /// Each with what its end sets back. A ride first asked about is taken as it stands, so a start ends no trip. A
    /// ride with no seats that move but that moves itself on a course (a balloon's loop aloft) ends its trip when it
    /// next stands at its home.
    pub fn trip_ended(&mut self, now: Micros) -> Vec<(Id, Vec<(u64, replica::encode::Value)>)> {
        let mut out = Vec::new();
        let things: Vec<Id> = self.trips.keys().copied().collect();
        for thing in things {
            let mut places = self.runs.range((thing, 0)..=(thing, u64::MAX)).peekable();
            let away = if places.peek().is_none() && self.moving.contains_key(&thing) {
                self.at_home(thing, now, 0).is_err()
            } else {
                places.any(|(_, r)| !matches!(r.table.stopped(now), Ok(Some(_))))
            };
            if let Some((ends, was)) = self.trips.get_mut(&thing) {
                if *was && !away && !ends.is_empty() {
                    out.push((thing, ends.clone()));
                }
                *was = away;
            }
        }
        out
    }

    /// When the trip of ride `thing` under way next ends (#8184), world µs, as [`Slots::trip_ended`] will find it: when
    /// its seats next all stand at a stop after being away. A seat that comes to its stop first may leave it again
    /// before another arrives, so the time moves on to the last arrival until every seat stands then. `None` for a thing
    /// with no trip to end, no seats that move (a ride that moves itself, a balloon's loop, is not read here), or seats
    /// not seen to stand together.
    pub fn trip_ends_at(&self, thing: Id, now: Micros) -> Option<Micros> {
        /// Up to how many arrivals it looks past.
        const ARRIVALS_MOST: usize = 64;
        let (_, was) = self.trips.get(&thing)?;
        let runs: Vec<&Run> = self
            .runs
            .range((thing, 0)..=(thing, u64::MAX))
            .map(|(_, r)| r)
            .collect();
        let stopped = |r: &Run, t: Micros| matches!(r.table.stopped(t), Ok(Some(_)));
        let mut at = now;
        if runs.iter().all(|r| stopped(r, now)) {
            if *was && !runs.is_empty() {
                return Some(now);
            }
            // Standing, with no trip under way: the next one sets off as the first seat leaves.
            at = runs
                .iter()
                .filter_map(|r| Some(r.table.next(now, None, 1).first()?.leaves))
                .min()?;
        }
        for _ in 0..ARRIVALS_MOST {
            let mut last = at;
            for r in runs.iter().filter(|r| !stopped(r, at)) {
                last = last.max(r.table.next(at, None, 1).first()?.arrives);
            }
            if last == at {
                return Some(at);
            }
            at = last;
        }
        None
    }

    /// Why the rise of `body`, in a place, would not free its legs now, and what does (#10315): it is on its way down or
    /// up, or what it sits in is away from its stop, or not at rest. None where a rise does.
    pub fn rise_waits(&self, body: Id, now: Micros) -> Option<String> {
        let key = *self.by_body.get(&body)?;
        match self.held.get(&key)?.state {
            State::Lowering { .. } => {
                let words = "you are still on your way down into it; next: wait until you are in it, rise, then ask again";
                return Some(words.to_owned());
            }
            State::Rising(_) => {
                let words =
                    "you are getting up already; next: wait until you stand, then ask again";
                return Some(words.to_owned());
            }
            State::Seated(_) => (),
        }
        // As [`Slots::rise`] judges it: a cabin with time left at its stop to stand up in.
        let to_stand = crate::links::boarding::CROSSING;
        let r = (self.leavable(key.0, now).err())
            .or_else(|| self.at_rest(key.0).err())
            .or_else(|| self.stop_now(seat_of(key), None, now, to_stand).err())?;
        Some(match r.detail.contains("next: ") {
            true => r.detail,
            false => format!("{}; next: rise there, then ask again", r.detail),
        })
    }

    /// Whether the seat of `thing` in `slot` moves with its cabin (N14).
    pub fn runs(&self, thing: Id, slot: u64) -> bool {
        self.runs.contains_key(&(thing, slot))
    }

    /// Where the riders of the seat of `thing` in `slot`, one that moves with its cabin, get off at `now` (#8926): the
    /// floor and the stand point on it (floor frame, µm; its height is the floor's) of the stop the seat stands at, as
    /// registered (moved clear of a wall, as the case may be): where a rider who gets off is stood. The inner `None`
    /// while it is between stops or stands where nobody gets off; `None` for a seat that does not run.
    pub fn off_at(&self, thing: Id, slot: u64, now: Micros) -> Option<Option<(Id, Vec3)>> {
        let r = self.runs.get(&(thing, slot))?;
        let stop = match r.table.stopped(now) {
            Ok(Some(s)) => r.stops.get(&s.station),
            _ => None,
        };
        Some(stop.and_then(|p| Some((p.floor, p.stand().ok()?))))
    }

    /// The place `key` as it stands now: `None` when it does not move (its place is its registered one); the place at
    /// the stop it stands at with `left` of the stop to spare, and whether that stop is where one who stands at `from`
    /// gets on ([`Run::stops_by`]); else `boarding-frame-away`, saying when it is next back there.
    pub(super) fn stop_now(
        &self,
        key: Key,
        from: Option<Vec3>,
        now: Micros,
        left: Micros,
    ) -> R<Option<(&PlaceAt, bool)>> {
        let Some(r) = self.runs.get(&key) else {
            return Ok(None);
        };
        let now = self.judged(now);
        match r.table.stopped(now) {
            Ok(Some(s)) if s.left >= left => match r.stops.get(&s.station) {
                Some(p) => Ok(Some((p, r.stops_by(from).any(|i| i == s.station)))),
                None => refuse(
                    "boarding-frame-away",
                    format!(
                        "{} slot {}: it stands aloft{}",
                        show(key.0),
                        key.1,
                        back(r, from, now)
                    ),
                ),
            },
            _ => refuse(
                "boarding-frame-away",
                format!(
                    "{} slot {}: it is between stops{}",
                    show(key.0),
                    key.1,
                    back(r, from, now)
                ),
            ),
        }
    }

    /// Whether one who stands at `from` (its floor's frame, µm; `None`: anybody, at any of its stops) can board the slot
    /// `slot` of `thing` at `now`: it does not move, or it stands at the stop nearest to them with a crossing's time of it
    /// left (N14, #12107). The free-slot choice skips one that cannot be.
    pub fn at_stop(&self, thing: Id, slot: u64, from: Option<Vec3>, now: Micros) -> bool {
        matches!(
            self.stop_now((thing, slot), from, now, crate::links::boarding::CROSSING),
            Ok(None | Some((_, true)))
        )
    }

    /// `boarding-frame-away` unless the moving `thing` stands at its home at `now` with `left` of its stop to spare.
    pub(super) fn at_home(&self, thing: Id, now: Micros, left: Micros) -> R<()> {
        match self.off_its_stop(thing, now, left) {
            None => Ok(()),
            Some((words, _)) => refuse("boarding-frame-away", words),
        }
    }

    /// That the moving `thing` does not stand at its home at `now` with `left` of its stop to spare, in words, and in
    /// how many whole seconds it does, when its course brings it back; `None` while it does, or does not move.
    pub(super) fn off_its_stop(&self, thing: Id, now: Micros, left: Micros) -> Option<Away> {
        if self.unfollowed.contains(&thing) {
            let words = format!(
                "{} is just coming to a stand: nobody gets on or off it before it is put down there; next: ask again",
                show(thing)
            );
            return Some((words, None));
        }
        let (t, home) = self.moving.get(&thing)?;
        if self.driven.contains(&thing) {
            let words = format!(
                "{} is on its way: nobody gets on or off it until it stands; next: a rider stops it anywhere with \
                 carrier:stop, and then rises",
                show(thing)
            );
            return Some((words, None));
        }
        let now = self.judged(now);
        if let Some(line) = self.calling.get(&thing) {
            return off_its_call(thing, line, (t, *home), now, left);
        }
        let here = t.at(now).map(|(p, _)| p);
        match (t.stopped(now), here) {
            (Ok(Some(s)), Ok(p)) if s.left >= left && p == *home => None,
            _ => {
                let back = home_back(t, *home, now, left).map(|b| (b, secs_until(b, now)));
                let when = back.map_or(String::new(), |(_, s)| {
                    format!("; back at its stop in {s} s")
                });
                let words = format!("{} is not at its stop{when}", show(thing));
                Some((words, back.map(|(_, s)| s)))
            }
        }
    }

    /// `boarding-frame-away` unless `thing`, when it moves on a course, stands at its home at `now` with
    /// [`crate::links::boarding::CROSSING`] of its stop left: asked before a form walks a body to it (#3603), so a body
    /// is never walked toward a boat that has left. The refusal's next step is the wait until it is back (#9480).
    pub fn boardable(&self, thing: Id, now: Micros) -> Result<(), Told> {
        match self.off_its_stop(thing, now, crate::links::boarding::CROSSING) {
            None => Ok(()),
            Some((words, wait)) => Err(wait_told("boarding-frame-away", words, wait)),
        }
    }

    /// [`Slots::boardable`] of one who asks from `from`, in the frame the thing's course is in (#10182): a thing that goes
    /// from stop to stop is walked to only where it stands long enough for that walk, at `speed` µm a second; else the
    /// refusal names the stop nearest to the asker, and when it stands there.
    pub fn boardable_from(
        &self,
        thing: Id,
        now: Micros,
        from: Vec3,
        speed: i64,
    ) -> Result<(), Told> {
        let (Some((t, home)), Some(line)) = (self.moving.get(&thing), self.calling.get(&thing))
        else {
            return self.boardable(thing, now);
        };
        let at = self.judged(now);
        let away = |p: &Vec3| {
            let d = [p.x - from.x, p.z - from.z].map(i128::from);
            (d[0] * d[0] + d[1] * d[1]).isqrt() as i64
        };
        let left = t.stopped(at).ok().flatten().map_or(0, |s| s.left);
        let walk = (i128::from(away(home)) * 1_000_000 / i128::from(speed.max(1))) as i64;
        let here = self.off_its_stop(thing, now, crate::links::boarding::CROSSING);
        if here.is_none() && (line.stays || walk <= left.saturating_add(line.waits)) {
            return Ok(());
        }
        // One that nobody drives comes to its next stop alone, and stands there for whoever walks to it.
        let next = t.next(at, None, 1).first().map(|s| s.station);
        let stops = (line.stops.iter()).filter(|(k, ..)| !line.stays || next == Some(*k));
        let Some((_, stop, place)) = stops.min_by_key(|(.., p)| away(p)) else {
            return self.boardable(thing, now);
        };
        // The next time it stands there that leaves room for the walk, and to cross.
        let far = away(place);
        let walk = (i128::from(far) * 1_000_000 / i128::from(speed.max(1))) as i64;
        let same = |k: &usize| line.stops.iter().any(|(j, s, _)| j == k && s == stop);
        let comes = (t.next(at, None, 2 * line.stops.len()).into_iter())
            .filter(|s| same(&s.station) && s.arrives > at)
            .find(|s| line.stays || s.leaves.saturating_add(line.waits) >= at.saturating_add(walk));
        let Some(comes) = comes else {
            return self.boardable(thing, now);
        };
        let s = secs_until(comes.arrives, at);
        let how = match (&here, t.stopped(at).ok().flatten()) {
            (None, _) => "leaves its stop before you are there",
            (_, Some(_)) => "is leaving its stop",
            _ => "is on its way",
        };
        let held = if held(t) { HELD } else { "" };
        let by = far <= BY_A_STOP;
        let near = if by {
            format!("you are at {}", show(*stop))
        } else {
            let m = far / 1_000_000;
            let which = if line.stays {
                "its next stop"
            } else {
                "the stop nearest to you"
            };
            format!("{which} is {}, {m} m off", show(*stop))
        };
        let words = format!(
            "{} {how}; {near}, and it stands there in {s} s{held}",
            show(thing)
        );
        // Whoever is at the stop waits there; whoever is not goes there first.
        if by {
            return Err(wait_told("boarding-frame-away", words, Some(s.max(1))));
        }
        let detail = format!("{words}; next: walk there and ask again as it stands");
        Err(Told::from(Refusal {
            name: "boarding-frame-away",
            detail,
        }))
    }

    /// The place of slot `slot` of `thing` where one who stands at `from` (its floor's frame, µm) gets into it: for one
    /// that moves with its cabin the place at the stop nearest to them ([`Run::stops_by`], #12107), its registered place
    /// for every other and for a `from` nobody knows. A walk to it ends there.
    pub fn place_by(&self, thing: Id, slot: u64, from: Option<Vec3>) -> Option<&PlaceAt> {
        let run = from.and(self.runs.get(&(thing, slot)));
        run.and_then(|r| r.stops.get(&r.stops_by(from).next()?))
            .or_else(|| self.place_in(thing, slot))
    }

    /// Where `body` stands, for [`Slots::place_by`] of `thing`: `None` off the floor its places are on, where a caller
    /// that knows the world's frames says it.
    pub fn asks_by(&self, c: &Controller, body: Id, thing: Id) -> Option<Vec3> {
        let (b, floor) = (c.body(body)?, self.place(thing)?.floor);
        (crate::walk::node_of(b) == floor).then_some(b.pose.position)
    }

    /// Whether `thing` goes from stop to stop ([`Slots::calls`]): one asks for it from a stop ([`Slots::boardable_from`]).
    pub fn has_stops(&self, thing: Id) -> bool {
        self.calling.contains_key(&thing)
    }

    /// #9075: when thing `thing`, moving on a course of its own, next rests at a stop from world time `now`, with a
    /// crossing's time of that stop left ([`Slots::rests_on_course`]): world µs, and the whole seconds until then from
    /// the time it is judged at ([`Slots::judged`]); `None` for one on no course here, or whose course never stops
    /// that long.
    pub fn next_rest(&self, thing: Id, now: Micros) -> Option<(Micros, Micros)> {
        let (t, _) = self.moving.get(&thing)?;
        let now = self.judged(now);
        t.next(now, None, 16)
            .into_iter()
            .map(|stop| (stop.arrives.max(now), stop.leaves))
            .find(|(from, leaves)| leaves.saturating_sub(*from) >= crate::links::boarding::CROSSING)
            .map(|(from, _)| (from, secs_until(from, now)))
    }

    /// #9075: whether thing `thing`, moving on a course of its own, is at rest at `now`: stopped at one of its stops
    /// with [`crate::links::boarding::CROSSING`] of the stop left, as [`Slots::boardable`] asks of its home. `None` for
    /// one on no course here.
    pub fn rests_on_course(&self, thing: Id, now: Micros) -> Option<bool> {
        let (t, _) = self.moving.get(&thing)?;
        Some(matches!(
            t.stopped(self.judged(now)),
            Ok(Some(s)) if s.left >= crate::links::boarding::CROSSING
        ))
    }

    /// `boarding-frame-away` unless `thing`, when it moves on a course, stands at its home at `now`: where its riders
    /// rise from it. The refusal says when it is back there.
    pub fn leavable(&self, thing: Id, now: Micros) -> R<()> {
        let mut r = self.at_home(thing, now, 0);
        if let Err(e) = &mut r
            && !e.detail.contains("next: ")
            && self.holds_away(thing, now)
        {
            let (none, go) = match self.shore_looked(thing) {
                None => ("", String::new()),
                Some((_, to)) => (
                    "; nobody can step ashore here: there is no dry, firm ground within a step of it",
                    to.map_or(String::new(), |[x, z]| {
                        let m = |um: i64| um as f64 / 1e6;
                        format!(
                            "steer it to ({:.1}, {:.1}) m, where there is, or ",
                            m(x),
                            m(z)
                        )
                    }),
                ),
            };
            e.detail.push_str(&format!(
                "{none}; next: {go}send carrier:land, which takes it back there now, then rise"
            ));
        }
        r
    }

    /// Whether `thing`, steered from its home, still stands or is to stand elsewhere before it goes back (#11169): a rider
    /// can send it home sooner.
    fn holds_away(&self, thing: Id, now: Micros) -> bool {
        let Some((t, home)) = self.moving.get(&thing) else {
            return false;
        };
        let now = self.judged(now);
        let last = t.ends().filter(|(_, at)| at == home);
        last.is_some_and(|(station, _)| {
            t.next(now, None, 1)
                .first()
                .is_some_and(|stop| stop.station != station)
        })
    }

    /// `boarding-frame-away` unless a seat of `thing` that moves with its cabin (N14) stands at `now` at the stop nearest
    /// to `from` ([`Slots::at_stop`]) with a crossing's time of it left (a thing with none is not asked): asked before a
    /// form that sits walks a body to it, so nobody is walked to a cabin that is away. The refusal says when the next with
    /// a free place is back at that stop, world µs, so a client can time itself, and its next step is the wait until then
    /// (#9480).
    pub fn boardable_seat(&self, thing: Id, from: Option<Vec3>, now: Micros) -> Result<(), Told> {
        self.boardable_seat_unless(thing, from, now, None, &|_| false)
    }

    /// When the cabin of `thing` that slot `slot` moves with next stands at the stop nearest to `from`
    /// ([`Slots::at_stop`]), `now` or later, with a crossing's time of it left, if it does within [`PLATFORM_WAIT`]: who is
    /// there by then waits for it (#11813). Only on a ride whose cabins come to the platform one after another (a big
    /// wheel): one that stands with all its seats at once and then goes with all of them is asked for again when it stands.
    pub fn cabin_comes(
        &self,
        thing: Id,
        slot: u64,
        from: Option<Vec3>,
        now: Micros,
    ) -> Option<Micros> {
        let now = self.judged(now);
        let of = |r: &Run| next_here(r, from, now, crate::links::boarding::CROSSING);
        let comes = of(self.runs.get(&(thing, slot))?)?;
        let one_by_one =
            (self.runs.range((thing, 0)..=(thing, u64::MAX))).any(|(_, r)| of(r) != Some(comes));
        (one_by_one && comes.saturating_sub(now) <= PLATFORM_WAIT).then_some(comes)
    }

    /// When `body`, walking at `pace` µm a second from where it is now, is by the stand point of the seat `at`: the
    /// straight way there and a quarter more, for the way round what is between.
    fn by_its_stand(
        &self,
        c: &Controller,
        body: Id,
        at: Key,
        pace: i64,
        now: Micros,
    ) -> Option<Micros> {
        let from = c.body(body)?.pose.position;
        let stand = self.place_by(at.0, at.1, self.asks_by(c, body, at.0))?;
        let stand = stand.stand().ok()?;
        let d = [stand.x - from.x, stand.z - from.z].map(i128::from);
        let far = (d[0] * d[0] + d[1] * d[1]).isqrt();
        let takes = far * 1_250_000 / i128::from(pace.max(1));
        Some(now.saturating_add(i64::try_from(takes).ok()?))
    }

    /// Whether the cabin of `slot` of `thing` comes to the platform soon enough for `body`, asked now to sit in it, once
    /// it has walked there at `pace` µm a second ([`Slots::cabin_comes`]).
    pub fn cabin_in_time(
        &self,
        c: &Controller,
        body: Id,
        (thing, slot): (Id, u64),
        pace: i64,
        now: Micros,
    ) -> bool {
        (self.by_its_stand(c, body, (thing, slot), pace, now)).is_some_and(|there| {
            self.cabin_comes(thing, slot, self.asks_by(c, body, thing), there)
                .is_some()
        })
    }

    /// Of the places of `thing` that come to the platform one after another, the free one `body` waits for least once it
    /// has walked there at `pace` µm a second, and of two such the one that stays longer (#11813): the one at the platform
    /// now has left by the time a walk ends. None for a thing with no such places. `taken` as [`Slots::free_unless`] has
    /// it.
    pub fn free_soonest(
        &self,
        c: &Controller,
        body: Id,
        thing: Id,
        pace: i64,
        now: Micros,
        taken: &dyn Fn(u64) -> bool,
    ) -> Option<u64> {
        let from = self.asks_by(c, body, thing);
        (self.runs.range((thing, 0)..=(thing, u64::MAX)))
            .filter(|(key, _)| self.free_spot(**key).is_some() && !taken(key.1))
            .filter(|(key, _)| !self.by_name.contains_key(*key))
            .filter_map(|(key, r)| {
                let there = self.by_its_stand(c, body, *key, pace, now)?;
                let comes = self.cabin_comes(thing, key.1, from, there)?;
                Some((
                    comes,
                    std::cmp::Reverse(boards_until(r, from, comes)),
                    key.1,
                ))
            })
            .min()
            .map(|(.., slot)| slot)
    }

    /// [`Slots::boardable_seat`] asked by `body`, whose own place is free to it, with no place free in each slot `taken`
    /// says is taken ([`Slots::free_unless`]).
    pub fn boardable_seat_unless(
        &self,
        thing: Id,
        from: Option<Vec3>,
        now: Micros,
        body: Option<Id>,
        taken: &dyn Fn(u64) -> bool,
    ) -> Result<(), Told> {
        match self.cabins_away(thing, from, now, body, taken) {
            None => Ok(()),
            Some((words, wait)) => Err(wait_told("boarding-frame-away", words, wait)),
        }
    }

    /// That no cabin of `thing` can be boarded at `now` where one at `from` gets on, in words, and in how many whole
    /// seconds the next with a free place can, when one comes back; `None` while a cabin stands there, full or not, or when
    /// none of its seats moves with a cabin. A cabin whose places are all held, or `taken`, is passed over: a wait for it would end in no
    /// place (#9480). Not so the one `body` itself has a place in: its own place is free to it. With no place free in
    /// any that comes back, the words say that, and no wait.
    pub(super) fn cabins_away(
        &self,
        thing: Id,
        from: Option<Vec3>,
        now: Micros,
        body: Option<Id>,
        taken: &dyn Fn(u64) -> bool,
    ) -> Option<Away> {
        let now = self.judged(now);
        let its_own = |slot| body.is_some_and(|b| self.holders_in(thing, slot).contains(&b));
        let no_place = |slot| (self.full(thing, slot) && !its_own(slot)) || taken(slot);
        let mut back: Option<Micros> = None;
        let (mut any, mut full) = (false, false);
        for ((_, slot), r) in self.runs.range((thing, 0)..=(thing, u64::MAX)) {
            any = true;
            match next_here(r, from, now, crate::links::boarding::CROSSING) {
                Some(at) if at <= now => return None,
                Some(_) if no_place(*slot) => full = true,
                Some(at) => back = Some(back.map_or(at, |b| b.min(at))),
                None => {}
            }
        }
        any.then(|| match back.map(|t| secs_until(t, now)) {
            // #8184: and in how many seconds, as `at_home` says it: the words a Soul waits by.
            Some(s) => (
                format!(
                    "{}: its cabins are away; the next with a free place is back at its stop in {s} s",
                    show(thing)
                ),
                Some(s),
            ),
            None if full => (
                format!(
                    "{}: its cabins are away, and no place in them is free; next: wait until one is free, or ask for another place",
                    show(thing)
                ),
                None,
            ),
            None => (
                format!("{}: no cabin of it stops where it is boarded", show(thing)),
                None,
            ),
        })
    }
}

/// One slot's run (N14): its course in the thing's frame, loaded; and the place at each station where riders get on and
/// off.
#[derive(Clone, Debug)]
pub(super) struct Run {
    pub(super) course: crate::courses::Course,
    pub(super) table: crate::courses::Table,
    pub(super) stops: BTreeMap<usize, PlaceAt>,
}

impl Run {
    /// The stops where one who stands at `from` (their floor's frame, µm) gets on: those whose stand point, at its
    /// floor's height ([`PlaceAt::walk_end`]: a lift stops above itself), is nearest to it, ties by the course's order;
    /// every stop for a `from` nobody knows (#12107).
    fn stops_by(&self, from: Option<Vec3>) -> impl Iterator<Item = usize> + '_ {
        let near = from.and_then(|from| {
            (self.stops.values())
                .filter_map(|p| p.walk_end().ok())
                .min_by_key(|s| off(*s, from))
        });
        // (round a ring the stand point is one, to the rounding of its turn)
        let at = move |p: &PlaceAt| match near {
            Some(n) => p.walk_end().is_ok_and(|s| off(s, n) <= 100),
            None => true,
        };
        (self.stops.iter()).filter_map(move |(i, p)| at(p).then_some(*i))
    }
}

/// The square of the distance from `a` to `b`, µm².
pub(super) fn off(a: Vec3, b: Vec3) -> i128 {
    let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
    d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)
}

/// When run `r` next stands with `left` of its stop to spare where one at `from` gets on ([`Run::stops_by`]): `now` when
/// it does now.
pub(super) fn next_here(r: &Run, from: Option<Vec3>, now: Micros, left: Micros) -> Option<Micros> {
    next_stand(r, from, now, left).map(|(at, _)| at)
}

/// [`next_here`], and until when it stands there.
fn next_stand(r: &Run, from: Option<Vec3>, now: Micros, left: Micros) -> Option<(Micros, Micros)> {
    r.stops_by(from)
        .filter_map(|station| {
            r.table
                .next(now, Some(station), 2)
                .into_iter()
                .map(|stop| (stop.arrives.max(now), stop.leaves))
                .find(|(from, leaves)| leaves.saturating_sub(*from) >= left)
        })
        .min()
}

/// Until when run `r`, standing at `now` where one at `from` gets on, can be boarded there: over the next such stop too,
/// where it goes from one straight to another (the two gondolas a big wheel has at its platform).
fn boards_until(r: &Run, from: Option<Vec3>, now: Micros) -> Micros {
    use crate::links::boarding::CROSSING;
    let mut until = now;
    for _ in &r.stops {
        match next_stand(r, from, until, CROSSING) {
            Some((from, leaves)) if from.saturating_sub(until) <= 5 * CROSSING => until = leaves,
            _ => break,
        }
    }
    until
}

/// How long at most one stands at a ride's platform for its cabin (#11813), µs: four minutes, a big wheel's whole round.
pub const PLATFORM_WAIT: Micros = 240_000_000;

/// When the moving thing on `t` next stands at `home` (µm) with `left` of its stop to spare, world µs (now while it
/// does): at any station of its course that is its home (its own loop's first; a steered course's last, where it
/// stands for good).
fn home_back(t: &crate::courses::Table, home: Vec3, now: Micros, left: Micros) -> Option<Micros> {
    let homes: std::collections::BTreeSet<usize> = t
        .legs
        .iter()
        .filter(|l| l.from == home)
        .filter_map(|l| l.stop)
        .collect();
    homes
        .into_iter()
        .filter_map(|i| {
            t.next(now, Some(i), 2)
                .into_iter()
                .map(|stop| (stop.arrives.max(now), stop.leaves))
                .find(|(from, leaves)| leaves.saturating_sub(*from) >= left)
                .map(|(from, _)| from)
        })
        .min()
}

/// That thing `thing`, which goes from stop to stop (`line`) on `t` and was last put down at `home`, cannot be got on or
/// off at `now` with `left` of its stop to spare, in words that name its next stop, and in how many whole seconds it
/// stands there; `None` while it can (#10182).
fn off_its_call(
    thing: Id,
    line: &Calling,
    (t, home): (&crate::courses::Table, Vec3),
    now: Micros,
    left: Micros,
) -> Option<Away> {
    let put = line.to.is_none() && t.at(now).is_ok_and(|(p, v)| p == home && v == Vec3::ZERO);
    let stopped = t.stopped(now).ok().flatten();
    // Whoever gets off needs no time of its stop left: it waits for them. Nobody new gets on once its wait is over.
    let shut = left > 0 && line.shuts.is_some_and(|at| now >= at);
    let open = match stopped {
        Some(s) => s.left >= left.max(LEAVING) && !shut,
        // It stands between two stops: its riders may get off there, nobody gets on.
        None => left == 0,
    };
    if put && (open || line.stays && stopped.is_some()) {
        return None;
    }
    if line.stays && stopped.is_some() {
        let words = format!(
            "{} is just coming to a stand at its stop; next: ask again",
            show(thing)
        );
        return Some((words, Some(1)));
    }
    let next = t.next(now, None, 2);
    let comes = next.iter().find(|s| s.arrives > now).or(next.first());
    let stop = |k: usize| {
        let found = line.stops.iter().find(|(station, ..)| *station == k);
        found.map_or(String::new(), |(_, stop, _)| format!(", {},", show(*stop)))
    };
    let how = if stopped.is_some() {
        "is leaving its stop"
    } else {
        "is on its way"
    };
    let held = if stopped.is_none() && held(t) {
        HELD
    } else {
        ""
    };
    Some(match comes {
        Some(c) => {
            let at = c.arrives.max(now);
            let s = secs_until(at, now);
            let words = format!(
                "{} {how}; it stands at its next stop{} in {s} s{held}",
                show(thing),
                stop(c.station)
            );
            (words, Some(s.max(1)))
        }
        None => (format!("{} {how}", show(thing)), None),
    })
}

/// Whether a thing on `t` is kept standing, or brakes for it, by what is before it or by who gets on or off.
pub(super) fn held(t: &crate::courses::Table) -> bool {
    t.clock.is_some_and(|c| c.to == 0)
}

/// What is said then of the times of its next stops.
pub(super) const HELD: &str = " at the soonest: it stands now for somebody or something, and is later by as long as that lasts";

/// The words a refusal adds for a run away from the stop where one at `from` gets on: in how many seconds it is back
/// there, the words a Soul waits by (#8184). Never the world's clock itself: nobody who reads a refusal can tell the time
/// by it (#11937).
pub(super) fn back(r: &Run, from: Option<Vec3>, now: Micros) -> String {
    next_here(r, from, now, crate::links::boarding::CROSSING).map_or(String::new(), |t| {
        format!("; back at its stop in {} s", secs_until(t, now))
    })
}

/// That a ride is not where it was asked for, in words, and in how many whole seconds it is, where its course says.
pub(super) type Away = (String, Option<Micros>);

/// The refusal `name` of one a ride is away from, saying `words`: with `wait` whole seconds until the ride is back, its
/// next step is that wait, in its words and as the fact (#9480), both from the one number. With none known there is no
/// number and no step.
pub fn wait_told(name: &'static str, words: String, wait: Option<Micros>) -> Told {
    let Some(s) = wait.and_then(|s| u64::try_from(s).ok()) else {
        let detail = words;
        return Refusal { name, detail }.into();
    };
    let detail = format!("{words}; next: wait {s} s, then ask again");
    Told {
        next: Some(Box::new(replica::intents::NextStep::Wait { s })),
        ..Told::from(Refusal { name, detail })
    }
}

/// Whole seconds from `now` until `t`, rounded up: a wait of that long reaches it.
pub(super) fn secs_until(t: Micros, now: Micros) -> Micros {
    ((t - now).max(0) + 999_999) / 1_000_000
}

pub(super) fn lit(s: &'static str) -> Name {
    Name::new(s).unwrap_or_else(|| unreachable!("a literal name"))
}
