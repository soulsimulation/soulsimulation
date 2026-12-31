//! Bodies added to a world: a new one, one read again, and the place each is given.

use super::*;

impl Bodies {
    /// Adds a body of `family`, standing as the mover placed it.
    pub fn add_body(&mut self, family: Family, body: Moved) -> R<()> {
        self.add_body_built(family, body, Build::STANDARD)
    }

    pub fn add_body_built(&mut self, family: Family, body: Moved, build: Build) -> R<()> {
        self.town.surfaces_for(build.size).ok_or_else(|| Refusal {
            name: "body-class-unprepared",
            detail: "no prepared geometry".into(),
        })?;
        let id = body.id;
        self.runner.controller.add_built(family, body, build)?;
        self.wind.add(id, self.runner.now);
        self.town.set_class(body.id, build.size);
        self.slots.admit(id, build);
        Ok(())
    }

    /// Checks that `body` may take `build`, which differs from its admitted one only in height (#7427, a look's;
    /// [`sim::controller::Controller::check_height`]), before the write that records it. A new height is refused
    /// `body-change-in-use` while the body is busy, as a wear is ([`Bodies::wear_basis`]); the same height is not.
    pub(crate) fn check_height(&self, body: Id, build: Build) -> R<()> {
        self.runner.controller.check_height(body, build)?;
        if self.height_changes(body, build) {
            self.wear_basis(body)?;
        }
        Ok(())
    }

    /// Whether `build` is not `body`'s admitted build: a look's write that changes its height.
    pub(crate) fn height_changes(&self, body: Id, build: Build) -> bool {
        self.runner.controller.build(body) != Some(build)
    }

    /// Admits `build`, checked by [`Bodies::check_height`]: the controller's and the seats' standing reach follow it.
    pub(crate) fn admit_height(&mut self, body: Id, build: Build) -> R<()> {
        self.runner.controller.admit_height(body, build)?;
        self.slots.admit(body, build);
        Ok(())
    }

    /// Adds a seat, and its thing to the rooms it is in ([`Bodies::seat_by_kind`]).
    pub fn add_place(&mut self, place: PlaceAt) -> R<()> {
        let (thing, floor) = (place.thing, place.floor);
        self.slots.add(place)?;
        file(&mut self.rooms, &self.town.tree, thing, floor);
        Ok(())
    }

    /// Files the seats a creator's edit installed (`crate::edit_places`), as `tree` (the live tree) holds them, in the
    /// rooms a sit by kind looks up. A thing with no seat is passed over.
    pub fn file_seats(&mut self, tree: &Tree, things: impl IntoIterator<Item = Id>) {
        for t in things {
            if let Some(floor) = self.slots.place(t).map(|p| p.floor) {
                file(&mut self.rooms, tree, t, floor);
            }
        }
    }

    /// Files again the seats ordinary acts moved (`crate::edit_places::follow`, #8385), as `tree` (the live tree) holds
    /// them: each is taken out of the rooms it was filed in where it stood before, then filed in those it is in now,
    /// so a sit by kind finds it in the room it was carried into and no longer in the one it left.
    pub fn refile_seats(&mut self, tree: &Tree, things: &BTreeSet<Id>) {
        unfile(&mut self.rooms, things);
        self.file_seats(tree, things.iter().copied());
    }

    /// Whether `room` holds a seat of `kind` (taken or free; [`Bodies::seat_by_kind`]) on a thing the asker `sees`
    /// (#8920: one kept from it in a closed container is not there for it).
    pub fn has_kind(&self, room: Id, kind: &str, sees: &dyn Fn(Id) -> bool) -> bool {
        self.rooms
            .of
            .get(&(room, kind.to_owned()))
            .is_some_and(|t| t.iter().any(|t| self.slots.place(*t).is_some() && sees(*t)))
    }

    /// The thing a sit by kind takes in `room` (#3178; I5's selector, any free slot of a kind in a node, nearest the
    /// body, ties by id): of the things of `kind` (any, for none) with a seat there that `fits` (its form, as the
    /// caller reads it), the one whose free slot nearest `body` (C19's pick) is nearest, ties by thing. A slot
    /// `taken` names is not free. Bound at commit on the clock thread, one sit at a time, so each of a tick's sits
    /// sees the seats taken before it: one lookup per seat of that kind in the room, no rule run. With it, the square
    /// of that free slot's distance from the body, µm² ([`Bodies::seat_gap`]). `None` when none there is free.
    pub fn seat_by_kind(
        &self,
        room: Id,
        kind: Option<&str>,
        body: Id,
        fits: &dyn Fn(Id) -> bool,
        taken: &dyn Fn(Id, u64) -> bool,
    ) -> Option<(Id, i128)> {
        let c = &self.runner.controller;
        let pose = c.body(body)?.pose;
        let from = (pose.frame.node, pose.position, room == self.town.ground);
        let mut best: Option<(i128, Id)> = None;
        // A thing filed under two kinds (its plain kind and its entry's) is met twice with any kind: the same key.
        let things: Box<dyn Iterator<Item = Id> + '_> = match kind {
            Some(k) => Box::new(self.rooms.of.get(&(room, k.to_owned()))?.iter().copied()),
            None => Box::new(
                self.rooms
                    .of
                    .range((room, String::new())..)
                    .take_while(move |((r, _), _)| *r == room)
                    .flat_map(|(_, t)| t.iter().copied()),
            ),
        };
        for t in things {
            let Some(s) = self.slots.free_unless(c, body, t, &|s| taken(t, s)) else {
                continue;
            };
            let Some(gap) = self
                .slots
                .place_by(t, s, self.stands_by(body, t))
                .and_then(|p| self.seat_gap(from, p))
            else {
                continue;
            };
            let key = (gap, t);
            // `fits` reads the tree and the entries: asked only of a seat nearer than the best so far.
            if best.is_none_or(|b| key < b) && fits(t) {
                best = Some(key);
            }
        }
        best.map(|(gap, t)| (t, gap))
    }

    /// The thing of `kind` with a seat in `room` that `may` (the asker may use it), taken or free, whose seat stands
    /// nearest `body` (ties by thing), with that distance squared, µm² ([`Bodies::seat_gap`]): where a sit by kind
    /// that found none free is told they are.
    pub fn nearest_of_kind(
        &self,
        room: Id,
        kind: &str,
        body: Id,
        may: &dyn Fn(Id) -> bool,
    ) -> Option<(Id, i128)> {
        let pose = self.runner.controller.body(body)?.pose;
        let from = (pose.frame.node, pose.position, room == self.town.ground);
        self.rooms
            .of
            .get(&(room, kind.to_owned()))?
            .iter()
            .filter(|t| may(**t))
            .flat_map(|t| {
                self.slots
                    .places_of(*t)
                    .filter_map(move |p| Some((self.seat_gap(from, p)?, *t)))
            })
            .min()
            .map(|(gap, t)| (t, gap))
    }

    /// The square of the distance on the ground plane, µm², from `from` (a body's frame node, its position there, and
    /// whether the sit by kind is asked on the open ground) to seat `p`'s standing point. On the open ground, a seat on
    /// another floor than the body's frame (a hall's floor) is moved into that frame by the poses between
    /// (`xform_to`). Elsewhere (indoors), and where that frame is not above the seat's floor (a seated body's frame is
    /// its seat's thing), its point is read in its own floor's frame, as C19's pick reads it.
    fn seat_gap(&self, from: (Id, Vec3, bool), p: &sim::slots::PlaceAt) -> Option<i128> {
        let mut at = p.stand().ok()?;
        if from.2 && p.floor != from.0 {
            let t = &self.town.tree;
            let moved = t
                .handle(p.floor)
                .zip(t.handle(from.0))
                .and_then(|(f, to)| sim::ground::scene::xform_to(t, f, to).ok())
                .and_then(|x| x.point(at).ok());
            at = moved.unwrap_or(at);
        }
        let d = |u: i64, v: i64| i128::from(u - v) * i128::from(u - v);
        Some(d(at.x, from.1.x) + d(at.z, from.1.z))
    }

    /// Where `body` stands in the frame of the floor `thing`'s places are on, from wherever it is (indoors, seated), for
    /// [`sim::slots::Slots::place_by`]: the stop of a ride nearest to it (#12107). None for a thing with no place.
    pub fn stands_by(&self, body: Id, thing: Id) -> Option<Vec3> {
        let c = &self.runner.controller;
        self.slots.asks_by(c, body, thing).or_else(|| {
            let floor = self.slots.place(thing)?.floor;
            let (frame, at) = self.pose(body)?;
            let t = &self.town.tree;
            let (f, to) = (t.handle(frame)?, t.handle(floor)?);
            sim::ground::scene::xform_to(t, f, to).ok()?.point(at).ok()
        })
    }

    /// Where one stands to get into the place of `thing` nearest to `body`, at any stop of a ride ([`Slots::stands_of`]):
    /// its floor and the point; with `kept`, such a point of before, the nearest to that. Never within `about` of one of
    /// `tried`, where no way led. None for a thing with no such place that is offered and that one can stand by.
    pub fn nearest_place(
        &self,
        (body, thing): (Id, Id),
        kept: Option<Vec3>,
        (tried, about): (&[Vec3], i64),
    ) -> Option<(Id, Vec3)> {
        if self.slots.withheld(thing) {
            return None;
        }
        let off = |a: Vec3, b: Vec3| -> i128 {
            let d = |u: i64, v: i64| i128::from(u - v).pow(2);
            d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)
        };
        let open = |p: &Vec3| tried.iter().all(|t| off(*t, *p) > i128::from(about).pow(2));
        let from = (kept.filter(open)).or_else(|| self.stands_by(body, thing))?;
        (self.slots.stands_of(thing))
            .filter(|p| !self.slots.no_ground(thing, p.place.slot))
            .filter_map(|p| Some((p.floor, p.walk_end().ok()?)))
            .filter(|(_, p)| open(p))
            .min_by_key(|(_, p)| (off(*p, from), *p))
    }

    /// Where `body` is: the node of its frame (its floor, or the thing whose slot it sits in) and its position there.
    pub fn pose(&self, body: Id) -> Option<(Id, Vec3)> {
        let p = self.runner.controller.body(body)?.pose;
        Some((p.frame.node, p.position))
    }

    /// Adds a body of `family`: where the log last had it standing (`placed`, K18 #3160), else as the mover placed it.
    /// A body that sat is added standing as the mover placed it; [`Bodies::seat_placed`] then seats it.
    pub fn add_body_at(&mut self, family: Family, body: Moved, placed: &Placed) -> R<()> {
        self.add_body_at_built(family, body, placed, Build::STANDARD)
    }

    pub fn add_body_at_built(
        &mut self,
        family: Family,
        body: Moved,
        placed: &Placed,
        build: Build,
    ) -> R<()> {
        let surfaces = self.town.surfaces_for(build.size).ok_or_else(|| Refusal {
            name: "body-class-unprepared",
            detail: "no prepared geometry".into(),
        })?;
        let mut resume = None;
        let mut lifted = None;
        let mut overlaps = None;
        let body = match placed.get(&body.id) {
            Some((p, _)) => match p.support {
                Support::Surface { surface, .. } => match surfaces.get(&surface) {
                    // A body the log had where it may not stand (killed mid-climb out of a seat, E11d) climbs on by
                    // the climb's own rule from where it was (`sim::slots::Resumed`); with no clean way on it is never
                    // carried through a cut: it is placed at its floor's nearest legal point, and [`Bodies::begin`]
                    // seats it again or leaves it standing there, named. One off its floor over no seat (inside a
                    // thing's boxes, #7129) is left where it was, held until its own walk walks it out. Never refused
                    // while its floor holds a point, so one body never stops the others starting.
                    Some(s) => {
                        // The bodies the log has standing on this floor, each with the least distance the two keep:
                        // gathered only where a step off is gone on with (#10249).
                        let stand = std::cell::OnceCell::new();
                        let taken = |q: Vec3| {
                            let stand: &Vec<(Vec3, i64)> = stand.get_or_init(|| {
                                let apart = |o: Id| {
                                    let size = self.runner.controller.build(o);
                                    let size = size.map_or(Size::Standard, |b| b.size);
                                    build.size.apart_mm(size) * 1000
                                };
                                placed
                                    .iter()
                                    .filter(|(o, (q, _))| **o != body.id && q.frame == p.frame)
                                    .map(|(o, (q, _))| (q.position, apart(*o)))
                                    .collect()
                            });
                            stand.iter().any(|(o, apart)| {
                                let (dx, dz) = (i128::from(q.x - o.x), i128::from(q.z - o.z));
                                dx * dx + dz * dz < i128::from(*apart).pow(2)
                            })
                        };
                        let r = self.slots.resume(
                            &self.town,
                            s,
                            body.id,
                            p.frame,
                            p.position,
                            p.orientation,
                            build,
                            &taken,
                        );
                        let clean = r.to();
                        match r {
                            sim::slots::Resumed::Stood => {}
                            // Below its floor (its ground corrected since, #5993): placed on it at once, named.
                            sim::slots::Resumed::Lifted(_) => lifted = Some((surface, p.position)),
                            // #7129: inside a thing's boxes, over no seat: left where the log had it, named.
                            sim::slots::Resumed::Overlaps => overlaps = Some((surface, p.position)),
                            sim::slots::Resumed::Held => resume = Some((surface, None, r)),
                            _ => resume = clean.map(|to| (surface, Some(to), r)),
                        }
                        if matches!(r, sim::slots::Resumed::Held) {
                            let m = legal_near(
                                &self.town,
                                s,
                                body.id,
                                p.frame,
                                p.position,
                                p.orientation,
                                build,
                            )?;
                            self.free_near(s, m, build)
                        } else {
                            let mut m = sim::slots::placed_off(
                                s,
                                body.id,
                                p.frame,
                                p.position,
                                p.orientation,
                                build,
                            )?;
                            // Carried on from where the log had it, its height included (#5695).
                            if clean.is_some() {
                                m.pose.position.y = p.position.y;
                            }
                            m
                        }
                    }
                    None => {
                        return Err(Refusal {
                            name: "no-surface",
                            detail: "recorded support is unavailable".into(),
                        });
                    }
                },
                _ => body,
            },
            None => body,
        };
        // A body placed away from where the log had it is logged as the log had it, so its next row heals the log.
        let id = body.id;
        let logged = match (&resume, placed.get(&id)) {
            (Some((_, None, _)), Some((p, _))) => *p,
            (_, Some((p, _))) if lifted.is_some() => *p,
            _ => body.pose,
        };
        self.logged.insert(id, logged);
        self.add_body_built(family.clone(), body, build)?;
        let from = logged.position;
        // Lifted onto its corrected ground (#5993): named, with the height the log had and the one it stands at.
        if let Some((floor, was)) = lifted
            && let Some(b) = self.runner.controller.body(id)
        {
            let to = b.pose.position;
            self.restarted_as(id, "resume-lifted", floor, was, to);
        }
        // Found inside a thing's boxes (#7129): never moved to resolve the overlap, said where it stands.
        // Held off the ground: its own next walk first walks it out, at walking speed (the ladder's last rung).
        if let Some((floor, at)) = overlaps {
            self.restarted_as(id, sim::slots::Resumed::Overlaps.name(), floor, at, at);
            self.runner.off_ground.insert(id);
            self.runner
                .fields
                .entry(id)
                .or_default()
                .insert(replica::host::F_HELD, replica::encode::Value::Uint(1));
            self.unstuck.found.insert(id);
        }
        match resume {
            // Carried no faster up or down than a walk climbs (#5695): a body killed high on a step down from a raised
            // standing slot comes down at the step's own pace, never dropped.
            Some((floor, Some(to), r)) => {
                match self
                    .runner
                    .controller
                    .carry(id, sim::slots::step_down_track(floor, from, from, to))
                {
                    Ok(()) => self.restarted_as(id, r.name(), floor, from, to),
                    // Not carried after all: never left where it may not stand. Placed at its floor's nearest free
                    // legal point, as with no clean way on; with none, taken out again and refused, so the restart
                    // places it by its last resort ([`Bodies::add_body_at_entry`]).
                    Err(e) => {
                        let near = self
                            .runner
                            .controller
                            .body(id)
                            .map(|b| b.pose)
                            .and_then(|p| {
                                let s = self.town.surfaces_for(build.size)?.get(&floor)?;
                                let m = legal_near(
                                    &self.town,
                                    s,
                                    id,
                                    p.frame,
                                    p.position,
                                    p.orientation,
                                    build,
                                )
                                .ok()?;
                                Some(self.free_near(s, m, build))
                            });
                        self.runner.controller.remove(id);
                        let Some(m) = near else {
                            self.logged.remove(&id);
                            self.crossed.remove(&id);
                            return Err(e);
                        };
                        self.add_body_built(family, m, build)?;
                        self.held_off.push((id, floor, from, build));
                    }
                }
            }
            Some((floor, None, _)) => self.held_off.push((id, floor, from, build)),
            None => {}
        }
        Ok(())
    }

    /// Restart (E11d), with world time `now`: each body [`Bodies::add_body_at_built`] placed at its floor's nearest
    /// legal point, having no clean way on from where the log had it, is seated again in the place it was climbing
    /// out of. A climb starts at its place and goes straight away from it, so that is the place of the things the body
    /// was over nearest where the log had it (ties by thing, slot, place); held there by the place's own position
    /// (`restore`'s `was`), else, taken, another free place of that thing, named. Its next rise climbs out or is
    /// refused by name. A place that moves with its cabin (N14) is never taken while the cabin is away from the
    /// stop the body is by: the body would ride off with it. With none free the body stands where it was placed, `resume-placed`,
    /// and its next walk is answered from there.
    pub(super) fn reseat_held(&mut self, now: Micros) {
        for (id, floor, at, build) in std::mem::take(&mut self.held_off) {
            if self.runner.controller.body(id).is_none() {
                continue;
            }
            let d = |p: Vec3| i128::from(p.x - at.x).pow(2) + i128::from(p.z - at.z).pow(2);
            let mut left: Vec<(i128, Id, u64, u32, Vec3)> = Vec::new();
            for thing in self.slots.over(floor, at, build) {
                for pl in self.slots.places_of(thing) {
                    for k in 0..pl.most() {
                        let spot = pl.spot(k);
                        let Ok(off) = pl.facing.rotate(Vec3::new(spot.x, 0, spot.z)) else {
                            continue;
                        };
                        let w = Vec3::new(pl.point.x + off.x, 0, pl.point.z + off.z);
                        left.push((d(w), thing, pl.place.slot, k, spot));
                    }
                }
            }
            left.sort_by_key(|&(d, thing, slot, k, _)| (d, thing, slot, k));
            let seated = left.first().copied().and_then(|(_, thing, slot, k, spot)| {
                let slots = std::iter::once(slot).chain(
                    self.slots
                        .places_of(thing)
                        .map(|p| p.place.slot)
                        .filter(|s| *s != slot)
                        .collect::<Vec<_>>(),
                );
                for s in slots {
                    if !self.slots.at_stop(thing, s, Some(at), now) {
                        continue;
                    }
                    if self
                        .slots
                        .restore(
                            &mut self.runner.controller,
                            id,
                            (thing, Some(s)),
                            Some(spot),
                            None,
                            sim::controller::Stance::Sit,
                            now,
                        )
                        .is_ok()
                    {
                        let same = self.slots.spot_of(id) == Some((thing, slot, k));
                        return Some((
                            thing,
                            if same {
                                "resume-seated"
                            } else {
                                "resume-seated-other"
                            },
                        ));
                    }
                }
                None
            });
            let Some(to) = self.runner.controller.body(id).map(|b| b.pose.position) else {
                continue;
            };
            match seated {
                Some((thing, how)) => self.restarted_as(id, how, thing, at, to),
                None => self.restarted_as(id, "resume-placed", floor, at, to),
            }
        }
    }

    /// The invariant that no body stands below what it stands on (#5916): every body the mover holds, against the
    /// town's ground ([`Town::sunk`]). One newly sunk is named on the world's error output, by
    /// [`sim::walk::town::BODY_SUNK`]; the count is the world's health (`sunk`). Nothing is moved: a sunk body is a
    /// fault to explain, not to hide. One on its way up to a floor that was just raised under it (#11410) is none.
    pub(super) fn sunk_after_tick(&mut self) {
        let now: BTreeSet<Id> = self
            .runner
            .controller
            .bodies()
            .filter_map(|b| {
                let below = self.town.sunk(b)?;
                if self.runner.controller.rises_with_floor(b.id) {
                    return None;
                }
                if !self.sunk.contains(&b.id) {
                    eprintln!(
                        "worldd: {}: {} at ({}, {}, {}) µm, {below} µm below what it stands on",
                        sim::walk::town::BODY_SUNK,
                        replica::world_model::show(b.id),
                        b.pose.position.x,
                        b.pose.position.y,
                        b.pose.position.z
                    );
                }
                Some(b.id)
            })
            .collect();
        let began = now.difference(&self.sunk).count() as u64;
        crate::measures::SUNK.saw(now.len() as u64, began);
        self.sunk = now;
    }

    /// What a restart did with `body`, by name `how` (`resumed`), and the entry on it the next tick writes: on `node`,
    /// from where the log had it to where it is placed or carried.
    fn restarted_as(&mut self, body: Id, how: &'static str, node: Id, from: Vec3, to: Vec3) {
        eprintln!(
            "worldd: restart: {} {how}: from ({}, {}, {}) to ({}, {}, {}) µm",
            replica::world_model::show(body),
            from.x,
            from.y,
            from.z,
            to.x,
            to.y,
            to.z
        );
        self.resumed.push((body, how));
        self.restarts.push((body, how, node, from, to, None));
    }

    /// `moved`, a body a restart places on `floor` (not yet added), moved to the nearest point of that floor at least
    /// its least distance from the widest body standing near enough to matter (`Size::apart_mm`, each body by its own
    /// class, #6376; `sim::slots::clear_spot`, within [`RESTART_SEARCH`]), so two bodies placed at one nearest point
    /// never stand in each other; left where it is when it is already that far from each body there by the pair's own
    /// sum, or no such point is near.
    fn free_near(&self, floor: &sim::mover::Surface, moved: Moved, build: Build) -> Moved {
        let p = moved.pose;
        let c = &self.runner.controller;
        let there: Vec<([i64; 2], Size)> = c
            .bodies()
            .filter(|b| b.id != moved.id && b.pose.frame == p.frame)
            .map(|b| {
                let size = c.build(b.id).map_or(Size::Standard, |x| x.size);
                ([b.pose.position.x, b.pose.position.z], size)
            })
            .collect();
        let clear = |(q, other): &([i64; 2], Size)| {
            let (dx, dz) = (
                i128::from(q[0] - p.position.x),
                i128::from(q[1] - p.position.z),
            );
            dx * dx + dz * dz >= i128::from(build.size.apart_mm(*other) * 1000).pow(2)
        };
        if there.iter().all(clear) {
            return moved;
        }
        // The widest only among bodies a point of the search could come within their pair's distance of: one far off
        // on the same floor never widens the room a crowd here must find.
        let apart = there
            .iter()
            .map(|&(q, other)| (q, build.size.apart_mm(other) * 1000))
            .filter(|&(q, apart)| {
                let (dx, dz) = (
                    i128::from(q[0] - p.position.x),
                    i128::from(q[1] - p.position.z),
                );
                dx * dx + dz * dz <= i128::from(RESTART_SEARCH + apart).pow(2)
            })
            .map(|(_, apart)| apart)
            .max()
            .unwrap_or(0);
        let taken: Vec<[i64; 2]> = there.into_iter().map(|(q, _)| q).collect();
        // Never into ground sealed off from the main ground: the nearest clear point that is not.
        let open = |q: [i64; 2]| {
            let at = Vec3::new(q[0], p.position.y, q[1]);
            !sim::mover::Floors::sealed(&self.town, p.frame.node, at, build)
        };
        sim::slots::clear_spot_where(
            floor,
            [p.position.x, p.position.z],
            &taken,
            apart,
            100_000,
            RESTART_SEARCH,
            &open,
        )
        .and_then(|q| {
            floor
                .place_built(
                    moved.id,
                    p.frame,
                    Vec3::new(q[0], 0, q[1]),
                    p.orientation,
                    build,
                )
                .ok()
        })
        .unwrap_or(moved)
    }

    /// A restart's last resort for a body it cannot place again on its own ground (its floor or seat gone, no legal
    /// point on that floor, its support one no body stands on again): placed at the world's `entry`, where Souls are
    /// born, else at the ground's nearest legal point to it, named `resume-entry`, from where the log had it
    /// (`logged`). Refused only when the ground holds no point for its build.
    pub fn add_body_at_entry(
        &mut self,
        family: Family,
        id: Id,
        build: Build,
        entry: Vec3,
        logged: &Pose,
    ) -> R<()> {
        let ground = self.town.ground;
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let s = self
            .town
            .surfaces_for(build.size)
            .and_then(|s| s.get(&ground))
            .ok_or_else(|| Refusal {
                name: "no-surface",
                detail: "the ground for its build".into(),
            })?;
        let moved = legal_near(&self.town, s, id, frame, entry, logged.orientation, build)?;
        let moved = self.free_near(s, moved, build);
        let to = moved.pose.position;
        self.logged.insert(id, *logged);
        self.add_body_built(family, moved, build)?;
        self.restarted_as(id, "resume-entry", ground, logged.position, to);
        Ok(())
    }

    /// Restart, after the seats are added (K18c, #3176): each body the log last had in a seat's slot is handed back
    /// into that slot (its pose's frame names the thing and the slot, C19) from where it was added, at body time `at`,
    /// and its seat is held again. A seat gone or taken leaves it
    /// standing, named in the result.
    pub fn seat_placed(
        &mut self,
        placed: &Placed,
        held: &HeldFrom,
        at: Micros,
    ) -> Vec<(Id, Refusal)> {
        let mut out = Vec::new();
        for (&body, (pose, stance)) in placed {
            if pose.support != Support::Slot || self.runner.controller.body(body).is_none() {
                continue;
            }
            let r = self.slots.restore(
                &mut self.runner.controller,
                body,
                (pose.frame.node, pose.frame.slot),
                Some(pose.position),
                held.get(&body).copied(),
                stance.unwrap_or(Stance::Sit),
                at,
            );
            match r {
                Ok(held) => {
                    if let Some(b) = self.runner.controller.body(body) {
                        self.logged.insert(body, b.pose);
                    }
                    // Held where the log had it, off its place's spot, its way back taken (#7265): named on the body.
                    if let Some(why) = held {
                        self.restarted_as(
                            body,
                            why.name,
                            pose.frame.node,
                            pose.position,
                            pose.position,
                        );
                    }
                    self.let_out_restored(body, pose, at);
                }
                // Its seat gone or taken: it stands where it was added, its seat's stand point or the nearest legal
                // point to it (`serve`'s `recorded_body`), named `resume-stood` on the body. Logged as the log had it
                // (seated), so its next row heals the log.
                Err(e) => {
                    if let Some(b) = self.runner.controller.body(body).map(|b| b.pose) {
                        self.logged.insert(body, *pose);
                        self.restarted_as(
                            body,
                            "resume-stood",
                            b.frame.node,
                            pose.position,
                            b.position,
                        );
                    }
                    out.push((body, e));
                }
            }
        }
        out
    }

    /// #8470: `body`, just handed back into its place from the log (`logged`), where its rise cannot let it out (an
    /// older build's hand-in, which none admits now, #8451): let out along a straight way out to its floor, carried
    /// there, named [`RESUME_LET_OUT`]; with none, held there and named [`RESUME_BOXED_IN`], its refusal in words on
    /// its entry and on the world's error output. Never left to be handed back the same way on every start unsaid.
    /// Logged as the log had it while carried, so a restart before it lands hands it back and lets it out again.
    fn let_out_restored(&mut self, body: Id, logged: &Pose, at: Micros) {
        let c = &self.runner.controller;
        let size = c.build(body).map_or(Size::Standard, |b| b.size);
        let others: Vec<([i64; 2], i64)> = c
            .bodies()
            .filter(|o| o.id != body && o.pose.frame.slot.is_none())
            .map(|o| {
                let other = c.build(o.id).map_or(Size::Standard, |b| b.size);
                (
                    [o.pose.position.x, o.pose.position.z],
                    size.apart_mm(other) * 1000,
                )
            })
            .collect();
        let taken = |p: Vec3| {
            others.iter().any(|(q, r)| {
                let (dx, dz) = (i128::from(q[0] - p.x), i128::from(q[1] - p.z));
                dx * dx + dz * dz < i128::from(*r) * i128::from(*r)
            })
        };
        let out =
            self.slots
                .let_out_restored(&mut self.runner.controller, &self.town, body, &taken, at);
        let Some(b) = self.runner.controller.body(body).map(|b| b.pose) else {
            return;
        };
        match out {
            Ok(sim::slots::LetOut::Rises) => {}
            Ok(sim::slots::LetOut::SetDown(to)) => {
                self.logged.insert(body, *logged);
                self.restarted_as(body, RESUME_LET_OUT, b.frame.node, b.position, to);
            }
            Ok(sim::slots::LetOut::Held(r)) | Err(r) => {
                eprintln!(
                    "worldd: restart: {} held in a place it cannot rise from: {}: {}",
                    replica::world_model::show(body),
                    r.name,
                    r.detail
                );
                self.restart_why
                    .insert(body, format!("{}: {}", r.name, r.detail));
                self.restarted_as(body, RESUME_BOXED_IN, b.frame.node, b.position, b.position);
            }
        }
    }

    /// Every body the controller holds, in id order: those it steps and those resting in a seat's slot (which it keeps
    /// apart), a rising one included, each with its stance when in a slot.
    pub(super) fn every(&self) -> Placed {
        let c = &self.runner.controller;
        c.ids()
            .filter_map(|id| {
                let b = c.body(id)?;
                // A body carried across a link follows the link's line in the frame of the floor it set out from,
                // past that floor's edge: it is kept where it last stood until it lands, so a restart never finds it
                // off its ground. The world's own carries (a step aside, a walk-out) stay on their ground and are
                // written as they go.
                let pose = match self.logged.get(&id) {
                    Some(p) if c.carrying(id).is_some() => *p,
                    _ => b.pose,
                };
                let stance = match pose.support {
                    Support::Slot => self.slots.stance(id),
                    _ => self.sleeping.contains_key(&id).then_some(Stance::Lie),
                };
                Some((id, (pose, stance)))
            })
            .collect()
    }

    /// Where each body is now, a seated one with its stance: what a checkpoint carries (K18c, #3176).
    /// No body moving for an intent or for the wind-down, and no sit or rise waiting for its reach (O2).
    pub fn still(&self) -> bool {
        self.live.is_empty()
            && self.wind_moves.is_empty()
            && self.waiting.is_empty()
            && self.step_back.is_empty()
    }
}
