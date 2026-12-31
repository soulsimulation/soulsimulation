//! A part put into its place, from the ask to its first step.

use super::*;

impl Assembly {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn put_in(
        &mut self,
        tree: &mut Tree,
        acts: &Activities,
        mint: &Minter,
        now: Micros,
        by: (Id, Id),
        activity: Id,
        (to, slot, point): (Id, Option<u64>, Option<Vec3>),
        joins: Option<Vec<Id>>,
        reach: i64,
        from: (Vec3, Quat),
        ground: Id,
        apart: i64,
        carriers: &[Carrier],
        places: &[(Id, Vec3)],
        walkable: &dyn Fn(Id, Vec3, Vec3) -> bool,
        feed: Option<&Feed<Tree>>,
        around: &Around,
        world: Option<&search::World<'_>>,
    ) -> R<(Vec<Effect>, Vec<Walk>)> {
        self.approaches.remove(&activity);
        self.searched = None;
        let part = *self
            .held
            .get(&activity)
            .ok_or_else(|| refusal("part.not-held", show(activity)))?;
        if self.busy(activity) {
            return Err(refusal("part.setting-in", show(activity)));
        }
        let s = &self.seating.structure;
        let (pk, tk) = (kind_of(tree, part)?, kind_of(tree, to)?);
        let (th, gh) = match (tree.handle(to), tree.handle(ground)) {
            (Some(t), Some(g)) => (t, g),
            _ => return Err(refusal("part-nowhere", show(to))),
        };
        let bay = slot.is_some() && s.is_bay(tk.as_str());
        let (place, at) = match (slot, point) {
            (Some(k), _) => {
                let at = slot_points(tree, th, gh)
                    .map_err(|e| refusal("part-pose", e))?
                    .into_iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, p)| p)
                    .ok_or_else(|| {
                        refusal("slot.unknown", format!("{} has no slot {k}", show(to)))
                    })?;
                (Vec3::ZERO, at)
            }
            (None, Some(p)) => {
                let x = xform_to(tree, th, gh).map_err(|e| refusal("part-pose", e))?;
                (p, x.point(p).map_err(|e| refusal("part-pose", e))?)
            }
            (None, None) => return Err(refusal("part-needs-a-place", "parameter 2 or 3")),
        };
        let (dx, dz) = (i128::from(at.x - from.0.x), i128::from(at.z - from.0.z));
        // Beyond a put's reach only a feed takes it (below).
        let far_off = (dx * dx + dz * dz > i128::from(PUT_REACH).pow(2)).then(|| {
            refusal(
                "part.out-of-reach",
                format!(
                    "{} mm from where it would go",
                    (dx * dx + dz * dz).isqrt() / 1000
                ),
            )
        });
        // #5067: where the set-in's track ends, the crew's node posed so the part, in its slot as it is held, is
        // exactly where it is seated (at `at`, turned as `to` is): it is never moved or turned at the commit.
        let pose = |e| refusal("part-pose", format!("{e:?}"));
        let held = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .and_then(|n| n.place())
            .ok_or_else(|| refusal("part.not-held", show(part)))?;
        let x = xform_to(tree, th, gh).map_err(|e| refusal("part-pose", e))?;
        // A part the same turned a half turn about its upright is seated turned the nearer way to how it is held now
        // (#5067: `symmetry` `front_back`).
        let seat_turn = self.seating_turn(
            pk.as_str(),
            tk.as_str(),
            slot,
            from.1.then(held.orientation).map_err(pose)?,
            x.rot,
        )?;
        let end = {
            let q = x
                .rot
                .then(seat_turn)
                .map_err(pose)?
                .then(conj(held.orientation)?)
                .map_err(pose)?;
            let o = q.rotate(held.position).map_err(pose)?;
            (Vec3::new(at.x - o.x, at.y - o.y, at.z - o.z), q)
        };
        // #5067: every carrier is within reach of its hold where the set-in starts, and to its end stands within reach
        // or walks beside the part. One who can do neither is refused by name, never named as holding.
        // R107: its ends are its holders first, at the ends their holds have (`engine::by_holders`, #9096).
        let crew =
            crate::engine::by_holders(tree, activity, acts.members(activity).unwrap_or_default());
        let ends = match crew.as_slice() {
            [f, b, ..] => [f.body, b.body],
            _ => return Err(refusal("crew.size", show(activity))),
        };
        // Joins named by the put are its own (`--joins`): never filtered. Else the default ([`default_joins`]).
        let joins = match (joins, slot) {
            (Some(j), _) => j,
            (None, Some(k)) if bay => default_joins(tree, s, th, k, &|_| true),
            (None, _) => Vec::new(),
        };
        // #5528: a carrier's place on the crew's ground with the crew's node at `node` (`places`, as a crew walk keeps
        // it), on the plan at its feet's height.
        let spot = |c: &Carrier, (p, q): (Vec3, Quat)| -> R<Option<Vec3>> {
            let Some((_, o)) = places.iter().find(|(b, _)| *b == c.body) else {
                return Ok(None);
            };
            let o = q.rotate(*o).map_err(pose)?;
            Ok(Some(Vec3::new(p.x + o.x, c.feet.y, p.z + o.z)))
        };
        let moved = |c: &Carrier, feet: Vec3| Carrier { feet, ..*c };
        // #7579: a carrier whose place where the part goes will not do, and the crew's next step for it. Where it
        // could stand for a take again ([`retake_point`], judged where the part goes: its own class's cut, its hold
        // there, and its walk to it now), carried back to where the part is now: set down, the part lies where it is
        // held, and a take keeps each carrier where it stood from it. Else the largest smaller class that would fit.
        let pose_err = |e| refusal("part-pose", format!("{e:?}"));
        let back_end = conj(end.1)?;
        // On the plan: the node's height over the feet is no part of where a carrier stands from the part.
        let now_of = |p: Vec3| -> R<Vec3> {
            let e = back_end
                .rotate(Vec3::new(p.x - end.0.x, 0, p.z - end.0.z))
                .map_err(pose_err)?;
            let w = from.1.rotate(e).map_err(pose_err)?;
            Ok(Vec3::new(from.0.x + w.x, p.y, from.0.z + w.z))
        };
        let cut_by = |room: Room, at: Vec3| {
            sim::ground::scene::cut_at(
                tree,
                ground,
                part,
                Frame { node: to, slot },
                place,
                seat_turn,
                room,
                at,
            )
            .map_err(|e| refusal("seating.unread", e))
        };
        // #11574: whether a body at `at` would be shut in, for all this place has taught: one was that stood at one of
        // the points kept, and there is a straight way from there to here with the part in its place.
        let shut = {
            let goal = slot.and_then(|s| self.shut_in.get(&(to, s)));
            goal.filter(|(held, _)| *held == filled(tree, to))
                .map(|(_, points)| shut_since(points, now))
                .unwrap_or_default()
        };
        let shut_there = |body: Id, at: Vec3| {
            let room = room_of(around, body);
            shut.iter().any(|p| {
                on_plan(*p, at) <= i128::from(skills::route::AT_SPOT)
                    || (around.clear)(tree, *p, at, room.radius)
                        && (along(*p, at, ADMIT_STEP).into_iter())
                            .all(|q| !cut_by(room, q).unwrap_or(true))
            })
        };
        // #8145: whether the part would be too low over `body` at `at`, though over a usual head.
        let low = |body: Id, at: Vec3| {
            let room = room_of(around, body);
            let usual = Room {
                high: sim::ground::BODY_HIGH,
                ..room
            };
            if room == usual {
                return false;
            }
            if let Some(w) = world {
                w.record.site_boxes();
            }
            cut_by(room, at).unwrap_or(true) && !cut_by(usual, at).unwrap_or(false)
        };
        let under = |body: Id, at: Vec3| match low(body, at) {
            true => Some(Unfit::Low),
            false => shut_there(body, at).then_some(Unfit::Shut),
        };
        type Way = Result<Vec3, Option<replica::kinds::sizes::Size>>;
        let retake = |c: &Carrier, base: Vec3| -> R<Way> {
            let own = room_of(around, c.body);
            let reaches = |p: Vec3| out_of_reach(&[moved(c, p)], end).is_ok();
            let walk_now = |p: Vec3| now_of(p).is_ok_and(|w| walkable(c.body, c.feet, w));
            let find = |r: Room| retake_point(end.0, base, &|p| cut_by(r, p), &reaches, &walk_now);
            if let Some(p) = find(own)? {
                return Ok(Ok(now_of(p)?));
            }
            for class in replica::kinds::sizes::Size::ALL.iter().rev() {
                let narrower = Room {
                    radius: class.radius_mm(),
                    ..own
                };
                if narrower.radius < own.radius && find(narrower)?.is_some() {
                    return Ok(Err(Some(*class)));
                }
            }
            Ok(Err(None))
        };
        // #5528: one off its place (a crew walk ends within 0.3 m of its goal; one held up catches up behind it) and
        // so out of reach where the set-in starts is judged at its place there, and walked from where it stands to its
        // place at the track's end.
        let mut judged = carriers.to_vec();
        let mut off = Vec::new();
        for j in &mut judged {
            if out_of_reach(&[*j], from).is_ok() {
                continue;
            }
            if let Some(s) = spot(j, from)?
                && out_of_reach(&[moved(j, s)], from).is_ok()
            {
                off.push(*j);
                j.feet = s;
            }
        }
        // Those walked to their places are not asked to stand or to walk beside the part from where they stand.
        let rest: Vec<Carrier> = carriers
            .iter()
            .filter(|c| !off.iter().any(|o| o.body == c.body))
            .copied()
            .collect();
        let clear = |body: Id, at: Vec3| {
            if let Some(w) = world {
                w.record.site_boxes();
            }
            // As wide as a standard body, and to its own head (#8145).
            let room = Room {
                radius: sim::ground::HUMAN_RADIUS,
                ..room_of(around, body)
            };
            sim::ground::scene::cut_at(
                tree,
                ground,
                part,
                Frame { node: to, slot },
                place,
                seat_turn,
                room,
                at,
            )
            .is_ok_and(|inside| !inside)
                && !shut_there(body, at)
        };
        let rests = bay && !s.stands(pk.as_str()) && !joins.is_empty();
        // A set-in swings its part no further than a feed does. A build's crew that holds it further round finds no place
        // to set it in from, however near it comes: it comes turned as the part is seated, and its places are looked
        // for so. A part that rests on others is brought round to its feed.
        let across = !rests
            && crate::engine::steps::member_parent(tree, activity).is_some()
            && comes_round(from.1, end.1)?;
        let (node, placed) = if across {
            let node = (from.0, end.1);
            (node, carriers_at(&judged, from, node)?)
        } else {
            (from, judged.clone())
        };
        // Preserve the same translation of the actual end feet that admitted_clear_from
        // checked, including the sub-millimetre residuals omitted from the public hint.
        let mut admit = |p: Vec3| {
            if let (Some(slot), Some(members), Some(first)) = (
                slot,
                acts.members(activity),
                judged.iter().find(|c| c.body == ends[0]),
            ) && let Ok(front) = p.minus(from.0).and_then(|d| first.feet.plus(d))
            {
                self.approaches.insert(
                    activity,
                    Admitted {
                        part,
                        goal: (to, slot),
                        joins: members.iter().map(|m| m.intent).collect(),
                        approach: match across {
                            true => Approach::Feed(p, end.1),
                            false => Approach::Straight(front),
                        },
                    },
                );
            }
        };
        let straight = match far_off {
            Some(r) => Err(r),
            None => ways_turning(&rest, ends, from.0, end.0, (from.1, end.1), walkable),
        };
        // One who would be shut in where a straight set-in leaves it: the crew looks for another place to put it from.
        let straight = straight.and_then(|walks| {
            let ends = |c: &Carrier| {
                let walk = walks.iter().find(|w| w.body == c.body);
                walk.map_or(c.feet, |w| w.to)
            };
            let shut = rest.iter().find(|c| shut_there(c.body, ends(c)));
            match shut {
                Some(c) => Err(Unfit::Shut.refusal(c.body)),
                None => Ok(walks),
            }
        });
        // #8511: a part goes into a place of an assembly on a way clear of installed material: the straight set-in is
        // swept as a feed's legs are (`feed.clear`), and one that is blocked is not taken (a resting part is fed
        // instead, below).
        // A blocked straight way with no feed to try is refused after the checks of the place itself (its support,
        // its crew), which say more.
        let mut swept = None;
        // A blocked straight way whose crew all stand (nobody walks beside the part) goes on the planned track
        // instead: up, across and down, every carrier reaching its grip at each turn.
        let mut planned = None;
        // [`way_refuses`] off: the straight way's walks, kept for a part that cannot be fed either, and what a part
        // that goes straight with no clear track passes through.
        let (mut unswept, mut unclear) = (None, None);
        let straight = match (straight, feed.filter(|_| bay)) {
            (Ok(w), Some(feed)) => match (feed.straight)(&*tree, from, end) {
                Ok(()) => Ok(w),
                Err(r) => {
                    let reach = |at| out_of_reach(&rest, at);
                    let legs = match w.is_empty() {
                        true => (feed.planned)(&*tree, from, end, &reach),
                        false => None,
                    };
                    match legs {
                        Some(legs) => {
                            planned = Some((legs, r));
                            Ok(w)
                        }
                        // A part that rests on others is fed when it can be (below); straight is what is left.
                        None if rests => {
                            unswept = Some(w);
                            Err(r)
                        }
                        None if !way_refuses() => {
                            unclear = Some(r);
                            Ok(w)
                        }
                        None => {
                            swept = Some(r);
                            Ok(w)
                        }
                    }
                }
            },
            (straight, _) => straight,
        };
        // FOR-FABLE 6: a part that rests on others, its straight set-in not admitted, is fed over them when it can be
        // (judged where its carriers stand: a feed walks nobody to a place first).
        // #8717: a thing at rest that the part would meet at its place itself, whichever way it is brought there: it
        // stops every put there, however far off the crew stands. Read only for a refusal with no nearer cause.
        let at_its_place = |tree: &Tree| {
            let meets = |fixed: &Fixed| feed.is_some_and(|f| (f.meets)(fixed, end, end));
            met_at_rest(tree, ground, &meets)
        };
        let there = |mut r: Refusal, thing: Id, loose: bool| {
            r.detail = format!("{} is where it goes; {}", show(thing), r.detail);
            let thing = Some(thing);
            Stated {
                refusal: r,
                tested: Some(Tested::AtRest { thing, loose }),
            }
        };
        // #9186: where the set-in would be admitted, or [`SEARCHING`] while the search goes on.
        let things = std::cell::OnceCell::new();
        let things = || -> &Vec<AtRest> { things.get_or_init(|| at_rest(tree, ground)) };
        let site_boxes = || {
            let boxes = sim::ground::scene::site_boxes(
                tree,
                gh,
                part,
                Frame { node: to, slot },
                place,
                seat_turn,
            )
            .ok()?;
            Some(boxes.into_iter().map(|s| (s.ring, [s.y0, s.y1])).collect())
        };
        let inputs = std::cell::OnceCell::new();
        let current = || {
            world.zip(feed).map(|(world, f)| {
                inputs.get_or_init(|| search::Current {
                    world,
                    tree,
                    site_boxes: &site_boxes,
                    things: &things,
                    request: search::Request {
                        ground,
                        parent: crate::engine::steps::member_parent(tree, activity),
                        rests,
                        joins: joins.clone(),
                        members: acts.members(activity).unwrap_or_default().to_vec(),
                        grips: f.grips.to_vec(),
                        apart: f.apart.to_vec(),
                        load: world.load,
                        floor: world.floor,
                        sizes: carriers.iter().map(|m| (world.sizes)(m.body)).collect(),
                        kinds: (pk.as_str().to_owned(), tk.as_str().to_owned()),
                        frames: [part, to].map(|id| {
                            let n = tree.node(tree.handle(id)?)?;
                            Some((n.parent(), n.slot(), n.place()))
                        }),
                        placement: (place, seat_turn),
                    },
                })
            })
        };
        let searches = &mut self.searches;
        let turns = std::cell::RefCell::new((&mut self.turns, &mut self.searched));
        let sought = || Sought {
            part,
            goal: (to, slot),
            from,
            end,
            ends,
            carriers: judged.clone(),
            stood: carriers.to_vec(),
        };
        let mut look = |tree: &Tree, leave, pair_waiting, way: &dyn Fn(Vec3, Vec3) -> bool| {
            let try_at = |p, round: bool, t: &Tried| {
                let start = |at| match (round, across) {
                    (true, _) => round_from(end.0, at),
                    // How it comes there and turns on the way is its walk's to find.
                    (false, true) => Some(at),
                    (false, false) => Some(from.0),
                };
                let coming: Coming = (&start, way);
                let at = admitted_at(
                    &placed, ends, node, end, walkable, &clear, coming, p, &t.refused,
                )?;
                start(at).filter(|_| round).or(Some(at))
            };
            let reads = || feed.map(|f| (f.reads)(tree));
            // #9202: a build's crew comes round only where the part cannot be fed in from either end of its place. A
            // Soul's own put is told only of a place with a straight way to it.
            let rounds = || {
                !across
                    && crate::engine::steps::member_parent(tree, activity).is_some()
                    && feed
                        .filter(|_| rests)
                        .is_none_or(|f| fed_from(tree, end, from.0, f).is_none())
            };
            let tries = Tries {
                pair_waiting,
                first_cost: 1,
                current: current(),
                spots: &near_spots,
                rounds: &rounds,
                leave,
            };
            let (turns, searched) = &mut *turns.borrow_mut();
            **searched = Some(activity);
            let asks = (&tries, &try_at as &TryAt);
            let sought = Sought {
                from: node,
                carriers: placed.clone(),
                ..sought()
            };
            Self::look(searches, turns, (activity, now), sought, &reads, asks)
                .ok_or_else(|| refusal(SEARCHING, show(activity)))
        };
        let mut feeding = None;
        let mut unfed = None;
        let mut walks = match (straight, feed.filter(|_| rests)) {
            (Ok(w), _) => w,
            (Err(mut r), Some(feed)) => {
                match fed_stating(&*tree, carriers, from, end, feed, &under, &mut unfed) {
                    Ok(f) => {
                        let f = match end.0.y < from.0.y {
                            true => {
                                lowered_last(&*tree, carriers, from, end, feed, &under).unwrap_or(f)
                            }
                            false => f,
                        };
                        let w = f.walks.clone();
                        feeding = Some(f);
                        w
                    }
                    // #9142: straight is no last resort where the part would go through one of its carriers, who stands
                    // there: the crew is sent to another place, as with no way at all.
                    Err(_)
                        if !way_refuses()
                            && unswept.as_ref().is_some_and(|w| {
                                let walkers: Vec<Id> = w.iter().map(|w| w.body).collect();
                                goes_into(&rest, &walkers, &[from, end], feed).is_none()
                            }) =>
                    {
                        unclear = Some(r);
                        unswept.take().unwrap_or_default()
                    }
                    Err(why) => {
                        // #8717: the feed's walk beside the part, and the part's own way, were judged against the
                        // ground and what rests on it, never a body: what of that at rest stops it, by name.
                        // Read once, however many places are asked for.
                        let meets = |why: &Unfed, fixed: &Fixed| match *why {
                            Unfed::Walk(body, a, b) => {
                                let room = (feed.radius)(body) + sim::ground::CUT_ROOM;
                                !walk_clear(fixed, a, b, room)
                            }
                            Unfed::Load([a, b]) => (feed.meets)(fixed, a, b),
                        };
                        let met = |why| met_among(things(), &|fixed| meets(&why, fixed));
                        // Search along the part, then all round its slot. A free thing in
                        // the way can be carried off. A fixed one beside a carrier's walk is
                        // named only after exhausting the alternatives.
                        let obstacle = |why: &Unfed| {
                            if let Some(w) = world {
                                w.record.obstacle(why, feed);
                            }
                            feed_block(tree, to, things(), &|fixed| meets(why, fixed))
                        };
                        let brought = crate::engine::steps::member_parent(tree, activity).is_some();
                        let not_from = match turned_as_seated(from.1, end.1)? {
                            true if brought && !feed.apart.is_empty() => self
                                .not_from
                                .entry(activity)
                                .or_default()
                                .add((part, (to, slot)), feed.apart, from.0),
                            _ => Vec::new(),
                        };
                        let feeds = &mut self.feeds;
                        let pair_waiting = brought
                            && feeds
                                .get(&activity)
                                .is_some_and(|s| s.tried.deferred.get() && s.sought == sought());
                        let place = std::cell::OnceCell::new();
                        // #9142: a clear place it is not held from the whole way, with those apart where they stand.
                        let unheld = std::cell::Cell::new(None);
                        let mut whence = || {
                            let reads = || Some((feed.reads)(tree));
                            // #9142: with members of it above, a build's crew looks as a Soul's own does.
                            if !brought || !feed.apart.is_empty() {
                                if feed.apart.is_empty() {
                                    return Some(
                                        *place.get_or_init(|| fed_from(&*tree, end, from.0, feed)),
                                    );
                                }
                                // #9142: with members apart to take it over, a place it is held from the whole way.
                                let spots = |s: &Sought| over::places(s.from.0, s.end, feed);
                                let try_at = |[x, z]: [i64; 2], _: bool, tried: &Tried| {
                                    let p = Vec3::new(x, from.0.y, z);
                                    if NotFrom::has(&not_from, p) {
                                        return None;
                                    }
                                    let first = tried.blocked_walk.get().is_none();
                                    let mut swept = 0;
                                    let ask = (from, p, end);
                                    let room = over::judged_from(
                                        &*tree, &judged, ask, feed, &under, first, &mut swept,
                                    );
                                    tried.more.set(swept * (FEED_JUDGED + 1));
                                    if room == Some(false) && first {
                                        tried.blocked_walk.set(Some(p));
                                    }
                                    (room == Some(true)).then_some(p)
                                };
                                let tries = Tries {
                                    pair_waiting: false,
                                    first_cost: 1,
                                    current: current(),
                                    spots: &spots,
                                    rounds: &|| false,
                                    leave: 0,
                                };
                                let (turns, searched) = &mut *turns.borrow_mut();
                                **searched = Some(activity);
                                let asks = (&tries, &try_at as &TryAt);
                                let found = Self::look(
                                    feeds,
                                    turns,
                                    (activity, now),
                                    sought(),
                                    &reads,
                                    asks,
                                )?;
                                if found.is_none() {
                                    let ask = (from, end);
                                    unheld.set(over::clear_place(&*tree, &judged, ask, feed));
                                }
                                return Some(found.map(|p| (p, front_toward(p, end))));
                            }
                            let along: Vec<_> = spots_along(from.0, end, feed).collect();
                            let arrived = along.first().is_some_and(|&[x, z]| {
                                on_plan(from.0, Vec3::new(x, from.0.y, z))
                                    <= i128::from(skills::route::AT_SPOT)
                                    && on_plan(from.0, end.0) <= i128::from(feed.most)
                                    && turned_as_seated(from.1, end.1).unwrap_or(false)
                            });
                            let spots = |s: &Sought| {
                                let about = spots_about(s.from.0, s.end.0, feed.most);
                                along.iter().copied().chain(about).collect()
                            };
                            let try_at = |[x, z]: [i64; 2], _: bool, tried: &Tried| {
                                let p = Vec3::new(x, from.0.y, z);
                                let at = (p, end.1);
                                let crew = carriers_at(&judged, from, at).ok()?;
                                let mut stops = None;
                                let mut goes = || {
                                    tried.more.set(FEED_JUDGED);
                                    fed_stating(&*tree, &crew, at, end, feed, &under, &mut stops)
                                        .is_ok()
                                };
                                let will = match along.contains(&[x, z]) {
                                    true => {
                                        if !legs_clear(&*tree, p, end, feed) {
                                            return None;
                                        }
                                        if goes() {
                                            return Some(p);
                                        }
                                        let why = stops.as_ref()?;
                                        match obstacle(why)? {
                                            FeedBlock::Free => {
                                                // A movable object normally tells the crew where
                                                // to approach. Once there, a clear feed from the
                                                // other end is better than standing at this one.
                                                if arrived && along.first() == Some(&[x, z]) {
                                                    return Some(tried.opposite(p, || {
                                                        opposite_feed(
                                                            tree, &judged, from, end, feed, &under,
                                                        )
                                                    }));
                                                }
                                                true
                                            }
                                            FeedBlock::Fixed => {
                                                if tried.blocked_walk.get().is_none()
                                                    && matches!(why, Unfed::Walk(..))
                                                {
                                                    tried.blocked_walk.set(Some(p));
                                                }
                                                false
                                            }
                                        }
                                    }
                                    false => {
                                        let stands =
                                            |c: &Carrier| (feed.walk)(tree, c.body, c.feet, c.feet);
                                        crew.iter().all(stands) && goes()
                                    }
                                };
                                will.then_some(p)
                            };
                            let tries = Tries {
                                pair_waiting: false,
                                first_cost: if arrived { FEED_JUDGED + 1 } else { 1 },
                                current: current(),
                                spots: &spots,
                                rounds: &|| false,
                                leave: 0,
                            };
                            let (turns, searched) = &mut *turns.borrow_mut();
                            **searched = Some(activity);
                            let asks = (&tries, &try_at as &TryAt);
                            Self::look(feeds, turns, (activity, now), sought(), &reads, asks)
                                .map(|p| p.map(|p| (p, front_toward(p, end))))
                        };
                        // Too far off for any feed, a crew brought there looks for both at once (below).
                        let far = brought && on_plan(from.0, end.0) > i128::from(feed.most);
                        // A straight set-in admitted from nearby keeps its own answer, as before the feed (the client
                        // carries the crew there and asks again): the feed's is for a part with no such place.
                        let mut just_fed = None;
                        let near = match r.name {
                            "part.grip-out-of-reach" | "part.out-of-reach" | CUTS_OFF => {
                                let clear =
                                    |a, b| (feed.clear)(&*tree, (a, node.1), (b, node.1)).is_ok();
                                match look(
                                    &*tree,
                                    if far { TRIES / 2 } else { 0 },
                                    pair_waiting && !far,
                                    &clear,
                                ) {
                                    Ok(p) => p,
                                    // #9239: a build's crew too far off for any feed does not stand and wait for a
                                    // long search: with a place to feed it from it goes there, and its put is judged
                                    // anew where it arrives. The search is needed no more. Asked until it is known,
                                    // once a search.
                                    Err(goes_on) if goes_on.name == SEARCHING && far => {
                                        let fed = &mut || {
                                            just_fed = whence();
                                            just_fed.map(|p| p.is_some())
                                        };
                                        if !Self::fed_instead(&mut self.searches, activity, fed) {
                                            return Err(goes_on);
                                        }
                                        None
                                    }
                                    Err(why) => return Err(why),
                                }
                            }
                            _ => None,
                        };
                        if let Some(p) = near {
                            admit(p);
                            r.detail = format!(
                                "{}; {ADMITTED_AT} x={} z={} mm",
                                r.detail,
                                p.x / 1000,
                                p.z / 1000
                            );
                            return Err(r);
                        }
                        // A search that just used the tick's last try has already
                        // answered this put. Do not ask for a second turn to read it.
                        let Some(place) = just_fed.or_else(whence) else {
                            return Err(refusal(SEARCHING, show(activity)));
                        };
                        // Where it would work comes first: a refusal's detail is cut short where it is long.
                        let whence = match place {
                            Some((p, front)) => {
                                if let (Some(slot), Some(members)) = (slot, acts.members(activity))
                                    && crate::engine::steps::member_parent(tree, activity).is_some()
                                {
                                    self.approaches.insert(
                                        activity,
                                        Admitted {
                                            part,
                                            goal: (to, slot),
                                            joins: members.iter().map(|m| m.intent).collect(),
                                            approach: Approach::Feed(p, end.1),
                                        },
                                    );
                                }
                                format!(
                                    "{FED_FROM} x={} z={} mm, its crew's {} toward its slot",
                                    p.x / 1000,
                                    p.z / 1000,
                                    if front { "front" } else { "back" }
                                )
                            }
                            None if unheld.get().is_some() => over::UNHELD_FROM.to_owned(),
                            None => "no place beside it is clear to feed it from".to_owned(),
                        };
                        // What a straight way would pass through is short and comes before the feed's own reason.
                        r.detail = match r.name == WAY_BLOCKED {
                            true => format!(
                                "{whence}; not set in: {}; not fed from here: {} ({})",
                                r.detail, why.name, why.detail
                            ),
                            false => format!(
                                "{whence}; not fed from here: {} ({}); not set in: {}",
                                why.name, why.detail, r.detail
                            ),
                        };
                        if let Some(p) = unheld.get() {
                            r.detail += &over::where_to_stand(&judged, (from, p, end), feed);
                        }
                        // The fact is kept with this refusal as it is returned; its name and words stay.
                        let tested = unfed.map(|why| {
                            let met = met(why);
                            Tested::AtRest {
                                thing: met.map(|m| m.0),
                                loose: met.is_some_and(|m| m.1),
                            }
                        });
                        let mut stated = Stated { refusal: r, tested };
                        if stated.tested.is_none()
                            && let Some((thing, loose)) = at_its_place(tree)
                        {
                            stated = there(stated.refusal, thing, loose);
                        }
                        return Err(Self::state(&mut self.stated, activity, stated));
                    }
                }
            }
            // #5067: refused, it says where the crew's node would be admitted from, nearest where it is: the same
            // admission (`ways`) with the whole crew there, so a client carries it there and asks again.
            (Err(mut r), None)
                if matches!(
                    r.name,
                    "part.grip-out-of-reach" | "part.out-of-reach" | CUTS_OFF
                ) =>
            {
                if let Some(p) = look(&*tree, 0, false, &|a, b| {
                    feed.is_none_or(|f| (f.clear)(&*tree, (a, node.1), (b, node.1)).is_ok())
                })? {
                    admit(p);
                    r.detail = format!(
                        "{}; {ADMITTED_AT} x={} z={} mm",
                        r.detail,
                        p.x / 1000,
                        p.z / 1000
                    );
                    return Err(r);
                }
                let stated = match at_its_place(tree) {
                    Some((thing, loose)) => there(r, thing, loose),
                    None => r.into(),
                };
                return Err(Self::state(&mut self.stated, activity, stated));
            }
            (Err(r), None) => return Err(r),
        };
        // #5528: those off their places walk to them on a straight set-in (a fed one judged them where they stand).
        for c in off.iter().filter(|_| feeding.is_none()) {
            match spot(c, end)? {
                Some(to)
                    if out_of_reach(&[moved(c, to)], end).is_ok()
                        && walkable(c.body, c.feet, to) =>
                {
                    walks.retain(|w| w.body != c.body);
                    walks.push(Walk {
                        body: c.body,
                        from: c.feet,
                        to,
                        speed: 0,
                    });
                }
                // It cannot walk to its place: refused by its reach where it stands, saying why and what next.
                there => {
                    let mut r = out_of_reach(&[*c], from)
                        .err()
                        .unwrap_or_else(|| refusal("part.grip-out-of-reach", show(c.body)));
                    let why = match there {
                        Some(p) => format!(
                            "its place at the track's end, {},{} m, is {}",
                            metres(p.x),
                            metres(p.z),
                            if out_of_reach(&[moved(c, p)], end).is_ok() {
                                "not ground it can walk to"
                            } else {
                                "out of its reach"
                            }
                        ),
                        None => "it has no place in the crew".to_owned(),
                    };
                    let again = put_words(activity, Frame { node: to, slot }, at);
                    let way = retake(c, there.unwrap_or(c.feet))?;
                    r.detail = format!(
                        "{}; off its place: {why}; {}",
                        r.detail,
                        retake_words(activity, part, &again, &[(c.body, way)])
                    );
                    return Err(r);
                }
            }
        }
        let mut joined = Vec::new();
        for other in joins {
            let other_kind = kind_of(tree, other)?;
            s.mates(pk.as_str(), other_kind.as_str())?;
            let ty = s
                .joint_type(pk.as_str(), other_kind.as_str())
                .and_then(Name::new)
                .ok_or_else(|| refusal("joint-undeclared", pk.as_str()))?;
            joined.push((ty, other));
        }
        let target = Target {
            to: Frame { node: to, slot },
            place,
            turn: seat_turn,
            at,
            joins: joined,
            hold: bay && s.stands(pk.as_str()),
        };
        self.aim(tree, activity, ground)?;
        // The crew's own carriers are not where they stand now when it is seated (#5067: those who walk beside it),
        // nor counted as standing where it goes (#5528): left out here, each judged just below; everyone is counted
        // again when its track ends ([`Assembly::due`]).
        let walking: Vec<Id> = carriers.iter().map(|c| c.body).collect();
        let feet = feet_of(carriers, ends);
        // #9142: those on the level above who hold a fed part as it is seated reach higher than its carriers do.
        let above: Vec<(Id, i64)> = feeding
            .iter()
            .flat_map(|f| f.takes.iter().filter(|t| t.3.is_none()))
            .filter_map(|t| feed?.apart.iter().find(|a| a.body == t.0))
            .map(|a| (a.body, a.reach.saturating_add(a.feet.y - feet)))
            .collect();
        self.seating
            .check_by(
                tree,
                acts,
                &mut mint.clone(),
                activity,
                part,
                &target,
                (feet, reach_of(reach, &above)),
                &walking,
                &|b| room_of(around, b),
            )
            .map_err(|r| {
                let room = |b| room_of(around, b);
                let stated =
                    self.place_refused(tree, (activity, part), &target, &room, &walking, r);
                Self::state(&mut self.stated, activity, stated)
            })?;
        if let Some(r) = swept {
            return Err(r);
        }
        if let Some(r) = &unclear {
            way_unclear("in", part, &r.detail);
        }
        // #5528: the crew's own carriers hold the part and the set-in track is theirs: none counts as standing where
        // it goes. One that would end there is walked to its place beside the part (`places`, as a crew walk keeps
        // it); one whose place is there too, or that cannot walk or reach from it, is stepped just clear below (#5612).
        // Judged with the room the walkers' ground keeps a body from a box (its radius and the margin), as the commit's
        // BUILDSAFE judges whether the part buries it: one the site's body radius lets stand within that margin of
        // the part is left on no walkable spot, and the seating would be refused `edit.would-bury` at its commit.
        // #5547: judged by the ground's own cut (`cut_round`), not a circle of the radius and margin: the strangers'
        // back stood 341 mm from a post, clear of that circle and off the cut ground, and the put was refused
        // `off-surface` at its commit.
        // #7230: each carrier by its own size class's radius, as the walkers' map cuts round that class; #8145: and to
        // its own head, as the walkers' ground lets it stand there.
        let inside = |body: Id, at: Vec3| {
            sim::ground::scene::cut_at(
                tree,
                ground,
                part,
                target.to,
                place,
                seat_turn,
                room_of(around, body),
                at,
            )
            .map_err(|e| refusal("seating.unread", e))
        };
        // A fed part's walks are its feed's own: a carrier who would end where it goes (where it walks to, steps aside
        // to, else where it stands) is refused by name before anyone moves, never walked elsewhere.
        let is_body = |k: &str| {
            let kinds = &self.seating.rules.kinds;
            kinds.get(k).is_some_and(|d| d.owner == "family")
        };
        if let Some(f) = &feeding {
            // Neither path of a fed pass may cross a
            // bystander or another seated part outside the target assembly.
            if !f.asides.is_empty() || !f.walks.is_empty() {
                let joined = crate::engine::steps::member_parent(tree, activity).is_some();
                let open =
                    |k: Name| replica::world_model::plain(k.as_str()) == sim::ground::scene::GROUND;
                let seen = kind_of(tree, ground)
                    .is_ok_and(open)
                    .then(|| {
                        let closed = |k: &str| self.closed.contains(k);
                        others(tree, ground, &walking, now, &is_body, &closed, around)
                    })
                    .flatten();
                for w in f.asides.iter().map(|(w, _)| w).chain(&f.walks) {
                    let radius = radius_of(around, w.body);

                    // #8717: what stops the pass is stated here, where both facts are in hand: fixed geometry and
                    // things at rest (the thing met, where one child of the ground is), else the body in the way. The
                    // walker is the one that moves and is never the cause.
                    let fixed = !(around.level)(w) || !(around.clear)(tree, w.from, w.to, radius);
                    let in_way = seen.as_ref().and_then(|bodies| {
                        bodies.iter().find(|o| {
                            !pass_clear(w.from, w.to, o.at, passing_room(radius, o.reaches / 1000))
                        })
                    });
                    if fixed || seen.is_none() || in_way.is_some() {
                        if !fixed
                            && seen.is_some()
                            && let (Some(slot), Some(members)) = (slot, acts.members(activity))
                            && joined
                        {
                            self.approaches.insert(
                                activity,
                                Admitted {
                                    part,
                                    goal: (to, slot),
                                    joins: members.iter().map(|m| m.intent).collect(),
                                    approach: Approach::Passage(*w),
                                },
                            );
                        }
                        let met = fixed
                            .then(|| {
                                let meets = |fx: &Fixed| !walk_clear(fx, w.from, w.to, radius);
                                met_at_rest(tree, ground, &meets)
                            })
                            .flatten();
                        let body = in_way.map(|o| (o.id, o.within));
                        let stated = pass_stated(w.body, fixed, met, seen.is_some(), body);
                        return Err(Self::state(&mut self.stated, activity, stated));
                    }
                }
            }
            for c in carriers {
                let ends = f
                    .asides
                    .iter()
                    .map(|(w, _)| w)
                    .chain(&f.walks)
                    .find(|w| w.body == c.body)
                    .map_or(c.feet, |w| w.to);
                if inside(c.body, ends)? {
                    // #8717: its own carrier is the body in the part's way.
                    let words = format!(
                        "{} holds {} and would stand where it goes (at {},{} m) as it is fed in",
                        show(c.body),
                        show(part),
                        metres(ends.x),
                        metres(ends.z),
                    );
                    let stated = Stated {
                        refusal: refusal(OCCUPIED, words),
                        tested: Some(Tested::Body(c.body)),
                    };
                    return Err(Self::state(&mut self.stated, activity, stated));
                }
            }
        }
        let mut cut_off: Vec<(Carrier, Vec3, Option<Vec3>)> = Vec::new();
        for c in carriers.iter().filter(|_| feeding.is_none()) {
            let stands = walks
                .iter()
                .find(|w| w.body == c.body)
                .map_or(c.feet, |w| w.to);
            if !inside(c.body, stands)? {
                continue;
            }
            let there = spot(c, end)?;
            let walked = |to: Vec3| -> R<bool> {
                Ok(!inside(c.body, to)?
                    && out_of_reach(&[moved(c, to)], end).is_ok()
                    && walkable(c.body, c.feet, to))
            };
            match there {
                Some(to) if walked(to)? => {
                    walks.retain(|w| w.body != c.body);
                    walks.push(Walk {
                        body: c.body,
                        from: c.feet,
                        to,
                        speed: 0,
                    });
                }
                // #5612: stepped just clear below, once every other carrier's walk is as it was before.
                _ => cut_off.push((*c, stands, there)),
            }
        }
        // #5612: a crew's span is kept from its take, so its places can all be inside the cut, and no crew walk moves
        // them out of it. Each carrier left inside is stepped to the first point clear of it on its own line, else on
        // that line turned (#7187; [`clear_out`]), its whole walk judged against everything [`Around`] it, over a set-in long enough that no
        // such walk is faster than a set-in's pace. The first carrier with no such point refuses the put by name, with
        // its place, before anyone moves: not always the first carrier that's cut off.
        let mut span = set_in_time(dist(from.0, end.0));
        for (c, stands, there) in &cut_off {
            for base in there.iter().chain([stands]) {
                let far = i64::try_from(on_plan(c.feet, *base)).unwrap_or(i64::MAX);
                span = span.max(set_in_time(far.saturating_add(STEP_OUT)));
            }
        }
        let rule = StepRule {
            carriers,
            holds: &|b| rest.iter().any(|r| r.body == b),
            from,
            to: end,
            track: span,
            tree: &*tree,
            ground,
            now,
            is_body: &is_body,
            crew: &walking,
            walkable,
            around,
            seen: Seen::default(),
        };
        // #7579: every carrier with no such point is named in the refusal's next step, the first by name.
        let (mut first, mut stuck) = (None, Vec::new());
        for (c, stands, there) in &cut_off {
            let bases: Vec<Vec3> = there.iter().copied().chain([*stands]).collect();
            let step = |to: Vec3| may_step(&rule, c, &walks, to);
            let reaches = |p: Vec3| out_of_reach(&[moved(c, p)], end).is_ok();
            let its_cut = |p: Vec3| inside(c.body, p);
            let Some(to) = clear_out(end.0, &bases, &its_cut, Some(&reaches), &step)? else {
                first.get_or_insert((c.body, *stands, *there));
                stuck.push((c.body, retake(c, there.unwrap_or(*stands))?));
                continue;
            };
            walks.retain(|w| w.body != c.body);
            walks.push(Walk {
                body: c.body,
                from: c.feet,
                to,
                speed: 0,
            });
        }
        if let Some((body, stands, there)) = first {
            let its = there.map_or("none".to_owned(), |p| {
                format!("{},{} m", metres(p.x), metres(p.z))
            });
            let again = put_words(activity, target.to, target.at);
            let words = format!(
                "{} holds {} and would stand where it goes (at {},{} m; its place {its}); {}",
                show(body),
                show(part),
                metres(stands.x),
                metres(stands.z),
                retake_words(activity, part, &again, &stuck)
            );
            let stated = Stated {
                refusal: refusal(OCCUPIED, words),
                tested: Some(Tested::Body(body)),
            };
            return Err(Self::state(&mut self.stated, activity, stated));
        }
        // The seating as it would be committed, on a copy: the world's own rules refuse it now, not at the track's end.
        let mut copy = tree.frozen();
        self.seating.put(
            &mut copy,
            acts,
            &mut mint.clone(),
            now,
            activity,
            part,
            &target,
        )?;
        self.seating.parts.clear();
        // #5067: a track as a lift's is, its node's samples written a tick at a time ([`Assembly::step`]) from here,
        // where the carry's last sample has it.
        let span = match &feeding {
            Some(f) => f.rise + f.slide,
            None => span,
        };
        let effects = Vec::new();
        if feeding.is_none() {
            for w in &mut walks {
                w.speed = pace(w.from, w.to, span);
            }
        }
        // When a fed part slides: once it is raised to its place's height, or at once, to be lowered after.
        let slid = now
            + feeding
                .as_ref()
                .map_or(0, |f| if f.lowers { 0 } else { f.rise });
        let via = feeding.as_ref().map(|f| match f.lowers {
            true => (f.via, slid + f.slide),
            false => (f.via, slid),
        });
        // #8511: a planned track's turns, each leg at a set-in's pace. Its crew stands: a walk found since (a
        // carrier stepped to its place or clear of the part) is not timed to a track of several legs, so it is refused.
        let (via, pre, span) = match planned {
            Some((_, r)) if !walks.is_empty() => {
                if way_refuses() {
                    return Err(r);
                }
                way_unclear("in", part, &r.detail);
                (via, Vec::new(), span)
            }
            Some((legs, _)) => {
                let (mut at, mut here, mut stops) = (now, from, Vec::new());
                for leg in &legs {
                    at += set_in_time(dist(here.0, leg.0));
                    stops.push((*leg, at));
                    here = *leg;
                }
                stops.pop();
                (stops.pop(), stops, at - now)
            }
            None => {
                let before = feeding.iter().flat_map(|f| &f.before);
                let before = before.map(|(p, t)| (*p, now + t)).collect();
                (via, before, span)
            }
        };
        let lets = feeding
            .as_ref()
            .map(|f| f.lets.iter().map(|(b, t)| (*b, slid + t)).collect())
            .unwrap_or_default();
        let taken = feeding
            .as_ref()
            .map(|f| {
                let at = |t: Micros| slid + t;
                f.takes
                    .iter()
                    .map(|(b, g, t, u)| (*b, *g, at(*t), u.map(at)))
                    .collect()
            })
            .unwrap_or_default();
        // A fed part's walkers set off when its slide does ([`Assembly::slides`]), not while it is raised.
        let (now_walks, walked) = match slid > now {
            true => (Vec::new(), false),
            false => (walks.clone(), true),
        };
        let asides = feeding
            .as_ref()
            .map(|f| {
                f.asides
                    .iter()
                    .map(|(w, t)| {
                        let at = slid + t;
                        let far = i128::from(dist(w.from, w.to));
                        let takes = far * 1_000_000 / i128::from(w.speed.max(1));
                        Aside {
                            walk: *w,
                            at,
                            there: at + Micros::try_from(takes).unwrap_or(Micros::MAX / 4),
                            out: false,
                            back: false,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.setting.insert(
            activity,
            Setting {
                walks: walks.clone(),
                via,
                lowers: feeding.as_ref().is_some_and(|f| f.lowers),
                pre,
                fed: lets,
                taken,
                above,
                walked,
                asides,
                feet,
                ..Setting::new(
                    part,
                    target,
                    by,
                    ground,
                    reach,
                    (from, now),
                    (end, now + span),
                    apart,
                    rest.iter().map(|c| c.body).collect(),
                )
            },
        );
        Ok((effects, now_walks))
    }
}
