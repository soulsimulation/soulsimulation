//! Where a body stands when it leaves its place, and the way out to it.

use super::*;

/// How a rise is looked for ([`Slots::stand_keeping`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// The body is handed out.
    Out,
    /// Nothing is moved: only whether there is a way out (#7472).
    Ask,
    /// Nothing is moved: whom the way the body would take now passes too near (#12300).
    Passes,
}

/// A body that waits to get up, as others stand in its way (#12300).
#[derive(Clone, Debug)]
pub(crate) struct ShutIn {
    /// It waits no longer than this.
    until: Micros,
    /// When its way is looked at again.
    next: Micros,
    /// Asked again since the last tick: one that is not waits no more.
    asked: bool,
    /// The way it would take now, on its floor.
    pub(crate) line: (Vec3, Vec3),
    /// Who is still to be asked to make room, the last first, and all who were at this look.
    pub(crate) ask: Vec<Id>,
    pub(crate) seen: BTreeSet<Id>,
    /// Whether anybody makes room, or walks there, since this look.
    pub(crate) moving: bool,
    /// Nobody can: it gets up as it is.
    pub(crate) given_up: bool,
}

/// How often the way of a body that waits to get up is looked at again, µs.
const LOOK_AGAIN: Micros = 250_000;

impl Slots {
    /// Whether `body`, asked to get up, waits in its place for now: the way it would take passes somebody on the floor nearer
    /// than two bodies' room, and they can still make room (#12300, [`crate::unstick::Ladder::room_to_rise`]). Nothing
    /// stops the world's own move of it, so it would go through them. It waits at most as long as a walker does before
    /// those in its way are stepped aside ([`crate::unstick::MAKE_WAY`]), and not at all when none of them can; then it gets
    /// up as it is. Asked each tick until it is false.
    pub fn waits_for_room(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        now: Micros,
    ) -> bool {
        if let Some(w) = self.shut_in.get_mut(&body) {
            w.asked = true;
            if w.given_up || now >= w.until {
                w.given_up = true;
                return false;
            }
            if now < w.next {
                return true;
            }
        }
        let Some((line, by)) = self.passes(c, floors, body, now) else {
            self.shut_in.remove(&body);
            return false;
        };
        let until = self
            .shut_in
            .get(&body)
            .map_or(now.saturating_add(crate::unstick::MAKE_WAY), |w| w.until);
        let w = ShutIn {
            until,
            next: now.saturating_add(LOOK_AGAIN),
            asked: true,
            line,
            seen: by.iter().copied().collect(),
            ask: by,
            moving: false,
            given_up: false,
        };
        self.shut_in.insert(body, w);
        true
    }

    /// Who waits to get up, and was asked to since the last call.
    pub(crate) fn shut_in(&mut self) -> &mut BTreeMap<Id, ShutIn> {
        self.shut_in
            .retain(|_, w| std::mem::replace(&mut w.asked, false));
        &mut self.shut_in
    }

    /// The way `body` would take out of its place now, and who stands or walks too near to it, the nearest first; none when
    /// nobody does, or it is in no place, or not at rest in it.
    fn passes(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        now: Micros,
    ) -> Option<((Vec3, Vec3), Vec<Id>)> {
        let key = *self.by_body.get(&body)?;
        if !matches!(self.held.get(&key)?.state, State::Seated(_))
            || self.runs.contains_key(&seat_of(key))
        {
            return None;
        }
        let at = self.places.get(&seat_of(key))?.clone();
        // Most get up with nobody about: no way is looked for.
        let reach = 2 * crate::controller::LANDING_ROOM + CLIMB_BOUND;
        on_floor_near(c, &at, body, at.point, reach).next()?;
        self.passed = None;
        self.stand_spaced(c, &at, floors, body, 0, now, true, Look::Passes)
            .ok()?;
        self.passed.take()
    }

    /// Hands `body` from its seat `at` onto the floor under `driver`, standing: at the stand point or the first point
    /// out from it ([`rise_point`]); else it climbs out ([`climb_point`], E11d): handed onto the floor's frame at the
    /// seat's point and carried by the world at walking speed in a straight line to the floor, never appearing there
    /// ([`ClimbOut`]). `off-surface` when there is no floor within [`CLIMB_BOUND`] by a way out: the body stays seated.
    /// With `step_off` (a rise's contact), a body rising at the stand point is put on its feet where it sat and glided
    /// there in a straight line over [`step_off_time`], eased ([`Controller::glide`]): standing up is a step off the seat,
    /// never a jump to the stand point. Without it (a claim that took the legs), it stands there at once. A body that
    /// sat (not lay) stands facing the way the seat faces (P4d D5), under `driver`. A body that stood in its slot (a
    /// lectern, a stage, a phone box: #5669) is carried from the slot's point, its height kept, along a way out at
    /// walking speed ([`step_down_track`]), with or without `step_off`; with no way out along its step it climbs out by
    /// the same carry, else stays, refused `off-surface`. It is never set down at the floor's height or at the stand
    /// point at once.
    ///
    /// A rise keeps the two classes' distance apart from the bodies near it where it can (#6718). Where no point by a
    /// way out is that far from every body (a crowd round the seat, all rising at once), it keeps at most two standard
    /// bodies' distance apart, and failing that [`crate::controller::LANDING_ROOM`], never landing on a body: a body
    /// allowed to sit is never kept seated by a crowd's spacing (#7469).
    /// Where another body is what keeps it there (a landing with room for one), the refusal names it and says what to do
    /// next.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn stand(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        body: Id,
        driver: Driver,
        now: Micros,
        step_off: bool,
    ) -> R<HandOff> {
        self.stand_spaced(c, at, floors, body, driver, now, step_off, Look::Out)?
            .ok_or_else(|| Refusal {
                name: "body-missing",
                detail: show(body),
            })
    }

    /// Whether `body`, held standing in a place of a thing, has a way out now by [`Slots::stand`]'s own search (the
    /// stand point, the nearest clear point out, a climb out), asked without moving anything (#7472): its refusal
    /// (`off-surface`, naming a body standing where it would rise) when every exit spot is taken by bodies or solids.
    /// `Ok` for a body held in no place, or seated: their rise is as before.
    pub fn way_out(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        now: Micros,
    ) -> R<()> {
        let Some(&key) = self.by_body.get(&body) else {
            return Ok(());
        };
        let Some(hold) = self.held.get(&key).copied() else {
            return Ok(());
        };
        if hold.stance != Stance::Stand || !matches!(hold.state, State::Seated(_)) {
            return Ok(());
        }
        self.rise_asked(c, floors, body, now)
    }

    /// [`Slots::way_out`] for a body held in a place in any stance (#8000): its rise's refusal as [`Slots::stand`] would
    /// answer it now, nothing moved. `Ok` for a body held in no place.
    pub fn rise_asked(
        &mut self,
        c: &mut Controller,
        floors: &dyn crate::mover::Floors,
        body: Id,
        now: Micros,
    ) -> R<()> {
        let Some(at) = self
            .by_body
            .get(&body)
            .and_then(|&k| self.places.get(&seat_of(k)))
            .cloned()
        else {
            return Ok(());
        };
        self.stand_spaced(c, &at, floors, body, 0, now, true, Look::Ask)
            .map(|_| ())
    }

    /// The rise of `body` now under way ends at its stand point, as before #8853, not clear of the place: its run goes
    /// on at the thing it rises from, and measures from the stand point. Until that rise ends or another begins.
    /// With `stays` false it gives the place up after all (its run was left).
    pub fn rise_stays(&mut self, body: Id, stays: bool) {
        if stays {
            self.rise_near.insert(body);
        } else {
            self.rise_near.remove(&body);
        }
    }

    /// How many step lines the last rise tried for a point clear of the place it left (#8853), at most
    /// [`RISE_LINES`]: the rule's cost, for a test or a gauge to read.
    pub fn rise_lines(&self) -> usize {
        self.rise_lines
    }

    /// What `thing` gives the rises of the bodies held in it ([`Around`]).
    pub fn around(&self, thing: Id) -> Around {
        Around {
            own: self.footprints.get(&thing).cloned().unwrap_or_default(),
            places: self.places_of(thing).cloned().collect(),
        }
    }

    /// Where `body`, held in a place with `position` in its slot's frame, would rise from (#8000): what
    /// [`Slots::stand`] raises it by, for a body of `build`; `around` is what its thing gives ([`Slots::around`]), one
    /// for every body held in it. None for a body held in no place.
    pub fn rise_of(
        &self,
        body: Id,
        build: Build,
        position: Vec3,
        around: &mut BTreeMap<Id, std::sync::Arc<Around>>,
    ) -> Option<Rise> {
        let at = self.places.get(&seat_of(*self.by_body.get(&body)?))?;
        let around = around
            .entry(at.thing)
            .or_insert_with(|| std::sync::Arc::new(self.around(at.thing)));
        let around = std::sync::Arc::clone(around);
        Some(self.rise_from(at, body, build, Some(position), around))
    }

    /// Where `body` rises from out of seat `at`.
    fn rise_from(
        &self,
        at: &PlaceAt,
        body: Id,
        build: Build,
        position: Option<Vec3>,
        around: std::sync::Arc<Around>,
    ) -> Rise {
        let moved = |by: Vec3| {
            let mut to = at.clone();
            if let Ok(d) = at.facing.rotate(by) {
                to.point.x += d.x;
                to.point.z += d.z;
            }
            to
        };
        let key = self.by_body.get(&body);
        let stood = key
            .and_then(|k| self.held.get(k))
            .is_some_and(|h| h.stance == Stance::Stand);
        Rise {
            from: match key {
                Some(&(_, _, k)) if stood && at.most() > 1 => moved(at.spot(k)),
                _ => at.clone(),
            },
            here: match position {
                Some(p) if !at.more.is_empty() => moved(Vec3::new(p.x, 0, p.z)),
                _ => at.clone(),
            },
            stood,
            holds: !self.holds_of(at.thing, at.place.slot).is_empty(),
            build,
            around,
        }
    }

    /// [`Slots::stand`]'s search as a crowd relaxes it (#7469): the classes' distance apart first, then at most two
    /// standard bodies' distance, then [`crate::controller::LANDING_ROOM`]. With `ask`, only whether it would hand the
    /// body out (#7472): `Ok(None)` before anything is moved, and its refusal where it would refuse.
    #[allow(clippy::too_many_arguments)]
    fn stand_spaced(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        body: Id,
        driver: Driver,
        now: Micros,
        step_off: bool,
        look: Look,
    ) -> R<Option<HandOff>> {
        let standard = Size::Standard.apart_mm(Size::Standard) * 1000;
        let mut r = self.stand_keeping(c, at, floors, body, driver, now, step_off, look, None);
        for most in [standard, crate::controller::LANDING_ROOM] {
            if !matches!(&r, Err(e) if e.name == "off-surface") {
                break;
            }
            r = self.stand_keeping(c, at, floors, body, driver, now, step_off, look, Some(most));
        }
        r
    }

    /// [`Slots::stand`], keeping the classes' distance apart from the bodies near, at most `most` µm when given
    /// (#7469); with `ask`, only whether it would (#7472).
    #[allow(clippy::too_many_arguments)]
    fn stand_keeping(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        floors: &dyn crate::mover::Floors,
        body: Id,
        driver: Driver,
        now: Micros,
        step_off: bool,
        look: Look,
        most: Option<i64>,
    ) -> R<Option<HandOff>> {
        // A dry run (`ask`) moves and forgets nothing.
        let ask = look != Look::Out;
        if !ask {
            self.down.remove(&body);
            self.on_line.remove(&body);
        }
        let build = c.build(body).ok_or_else(|| Refusal {
            name: "body-missing",
            detail: show(body),
        })?;
        let all = floors;
        let floors = floors.for_build(build).ok_or_else(|| Refusal {
            name: "body-class-unprepared",
            detail: "no prepared support surfaces".into(),
        })?;
        let Some(floor) = floors.get(&at.floor) else {
            return refuse("no-surface", show(at.floor));
        };
        let frame = Frame {
            node: at.floor,
            slot: None,
        };
        // A step off or a climb out starts from the body's own place in the seat, and a body that stood in a place of
        // several rises from its own place's stand point ([`Rise`]). A body that stood in its slot (a standing slot: its
        // point is where the feet are, #5669) steps off it as a walk would: handed onto the floor's frame at the slot's
        // point, its height kept, and carried by the world to where it stands ([`step_down_track`]), never set down at
        // the floor's height at once, never put at the stand point at once. With no way out it climbs out by the same
        // carry, or stays, refused by name.
        let rise = self.rise_from(
            at,
            body,
            build,
            c.body(body).map(|b| b.pose.position),
            std::sync::Arc::new(self.around(at.thing)),
        );
        let Rise { here, stood, .. } = &rise;
        let stood = *stood;
        // A rise never lands on a body (P4e R2): a point within LANDING_ROOM of one held in a seat is taken, and within
        // the two classes' distance apart ([`Size::apart_mm`], as make-way and a restart's placing keep it, #6718) of
        // one standing on the floor, or of where the world is moving one to (a step off or a climb out begun before it,
        // this tick or earlier: [`Controller::landings`]), for the rise as for the climb out. So is one another stands
        // on within LANDING_ROOM while held standing in this seat (#5883 review: a dancer on its place, in the slot's
        // frame, which the floor's index does not hold).
        let near = c.near();
        let apart = |o: Id| {
            let a = build
                .size
                .apart_mm(c.build(o).map_or(Size::Standard, |b| b.size))
                * 1000;
            most.map_or(a, |m| a.min(m))
        };
        // A climb out lands within CLIMB_BOUND of the body's place in the seat, a rise within its bound of a stand point
        // nearer than that: the bodies a landing keeps its distance from are within this of that place.
        let reach = Size::Giant.apart_mm(build.size) * 1000 + CLIMB_BOUND + rise_bound(build);
        let kept: BTreeMap<Id, i64> = near
            .bodies_within(at.floor, [here.point.x, here.point.z], reach)
            .into_iter()
            .filter(|(o, _)| *o != body)
            .map(|(o, _)| {
                let seated = c.body(o).is_some_and(|m| m.pose.frame.slot.is_some());
                (
                    o,
                    if seated {
                        crate::controller::LANDING_ROOM
                    } else {
                        apart(o)
                    },
                )
            })
            .collect();
        let going: Vec<(Id, Vec3, i64)> = c
            .landings()
            .filter(|(o, node, _)| *o != body && *node == at.floor)
            .map(|(o, _, p)| (o, p, apart(o)))
            .collect();
        let others: Vec<(Id, Vec3)> = self
            .held
            .range((at.thing, at.place.slot, 0)..=(at.thing, at.place.slot, u32::MAX))
            .filter(|(_, h)| h.body != body && h.stance == Stance::Stand)
            .filter_map(|(k, h)| {
                let d = at.facing.rotate(at.spot(k.2)).ok()?;
                Some((h.body, Vec3::new(at.point.x + d.x, 0, at.point.z + d.z)))
            })
            .collect();
        let within = |p: Vec3, q: Vec3, r: i64| {
            let (dx, dz) = (i128::from(p.x - q.x), i128::from(p.z - q.z));
            dx * dx + dz * dz < i128::from(r) * i128::from(r)
        };
        let taken_by = |p: Vec3, cap: i64| {
            let most = kept.values().copied().max().unwrap_or(0).min(cap);
            near.bodies_within(at.floor, [p.x, p.z], most)
                .iter()
                .any(|(o, d)| kept.get(o).is_some_and(|r| d < &cap.min(*r)))
                || going.iter().any(|(_, q, r)| within(p, *q, cap.min(*r)))
                || others
                    .iter()
                    .any(|(_, q)| within(p, *q, crate::controller::LANDING_ROOM))
        };
        let taken = |p: Vec3| taken_by(p, i64::MAX);
        // Nor, where it can, in the way into another seat's free place (#6718): within LANDING_ROOM of the line from a
        // place's stand point to a place no one holds, a body standing still refuses a sit there (P4e R1,
        // [`way_taken`]), and one who walked there to sit is left standing beside it. With no point clear of every such
        // way, it lands as before.
        let held = &self.held;
        let ways: Vec<(Vec3, Vec3)> = self
            .places
            .iter()
            .filter(|(k, p)| p.floor == at.floor && **k != (at.thing, at.place.slot))
            .filter(|(_, p)| within(p.point, here.point, reach))
            .flat_map(|((thing, slot), p)| {
                (0..p.most()).filter_map(move |k| {
                    if held.contains_key(&(*thing, *slot, k)) {
                        return None;
                    }
                    let d = p.facing.rotate(p.spot(k)).ok()?;
                    Some((
                        spot_stand(p, k)?,
                        Vec3::new(p.point.x + d.x, 0, p.point.z + d.z),
                    ))
                })
            })
            .collect();
        let in_way = |q: Vec3| near_way(&ways, q);
        let ground = OnFloor {
            floor,
            floors: all,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        // Where it steps off and gives its place up (not a dry run, which changes no answer; not a rise its run follows
        // with more at the same thing, [`Slots::rise_stays`]), it first looks for a point clear of the place it leaves
        // (#8853).
        let lines = std::cell::Cell::new(0);
        // The first choice keeps out of the ways into the places bodies hold too (their own way out, and the way back
        // to each): `in_way` reads only free places, and a point clear of a seated body can still lie on its line.
        let held_ways: Vec<(Vec3, Vec3)> = self
            .places
            .iter()
            .filter(|(k, p)| p.floor == at.floor && **k != (at.thing, at.place.slot))
            .filter(|(_, p)| within(p.point, here.point, reach))
            .flat_map(|((thing, slot), p)| {
                (0..p.most()).filter_map(move |k| {
                    if !held.contains_key(&(*thing, *slot, k)) {
                        return None;
                    }
                    let d = p.facing.rotate(p.spot(k)).ok()?;
                    Some((
                        spot_stand(p, k)?,
                        Vec3::new(p.point.x + d.x, 0, p.point.z + d.z),
                    ))
                })
            })
            .collect();
        let kept = |q: Vec3| near_way(&held_ways, q);
        let leave = (step_off && look != Look::Ask && !self.rise_near.contains(&body))
            .then_some((&lines, &kept as &dyn Fn(Vec3) -> bool));
        let mut risen = find_rise(&ground, &rise, &taken, Some(&in_way), leave)?;
        // #12300: nothing stops the world's own move out, so a way that passes somebody gives way to one that passes nobody,
        // though it ends nearer to them: two bodies' room is enough there.
        let passed = |to: Vec3| -> Vec<Id> {
            let reach = crate::spots::flat(here.point, to) + crate::controller::LANDING_ROOM;
            // One who is that near already, and whom the way only leads away from, is not passed.
            let mut by: Vec<(i64, Id)> = on_floor_near(c, at, body, here.point, reach)
                .map(|(o, p)| {
                    let now = crate::spots::flat(here.point, p);
                    (crate::spots::to_segment(p, here.point, to), now, o)
                })
                .filter(|&(d, now, _)| d < now.min(crate::controller::LANDING_ROOM))
                .map(|(d, _, o)| (d, o))
                .collect();
            by.sort_unstable();
            by.into_iter().map(|(_, o)| o).collect()
        };
        let moves_to = |r: Option<Risen>| match r {
            Some(Risen::Steps { to, way: true } | Risen::Climbs(to)) => Some(to),
            _ => None,
        };
        let mut by = moves_to(risen).map_or_else(Vec::new, passed);
        if !by.is_empty() && !rise.holds {
            let close = |p: Vec3| taken_by(p, crate::controller::LANDING_ROOM);
            let clear = Climb::of(&ground, here, &rise.around.own, &|_| false, build);
            let tried = std::cell::Cell::new(0);
            let to = match leave {
                Some((_, kept)) => {
                    rise_clear(&ground, &rise, &clear, &close, Some(&in_way), kept, &tried)?
                }
                None => None,
            };
            if let Some(to) = to {
                risen = Some(Risen::Steps { to, way: true });
                by.clear();
            }
        }
        if look == Look::Passes {
            let way = moves_to(risen).filter(|_| !by.is_empty());
            self.passed = way.map(|to| ((here.point, to), by));
        }
        if !ask {
            self.rise_lines = lines.get();
        }
        let Some(risen) = risen else {
            // P4e: when a body is the reason, the words name it: one that stands, or is about to, where this one would
            // rise with nobody there. A rise asked for says what to do next; a dry run's asker says what follows itself.
            // Only the last try's words are read ([`Slots::stand_spaced`]), so only that one looks for whom to name.
            let room = crate::controller::LANDING_ROOM;
            let alone = match most {
                Some(m) if m <= room => find_rise(&ground, &rise, &|_| false, None, None)?,
                _ => None,
            };
            let by = alone.and_then(|risen| {
                let p = risen.to();
                let there = near.bodies_within(at.floor, [p.x, p.z], room);
                let stands = there.into_iter().map(|(o, _)| o).find(|&o| o != body);
                let held = || others.iter().find(|(_, q)| within(p, *q, room));
                let lands = || going.iter().find(|(_, q, _)| within(p, *q, room));
                stands
                    .or_else(|| held().map(|(o, _)| *o))
                    .map(|o| (o, "stands"))
                    .or_else(|| lands().map(|(o, ..)| (*o, "is about to stand")))
            });
            let (by, next) = match by {
                Some((o, how)) => (
                    format!("{} {how} where it would rise, and ", show(o)),
                    match ask {
                        true => "",
                        false => "; next: ask again once they step aside",
                    },
                ),
                None => (String::new(), ""),
            };
            return refuse(
                "off-surface",
                format!(
                    "{}: {by}no floor within {CLIMB_BOUND} µm of the slot by a way out{next}",
                    show(at.thing)
                ),
            );
        };
        // The first floor pose is recorded at handoff, before the mover next applies its input.
        // A sitter must face its seat's way in both records. A body that lay or stood keeps the old rule.
        let stance = self
            .by_body
            .get(&body)
            .and_then(|k| self.held.get(k))
            .map(|h| h.stance);
        let sat = stance == Some(Stance::Sit);
        let facing = if sat { at.sat_facing()? } else { at.facing };
        let placed = floor.place_built(body, frame, risen.to(), facing, build)?;
        if ask {
            return Ok(None);
        }
        let stand = |c: &mut Controller, from| {
            let h = c.stand(body, driver, from, now)?;
            if sat {
                c.set(body, driver, Part::Facing(facing))?;
            }
            Ok::<_, Refusal>(h)
        };
        // #11089: whoever sat or lay above or below that floor goes up or down on the way, as it came: it is handed onto
        // the floor's frame with its feet where they were. None on a floor level with them, or for a seat that moves
        // with its cabin.
        let own = stance
            .filter(|_| !stood && !self.runs.contains_key(&(at.thing, at.place.slot)))
            .map(|s| here.point.y - feet_below(at, s, build))
            .filter(|y| (y - placed.pose.position.y).abs() > RESUME_ABOVE);
        let edge = || {
            Climb::of(&ground, here, &rise.around.own, &|_| false, build)
                .first_on(placed.pose.position)
        };
        let bend = |from: Vec3| {
            let clear = Climb::of(&ground, here, &rise.around.own, &|_| false, build);
            let mut line = rim(&clear, from, placed.pose.position);
            line.reverse();
            line
        };
        match risen {
            // A place with a line of holds is climbed down (#7373): handed onto the floor's frame at its place, its
            // height kept, and carried down through each hold to where it stands at the foot, never set down at once.
            Risen::Down(_) => {
                let mut from = placed;
                from.pose.position = here.point;
                let h = stand(c, from)?;
                let down = self.climb_down(c, at, body, here.point, placed.pose.position, now)?;
                self.down.insert(body, down);
                Ok(Some(h))
            }
            Risen::Steps { .. } if stood => {
                let mut from = placed;
                from.pose.position = here.point;
                let h = stand(c, from)?;
                c.carry_out(
                    body,
                    step_down_track(at.floor, here.point, edge(), placed.pose.position),
                )?;
                Ok(Some(h))
            }
            Risen::Steps { way, .. } => {
                let (dx, dz) = (
                    i128::from(placed.pose.position.x - here.point.x),
                    i128::from(placed.pose.position.z - here.point.z),
                );
                let len = (dx * dx + dz * dz).isqrt();
                if !step_off || (len < i128::from(STEP_OFF_MIN) && own.is_none()) || !way {
                    let h = stand(c, placed)?;
                    return Ok(Some(h));
                }
                let mut from = placed;
                from.pose.position.x = here.point.x;
                from.pose.position.z = here.point.z;
                from.pose.position.y = own.unwrap_or(from.pose.position.y);
                let (start, to) = (from.pose.position, placed.pose.position);
                let via: Vec<Vec3> = own.map_or_else(Vec::new, |_| bend(start));
                let up = match via[..] {
                    [] => climb_glide((start.y - to.y).abs()),
                    _ => {
                        let line: Vec<Vec3> = via.iter().copied().chain([to]).collect();
                        line_glide(start, &line)
                    }
                };
                let takes = step_off_time(i64::try_from(len).unwrap_or(i64::MAX));
                let h = stand(c, from)?;
                c.glide_over(
                    body,
                    crate::controller::Glide {
                        to,
                        from_at: now,
                        by: now.saturating_add(takes.max(up)),
                        land: Some(at.floor),
                    },
                    via,
                )?;
                Ok(Some(h))
            }
            Risen::Beside(_) => {
                let h = stand(c, placed)?;
                Ok(Some(h))
            }
            Risen::Climbs(_) => {
                let mut up = placed;
                up.pose.position.x = here.point.x;
                up.pose.position.z = here.point.z;
                if stood {
                    up.pose.position.y = here.point.y;
                } else if let Some(y) = own {
                    up.pose.position.y = y;
                }
                let from = up.pose.position;
                let to = placed.pose.position;
                let h = stand(c, up)?;
                let track = if stood {
                    step_down_track(at.floor, from, edge(), to)
                } else if own.is_some() {
                    let mut track = step_down_track(at.floor, from, from, to);
                    let over = bend(from);
                    if !over.is_empty() {
                        track.line.splice(0..0, over);
                        track.speed = line_speed(from, &track.line);
                    }
                    track
                } else {
                    climb_track(at.floor, to)
                };
                c.carry_out(body, track)?;
                self.climbs.push(ClimbOut {
                    body,
                    thing: at.thing,
                    from,
                    to,
                    at: now,
                });
                Ok(Some(h))
            }
        }
    }
}

/// Every body but `body` that stands on the floor of seat `at` itself, in no place, on the level under the seat and within
/// `reach` of `p`, and where.
fn on_floor_near(
    c: &Controller,
    at: &PlaceAt,
    body: Id,
    p: Vec3,
    reach: i64,
) -> impl Iterator<Item = (Id, Vec3)> {
    let (node, level) = (at.floor, at.point.y - at.place.height);
    (c.near().bodies_within(node, [p.x, p.z], reach).into_iter())
        .filter(move |(o, _)| *o != body)
        .filter_map(|(o, _)| c.body(o))
        .filter(move |b| b.pose.frame.slot.is_none() && b.pose.frame.node == node)
        .filter(move |b| (b.pose.position.y - level).abs() < skills::route::LEVEL)
        .map(|b| (b.id, b.pose.position))
}
