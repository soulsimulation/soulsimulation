//! A body's [`View`] of the town: where it may stand and the way it walks.

use super::*;

impl<'a> View<'a> {
    /// What a walker's near query needs to see across nodes (#6719): the tree and which nodes are walked surfaces.
    pub fn across(&self) -> crate::host::Across<'_> {
        crate::host::Across {
            tree: self.tree,
            surfaces: self.surfaces,
        }
    }

    /// `body`'s abilities, and its own wet piece when it stands in the water (#3225).
    pub(super) fn wet(&self, body: &Body) -> (Mask, Option<Spot>) {
        self.water.map_or((super::super::water::WALKER, None), |w| {
            (w.has(body.id), w.here(self.map, body))
        })
    }

    /// The ground `body` stands on (#3225).
    pub(super) fn ground_of(&self, body: &Body) -> crate::gaits::Ground {
        self.water
            .map_or(crate::gaits::Ground::Dry, |w| w.ground(body.id))
    }

    /// The surface `body` steps on: its node's, or on wading ground or water the open ground's wet one (#3225).
    pub(crate) fn surface_of(&self, body: &Body) -> Option<&'a Surface> {
        let node = node_of(body);
        match (self.ground_of(body), self.water) {
            (crate::gaits::Ground::Dry, _) | (_, None) => self.surfaces.get(&node),
            (g, Some(w)) => w.surfaces(g)?.get(&node),
        }
    }

    pub(super) fn now(&self) -> u64 {
        self.meter.map_or(0, |m| m())
    }

    fn spend(&self, f: impl FnOnce(&mut Spent)) {
        let mut s = self.spent.get();
        f(&mut s);
        self.spent.set(s);
    }

    /// Whether a straight walk on the body's surface from where it stands reaches `to` (x and z, µm), or comes within
    /// `within` of it. Counted.
    pub(super) fn clear(&self, body: &Body, to: [i64; 2], within: i64) -> Result<bool, Refusal> {
        let t0 = self.now();
        let r = self.straight(body, to, within);
        let t1 = self.now();
        self.spend(|s| {
            s.clears += 1;
            s.clear_ns += t1.saturating_sub(t0);
        });
        r
    }

    /// Whether the straight way to `to` is open. A slope shortens a step along it, so a step that long ends before the
    /// point: near it (a step aside past somebody, [`ASIDE`]), ground that leads there is enough.
    pub(super) fn open(&self, body: &Body, to: Vec3) -> Result<bool, Refusal> {
        let (p, on) = (body.pose.position, [to.x, to.z]);
        Ok(self.clear(body, on, 0)?
            || (dist2_xz([p.x, p.z], on) <= sq(ASIDE)
                && self.surface_of(body).is_some_and(|s| s.leads_to(body, on))))
    }

    /// The corners of `body`'s kept line after the one it aims at, in order (#8776).
    pub(crate) fn corners_ahead(&self, body: Id) -> Vec<[i64; 2]> {
        self.lines
            .borrow_mut()
            .get_mut(body)
            .map_or(Vec::new(), |l| l.points[l.next + 1..].to_vec())
    }

    /// Whether `body`, were it at `from`, is led straight to `to` by the surface it stands on (x and z, µm): the ground a
    /// walk there takes, up and down as it goes ([`Surface::leads_to`]).
    pub(crate) fn leads(&self, body: &Body, from: [i64; 2], to: [i64; 2]) -> bool {
        let start = Vec3::new(from[0], body.pose.position.y, from[1]);
        self.surface_of(body).is_some_and(|s| {
            s.land(body, start)
                .is_ok_and(|b| [b.pose.position.x, b.pose.position.z] == from && s.leads_to(&b, to))
        })
    }

    /// Whether the ground of `node` carries a body of `build` straight from `from` to `to` ([`Surface::leads_to`]): one
    /// look along that line, no route search, so the clock may ask it (#11970).
    pub fn straight_on(
        &self,
        node: Id,
        from: Vec3,
        to: Vec3,
        build: replica::kinds::sizes::Build,
    ) -> bool {
        let frame = Frame { node, slot: None };
        self.surfaces.get(&node).is_some_and(|s| {
            s.place_built(node, frame, from, Quat::IDENTITY, build)
                .is_ok_and(|b| s.leads_to(&b, [to.x, to.z]))
        })
    }

    fn straight(&self, body: &Body, to: [i64; 2], within: i64) -> Result<bool, Refusal> {
        let node = node_of(body);
        let s = self
            .surface_of(body)
            .ok_or_else(|| refusal("no-surface", show(node)))?;
        let p = body.pose.position;
        // In one second, at the velocity that is the whole way: the controller's dry run, moving nothing. Something over
        // that line too low for this body (`Surface::check_headroom`, the one `no-route` a step gives) is a line not
        // clear, as a wall on it is: the searched route is the way (#8061), its every step held to the same room. Any
        // other refusal says nothing of the line, and is passed on.
        let way = walk([to[0] - p.x, to[1] - p.z]);
        let b = match Controller::probe(s, body, way, 1_000_000, 0) {
            Err(e) if e.name == "no-route" => return Ok(false),
            b => b?,
        };
        Ok(dist2_xz([b.pose.position.x, b.pose.position.z], to) <= sq(within))
    }

    /// Where `body` aims next on its way to `to` (on the node it stands on), x and z µm: `to` when a straight walk
    /// reaches it, else the next corner of the line there.
    pub fn corner(&self, body: &Body, to: Vec3) -> Result<[i64; 2], Refusal> {
        self.corner_in(body, to, None)
    }

    /// [`View::corner`] with a planner (K18b, #3175): no route search on this thread. A line is taken from `plans`
    /// (the planner's answers to the last tick's asks) where the walker would search for one; when there is none,
    /// a straight walk to `to` is checked (the controller's dry run, no search) and, if it is refused, the line is
    /// asked of the planner and the body stands this tick (its own point is the answer).
    pub fn corner_planned(
        &self,
        body: &Body,
        to: Vec3,
        plans: &Plans<'_>,
    ) -> Result<[i64; 2], Refusal> {
        self.corner_in(body, to, Some(plans))
    }

    /// How far `body` has still to walk by the line it keeps toward `to`, µm ([`Town::way_left`]).
    pub fn way_left(&self, body: &Body, to: Vec3) -> Option<i64> {
        let mut lines = self.lines.borrow_mut();
        let l = lines.get_mut(body.id).filter(|l| l.to == to)?;
        l.left([body.pose.position.x, body.pose.position.z])
    }

    fn corner_in(
        &self,
        body: &Body,
        to: Vec3,
        plans: Option<&Plans<'_>>,
    ) -> Result<[i64; 2], Refusal> {
        let t0 = self.now();
        let r = self.next_corner(body, to, plans);
        let t1 = self.now();
        self.spend(|s| {
            s.corners += 1;
            s.corner_ns += t1.saturating_sub(t0);
        });
        r
    }

    /// The next corner from the walker's kept line: it moves on as each corner is reached, and is searched for again
    /// ([`View::search`]) only for a new `to` or node (a new leg, a new order, a moved target), when the walker is
    /// pushed off it, at the end of a line that stops short of `to`, or when a straight walk to the next corner,
    /// checked once in [`CHECK`] calls, is refused.
    pub(super) fn next_corner(
        &self,
        body: &Body,
        to: Vec3,
        plans: Option<&Plans<'_>>,
    ) -> Result<[i64; 2], Refusal> {
        let node = node_of(body);
        let p = [body.pose.position.x, body.pose.position.z];
        let mut lines = self.lines.borrow_mut();
        let why = match lines.get_mut(body.id) {
            Some(l) if l.node == node && l.to == to => match l.follow(p) {
                Some(why) => why,
                None if self.led_astray(body, l)? => Why::Off,
                None => {
                    let c = l.points[l.next];
                    l.check -= 1;
                    if l.check > 0 {
                        return Ok(c);
                    }
                    l.check = CHECK;
                    // A corner lies on the ground's edge: coming within reach of it is reaching it.
                    if self.clear(body, c, AT_CORNER)? {
                        return Ok(c);
                    }
                    // Refused on the straight stretch past an edge: remembered for the line found next (#5650).
                    let stretch = l.past.as_ref().filter(|past| past.at == l.next);
                    if let Some(stretch) = stretch.map(|past| past.stretch) {
                        l.refused = Some(stretch);
                    }
                    Why::Blocked
                }
            },
            _ => Why::New,
        };
        self.spend(|s| match why {
            Why::New => s.lines_new += 1,
            Why::Off => s.lines_off += 1,
            Why::End => s.lines_end += 1,
            Why::Blocked => s.lines_blocked += 1,
        });
        // A step aside from the way it is on counts as open only where it is sent to that point itself: whatever lies
        // loose there is stepped on (#8555).
        let aside = lines
            .get_mut(body.id)
            .is_some_and(|l| l.node == node && l.steps_aside(p, to))
            && self.open(body, to)?;
        // A straight way that runs along something lying there is the planner's to lead round (#8555).
        let along = || {
            let end = [to.x, to.z];
            super::super::lying::runs_along(&self.lying_about(body, &[p, end]), p, end)
        };
        let mut l = match plans {
            _ if aside => Line::new(body, to, vec![p, [to.x, to.z]], true),
            None => self.search(body, to)?,
            Some(plans) => match plans.found.get(&body.id).filter(|(t, _)| *t == to) {
                Some((_, Ok(l))) if l.node == node => l.clone(),
                // Asked for a way round something lying there, it knows none: the straight way is as open as before.
                Some((_, Err(_))) if self.open(body, to)? && along() => {
                    Line::new(body, to, vec![p, [to.x, to.z]], true)
                }
                // The planner's search was refused: the walk hears it by name, as from its own search.
                Some((_, Err(e))) => {
                    lines.forget(body.id);
                    return Err(e.clone());
                }
                _ => {
                    lines.forget(body.id);
                    if !self.open(body, to)? || along() {
                        plans.asked.borrow_mut().push((*body, to));
                        return Ok(p);
                    }
                    Line::new(body, to, vec![p, [to.x, to.z]], true)
                }
            },
        };
        // The straight stretch past an edge that this walker was refused is not walked again (#5650): where the new
        // line offers it, the walker goes by the next piece's own line. The line it replaces holds what was refused.
        let old = lines.get_mut(body.id);
        let (refused, again) = old.map_or((None, None), |old| (old.refused, old.again));
        l.again = again;
        if let Some(refused) = refused
            && l.reroute(refused)
        {
            self.spend(|s| s.lines_by_route += 1);
        }
        let c = l.points[l.next];
        lines.insert(body.id, l);
        Ok(c)
    }

    /// The floors the links of thing `thing` land on, its own and other things' (a flight's top on the roof it leads
    /// to, `crate::links::floor_joins`), the open ground left out: each link that can be crossed, its ends' floors.
    pub fn floors_reached(&self, thing: Id) -> Vec<Id> {
        let mut out: Vec<Id> = Vec::new();
        let ends = self
            .buildings
            .iter()
            .filter(|b| b.thing == thing)
            .flat_map(|b| &b.links)
            .filter(|l| l.blocked.is_none())
            .flat_map(|l| l.ends.iter().flatten());
        for e in ends {
            if e.floor != self.ground && !out.contains(&e.floor) {
                out.push(e.floor);
            }
        }
        out
    }

    /// The open ground this view walks on: the node whose plan a walk to a point is given on.
    pub fn ground(&self) -> Id {
        self.ground
    }

    /// Whether `at` (µm, `node`'s frame) is dry ground sealed off from the main ground for this view's body size: a
    /// pocket no walk from the world's entry reaches ([`crate::mover::Floors::sealed`]). Off the ground, or with no
    /// entry known ([`Town::set_entry`]), false.
    pub fn sealed(&self, node: Id, at: Vec3) -> bool {
        sealed_on(self.map, self.entry, node, at)
    }

    /// Whether `node` has any dry ground for this view's body size within `within` (µm) of `at`: `false` only where nobody
    /// could stand at any point that near ([`Map::dry_near`]).
    pub fn dry_near(&self, node: Id, at: Vec3, within: i64) -> bool {
        self.map.dry_near(node, at, within)
    }

    /// The town's buildings, as this view reads them: borrowed, so a caller that asks the view its questions and reads
    /// the buildings beside them copies none (#8943).
    pub fn buildings(&self) -> &'a [Building] {
        self.buildings
    }

    /// Whether `p` (µm, `node`'s frame) lies in a doorway's clearance or on a stair ([`in_passage`] with no boxes):
    /// only the links with an end on `node` are tested, through the town's index of them ([`Passages`]), the same
    /// answer as testing every link of every building, as a link with no end on `node` is in no passage there (#8943).
    pub fn in_passage(&self, node: Id, p: Vec3) -> bool {
        self.in_passage_by(node, p, 0)
    }

    /// [`View::in_passage`], and `more` µm farther from each link's ends (#9251: the ground where those who wait for it
    /// stand). On the open ground a building whose box ([`ground_boxes`]) ends more than `more` from `p` is skipped, the
    /// same answer: `more` reaches round the ends alone, and the box holds each end widened by what it is tested within.
    pub fn in_passage_by(&self, node: Id, p: Vec3, more: i64) -> bool {
        in_passage_by(self.buildings, self.passages, self.ground, node, p, more)
    }

    /// Whether this view's body size has dry ground at `at` (µm, `node`'s frame) on its walk map: the spot a walk's
    /// route ends at ([`Map::spot_for`], no water abilities), so a walk there is not refused `destination-gone` for
    /// want of one (#7671). One lookup, no route search.
    pub fn on_map(&self, node: Id, at: Vec3) -> bool {
        self.map.spot_for(node, at, 0).is_some()
    }

    /// #8852: the boxes on the open ground (its frame, µm) of every child of it whose part of the scene meets `bb`
    /// (x and z, µm: least, then most) but `skip`'s, from the scene the walk map is cut from: no tree is read.
    pub fn ground_solids_near(&self, bb: [i64; 4], skip: Id) -> Vec<crate::ground::scene::Solid> {
        self.index.solids_near(bb, skip).cloned().collect()
    }

    /// What stands on the open ground in the box `bb` (x and z, µm: least, then most), for bodies that keep `room` from
    /// it: for [`View::built_over`] at many points, read once.
    pub fn built_near(&self, bb: [i64; 4], room: i64) -> crate::ground::open::Built {
        self.index.built_near(bb, room)
    }

    /// Whether a body has no ground to stand on at `at` of the open ground because of what stands there (`built`,
    /// [`View::built_near`]), and not because the ground there is none: water, a slope too steep.
    pub fn built_over(&self, at: Vec3, built: &crate::ground::open::Built) -> bool {
        !self.on_map(self.ground, at) && built.holds([at.x, at.z])
    }

    /// Where a body may stand within `reach` of `at` (µm, `node`'s frame) to act there, for `from` (C15, #3447):
    /// [`crate::spots::within`] over this town's ground.
    pub fn stand_near(&self, node: Id, at: Vec3, reach: i64, from: Option<&Body>) -> Option<Vec3> {
        self.stand_near_door(node, at, reach, from, None)
    }

    /// Where a body stands at `at` (µm, `node`'s frame), when it may stand there and a walk from `from` (a node and a
    /// point in its frame, where the walker stands) may reach it: both found on the map and its parts joined
    /// (`Map::may_reach`, one lookup, no route search). What a walk to a place's edge steps back toward the walker by,
    /// to the first point it can get to (worldd's `Bodies::goal`).
    pub fn stand_reached(&self, node: Id, at: Vec3, from: (Id, Vec3)) -> Option<Vec3> {
        let to = self.map.spot(node, at)?;
        let start = self.map.spot_near(from.0, from.1, AT_EDGE)?;
        let p = Vec3::new(to.at[0] * 1000, to.at[1] * 1000, to.at[2] * 1000);
        let passage = in_passage_indexed(self.buildings, self.passages, self.ground, node, p, None);
        (!passage && self.map.may_reach(start.piece, to.piece)).then_some(p)
    }

    /// Whether `p` (µm, `node`'s frame) lies in the passage of a doorway or stair with an end on `node` and another on
    /// floor `floor` ([`in_passage_indexed`]'s passages): a place that link joins to `floor` (#8563: a door's point on
    /// the ground in its doorway, from the building's floor). One test per link on `node`.
    pub fn in_passage_joined(&self, node: Id, p: Vec3, floor: Id) -> bool {
        let links = self.passages.on.get(&node).map_or(&[][..], |v| &v[..]);
        links.iter().any(|&(bi, li)| {
            let b = &self.buildings[bi as usize];
            let l = &b.links[li as usize];
            l.ends.iter().flatten().any(|e| e.floor == floor)
                && link_passage(b, l, self.ground, node, p, None, false, CLEARS) != Lies::Clear
        })
    }

    /// [`View::stand_reached`] for a body that acts at thing `door`'s own doorway (#8563): a place in that doorway, or
    /// at any doorway's mouth, counts, as [`View::walk_end`]'s mouth search lets a walk end there
    /// ([`in_mouth_indexed`]). One lookup, no route search.
    pub fn stand_reached_at_door(
        &self,
        node: Id,
        at: Vec3,
        from: (Id, Vec3),
        door: Option<Id>,
    ) -> Option<Vec3> {
        let to = self.map.spot(node, at)?;
        let start = self.map.spot_near(from.0, from.1, AT_EDGE)?;
        let p = Vec3::new(to.at[0] * 1000, to.at[1] * 1000, to.at[2] * 1000);
        let (b, s, g) = (self.buildings, self.passages, self.ground);
        let clear =
            !in_passage_indexed(b, s, g, node, p, door) || in_mouth_indexed(b, s, g, node, p, door);
        (clear && self.map.may_reach(start.piece, to.piece)).then_some(p)
    }

    /// Where `body` would stand at point `p` of the open ground (µm, the ground's frame; its height is not read): of
    /// the ground a body may stand on at that point on the plan, the open ground's own (at its terrain's height) and
    /// each floor's (a deck's top, a frame's standing place, a room), the one whose height is nearest the body's own
    /// level, of those its walk may reach first. The node and the point in its frame, or `None` when no ground a body
    /// may stand on lies there (a walk to a point, FOR-FABLE 14).
    pub fn level_under(&self, body: &Body, p: Vec3) -> Option<(Id, Vec3)> {
        self.level_keyed(body, p).map(|(_, _, node, at)| (node, at))
    }

    /// [`View::level_under`] where the open ground itself is meant (#11941), whatever floors lie over it and however high
    /// `body` stands: the ground at the very point, if `body` may stand on it there.
    pub fn ground_under(&self, body: &Body, p: Vec3) -> Option<(Id, Vec3)> {
        let (has, _) = self.wet(body);
        let s = (self.map).spot_for(self.ground, Vec3::new(p.x, 0, p.z), has)?;
        let at = Vec3::new(s.at[0] * 1000, s.at[1] * 1000, s.at[2] * 1000);
        Some((self.ground, at))
    }

    /// Whether [`View::ground_under`] has ground for `body` within `out` (µm) of `p`, on the rings of
    /// [`View::level_near`].
    pub fn ground_near(&self, body: &Body, p: Vec3, out: i64) -> bool {
        let pitch = crate::spots::REACH_PITCH;
        (0..=out / pitch).any(|k| {
            let n = (6_283 * k / 1_000).max(6);
            (0..n).any(|j| {
                let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, k * pitch)));
                off.is_ok_and(|o| {
                    let q = Vec3::new(p.x + o.x, 0, p.z + o.z);
                    self.ground_under(body, q).is_some()
                })
            })
        })
    }

    /// [`View::level_under`], only a level the walk may reach.
    pub fn level_reached(&self, body: &Body, p: Vec3) -> Option<(Id, Vec3)> {
        let level = self.level_keyed(body, p).filter(|(far, ..)| !far);
        level.map(|(_, _, node, at)| (node, at))
    }

    /// [`View::level_under`] with the key it chose by: whether the walk may not reach it, and its height's gap from
    /// the body's own level (µm).
    pub(super) fn level_keyed(&self, body: &Body, p: Vec3) -> Option<Keyed> {
        let (has, _) = self.wet(body);
        let from = (node_of(body), body.pose.position);
        (self.levels()).keyed(from, has, p, |at| self.terrain(body, at))
    }

    /// [`View::level_keyed`] for a search over many points, each within `out` (µm) of `near` on the plan: the same
    /// answer at each, with the walker and the floors that lie so near read once.
    pub(super) fn level_keyed_near<'b>(
        &'b self,
        body: &'b Body,
        near: Vec3,
        out: i64,
    ) -> impl Fn(Vec3) -> Option<Keyed> + 'b {
        let (levels, (has, _)) = (self.levels(), self.wet(body));
        let stood = levels.stood((node_of(body), body.pose.position));
        let floors = levels.floors_near(near, out);
        move |p| {
            let (stood, floors) = (stood.as_ref()?, floors.iter().copied());
            levels.keyed_on(stood, floors, has, p, |at| self.terrain(body, at))
        }
    }

    pub(super) fn levels(&self) -> Levels<'_> {
        Levels {
            tree: self.tree,
            map: self.map,
            surfaces: self.surfaces,
            ground: self.ground,
        }
    }

    /// The open ground's height (µm) at `at` on its plan, as `body` stands there.
    pub(super) fn terrain(&self, body: &Body, at: Vec3) -> i64 {
        let frame = Frame {
            node: self.ground,
            slot: None,
        };
        let ground = self.surfaces.get(&self.ground);
        ground
            .and_then(|g| g.place(body.id, frame, at, body.pose.orientation).ok())
            .map_or(0, |b| b.pose.position.y)
    }

    /// Point `p` of the open ground's plan (µm, the ground's frame; its height is not read) in the frame of floor
    /// `node`, at y 0: the inverse of the floor's move to the ground's frame.
    pub(super) fn plan_in(&self, node: Id, p: Vec3) -> Option<Vec3> {
        plan_in(self.tree, self.ground, node, p)
    }

    /// Where a walk to point `p` of the open ground goes when no ground a body may stand on lies at `p` itself
    /// ([`View::level_under`] gives none) but some lies within `out` of it, on rings [`crate::spots::REACH_PITCH`]
    /// apart laid as [`View::standable_near`] lays them: of every point on the first ring with any, the one
    /// [`View::level_under`]'s own key puts first (a level the walk may reach, then the one nearest the body's own
    /// level), the first in the ring's order on a tie. That level, and `p` in its frame, so the spot tables grant the
    /// nearest place to `p` on it. On a raised floor (the Mars kitchen's, 530 mm over the cut-out open ground, #5596)
    /// that is the floor, not the open ground beside the building; from the open ground just outside a raised floor
    /// it is the open ground, `p` itself, as before. `None` with no ground within `out`.
    pub fn level_near(&self, body: &Body, p: Vec3, out: i64) -> Option<(Id, Vec3)> {
        match self.ring_near(body, p, out)? {
            (_, _, node, at) if node != self.ground => {
                let local = self.plan_in(node, p)?;
                Some((node, Vec3::new(local.x, at.y, local.z)))
            }
            _ => Some((self.ground, p)),
        }
    }

    /// The level [`View::level_near`] goes by, with its key and the place found on it.
    pub(super) fn ring_near(&self, body: &Body, p: Vec3, out: i64) -> Option<Keyed> {
        let pitch = crate::spots::REACH_PITCH;
        let keyed = self.level_keyed_near(body, p, out);
        (1..=out / pitch).find_map(|k| {
            let n = (6_283 * k / 1_000).max(6);
            (0..n)
                .filter_map(|j| {
                    let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                        .and_then(|q| q.rotate(Vec3::new(0, 0, k * pitch)))
                        .ok()?;
                    keyed(Vec3::new(p.x + off.x, 0, p.z + off.z))
                })
                .min_by_key(|(far, gap, ..)| (*far, *gap))
        })
    }

    /// The nearest point of the open ground's plan (µm, the ground's frame) round `p` where `body` would stand
    /// ([`View::level_under`]), on rings `pitch` apart out to `out`, `⌊2πk⌋` points on ring `k` (at least six), as the
    /// spot tables lay theirs (`crate::spots`): the first ring with one, its first point. Map lookups only, no route
    /// search. `None` with none.
    pub fn standable_near(&self, body: &Body, p: Vec3, pitch: i64, out: i64) -> Option<Vec3> {
        let keyed = self.level_keyed_near(body, p, out);
        for k in 1..=out / pitch.max(1) {
            let n = (6_283 * k / 1_000).max(6);
            for j in 0..n {
                let off = Quat::from_yaw_mdeg(j * 360_000 / n)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, k * pitch)))
                    .ok()?;
                let q = Vec3::new(p.x + off.x, 0, p.z + off.z);
                if keyed(q).is_some() {
                    return Some(q);
                }
            }
        }
        None
    }

    /// Why a walk from `from` was refused every place by `to` (`spot-none-free`; each a node and a point in its frame),
    /// and what to do next (#5582): no ground under the walker, no way on foot to any place on the spot tables' rings
    /// round `to`, else no place there is free to it, and which of the two keeps it off (a holder, a way shut) is not
    /// known here. Map lookups only, no route search.
    pub fn why_none_free(&self, from: (Id, Vec3), (node, to): (Id, Vec3)) -> &'static str {
        if self.map.spot_near(from.0, from.1, AT_EDGE).is_none() {
            return "no ground to walk on is under this body; next: act life:leave, then act life:join, to start again \
                    where Souls arrive";
        }
        let reached = |k: i64| {
            let n = (6_283 * k / 1_000).max(1);
            (0..n).any(|j| {
                Quat::from_yaw_mdeg(j * 360_000 / n)
                    .and_then(|q| q.rotate(Vec3::new(0, 0, k * crate::spots::PITCH)))
                    .and_then(|off| to.plus(off))
                    .is_ok_and(|q| self.stand_reached(node, q, from).is_some())
            })
        };
        if (0..=crate::spots::RINGS).any(reached) {
            HELD_OR_NO_WAY
        } else {
            "no place to stand within 7 m of it can be reached on foot from where this body stands; next: look, then \
             walk to something else it lists"
        }
    }

    /// [`View::stand_near`] for a move at thing `door`: when it is a doorway's door, a place in that doorway counts
    /// (#3688), so a knock from a room whose floor stops short of the door reaches its panel.
    pub fn stand_near_door(
        &self,
        node: Id,
        at: Vec3,
        reach: i64,
        from: Option<&Body>,
        door: Option<Id>,
    ) -> Option<Vec3> {
        self.stand_near_shape(node, at, None, reach, from, door, true)
    }

    /// [`crate::spots::beside`] over this town's ground: where a body may stand at `p` (µm, `node`'s frame) on the same
    /// side of every wall as the point `to` of `node` (#8812).
    pub fn stand_beside(&self, node: Id, p: Vec3, to: Vec3) -> Option<Vec3> {
        let mut scratch = self.scratch.borrow_mut();
        let mut g = Grounds {
            walks: Walks::default(),
            tree: self.tree,
            map: MapRef::Shared(self.map, &mut scratch),
            surfaces: self.surfaces,
            buildings: self.buildings,
            ground: self.ground,
            index: self.index,
            passages: self.passages,
            door: None,
            mouths: false,
            water: self.water,
        };
        crate::spots::beside(&mut g, node, p, to)
    }

    /// [`View::stand_near_door`] for a thing whose footprint is `ring` (#4072: its corners in `node`'s frame, `at`
    /// its middle, and whether the walk ends on it): within `reach` of its outline, or on it
    /// ([`crate::spots::within_footprint`]); with no ring, of `at`. With `mouths` false, only places clear of every
    /// passage, never one at a doorway's mouth ([`crate::spots::Ground::mouth`]).
    #[allow(clippy::too_many_arguments)]
    pub fn stand_near_shape(
        &self,
        node: Id,
        at: Vec3,
        ring: Option<(&[Vec3], bool)>,
        reach: i64,
        from: Option<&Body>,
        door: Option<Id>,
        mouths: bool,
    ) -> Option<Vec3> {
        let from = from.map(|b| (node_of(b), b.pose.position));
        let mut scratch = self.scratch.borrow_mut();
        let (tree, surfaces, buildings, ground) =
            (self.tree, self.surfaces, self.buildings, self.ground);
        let mut g = Grounds {
            walks: Walks::default(),
            tree,
            map: MapRef::Shared(self.map, &mut scratch),
            surfaces,
            buildings,
            ground,
            index: self.index,
            passages: self.passages,
            door,
            mouths,
            water: self.water,
        };
        match ring {
            Some((ring, on)) => {
                crate::spots::within_footprint(&mut g, Target::new(node, at), ring, on, reach, from)
            }
            None => crate::spots::within(&mut g, Target::new(node, at), reach, from),
        }
    }

    /// This view's walk map's stamp near `at` (µm, `node`'s frame), within `within` (µm) of it ([`Map::stamp`],
    /// #7688): unchanged by an edit that cut nothing there again.
    pub fn map_stamp(&self, node: Id, at: Vec3, within: i64) -> u64 {
        self.map.stamp(
            node,
            [at.x.div_euclid(1000), at.z.div_euclid(1000)],
            within / 1000,
        )
    }

    /// Where a form's walk to `at` (µm, `node`'s frame) ends for the step after it, within `reach` of the point: the
    /// planner's one rule for it (#7671; [`crate::planner`]'s form walk and worldd's published place classes both ask
    /// it), as the floor it is on and the point in that floor's frame. The point is carried onto the floor a body
    /// stands on; a `ring` (a footprint) and an `aim` are given on that floor itself. Then the places within reach,
    /// clear of passages at the aim or at the point before one at a doorway's mouth ([`View::stand_near_shape`]).
    /// With a walker `from`, failing those, the point itself when the walker stands on that floor and this class's
    /// walk map holds it for the walker (its route search then answers; a point off the map was refused
    /// `destination-gone`, though it is no place to stand, #8729). With none (any walker): a place at a doorway's
    /// mouth ([`crate::spots::within_any`]), else the point itself when this class's walk map holds it
    /// ([`View::on_map`]), so an `Err` holds for every walker of the class, and an `Ok` is not a route (none is
    /// searched). `Err`: why there is no end, in a no-way's words.
    #[allow(clippy::too_many_arguments)]
    pub fn walk_end(
        &self,
        node: Id,
        at: Vec3,
        reach: i64,
        ring: Option<(&[Vec3], bool)>,
        door: Option<Id>,
        aim: Option<Vec3>,
        from: Option<&Body>,
    ) -> Result<(Id, Vec3), String> {
        let mm = |p: Vec3| {
            let mm = |um: i64| (um + 500 * um.signum()) / 1000;
            format!("[{}, {}, {}] mm", mm(p.x), mm(p.y), mm(p.z))
        };
        let Some((floor, at, _)) = self.on_floor(node, at) else {
            return Err(format!(
                "{} in {} is on no floor a body walks",
                mm(at),
                show(node)
            ));
        };
        let ring = ring.filter(|_| floor == node);
        let aim = aim.filter(|_| floor == node);
        let near = |p: Vec3, mouths: bool| {
            self.stand_near_shape(floor, p, ring, reach, from, door, mouths)
        };
        // Every place clear of a passage, at the aim or at the point, before one at a doorway's mouth.
        let to = match aim {
            Some(aim) => near(aim, false)
                .or_else(|| near(at, false))
                .or_else(|| near(aim, true))
                .or_else(|| near(at, true)),
            None => near(at, true),
        };
        let to = match from {
            Some(body) => to.or_else(|| {
                let held = self.map.spot_for(floor, at, self.wet(body).0).is_some();
                (floor == node_of(body) && held).then_some(at)
            }),
            None => to
                .or_else(|| {
                    ring.is_none()
                        .then(|| self.stand_near_any(floor, at, reach, door))
                        .flatten()
                })
                .or_else(|| self.on_map(floor, at).then_some(at)),
        };
        to.map(|to| (floor, to)).ok_or_else(|| {
            format!(
                "no place to stand within {} mm of {} in {}",
                reach / 1000,
                mm(at),
                show(floor)
            )
        })
    }

    /// [`crate::spots::past_taken`] over this town's ground: where a walk of `from` right before a move ends when another
    /// body rests on `at` (µm, floor `node`'s frame), the stand point it goes to.
    pub fn stand_past(
        &self,
        node: Id,
        at: Vec3,
        taken: &crate::spots::Taken,
        from: &Body,
    ) -> Option<Vec3> {
        let mut scratch = self.scratch.borrow_mut();
        let mut g = Grounds {
            walks: Walks::default(),
            tree: self.tree,
            map: MapRef::Shared(self.map, &mut scratch),
            surfaces: self.surfaces,
            buildings: self.buildings,
            ground: self.ground,
            index: self.index,
            passages: self.passages,
            door: None,
            mouths: true,
            water: self.water,
        };
        let from = (node_of(from), from.pose.position);
        crate::spots::past_taken(&mut g, Target::new(node, at), taken, from)
    }

    /// [`crate::spots::reached_from`] over this town's ground, for a walk of `from` right before a move whose stand
    /// point `at` (µm, floor `node`'s frame) something covers. What stands between a place and the thing is any box of
    /// the ground's, or of the building's on its floor, taller than a step and lower than a body's height, but the
    /// thing's own.
    pub fn stand_beyond(
        &self,
        node: Id,
        at: Vec3,
        taken: &crate::spots::Taken,
        from: &Body,
    ) -> Option<Vec3> {
        let far = taken.about([at.x, at.z]) + taken.within;
        let (lo, hi) = ([at.x - far, at.z - far], [at.x + far, at.z + far]);
        let (low, high) = (
            at.y + crate::ground::STEP * 1000,
            at.y + crate::ground::BODY_HIGH * 1000,
        );
        let between = |s: &crate::ground::scene::Solid| {
            let near = (0..2).all(|i| {
                s.ring.iter().any(|p| p[i] >= lo[i]) && s.ring.iter().any(|p| p[i] <= hi[i])
            });
            near && s.y1 > low && s.y0 < high && !taken.owns(&s.ring)
        };
        let mut scratch = self.scratch.borrow_mut();
        let mut g = Grounds {
            walks: Walks::default(),
            tree: self.tree,
            map: MapRef::Shared(self.map, &mut scratch),
            surfaces: self.surfaces,
            buildings: self.buildings,
            ground: self.ground,
            index: self.index,
            passages: self.passages,
            door: None,
            mouths: true,
            water: self.water,
        };
        // Boxes that cannot be read are no open way: the move is refused as before.
        let boxes = g.boxes(node, [lo[0], lo[1], hi[0], hi[1]], &between)?;
        let open =
            |a: [i64; 2], b: [i64; 2]| !boxes.iter().any(|ring| crate::reach::crosses(ring, a, b));
        let from = (node_of(from), from.pose.position);
        crate::spots::reached_from(&mut g, Target::new(node, at), taken, from, &open)
    }

    /// [`crate::spots::within_any`] over this town's ground: a place within `reach` of `at` (µm, `node`'s frame) for
    /// any walker of this view's class, a doorway's mouth included.
    fn stand_near_any(&self, node: Id, at: Vec3, reach: i64, door: Option<Id>) -> Option<Vec3> {
        let mut scratch = self.scratch.borrow_mut();
        let mut g = Grounds {
            walks: Walks::default(),
            tree: self.tree,
            map: MapRef::Shared(self.map, &mut scratch),
            surfaces: self.surfaces,
            buildings: self.buildings,
            ground: self.ground,
            index: self.index,
            passages: self.passages,
            door,
            mouths: true,
            water: self.water,
        };
        crate::spots::within_any(&mut g, Target::new(node, at), reach)
    }

    /// A thing's footprint `corners` (its own frame, [`crate::spots::footprint`]) and its middle, the thing placed at
    /// `at` turned by `turn` in node `parent`'s frame (its place in the world's tree: a loose thing need not be in this
    /// view's), carried onto the floor a body stands on ([`View::on_floor`]): the floor, the corners and the middle in
    /// its frame. `None` when they do not all land on one floor.
    pub fn footprint_on_floor(
        &self,
        parent: Id,
        at: Vec3,
        turn: Quat,
        corners: &[Vec3; 4],
    ) -> Option<(Id, [Vec3; 4], Vec3)> {
        let placed = |c: Vec3| at.plus(turn.rotate(c).ok()?).ok();
        let (floor, middle, _) = self.on_floor(parent, at)?;
        let mut ring = [Vec3::ZERO; 4];
        for (r, c) in ring.iter_mut().zip(corners) {
            let (f, p, _) = self.on_floor(parent, placed(*c)?)?;
            if f != floor {
                return None;
            }
            *r = p;
        }
        Some((floor, ring, middle))
    }

    /// #8950: the first link on `legs` (a route a body of another class takes) too narrow for this view's class, said
    /// as a route refused for it says it ([`Map::too_narrow_words`]).
    pub fn too_narrow_on(&self, legs: &[Leg]) -> Option<String> {
        legs.iter()
            .filter_map(|l| l.link)
            .find_map(|id| self.map.too_narrow_words(id))
    }

    /// The legs a form's walk takes from where `body` stands to `goal` (µm, `node`'s frame), across the links on the
    /// way (C17, #3453): [`Town::plan`]'s route, the ground it crosses not recorded (a form's walk is not planned again
    /// by the ladder).
    pub fn plan(&self, body: &Body, node: Id, goal: Vec3) -> Result<Vec<Leg>, Refusal> {
        if node == self.ground
            && node_of(body) == node
            && let Some(surface) = self.surface_of(body)
        {
            // Over the goal itself: the way there need not be the straight line (#9691).
            surface.check_headroom_at(body, goal)?;
        }
        let mut scratch = self.scratch.borrow_mut();
        plan_on(
            &mut MapRef::Shared(self.map, &mut scratch),
            self.tree,
            self.link_at,
            self.buildings,
            self.ground,
            self.wet(body),
            self.locks,
            body,
            node,
            goal,
        )
        .map(|(legs, _, _, _)| legs)
    }

    /// Each node's surface a body stands on.
    pub fn surfaces(&self) -> &'a BTreeMap<Id, Surface> {
        self.surfaces
    }

    /// Point `at` of node `node`'s frame (µm) carried up the tree to the first node a body stands on (the open ground,
    /// or a building's floor), with the turn from `node`'s axes to that node's (C17, #3453): a deck's floor for what the
    /// ground holds and stands on the deck ([`crate::ground::stands`]). `None` when no node above holds a surface.
    pub fn on_floor(&self, node: Id, at: Vec3) -> Option<(Id, Vec3, Quat)> {
        let (mut on, mut at, mut turn) = (node, at, Quat::IDENTITY);
        let mut below = None;
        for _ in 0..64 {
            if self.surfaces.contains_key(&on) {
                let on_deck = below
                    .and_then(|thing| self.deck_under(self.tree, thing))
                    .and_then(|d| d.carry(at, turn).map(|(p, t)| (d.floor, p, t)));
                return on_deck.or(Some((on, at, turn)));
            }
            let n = self.tree.node(self.tree.handle(on)?)?;
            let (place, parent) = (n.place()?, n.parent()?);
            at = place
                .position
                .plus(place.orientation.rotate(at).ok()?)
                .ok()?;
            turn = place.orientation.then(turn).ok()?;
            below = Some(on);
            on = parent;
        }
        None
    }

    /// The deck `thing`, a child of the open ground in `tree`, stands on ([`crate::ground::stands::deck_under`]), when
    /// this view has it as ground to walk.
    pub fn deck_under(&self, tree: &Tree, thing: Id) -> Option<crate::ground::stands::Deck> {
        deck_in(tree, self.ground, self.index, self.surfaces, thing)
    }

    /// The planning call (#3167): the line from where `body` stands toward `to` on its node, `[here, to]` when a
    /// straight walk reaches `to`, else the first line of N5's route there. Counted. It reads the body's place, the
    /// surfaces, the map and the tree and writes only the map's caches, so the world's tick (K18, #3160) may run it
    /// off the clock thread and hand the line back.
    pub fn search(&self, body: &Body, to: Vec3) -> Result<Line, Refusal> {
        let node = node_of(body);
        let p = [body.pose.position.x, body.pose.position.z];
        let line = |points: Vec<[i64; 2]>, whole: bool| Line::new(body, to, points, whole);
        if self.open(body, to)? {
            let mut points = vec![p, [to.x, to.z]];
            let (_, led) = self.round_lying(body, &mut points, None);
            let mut l = line(points, true);
            l.led = led;
            return Ok(l);
        }
        let map = self.map;
        let (has, wet) = self.wet(body);
        let g = self.ground_of(body);
        let (Some(from), Some(goal)) = (
            wet.or_else(|| map.spot_near(node, body.pose.position, AT_EDGE)),
            // A link's near end lies on its piece's edge, within the grid's rounding; in the water, on its own
            // ground's edge (#3225).
            match (g, self.water) {
                (crate::gaits::Ground::Dry, _) | (_, None) => map.spot_near(node, to, AT_EDGE),
                (g, Some(w)) => w.near(map, g, to),
            },
        ) else {
            return Err(refusal("off-ground", show(node)));
        };
        let t0 = self.now();
        // The body's own place (µm) tells which side of a pinch a start rounded or pushed onto it is on (#5595).
        // The leg is walked on this node alone: a link is crossed only at a leg's end, so a line through a doorway
        // beside the way leads a walker to where it cannot go on (#8275: through a pavilion open on all its sides,
        // a little shorter than the ground round it that the walk was planned over). Where no such way is left (the
        // ground changed, or it was sent where its walk was not planned), the line there is as a whole route gives it.
        let mut scratch = self.scratch.borrow_mut();
        let side = Some(p);
        let by = By {
            has,
            who: Some((body.id, self.locks)),
        };
        let r = map
            .route_on_node(&mut scratch, self.tree, from, side, goal, by)
            .or_else(|_| map.route_from(&mut scratch, self.tree, from, side, goal, by));
        drop(scratch);
        let t1 = self.now();
        self.spend(|s| {
            s.searches += 1;
            s.search_ns += t1.saturating_sub(t0);
        });
        let r = r?;
        let start = [from.at[0], from.at[2]];
        let end = [goal.at[0], goal.at[2]];
        // The line's points that are not where the body stands (the funnel may repeat a point), mm.
        let mut corners: Vec<[i64; 2]> = r.first_line.iter().skip(1).copied().collect();
        corners.dedup();
        corners.retain(|&c| c != start);
        if corners.is_empty() {
            // Standing where the line ends, on the edge of its piece: aim at the goal, and check again next call (as
            // each tick searched before #3167).
            let points = vec![p, [to.x, to.z]];
            if let Some((by, whole)) = self.round_low(body, to, &points) {
                return Ok(line(by, whole));
            }
            let mut l = line(points, false).on_by(r.length);
            l.check = 1;
            return Ok(l);
        }
        let mut whole = corners.last() == Some(&end);
        let mut points = vec![p];
        points.extend(corners.iter().map(|c| [c[0] * 1000, c[1] * 1000]));
        // On the open ground the first line ends on its square's edge: the line goes on to the next portal the route
        // crosses (where the route aims at it, the ground's frame), or the goal, so the walker is searched for again
        // inside the next square, not on the edge between the two.
        let mut past = None;
        if !whole && node == self.ground {
            let edge = corners[corners.len() - 1];
            let on = match r.waypoints.get(1) {
                Some(w) => [w[0], w[2]],
                None => {
                    whole = true;
                    end
                }
            };
            // That stretch is straight, whatever stands on the next piece: the piece's own line is kept beside it,
            // for a walker refused on it (#5650). Its time is the search's.
            let t0 = self.now();
            let by_route = self.by_route(body, &r, &points, edge, on);
            let t1 = self.now();
            self.spend(|s| s.search_ns += t1.saturating_sub(t0));
            past = by_route.map(|by_route| Past {
                at: points.len(),
                stretch: [edge, on],
                by_route,
            });
            points.push([on[0] * 1000, on[1] * 1000]);
        }
        self.round(body, &mut points);
        if let Some((by, to_it)) = self.round_low(body, to, &points) {
            return Ok(line(by, whole || to_it));
        }
        let (past, led) = self.round_lying(body, &mut points, past);
        let mut l = line(points, whole).on_by(r.length);
        (l.past, l.led) = (past.map(Box::new), led);
        Ok(l)
    }

    /// [`Town::low_near`], of the ground this view walks on.
    pub(crate) fn low_near(&self, body: &Body, about: i64) -> bool {
        node_of(body) == self.ground
            && (self.surface_of(body)).is_some_and(|s| low_about(s, body, about))
    }

    /// The line `points` of a body whose head is higher than its ground is cut for, led round what hangs too low for it
    /// ([`super::super::under`], #8145), and whether it goes all the way: to `to`, or to where the line ends. None where nothing
    /// hangs over the line, and where no such way is found: then it goes on as it did, and a step it cannot take is
    /// refused by name.
    fn round_low(
        &self,
        body: &Body,
        to: Vec3,
        points: &[[i64; 2]],
    ) -> Option<(Vec<[i64; 2]>, bool)> {
        // Room for a way round the end of what is built here, and how far off `to` may be for the way to go all of it.
        const ABOUT: i64 = 4_000_000;
        const NEAR: i64 = 16_000_000;
        if body.extent() <= crate::ground::BODY_HIGH * 1000 || node_of(body) != self.ground {
            return None;
        }
        let s = self.surface_of(body)?;
        let v = |[x, z]: [i64; 2]| Vec3::new(x, body.pose.position.y, z);
        let head = |a: [i64; 2], b: [i64; 2]| s.head_clear(body, v(a), v(b));
        if points.windows(2).all(|w| head(w[0], w[1])) {
            return None;
        }
        let stands = |p: &[i64; 2]| {
            let on = s.land(body, v(*p));
            on.is_ok_and(|b| [b.pose.position.x, b.pose.position.z] == *p)
        };
        let (from, last, to) = (*points.first()?, *points.last()?, [to.x, to.z]);
        let mut ends = vec![to];
        if last != to {
            let near = dist2_xz(from, to) <= sq(NEAR);
            ends.insert(usize::from(near), last);
        }
        let mut line = points.to_vec();
        line.extend((ends[0] == to && last != to).then_some(to));
        let [[x, u], [z, w]] = [0, 1].map(|i| {
            let on = || line.iter().map(|p| p[i]);
            [
                on().min().unwrap_or(0) - ABOUT,
                on().max().unwrap_or(0) + ABOUT,
            ]
        });
        let rings = super::super::under::nearest(s.low_over(body, [x, z, u, w]), &line);
        // As far out from a corner as a walker's own ([`View::round`]).
        let out = |c: [i64; 2], u: [i128; 2]| {
            let by = |r: i64| [0, 1].map(|i| c[i] + (u[i] * i128::from(r) / UNIT) as i64);
            [ROUND, AT_CORNER].map(by).into_iter().find(&stands)
        };
        let corners = rings.iter().flat_map(|r| {
            let n = r.len();
            (0..n).filter_map(move |k| {
                Some((r[k], outward(r[(k + n - 1) % n], r[k], r[(k + 1) % n])?))
            })
        });
        let mut by: Vec<[i64; 2]> = corners.filter_map(|(c, u)| out(c, u)).collect();
        by.extend(points[1..points.len() - 1].iter().filter(|p| stands(p)));
        // A walker turns for the next point within [`AT_CORNER`] of the one before, on either side of it: a step under
        // something goes along its edge at best, not on to that point, so all of that goes clear.
        let walks = |a: [i64; 2], b: [i64; 2]| {
            let [x, z] = [b[0] - a[0], b[1] - a[1]];
            let l = (sq(x) + sq(z)).isqrt().max(1);
            let off = |d: i64| (i128::from(d) * i128::from(AT_CORNER) / l) as i64;
            let beside = [
                [a[0] - off(z), a[1] + off(x)],
                [a[0] + off(z), a[1] - off(x)],
            ];
            self.walks(body, a, b) && (a == from || beside.into_iter().all(|a| head(a, b)))
        };
        let way = |end| {
            Some((
                super::super::under::round(from, end, &by, walks)?,
                end == to,
            ))
        };
        ends.into_iter().find_map(way)
    }

    /// What lies loose underfoot about the way `points` of `body` (#8555): none off the dry open ground.
    fn lying_about(&self, body: &Body, points: &[[i64; 2]]) -> Vec<[[i64; 2]; 4]> {
        // Room for a way round: past the length of what a body steps over here.
        const ABOUT: i64 = 4_000_000;
        if node_of(body) != self.ground || self.ground_of(body) != crate::gaits::Ground::Dry {
            return Vec::new();
        }
        let Some(s) = self.surface_of(body) else {
            return Vec::new();
        };
        let bb = points.iter().fold(
            [i64::MAX, i64::MAX, i64::MIN, i64::MIN],
            |[x, z, u, v], p| [x.min(p[0]), z.min(p[1]), u.max(p[0]), v.max(p[1])],
        );
        let about = [bb[0] - ABOUT, bb[1] - ABOUT, bb[2] + ABOUT, bb[3] + ABOUT];
        s.lying(about, super::super::lying::WORKED)
    }

    /// Leads the line `points` round what lies loose underfoot, where it runs along it and the ground allows
    /// ([`super::super::lying`], #8555). Its straight stretch past an edge (`past`) keeps its place among the points; one led
    /// round something is no straight stretch any more, and each part of it is ground this body can walk. The points it
    /// put in are given too.
    fn round_lying(
        &self,
        body: &Body,
        points: &mut Vec<[i64; 2]>,
        mut past: Option<Past>,
    ) -> (Option<Past>, Vec<[i64; 2]>) {
        let mut led = Vec::new();
        let pieces = self.lying_about(body, points);
        if pieces.is_empty() {
            return (past, led);
        }
        let mut k = 1;
        while k < points.len() {
            let by = super::super::lying::round(&pieces, points[k - 1], points[k], |a, b| {
                self.walks(body, a, b)
            });
            let n = by.len();
            match past.as_mut() {
                Some(p) if p.at == k && n > 0 => past = None,
                Some(p) if p.at >= k => p.at += n,
                _ => {}
            }
            led.extend_from_slice(&by);
            points.splice(k..k, by);
            k += n + 1;
        }
        (past, led)
    }

    /// Keeps `body` on its line `l` round what lies there, asked once in [`LEAVE`] calls. It moves on past a point that
    /// only leads it round something once a straight walk to the point after it has no more underfoot than the way by
    /// it ([`Line::led`]). Whether the line no longer serves: pushed aside, it would walk along something that its line
    /// goes beside, and it was not led round anew on its way there yet ([`Line::again`]).
    fn led_astray(&self, body: &Body, l: &mut Line) -> Result<bool, Refusal> {
        if !l.check.is_multiple_of(LEAVE) {
            return Ok(false);
        }
        let p = [body.pose.position.x, body.pose.position.z];
        let (from, by) = (l.points[l.next - 1], l.points[l.next]);
        let on = l.points.get(l.next + 1).copied();
        let pieces = self.lying_about(body, &[p, by, on.unwrap_or(by)]);
        if pieces.is_empty() {
            return Ok(false);
        }
        let underfoot = |way: &[[i64; 2]]| super::super::lying::underfoot(&pieces, way);
        if let Some(on) = on.filter(|_| l.led.contains(&by))
            && underfoot(&[p, on]) <= underfoot(&[p, by, on])
            && self.clear(body, on, 0)?
        {
            l.points[l.next] = p;
            l.next += 1;
            return Ok(false);
        }
        let along = |a: [i64; 2]| super::super::lying::runs_along(&pieces, a, by);
        if l.again == Some(l.to) || !along(p) || along(from) {
            return Ok(false);
        }
        l.again = Some(l.to);
        Ok(true)
    }

    /// [`around_still`] over this town's ground, for a leg on floor `floor` with no link: every point on dry ground, out
    /// of every passage. Never on the clock.
    pub(crate) fn past_still(
        &self,
        body: &Body,
        floor: Id,
        to: Vec3,
        by: Vec3,
        room: i64,
    ) -> Option<Vec<Leg>> {
        crate::commit::off_clock();
        if node_of(body) != floor || self.ground_of(body) != crate::gaits::Ground::Dry {
            return None;
        }
        let from = body.pose.position;
        around_still(from, to, by, room, |a, b| {
            let at = Vec3::new(b[0], from.y, b[1]);
            self.on_map(floor, at)
                && !self.in_passage_by(floor, at, skills::route::AT_GOAL)
                && self.walks(body, a, b)
        })
    }

    /// Whether `body`, were it at `from`, walks straight to `to` on the surface it stands on (x and z, µm): the
    /// controller's dry run, as [`View::straight`] from its own place.
    pub(crate) fn walks(&self, body: &Body, from: [i64; 2], to: [i64; 2]) -> bool {
        let Some(s) = self.surface_of(body) else {
            return false;
        };
        let start = Vec3::new(from[0], body.pose.position.y, from[1]);
        let at = |b: &Body, p| dist2_xz([b.pose.position.x, b.pose.position.z], p) <= sq(ON_POINT);
        s.land(body, start).is_ok_and(|b| {
            at(&b, from)
                && Controller::probe(
                    s,
                    &b,
                    walk([to[0] - from[0], to[1] - from[1]]),
                    1_000_000,
                    0,
                )
                .is_ok_and(|b| at(&b, to))
        })
    }

    /// `line` (where the body stands, then its first piece's corners, the last the point `edge` on the piece's edge,
    /// µm) carried on to `on` by the next piece's own line (#5650), its corners moved out ([`View::round`]): `edge`
    /// and `on` (x and z mm) are the ends of the stretch route `r` crosses that piece by. `None` where the route goes
    /// on across a link, not a piece, or the piece's own line is that straight stretch.
    pub(super) fn by_route(
        &self,
        body: &Body,
        r: &Route,
        line: &[[i64; 2]],
        edge: [i64; 2],
        on: [i64; 2],
    ) -> Option<Vec<[i64; 2]>> {
        let node = node_of(body);
        let &(_, next) = r.crossed.get(1)?;
        // A link crossed there is no piece of this node's: only a patch the route crosses is.
        r.hops
            .iter()
            .any(|h| matches!(h, Hop::Patch { at, piece } if *piece == next && at.node == node))
            .then_some(())?;
        // Both ends on one piece, and no abilities, so no shore to cross: the line inside it, no search of portals.
        let spot = |[x, z]: [i64; 2]| Spot {
            piece: next,
            at: [x, 0, z],
        };
        let mut scratch = self.scratch.borrow_mut();
        let inside = self
            .map
            .route_in(&mut scratch, self.tree, spot(edge), spot(on), 0u8)
            .ok()?;
        drop(scratch);
        // Its own ends may have been moved onto the piece by the grid's rounding: the stretch's ends are kept.
        let n = inside.first_line.len();
        let between = inside.first_line.get(1..n.saturating_sub(1))?;
        if between.is_empty() {
            return None;
        }
        let mut points = line.to_vec();
        points.extend(
            between
                .iter()
                .chain([&on])
                .map(|c| [c[0] * 1000, c[1] * 1000]),
        );
        points.dedup();
        self.round(body, &mut points);
        Some(points)
    }

    /// Each corner between a line's first and last point, moved [`ROUND`] out from its turn (or [`AT_CORNER`], where
    /// that is off the surface), so a walker that reaches it and turns for the next is clear of the edge it went round
    /// (#3473). Otherwise a square corner (N11a's steep cells, cut whole) stops a walker: it comes within
    /// [`AT_CORNER`] of the corner, turns for the next, walks into the face beside it, and slides ever less along it.
    pub(super) fn round(&self, body: &Body, points: &mut [[i64; 2]]) {
        let node = node_of(body);
        let Some(s) = self.surface_of(body) else {
            return;
        };
        let line = points.to_vec();
        for k in 1..line.len().saturating_sub(1) {
            let Some(u) = outward(line[k - 1], line[k], line[k + 1]) else {
                continue;
            };
            let c = line[k];
            for r in [ROUND, AT_CORNER] {
                let o = [
                    c[0] + (u[0] * i128::from(r) / UNIT) as i64,
                    c[1] + (u[1] * i128::from(r) / UNIT) as i64,
                ];
                let frame = Frame { node, slot: None };
                if s.place(node, frame, Vec3::new(o[0], 0, o[1]), Quat::IDENTITY)
                    .is_ok()
                {
                    points[k] = o;
                    break;
                }
            }
        }
    }

    /// A link taken in turns as the walk reads it ([`Town::read_link`]).
    pub fn read_link(&self, link: Id) -> Option<Seen> {
        link_seen(self.turns, self.link_at, self.buildings, self.tree, link)
    }
}
