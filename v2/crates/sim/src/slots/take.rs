//! A place taken: the hold a body gets on it, and the holds read again from a checkpoint.

use super::*;

impl Slots {
    /// Commits one tick's requests at `now`, in the stable order (body id, then seat), whatever order they came in.
    /// Each is reserved and its move started, or refused by name: `place-unknown`, `place-taken` (naming the holder, or
    /// every holder when a request naming only the thing finds no slot free),
    /// `place-already-held` (the body holds another), `place-out-of-reach`, or the move's own refusals (B2).
    #[allow(clippy::too_many_arguments)]
    pub fn commit(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        floors: &dyn crate::mover::Floors,
        requests: &[Request],
        now: Micros,
    ) -> Vec<(Id, R<Instance>)> {
        let mut order: Vec<&Request> = requests.iter().collect();
        order.sort_by_key(|r| (r.body, r.thing, r.slot));
        order
            .into_iter()
            .map(|r| (r.body, self.take(c, due, mint, moves, geo, floors, r, now)))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn take(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        floors: &dyn crate::mover::Floors,
        r: &Request,
        now: Micros,
    ) -> R<Instance> {
        self.at_home(r.thing, now, crate::links::boarding::CROSSING)?;
        self.at_rest(r.thing)?;
        let stands = self.asks_by(c, r.body, r.thing);
        let slot = match r.slot {
            Some(s) => s,
            // A slot whose cabin is not where the body gets on is not free to take now (N14).
            None => match self.free_unless(c, r.body, r.thing, &|s| {
                !self.at_stop(r.thing, s, stands, now)
            }) {
                Some(s) => s,
                None if self.place(r.thing).is_none() => return Err(place_unknown(r.thing, None)),
                // A slot is free but its cabin is away: say when the next is back.
                None if self.free(c, r.body, r.thing).is_some() => {
                    // A sit under way answers in words alone.
                    if let Some((words, _)) =
                        self.cabins_away(r.thing, stands, now, Some(r.body), &|_| false)
                    {
                        return refuse("boarding-frame-away", words);
                    }
                    return refuse("boarding-frame-away", show(r.thing));
                }
                None => {
                    if let Some(e) = self.ground_refused(r.body, r.thing, None) {
                        return Err(e);
                    }
                    if let Some(e) = self.only_by_name(r.thing) {
                        return Err(e);
                    }
                    let by: Vec<String> = self.holders(r.thing).into_iter().map(show).collect();
                    return refuse(
                        "place-taken",
                        format!("{}: held by {}", show(r.thing), by.join(", ")),
                    );
                }
            },
        };
        let key = (r.thing, slot);
        let Some(at) = self.places.get(&key) else {
            let slot = self.place(r.thing).map(|_| slot);
            return Err(place_unknown(r.thing, slot));
        };
        if let Some(e) = self.ground_refused(r.body, r.thing, Some(slot)) {
            return Err(e);
        }
        if r.stance == Stance::Lie {
            self.may_lie(r.body, r.thing, Some(slot))?;
        }
        // A body handed in standing into a slot of several places takes the free one nearest it (#5883), the place its
        // walk aimed at; every other the lowest free place, as before. #8492: of the places that take it
        // ([`Slots::takes`]), as its walk was aimed; where none does, the place it would have taken, refused below.
        // Judged where the seat stands now: a slot that moves with its cabin at the stop where the body gets on, as
        // `can_rise` judges it below (its refusals by name come there, after `place-taken`).
        let here = match self.stop_now(key, stands, now, crate::links::boarding::CROSSING) {
            Ok(Some((p, true))) => p,
            _ => at,
        };
        let pick = |ok: &dyn Fn(u32) -> bool| {
            if r.stance == Stance::Stand && here.most() > 1 {
                self.nearest_free_spot(key, here, c, r.body, ok)
            } else {
                // Its ground was asked of above.
                self.unheld_spot(key, ok)
            }
        };
        let spot = if here.most() > 1 {
            pick(&self.taking(c, floors, here, r.stance, r.body))
        } else {
            None
        }
        .or_else(|| pick(&|_| true));
        let Some(spot) = spot else {
            let by: Vec<String> = self
                .holders_in(r.thing, slot)
                .into_iter()
                .map(show)
                .collect();
            return refuse(
                "place-taken",
                format!("{}: held by {}", show(r.thing), by.join(", ")),
            );
        };
        // A body seated in another place of this same thing moves over to it (#7265: a passenger taking the helm of the
        // boat it sits in): it never stands up in between, so it never leaves the thing. Only from a finished sit, and
        // never from or to a seat that moves with its cabin (N14), and only in the posture it holds (#7272); a body
        // still lowering or rising, or held by another thing, is refused as before.
        let over = match self.by_body.get(&r.body) {
            Some(&t)
                if t.0 == r.thing
                    && t.1 != slot
                    && !self.runs.contains_key(&(r.thing, slot))
                    && self.seated_in(r.body) == Some(seat_of(t))
                    && self.held.get(&t).map(|h| h.stance) == Some(r.stance) =>
            {
                Some(t)
            }
            Some(t) => {
                return refuse(
                    "place-already-held",
                    format!("{} holds {}", show(r.body), show(t.0)),
                );
            }
            None => None,
        };
        // A slot that moves with its cabin is boarded where it stands at the stop nearest to the body, where that was
        // walked to, and measured there (N14, #12107).
        let at = match self.stop_now(key, stands, now, crate::links::boarding::CROSSING)? {
            Some((_, false)) => {
                return refuse(
                    "boarding-frame-away",
                    format!(
                        "{} slot {slot}: its cabin stands at another stop{}",
                        show(r.thing),
                        self.runs.get(&key).map_or(String::new(), |run| back(
                            run,
                            stands,
                            self.judged(now)
                        ))
                    ),
                );
            }
            Some((p, true)) => p,
            None => at,
        };
        let reach = self.own_reach(r.body);
        // A place with a line of holds is climbed to from its floor (#7373): its lowest hold is what the body reaches
        // from there. From anywhere else (another frame) it is handed in as any place is, and its own height counts.
        let held_line = self.holds_of(r.thing, slot).to_vec();
        let climb = Self::hold_climb(c, at, spot, r.body, &held_line)?;
        check_place_reach(
            r.thing,
            at.place.height,
            if climb.is_some() { &held_line } else { &[] },
            reach,
        )?;
        // A body never sits where it cannot rise (#1960): somewhere within its reach out of the seat must hold it.
        let build = c.build(r.body).ok_or_else(|| Refusal {
            name: "body-missing",
            detail: show(r.body),
        })?;
        if let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor))
            && !self.can_rise(floors, floor, at, spot, r.stance, r.body, build)?
        {
            return refuse(
                "place-no-stand-point",
                format!(
                    "{}: nowhere to stand on rising within {} µm of its stand point",
                    show(r.thing),
                    rise_bound(build)
                ),
            );
        }
        if let Some(from) = over {
            let at = at.clone();
            return self.move_over(c, due, mint, moves, geo, floors, r, &at, from, spot, now);
        }
        // A sit whose way is taken is refused (P4e R1): a body standing still on the seat's floor within LANDING_ROOM
        // of the line from where this one stands to its place in the seat. One moving across that line (a walk, a
        // glide or a carry in progress) makes it wait: refused `place-way-crossing`, which the caller holds and asks
        // again the next tick (main's decision, 28 Nov). Nothing is reserved and no move starts. A sit the move's own
        // reach refuses is left to it (`out-of-reach`, below), never held or refused for the way (review of #5409).
        // Boarding a seat that moves with its cabin, at its stop, is never judged for the way: riders board together
        // (main, 28 Nov).
        let beyond = geo
            .distance(r.body, &r.mv.effector, None, r.thing, &r.mv.contact)
            .is_some_and(|d| d > r.mv.reach);
        let boarding = self.runs.contains_key(&(r.thing, slot));
        if let Some(w) = (!beyond && !boarding)
            .then(|| way_taken(c, at, spot, r.body))
            .flatten()
        {
            return Err(way_refusal(r.thing, w));
        }
        // A body handed in to a place above or below it (#5695, #11089) goes up or down with its glide at a walk's
        // climb at most: the move's start-up, and so its contact and the hand-in, waits as long as that takes. A seat
        // that moves with its cabin is got into at its stop's height, as before.
        let rise = (r.stance == Stance::Stand || !boarding)
            .then(|| Self::raised(c, at, spot, r.body, r.stance))
            .flatten();
        let bend = rise.and_then(|(top, _)| self.bend(c, floors, at, spot, r.body, top));
        // A line of holds is climbed from where the body stands on the place's floor, through each hold, to its place
        // (#7373): the start-up lasts as long as that climb takes.
        // A sit's glide onto its place across its floor over the start-up ([`Slots::glide_on`]) keeps to a walk at its
        // fastest as a step off does (#9035): a start-up too short for it waits as long as that glide takes, in whole
        // ticks, as a climb's does, so its contact is a tick's.
        let across = || {
            let b = c.body(r.body)?;
            let d = at.facing.rotate(at.spot(spot)).ok()?;
            let len = plan_between(
                b.pose.position,
                Vec3::new(at.point.x + d.x, 0, at.point.z + d.z),
            );
            (b.pose.frame.node == at.floor && len >= STEP_OFF_MIN)
                .then(|| whole_ticks(walk_glide_time(len)))
        };
        let paced = climb
            .as_ref()
            .map(|(pts, _)| holds::up_time(pts))
            .or_else(|| {
                rise.map(|(top, y)| climb_glide((top - y).abs()))
                    .max(across())
                    .max(bend.as_ref().map(|(from, line)| line_glide(*from, line)))
            })
            .filter(|&least| r.mv.phases.first().is_some_and(|p| p.length < least))
            .map(|least| {
                let mut mv = r.mv.clone();
                mv.phases[0].length = least;
                mv
            });
        let mv = paced.as_ref().unwrap_or(r.mv);
        // A place that runs is one to be in before it goes on: whoever would still be on the way in would be handed in
        // where it no longer is (#11280). They wait for its next stop that lasts as long as the way in; where none does,
        // it is boarded as any other.
        if let Some(run) = self.runs.get(&key) {
            let (from, way) = (self.judged(now), mv.phases.first().map_or(0, |p| p.length));
            let way = way.max(crate::links::boarding::CROSSING);
            if let Some(t) = next_here(run, stands, from, way).filter(|t| *t > from) {
                let s = secs_until(t, from);
                let words = format!(
                    "{} slot {slot}: it leaves its stop before you are in it; back at its stop in {s} s",
                    show(r.thing)
                );
                return Err(wait_told("boarding-frame-away", words, Some(s)).refusal);
            }
        }
        let instance = match moves.start(c, due, mint, geo, r.body, mv, r.thing, now) {
            Err(e) if beyond && e.name == "out-of-reach" => {
                return Err(seat_out_of_reach(c, geo, at, spot, r.body, e));
            }
            started => started?,
        };
        // A sit begins facing the way the seat faces (P4d D3): the world turns it at once, the page eases it.
        if r.stance == Stance::Sit
            && let Some(d) = moves.driver(instance)
        {
            c.face_now(r.body, d, at.sat_facing()?)?;
        }
        let from = match &climb {
            Some((pts, to)) => self.climb_on(c, moves, at, r, pts, *to, instance, now),
            None => {
                let via = bend.map_or_else(Vec::new, |(_, mut line)| {
                    line.pop();
                    line
                });
                self.glide_on(c, moves, floors, at, spot, r.body, rise, via, instance, now)
            }
        };
        let key = (r.thing, slot, spot);
        self.held.insert(
            key,
            Hold {
                body: r.body,
                stance: r.stance,
                state: State::Lowering {
                    instance,
                    in_slot: false,
                    from,
                    over: None,
                },
            },
        );
        self.by_body.insert(r.body, key);
        self.changed.push(key.0);
        Ok(instance)
    }

    /// The bodies in a slot, with the seat's thing and the stance: those whose sit has handed them over (seated, or
    /// in the slot with the sit still finishing). What a restart seats again (K18c, #3176).
    pub fn seated(&self) -> Vec<(Id, Id, Stance)> {
        self.held
            .iter()
            .filter(|(_, h)| {
                matches!(
                    h.state,
                    State::Seated(_) | State::Lowering { in_slot: true, .. }
                )
            })
            .map(|(k, h)| (h.body, k.0, h.stance))
            .collect()
    }

    /// Where `body` stood when the world began gliding it onto the seat its sit holds (P4d), while it has not reached
    /// contact: a sit's reach is measured from there, as before the glide, since the world carries the body the rest
    /// of the way.
    pub fn sit_from(&self, body: Id) -> Option<Vec3> {
        match self.held.get(self.by_body.get(&body)?)?.state {
            State::Lowering {
                in_slot: false,
                from,
                ..
            } => from,
            _ => None,
        }
    }

    /// The pose `body` will have in the place it is on its way into, while it is not in it yet (#9747): that place is
    /// taken, so nothing may be stood against it meanwhile.
    pub fn going_into(&self, body: Id) -> Option<Pose> {
        let key = *self.by_body.get(&body)?;
        let State::Lowering { in_slot: false, .. } = self.held.get(&key)?.state else {
            return None;
        };
        let at = self.places.get(&seat_of(key))?;
        Some(Pose {
            frame: Frame {
                node: key.0,
                slot: Some(key.1),
            },
            position: at.spot(key.2),
            orientation: at.turn(key.2).ok()?,
            support: Support::Slot,
        })
    }

    /// The stance `body` holds its seat in, whether it is lowering, seated or rising: what a checkpoint keeps of a body
    /// in a slot.
    pub fn stance(&self, body: Id) -> Option<Stance> {
        self.held.get(self.by_body.get(&body)?).map(|h| h.stance)
    }

    /// Where in its seat `body` is held (E16): the seat's thing, slot and place; place 0 is the slot's point.
    pub fn spot_of(&self, body: Id) -> Option<(Id, u64, u32)> {
        self.by_body.get(&body).copied()
    }

    /// A restart (K18c, #3176): `body`, standing on the floor, is handed back into the seat of `thing` in `slot` (its
    /// lowest when none is named) at `at`, held there in `stance` by a driver with no timer, as a sit that finished
    /// leaves it. The hold is this table's again, so a rise or another sit sees the seat taken. In a slot of several
    /// places (E16) it is the place at `was`, the body's position in the slot's frame as the checkpoint had it, so a
    /// restart never moves a body to another place; the free place nearest `was` only when that one is gone or taken,
    /// and the lowest free place when no position was kept. `place-unknown`, `place-taken` or `place-already-held` as
    /// for a sit.
    ///
    /// A `was` that is no place's is a move over the restart cut (#7265): the body is held in `from`, the place it
    /// was held in as the log kept it ([`Slots::held_off_spot`]), where the log had it, and glides back to that
    /// place's spot, as a move over given back does; never moved at once, never into a place it did not hold. With no
    /// `from` kept, the slot's only place; in a slot of several, never a guess: refused `place-unkept`. When a body
    /// stands in that way back, it stays where the log had it, seated in that place, and the reason is returned
    /// (`place-way-taken` or `place-way-crossing`, as a move over is refused).
    #[allow(clippy::too_many_arguments)]
    pub fn restore(
        &mut self,
        c: &mut Controller,
        body: Id,
        (thing, slot): (Id, Option<u64>),
        was: Option<Vec3>,
        from: Option<u32>,
        stance: Stance,
        at: Micros,
    ) -> R<Option<Refusal>> {
        let place = match slot {
            Some(s) => self.place_in(thing, s),
            None => self.place(thing),
        };
        let Some(place) = place else {
            let slot = slot.filter(|_| self.place(thing).is_some());
            return Err(place_unknown(thing, slot));
        };
        let n = place.place.slot;
        let free = |k: u32| !self.held.contains_key(&(thing, n, k));
        let mid = was.filter(|&p| (0..place.most()).all(|k| place.spot(k) != p));
        let own = match (mid, was) {
            // The place it was held in, and only that one: kept, or the slot's only place.
            (Some(_), _) => {
                let kept = from.or((place.most() == 1).then_some(0));
                let Some(k) = kept.filter(|&k| k < place.most()) else {
                    return refuse(
                        "place-unkept",
                        format!(
                            "{} slot {n}: which of its places {} was held in is not kept",
                            show(thing),
                            show(body)
                        ),
                    );
                };
                Some(k).filter(|&k| free(k))
            }
            // Its own place, else the free one nearest where it was.
            (None, Some(p)) => (0..place.most())
                .filter(|&k| free(k))
                .min_by_key(|&k| far_between(place.spot(k), p)),
            (None, None) => None,
        };
        let own = match mid {
            Some(_) => own,
            // Its seat is its own though nobody could stand at it now (#8794).
            None => own.or_else(|| self.unheld_spot((thing, n), &|_| true)),
        };
        let Some(spot) = own else {
            let by: Vec<String> = self.holders_in(thing, n).into_iter().map(show).collect();
            return refuse(
                "place-taken",
                format!("{}: held by {}", show(thing), by.join(", ")),
            );
        };
        if self.by_body.contains_key(&body) {
            return refuse("place-already-held", show(body));
        }
        let to = place.spot(spot);
        let on_floor = |v: Vec3| {
            place
                .facing
                .rotate(v)
                .ok()
                .and_then(|o| place.point.plus(o).ok())
                .map(|w| [w.x, w.z])
        };
        let blocked = match mid.and_then(on_floor).zip(on_floor(to)) {
            Some((a, b)) => self.in_the_way(c, place.floor, a, b, body),
            None => None,
        };
        let turn = place.turn(spot)?;
        let key = (thing, n, spot);
        let d = c.claim(body, &seated_shape())?;
        hand_in(c, place, key, body, d, at)?;
        if let Some(p) = mid {
            let frame = Frame {
                node: thing,
                slot: Some(n),
            };
            c.slot_over(body, d, frame, p, turn, at)?;
            if blocked.is_none() {
                c.glide(
                    body,
                    crate::controller::Glide {
                        to,
                        from_at: at,
                        by: at.saturating_add(step_off_time(plan_between(to, p))),
                        land: None,
                    },
                )?;
            }
        }
        c.set(body, d, Part::Stance(stance))?;
        self.held.insert(
            key,
            Hold {
                body,
                stance,
                state: State::Seated(Some(d)),
            },
        );
        self.by_body.insert(body, key);
        self.changed.push(key.0);
        Ok(blocked.map(|w| way_refusal(thing, w)))
    }

    /// A restart's way out for `body`, sitting or standing, just handed back into its place ([`Slots::restore`]) where
    /// its rise cannot let it out ([`Slots::can_rise`]: no rise point by a way out, no climb out): a place an older
    /// build handed it into, which no hand-in admits now (#8451), or one whose floor was cut since. Left there, the
    /// restart would hand it back the same way on every start, held for good. Its rise already takes every climb out
    /// the world has, so what is left is the restart's own last resort for a body it finds where it may not stand
    /// ([`Slots::resume`]'s [`Resumed::Nearest`]): the floor's nearest point within [`CLIMB_BOUND`] of its place (a
    /// climb out's own bound, so it is never carried far over water or its thing), off any sealed pocket and where no
    /// body stands (`taken`), whose straight line from the body's place is a way out (over water, wading ground or its
    /// thing's own boxes, never through another cut), its height off by more than a step where a climb out would refuse
    /// it. There it is handed onto its floor at its place, its height kept, let go of its place, and carried by the
    /// world down to that point at a walk's pace ([`step_down_track`]), never set down at once, never through geometry.
    /// Nothing is changed unless all of that is: a carry refused part way hands it back into its place as the restore
    /// left it. With no such point, or a carry refused, it stays held and is refused by name, `place-no-way-out`, for
    /// its restart to say. `Rises` for a body whose rise lets it out, or one held in no place, or still moving into or
    /// out of one.
    pub fn let_out_restored(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        taken: &dyn Fn(Vec3) -> bool,
        now: Micros,
    ) -> R<LetOut> {
        let Some(&key) = self.by_body.get(&body) else {
            return Ok(LetOut::Rises);
        };
        let Some(Hold {
            stance,
            state: State::Seated(driver),
            ..
        }) = self.held.get(&key).copied()
        else {
            return Ok(LetOut::Rises);
        };
        let Some(at) = self.places.get(&seat_of(key)).cloned() else {
            return Ok(LetOut::Rises);
        };
        let Some(build) = c.build(body) else {
            return Ok(LetOut::Rises);
        };
        let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor)) else {
            return Ok(LetOut::Rises);
        };
        if self.can_rise(floors, floor, &at, key.2, stance, body, build)? {
            return Ok(LetOut::Rises);
        }
        // From its own place in the seat (E16), as its rise would start.
        let mut here = at.clone();
        if let Ok(o) = at.facing.rotate(at.spot(key.2)) {
            here.point.x += o.x;
            here.point.z += o.z;
        }
        let ground = OnFloor {
            floor,
            floors,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        let own = self
            .footprints
            .get(&at.thing)
            .map_or(&[][..], Vec::as_slice);
        let cl = Climb::of(&ground, &here, own, &|_| false, build);
        let frame = Frame {
            node: at.floor,
            slot: None,
        };
        let base = Vec3::new(here.point.x, at.point.y - at.place.height, here.point.z);
        let placed = |p: Vec3| floor.place_built(body, frame, p, at.facing, build).ok();
        // Within a climb out's bound of its place, as a climb out lands: never carried far over water or its thing.
        let within = |p: Vec3| {
            let (dx, dz) = (i128::from(p.x - base.x), i128::from(p.z - base.z));
            dx * dx + dz * dz <= i128::from(CLIMB_BOUND) * i128::from(CLIMB_BOUND)
        };
        let out = floor
            .nearest_within(base, CLIMB_BOUND, &|p| {
                within(p)
                    && !floors.sealed(at.floor, p, build)
                    && placed(p)
                        .is_some_and(|m| !taken(m.pose.position) && cl.way_out(m.pose.position))
            })
            .and_then(|(_, p)| placed(p));
        let held = |why: String| {
            Ok(LetOut::Held(Refusal {
                name: NO_WAY_OUT,
                detail: format!("{}: {why}; held there", show(at.thing)),
            }))
        };
        let (Some(to), Some(d)) = (out, driver) else {
            return held(format!(
                "no rise, no climb out and no straight way out to its floor within {CLIMB_BOUND} µm of {}'s place",
                show(body)
            ));
        };
        let mut from = to;
        from.pose.position = here.point;
        let track = step_down_track(
            at.floor,
            here.point,
            cl.first_on(to.pose.position),
            to.pose.position,
        );
        // Nothing is changed unless all of it is: handed out, its seated driver ended and its carry begun, or, should
        // the driver's end or the carry be refused, handed back into its place as the restore left it, still held.
        c.stand(body, d, from, now)?;
        let released = c.release(body, d);
        let carried = match &released {
            Ok(()) => c.carry_out(body, track),
            Err(e) => Err(e.clone()),
        };
        if let Err(e) = carried {
            let back = match released {
                Ok(()) => c.claim(body, &seated_shape())?,
                Err(_) => d,
            };
            hand_in(c, &at, key, body, back, now)?;
            c.set(body, back, Part::Stance(stance))?;
            self.held.insert(
                key,
                Hold {
                    body,
                    stance,
                    state: State::Seated(Some(back)),
                },
            );
            return held(format!(
                "its way out to its floor could not be taken ({}: {})",
                e.name, e.detail
            ));
        }
        self.release_body(body);
        Ok(LetOut::SetDown(to.pose.position))
    }

    /// The place of the slot its pose's frame names that `body`, at `position` in that frame, is held in while away
    /// from that place's spot (#7265): the place a move over moves from until its contact, or the place a seated body
    /// glides to (back from a move over cut, or after a restart). The fact a restart needs to hand it back there, as
    /// its log row keeps it; `None` for a body at its place's spot or in no seat.
    pub fn held_off_spot(&self, body: Id, position: Vec3) -> Option<u32> {
        let key = *self.by_body.get(&body)?;
        match self.held.get(&key)?.state {
            State::Lowering {
                over: Some(left), ..
            } => Some(left.2),
            State::Seated(_) => {
                let at = self.places.get(&seat_of(key))?;
                (at.spot(key.2) != position).then_some(key.2)
            }
            _ => None,
        }
    }
}
