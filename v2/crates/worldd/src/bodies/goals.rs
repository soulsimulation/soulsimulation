//! Where a body that is sent somewhere goes: the place by a thing, a spot on it, open ground.

use super::*;

impl Bodies {
    /// Route searches the planner ran so far, off the clock (K18b).
    pub fn searched(&self) -> u64 {
        self.planner.searched
    }

    /// Body times and batch counts where a free-running clock took fewer of the planner's batches than were out, since
    /// the last call: the recorder's `Planned` inputs (K18b).
    pub fn late(&mut self) -> Vec<(Micros, u64)> {
        std::mem::take(&mut self.late)
    }

    /// Hands a batch to the planner, counted (S8).
    pub(super) fn send(&mut self, mut w: Wants) {
        for (body, _, order) in &w.places {
            let size = self.town.size_of(body.id);
            if size > Size::Standard && self.walked_to.contains_key(order) {
                let classes = self.preset_classes.range(..size).copied().collect();
                w.narrow.insert(
                    *order,
                    sim::planner::NarrowAsk {
                        abilities: self.town.water.has(body.id),
                        classes,
                    },
                );
            }
        }
        w.locks = Arc::clone(&self.town.locks);
        let before = self.planner.pending();
        self.planner.send(w);
        self.sent += (self.planner.pending() - before) as u64;
    }

    /// The planner's answers taken for the next tick: those [`Bodies::schedule`] names for this body tick, else every
    /// batch out, waiting at most [`Bodies::wait`] for each; a shortfall is kept for the recorder.
    pub(super) fn take(&mut self) {
        let at = self.runner.now;
        let before = self.planner.pending();
        let mut p = match self.schedule.remove(&at) {
            Some(n) => self
                .planner
                .take_n(usize::try_from(n).unwrap_or(usize::MAX)),
            None => {
                let out = self.planner.pending();
                let p = self.planner.take(self.wait);
                let left = self.planner.pending();
                if left > 0 {
                    self.late.push((at, (out - left) as u64));
                }
                p
            }
        };
        self.taken += (before - self.planner.pending()) as u64;
        // A previous map's route, line, reach or form result cannot enter any current cache.
        p.keep_map(&self.form_map);
        // A replaced move's in-flight answer cannot be used by a newer order on the same body/fixture/slot.
        p.reach.retain(|(body, thing, slot, order), _| {
            self.waiting
                .iter()
                .any(|w| w.body == *body && w.place == Some(*thing) && w.id == *order)
                || (self
                    .live
                    .get(body)
                    .is_some_and(|(id, l)| id == order && matches!(l, Live::Place(_)))
                    && self
                        .slots
                        .held_place(*body)
                        .is_some_and(|p| p.thing == *thing && p.place.slot == *slot))
        });
        self.reached.extend(p.reach.iter().map(|(k, v)| (*k, *v)));
        for (key, answer) in std::mem::take(&mut p.forms) {
            if self
                .form_answers
                .get(&key)
                .is_none_or(|old| old.generation <= answer.generation)
            {
                self.form_answers.insert(key, answer);
            }
        }
        self.planned.merge(p);
    }

    /// A walk still going, or a sit or a rise still waiting for its reach, for an earlier intent gives way to a new
    /// move: it ends `claim-taken`.
    pub(super) fn replace(&mut self, body: Id) {
        if let Some(k) = self.waiting.iter().position(|w| w.body == body) {
            let w = self.waiting.remove(k);
            self.approach.remove(&w.id);
            self.still_sit.remove(&w.id);
            self.sit_told.remove(&w.id);
            self.ended.push((w.id, Err("claim-taken".into())));
        }
        if let Some(&(old, Live::Walk)) = self.live.get(&body) {
            self.runner.end_order(body);
            self.live.remove(&body);
            self.walked_to.remove(&old);
            self.approach.remove(&old);
            self.ended.push((old, Err("claim-taken".into())));
        }
    }

    /// A walk to point `p` of the open ground (FOR-FABLE 14, `walk x,z`): to the ground a body may stand on at that
    /// point on the plan, the open ground's or a floor's, whichever is nearest the walker's own level (a Soul on a
    /// frame's standing place sent to a point 2 m from its foot climbs down; one on a deck sent to a point on it stays
    /// up). A point in a doorway's or a stair's clearance is walked to as before (#5254: moved out to a walker's
    /// clearance, ended `walk.goal-moved`), and so is one with no ground under it within a walker's goal tolerance
    /// of ground a body stands on ([`STOPPED_SHORT_MM`]), on that ground's level (#5596: a raised floor's, not the
    /// open ground cut out under it). One where a thing stands (#11675), or too close to a wall or a floor's edge for the
    /// walker's size (#11757), goes beside it on the same storey ([`Bodies::beside_thing`]), when `sent` there by an order: a place the world gives (a member's in an activity, a
    /// seat's stand point) is that place or none. Any other is refused `walk.no-ground-there`, naming the
    /// nearest point the walker may stand on and reach on the spot tables' rings out to 7 m (map lookups only). With the
    /// target, what stands at the point when the walk goes beside it, read once here for the walk's end.
    ///
    /// Where the ground itself is `meant` (#11941: its target stands on the ground, or it went there and is sent on), no floor
    /// over the point is the goal while there is ground to stand on there: whoever is on a balcony and follows
    /// somebody in the street goes down to the street.
    pub(super) fn ground_point(
        &mut self,
        body: Id,
        p: Vec3,
        sent: bool,
        meant: bool,
    ) -> R<(Target, Option<Beside>)> {
        let ground = self.town.ground;
        let Some(b) = self.runner.controller.body(body).cloned() else {
            return Ok((Target::new(ground, p), None));
        };
        // A point in a passage's clearance on the open ground (#5254) as before: the spot tables move it out. One on
        // a floor above the ground goes to that floor (the top of a frame's ladder is in the ladder's clearance).
        let passage = self.town.passage_at(ground, p).is_some();
        if meant
            && !passage
            && let Some((node, at)) = self.town.view_for(body)?.ground_under(&b, p)
        {
            return Ok((Target::new(node, at), None));
        }
        if sent && let Some(by) = self.beside_thing(body, p, meant) {
            return Ok((Target::new(by.node, by.at), Some(by)));
        }
        let near = i64::try_from(STOPPED_SHORT_MM).unwrap_or(0) * 1000;
        let view = self.town.view_for(body)?;
        if meant && !passage && view.ground_near(&b, p, near) {
            return Ok((Target::new(ground, p), None));
        }
        match view.level_under(&b, p) {
            Some((node, at)) if node != ground || !passage => {
                return Ok((Target::new(node, at), None));
            }
            _ if passage => return Ok((Target::new(ground, p), None)),
            _ => {}
        }
        // Ground within a walker's goal tolerance: the level it is on, the point in its frame (#5596: a point in the
        // clearance of a raised floor's wall is walked to on that floor, not on the open ground beside the building).
        if let Some((node, at)) = view.level_near(&b, p, near) {
            return Ok((Target::new(node, at), None));
        }
        let (pitch, far) = (sim::spots::PITCH, sim::spots::PITCH * sim::spots::RINGS);
        let nearest = match view.standable_near(&b, p, pitch, far) {
            Some(s) => format!(
                "the nearest point to stand on: x={} z={} mm; next: act walk:{},{}",
                s.x / 1000,
                s.z / 1000,
                (s.x / 1000) as f64 / 1000.0,
                (s.z / 1000) as f64 / 1000.0
            ),
            None => format!(
                "no point to stand on within {} m of it; next: look, then walk to something it lists",
                far / 1_000_000
            ),
        };
        Err(Refusal {
            name: "walk.no-ground-there",
            detail: format!(
                "no ground to stand on at x={} z={} mm; {nearest}",
                p.x / 1000,
                p.z / 1000
            ),
        })
    }

    /// #11675: where `body`'s walk to point `p` of the open ground goes when a thing stands there or a wall is too near
    /// ([`sim::walk::town::View::beside_thing`]), but in a passage's clearance, which moves it out of its own.
    fn beside_thing(&mut self, body: Id, p: Vec3, meant: bool) -> Option<Beside> {
        let b = *self.runner.controller.body(body)?;
        let radius = self.town.size_of(body).radius_mm();
        if self.town.passage_at(self.town.ground, p).is_some() {
            return None;
        }
        let near = i64::try_from(STOPPED_SHORT_MM).unwrap_or(0) * 1000;
        self.town
            .view_for(body)
            .ok()?
            .beside_thing(&b, radius, p, near, meant)
    }

    /// Where a walk to `node` goes: `point` in its frame, on a node a body stands on (`no-surface` on any other); with none, the stand point of `node`'s seat; else a free
    /// standing spot in `node` (C14): its middle by E2's shared library (`replica::select`, a client's answer at the
    /// same version), for N9's table to grant the nearest free legal standing spot to, the same every run.
    ///
    /// #8513: where a thing is comes from `world` ([`Bodies::thing_now`]), never from the walking map's own tree; where
    /// a body may stand near it is still the map's, asked of the planner for the target this returns. A thing out of
    /// sight in a closed container is refused as a node the asker's copy does not have; one in a hand is walked to as
    /// its holder is; a place taken back while its thing is carried is never the goal.
    pub(super) fn goal(
        &mut self,
        world: Option<&World<'_>>,
        body: Id,
        node: Id,
        point: Option<Vec3>,
    ) -> R<Target> {
        // #8833: a point is asked what a thing is. A node a closed container keeps from the asker is one its copy
        // does not have, with a point as without; and a point is walked to only on a node a body stands on (the open
        // ground, a floor, a deck, the floor of a thing that moves), which is what a refusal's place to stand names.
        if world.is_some_and(|w| w.hides(node, body)) {
            return Err(out_of_copy(node));
        }
        if let Some(p) = point {
            if node == self.town.ground {
                let sent = world.is_some();
                return self.ground_point(body, p, sent, true).map(|(to, _)| to);
            }
            if !self.town.surfaces.contains_key(&node) && !self.town.map.is_floor(node) {
                return Err(refusal("no-surface", node));
            }
            return Ok(Target::new(node, p));
        }
        // The stand point of the free slot the world picks for `body` (C19), else of the thing's seat. Never a place
        // taken back while its thing is carried (#8726, #8513).
        let offered = !self.slots.withheld(node);
        let free = offered
            .then(|| self.slots.free(&self.runner.controller, body, node))
            .flatten()
            .and_then(|slot| {
                // (of one that moves with its cabin, at the stop nearest to the body: #12107)
                let from = self.stands_by(body, node);
                self.slots.place_by(node, slot, from)
            });
        if let Some(s) = free {
            return s.stand().map(|p| Target::new(s.floor, p));
        }
        // None free: where one can stand by it (#8794), before where nobody can; beside whoever is in it (#11914).
        let taken = offered
            .then(|| {
                let mut of = self.slots.places_of(node);
                let slot = of
                    .find(|p| !self.slots.no_ground(node, p.place.slot))
                    .or_else(|| self.slots.place(node))?
                    .place
                    .slot;
                self.slots.place_by(node, slot, self.stands_by(body, node))
            })
            .flatten();
        if let Some(s) = taken {
            let (to, end) = (Target::new(s.floor, s.stand()?), s.walk_end()?);
            return Ok(self.off_sitters(body, s.floor, end).unwrap_or(to));
        }
        // 0.133 Q2: a walk to another Soul's body ends beside it, at speaking distance on the walker's side (a seated
        // one: at the thing it sits in); a walk to a building ends inside it, in its main room.
        if node != body
            && let Some((frame, at)) = self.pose(node)
        {
            if self.slots.held_by(node).is_some() {
                return self.goal(world, body, frame, None);
            }
            let from = self.pose(body).filter(|(f, _)| *f == frame).map(|(_, p)| p);
            return Ok(Target::new(frame, beside(at, from, SPEAKING)));
        }
        // The world's root is the whole world, not somewhere in it: refused by name, never its largest room.
        let tree = &self.town.tree;
        if tree.node(tree.root()).is_some_and(|n| n.id() == node) {
            return Err(refusal("move.whole-world", node));
        }
        // A landform or another place on the ground (a range, a sea, a lake, a wood, a square, a path): a walk to it
        // ends at its edge, on the open ground, wherever the walker stands (a floor too). First on it at the point of
        // its edge nearest the walker, when its middle is ground the walker may stand on and reach, or was before
        // something was put there: an area [`select::GAP`] inside its outline, a line on itself, so a walk to a square,
        // a wood or a path ends on it. Where something stands at that point, on it where it is free nearest that point
        // ([`ground_within`]), else at its middle, else nearest that, else on a floor over it there (a deck that covers
        // it whole). With none of these, and things all over it, it is refused by name ([`Covered`]): never done from
        // outside.
        // Where it is no place to stand or the walker's walk cannot reach it (a sea, a ridge), and where one thing
        // covers it whole (a tower's own plot), from the point stood back [`select::GAP`] outside its edge (a wide
        // line's side) it steps back
        // toward the walker a metre at a time to the first point a body may stand on that the walker's walk may reach
        // (`View::stand_reached`, no route search): the nearest walkable point at its edge on the walker's way there.
        // A walker already within it on its ground, or with no such point nearer it, is there. One within it on a floor
        // (a building or a deck standing on it) walks out onto its ground ([`ground_within`], #7123).
        if let Some((half, area)) = place_half_width(tree, node)
            && let Some((frame, at)) = self.sets_out_from(body)
            && let Some(ground) = tree
                .handle(node)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent())
        {
            let here = select::point_in(tree, frame, at, ground)?;
            let gap = select::gap(tree, node, ground, here)?;
            if gap <= half {
                if frame != ground {
                    let on = GroundOf {
                        node,
                        ground,
                        half,
                        from: (frame, at),
                    };
                    if let Some(p) = ground_within(&mut self.town, body, &on, here, None)? {
                        return Ok(Target::new(ground, p));
                    }
                }
                return Ok(Target::new(frame, at));
            }
            let tree = &self.town.tree;
            let (edge, middle) = select::nearest_in(tree, node, ground, here)?;
            let (dx, dz) = (here.x - edge.x, here.z - edge.z);
            let len = (i128::from(dx).pow(2) + i128::from(dz).pow(2))
                .isqrt()
                .max(1);
            let along = |s: i128| {
                let s = s.min(len);
                let k = |d: i64| i64::try_from(i128::from(d) * s / len).unwrap_or(0);
                Vec3::new(edge.x + k(dx), 0, edge.z + k(dz))
            };
            let first = i128::from(half.saturating_add(select::GAP));
            let on = if area { -i128::from(select::GAP) } else { 0 };
            let from = (frame, at);
            // On it only when it is ground to stand on: its middle is (a square, a wood, a path), not a sea's or a
            // mountain's (its slopes may be on the map and still no way up).
            let stood = self
                .town
                .view_for(body)?
                .stand_reached(ground, middle, from);
            let walkable = stood.is_some();
            // First-day round 2 (0.139): a district round water (a harbour, its middle the sea between its piers) is
            // walked into by the nearest area it holds whose middle the walker may stand on and reach (its
            // boardwalk), the same way; stood back from, it ended over its border, in the park beside it. Only an
            // area within [`INNER_REACH`] of the edge the walker comes to: a river's bridge far along it is not.
            if area
                && !walkable
                && let Some(inner) =
                    inner_ground(&mut self.town, body, node, ground, here, edge, from)?
            {
                return self.goal(world, body, inner, None);
            }
            // Ground under what stands at its middle is ground to stand on.
            let over = built_over(&mut self.town, body, middle)?;
            if walkable || over.is_some() {
                let town = &mut self.town;
                let edge_on = along(on);
                if let Some(p) = town.view_for(body)?.stand_reached(ground, edge_on, from) {
                    return Ok(Target::new(ground, p));
                }
                // On a line is within a step of it, however narrow it is kept.
                let near = if area { half } else { half.max(select::GAP) };
                let on = GroundOf {
                    node,
                    ground,
                    half: near,
                    from,
                };
                let mut covered = Covered {
                    all: over.is_some(),
                    whole: over.unwrap_or_default(),
                };
                if let Some(p) = ground_within(town, body, &on, edge_on, Some(&mut covered))? {
                    return Ok(Target::new(ground, p));
                }
                if let Some(p) = stood {
                    return Ok(Target::new(ground, p));
                }
                if let Some(p) = ground_within(town, body, &on, middle, Some(&mut covered))? {
                    return Ok(Target::new(ground, p));
                }
                if let Some(b) = self.runner.controller.body(body) {
                    let view = town.view_for(body)?;
                    let level = |p: Vec3| view.level_reached(b, p).filter(|(on, _)| *on != ground);
                    let floor = level(edge_on).or_else(|| level(middle));
                    if let Some((floor, at)) = floor {
                        return Ok(Target::new(floor, at));
                    }
                }
                // Under one thing alone it is that thing's place: walked to beside it.
                if covered.all && covered.whole.is_empty() {
                    return Err(Refusal {
                        name: "walk.no-ground-there",
                        detail: format!(
                            "{} is built over: nowhere to stand on it that this body can reach within {} m of its \
                             nearest edge or of its middle; next: look, then walk to what stands on it",
                            replica::world_model::show(node),
                            OFF_FLOOR / 1_000_000
                        ),
                    });
                }
            }
            let view = self.town.view_for(body)?;
            let mut tries = (0..).map(|k| first + k * 1_000_000);
            while let Some(s) = tries.next().filter(|s| *s < len) {
                if let Some(p) = view.stand_reached(ground, along(s), from) {
                    return Ok(Target::new(ground, p));
                }
            }
            // None nearer it that the walker may reach: it stands as near as it can get.
            return Ok(Target::new(frame, at));
        }
        match self.thing_now(world, node)? {
            // In a hand: the walk goes to the one who holds it, as a walk to that body does; in its own, it is there.
            ThingAt::Held(holder) if holder == body => self
                .pose(body)
                .map(|(frame, at)| Target::new(frame, at))
                .ok_or_else(|| refusal("body-unknown", body)),
            ThingAt::Held(holder) => self.goal(world, body, holder, None),
            // A floor that is ground cover, far from its own point: the thing it is of, whose shape says where it lies.
            ThingAt::At(t) => match self.far_cover(world, node, t) {
                Some(of) => self.goal(world, body, of, None),
                None => Ok(self
                    .on_floor(body, node, t)
                    .or_else(|| self.off_low(world, body, node, t))
                    .unwrap_or(t)),
            },
        }
    }

    /// Where a walk of `body` sets out from: where it stands, or, for one the world itself is moving onto a floor (the step
    /// off a seat, a climb out), where that lands (#12433). On the way there it is over the seat, where nobody stands, so
    /// from there the map knows no way to anywhere.
    fn sets_out_from(&self, body: Id) -> Option<(Id, Vec3)> {
        let c = &self.runner.controller;
        (c.carried(body)
            .then(|| c.landings().find(|(who, ..)| *who == body)))
        .flatten()
        .map(|(_, node, at)| (node, at))
        .or_else(|| self.pose(body))
    }

    /// #12433: where `body`, whose walk to place `node` (a lawn, a square, a wood, a lake) has ended, is to go on to: what a
    /// walk there from here aims at now, when that is nearer the place than here by more than [`OFF_PLACE_MM`]. None on
    /// the place, as near it as a walk gets (a lake's shore), and for a walk to anything else.
    pub(super) fn place_goes_on(
        &mut self,
        world: Option<&World<'_>>,
        body: Id,
        node: Id,
    ) -> Option<Target> {
        place_half_width(&self.town.tree, node)?;
        let (frame, at) = self.pose(body)?;
        let gap = |b: &Self, on: Id, p: Vec3| select::gap(&b.town.tree, node, on, p).ok();
        let here = gap(self, frame, at)?;
        if here <= OFF_PLACE_MM * 1_000 {
            return None;
        }
        let to = self.goal(world, body, node, None).ok()?;
        let there = gap(self, to.node, to.point())?;
        (here - there > OFF_PLACE_MM * 1_000).then_some(to)
    }

    /// #8513: where thing `node` is now, for a walk's start, its end and its answer alike: read from the world's tree
    /// (`world`), in which every take, set-down, move and create is written. With no world beside these bodies (a
    /// bench of bodies alone) the walking map's tree is the only tree there is. In a body's hand at any depth: that
    /// body. Else the middle of its shape (a building: of its main room), in the node a body beside it stands in.
    /// Costs one walk up the thing's ancestors and one shape; asked only for a walk that names a thing, when it
    /// starts and when it ends (and once per time it is sent on, at most [`WALK_AGAIN`]): nothing per tick.
    fn thing_now(&self, world: Option<&World<'_>>, node: Id) -> R<ThingAt> {
        let tree = world.map_or(&self.town.tree, |w| w.tree);
        if let Some(holder) = self.holder_of(tree, node) {
            return Ok(ThingAt::Held(holder));
        }
        let node = main_room(tree, node).unwrap_or(node);
        let r = select::resolve(tree, &Spot::Middle(node), None, &|_, _| false)?;
        match spot::once(&r) {
            spot::Spot::Stand(t) => Ok(ThingAt::At(t)),
            spot::Spot::Slot { .. } => Err(refusal("move.no-point", node)),
        }
    }

    /// #11905: the thing whose floor `node` is, where that floor is ground cover (a footpath, a low deck: the open ground is
    /// walked there, and the map has no patch of it) and lies all farther than [`FLOOR_NEAR`] from its own point `t`.
    fn far_cover(&self, world: Option<&World<'_>>, node: Id, t: Target) -> Option<Id> {
        let tree = world.map_or(&self.town.tree, |w| w.tree);
        let n = tree.node(tree.handle(node)?)?;
        if self.town.map.is_floor(node) || !n.fields().contains_key(&select::F_SURFACES) {
            return None;
        }
        let gap = select::gap(tree, node, t.node, t.point()).ok()?;
        (n.parent()).filter(|&of| gap > FLOOR_NEAR * 1_000 && of != self.town.ground)
    }

    /// #11905: where a walk to floor `node` goes when its own point `t` is nowhere on it: the point on it nearest `body`. A deck
    /// laid by its outline alone has its own point at the origin of what it stands on, however far off that is; so a walk
    /// to it was refused for having no ground near. `None` for any other node, and for a floor that has a place to
    /// stand near its own point.
    fn on_floor(&self, body: Id, node: Id, t: Target) -> Option<Target> {
        /// How far off `body` may be, mm.
        const ANY: i64 = 10_000_000;
        let map = &self.town.map;
        if !map.is_floor(node)
            || t.node == node && map.floor_spot(node, t.point(), FLOOR_NEAR).is_some()
        {
            return None;
        }
        let (frame, at) = self.pose(body)?;
        let from = select::point_in(&self.town.tree, frame, at, node).ok()?;
        let [x, y, z] = map.floor_spot(node, from, ANY)?.at.map(|mm| mm * 1000);
        Some(Target::new(node, Vec3::new(x, y, z)))
    }

    /// #8812: where a walk to thing `node` at `t` ends when the walkers' ground does not go round it: the thing has
    /// boxes of its own, all lower than a step ([`sim::ground::STEP`]) and none wide enough to stand on
    /// ([`sim::ground::scene::wide`], as the ground does), and a body may stand at its middle. Beside it, a body's radius and
    /// the walk's clearance off its shape, where the granted place would be on top of it: on the walker's side, else the
    /// nearest side to that of eight, the first where a body may stand with nothing between it and the thing
    /// ([`sim::walk::town::View::stand_beside`]). `None` with no such side (a thing walled in), and for any other thing:
    /// the place is the spot table's. Read once as a walk starts (and as it is sent on): its boxes, then for each side
    /// tried at most [`OFF_LOW_STEPS`] measures of its shape and one short walk.
    fn off_low(
        &mut self,
        world: Option<&World<'_>>,
        body: Id,
        node: Id,
        t: Target,
    ) -> Option<Target> {
        use sim::ground::{MARGIN, STEP, scene};
        let at = t.point();
        let tree = world.map_or(&self.town.tree, |w| w.tree);
        let (h, floor) = (tree.handle(node)?, tree.handle(t.node)?);
        let boxes = scene::solids_under(tree, h, floor).ok()?;
        let foot = boxes.iter().map(|b| b.y0).min()?;
        let high = |b: &scene::Solid| b.y1 - foot > STEP * 1000;
        if boxes.iter().any(|b| high(b) || scene::wide(b)) {
            return None;
        }
        let room = (self.town.size_of(body).radius_mm() + MARGIN) * 1000;
        let from = self
            .pose(body)
            .filter(|(f, _)| *f == t.node)
            .map(|(_, p)| p);
        if !self.town.view_for(body).ok()?.on_map(t.node, at) {
            return None;
        }
        for side in [0, 1, -1, 2, -2, 3, -3, 4] {
            let tree = world.map_or(&self.town.tree, |w| w.tree);
            let Some(p) = off_side(tree, node, t, from, room, side) else {
                continue;
            };
            let view = self.town.view_for(body).ok()?;
            if let Some(p) = view.stand_beside(t.node, p, at) {
                return Some(Target::new(t.node, p));
            }
        }
        None
    }

    /// The bodies in places on floor `floor` (seated, lying, or standing in one) other than `body`, each with the least
    /// distance `body` keeps from it at rest, µm ([`Size::apart_mm`]): #11914.
    fn sitters(&self, body: Id, floor: Id) -> Vec<([i64; 2], i64)> {
        let mine = self.town.size_of(body);
        (self.slots.in_places_on(floor, body).into_iter())
            .map(|(who, at)| (at, mine.apart_mm(self.town.size_of(who)) * 1000))
            .collect()
    }

    /// #11914: where a walk to `at` on floor `floor` (µm, its frame), the standing point of a place that is taken, ends
    /// when that point is nearer whoever is in a place there than two bodies at rest keep: the nearest point to it, on
    /// rings [`sim::spots::REACH_PITCH`] apart out to [`OFF_SITTER`] and on each ring the one nearest the walker, that is
    /// clear of them all and that nobody has taken ([`Self::taken_by`]), where a body may stand with no wall between it
    /// and `at` ([`sim::walk::town::View::stand_beside`], asked of [`OFF_SITTER_TRIES`] at most; of the nearest ground,
    /// where nobody can stand on `at`). `None` when `at` is clear of them, and when there is no such point: the walk goes
    /// to `at`, and its end says that others held it off ([`Self::in_sitters`]).
    fn off_sitters(&mut self, body: Id, floor: Id, at: Vec3) -> Option<Target> {
        let near = OFF_SITTER + Size::Giant.apart_mm(Size::Giant) * 1000;
        let sitters: Vec<_> = (self.sitters(body, floor).into_iter())
            .filter(|(q, _)| flat2([at.x, at.z], *q) <= i128::from(near).pow(2))
            .collect();
        // A walk is done within `AT_SPOT` of its place.
        let clear = |p: [i64; 2]| {
            let room = |apart: i64| i128::from(apart + skills::route::AT_SPOT);
            (sitters.iter()).all(|&(q, apart)| flat2(p, q) >= room(apart).pow(2))
        };
        if clear([at.x, at.z]) {
            return None;
        }
        let from = self
            .pose(body)
            .filter(|(f, _)| *f == floor)
            .map_or(at, |(_, p)| p);
        let pitch = sim::spots::REACH_PITCH;
        let n = OFF_SITTER / pitch;
        let mut points: Vec<(i64, i128, [i64; 2])> = (-n..=n)
            .flat_map(|i| (-n..=n).map(move |j| (i, j)))
            .map(|(i, j)| {
                let p = [at.x + i * pitch, at.z + j * pitch];
                ((i * i + j * j).isqrt(), flat2(p, [from.x, from.z]), p)
            })
            .filter(|&(ring, _, p)| ring <= n && clear(p))
            .collect();
        points.sort_unstable();
        // Only those near enough to take one of the points.
        let mut takers = self.takers(body, floor);
        let gap = |p: Vec3, [from, to]: [Vec3; 2]| sim::spots::to_segment(p, from, to);
        takers.retain(|&(_, along, room)| gap(at, along) <= OFF_SITTER + room);
        let free = |p: Vec3| (takers.iter()).all(|&(_, along, room)| gap(p, along) >= room);
        let view = self.town.view_for(body).ok()?;
        let by = match view.on_map(floor, at) {
            true => at,
            false => view.stand_near(floor, at, OFF_SITTER, None)?,
        };
        (points.into_iter())
            .map(|(_, _, [x, z])| Vec3::new(x, at.y, z))
            .filter(|p| free(*p) && view.on_map(floor, *p))
            .take(OFF_SITTER_TRIES)
            .find_map(|p| view.stand_beside(floor, p, by))
            .map(|p| Target::new(floor, p))
    }

    /// Whether `body`, its walk to `node` over, stands nearer somebody in a place than two bodies at rest keep, where
    /// `node` is a thing with every place taken or a body in one of its places (#11914). Who walks to a free place
    /// stands where that place has it stand.
    pub(super) fn in_sitters(&self, body: Id, node: Id) -> bool {
        let thing = self.slots.held_by(node).unwrap_or(node);
        let taken = !self.slots.withheld(thing)
            && self.slots.place(thing).is_some()
            && self
                .slots
                .free(&self.runner.controller, body, thing)
                .is_none();
        taken
            && self.pose(body).is_some_and(|(floor, at)| {
                (self.sitters(body, floor).into_iter())
                    .any(|(q, apart)| flat2([at.x, at.z], q) < i128::from(apart).pow(2))
            })
    }

    /// The body that holds `node` in `tree`: the nearest body above it, at any depth (a thing in a bag in a hand).
    pub(super) fn holder_of(&self, tree: &Tree, node: Id) -> Option<Id> {
        let above = |id: Id| tree.handle(id).and_then(|h| tree.node(h))?.parent();
        let mut at = above(node);
        while let Some(p) = at {
            if self.runner.controller.body(p).is_some() {
                return Some(p);
            }
            at = above(p);
        }
        None
    }

    /// #8513: where thing `node` itself is in the world ([`Bodies::thing_now`]), wherever the walker stands: the node
    /// it is in and its point there, or its holder's. What a walk to it (or to a place it offers) is sent to, read
    /// again as the walk ends. None for a walk with no world beside it, to a body, to a landform or a named place on
    /// the ground (they do not move, and their goals depend on where the walker stands), and for a thing out of `body`'s
    /// sight.
    pub(super) fn thing_spot(
        &self,
        world: Option<&World<'_>>,
        body: Id,
        node: Id,
    ) -> Option<(Id, Vec3)> {
        let w = world?;
        if w.hides(node, body)
            || self.pose(node).is_some()
            || place_half_width(&self.town.tree, node).is_some()
        {
            return None;
        }
        match self.thing_now(world, node).ok()? {
            ThingAt::Held(holder) => self.pose(holder),
            ThingAt::At(t) => Some((t.node, t.point())),
        }
    }

    /// What the world knows of `ask` by `body`, for `replica::move_check::check`, the check a client runs (R8).
    /// #8513: whether its target is there is read from the world (a thing made after the walking map was built is in
    /// it); one out of sight in a closed container is not. Its owner may walk to one (#8812), and no more: a body sat or
    /// lying on a thing names it to everybody by its own pose, so it sits and lies only on what everyone may see
    /// ([`crate::closed::Closed::hidden_from_all`]). It walks to what its own Soul may see
    /// ([`crate::closed::Closed::sight`]).
    pub(super) fn seen(&self, world: Option<&World<'_>>, body: Id, ask: &Ask) -> Seen {
        let t = ask.target();
        Seen {
            has: t.is_some_and(|t| match world {
                Some(w) => {
                    let hidden = match ask {
                        Ask::Walk { .. } => w.hides(t, body),
                        _ => w.closed.hidden_from_all(w.tree, t),
                    };
                    !hidden && (self.slots.place(t).is_some() || w.tree.handle(t).is_some())
                }
                None => self.slots.place(t).is_some() || self.town.tree.handle(t).is_some(),
            }),
            seated: Some(self.slots.held_by(body).is_some()),
            free: t.and_then(|t| {
                self.slots.place(t)?;
                Some(self.slots.free(&self.runner.controller, body, t).is_some())
            }),
        }
    }

    /// The refusal of a sit or a lie of `body` on `thing` by where the thing is (#3915): `thing-missing`, as of any other
    /// act, where its Soul does not see it, else [`crate::acts::out_of_sight`]'s, as for a creator, who sees everything.
    /// `None` where no world is asked.
    pub(super) fn no_rest_on(
        &self,
        world: Option<&World<'_>>,
        actor: Actor,
        body: Id,
        thing: Id,
    ) -> Option<Refusal> {
        let w = world?;
        let there = self.slots.place(thing).is_some() || w.tree.handle(thing).is_some();
        let god = matches!(actor, Actor::Creator(_));
        if !there || (!god && w.hides(thing, body)) {
            return Some(Refusal {
                name: "thing-missing",
                detail: crate::acts::gone_words(thing),
            });
        }
        crate::acts::out_of_sight(w.tree, w.closed, thing)
    }
}
