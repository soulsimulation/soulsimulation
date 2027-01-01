//! What the world does for a body nobody drives now: a walk to a place out of the way, and its sleep there.

use super::*;

/// `id` placed on `floor` at `at`, else at the floor's nearest legal point to it by the walk-out's rule
/// (`sim::ground::exits::nearest`): a point it may stand on, placed there at once (a restart, not a move), or
/// `off-surface` when the floor holds none for its build. Never ground sealed off from the main ground (`floors`'
/// [`sim::mover::Floors::sealed`]: a pocket no walk from outside reaches), so a restart never shuts a body in.
pub fn legal_near(
    floors: &dyn sim::mover::Floors,
    floor: &sim::mover::Surface,
    id: Id,
    frame: Frame,
    at: Vec3,
    facing: Quat,
    build: Build,
) -> R<Moved> {
    let sealed = |p: Vec3| floors.sealed(frame.node, p, build);
    if !sealed(at)
        && let Ok(b) = floor.place_built(id, frame, at, facing, build)
    {
        return Ok(b);
    }
    let (_, to) = floor
        .nearest_where(at, &|p| !sealed(p))
        .ok_or_else(|| Refusal {
            name: "off-surface",
            detail: format!("({}, {}) µm: no legal point on its floor", at.x, at.z),
        })?;
    floor.place_built(id, frame, to, facing, build)
}

/// The wind-down's view of the world (B16, #2751): the bodies as the controller holds them and the open ground.
struct WindGround<'a> {
    pub(super) b: &'a Bodies,
}

/// How near another body a spot may be, µm: room to stand, and room to lie down.
pub(super) const ROOM: i64 = 800_000;

const ROOM_LYING: i64 = 1_500_000;

/// How far a spot is from ground others work on, µm (#11441): the largest class of body fits, and a walk may end short.
const KEPT_OFF: i64 = 1_600_000;

/// How far from where the log had it a restart looks for a clear point, µm.
pub(super) const RESTART_SEARCH: i64 = 5_000_000;

impl Ground for WindGround<'_> {
    fn at(&self, body: Id) -> Option<[i64; 2]> {
        let p = self.b.runner.controller.body(body)?.pose;
        if !matches!(p.support, Support::Surface { .. }) || p.frame.slot.is_some() {
            return None;
        }
        if p.frame.node == self.b.town.ground {
            return Some([p.position.x, p.position.z]);
        }
        // Up on what others work on: beside that, for its way off it.
        let up = |w: &&sim::slots::worked::Worked| {
            w.floor == self.b.town.ground && w.up.contains(&p.frame.node)
        };
        if let Some(w) = self.b.slots.worked().iter().find(up) {
            return Some(w.middle);
        }
        // On a building's floor: where that is on the open ground.
        let place = self
            .b
            .town
            .buildings
            .iter()
            .find(|bl| bl.floors.contains_key(&p.frame.node))?
            .place;
        let q = place.point(p.position).ok()?;
        Some([q.x, q.z])
    }

    fn held(&self, body: Id) -> bool {
        let c = &self.b.runner.controller;
        self.b.orders.open(body).is_some()
            || self.b.waiting.iter().any(|w| w.body == body)
            || self
                .b
                .live
                .get(&body)
                .is_some_and(|(id, _)| self.b.wind_moves.get(&body) != Some(id))
            || c.carried(body)
            || c.carrying(body).is_some()
    }

    fn walking(&self, body: Id) -> bool {
        self.b.wind_moves.get(&body).is_some_and(|id| {
            self.b
                .live
                .get(&body)
                .is_some_and(|(i, l)| i == id && matches!(l, Live::Walk))
        })
    }

    fn aboard(&self, body: Id) -> bool {
        self.b.runner.controller.body(body).is_some_and(|m| {
            matches!(
                m.pose.support,
                Support::Track | Support::Volume { .. } | Support::None
            )
        })
    }

    fn abed(&self, body: Id) -> bool {
        self.b.slots.held_by(body).is_some() && self.b.slots.stance(body) == Some(Stance::Lie)
    }

    fn clear(&self, p: [i64; 2], lying: bool) -> bool {
        let room = if lying { ROOM_LYING } else { ROOM };
        self.outdoors(p)
            && !(lying && self.b.slots.worked_at((self.b.town.ground, p), KEPT_OFF))
            && self.b.runner.controller.bodies().all(|m| {
                let q = m.pose.position;
                m.pose.frame.node != self.b.town.ground
                    || (i128::from(q.x - p[0])).pow(2) + (i128::from(q.z - p[1])).pow(2)
                        >= i128::from(room).pow(2)
            })
    }

    fn kept(&self, body: Id) -> bool {
        !self.b.slots.worked().is_empty()
            && crate::engine::join_place(&self.b.runner.controller, &self.b.slots, body)
                .is_some_and(|at| self.b.slots.worked_at(at, self.b.radius(body)))
    }

    fn leads(&self, body: Id, [x, z]: [i64; 2]) -> bool {
        let ground = self.b.town.ground;
        let to = |m: &sim::mover::Body| {
            let s = self.b.town.surfaces_for(self.b.size(body))?.get(&ground)?;
            let at = Vec3::new(x, 0, z);
            let frame = Frame {
                node: ground,
                slot: None,
            };
            let to = s
                .place(body, frame, at, replica::pose::Quat::IDENTITY)
                .ok()?;
            // From another floor its walk finds the way down, or ends short.
            Some(m.pose.frame.node != ground || self.b.town.may_walk_to(m, to.pose.position))
        };
        let m = self.b.runner.controller.body(body);
        m.and_then(to).unwrap_or(false)
    }

    fn outdoors(&self, p: [i64; 2]) -> bool {
        let ground = self.b.town.ground;
        self.b.town.surfaces.get(&ground).is_some_and(|s| {
            let frame = Frame {
                node: ground,
                slot: None,
            };
            s.place(
                ground,
                frame,
                Vec3::new(p[0], 0, p[1]),
                replica::pose::Quat::IDENTITY,
            )
            .is_ok()
        })
    }

    fn centre(&self) -> [i64; 2] {
        let mut n = 0i128;
        let (mut x, mut z) = (0i128, 0i128);
        for bl in &self.b.town.buildings {
            x += i128::from(bl.place.pos.x);
            z += i128::from(bl.place.pos.z);
            n += 1;
        }
        if n == 0 {
            return [0, 0];
        }
        [
            i64::try_from(x / n).unwrap_or(0),
            i64::try_from(z / n).unwrap_or(0),
        ]
    }
}

/// What the world has a body do that a part would shut in ([`Bodies::goes_out`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// It is on its way already, or ends what it does first.
    Goes,
    Rises,
    Walks,
    Carried,
    /// It can't be moved now.
    Stays,
}

fn asleep_shape() -> SkillShape {
    SkillShape {
        name: Name::new("souls:asleep").unwrap_or_else(|| unreachable!("a literal name")),
        claims: vec![Want::All(Class::Locomotion)],
        blocks: vec![],
        cancelled_by: vec![],
    }
}

impl Bodies {
    /// Who sleeps, as a site reads it (#11441): whoever the wind-down put to sleep, and whoever lies in a place of a thing.
    pub fn sleepers(&self) -> impl Iterator<Item = Id> + '_ {
        self.runner
            .controller
            .ids()
            .filter(|b| self.asleep(*b) || self.slots.stance(*b) == Some(Stance::Lie))
    }

    /// The grounds that are worked on are `grounds` from `now` (#11441): nobody lies down on them, and whoever found no
    /// way off one looks again.
    pub fn work_on(&mut self, grounds: Vec<sim::slots::worked::Worked>, now: Micros) {
        self.slots.work_on(grounds);
        self.wind.look_again(now);
    }

    pub(super) fn size(&self, body: Id) -> replica::kinds::sizes::Size {
        let build = self.runner.controller.build(body);
        build.map_or(replica::kinds::sizes::Size::Standard, |b| b.size)
    }

    /// `body`'s radius, µm.
    pub(super) fn radius(&self, body: Id) -> i64 {
        self.size(body).radius_mm() * 1000
    }

    /// The wind-down's moves due at body time `at` (B16): each through the moves every intent takes (a rise, N7's
    /// walk to a point on the open ground), or a lie where the body stands; each written as the world's record.
    /// Nothing is read when nothing is due: a sleeping body costs no tick time.
    pub(super) fn wind_step(&mut self, at: Micros) {
        if self.wind.next().is_none_or(|t| t > at) {
            return;
        }
        let mut wind = std::mem::take(&mut self.wind);
        let orders = wind.step(at, &WindGround { b: self });
        self.wind = wind;
        for o in orders {
            self.wind_do(&o, at);
        }
    }

    fn wind_do(&mut self, o: &Order, at: Micros) {
        let body = o.body;
        for d in &o.what {
            match *d {
                Do::Stop => {
                    if let Some(id) = self.wind_moves.remove(&body) {
                        self.cancel(id);
                    }
                }
                Do::Stand => {
                    self.wake_ground(body);
                    if self.slots.held_by(body).is_some() {
                        self.wind_move(body, Ask::Rise);
                    }
                }
                Do::Walk([x, z]) => {
                    let node = self.town.ground;
                    self.wind_move(
                        body,
                        Ask::Walk {
                            node,
                            point: Some(Vec3::new(x, 0, z)),
                            gait: None,
                        },
                    );
                }
                Do::Lie => self.lay(body),
            }
        }
        if let Some(s) = self.wind.state(body) {
            let e = wind_down::record(o, s, at, 0);
            self.wind_log.push(e);
        }
    }

    /// A walk the world starts for `body` to `to` on `node`, in its axes, under `id` (0.135 G3): N7's walk as an
    /// intent's, but nothing else is committed with it, so no other body's waiting sit, lie or rise result is taken or
    /// lost (that is [`Bodies::start`]'s, with its answers). Its place is one of `activity`'s: the spot tables keep no
    /// room between two places of one activity, as its def spaced them (#5605: holding hands, 0.5 m apart).
    fn walk_own(&mut self, body: Id, node: Id, to: Vec3, id: Id, activity: Id) -> R<()> {
        // On a floor of a thing the place is as high as that floor lies in it (#9142); the open ground's is its map's.
        let y = if node == self.town.ground { 0 } else { to.y };
        let goal = self.goal(None, body, node, Some(Vec3::new(to.x, y, to.z)));
        self.replace(body);
        let mut walk = Box::new(Route::sent(self.pace((id, body), None), self.runner.tick));
        // #7475: it ends on its place, not up to a spot's reach short of it.
        walk.spot_within = skills::route::ON_SPOT;
        let r = goal.and_then(|g| self.runner.send(body, walk, g, id));
        if r.is_ok() {
            // A failed walk must not relabel an earlier grant under the same join.
            self.runner.places_of([(id, activity)]);
            self.live.insert(body, (id, Live::Walk));
        }
        r
    }

    /// The place walks under way, by (activity, body) (0.135 G3): one whose member has left its activity ends where
    /// it stands at the next [`Bodies::take_places`].
    pub fn place_walks(&self) -> BTreeSet<(Id, Id)> {
        self.place_moves.keys().copied().collect()
    }

    /// A displaced grant needs a pass without a walk before the same place
    /// can be requested again. The activity still owns that exact request.
    pub(crate) fn retrying_place(&self, activity: Id, body: Id, point: Vec3) -> bool {
        self.places_off.get(&(activity, body)) == Some(&point)
    }

    /// A holder who moved with a part no longer occupies its pickup. The
    /// original target and the granted place can differ on crowded ground.
    pub(crate) fn release_vacated_pickup(&mut self, parent: Id, body: Id, join: Id) {
        if let Some((target, _)) = self.runner.asks.get(&body)
            && let Some(grant) = self.runner.granted.get(&body)
            && let Some(m) = self.runner.controller.body(body)
            && m.pose.frame.slot.is_none()
            && sim::index::place_of(m).0 == target.node
            && [target.point(), *grant]
                .into_iter()
                .all(|p| place_gap(m.pose.position, p) > i128::from(ON_PLACE))
        {
            self.release_pickup(parent, body, join);
        }
    }

    /// Only a finished walk to the parent pickup can go, never a child or a new order.
    pub(crate) fn release_pickup(&mut self, parent: Id, body: Id, join: Id) {
        if self.moving(body).is_none()
            && !self.asking(body)
            && !self.runner.running(body)
            && self.runner.thing_of(body) == Some(parent)
            && self
                .runner
                .asks
                .get(&body)
                .is_some_and(|(_, by)| *by == join)
            && self.runner.granted.contains_key(&body)
        {
            self.runner.end_order(body);
        }
    }

    /// End a withdrawn place walk only while it still owns the body. Another order may have replaced it.
    pub(crate) fn retain_place_walks(&mut self, keep: impl Fn(Id, Id, Option<Id>) -> bool) {
        self.place_moves.retain(|&(a, body), (id, _, joined, _)| {
            if keep(a, body, joined.then_some(*id)) {
                return true;
            }
            if self.live.get(&body).is_some_and(|(i, _)| *i == *id) {
                self.runner.end_order(body);
                self.live.remove(&body);
            }
            false
        });
    }

    /// Members taking their places (0.135 G3, `sim::activity::places`): `(activity, body, Soul, node, place,
    /// facing)`, the place in `node`'s axes. Each walks there by the path every walk intent takes
    /// ([`Bodies::start`]), as its Soul's own, then turns to its facing; one already within 1 cm ([`skills::route::ON_SPOT`]) only turns. A seated
    /// member, or one no longer on `node`, is placed where it is. A walk to a place no longer in `todo` (its member
    /// left) ends.
    ///
    /// #7044: a member has taken its place only when it stands on it (within [`ON_PLACE`]). A walk the spot tables
    /// grant another spot than its place (a spot rings out, an overflow point: something that stays keeps the place)
    /// is ended where the member stands, so nobody is walked away from its place. A member whose walk ended off its
    /// place, or could not start (a move holds its legs), waits where it stands until its activity's other place
    /// walks have ended, then walks again, together with every other member still off its place: a co-member that
    /// stood on its place has by then walked to its own, and those walking together keep no place from each other.
    /// They walk again at once while each time brings another member onto its place; when it brings none, after
    /// [`WALK_AGAIN_AFTER`] (a co-member whose legs a move holds is free soon) and then twice as long each time, and
    /// at most [`PLACES_AGAIN`] such times in a row. Then what keeps them off stays (a body of no activity at rest, a
    /// thing): each keeps where it stands, reported `off`, and the activity goes on without waiting for it. A place is
    /// a target, never a constraint.
    ///
    /// Returns the members whose taking has ended, by (activity, body): placed, or left off their places.
    pub fn take_places(&mut self, todo: &[(Id, Id, Id, Id, Vec3, Quat)]) -> Taken {
        self.take_places_by(todo, &BTreeMap::new()).0
    }

    /// [`Bodies::take_places`], each member named in `joins` (by activity and body) walking under the intent there,
    /// its join, rather than one of its own: the fifth order (`crate::engine::steps`). Also returns the place walks it
    /// started, by (activity, body).
    pub fn take_places_by(
        &mut self,
        todo: &[(Id, Id, Id, Id, Vec3, Quat)],
        joins: &BTreeMap<(Id, Id), Id>,
    ) -> (Taken, Vec<(Id, Id)>) {
        self.take_places_facing(todo, joins, todo.len(), |_, _, _| false)
    }

    /// #9319: for a joined lead the given direction is the load's heading.
    /// Its leader already faces its grip, even on the tick the walk arrives.
    ///
    /// #8145: the places from `builds` on are those a build gives its members. Of two such members off their places and
    /// in each other's way ([`Bodies::ways_meet`]) one walks again and the other stands, the other one next time:
    /// together they would only meet again. With nobody brought onto its place they walk again no longer than a crew's
    /// walk with its part may last (`crate::engine::steps::LED_GIVEN_UP`): the build then says who is in the way.
    ///
    /// #9142: such a member's place may be on another floor than the one it stands on (up a ladder onto a deck of what
    /// is being built, and down again): it walks there as any walk to that floor goes.
    pub(crate) fn take_places_facing(
        &mut self,
        todo: &[(Id, Id, Id, Id, Vec3, Quat)],
        joins: &BTreeMap<(Id, Id), Id>,
        builds: usize,
        holds: impl Fn(Id, Id, Id) -> bool,
    ) -> (Taken, Vec<(Id, Id)>) {
        let sent = |k: &(Id, Id)| todo.iter().any(|t| (t.0, t.1) == *k);
        let stand_by = std::mem::take(&mut self.stand_by);
        self.retain_place_walks(|a, b, _| sent(&(a, b)));
        self.places_off
            .retain(|k, _| sent(k) || stand_by.contains(k));
        self.places_again.retain(|a, _| {
            todo.iter().any(|t| t.0 == *a) || stand_by.iter().any(|(of, _)| of == a)
        });
        self.stood_by.retain(sent);
        self.stood_by.extend(stand_by);
        // A resend of the same order keeps its granted spot. Give the planner one pass without
        // the displaced ask before the activity retries under that same join (#8308).
        let mut released = BTreeSet::new();
        let (mut out, mut walked) = (Taken::default(), Vec::new());
        for (k, &(activity, body, _, node, to, facing)) in todo.iter().enumerate() {
            let key = (activity, body);
            let Some(m) = self.runner.controller.body(body) else {
                out.placed.push(key);
                continue;
            };
            let there = sim::index::place_of(m).0 == node;
            if m.pose.frame.slot.is_some() || !(there || k >= builds) {
                out.placed.push(key);
                continue;
            }
            // From another floor its place is as far as can be: the two are not in one frame.
            let off = |p: Vec3| if there { place_gap(p, to) } else { i128::MAX };
            let gap = off(m.pose.position);
            // On it (`ON_SPOT`, where a walk to it ends): a member farther walks, so two members end at most twice that
            // off the distance their places keep (0.134 item 5, #7475), whatever order they came in.
            let mut on = gap <= i128::from(skills::route::ON_SPOT);
            if let Some(&(id, goal, joined, began)) = self.place_moves.get(&key) {
                let live = self.live.get(&body).is_some_and(|(i, _)| *i == id);
                let displaced = self
                    .runner
                    .granted
                    .get(&body)
                    .map(|g| place_gap(*g, goal))
                    .filter(|&distance| distance > i128::from(ON_PLACE));
                if live || self.waiting.iter().any(|w| w.id == id) {
                    // Granted a spot off its place and no nearer it than the member stands: the walk ends here. One
                    // granted a nearer spot (its place kept by a wider body's room) walks to it, and ends off its place.
                    let stands = match there {
                        true => place_gap(m.pose.position, goal),
                        false => i128::MAX,
                    };
                    // When the arrangement changes, keep a grant that still fits or
                    // brings the member nearer the new place (#8383). End an obsolete
                    // walk only once no farther from the old place than it began.
                    let obsolete = goal != to
                        && stands <= began
                        && self
                            .runner
                            .granted
                            .get(&body)
                            .is_some_and(|g| place_gap(*g, to) > gap.max(i128::from(ON_PLACE)));
                    let astray = obsolete
                        || self.runner.overflow.contains(&body)
                        || displaced.is_some_and(|distance| distance >= stands);
                    if !(live && astray) {
                        continue;
                    }
                    self.runner.end_order(body);
                    self.live.remove(&body);
                    self.place_moves.remove(&key);
                    if goal == to {
                        // An overflow without a grant has no spot to release and retries at once.
                        if joined && displaced.is_some() {
                            released.insert(activity);
                        }
                        self.places_off.insert(key, to);
                        continue;
                    }
                } else {
                    self.place_moves.remove(&key);
                    // Its walk to this place ended: on it, or off it. One to an earlier place (the shape changed
                    // under it, #6481) walks on to this one.
                    if goal == to {
                        on = gap <= i128::from(ON_PLACE);
                        if !on {
                            // A finished walk can still hold the spot it reached. Only its
                            // own displaced grant may go, never a newer order's.
                            if joined
                                && self.moving(body).is_none()
                                && !self.runner.running(body)
                                && self.runner.asks.get(&body).is_some_and(|(_, by)| *by == id)
                                && displaced.is_some()
                            {
                                self.runner.end_order(body);
                                released.insert(activity);
                            }
                            self.places_off.insert(key, to);
                            continue;
                        }
                    }
                }
            }
            if !on {
                // Off this very place after a walk to it: it waits for its activity's other place walks to end.
                if self.places_off.get(&key) == Some(&to) {
                    continue;
                }
                if !self.stood_by.remove(&key) {
                    self.places_again.remove(&activity);
                }
                self.place_walk(key, node, to, joins.get(&key).copied(), &mut walked);
                continue;
            }
            self.places_off.remove(&key);
            // Arrived: turn to the place's facing, by a driver of its legs.
            let c = &mut self.runner.controller;
            let turn = SkillShape {
                name: Name::new("souls:take-place").unwrap_or_else(|| unreachable!("a name")),
                claims: vec![Want::All(Class::Locomotion)],
                blocks: Vec::new(),
                cancelled_by: Vec::new(),
            };
            if let Ok(d) = c.claim(body, &turn) {
                if !joins
                    .get(&key)
                    .is_some_and(|&join| holds(activity, body, join))
                {
                    let _ = c.set(body, d, Part::Facing(facing));
                }
                let _ = c.release(body, d);
                self.logged.remove(&body);
            }
            out.placed.push(key);
        }
        // The members off their places walk again together, once no place walk of their activity is under way.
        let waiting: BTreeSet<Id> = self.places_off.keys().map(|(a, _)| *a).collect();
        for activity in waiting {
            if released.contains(&activity) || self.place_moves.keys().any(|(a, _)| *a == activity)
            {
                continue;
            }
            let mut off: Vec<(Id, Id)> = self
                .places_off
                .keys()
                .filter(|(a, _)| *a == activity)
                .copied()
                .collect();
            if !off.iter().any(sent) {
                continue;
            }
            let now = self.runner.now;
            let build = todo.iter().skip(builds).any(|t| t.0 == activity);
            let most = build.then_some(crate::engine::steps::LED_GIVEN_UP);
            let last = self.places_again.get(&activity).copied();
            // One held back in the middle of its walk is still off its place.
            let held = (self.stood_by.iter())
                .filter(|&k| k.0 == activity && !sent(k) && !off.contains(k))
                .count();
            let count = off.len() + held;
            let (idle, first) = match walk_again(last, count, now, most) {
                Again::Wait => continue,
                Again::Walk(idle, first) => (idle, first),
                Again::Leave => {
                    self.places_again.remove(&activity);
                    for key in off {
                        self.places_off.remove(&key);
                        if sent(&key) {
                            out.off.push(key);
                        }
                    }
                    continue;
                }
            };
            self.places_again
                .insert(activity, (count, idle, now, first));
            if build {
                // In the order the build gives them, which a restart keeps, each time another one first.
                off.sort_by_key(|k| todo.iter().position(|t| (t.0, t.1) == *k));
                let turn = usize::from(idle) % off.len().max(1);
                off.rotate_left(turn);
            }
            let mut going: Vec<(Id, Vec3)> = Vec::new();
            for key in off {
                if let Some(&(_, _, _, node, to, _)) = todo.iter().find(|t| (t.0, t.1) == key) {
                    if build && going.iter().any(|&g| self.ways_meet(g, (key.1, to))) {
                        continue;
                    }
                    self.places_off.remove(&key);
                    self.place_walk(key, node, to, joins.get(&key).copied(), &mut walked);
                    if self.place_moves.contains_key(&key) {
                        going.push((key.1, to));
                    }
                }
            }
        }
        (out, walked)
    }

    /// Whether two bodies, each with the place it walks to, are in each other's way (#8145): the straight way of each
    /// comes nearer the other than both have room. Where only one is in the way, its own walk clears it.
    fn ways_meet(&self, (a, to_a): (Id, Vec3), (b, to_b): (Id, Vec3)) -> bool {
        let at = |id| self.runner.controller.body(id).map(|m| m.pose.position);
        let Some((p, q)) = at(a).zip(at(b)) else {
            return false;
        };
        let radius = |id| self.town.size_of(id).radius_mm();
        let room = crate::assembly::passing_room(radius(a), radius(b));
        let clear = |from, to, of| crate::assembly::pass_clear(from, to, of, room);
        !clear(p, to_a, q) && !clear(q, to_b, p)
    }

    /// Starts the walk of member `key` (activity, body) to its place `to` on `node` ([`Bodies::take_places`]); one
    /// that cannot start (a move holds the member's legs) leaves it off its place. It walks under `by` when given.
    fn place_walk(
        &mut self,
        key: (Id, Id),
        node: Id,
        to: Vec3,
        by: Option<Id>,
        walked: &mut Vec<(Id, Id)>,
    ) {
        let (activity, body) = key;
        let started = by.or_else(|| self.mint.mint().ok()).and_then(|id| {
            let m = self.runner.controller.body(body)?;
            let there = sim::index::place_of(m).0 == node;
            let began = if there {
                place_gap(m.pose.position, to)
            } else {
                i128::MAX
            };
            self.walk_own(body, node, to, id, activity).ok()?;
            Some((id, began))
        });
        match started {
            Some((id, began)) => {
                self.place_moves.insert(key, (id, to, by.is_some(), began));
                walked.push(key);
            }
            None => {
                self.places_off.insert(key, to);
            }
        }
    }

    /// #5759: seated `body`, whose Soul's client is away too long (`crate::away`), stands up as the wind-down stands a
    /// body ([`Do::Stand`]): the world's rise, by the path every rise takes ([`Bodies::start`]), so its seat is freed
    /// through the slots. It is no move of the wind-down's, so the rule never holds it. Returns what that start
    /// answered, for the caller to answer.
    /// #5774: a body held standing in a standing slot (a speaker at its lectern) steps off it onto the slot's own point,
    /// where the next Soul to take the slot goes: once off, it walks back ([`Bodies::step_back_now`]), away from where
    /// `world` has the slot's thing.
    pub fn stand_away(&mut self, world: &Tree, body: Id) -> Vec<(Id, R<()>)> {
        if self.slots.held_by(body).is_none() {
            return Vec::new();
        }
        let back = self.away_from(world, body);
        let Ok(id) = self.mint.mint() else {
            return Vec::new();
        };
        let started = self.start_own(vec![(
            id,
            Asked {
                body,
                actor: Actor::World,
                ask: Ask::Rise,
                fallbacks: Vec::new(),
            },
        )]);
        // A rise under way is answered when it is committed, not here: only one refused now is left out.
        if let Some(back) = back
            && !started.iter().any(|(i, r)| *i == id && r.is_err())
        {
            self.step_back.insert(body, back);
            // #8853: its rise ends on the slot's own point (a rise already started here reads this; one committed later
            // is told so where it starts).
            self.slots.rise_stays(body, true);
        }
        started
    }

    /// What `body`, held standing in a standing slot, steps back from once off it (#5774): the slot's floor, the
    /// slot's thing where it stands on that floor (else the slot's point), and the way the slot faces, for a body that
    /// steps off onto that very point. `None` for a seat or a bed. #8812: the thing's place is `world`'s, in which every
    /// move is written; the walking map does not hear of each, while the slot's own point is filed again as it moves.
    fn away_from(&self, world: &Tree, body: Id) -> Option<StepBack> {
        let standing = self
            .slots
            .seated()
            .iter()
            .any(|&(b, _, s)| b == body && s == Stance::Stand);
        if !standing {
            return None;
        }
        let at = self.slots.held_place(body)?;
        let centre = world
            .handle(at.thing)
            .and_then(|h| world.node(h))
            .filter(|n| n.parent() == Some(at.floor))
            .and_then(|n| n.place())
            .map_or(at.point, |p| p.position);
        let f = at.front().ok()?;
        Some(StepBack {
            floor: at.floor,
            centre,
            facing: [f.x, f.z],
        })
    }

    /// Where `body`, off its standing slot at `here` on its floor, walks back to (#5774): [`STEP_BACK`] on, away from
    /// the slot's thing (where it stands minus where the thing is; against the slot's facing when that is nil), else
    /// to the left or the right of that, the first a body may stand on. `None` with none of the three.
    fn back_to(&self, body: Id, here: Vec3, s: &StepBack) -> Option<Vec3> {
        let floor = self.town.surfaces.get(&s.floor)?;
        let frame = Frame {
            node: s.floor,
            slot: None,
        };
        let (dx, dz) = (
            i128::from(here.x - s.centre.x),
            i128::from(here.z - s.centre.z),
        );
        let len = (dx * dx + dz * dz).isqrt();
        let [ux, uz] = if len == 0 {
            [-s.facing[0], -s.facing[1]]
        } else {
            [
                i64::try_from(dx * 1_000_000 / len).ok()?,
                i64::try_from(dz * 1_000_000 / len).ok()?,
            ]
        };
        [[ux, uz], [uz, -ux], [-uz, ux]]
            .into_iter()
            .map(|[x, z]| {
                Vec3::new(
                    here.x + x * STEP_BACK / 1_000_000,
                    0,
                    here.z + z * STEP_BACK / 1_000_000,
                )
            })
            .find(|&p| floor.place(body, frame, p, Quat::IDENTITY).is_ok())
    }

    /// #5774: each body [`Bodies::stand_away`] lifted out of a standing slot, off it now and its rise ended, walks back
    /// by the walk every walk intent takes (its planner's way, no crossing), the world's, with nothing else committed
    /// with it. One still held (its rise refused or not yet off) waits; one whose walk cannot start stays where it is.
    pub(super) fn step_back_now(&mut self) {
        // Moving: its rise under way or waiting, or the world carrying it down off the slot (#5669).
        let moving = |b: &Id| {
            self.live.contains_key(b)
                || self.waiting.iter().any(|w| w.body == *b)
                || self.runner.controller.carried(*b)
        };
        let off: Vec<(Id, StepBack)> = self
            .step_back
            .iter()
            .filter(|(b, _)| self.slots.held_by(**b).is_none() && !moving(b))
            .map(|(b, s)| (*b, *s))
            .collect();
        for (body, s) in off {
            self.step_back.remove(&body);
            let Some(here) = self
                .runner
                .controller
                .body(body)
                .filter(|m| m.pose.frame.node == s.floor && m.pose.frame.slot.is_none())
                .map(|m| m.pose.position)
            else {
                continue;
            };
            let Some(to) = self.back_to(body, here, &s) else {
                continue;
            };
            let Ok(id) = self.mint.mint() else { continue };
            let goal = self.goal(None, body, s.floor, Some(to));
            self.replace(body);
            let walk = Box::new(Route::sent(self.pace((id, body), None), self.runner.tick));
            if goal
                .and_then(|g| self.runner.send(body, walk, g, id))
                .is_ok()
            {
                self.live.insert(body, (id, Live::Walk));
            }
        }
        // A body whose rise ended with it still held (refused) is no longer lifted: nothing is left in hand.
        let moving = |b: &Id| {
            self.live.contains_key(b)
                || self.waiting.iter().any(|w| w.body == *b)
                || self.runner.controller.carried(*b)
        };
        let stuck: Vec<Id> = self
            .step_back
            .keys()
            .filter(|b| self.slots.held_by(**b).is_some() && !moving(b))
            .copied()
            .collect();
        for body in stuck {
            self.step_back.remove(&body);
        }
    }

    /// One move of the rule's, by the path every move intent takes ([`Bodies::start`]), under a fresh id.
    fn wind_move(&mut self, body: Id, ask: Ask) {
        let Ok(id) = self.mint.mint() else { return };
        let started = self.start_own(vec![(
            id,
            Asked {
                body,
                actor: Actor::World,
                ask,
                fallbacks: Vec::new(),
            },
        )]);
        if started.iter().all(|(_, r)| r.is_ok()) {
            self.wind_moves.insert(body, id);
        }
    }

    /// Whoever sleeps on a floor before the only way of somebody's walk goes out of it in their sleep (#11528): they rise,
    /// walk to the nearest place from which they shut no way ([`sim::unstick::lying::off_the_ways`]) and lie down again, as the
    /// wind-down's own moves, asleep since when they were and with what they hold. Once for each such walk, and once for all
    /// who wait meanwhile. Never one awake, in a place of a thing, held by an act or an order of theirs, or who takes part in
    /// anything or holds anybody; with one of those in the way, or no such place, the walk ends and says who is there. The
    /// step is written on whoever makes way, as any other's: for whom, from where to where, and (7) before which way they slept.
    pub(super) fn sleepers_aside(&mut self, at: Micros) {
        let ground = WindGround { b: &*self };
        let there: Vec<Id> = (self.asides.keys().copied())
            .filter(|&b| !ground.walking(b))
            .collect();
        for body in there {
            self.wind_moves.remove(&body);
            self.lie_ground(body);
            let spot = WindGround { b: &*self }.at(body);
            if let Some(spot) = spot {
                self.wind.moved(body, spot);
            }
            self.aside_over(body);
        }
        for (walker, order, way, lie) in self.unstuck.ladder.lie_before() {
            let Some(going) = self.who_goes(walker, &lie) else {
                self.unstuck.ladder.stay(walker);
                continue;
            };
            let mut gone = BTreeSet::new();
            for (body, to) in going {
                gone.insert(body);
                if self.asides.contains_key(&body) {
                    continue;
                }
                let Some((node, from)) = self.pose(body) else {
                    continue;
                };
                self.wake_ground(body);
                self.walk_aside(body, node, to);
                let rung = sim::unstick::Rung::StepAside {
                    body,
                    node,
                    from,
                    to,
                };
                let who = walker;
                let mut e = crate::unstick::entry(&sim::unstick::Record {
                    at,
                    who,
                    order,
                    rung,
                });
                for event in e.events.iter_mut().flatten() {
                    event.fields.insert(7, way.to_value());
                }
                self.wind_log.push(e);
            }
            self.unstuck.ladder.goes(walker, gone, at);
        }
    }

    /// Whom of those who `lie` before `walker`'s way, the nearest first, the world walks out of it so that it is free, and
    /// where to; `None` when it stays shut by one who is not to be moved, or for want of a place.
    fn who_goes(&self, walker: Id, lie: &[Id]) -> Option<Vec<(Id, Vec3)>> {
        let ground = WindGround { b: self };
        let sleeps = |b: Id| {
            self.wind.state(b).is_some_and(|s| s.slept)
                && !ground.held(b)
                && !self.runner.takes_part(b)
        };
        let mut kept: Vec<Vec3> = self.asides.values().copied().collect();
        let (mut going, mut gone) = (Vec::new(), BTreeSet::new());
        for &body in lie.iter().filter(|&&b| sleeps(b)) {
            let to = match self.asides.get(&body) {
                Some(&to) => to,
                None => {
                    let Some((_, to)) = self.off_the_ways(body, &kept) else {
                        continue;
                    };
                    kept.push(to);
                    to
                }
            };
            going.push((body, to));
            gone.insert(body);
            if !(self.unstuck.ladder).shut_without(&self.runner, &self.town, walker, &gone) {
                return Some(going);
            }
        }
        None
    }

    /// The nearest place on its floor where `body` may lie and shuts no way, nor lies on ground others build on (#11441).
    fn off_the_ways(&self, body: Id, kept: &[Vec3]) -> Option<(Id, Vec3)> {
        let built_on = |node: Id, p: Vec3| self.slots.worked_at((node, [p.x, p.z]), KEPT_OFF);
        sim::unstick::lying::off_the_ways(&self.runner, &self.town, body, kept, built_on)
    }

    /// The rule lays `body` down: where it stands, or, before a way (#11528), a few steps off where it shuts none.
    fn lay(&mut self, body: Id) {
        let stands = !self.sleeping.contains_key(&body) && self.slots.held_by(body).is_none();
        if stands && sim::unstick::lying::before_a_way(&self.runner, &self.town, body) {
            let kept: Vec<Vec3> = self.asides.values().copied().collect();
            if let Some((node, to)) = self.off_the_ways(body, &kept) {
                self.walk_aside(body, node, to);
                return;
            }
        }
        self.lie_ground(body);
    }

    /// `body`, asleep, walks to `to` on its floor `node`, and lies down there ([`Bodies::sleepers_aside`]).
    fn walk_aside(&mut self, body: Id, node: Id, to: Vec3) {
        let y = if node == self.town.ground { 0 } else { to.y };
        let walk = Ask::Walk {
            node,
            point: Some(Vec3::new(to.x, y, to.z)),
            gait: None,
        };
        // One whose walk does not start lies down where it is, next tick.
        self.wind_move(body, walk);
        self.asides.insert(body, to);
    }

    /// `body` is not walked out of a way any more.
    pub(super) fn aside_over(&mut self, body: Id) {
        if self.asides.remove(&body).is_some() {
            self.unstuck.ladder.gone(body);
        }
    }

    /// #11082: `body` walks to `to` on `node` for others' work, as on an order of its own, by the path every walk
    /// takes: planned from where it stands, its turn taken at a ladder. Whatever its own agent does but speak ends it
    /// ([`Bodies::ends_lead`]). Whether it starts: never for one who holds something, as for every step aside, but for a
    /// posture on the ground, which any walk ends.
    pub fn lead_off(&mut self, body: Id, (node, to): (Id, Vec3)) -> bool {
        if !sim::unstick::walks_off(&self.runner, body) {
            return false;
        }
        self.walks_to(body, (node, to))
    }

    /// [`Bodies::lead_off`], whatever `body` holds.
    fn walks_to(&mut self, body: Id, (node, to): (Id, Vec3)) -> bool {
        // On a floor of a thing the place is as high as that floor lies in it; the open ground's is its map's.
        let high = if node == self.town.ground { 0 } else { to.y };
        let ask = Ask::Walk {
            node,
            point: Some(Vec3::new(to.x, high, to.z)),
            gait: None,
        };
        let Some(id) = self.starts_own(body, ask) else {
            return false;
        };
        self.led_off.insert(body, id);
        true
    }

    /// The world starts `ask` for `body`, as [`Bodies::start_own`] does: its id, where it starts.
    fn starts_own(&mut self, body: Id, ask: Ask) -> Option<Id> {
        let id = self.mint.mint().ok()?;
        let asked = Asked {
            body,
            actor: Actor::World,
            ask,
            fallbacks: Vec::new(),
        };
        let started = self.start_own(vec![(id, asked)]);
        started.iter().all(|(_, r)| r.is_ok()).then_some(id)
    }

    /// `body` stands on something that is about to be moved, which lies on `ground` as `x` has it: the world carries it
    /// from there to the nearest place on that ground where it may stand, whatever it does. Whether it goes.
    pub fn carries_off(&mut self, body: Id, ground: Id, x: &sim::ground::scene::Xform) -> bool {
        use sim::unstick::Unstick;
        let c = &self.runner.controller;
        let Some(m) = c.body(body) else {
            return false;
        };
        let Ok(at) = x.point(m.pose.position) else {
            return false;
        };
        let taken = self.others_on(body, ground);
        let to = (self.town.out_to(body, ground, at, &taken))
            .or_else(|| self.town.nearest_for(body, ground, at));
        let Some((to, line)) = to.and_then(|to| Some((to, x.back(to).ok()?))) else {
            return false;
        };
        let track = sim::controller::Track {
            link: None,
            line: vec![line],
            speed: WALK,
            to: ground,
            arrive: Some(to),
            hold: false,
        };
        self.runner.end_order(body);
        self.runner.controller.carry_on(body, track).is_ok()
    }

    /// Where the others stand on `node`, or come to, each with the room that `body` keeps from them.
    fn others_on(&self, body: Id, node: Id) -> Vec<(Vec3, i64)> {
        let c = &self.runner.controller;
        let size = self.town.size_of(body);
        (c.bodies().filter(|o| o.id != body))
            .filter_map(|o| {
                let stands = (o.pose.frame.node, o.pose.position);
                let (on, p) = c.lands_at(o.id).unwrap_or(stands);
                let apart = size.apart_mm(self.town.size_of(o.id)) * 1000;
                (on == node).then_some((p, apart))
            })
            .collect()
    }

    /// The nearest place to `at`, a point of `node`, that `open` keeps for `body`, clear of the others there and of
    /// `taken`: on `node`, else on the open ground. With the node it lies on.
    pub fn place_out(
        &self,
        body: Id,
        (node, at): (Id, Vec3),
        taken: &[(Id, Vec3)],
        open: &dyn Fn(Id, Vec3) -> bool,
    ) -> Option<(Id, Vec3)> {
        use sim::unstick::Unstick;
        let size = self.town.size_of(body);
        let on = |n: Id, p: Vec3| {
            let mut kept = self.others_on(body, n);
            let apart = size.apart_mm(size) * 1000;
            kept.extend(taken.iter().filter(|t| t.0 == n).map(|t| (t.1, apart)));
            let to = self
                .town
                .out_where(body, n, p, &kept, false, &|q| open(n, q))?;
            Some((n, to))
        };
        let ground = self.town.ground;
        on(node, at).or_else(|| {
            let down = (node != ground).then(|| self.town.seen_from(node, at, ground));
            on(ground, down??)
        })
    }

    /// `body` is where a part that the world is to put in would shut it in: it goes to `to` on `node` as on an order of its
    /// own ([`Bodies::lead_off`]), by the path every walk takes. Who sits or lies in a place gets up first; an act of its own
    /// ends by `leave`, which says whether there was one; of those who hold each other or one load, one walks and the others
    /// go with it. Where no walk starts it is carried there ([`Bodies::carries_out`]).
    pub fn goes_out(
        &mut self,
        body: Id,
        (node, to): (Id, Vec3),
        leave: &mut dyn FnMut(&mut Bodies, Id) -> bool,
    ) -> Out {
        if self.on_its_way(body) {
            return Out::Goes;
        }
        let r = &self.runner;
        if self.in_place(body) {
            self.wake_ground(body);
            return match self.starts_own(body, Ask::Rise) {
                Some(_) => Out::Rises,
                None => Out::Stays,
            };
        }
        let held = sim::unstick::holds(r, body) && !sim::unstick::walks_off(r, body);
        let with = |o: &Id| held && r.shares_claim(body, *o);
        let with: Vec<Id> = r.controller.ids().filter(with).collect();
        if with
            .iter()
            .any(|o| self.leads_off(*o) || r.controller.carried(*o))
        {
            return Out::Goes;
        }
        if held && leave(self, body) {
            return Out::Goes;
        }
        if self.walks_to(body, (node, to)) {
            return Out::Walks;
        }
        match self.carries_out(body, (node, to)) {
            true => Out::Carried,
            false => Out::Stays,
        }
    }

    /// Whether `body` sits or lies in a place of a thing.
    pub fn in_place(&self, body: Id) -> bool {
        self.slots.held_by(body).is_some()
    }

    /// Whether `body` walks, gets up or is carried already.
    pub fn on_its_way(&self, body: Id) -> bool {
        let r = &self.runner;
        r.controller.carried(body) || r.running(body) || self.moving(body).is_some()
    }

    /// The world carries `body` straight to `to` on `node`, over whatever lies between, whatever it does: not one in a
    /// place of a thing, nor on its way across a link. Whether it goes.
    pub fn carries_out(&mut self, body: Id, (node, to): (Id, Vec3)) -> bool {
        use sim::unstick::Unstick;
        if self.in_place(body) {
            return false;
        }
        let Some(from) = self.runner.controller.body(body).map(|m| m.pose.frame.node) else {
            return false;
        };
        let Some(line) = self.town.seen_from(node, to, from) else {
            return false;
        };
        let track = sim::controller::Track {
            link: None,
            line: vec![line],
            speed: WALK,
            to: node,
            arrive: Some(to),
            hold: false,
        };
        self.runner.end_order(body);
        self.runner.controller.carry_on(body, track).is_ok()
    }

    /// Whether `body` walks as [`Bodies::lead_off`] has it.
    pub fn leads_off(&self, body: Id) -> bool {
        let led = self.led_off.get(&body);
        led.is_some_and(|id| self.moving(body) == Some(*id))
    }

    /// Whether the last walk that [`Bodies::lead_off`] had `body` take was ended by its own agent.
    pub fn broke_lead(&self, body: Id) -> bool {
        !self.led_off.contains_key(&body)
    }

    /// `body`'s own agent does something else with it: its walk off others' work ends where it is, on a ladder at the
    /// nearer end.
    pub fn ends_lead(&mut self, body: Id) {
        let walks = self.leads_off(body);
        if let Some(id) = self.led_off.remove(&body).filter(|_| walks) {
            self.cancel(id);
            self.runner.controller.back_if_nearer(body);
        }
    }

    /// When `body`'s own agent last did anything (B16), where the world keeps that.
    pub fn last_acted(&self, body: Id) -> Option<Micros> {
        self.wind.state(body).map(|s| s.last)
    }

    /// Whether the world has `body` asleep where it is, on the ground or in a bed (B16).
    pub fn asleep(&self, body: Id) -> bool {
        self.sleeping.contains_key(&body) || self.wind.state(body).is_some_and(|s| s.slept)
    }

    /// The body lies down where it stands on the ground and is held lying, with no end.
    pub(super) fn lie_ground(&mut self, body: Id) {
        if self.sleeping.contains_key(&body) || self.slots.held_by(body).is_some() {
            return;
        }
        let c = &mut self.runner.controller;
        if let Ok(d) = c.claim(body, &asleep_shape()) {
            if c.set(body, d, Part::Stance(Stance::Lie)).is_ok() {
                self.sleeping.insert(body, d);
                // Its row carries the lying stance from this tick.
                self.logged.remove(&body);
            } else {
                let _ = c.release(body, d);
            }
        }
    }

    /// A body the rule held lying stands where it is.
    fn wake_ground(&mut self, body: Id) {
        if let Some(d) = self.sleeping.remove(&body) {
            let _ = self.runner.controller.release(body, d);
            self.logged.remove(&body);
        }
    }

    /// Its agent acted at `now` (B16 A2): a body the rule held is let go on this tick, its walk stopped where it is and
    /// its lie ended, so the act runs; the world writes that it woke.
    pub fn agent_acted(&mut self, body: Id, now: Micros) {
        // #5774: a Soul back during its away step off keeps control: the world does not walk it back.
        self.step_back.remove(&body);
        if self.wind.acted(body, now).is_none() {
            return;
        }
        self.let_go(body, now);
    }

    /// Something was done at `at` in a joint activity `body` takes part in ([`crate::taking_part`]): it counts as silent
    /// from then at the earliest. One the rule had walking about is let go, and stays for what goes on.
    pub fn took_part(&mut self, body: Id, at: Micros, now: Micros) {
        if self.wind.took_part(body, at) {
            self.let_go(body, now);
        }
    }

    /// The rule lets go of `body`, and the world writes that it is awake.
    fn let_go(&mut self, body: Id, now: Micros) {
        if let Some(id) = self.wind_moves.remove(&body) {
            self.cancel(id);
        }
        self.wake_ground(body);
        self.aside_over(body);
        if let Some(s) = self.wind.state(body) {
            let o = Order {
                body,
                phase: Phase::Woken,
                what: Vec::new(),
            };
            self.wind_log.push(wind_down::record(&o, s, now, 0));
        }
    }

    /// Restart (B16): the rule rebuilt from the records and agent acts replayed (`body_of` names a Soul's body), every
    /// body in the controller; a body asleep lies down again where it was.
    /// A body `placed` has lying on the ground (only the rule lays one there) with no record since the checkpoint is
    /// asleep.
    pub fn wind_resume<'a>(
        &mut self,
        effects: impl IntoIterator<Item = &'a Effect>,
        body_of: impl Fn(Id) -> Option<Id>,
        placed: &Placed,
        now: Micros,
        since: Micros,
        born: &BTreeMap<Id, Micros>,
    ) {
        let ids: Vec<Id> = self.runner.controller.ids().collect();
        self.wind
            .resume_since(effects, body_of, ids.iter().copied(), now, since, born);
        for (body, (pose, stance)) in placed {
            if *stance == Some(Stance::Lie)
                && matches!(pose.support, Support::Surface { .. })
                && self.wind.state(*body).is_some_and(|s| s.wander.is_none())
            {
                self.wind
                    .asleep(*body, [pose.position.x, pose.position.z], now);
            }
        }
        for body in ids {
            if self.wind.state(body).is_some_and(|s| s.slept) {
                self.lie_ground(body);
            }
        }
    }
}
