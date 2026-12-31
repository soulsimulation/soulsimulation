//! Getting up from a place and climbing to or from it, on the thing's own holds where it has them.

use super::*;

impl Slots {
    /// Starts `body` rising from its seat by move `mv` at `now`: the seated driver ends and the rise claims the legs,
    /// holding the stance until contact. `not-seated` when it is in no seat or still on its way down.
    #[allow(clippy::too_many_arguments)]
    pub fn rise(
        &mut self,
        c: &mut Controller,
        due: &mut DueList,
        mint: &mut Minter,
        moves: &mut Moves,
        geo: &impl Reach,
        body: Id,
        mv: &Move,
        now: Micros,
    ) -> R<Instance> {
        self.rise_near.remove(&body);
        let Some(&key) = self.by_body.get(&body) else {
            return Err(not_seated(None));
        };
        let Some(hold) = self.held.get(&key).copied() else {
            return Err(not_seated(None));
        };
        let driver = match hold.state {
            State::Seated(driver) => driver,
            State::Lowering { .. } => {
                return Err(not_seated(Some(ON_ITS_WAY_DOWN)));
            }
            State::Rising(_) => {
                return Err(not_seated(Some(
                    "you are getting up already; next: wait until you stand, then walk where you like",
                )));
            }
        };
        self.leavable(key.0, now)?;
        self.at_rest(key.0)?;
        // From a seat that moves with its cabin, only at a stop, with time to stand up before it leaves (N14).
        let stop = self
            .stop_now(seat_of(key), None, now, crate::links::boarding::CROSSING)?
            .map(|(p, _)| p.clone());
        // A body moving across the stand point holds the rise in place, seated (P4e R2, main 28 Nov): refused
        // `place-way-crossing`, which the caller holds and asks again the next tick. A still one there is the step
        // off's to pass over (`Slots::stand`). Riders leaving a cabin at its stop step off together.
        if stop.is_none()
            && let Some(at) = self.places.get(&seat_of(key))
            && let Ok(p) = at.stand()
            && let Some(by) = c
                .near()
                .bodies_within(at.floor, [p.x, p.z], crate::controller::LANDING_ROOM)
                .into_iter()
                .map(|(o, _)| o)
                .find(|&o| {
                    o != body
                        && (c.carried(o) || c.input(o).is_some_and(|i| i.velocity != Vec3::ZERO))
                })
        {
            return refuse(
                WAY_CROSSING,
                format!("{}: {} crosses where it stands up", show(key.0), show(by)),
            );
        }
        if let Some(d) = driver {
            c.release(body, d)?;
        }
        match moves.start(c, due, mint, geo, body, mv, key.0, now) {
            Ok(n) => {
                if let Some(d) = moves.driver(n) {
                    c.set(body, d, Part::Stance(hold.stance))?;
                }
                self.set(key, State::Rising(n));
                if let Some(p) = stop {
                    self.rising.insert(key, p);
                }
                Ok(n)
            }
            Err(r) => {
                self.sit_still(c, key);
                Err(r)
            }
        }
    }

    /// Carries `body`, on `at`'s floor's frame at `from` (its place, or a point part-way down its line of holds), down
    /// each hold below it to `to` on the floor at the foot (#7373, [`holds::down_track`]), replacing a restart's own
    /// carry if one is under way; it is on the thing until it lands. The line and its contacts, and where and when it
    /// lands.
    pub(super) fn climb_down(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        body: Id,
        from: Vec3,
        to: Vec3,
        now: Micros,
    ) -> R<(replica::moves::HoldLine, replica::moves::Landing)> {
        let line = self.hold_points(at);
        let down: Vec<Vec3> = line
            .iter()
            .rev()
            .filter(|h| h.y < from.y - holds::ON_HOLD)
            .copied()
            .collect();
        let track = holds::down_track(at.floor, &down, to);
        let speed = track.speed.max(1);
        let when = move |d: i64| {
            now.saturating_add(
                Micros::try_from(i128::from(d) * 1_000_000 / i128::from(speed))
                    .unwrap_or(Micros::MAX),
            )
        };
        let mut all = vec![from];
        all.extend(down.iter().copied());
        all.push(to);
        let len = all
            .windows(2)
            .map(|w| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                i64::try_from((d(w[0].x, w[1].x) + d(w[0].y, w[1].y) + d(w[0].z, w[1].z)).isqrt())
                    .unwrap_or(i64::MAX)
            })
            .fold(0i64, i64::saturating_add);
        let contacts = holds::contacts(
            at.floor,
            &line,
            &self.grip_points(at),
            at.point,
            from,
            to,
            false,
            true,
            holds::HandReach::of(c.build(body).unwrap_or(STANDARD_BUILD)),
            &c.limbs(body, replica::bodies::Class::Locomotion),
            &c.climbing_hands(body),
            now,
            &when,
        );
        c.recarry(body, track)?;
        // Only bodies still on their way down are kept: one that landed or was moved since is off the line.
        self.on_line
            .retain(|b, (_, f, p)| c.lands_at(*b) == Some((*f, *p)));
        self.on_line.insert(body, (at.thing, at.floor, to));
        Ok((
            contacts,
            replica::moves::Landing {
                at: when(len),
                on: at.floor,
                position: to,
            },
        ))
    }

    /// The place whose line of holds `at` (µm, on floor `node`'s frame) lies on, above the floor (#7373): within
    /// [`holds::ON_LINE`] of the line from its lowest hold up to its place, or below its lowest hold within a body's
    /// step of the way up to it from its stand point. What a restart finds a body on that it killed mid-climb.
    pub fn line_at(&self, node: Id, at: Vec3) -> Option<(Id, u64)> {
        let off = |a: Vec3, b: Vec3, q: Vec3| -> i128 {
            let u = [b.x - a.x, b.y - a.y, b.z - a.z].map(i128::from);
            let v = [q.x - a.x, q.y - a.y, q.z - a.z].map(i128::from);
            let uu = u.iter().map(|x| x * x).sum::<i128>().max(1);
            let t = u
                .iter()
                .zip(&v)
                .map(|(x, y)| x * y)
                .sum::<i128>()
                .clamp(0, uu);
            (0..3)
                .map(|i| (v[i] - u[i] * t / uu).pow(2))
                .sum::<i128>()
                .isqrt()
        };
        self.holds.keys().copied().find(|key| {
            let Some(p) = self.places.get(key).filter(|p| p.floor == node) else {
                return false;
            };
            let base = p.point.y - p.place.height;
            let (Ok(pts), Ok(stand)) = (holds::points(p, &self.holds[key]), p.stand()) else {
                return false;
            };
            if at.y <= base + RESUME_ABOVE {
                return false;
            }
            let mut line = pts.clone();
            line.push(p.point);
            let near = |a: Vec3, b: Vec3, r: i64| off(a, b, at) <= i128::from(r);
            line.windows(2).any(|w| near(w[0], w[1], holds::ON_LINE))
                || (at.y <= pts[0].y
                    && near(
                        Vec3::new(stand.x, base, stand.z),
                        pts[0],
                        STEP_ASIDE_ON_LINE,
                    ))
        })
    }

    /// A restart's body found on a line of holds part-way up or down it (#7373, [`Slots::line_at`]): carried down the
    /// holds below it to its place's stand point on the floor (where it lands, [`rise_point`]'s), in place of the
    /// restart's straight carry, never straight down through the thing ([`OnHolds::Down`]). With its foot taken by
    /// another body or blocked (#7478, [`Slots::foot`]), never brought down through them: held on the line instead
    /// ([`Slots::hold_on_holds`]), by name, until the foot is clear ([`OnHolds::Waits`]). `None` when it is on no line.
    pub fn resume_on_holds(
        &mut self,
        c: &mut Controller,
        floors: &dyn Floors,
        body: Id,
        now: Micros,
    ) -> Option<R<OnHolds>> {
        let p = c.body(body)?.pose;
        let key = self.line_at(p.frame.node, p.position)?;
        let at = self.places.get(&key)?.clone();
        Some(match self.foot(c, floors, &at, body, p.position) {
            Ok(to) => self
                .climb_down(c, &at, body, p.position, to, now)
                .map(|(line, land)| OnHolds::Down(line, land)),
            Err(why) => self
                .hold_on_holds(c, &at, body, p.position, now)
                .map(|(line, on)| OnHolds::Waits(line, on, why)),
        })
    }

    /// Whether `body` is still held where [`Slots::hold_on_holds`] left it (#7478): the world's glide that holds it
    /// there is its own, not one it has begun since.
    pub fn held_on_line(&self, c: &Controller, body: Id) -> bool {
        self.on_line
            .get(&body)
            .is_some_and(|&(_, f, p)| c.lands_at(body) == Some((f, p)))
    }

    /// Whether the foot of the line of holds `body` is on is clear for it to come down to now (#7478): what
    /// [`Slots::resume_on_holds`] would bring it down to. False when it is on no line.
    pub fn foot_clear(&self, c: &Controller, floors: &dyn Floors, body: Id) -> bool {
        let Some(p) = c.body(body).map(|b| b.pose) else {
            return false;
        };
        let Some(at) = self
            .line_at(p.frame.node, p.position)
            .and_then(|key| self.places.get(&key))
        else {
            return false;
        };
        self.foot(c, floors, at, body, p.position).is_ok()
    }

    /// Where `body`, at `from`, stands at the foot of `at`'s line of holds (#7478): its place's rise point
    /// ([`rise_point`]) with no other body standing or landing within the pair's least distance of it, nor of its way
    /// down to it (each hold below it, then across to the rise point; [`Slots::clear_of`]). With none, why by name:
    /// `holds-foot-taken` when only other bodies keep it, else `holds-foot-blocked` (no floor there to stand on: a
    /// thing set down at the foot since).
    pub(super) fn foot(
        &self,
        c: &Controller,
        floors: &dyn Floors,
        at: &PlaceAt,
        body: Id,
        from: Vec3,
    ) -> Result<Vec3, &'static str> {
        const TAKEN: &str = "holds-foot-taken";
        const BLOCKED: &str = "holds-foot-blocked";
        let build = c.build(body).ok_or(BLOCKED)?;
        let floor = floors
            .for_build(build)
            .and_then(|f| f.get(&at.floor))
            .ok_or(BLOCKED)?;
        let stand = at.stand().map_err(|_| BLOCKED)?;
        let reach = i64::try_from(
            (i128::from(stand.x - from.x).pow(2) + i128::from(stand.z - from.z).pow(2)).isqrt(),
        )
        .unwrap_or(i64::MAX)
        .saturating_add(rise_bound(build));
        let others = Self::others_near(c, at.floor, body, stand, reach);
        let taken = |q: Vec3| !Self::clear_of(&others, q);
        let frame = Frame {
            node: at.floor,
            slot: None,
        };
        // Its way down: each hold below it, then on to where it lands, every 50 mm, each clear of every other body.
        let line = self.hold_points(at);
        let below: Vec<Vec3> = line
            .iter()
            .rev()
            .filter(|h| h.y < from.y - holds::ON_HOLD)
            .copied()
            .collect();
        let way_clear = |to: Vec3| {
            let mut pts = below.clone();
            pts.push(to);
            pts.iter().all(|&h| Self::clear_of(&others, h))
                && pts.windows(2).all(|w| {
                    let (a, b) = (w[0], w[1]);
                    let len = (i128::from(b.x - a.x).pow(2) + i128::from(b.z - a.z).pow(2)).isqrt();
                    let n = i64::try_from(len / 50_000).unwrap_or(0).clamp(1, 1_000);
                    (1..n).all(|i| {
                        let q = Vec3::new(a.x + (b.x - a.x) * i / n, 0, a.z + (b.z - a.z) * i / n);
                        Self::clear_of(&others, q)
                    })
                })
        };
        match rise_point(floor, at, body, build, &taken) {
            Ok(Some(found)) => {
                let to = floor
                    .place_built(body, frame, found, at.facing, build)
                    .map(|m| m.pose.position)
                    .map_err(|_| BLOCKED)?;
                if way_clear(to) { Ok(to) } else { Err(TAKEN) }
            }
            _ if matches!(rise_point(floor, at, body, build, &|_| false), Ok(Some(_))) => {
                Err(TAKEN)
            }
            _ => Err(BLOCKED),
        }
    }

    /// Holds `body`, at `from` on `at`'s line of holds, while its foot is taken or blocked (#7478): on the lowest point
    /// of the line (each hold, then the place while no body holds it) that every other body on the floor stands its
    /// own room from ([`Slots::clear_of`]), else on the lowest hold. Glided along the line to it, through each hold
    /// between, at the climb's pace, never off the line, and left there, the world's, until
    /// [`Slots::resume_on_holds`] brings it down; the thing is in use meanwhile. The line and its contacts
    /// ([`holds::holding`]), and the point it is held at.
    fn hold_on_holds(
        &mut self,
        c: &mut Controller,
        at: &PlaceAt,
        body: Id,
        from: Vec3,
        now: Micros,
    ) -> R<(replica::moves::HoldLine, Vec3)> {
        let line = self.hold_points(at);
        if line.is_empty() {
            return refuse("place-has-no-holds", replica::world_model::show(at.thing));
        }
        let place_free = self.holders_in(at.thing, at.place.slot).is_empty();
        let mut all = line.clone();
        all.push(at.point);
        let reach = all
            .iter()
            .map(|q| {
                i64::try_from(
                    (i128::from(q.x - from.x).pow(2) + i128::from(q.z - from.z).pow(2)).isqrt(),
                )
                .unwrap_or(i64::MAX)
            })
            .max()
            .unwrap_or(0);
        let others = Self::others_near(c, at.floor, body, from, reach);
        // With no point of the line clear, it holds where it is: never moved nearer another body.
        let k = (0..all.len())
            .filter(|&j| j < line.len() || place_free)
            .find(|&j| Self::clear_of(&others, all[j]));
        let to = k.map_or(from, |k| all[k]);
        let (lo, hi) = (from.y.min(to.y), from.y.max(to.y));
        let mut via: Vec<Vec3> = line
            .iter()
            .enumerate()
            .filter(|&(j, h)| {
                Some(j) != k && h.y > lo + holds::ON_HOLD && h.y < hi - holds::ON_HOLD
            })
            .map(|(_, h)| *h)
            .collect();
        if to.y < from.y {
            via.reverse();
        }
        let mut pts = vec![from];
        pts.extend(via.iter().copied());
        pts.push(to);
        let by = now.saturating_add(holds::up_time(&pts));
        let len = pts
            .windows(2)
            .map(|w| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                i64::try_from((d(w[0].x, w[1].x) + d(w[0].y, w[1].y) + d(w[0].z, w[1].z)).isqrt())
                    .unwrap_or(i64::MAX)
            })
            .fold(0i64, i64::saturating_add);
        let when = move |d: i64| holds::eased_time(len, now, by, d);
        let contacts = holds::holding(
            at.floor,
            &line,
            &self.grip_points(at),
            at.point,
            from,
            k,
            holds::HandReach::of(c.build(body).unwrap_or(STANDARD_BUILD)),
            &c.limbs(body, replica::bodies::Class::Locomotion),
            &c.climbing_hands(body),
            now,
            &when,
        );
        c.reglide(
            body,
            crate::controller::Glide {
                to,
                from_at: now,
                by,
                land: None,
            },
            via,
        )?;
        self.on_line
            .retain(|b, (_, f, p)| c.lands_at(*b) == Some((*f, *p)));
        self.on_line.insert(body, (at.thing, at.floor, to));
        Ok((contacts, to))
    }

    /// The bodies but `body` on floor `node`, standing or landing, within `r` µm of `p` across the floor, each with
    /// the least distance the pair keeps (`Size::apart_mm`), µm (#7478): gathered once for every point a check tries.
    fn others_near(c: &Controller, node: Id, body: Id, p: Vec3, r: i64) -> Vec<([i64; 2], i64)> {
        let size = c.build(body).map_or(Size::Standard, |b| b.size);
        let apart = |o: Id| size.apart_mm(c.build(o).map_or(Size::Standard, |b| b.size)) * 1000;
        let r = r + size.apart_mm(Size::Giant) * 1000;
        let near = |q: Vec3| {
            i128::from(q.x - p.x).pow(2) + i128::from(q.z - p.z).pow(2) <= i128::from(r).pow(2)
        };
        let mut out: Vec<([i64; 2], i64)> = c
            .near()
            .bodies_within(node, [p.x, p.z], r)
            .iter()
            .filter(|&&(o, _)| o != body)
            .filter_map(|&(o, _)| {
                c.body(o)
                    .map(|b| ([b.pose.position.x, b.pose.position.z], apart(o)))
            })
            .collect();
        out.extend(
            c.landings()
                .filter(|&(o, n, q)| o != body && n == node && near(q))
                .map(|(o, _, q)| ([q.x, q.z], apart(o))),
        );
        out
    }

    /// Whether `p` is at least each of `others`' least distance from it across the floor ([`Slots::others_near`]).
    fn clear_of(others: &[([i64; 2], i64)], p: Vec3) -> bool {
        others.iter().all(|&(q, apart)| {
            i128::from(q[0] - p.x).pow(2) + i128::from(q[1] - p.z).pow(2)
                >= i128::from(apart).pow(2)
        })
    }

    /// A climb up `holds` into place `spot` of seat `at` (#7373): the way from where `body` stands through each hold's
    /// point to the place, on the place's floor's frame, and the place's point. None when the place has no holds or
    /// the body is not on that floor's frame (it is handed in at contact as before).
    pub(super) fn hold_climb(
        c: &Controller,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        holds: &[Vec3],
    ) -> R<Option<(Vec<Vec3>, Vec3)>> {
        let Some(p) = c.body(body).map(|b| b.pose) else {
            return Ok(None);
        };
        if holds.is_empty() || p.frame.node != at.floor {
            return Ok(None);
        }
        let d = at.facing.rotate(at.spot(spot)).map_err(|e| Refusal {
            name: e.name(),
            detail: "a place".into(),
        })?;
        let to = Vec3::new(at.point.x + d.x, at.point.y + d.y, at.point.z + d.z);
        let mut pts = vec![p.position];
        pts.extend(holds::points(at, holds)?);
        pts.push(to);
        Ok(Some((pts, to)))
    }

    /// The glide of a climb up a line of holds (#7373, [`Slots::hold_climb`]): from where the body stands through each
    /// hold to its place `to`, arriving at the move's contact, and the line and its contacts written on the move's
    /// record. Where it began.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn climb_on(
        &self,
        c: &mut Controller,
        moves: &mut Moves,
        at: &PlaceAt,
        r: &Request,
        pts: &[Vec3],
        to: Vec3,
        instance: Instance,
        now: Micros,
    ) -> Option<Vec3> {
        let by = *moves.record(instance)?.ends.first()?;
        let from = pts[0];
        let via = pts[1..pts.len() - 1].to_vec();
        let g = crate::controller::Glide {
            to,
            from_at: now,
            by,
            land: None,
        };
        c.glide_along(r.body, g, via.clone()).ok()?;
        let len = pts
            .windows(2)
            .map(|w| {
                let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
                i64::try_from((d(w[0].x, w[1].x) + d(w[0].y, w[1].y) + d(w[0].z, w[1].z)).isqrt())
                    .unwrap_or(i64::MAX)
            })
            .fold(0i64, i64::saturating_add);
        let line = holds::contacts(
            at.floor,
            &via,
            &self.grip_points(at),
            to,
            from,
            to,
            true,
            r.stance == Stance::Stand,
            holds::HandReach::of(c.build(r.body).unwrap_or(STANDARD_BUILD)),
            &c.limbs(r.body, replica::bodies::Class::Locomotion),
            &c.climbing_hands(r.body),
            now,
            &|d| holds::eased_time(len, now, by, d),
        );
        moves.hold_line(instance, line);
        Some(from)
    }

    /// The height at which `body` has its feet in place `spot` of seat `at` in `stance` ([`feet_below`]), and its own, on
    /// the floor's frame, when the two are more than [`RESUME_ABOVE`] apart: a raised standing place (#5695), a seat in a
    /// boat below its jetty or on something high (#11089). It goes up or down to it with its glide. None for a place
    /// level with it, as a chair on its floor is, or a body off the floor's frame.
    pub(super) fn raised(
        c: &Controller,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        stance: Stance,
    ) -> Option<(i64, i64)> {
        let p = c.body(body)?.pose;
        if p.frame.node != at.floor {
            return None;
        }
        let off = at.facing.rotate(at.spot(spot)).ok()?.y;
        let top = at.point.y + off - feet_below(at, stance, c.build(body)?);
        ((top - p.position.y).abs() > RESUME_ABOVE).then_some((top, p.position.y))
    }

    /// A sit's glide onto its seat over its start-up (P4d D2): from where `body` stands to its place `spot` in seat
    /// `at` on the floor's frame (its own height kept where the place is level with it), arriving at the move's contact.
    /// None, and no glide (it is handed over at contact as before), when it does not stand on the seat's floor, the way from the seat to it is
    /// no way in ([`Climb::way_in`]), or it is nearer than [`STEP_OFF_MIN`]. Where it began.
    /// A place above or below ([`Slots::raised`], `rise` its height) is glided up or down to as well, the start-up
    /// lasting at least [`climb_glide`] (#5695, #11089); where it would be no glide, it glides in height only, and the
    /// hand-in at contact moves it the rest of the way as before. Never down where it stands with its place somewhere
    /// else: that would be into its floor. Down from a deck it goes by its rim (`via`, [`Slots::bend`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn glide_on(
        &self,
        c: &mut Controller,
        moves: &Moves,
        floors: &dyn crate::mover::Floors,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        rise: Option<(i64, i64)>,
        via: Vec<Vec3>,
        instance: Instance,
        now: Micros,
    ) -> Option<Vec3> {
        let p = c.body(body)?.pose;
        let by = *moves.record(instance)?.ends.first()?;
        // In height only, where it is: the way to its place is too short or no way out (#5695).
        let up = |c: &mut Controller, over: bool| {
            let (top, _) = rise.filter(|&(top, own)| over || top > own)?;
            let g = crate::controller::Glide {
                to: Vec3::new(p.position.x, top, p.position.z),
                from_at: now,
                by,
                land: None,
            };
            c.glide(body, g).ok()?;
            Some(p.position)
        };
        let build = c.build(body)?;
        let Some(floor) = floors.for_build(build).and_then(|f| f.get(&at.floor)) else {
            return up(c, false);
        };
        if p.frame.node != at.floor {
            return None;
        }
        let d = at.facing.rotate(at.spot(spot)).ok()?;
        let y = rise.map_or(p.position.y, |(top, _)| top);
        let here = Vec3::new(at.point.x + d.x, y, at.point.z + d.z);
        let (dx, dz) = (
            i128::from(p.position.x - here.x),
            i128::from(p.position.z - here.z),
        );
        if (dx * dx + dz * dz).isqrt() < i128::from(STEP_OFF_MIN) {
            return up(c, true);
        }
        let own = self
            .footprints
            .get(&at.thing)
            .map_or(&[][..], Vec::as_slice);
        let ground = OnFloor {
            floor,
            floors,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        let clear = Climb {
            ground: &ground,
            own,
            taken: &|_| false,
            from: Vec3::new(here.x, 0, here.z),
            base: at.point.y + d.y - at.place.height,
            build,
        };
        if !clear.way_in(p.position) {
            return up(c, false);
        }
        let g = crate::controller::Glide {
            to: here,
            from_at: now,
            by,
            land: None,
        };
        c.glide_over(body, g, via).ok()?;
        Some(p.position)
    }

    /// Where `body` stands, and its way from there into place `spot` of seat `at`, its feet at `top` there (over the rim of
    /// its floor, down and to the seat, [`rim`], #11089). None for a way that is straight.
    pub(super) fn bend(
        &self,
        c: &Controller,
        floors: &dyn crate::mover::Floors,
        at: &PlaceAt,
        spot: u32,
        body: Id,
        top: i64,
    ) -> Option<(Vec3, Vec<Vec3>)> {
        let (p, build) = (c.body(body)?.pose, c.build(body)?);
        let floor = floors.for_build(build)?.get(&at.floor)?;
        let d = at.facing.rotate(at.spot(spot)).ok()?;
        let foot = Vec3::new(at.point.x + d.x, top, at.point.z + d.z);
        let ground = OnFloor {
            floor,
            floors,
            body,
            node: at.floor,
            facing: at.facing,
            build,
        };
        let clear = Climb {
            ground: &ground,
            own: self
                .footprints
                .get(&at.thing)
                .map_or(&[][..], Vec::as_slice),
            taken: &|_| false,
            from: Vec3::new(foot.x, 0, foot.z),
            base: at.point.y + d.y - at.place.height,
            build,
        };
        let mut line = rim(&clear, foot, p.position);
        if line.is_empty() {
            return None;
        }
        line.push(foot);
        Some((p.position, line))
    }

    /// A sit cut before contact (P4d D2) glides its body back from where it is to `from`, where its glide onto the
    /// seat began, over as long as it had glided (at least a tick, at least a walk's pace at its fastest over the
    /// straight line back, #9082, and for a body part-way up to a raised standing place at least [`climb_glide`] of its
    /// way down, #5695), and stands it on the seat's floor.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn glide_back(
        c: &mut Controller,
        at: &PlaceAt,
        body: Id,
        from: Option<Vec3>,
        start: Micros,
        now: Micros,
        line: &[Vec3],
    ) {
        let Some(p) = from else {
            return;
        };
        let here = c.body(body).map(|b| b.pose.position);
        let down = here.map_or(0, |q| (q.y - p.y).abs());
        // Part-way up a line of holds (#7373), it climbs back down through the holds below it, never straight across.
        // Below a deck, by the rim it came down over ([`rim`], #11089).
        let via: Vec<Vec3> = here.map_or_else(Vec::new, |q| match line {
            [] => c
                .glide_via(body)
                .iter()
                .filter(|h| h.y > q.y || (h.y == q.y && h.y < p.y))
                .rev()
                .copied()
                .collect(),
            _ => line.iter().rev().filter(|h| h.y < q.y).copied().collect(),
        });
        // #9082: and across its floor at a walk at its fastest, by the straight line it has left to go back, in whole
        // ticks, as the glide on's start-up is paced (#9035): timed only by how long it had glided, an eased glide cut
        // three quarters through went back at 1.125 times its own peak, over a walk.
        let across = here.map_or(0, |q| {
            (walk_glide_time(plan_between(q, p)).saturating_add(TICK - 1) / TICK)
                .saturating_mul(TICK)
        });
        let mut least = climb_glide(down).max(TICK).max(across);
        if let Some(q) = here
            && line.is_empty()
            && !via.is_empty()
        {
            let line: Vec<Vec3> = via.iter().copied().chain([p]).collect();
            least = least.max(line_glide(q, &line));
        } else if let Some(q) = here
            && !via.is_empty()
        {
            let pts: Vec<Vec3> = std::iter::once(q)
                .chain(via.iter().copied())
                .chain(std::iter::once(p))
                .collect();
            least = least.max(holds::up_time(&pts));
        }
        let g = crate::controller::Glide {
            to: p,
            from_at: now,
            by: now.saturating_add(now.saturating_sub(start).max(least)),
            land: Some(at.floor),
        };
        let _ = match line {
            [] => c.glide_over(body, g, via),
            _ => c.glide_along(body, g, via),
        };
    }

    /// The points of `at`'s place's line of holds on its floor's frame (#7373); empty when it has none.
    pub(super) fn hold_points(&self, at: &PlaceAt) -> Vec<Vec3> {
        holds::points(at, self.holds_of(at.thing, at.place.slot)).unwrap_or_default()
    }

    /// The points of `at`'s place's line's grips on its floor's frame (#7525); empty when it has none.
    fn grip_points(&self, at: &PlaceAt) -> Vec<Vec3> {
        holds::points(at, self.grips_of(at.thing, at.place.slot)).unwrap_or_default()
    }

    pub(super) fn set(&mut self, key: Spot, state: State) {
        if let Some(h) = self.held.get_mut(&key) {
            h.state = state;
        }
    }

    pub(super) fn release(&mut self, key: Spot) {
        self.rising.remove(&key);
        if let Some(h) = self.held.remove(&key) {
            self.by_body.remove(&h.body);
            self.changed.push(key.0);
        }
    }
}
