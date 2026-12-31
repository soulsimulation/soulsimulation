//! What a body reaches, by the [`Sight`] of a tick: with its hands, in its seat, on a deck.

use super::*;

impl Sight<'_> {
    /// Whether floors `a` and `b` share one frame: the same node, or two floors of one building, each placed at the
    /// building's origin (a storey's height is in its rooms' and things' places).
    pub(super) fn same_frame(&self, a: Id, b: Id) -> bool {
        let at_origin = |id: Id| {
            let n = self.tree.handle(id).and_then(|h| self.tree.node(h))?;
            n.place()
                .is_none_or(|p| p.position == Vec3::ZERO)
                .then(|| n.parent())
                .flatten()
        };
        a == b || at_origin(a).is_some_and(|pa| at_origin(b) == Some(pa))
    }

    /// How far a body standing at `from` on floor `floor` is from thing `target` (C22, #3485): across x and z from
    /// the body's edge (its class's radius from its feet: a hand reaches from the shoulder, not the feet) to the nearer of the thing's point `point` its entry names and its nearest surface, the
    /// box its entry's `geometry.bounds_mm` gives (centred on its place), each turned with the thing and carried onto
    /// that floor ([`View::on_floor`]) or another floor of its building; and in height, how far the point or the box
    /// lies outside the body's reach above and below its feet ([`off_height`]), so a thing on the floor above or
    /// below is out of reach however near across x and z. `None` when its entry gives neither, or the thing is not
    /// over that floor or its building.
    pub(super) fn to_thing(
        &self,
        body: Id,
        floor: Id,
        from: Vec3,
        target: Id,
        point: &Name,
    ) -> Option<i64> {
        self.with_view(body, |view| {
            let n = self.tree.node(self.tree.handle(target)?)?;
            let entry = entry_in(self.kinds, self.tree, &n)?;
            self.to_thing_in(view, body, floor, from, (&n, &entry), point)
        })?
    }

    /// [`Sight::to_thing`] in `view`, the thing and its entry found.
    pub(super) fn to_thing_in(
        &self,
        view: &View<'_>,
        body: Id,
        floor: Id,
        from: Vec3,
        (n, entry): (&replica::tree::NodeRef<'_>, &Json),
        point: &Name,
    ) -> Option<i64> {
        let build = *self.builds.get(&body)?;
        let target = n.id();
        // A body on one of the thing's own floors (inside a greenhouse, C34 #3599) is in the thing's frame: a floor
        // is placed at its building's origin. Carried up the tree, the point would land on the ground cut out under it.
        let own_floor = self
            .tree
            .handle(floor)
            .and_then(|h| self.tree.node(h))
            .is_some_and(|f| {
                f.parent() == Some(target) && f.place().is_none_or(|p| p.position == Vec3::ZERO)
            });
        let on = |p: Vec3| {
            if own_floor {
                return Some(p);
            }
            // #9075: where the thing is now (on its course, or a thing's that carries it)
            self.carry_now(view, target, p, &|f| self.same_frame(f, floor))
                .map(|(_, p)| p)
                .or_else(|| {
                    // #8563: through the tree's root only to a point in a doorway or stair joined to the body's
                    // floor (a door in the building's wall), never through a shut wall to a thing past it.
                    let q = self.through_root(target, p, floor)?;
                    let (on, at) = self.on_floor(view, target, p)?;
                    view.in_passage_joined(on, at, floor).then_some(q)
                })
        };
        if !drawn_in_parent(n) {
            return sim::reach::to_thing(entry, build, from, point.as_str(), on);
        }
        // A thing drawn over its own shape (a garden bed's area, a river's line, #8187): its named point laid on
        // that shape, as its walks are, its height above the ground under it, as the shape's are; its surface the
        // shape itself ([`drawn_surface`]), not the box its points are laid in, which is the whole of a winding
        // line's or an irregular outline's bounding box.
        let named = um(entry
            .get("points")
            .and_then(|ps| ps.get(point.as_str()))
            .and_then(|p| p.get("at_mm")))
        .and_then(|p| laid_on_drawn_shape(n, entry, p))
        .map(|q| over_ground(view, n, q).unwrap_or(q))
        .and_then(&on);
        let surface = n
            .parent()
            .filter(|&p| !own_floor && self.same_frame(p, floor))
            .and_then(|_| drawn_surface(view, n, entry, from));
        sim::reach::to_named_or_surface(build, from, named, surface)
    }

    /// Point `p` of node `target`'s frame on a floor `keep` keeps, with that floor: the view's floor under it, else,
    /// for a thing of a building with floors (an inner door, #3688), from a body on that building's floor, or a loose
    /// thing the view's tree does not hold (a bench a world placed, #4072), carried from its parent.
    /// #9075: [`Sight::carry`] with `target` where it is at the sight's world time: one on a course of its own, or on a
    /// thing that is, or in a seat that runs, moved by its step ([`running_step`]) in its parent's frame, as
    /// `footprint_walk` and [`Sight::read`] read it.
    pub(super) fn carry_now(
        &self,
        view: &View<'_>,
        target: Id,
        p: Vec3,
        keep: &dyn Fn(Id) -> bool,
    ) -> Option<(Id, Vec3)> {
        let step = running_step(self.tree, self.kinds, target, self.now).unwrap_or(Vec3::ZERO);
        let n = self.tree.node(self.tree.handle(target)?)?;
        match n.parent() {
            Some(parent) if step != Vec3::ZERO => {
                let moved = step_in(self.tree, parent, step)?;
                let (parent, up) = up_one(self.tree, &n, p)?;
                self.carry(view, parent, up.plus(moved).ok()?, keep)
            }
            _ => self.carry(view, target, p, keep),
        }
    }

    fn carry(
        &self,
        view: &View<'_>,
        target: Id,
        p: Vec3,
        keep: &dyn Fn(Id) -> bool,
    ) -> Option<(Id, Vec3)> {
        if let Some(found) = self.on_floor(view, target, p).filter(|(f, _)| keep(*f)) {
            return Some(found);
        }
        let n = self.tree.node(self.tree.handle(target)?)?;
        let (parent, up) = up_one(self.tree, &n, p)?;
        if let Some(found) = self.on_floor(view, parent, up).filter(|(f, _)| keep(*f)) {
            return Some(found);
        }
        self.floor_of(parent, up).filter(|(f, _)| keep(*f))
    }

    /// Point `at` of node `node`'s frame carried up the tree to the first node the view has a surface for (the open
    /// ground, or a building's floor), each slot's point included ([`up_one`]). #4120: up the world's own tree, which
    /// holds every part committed, not the town's: the town takes only parts that change its ground, so a take, a
    /// thing made into a slot, or a thing set down that walkers do not go round never reach it, and a take right
    /// after one was measured to where the thing had been (or to its holder's origin). The town's tree is read only
    /// for a node the world's does not hold.
    pub(super) fn on_floor(&self, view: &View<'_>, node: Id, at: Vec3) -> Option<(Id, Vec3)> {
        let surfaces = view.surfaces();
        let (mut on, mut p) = (node, at);
        let mut below = None;
        for _ in 0..64 {
            if surfaces.contains_key(&on) {
                return self.on_its_deck(view, below, p).or(Some((on, p)));
            }
            let Some(n) = self.tree.handle(on).and_then(|h| self.tree.node(h)) else {
                break;
            };
            below = Some(on);
            (on, p) = up_one(self.tree, &n, p)?;
        }
        view.on_floor(node, at).map(|(f, p, _)| (f, p))
    }

    /// Where a walk to point `at` of node `node`'s frame goes when `node` is no floor but a host (#8529): a thing
    /// another thing is placed in or on, or a body that holds one. The point is resolved through the host to the floor
    /// the host stands on:
    /// - up the world's own tree, each slot's point included ([`up_one`]), to the first node the view has a surface
    ///   for. The world's tree, not the town's (#4120): the town's holds only what changes its ground, so a host set
    ///   down since the start, and every body, has no place in it, and the planner found the point on no floor;
    /// - a body on the way up (the holder of the thing, or of what the thing is in) stands where the controller has
    ///   it, not where the tree placed it at its birth: the walk is to where that body stands on its floor
    ///   ([`Sight::body_on_floor`]), within the walk's reach of it as of any point.
    ///
    /// - the open ground itself, for a thing it holds that stands on a deck: that deck (#11484).
    ///
    /// `None` when `node` is itself such a floor or is not in the world's tree (nothing to resolve), or no floor is
    /// found above it (the planner says so, as before).
    pub(super) fn through_host(
        &self,
        body: Id,
        step: usize,
        node: Id,
        at: Vec3,
    ) -> Option<(Id, Vec3)> {
        let found = self.with_view(body, |view| {
            if view.surfaces().contains_key(&node) {
                let on = self.on_its_deck(view, self.walked_in(body, step, node), at);
                return on.map(|(floor, p)| Host::Floor(floor, p));
            }
            self.host_below(view, None, node, at)
        })??;
        match found {
            Host::Floor(floor, p) => Some((floor, p)),
            Host::Holder(holder) => Some(self.body_on_floor(body, self.bodies.get(&holder)?)),
        }
    }

    /// #8812: what point `at` of node `node`'s frame is on, up the world's own tree (each slot's point included,
    /// [`up_one`]): the first floor the view has a surface for, with the point there, or the body that holds it. The one
    /// reader of where an act's walk goes, whatever it walks to; `None` with neither above it.
    ///
    /// `below`: the thing that `node` holds and the point is one of, where that is known.
    pub(super) fn host_below(
        &self,
        view: &View<'_>,
        mut below: Option<Id>,
        node: Id,
        at: Vec3,
    ) -> Option<Host> {
        let surfaces = view.surfaces();
        let (mut on, mut p) = (node, at);
        for _ in 0..64 {
            if self.bodies.contains_key(&on) {
                return Some(Host::Holder(on));
            }
            if surfaces.contains_key(&on) {
                let (floor, p) = self.on_its_deck(view, below, p).unwrap_or((on, p));
                return Some(Host::Floor(floor, p));
            }
            let n = self.tree.node(self.tree.handle(on)?)?;
            below = Some(on);
            (on, p) = up_one(self.tree, &n, p)?;
        }
        None
    }

    /// Of what `node` holds, the thing that the walk of `body` at step `step` goes to, or that holds it.
    pub(super) fn walked_in(&self, body: Id, step: usize, node: Id) -> Option<Id> {
        let &(at_step, mut thing, _) = self.walks.get(&body)?;
        if at_step != step {
            return None;
        }
        for _ in 0..64 {
            let up = self.tree.node(self.tree.handle(thing)?)?.parent()?;
            if up == node {
                return Some(thing);
            }
            thing = up;
        }
        None
    }

    /// Point `p` of the open ground's frame on the floor of the deck that `thing`, which the ground holds, stands on
    /// (#11484). None where it stands on the ground, and for what the ground does not hold.
    fn on_its_deck(&self, view: &View<'_>, thing: Option<Id>, p: Vec3) -> Option<(Id, Vec3)> {
        let deck = view.deck_under(self.tree, thing?)?;
        Some((deck.floor, deck.carry(p, Quat::IDENTITY)?.0))
    }

    /// Where a body with pose `pose` is, carried by `on` from its frame's node ([`sim::reach::body_now`]): one in a slot
    /// where its slot is at this call's world time, a rider in a seat that runs where its run has it, not where its
    /// seat started (#8917).
    pub(super) fn body_now(
        &self,
        pose: &replica::pose::Pose,
        on: impl Fn(Id, Vec3) -> Option<(Id, Vec3)>,
    ) -> Option<(Id, Vec3)> {
        let within = self.entry_at(pose.frame.node);
        let points = |thing, slot| crate::edit_places::point_of(self.tree, self.kinds, thing, slot);
        sim::reach::body_now(self.tree, pose, within.as_deref(), (&points, self.now), on)
    }

    /// The entry of the thing `node` is.
    fn entry_at(&self, node: Id) -> Option<std::borrow::Cow<'_, Json>> {
        entry_in(
            self.kinds,
            self.tree,
            &self.tree.node(self.tree.handle(node)?)?,
        )
    }

    /// Where body `b` is on a floor, seen for `body`'s build ([`Sight::body_now`], 0.135 E21): a seated, lying or
    /// riding body at its slot's point of the thing it is in now (a rider where its seat's run has it, #8917, and
    /// where that thing's own course has it, #11715), carried onto the floor under it; any other at its pose.
    /// A seat whose entry or floor is not found leaves the pose as it is.
    pub(super) fn body_on_floor(&self, body: Id, b: &Moved) -> (Id, Vec3) {
        let found = self.with_view(body, |view| {
            self.body_now(&b.pose, |n, p| self.carry_now(view, n, p, &|_| true))
        });
        found
            .flatten()
            .unwrap_or((sim::walk::node_of(b), b.pose.position))
    }
}

impl Sight<'_> {
    /// #8563: [`Sight::through_root`] wherever the point lies on the plan: point `p` of node `target`'s frame on
    /// building floor `floor`, when the building's floor nearest its height is `floor`.
    fn root_onto(&self, target: Id, p: Vec3, floor: Id) -> Option<Vec3> {
        let building = self.tree.node(self.tree.handle(floor)?)?.parent()?;
        let p = crate::swing::into_frame(self.tree, target, p, building)?;
        self.floor_of(building, p)
            .filter(|(f, _)| *f == floor)
            .map(|(_, q)| q)
    }

    /// #8563: point `p` of node `target`'s frame on building floor `floor`, in that floor's frame, carried through the
    /// tree's root into the floor's building ([`crate::swing::into_frame`]): when the building's floor nearest the
    /// point's height ([`Sight::floor_of`]) is `floor` and the point is within [`OVER_FLOOR`] of the building's floors
    /// on the plan. A point held anywhere in the tree (a door placed at the world's top, in a building's outer wall) is
    /// found by where it is, not by which node holds it, so a reach and a swing are measured from a body inside as
    /// from one outside. `None` for a floor of no building, another storey, or a point off the building.
    pub(super) fn through_root(&self, target: Id, p: Vec3, floor: Id) -> Option<Vec3> {
        let building = self.tree.node(self.tree.handle(floor)?)?.parent()?;
        let q = self.root_onto(target, p, floor)?;
        let p = crate::swing::into_frame(self.tree, target, p, building)?;
        let floors: Vec<Id> = self
            .tree
            .children(self.tree.handle(building)?)?
            .iter()
            .filter_map(|&c| self.tree.node(c))
            .filter(|f| plain(f.kind()) == import_eden::FLOOR)
            .map(|f| f.id())
            .collect();
        let [x, _, z] = extent(self.tree, &floors)?;
        let near = |v: i64, [lo, hi]: [i64; 2]| lo - OVER_FLOOR <= v && v <= hi + OVER_FLOOR;
        (near(p.x, x) && near(p.z, z)).then_some(q)
    }

    /// How far a body in slot `slot` of `thing` (numbered from 1 in its entry's order, as the places register them) is
    /// from the thing's point `point`, µm: from the body's edge at the seat to the point across x and z, and in height
    /// how far the point lies outside the body's reach above and below its feet, at the seat's stand point's height
    /// (the floor it took the seat from), both in the thing's own frame, so where the thing is placed and how it is
    /// turned change nothing. A point the entry does not declare is the thing itself, which the body is in: 0.
    fn reach_in_slot(&self, body: Id, thing: Id, slot: u64, point: &Name) -> Option<i64> {
        let build = *self.builds.get(&body)?;
        let n = self.tree.node(self.tree.handle(thing)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        sim::reach::in_slot(&entry, build, slot, point.as_str())
    }
}

impl Sight<'_> {
    /// #8300: the space the moving parts of `target` would sweep if its fields `sets` (by number) took those values,
    /// in the thing's frame: each part with its wedge, and how high the parts stand (its entry's `geometry.bounds_mm`;
    /// with none, as high as any body). None when no part would turn.
    pub(super) fn sweeps_of(
        &self,
        target: Id,
        sets: &[(u64, replica::encode::Value)],
    ) -> Option<(
        Vec<(replica::kinds::parts::Part, replica::kinds::parts::Sweep)>,
        i64,
    )> {
        use replica::kinds::parts;
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let number = |field: &str| match entry.get("state")?.get(field)?.get("n")? {
            Json::Int(k) => u64::try_from(*k).ok(),
            _ => None,
        };
        let after = |field: &str| {
            let k = number(field)?;
            let (_, v) = sets.iter().find(|(f, _)| *f == k)?;
            parts::held_words(&entry, field, v)
        };
        let found = parts::sweeps(&entry, &parts::held(&entry, n.fields()), &after);
        if found.is_empty() {
            return None;
        }
        let high = match entry
            .get("geometry")
            .and_then(|g| g.get("bounds_mm"))
            .and_then(Json::arr)
            .and_then(|b| b.get(1))
        {
            Some(Json::Int(h)) => i64::try_from(*h).ok().and_then(|h| h.checked_mul(1000)),
            _ => None,
        };
        Some((found, high.unwrap_or(i64::MAX / 4)))
    }

    /// #8300: the sweeps `found` of `target`'s parts ([`Sight::sweeps_of`]) carried onto floor `floor`, seen for
    /// `body`'s build: each wedge on that floor, with the heights it spans there, from the part's foot up `high` µm. A
    /// floor of the thing's own (a building's) is its frame; any other is reached as a reach is ([`Sight::carry`]): the
    /// ground under the thing, or a floor of the building it stands in, from a body on either side of an outer door.
    /// Empty when the thing stands over no part of that floor (another building's).
    pub(super) fn sweeps_onto(
        &self,
        body: Id,
        target: Id,
        floor: Id,
        (found, high): (
            &[(replica::kinds::parts::Part, replica::kinds::parts::Sweep)],
            i64,
        ),
    ) -> Vec<(replica::kinds::parts::Sweep, [i64; 2])> {
        let own_floor = self
            .tree
            .handle(floor)
            .and_then(|h| self.tree.node(h))
            .is_some_and(|f| {
                f.parent() == Some(target) && f.place().is_none_or(|p| p.position == Vec3::ZERO)
            });
        // #8563: a thing held at the world's top is carried into a building through the tree's root, when its part's
        // pivot lies by the building's floors ([`Sight::through_root`]); the leaf's edge, a part's length past the
        // pivot, goes with it wherever it lies.
        let on = |p: Vec3, by_floors: bool| {
            if own_floor {
                return Some(p);
            }
            self.with_view(body, |view| {
                self.carry(view, target, p, &|f| self.same_frame(f, floor))
            })
            .flatten()
            .map(|(_, q)| q)
            .or_else(|| match by_floors {
                true => self.through_root(target, p, floor),
                false => self.root_onto(target, p, floor),
            })
        };
        found
            .iter()
            .filter_map(|(part, s)| {
                let foot = part.pivot.y;
                let pivot = on(Vec3::new(s.pivot[0], foot, s.pivot[1]), true)?;
                let end = |d: [i64; 2]| {
                    on(Vec3::new(s.pivot[0] + d[0], foot, s.pivot[1] + d[1]), false)
                        .map(|q| [q.x - pivot.x, q.z - pivot.z])
                };
                let carried = replica::kinds::parts::Sweep {
                    pivot: [pivot.x, pivot.z],
                    from: end(s.from)?,
                    to: end(s.to)?,
                    turn_mdeg: s.turn_mdeg,
                };
                Some((carried, [pivot.y, pivot.y.saturating_add(high)]))
            })
            .collect()
    }

    /// #8300: an approach's aim `aim` (on floor `floor`, at the move's point `at`) moved clear of what a part of the
    /// run's thing would sweep, by the body's radius and how near a walk comes to its end ([`skills::route::AT_GOAL`]),
    /// so the body stands outside the swing when the move starts: of the places round the point within a hand's reach
    /// ([`SWING_RINGS_MM`], every [`SWING_STEP_MDEG`]) that are so clear and that the body can stand on and walk to
    /// (#8354), the one nearest the body; with none, the place nearest the aim that is. The walk's floor, its point and
    /// its aim: each place is judged on the floor it lies on ([`sim::walk::View::level_under`]), and a doorway's mouth,
    /// or the door's own doorway, counts as `walk_end`'s mouth search counts it (#8563: by an outer door whose point
    /// lies on the ground in its doorway, every clear place on the ground side is in the swing, and the clear ones lie
    /// on the building's floor, so the walk goes to that floor and the point is carried onto it).
    pub(super) fn clear_of_swing(
        &self,
        body: Id,
        aim: Vec3,
        floor: Id,
        at: Vec3,
        door: Option<Id>,
    ) -> (Id, Vec3, Vec3) {
        let Some((thing, sets)) = self.swing_sets.get(&body) else {
            return (floor, at, aim);
        };
        let Some(found) = self.sweeps_of(*thing, sets) else {
            return (floor, at, aim);
        };
        let sweeps: Vec<_> = self
            .sweeps_onto(body, *thing, floor, (&found.0, found.1))
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        let clear = self.radius_of(body) + skills::route::AT_GOAL;
        let held = |q: [i64; 2]| sweeps.iter().any(|s| s.holds(q, clear));
        if !held([aim.x, aim.z]) {
            return (floor, at, aim);
        }
        let me = self.bodies.get(&body);
        let from = me.map_or(aim, |b| b.pose.position);
        let mine = me.map(sim::walk::node_of);
        // #8354: a place the body can stand on and walk to from where it stands (one map lookup each, no route
        // search): by a door in a wall, half the ring is past the wall, and some of it in the wall. #8563: on the floor
        // the place lies on, which past an outer door's wall is the building's, not the ground's.
        let stands = |q: [i64; 2]| -> Option<(Id, Vec3)> {
            let Some(me) = me else {
                return Some((floor, Vec3::new(q[0], aim.y, q[1])));
            };
            self.with_view(body, |view| {
                let ground = view.ground();
                let p = crate::swing::into_frame(
                    self.tree,
                    floor,
                    Vec3::new(q[0], aim.y, q[1]),
                    ground,
                )?;
                // Asked for on the open ground: the ground there, not a floor over it that is nearer the body (#11941).
                let on = (floor == ground)
                    .then(|| view.ground_under(me, p))
                    .flatten();
                let (node, p) = on.or_else(|| view.level_under(me, p))?;
                let p = view.stand_reached_at_door(
                    node,
                    p,
                    (sim::walk::node_of(me), me.pose.position),
                    door,
                )?;
                // The map snaps a place to its own grid: the place it gives is judged clear of the swing again.
                let on = match node == floor {
                    true => p,
                    false => crate::swing::into_frame(self.tree, node, p, floor)?,
                };
                (!held([on.x, on.z])).then_some((node, p))
            })
            .flatten()
        };
        let gap =
            |q: [i64; 2]| (i128::from(q[0] - from.x)).pow(2) + (i128::from(q[1] - from.z)).pow(2);
        let round = SWING_RINGS_MM.iter().flat_map(|r| {
            (0..360_000 / SWING_STEP_MDEG).filter_map(move |k| {
                let v = replica::pose::Quat::from_yaw_mdeg(k * SWING_STEP_MDEG)
                    .ok()?
                    .rotate(Vec3::new(r * 1000, 0, 0))
                    .ok()?;
                Some([at.x + v.x, at.z + v.z])
            })
        });
        let found = round
            .filter(|q| !held(*q))
            .filter_map(|q| Some((q, stands(q)?)))
            .min_by_key(|(q, (node, _))| (Some(*node) != mine, gap(*q)));
        // With no such place, the aim pushed out of every sweep.
        let swept = || {
            let q = sweeps
                .iter()
                .fold([aim.x, aim.z], |q, s| s.clear_of(q, clear));
            (floor, at, Vec3::new(q[0], aim.y, q[1]))
        };
        match found {
            Some((_, (node, p))) if node == floor => (floor, at, p),
            // The walk goes to the place's own floor, the point carried there through the tree's root (a door at the
            // world's top is in no building's subtree).
            Some((_, (node, p))) => crate::swing::into_frame(self.tree, floor, at, node)
                .map_or_else(swept, |at| (node, at, p)),
            None => swept(),
        }
    }

    /// How far a body keeps clear of a part's sweep, µm: its class's radius.
    pub(super) fn radius_of(&self, body: Id) -> i64 {
        self.builds
            .get(&body)
            .map_or(replica::kinds::sizes::Size::Standard.radius_mm(), |b| {
                b.size.radius_mm()
            })
            * 1000
    }
}

/// Point `at` of `floor`'s frame, µm, in the open ground's (#8746).
pub(crate) fn on_ground(tree: &Tree, floor: Id, ground: Id, at: Vec3) -> Option<Vec3> {
    sim::ground::scene::xform_to(tree, tree.handle(floor)?, tree.handle(ground)?)
        .ok()?
        .point(at)
        .ok()
}

/// What a body reaches for, its thing argument named, and the floor the body stands on with its point there.
pub(super) type Ends = (Id, (Id, Vec3));

impl Sight<'_> {
    /// How far `target` is from `body`, and, when no floor holds both, the two ends ([`Ends`]). To another
    /// body, from feet to feet, each where it is ([`body_where`]: a seated one at its seat); to a thing, from the body's
    /// edge to its point or its nearest surface ([`Sight::to_thing`]), else from its feet to the thing's place
    /// ([`node_where`]); across x and z, and in height beyond the body's reach above and below its feet
    /// ([`off_height`]). Both ends are always read in one frame (#11715): the body's floor's when that floor reaches the
    /// thing, else the zone's.
    pub(super) fn measured(
        &self,
        body: Id,
        target: Id,
        point: &Name,
    ) -> Option<(i64, Option<Ends>)> {
        let me = self.bodies.get(&body)?;
        // C23: a move at the body itself, or at the thing argument its run named.
        let target = match point.as_str() {
            AT_SELF => return Some((0, None)),
            AT_ARG => *self.toward.get(&body)?,
            _ => target,
        };
        // A thing in the body's own hand is within its reach (#3715): a held kettle's switch.
        let parent = self
            .tree
            .handle(target)
            .and_then(|h| self.tree.node(h)?.parent());
        if parent == Some(body) {
            return Some((0, None));
        }
        // A body in a slot of the thing it acts on (a helm and its key, a chess seat and the board) reaches from its
        // seat (0.135 E13): its controller pose is the seat's frame at zero, which measures nothing on any floor.
        if me.pose.support == replica::pose::Support::Slot && me.pose.frame.node == target {
            return self
                .reach_in_slot(body, target, me.pose.frame.slot?, point)
                .map(|d| (d, None));
        }
        // Each body where it is (0.135 E21): a seated one at its slot of the thing it is in, not its slot frame's zero.
        let (floor, a) = self.body_on_floor(body, me);
        if let Some(d) = self.to_thing(body, floor, a, target, point) {
            return Some((d, None));
        }
        // #11715: no floor holds both, so both are read in the zone's one frame, turns and courses included, as intake
        // measures them: never one on its floor and the other in the zone, which is off by where the building stands.
        let at = |b: &Moved| body_where(self.tree, self.kinds, b.id, Some(&b.pose), self.now);
        let from = at(me)?;
        let b = match self.bodies.get(&target) {
            Some(t) => at(t)?,
            None => node_where(self.tree, self.kinds, target, self.now)?,
        };
        let reach = sim::slots::standing_reach(*self.builds.get(&body)?);
        let v = off_height(from.y, reach, b.y, b.y);
        let d = with_height(flat([from.x, from.z], [b.x, b.z]), v);
        Some((d, Some((target, (floor, a)))))
    }

    /// Whether `target` stands on another floor than `body` at `at` (a floor and a point on it), and neither of the two
    /// is in a doorway or on a stair that joins the floors ([`View::in_passage_joined`], as [`Sight::to_thing`] asks of
    /// a point, #8563). A target on no floor is, from a building's floor, and is not from the open ground.
    fn divided(&self, body: Id, (floor, at): (Id, Vec3), target: Id) -> bool {
        let there = (self.bodies.get(&target)).map(|t| self.body_on_floor(body, t));
        if there.is_some_and(|(on, _)| self.same_frame(on, floor)) {
            return false;
        }
        let of = self.tree.handle(floor).and_then(|h| self.tree.node(h));
        let indoors = of.is_some_and(|n| plain(n.kind()) == import_eden::FLOOR);
        self.with_view(body, |view| {
            let there = there
                .or_else(|| {
                    self.carry_now(view, target, Vec3::ZERO, &|f| self.same_frame(f, floor))
                })
                .or_else(|| self.on_floor(view, target, Vec3::ZERO));
            there.map_or(indoors, |(on, p)| {
                !self.same_frame(on, floor)
                    && !view.in_passage_joined(on, p, floor)
                    && !view.in_passage_joined(floor, at, on)
            })
        })
        .unwrap_or(indoors)
    }
}

impl Reach for Sight<'_> {
    fn laid(&self, node: Id, at: Vec3) -> Option<Vec3> {
        let n = self.tree.node(self.tree.handle(node)?)?;
        laid_on_drawn_shape(&n, self.kinds.get(entry_of(&n))?, at)
    }

    fn free_ground(
        &self,
        mine: &sim::forms::free_ground::Lain,
        others: &[sim::forms::free_ground::Lain],
        again: bool,
    ) -> Option<sim::forms::free_ground::Free> {
        self.ground_to_lie(mine, others, again)
    }

    /// #8300: the point on the part where it is now and once moved, the entry as written posed each way.
    fn touch(
        &self,
        target: Id,
        point: &Name,
        sets: &[(u64, replica::encode::Value)],
    ) -> Option<(Vec3, Vec3)> {
        use replica::kinds::parts;
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_as_written(self.kinds, self.tree, &n)?;
        let name = point.as_str().rsplit(':').next()?;
        entry.get("points")?.get(name)?.get("part")?;
        let fields = n.fields();
        let now = parts::held(&entry, fields);
        let number = |field: &str| match entry.get("state")?.get(field)?.get("n")? {
            Json::Int(k) => u64::try_from(*k).ok(),
            _ => None,
        };
        let after = |field: &str| {
            number(field)
                .and_then(|k| sets.iter().find(|(f, _)| *f == k))
                .and_then(|(_, v)| parts::held_words(&entry, field, v))
                .or_else(|| now(field))
        };
        // A part at rest leaves its points where the entry writes them.
        let at = |posed: Option<Json>| {
            let p = posed.unwrap_or_else(|| entry.as_ref().clone());
            let a = p.get("points")?.get(name)?.get("at_mm")?;
            let mm = |i: usize| match a.arr()?.get(i)? {
                Json::Int(v) => i64::try_from(*v).ok()?.checked_mul(1000),
                _ => None,
            };
            Some(Vec3::new(mm(0)?, mm(1)?, mm(2)?))
        };
        Some((
            at(parts::posed(&entry, &now))?,
            at(parts::posed(&entry, &after))?,
        ))
    }

    fn out_of_sight(&self, out: &[Effect], body: Id, named: &BTreeSet<Id>) -> Option<Refusal> {
        not_in_sight((self.tree, self.closed, out), body, named)
    }

    /// #9214: decided by the rules as it was when the act was asked ([`crate::needs::landing`]).
    fn still_needed(
        &self,
        out: &[Effect],
        body: Id,
        node: Id,
        (form, args): (&str, &skills::form_runner::Args),
        others: &BTreeMap<u64, Vec<Id>>,
        moved: &BTreeSet<Id>,
    ) -> Result<(), Told> {
        let at = self.tree.handle(node).and_then(|h| self.tree.node(h));
        at.and_then(|n| entry_in(self.kinds, self.tree, &n))
            .map_or(Ok(()), |entry| {
                let asked = (&*entry, form, args);
                let entries = Entries::of(self.kinds, self.closed);
                let world = (self.tree, None, entries, out, Some(others));
                crate::needs::landing(world, body, node, asked, self.now)?;
                let pose = self.bodies.get(&body).map(|b| &b.pose);
                let me = body_where(self.tree, self.kinds, body, pose, self.now);
                let at = (me, node_where(self.tree, self.kinds, node, self.now));
                let world = (self.tree, entries, out);
                let who = (node, body);
                named_right(
                    world,
                    &entry,
                    form,
                    args,
                    who,
                    at,
                    AskedAt::Since(moved),
                    self.now,
                )
                .map_err(|r| moved_away(r, "before you were done"))
            })
    }

    /// Its entry's `motion`, when no hand carries it.
    fn pushed(&self, out: &[Effect], going: sim::slots::hands::Going<'_>) -> Option<String> {
        use sim::slots::hands::Going;
        let of = |kind: &str| self.kinds.get(replica::world_model::plain(kind));
        let kept;
        let entry = match going {
            Going::Kind(k) => of(k)?,
            Going::Thing(t) => match self.tree.handle(t).and_then(|h| self.tree.node(h)) {
                Some(n) => {
                    kept = entry_in(self.kinds, self.tree, &n)?;
                    &*kept
                }
                None => of(sim::forms::amounts::kind_now(self.tree, out, t)?.as_str())?,
            },
        };
        let how = entry.get("motion")?.get("how")?.str()?;
        (!matches!(how, "one_hand" | "two_hands")).then(|| how.to_owned())
    }

    fn follows(&self, out: &[Effect], from: usize) -> R<Vec<Effect>> {
        crate::follows::entries_with(self.kinds, self.tree, out, from)
    }

    fn followed(&self, node: Id, field: u64) -> bool {
        let n = self.tree.handle(node).and_then(|h| self.tree.node(h));
        let entry = n.and_then(|n| entry_as_written(self.kinds, self.tree, &n));
        entry.is_some_and(|e| replica::kinds::follows::fields(&e).contains(&field))
    }

    /// #8300: each body, on whichever floor it stands, whose edge is within the sweep carried onto that floor
    /// ([`Sight::sweeps_onto`]) at a height the parts span, with the place nearest it clear of every part's sweep by its
    /// radius.
    fn in_swing(
        &self,
        _body: Id,
        target: Id,
        sets: &[(u64, replica::encode::Value)],
    ) -> Vec<(Id, [i64; 2])> {
        let Some((found, high)) = self.sweeps_of(target, sets) else {
            return Vec::new();
        };
        // Each body on its own floor, whichever it is: the swing carried onto it, and held there only at the heights
        // the parts span, so a Soul inside an outer door counts as one outside it does, and one a storey up does not.
        let mut onto: BTreeMap<Id, Vec<(replica::kinds::parts::Sweep, [i64; 2])>> = BTreeMap::new();
        let mut out = Vec::new();
        for (id, b) in self.bodies.iter() {
            // Each body seen through its own build's view: the actor may be no body (a timer's world form, #8354).
            let (on, p) = self.body_on_floor(*id, b);
            let sweeps = onto
                .entry(on)
                .or_insert_with(|| self.sweeps_onto(*id, target, on, (&found, high)));
            let (r, tall) = (
                self.radius_of(*id),
                self.builds
                    .get(id)
                    .map_or(sim::slots::STANDARD_BUILD.height_mm, |b| b.height_mm)
                    .saturating_mul(1000),
            );
            let held: Vec<_> = sweeps
                .iter()
                .filter(|(s, [low, top])| {
                    p.y < *top && *low < p.y.saturating_add(tall) && s.holds([p.x, p.z], r)
                })
                .map(|(s, _)| *s)
                .collect();
            if held.is_empty() {
                continue;
            }
            let clear = held.iter().fold([p.x, p.z], |q, s| s.clear_of(q, r));
            out.push((*id, clear));
        }
        out
    }

    /// How far [`Sight::measured`] says, but beyond every touch for a hand, a foot or a body at what
    /// [`Reach::cut_off`] tells.
    fn distance(
        &self,
        body: Id,
        effector: &Effector,
        _: Option<&Name>,
        target: Id,
        point: &Name,
    ) -> Option<i64> {
        let (d, by) = self.measured(body, target, point)?;
        let touches = *effector != Effector::Aim && d <= REACH_MOST;
        let apart = touches && by.is_some_and(|(t, at)| self.divided(body, at, t));
        Some(if apart { REACH_MOST + 1 } else { d })
    }

    fn cut_off(&self, body: Id, target: Id, point: &Name) -> Option<i64> {
        let (d, by) = self.measured(body, target, point)?;
        let (target, at) = by?;
        (d <= REACH_MOST && self.divided(body, at, target)).then_some(d)
    }

    /// The thing argument this body's run named, for a move at it ([`AT_ARG`]). The record that names it is seen by
    /// everyone, so a thing in a closed container is not named (#4339): the record keeps the form's own node.
    fn aimed(&self, body: Id, point: &Name) -> Option<Id> {
        if point.as_str() != AT_ARG {
            return None;
        }
        let thing = *self.toward.get(&body)?;
        let mut up = self.tree.node(self.tree.handle(thing)?)?.parent();
        while let Some(p) = up {
            let n = self.tree.node(self.tree.handle(p)?)?;
            let closes = match entry_in(self.kinds, self.tree, &n) {
                Some(e) => Closed::closes(&e),
                None => crate::closed::kept::closes(n.kind().as_str()),
            };
            if closes {
                return None;
            }
            up = n.parent();
        }
        Some(thing)
    }

    /// #5063: a thing is seen from afar when it stands on the body's own floor, found where it is ([`Sight::carry`]),
    /// not by what holds it in the tree (a bench placed by a cottage's door is on the open ground): a body on the open
    /// ground sees what stands on the open ground, one on a building's floor what that floor carries. A thing on
    /// another building's floor, or a storey up or down, is behind a wall. Ground cover's floors (a lawn, a path) are
    /// the open ground's.
    fn seen(&self, body: Id, thing: Id) -> bool {
        let Some(me) = self.bodies.get(&body) else {
            return false;
        };
        let floor = self.body_on_floor(body, me).0;
        if let Some(b) = self.bodies.get(&thing) {
            return self.body_on_floor(body, b).0 == floor;
        }
        self.with_view(body, |v| self.carry(v, thing, Vec3::ZERO, &|_| true))
            .flatten()
            .is_some_and(|(f, _)| f == floor)
    }

    /// #7374: where the point `point` of `target` lies from `body`'s feet on its floor (x and z), the point carried onto
    /// that floor as [`Sight::to_thing`] carries it, and the body's edge (its build's radius, as `to_thing` measures
    /// from): what a move that goes round its contact goes round. None for a body in a slot, or a point its thing's
    /// entry does not declare.
    fn round(&self, body: Id, target: Id, point: &Name) -> Option<([i64; 2], i64)> {
        let me = self.bodies.get(&body)?;
        if me.pose.support == replica::pose::Support::Slot {
            return None;
        }
        let (floor, a) = self.body_on_floor(body, me);
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let at = sim::reach::um(
            entry
                .get("points")
                .and_then(|ps| ps.get(point.as_str()))
                .and_then(|p| p.get("at_mm")),
        )?;
        let at = laid_on_drawn_shape(&n, &entry, at).unwrap_or(at);
        let p = self
            .with_view(body, |view| {
                self.carry(view, target, at, &|f| self.same_frame(f, floor))
            })
            .flatten()?
            .1;
        let edge = self.builds.get(&body)?.size.radius_mm() * 1000;
        Some(([p.x - a.x, p.z - a.z], edge))
    }

    /// #8187: where `body` may stand to make a move of reach `reach` at the point `point` its entry declares of
    /// `target` (a thing argument's thing at its origin, when the point stands for one), on the open ground's plan, as
    /// a walk to a point is given: the point laid and carried onto the body's floor as [`Sight::to_thing`] carries it;
    /// the place nearest it ([`View::stand_near`]) within the reach and the body's edge, less how near a walk comes to
    /// its end ([`skills::route::AT_GOAL`]), and at most [`STAND_WITHIN_MOST`], of it; joined on foot to where the
    /// body stands ([`View::stand_reached`]); where a walk to that point of the plan ends on the body's own floor
    /// ([`View::level_under`]), its feet at the terrain's height on the open ground; and kept only when the move's own
    /// measure from there ([`Sight::to_thing`], height and all) is within its reach less
    /// [`skills::route::AT_GOAL`], and within its reach from places all round it the walk may end at, at the ground's
    /// height there ([`ends_round`]). Lookups only: it runs on the clock, so no
    /// walk is searched for. None for a body in a slot (it rises first), a move at a body or at a point the entry does
    /// not declare (a seat's contact), or no such place.
    fn stand_within(&self, body: Id, target: Id, point: &Name, reach: i64) -> Option<[i64; 2]> {
        let me = self.bodies.get(&body)?;
        if me.pose.support == replica::pose::Support::Slot {
            return None;
        }
        let target = match point.as_str() {
            AT_SELF => return None,
            AT_ARG => *self.toward.get(&body)?,
            _ => target,
        };
        if self.bodies.contains_key(&target) {
            return None;
        }
        let (floor, _) = self.body_on_floor(body, me);
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        // A point its entry declares, or the thing a thing argument names (its origin); none for another contact (a
        // seat's, which its walk goes to).
        let declared = um(entry
            .get("points")
            .and_then(|ps| ps.get(point.as_str()))
            .and_then(|p| p.get("at_mm")));
        let at = match declared {
            Some(at) => at,
            None if point.as_str() == AT_ARG => Vec3::ZERO,
            None => return None,
        };
        let at = laid_on_drawn_shape(&n, &entry, at).unwrap_or(at);
        let edge = self.builds.get(&body)?.size.radius_mm() * 1000;
        let within = (reach + edge - skills::route::AT_GOAL).min(STAND_WITHIN_MOST);
        if within <= 0 {
            return None;
        }
        self.with_view(body, |view| {
            let (on, p) = self.carry(view, target, at, &|f| self.same_frame(f, floor))?;
            // The place nearest the point, and joined on foot to where the body stands (lookups only: no walk is
            // searched for on the clock).
            let near = view.stand_near(on, p, within, None)?;
            let spot = view.stand_reached(on, near, (sim::walk::node_of(me), me.pose.position))?;
            let to_plan = sim::ground::scene::xform_to(
                self.tree,
                self.tree.handle(on)?,
                self.tree.handle(view.ground())?,
            )
            .ok()?;
            let plan = to_plan.point(spot).ok()?;
            // Where a walk to that point of the plan ends (`walk x,z`: the level nearest the body's own,
            // [`View::level_under`]): kept only on the body's own floor, so a place on the storey above is not
            // named to a body below it.
            let (level, landed) = view.level_under(me, plan)?;
            if level != on || on != floor || (landed.y - spot.y).abs() > skills::route::AT_GOAL {
                return None;
            }
            // The open ground's places are a plan at 0; a body there stands on its terrain (#3227).
            let feet = if on == view.ground() {
                on_surface(view, on, body, landed)?
            } else {
                landed
            };
            // Within reach from anywhere the walk may end, as near as it comes to its end: across the ground, and on
            // a slope as much lower or higher as that leaves it.
            let within = |from: Vec3, most: i64| {
                self.to_thing_in(view, body, on, from, (&n, &entry), point)
                    .is_some_and(|gap| gap <= most)
            };
            (within(feet, reach - skills::route::AT_GOAL)
                && ends_round(view, on, body, feet).all(|end| within(end, reach)))
            .then_some([plan.x, plan.z])
        })
        .flatten()
    }

    /// #8530: why [`Sight::stand_within`] named no place, asked only when it named none: the body is in a slot
    /// ([`NoStand::InSlot`]; one a moving thing carries [`NoStand::Riding`], #8917); no place a body may stand lies within the move's reach of the point, carried onto the
    /// body's floor ([`View::stand_near`] finds none: [`NoStand::NoPlace`]); or
    /// one does, and the nearest is not joined on foot to where the body stands ([`View::stand_reached`]:
    /// [`NoStand::NotJoined`]). None for a reach whose search would be empty or past [`STAND_WITHIN_MOST`]. None otherwise (a body, a point the entry does not declare or on another floor, a place that the
    /// stricter checks of `stand_within` turned down): the words say nothing more. Lookups only, as `stand_within`.
    fn no_stand(
        &self,
        body: Id,
        target: Id,
        point: &Name,
        reach: i64,
    ) -> Option<sim::moves::NoStand> {
        use sim::moves::NoStand;
        let me = self.bodies.get(&body)?;
        let target = match point.as_str() {
            AT_SELF => return None,
            AT_ARG => *self.toward.get(&body)?,
            _ => target,
        };
        if self.bodies.contains_key(&target) {
            return None;
        }
        if me.pose.support == replica::pose::Support::Slot {
            // #8917: a rider never rises; only what carries it takes it out.
            if sim::reach::rides(self.tree, me.pose.frame) {
                return Some(NoStand::Riding);
            }
            return Some(NoStand::InSlot);
        }
        let (floor, _) = self.body_on_floor(body, me);
        let n = self.tree.node(self.tree.handle(target)?)?;
        let entry = entry_in(self.kinds, self.tree, &n)?;
        let declared = um(entry
            .get("points")
            .and_then(|ps| ps.get(point.as_str()))
            .and_then(|p| p.get("at_mm")));
        let at = match declared {
            Some(at) => at,
            None if point.as_str() == AT_ARG => Vec3::ZERO,
            None => return None,
        };
        let at = laid_on_drawn_shape(&n, &entry, at).unwrap_or(at);
        let edge = self.builds.get(&body)?.size.radius_mm() * 1000;
        // A reach too short for any walk's end, or beyond the search's bound: nothing is known of places, so nothing
        // is said (#8530 review).
        let within = reach + edge - skills::route::AT_GOAL;
        if within <= 0 || within > STAND_WITHIN_MOST {
            return None;
        }
        self.with_view(body, |view| {
            // A point on another floor (a storey up) has its places there: not this body's to judge.
            let (on, p) = self.carry(view, target, at, &|f| self.same_frame(f, floor))?;
            let Some(near) = view.stand_near(on, p, within, None) else {
                return Some(NoStand::NoPlace);
            };
            view.stand_reached(on, near, (sim::walk::node_of(me), me.pose.position))
                .is_none()
                .then_some(NoStand::NotJoined)
        })
        .flatten()
    }

    /// #8746: a point of a floor's frame on the open ground's plan, by the tree's transforms, kept only where a walk of
    /// `body` there ends on that floor, both as [`Sight::stand_within`] does for its place.
    fn on_plan(&self, body: Id, floor: Id, at: Vec3) -> Option<[i64; 2]> {
        let me = self.bodies.get(&body)?;
        self.with_view(body, |view| {
            let p = on_ground(self.tree, floor, view.ground(), at)?;
            (view.level_under(me, p)?.0 == floor).then_some([p.x, p.z])
        })
        .flatten()
    }

    /// P4e R3: the side of `body` the thing its aimed move aims at lies on (the thing [`Reach::aimed`] gives, else
    /// `target`): the body's forward `f` is its facing turning +x on the level (in a slot, the way its slot faces: the
    /// thing's +z turned by the slot's own yaw), `d` runs from the body to the target,
    /// both on the body's floor (x and z), `cross = f.x * d.z - f.z * d.x`; `cross > 0` is the right, `< 0` the left.
    /// None within about 10° of straight ahead or behind (`cross² * 100 <= 3 * |f|² * |d|²`), for a body in a slot of
    /// a thing that moves (a ride), or with no position for either.
    fn side(&self, body: Id, target: Id, point: &Name) -> Option<sim::moves::Side> {
        let me = self.bodies.get(&body)?;
        // A body faces along its +x; one in a slot (seated, lying, or standing at a lectern) faces the way its slot
        // does, the thing's +z turned by the slot's own yaw (`sim::slots::PlaceAt::front`), its pose being in the
        // thing's axes.
        let forward = if me.pose.support == replica::pose::Support::Slot {
            let node = self.tree.node(self.tree.handle(me.pose.frame.node)?)?;
            let entry = entry_in(self.kinds, self.tree, &node)?;
            if entry.get("ride").is_some() {
                return None;
            }
            let yaw = replica::kinds::defined::slot_yaw(node.fields(), &entry, me.pose.frame.slot?);
            sim::slots::slot_front(yaw).ok()?
        } else {
            Vec3::new(1_000_000, 0, 0)
        };
        let target = self.aimed(body, point).unwrap_or(target);
        // Where a pose of `body` stands on a floor, carried as a seated body's seat is ([`sim::reach::body_at`]).
        let on = |pose: &replica::pose::Pose| {
            let within = self.entry_at(pose.frame.node);
            self.with_view(body, |view| {
                sim::reach::body_at(pose, within.as_deref(), |n, p| {
                    self.carry(view, n, p, &|_| true)
                })
            })
            .flatten()
        };
        let (floor, a) = on(&me.pose)?;
        let mut ahead = me.pose;
        ahead.position = ahead
            .position
            .plus(me.pose.orientation.rotate(forward).ok()?)
            .ok()?;
        let (_, a2) = on(&ahead)?;
        let b = match self.bodies.get(&target) {
            Some(t) => on(&t.pose).filter(|(g, _)| self.same_frame(*g, floor))?.1,
            None => {
                self.with_view(body, |v| {
                    self.carry(v, target, Vec3::ZERO, &|f| self.same_frame(f, floor))
                })
                .flatten()?
                .1
            }
        };
        let f = [i128::from(a2.x - a.x), i128::from(a2.z - a.z)];
        let d = [i128::from(b.x - a.x), i128::from(b.z - a.z)];
        let cross = f[0] * d[1] - f[1] * d[0];
        let (ff, dd) = (f[0] * f[0] + f[1] * f[1], d[0] * d[0] + d[1] * d[1]);
        if cross.checked_mul(cross)?.checked_mul(100)? <= ff.checked_mul(dd)?.checked_mul(3)? {
            return None;
        }
        Some(if cross > 0 {
            sim::moves::Side::Right
        } else {
            sim::moves::Side::Left
        })
    }
}
