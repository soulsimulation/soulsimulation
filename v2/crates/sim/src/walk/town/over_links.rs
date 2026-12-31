//! Ways between levels: the track over a link, where it lands, and who may take it.

use super::*;

impl Town {
    /// The legs of a walk shaped by `way` (E10, #2781): the routes from where `body` stands through each of the way's
    /// points (`crate::routes::way`) and on to `goal` when one is named, joined into one walk. A point is a leg with
    /// no link that is not the last, which the walk passes without stopping. Each point is one route search, counted
    /// in the points returned.
    pub fn plan_way(
        &mut self,
        body: &Body,
        way: &replica::walk::Way,
        goal: Option<Vec3>,
    ) -> Result<(Vec<Leg>, crate::routes::way::Points), Refusal> {
        let from = body.pose.position;
        let pts = crate::routes::way::points(
            &self.tree,
            self.geometry(self.size_of(body.id))?.0,
            self.ground,
            from,
            goal,
            way,
        )?;
        let mut stops = pts.on.clone();
        stops.extend(goal.map(|g| (self.ground, g)));
        if stops.is_empty() {
            return Err(refusal("way-empty", "a walk with no point and no goal"));
        }
        let (mut legs, mut at, mut ground) = (Vec::new(), *body, Vec::new());
        let mut squares = Vec::new();
        for (node, p) in stops {
            legs.extend(self.plan(&at, node, p)?);
            // The ground the whole walk crosses (G3): each route's, in order.
            ground.extend(self.planned.remove(&body.id).unwrap_or_default());
            squares.extend(self.planned_squares.remove(&body.id).unwrap_or_default());
            at = self
                .surfaces_for(self.size_of(body.id))
                .ok_or_else(|| refusal("body-class-unprepared", "no prepared surfaces"))?
                .get(&node)
                .ok_or_else(|| refusal("no-surface", show(node)))?
                .place(body.id, Frame { node, slot: None }, p, Quat::IDENTITY)?;
            at.height_mm = body.height_mm;
            if let Support::Surface { height, .. } = body.pose.support {
                at.pose.support = Support::Surface {
                    surface: node,
                    height,
                };
                at.pose.position.y = at
                    .pose
                    .position
                    .y
                    .checked_add(height)
                    .ok_or_else(|| refusal("out-of-range", "support height"))?;
            }
        }
        self.planned.insert(body.id, ground);
        self.planned_squares.insert(body.id, squares);
        Ok((legs, pts))
    }

    /// The track across `link` for `body` from where it stands, at `speed`, and the end it goes in by. A shut door
    /// in the link is asked open and the opening written at once (`cause`, the body as the acting Soul), and there is
    /// no track yet: the body stands this tick and asks again the next (T1).
    fn track_of(
        &mut self,
        body: &Body,
        link: Id,
        cause: Cause,
        speed: i64,
        at: Micros,
    ) -> Result<(u8, Option<Way>), Refusal> {
        let size = self.size_of(body.id);
        let (map, surfaces, buildings, link_at) = self.geometry(size)?;
        let l = find_link(link_at, buildings, link)
            .ok_or_else(|| refusal("link-missing", show(link)))?;
        if let Some(why) = l.blocked {
            return Err(refusal(why, show(link)));
        }
        let here = node_of(body);
        let p = body.pose.position;
        let near = (0..2)
            .filter(|&k| l.ends[k].is_some_and(|e| e.floor == here))
            .min_by_key(|&k| l.ends[k].map_or(i128::MAX, |e| dist2(p, e.middle())))
            .ok_or_else(|| refusal("link-not-here", show(link)))?;
        let far = l.ends[1 - near];
        let to = far.map_or(here, |e| e.floor);
        let mut line = l.line.clone();
        if near == 1 {
            line.reverse();
        }
        // A ladder's rungs, taken into the frame the line is followed in with it (#5563).
        let ladder = l.kind == Kind::Ladder;
        let own = (self.kind_holds.as_ref().filter(|_| ladder)).and_then(|f| f(&self.tree, link));
        let mut holds = own.unwrap_or_else(|| l.holds.clone());
        let door = l.door;
        // The line is in the building's frame; on the open ground it is followed placed there. Between frames it
        // ends where the body stands on the far side: the far end's middle, on its piece (it may lie on the
        // piece's edge, within the grid's rounding). Every landing is one the far surface's mover holds
        // ([`Town::landing`]), or the crossing is refused before the body moves.
        let mut arrive = None;
        if here == self.ground || to == self.ground {
            let b = buildings
                .iter()
                .find(|b| b.link(link).is_some())
                .ok_or_else(|| refusal("link-missing", show(link)))?;
            let place = b.place;
            // A body on a thing's own floor (a roof terrace on a hotel), not one of the building's, follows the line in
            // that floor's frame, as a step between two things' floors does below: in the building's frame it was
            // metres off its near end, and every walk down to the ground was refused `link-not-here`.
            let own = (here != self.ground && !b.floors.contains_key(&here))
                .then(|| self.frame_of(here))
                .flatten();
            let out = |e: String| refusal("out-of-range", e);
            if let Some(e) = far {
                // Where the map stands it, else the end's middle; then on the mover's surface (#3168). On the open
                // ground the line's own end, which the link stands on that ground (#6817).
                let aim = match (to == self.ground, line.last()) {
                    (true, Some(p)) => place.point(*p).map_err(out)?,
                    _ => e.middle(),
                };
                let stand = map.spot_near(to, aim, AT_EDGE).map_or(aim, |s| {
                    Vec3::new(s.at[0] * 1000, s.at[1] * 1000, s.at[2] * 1000)
                });
                let mut stand = self
                    .landing(body, to, stand)
                    .ok_or_else(|| refusal("link-end-off-ground", show(link)))?;
                // The open ground's pieces are a plan at 0; a body there stands on its terrain (#3227).
                if to == self.ground {
                    let at = Frame {
                        node: to,
                        slot: None,
                    };
                    stand = surfaces
                        .get(&to)
                        .ok_or_else(|| refusal("no-surface", show(to)))?
                        .place(body.id, at, stand, body.pose.orientation)?
                        .pose
                        .position;
                }
                // The far end in the building's frame: the ground's point taken back into it, a thing's own floor's
                // (the roof terrace, the walk up) through that floor's frame; a building's floor is in it already.
                let last = match (to == self.ground, b.floors.contains_key(&to)) {
                    (true, _) => back(&place, stand).map_err(out)?,
                    (false, false) => match self.frame_of(to) {
                        Some(pt) => pt.point(stand).and_then(|w| back(&place, w)).map_err(out)?,
                        None => stand,
                    },
                    (false, true) => stand,
                };
                // Onto the open ground, followed to the link's own end, then onto where the ground stands the body
                // (#6817): the body keeps to the line the link publishes, and a landing off its end by the grid's
                // rounding is the crossing's last short move. Onto a floor, the line ends where the body stands.
                if to != self.ground {
                    if let Some(p) = line.last_mut() {
                        *p = last;
                    }
                } else if line.last().is_some_and(|p| *p != last) {
                    line.push(last);
                }
                arrive = Some(stand);
            }
            if here == self.ground {
                for p in line.iter_mut().chain(&mut holds) {
                    *p = place.point(*p).map_err(out)?;
                }
            } else if let Some(ph) = &own {
                for p in line.iter_mut().chain(&mut holds) {
                    *p = place.point(*p).and_then(|w| back(ph, w)).map_err(out)?;
                }
            }
        } else if let Some(b) = buildings.iter().find(|b| b.link(link).is_some())
            && let (Some(ph), Some(pt)) = (self.frame_of(here), self.frame_of(to))
            && (!b.floors.contains_key(&here) || !b.floors.contains_key(&to))
        {
            // A step from one thing's floor onto another's (#3227): the line is followed in the frame of the floor
            // the body stands on, and ends where it stands on the far floor, as on the open ground above.
            let out = |e: String| refusal("out-of-range", e);
            let to_here = |p: Vec3, from: &crate::ground::scene::Xform| {
                from.point(p).and_then(|w| back(&ph, w))
            };
            if !b.floors.contains_key(&here) {
                for p in line.iter_mut().chain(&mut holds) {
                    *p = to_here(*p, &b.place).map_err(out)?;
                }
            }
            // #11082: beside whoever stays on its middle, as near as may be to where the walker sets out.
            let [by, off] = self.past(l, near, body, Some(p)).unwrap_or([Vec3::ZERO; 2]);
            for q in &mut line {
                *q = Vec3::new(q.x + by.x, q.y, q.z + by.z);
            }
            if let Some(e) = far {
                let m = e.middle();
                let aim = Vec3::new(m.x + off.x, m.y, m.z + off.z);
                let stand = map.spot_near(to, aim, AT_EDGE).map_or(aim, |s| {
                    Vec3::new(s.at[0] * 1000, s.at[1] * 1000, s.at[2] * 1000)
                });
                let stand = self
                    .landing(body, to, stand)
                    .ok_or_else(|| refusal("link-end-off-ground", show(link)))?;
                if let Some(p) = line.last_mut() {
                    *p = to_here(stand, &pt).map_err(out)?;
                }
                arrive = Some(stand);
            }
        } else if let Some(last) = line.last_mut() {
            *last = self
                .landing(body, to, *last)
                .ok_or_else(|| refusal("link-end-off-ground", show(link)))?;
        }
        // The same admitted support offset follows the original mover-owned crossing line.
        let height = match body.pose.support {
            Support::Surface { height, .. } => height,
            Support::Slot | Support::Volume { .. } | Support::Track | Support::None => 0,
        };
        for point in &mut line {
            point.y = point
                .y
                .checked_add(height)
                .ok_or_else(|| refusal("out-of-range", "support height"))?;
        }
        // The carry starts at the near end: a body asking from further off would be carried there in a straight
        // line, through whatever stands between (#3168).
        if line
            .first()
            .is_some_and(|s| flat2(*s, p) > i128::from(REACH) * i128::from(REACH))
        {
            return Err(refusal(
                "link-not-here",
                format!("{} from {} µm", show(link), flat2(line[0], p).isqrt()),
            ));
        }
        if let Some(door) = door {
            if self.tree.handle(door).is_none() {
                return Err(refusal("node-missing", show(door)));
            }
            // #11442: whoever a lock keeps out stands, and is planned again from there; one that comes back to it all
            // the same is told.
            if self.locks.0.contains_key(&door) && !self.may_pass(body, door) {
                let old = self.turned_away.get(&body.id).copied();
                let since = old.filter(|(d, _, last)| *d == door && at - last < TURNED_AWAY);
                if since.is_none() {
                    self.turned_back.insert(body.id);
                }
                let since = since.map_or(at, |(_, since, _)| since);
                self.turned_away
                    .retain(|_, (_, _, last)| at - *last < 20 * TURNED_AWAY);
                self.turned_away.insert(body.id, (door, since, at));
                if at - since >= TURNED_AWAY {
                    return Err(refusal(DOOR_LOCKED, self.locks.words(door)));
                }
                return Ok((near as u8, None));
            }
            // #11383: in a served world it stands at the end until the leaf is drawn open.
            let ready = self.doors.lets(door, body.id, at);
            if door_shut(&self.tree, door) {
                self.doors.ask(door, link, cause, Actor::Soul(body.id));
                self.doors.flush(&mut self.tree, at)?;
                return Ok((near as u8, None));
            }
            if !ready {
                return Ok((near as u8, None));
            }
        }
        let hold = self.read_link(link).is_none();
        // A ladder shorter than the first rung still has its foot and landing.
        let climb = ladder.then(|| Climb {
            line: line.clone(),
            holds,
        });
        let track = Track {
            link: Some(link),
            line,
            speed,
            to,
            arrive,
            hold,
        };
        Ok((near as u8, Some((track, climb))))
    }

    /// Whether the locks let `body` through `door` from where it stands (#11442): it may undo the lock, or it goes out.
    /// Any other door lets everybody through.
    pub fn may_pass(&self, body: &Body, door: Id) -> bool {
        if !self.locks.0.contains_key(&door) {
            return true;
        }
        let Ok((map, _, buildings, _)) = self.geometry(self.size_of(body.id)) else {
            return true;
        };
        let (here, p) = (node_of(body), body.pose.position);
        let links = buildings.iter().flat_map(|b| &b.links);
        let ends = links.filter(|l| l.door == Some(door)).flat_map(|l| {
            let ends = l.ends.iter().enumerate();
            ends.filter_map(|(k, e)| Some((k, e.filter(|e| e.floor == here)?.middle())))
        });
        let near = ends.min_by_key(|(k, m)| (dist2(p, *m), *k));
        near.is_none_or(|(k, _)| map.lets((body.id, &self.locks), door, k))
    }

    /// What `body` is told of the locked door it last came to and wasn't let through.
    pub fn turned_away(&self, body: Id) -> Option<String> {
        let (door, ..) = self.turned_away.get(&body)?;
        self.locks
            .0
            .contains_key(door)
            .then(|| self.locks.words(*door))
    }

    /// The ladder `body` crosses, if the crossing the controller last began for it is one (#5563).
    pub fn climb_of(&self, body: Id) -> Option<&Climb> {
        self.crossings.get(&body)?.climb.as_ref()
    }

    /// A link taken in turns as the walk skill reads it (T9b A3): [`F_TURNS`], and [`F_GRANTED`] the walker its
    /// owner lets in now. Any other link, or none, reads as free (`None`).
    pub fn read_link(&self, link: Id) -> Option<Seen> {
        link_seen(
            self.turns.as_ref(),
            &self.link_at,
            &self.buildings,
            &self.tree,
            link,
        )
    }

    /// Where a crossing stands a body on `node` for the point `at` (µm, its frame): `at` when the mover's surface
    /// holds it, else the surface's nearest legal point within [`LAND`] (N5's map and N6's mover cut the ground
    /// apart, so a link's end on a map piece's edge can lie just off the mover's), else none (#3168).
    pub(super) fn landing(&self, body: &Body, node: Id, at: Vec3) -> Option<Vec3> {
        let size = self.size_of(body.id);
        let s = self.surfaces_for(size)?.get(&node)?;
        if s.land(body, at).is_ok() {
            return Some(at);
        }
        let most = LAND.min(size.radius_mm() * 1000);
        let (_, q) = s.nearest_within(at, most, &|_| true)?;
        (flat2(q, at) <= i128::from(most).pow(2) && s.land(body, q).is_ok()).then_some(q)
    }
}

pub(super) fn link_seen(
    turns: Option<&Turns>,
    link_at: &BTreeMap<Id, (usize, usize)>,
    buildings: &[Building],
    tree: &Tree,
    link: Id,
) -> Option<Seen> {
    let l = find_link(link_at, buildings, link)?;
    if !narrow(l) && !turns.is_some_and(|t| t.wide_in_turns.contains(&link)) {
        return None;
    }
    let state = turns?.state(l);
    let kind = match tree.link(link) {
        Some(t) => t.0.clone(),
        // A step between two floors is no link of the tree: its turns are read once it has stood still (#10258).
        None if state.is_some_and(|s| s.stood) => Name::new(l.kind.move_name())?,
        None => return None,
    };
    let turns = if l.kind == Kind::Step { STEP_TURNS } else { 1 };
    let mut fields = BTreeMap::from([(F_TURNS, Value::Uint(turns))]);
    if let Some(who) = state.and_then(|s| s.granted) {
        fields.insert(F_GRANTED, who.to_value());
    }
    Some(Seen {
        id: link,
        kind,
        parent: None,
        position: Vec3::ZERO,
        fields,
    })
}

/// An end of a way between two floors, in the frame of the floor it is on ([`Town::ends_near`]).
pub(crate) struct WayEnd {
    pub(super) a: Vec3,
    pub(super) b: Vec3,
    /// Square to it, thousandths.
    pub(super) square: [i64; 2],
    pub(super) inner: Option<Vec3>,
}

impl WayEnd {
    /// How far `p` is from it, µm, and from the ground `ahead` µm before it, on either side the way may leave it by.
    pub(crate) fn far_from(&self, p: Vec3, ahead: i64) -> i64 {
        let mid = |a: i64, b: i64| a + (b - a) / 2;
        let m = Vec3::new(mid(self.a.x, self.b.x), p.y, mid(self.a.z, self.b.z));
        let [sx, sz] = self.square;
        let out = |side: i64| {
            Vec3::new(
                m.x + side * sx * ahead / 1_000,
                p.y,
                m.z + side * sz * ahead / 1_000,
            )
        };
        let end = to_segment(p, self.a, self.b);
        let sides = [1, -1].into_iter().filter(|&side| {
            // Not the side the way itself is on.
            (self.inner).is_none_or(|o| {
                i128::from(o.x - m.x) * i128::from(side * sx)
                    + i128::from(o.z - m.z) * i128::from(side * sz)
                    <= 0
            })
        });
        sides
            .map(|side| to_segment(p, m, out(side)))
            .fold(end, i64::min)
    }
}

impl Town {
    /// Where a crossing of `link` to its end `k` stands a body of `size` there, as [`Town::track_of`] lands it, and the
    /// other spots along that end, the nearest first, that a crossing may take instead ([`crate::host::landing_offs`]).
    fn lands_at(&self, size: Size, link: Id, k: usize) -> Option<(Vec3, Vec<Vec3>)> {
        let (map, surfaces, buildings, _) = self.geometry(size).ok()?;
        let (b, l) = (buildings.iter()).find_map(|b| Some((b, b.link(link)?)))?;
        let e = l.ends[k]?;
        let own = [l.line.first(), l.line.last()][k];
        let aim = match own {
            Some(p) if e.floor == self.ground => b.place.point(*p).ok()?,
            _ => e.middle(),
        };
        let aim = (map.spot_near(e.floor, aim, AT_EDGE)).map_or(aim, |s| {
            Vec3::new(s.at[0] * 1000, s.at[1] * 1000, s.at[2] * 1000)
        });
        let surface = surfaces.get(&e.floor)?;
        let most = LAND.min(size.radius_mm() * 1000);
        let (_, at) = surface.nearest_within(aim, most, &|_| true)?;
        let half = |e: &crate::links::End| flat2(e.a, e.b).isqrt() as i64 / 2;
        let span = (l.ends.iter()).map(|e| e.as_ref().map_or(0, half)).min()?;
        let long = (2 * half(&e)).max(1);
        let along = |off: i64| {
            let part = |a: i64, b: i64| (b - a) * off / long;
            Vec3::new(at.x + part(e.a.x, e.b.x), at.y, at.z + part(e.a.z, e.b.z))
        };
        let others = (crate::host::landing_offs(span).flat_map(|off| [off, -off]))
            .map(along)
            .filter(|&q| {
                let on = surface.nearest_within(q, 0, &|_| true);
                on.is_some_and(|(_, p)| (p.x, p.z) == (q.x, q.z))
            })
            .collect();
        Some((at, others))
    }

    /// Every end on `node` of a way between two floors, within `reach` (µm) of `at`.
    pub(crate) fn ends_near(&self, node: Id, at: Vec3, reach: i64) -> Vec<WayEnd> {
        let links = self.buildings.iter().flat_map(|b| &b.links);
        let ends = links.flat_map(|l| [(l.ends[0], l.ends[1]), (l.ends[1], l.ends[0])]);
        ends.filter_map(|(e, other)| {
            let e = e.filter(|e| e.floor == node && flat2(e.middle(), at) <= sq(reach))?;
            // Square to the end, away from the way: the side the other end isn't on, where that is in one frame.
            let (dx, dz) = (e.b.x - e.a.x, e.b.z - e.a.z);
            let long = i64::try_from((sq(dx) + sq(dz)).isqrt()).ok()?.max(1);
            Some(WayEnd {
                a: e.a,
                b: e.b,
                square: [-dz * 1_000 / long, dx * 1_000 / long],
                inner: other.filter(|o| o.floor == node).map(|o| o.middle()),
            })
        })
        .collect()
    }

    /// The far end of `link` for a body on `node` at `at`: which it is, its floor and its middle.
    pub(crate) fn far_side(&self, link: Id, node: Id, at: Vec3) -> Option<(usize, Id, Vec3)> {
        let l = self.buildings.iter().find_map(|b| b.link(link))?;
        let near = (0..2)
            .filter(|&k| l.ends[k].is_some_and(|e| e.floor == node))
            .min_by_key(|&k| l.ends[k].map_or(i128::MAX, |e| dist2(at, e.middle())))?;
        l.ends[1 - near].map(|e| (1 - near, e.floor, e.middle()))
    }

    /// Who of `lying` (bodies, each where it lies on the floor of end `k` of `link`) keeps `who` from landing there
    /// (#11528), with how far from its landing each lies: those within [`LANDING_ROOM`] of it, as whoever stands there
    /// does, when no other spot along the end is clear of them all. None where it lands.
    pub(crate) fn lies_before(
        &self,
        who: Id,
        link: Id,
        k: usize,
        lying: &[(Id, Vec3)],
    ) -> Vec<(Id, i64)> {
        let size = self.size_of(who);
        let Some((at, others)) = self.lands_at(size, link, k) else {
            return Vec::new();
        };
        let far = |p: Vec3, q: Vec3| flat2(p, q).isqrt() as i64;
        let radii = |o: Id| (size.radius_mm() + self.size_of(o).radius_mm()) * 1000 + LANDS_APART;
        let by: Vec<_> = (lying.iter().map(|&(o, p)| (o, far(p, at))))
            .filter(|&(_, d)| d < LANDING_ROOM + LANDS_APART)
            .collect();
        let clear = |q: &Vec3| lying.iter().all(|&(o, p)| far(p, *q) >= radii(o));
        match others.iter().any(clear) {
            true => Vec::new(),
            false => by,
        }
    }
}

impl Links for Town {
    fn track(
        &mut self,
        body: &Body,
        link: Id,
        speed: i64,
        at: Micros,
    ) -> Result<Option<Track>, Refusal> {
        self.water.lands.remove(&body.id);
        if let Some(t) = self.shore_track(body, link, speed) {
            return t.map(Some);
        }
        // The world opens a shut door for the walker: its own rule, the walker as the acting Soul.
        let (from, track) = self.track_of(body, link, Cause::World, speed, at)?;
        Ok(track.map(|(track, climb)| {
            let start = body.pose.position;
            self.crossings
                .insert(body.id, Crossing { from, start, climb });
            track
        }))
    }

    /// A step that has stood still is none (#10258): its turns are its walkers' alone, and a crossing of it lands as one
    /// of any other step does.
    fn in_turns(&self, link: Id) -> bool {
        self.tree.link(link).is_some() && self.read_link(link).is_some()
    }

    fn end_room(&self, body: Id, link: Id) -> Option<i64> {
        // Its own class's ends, cut for its radius (#11528: a body of another size was offered no other spot at all).
        let (_, _, buildings, link_at) = self.geometry(self.size_of(body)).ok()?;
        let l = find_link(link_at, buildings, link)?;
        let half = |e: &crate::links::End| flat2(e.a, e.b).isqrt() as i64 / 2;
        l.ends.iter().map(|e| e.as_ref().map_or(0, half)).min()
    }

    fn end_on(&self, link: Id, node: Id) -> Option<(Vec3, Vec3)> {
        let l = find_link(&self.link_at, &self.buildings, link)?;
        l.ends
            .iter()
            .flatten()
            .find(|e| e.floor == node)
            .map(|e| (e.a, e.b))
    }

    /// The open ground is the world's frame; a floor's is its building's (`frame_of`), as a crossing's line is followed
    /// (`Town::track`).
    fn line_point(&self, here: Id, to: Id, at: Vec3) -> Option<Vec3> {
        let world = if to == self.ground {
            at
        } else {
            self.frame_of(to)?.point(at).ok()?
        };
        if here == self.ground {
            Some(world)
        } else {
            crate::links::back(&self.frame_of(here)?, world).ok()
        }
    }

    fn stands(&self, body: &Body, node: Id, at: Vec3) -> bool {
        let q = self.landing(body, node, at);
        q.is_some_and(|q| (q.x, q.z) == (at.x, at.z))
    }

    fn lands_on(&mut self, body: Id) -> Option<crate::gaits::Ground> {
        self.water.lands.remove(&body)
    }
}

impl Town {
    /// The track across shore `link` for `body` (#3225, [`super::super::water`]): from where it stands at the near end, the
    /// middle of the edge the two grounds share, to the nearest point of the far piece, at the slower of `speed` and
    /// the wetter ground's gait; then it stands on the far ground's surface, which [`Links::lands_on`] names. Refused
    /// by name into water the body may not use, and from further than [`REACH`] off the near end. `None` for any
    /// other link.
    fn shore_track(&mut self, body: &Body, link: Id, speed: i64) -> Option<Result<Track, Refusal>> {
        // A link of a building (a doorway, a stair, a step) is no shore: no search of the map's links for it.
        if self.size_of(body.id) != Size::Standard || self.link_at.contains_key(&link) {
            return None;
        }
        let shore = match self.water.shore(&self.map, body.id, link)? {
            Ok(s) => s,
            Err(r) => return Some(Err(r)),
        };
        let p = body.pose.position;
        if flat2(shore.middle, p) > i128::from(REACH) * i128::from(REACH) {
            return Some(Err(refusal(
                "link-not-here",
                format!("{} from {} µm", show(link), flat2(shore.middle, p).isqrt()),
            )));
        }
        let ground = self.ground;
        let dry = self.surfaces.get(&ground)?;
        let Some(land) = self.water.landing(&self.map, dry, &shore) else {
            return Some(Err(refusal("link-end-off-ground", show(link))));
        };
        let on = match shore.ground {
            crate::gaits::Ground::Dry => Some(dry),
            g => self.water.surfaces(g).and_then(|s| s.get(&ground)),
        };
        let stand = match on.map(|s| s.land(body, land)) {
            Some(Ok(b)) => b.pose.position,
            Some(Err(r)) => return Some(Err(r)),
            None => return Some(Err(refusal("no-surface", show(ground)))),
        };
        // A carry shorter than a tick's walk would end in the tick it starts, unseen by the walk, which would ask to
        // cross again and be carried back: a landing that near is refused, and the walk ends by name where it stands.
        if flat2(stand, p) < i128::from(super::super::water::IN / 2).pow(2) {
            return Some(Err(refusal("link-end-off-ground", show(link))));
        }
        if shore.ground != crate::gaits::Ground::Dry {
            self.water.lands.insert(body.id, shore.ground);
        }
        Some(Ok(Track {
            link: Some(link),
            line: vec![stand],
            speed: speed.min(shore.gait),
            to: ground,
            arrive: Some(stand),
            hold: true,
        }))
    }
}
