//! The places around a part that its crew stands at, and who takes which.

use super::*;

impl Engine {
    pub(super) fn next_stations(
        &self,
        tree: &Tree,
        (b, now): (&crate::bodies::Bodies, Micros),
        (build, plan): (Id, Id),
        (members, free): (&[Member], &[&Member]),
        (avoid, only): (&BTreeSet<(u64, Id)>, Option<&BTreeSet<u64>>),
    ) -> Result<Work, crate::assembly::Stated> {
        let c = &b.runner.controller;
        let missing = || refusal(CREW_MISSING, "waiting for the required members");
        // With every place filled the build is finished: it waits for nobody, whoever has left it.
        let asm = self.asm.as_ref();
        let ready = asm.map(|asm| asm.structure().waits(tree, plan));
        if matches!(&ready, Some(Some(left)) if left.is_empty()) {
            return Ok((None, vec![]));
        }
        // With nobody free, whoever is at work comes free by itself; but not when all hold up what nothing braces yet.
        let all_hold = || self.hold_up(tree, plan, members) == members.len();
        let held = || members.first().filter(|_| all_hold());
        let first = free.first().copied().or_else(held);
        let first = first.ok_or_else(missing)?.body;
        let (mut ground, mut origin) = stands(c, first)?;
        let Some(parent) = tree.handle(plan).and_then(|h| tree.node(h)) else {
            return Err(missing().into());
        };
        // #9142: with everybody who is free up on the build, by where on its ground the first of them would stand.
        if on_build(tree, plan, ground)
            && let Some(site) = parent.parent()
        {
            let at = stands_on(tree, c, site, first)?;
            let level = parent.place().map_or(at.y, |p| p.position.y);
            (ground, origin) = (site, Vec3::new(at.x, level, at.z));
        }
        let Some(gh) = tree.handle(ground) else {
            return Err(missing().into());
        };
        if parent.parent() != Some(ground) {
            let why = "members and plan need the same ground";
            return Err(refusal("member.ground", why).into());
        }
        let asm = asm.ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let mut ready = ready
            .flatten()
            .ok_or_else(|| refusal("member.plan-unread", show(plan)))?;
        // #9983: while a holder's leave waits, nothing is begun but what lets it go.
        if let Some(only) = only {
            ready.retain(|slot, _| only.contains(slot));
            if ready.is_empty() {
                return Err(missing().into());
            }
        }
        let claims: BTreeSet<_> = self
            .activities
            .ids()
            .into_iter()
            .filter(|&a| member_parent(tree, a).is_some())
            .filter_map(|a| named_load(tree, a))
            .collect();
        // Who stands where each loose part would rise from where it lies, asked once a pass for the parts that come to
        // be chosen: the check its lift is held by, over the bodies near it. Those that are to lift it leave, and one
        // walking goes by. Whom the build itself sends off ([`Self::may_send`], #9257), and anybody on a floor the part
        // itself holds (#8774), is seen to once a crew has the part (true).
        let in_way = |part: Id, pose: (Vec3, Quat), load: &Load| -> Option<(Id, bool)> {
            let way = lift_room::rise(load, pose, origin.y)?;
            let lifters = free.get(..load.crew as usize).unwrap_or(free);
            let near: Vec<Id> = lift_room::near_rise(tree, c, ground, load, way[0].0)
                .into_iter()
                .filter(|id| {
                    !lifters.iter().any(|m| m.body == *id)
                        && c.body(*id).is_some_and(|b| b.linear == Vec3::ZERO)
                })
                .collect();
            if near.is_empty() {
                return None;
            }
            let on_it = |id: &Id| {
                let feet = stands(c, *id).ok().map(|(node, at)| (*id, node, at));
                sim::ground::scene::on_floor_of(tree, part, feet.into_iter()).is_some()
            };
            let (on, near): (Vec<Id>, Vec<Id>) = near.into_iter().partition(on_it);
            let points = self.slot_points();
            let places_at =
                carry_room::places_of(tree, c, near.iter().copied(), Some(&*points), now);
            let (idle, near): (Vec<Id>, Vec<Id>) = near.into_iter().partition(|id| {
                let mut idle = free.iter().skip(lifters.len());
                idle.any(|m| m.body == *id && self.may_send(tree, c, (plan, part), m))
            });
            let met = |ids: Vec<Id>| {
                lift_room::body_in_rise(tree, c, ground, load, way, &places_at, ids.into_iter())
            };
            let (other, idle) = (met(near).ok()?, met(idle).ok()?);
            let sent = idle.or_else(|| on.first().copied()).map(|who| (who, true));
            other.map(|who| (who, false)).or(sent)
        };
        let mut over: BTreeMap<Id, Option<(Id, bool)>> = BTreeMap::new();
        let loose = self.loose_stock(tree, gh, (plan, members), &claims);
        use crate::assembly::Stated;
        let sizes: Vec<_> = free.iter().map(|m| hand_up::frame_of(c, m.body)).collect();
        // `left`: with no other place open.
        let mut pick = |left: bool, slot, yields: &mut bool| -> Result<Work, Stated> {
            // #8717 part 1b: a place passed over is not served; its reason is the build's when no other place is.
            // #9142: one that nobody but its own crew has moved for since is, when no other place is open.
            let shut = !(left && asm.stepped(plan, slot));
            // #9142: nor is one that others had no way to, for those who are narrower. They go before those others.
            let passed_over = asm.skipped(plan, slot).is_some();
            let shut = match self.failed.whose((plan, slot), &sizes, shut && passed_over) {
                Whose::Anybodys => shut,
                Whose::Theirs => false,
                Whose::Others(said) => {
                    self.hand_up_plans.asks_for_others();
                    return Err(said);
                }
            };
            // #9142: the inner places of a row go first. The other one's reason is the build's meanwhile.
            if let Some(n) = self.inner_first(tree, plan, &ready, slot) {
                *yields = true;
                let first = format!("place {slot} waits for {:?}", [n]);
                return Err(refusal(WAITS_FOR, first).into());
            }
            // #9142: where one crew had no way there with its part, one other like it is tried, the nearest to the place:
            // it may lie on the side the place is still open to. For a place that others wait for, each is tried once, and
            // so it is where what shuts the way can neither walk off nor be carried off (#9242).
            let each = || asm.stays_shut(plan, slot) || self.awaited(tree, plan, &ready, slot);
            let no_way = (asm.no_way(plan, slot)).filter(|n| shut && (n.len() == 1 || each()));
            let brought = |part: &Id| {
                let all = self.failed.brought((plan, slot));
                all.is_some_and(|all| all.contains_key(part))
            };
            let passed = asm.skipped(plan, slot).filter(|_| shut);
            if let Some(said) = passed.filter(|_| no_way.is_none()) {
                return Err(said.refusal.clone().into());
            }
            let allowed = self
                .rules
                .kinds
                .get(parent.kind().as_str())
                .and_then(|k| k.slots.get(&slot))
                .ok_or_else(|| refusal("slot.unknown", slot.to_string()))?;
            let mut hidden = false;
            // #8145: what hangs in this place takes from those whose heads it is too low for the room to lift what
            // lies beside the build: they take what lies nearest the place, while they can.
            let spot = || {
                let ph = tree.handle(plan)?;
                let at = sim::ground::scene::slot_point(tree, ph, slot)?;
                sim::ground::scene::xform_to(tree, ph, gh)
                    .ok()?
                    .point(at)
                    .ok()
            };
            let spot = spot();
            let hangs =
                spot.filter(|at| at.y.saturating_sub(origin.y) >= sim::ground::BODY_HIGH * 1000);
            let under = |m: &&Member| {
                hangs.is_some_and(|at| {
                    at.y.saturating_sub(origin.y) < body_room(c, m.body).high * 1000
                })
            };
            let above = lies_above::on_floors(tree, plan);
            let mut stock: Vec<_> = tree
                .children(gh)
                .unwrap_or(&[])
                .iter()
                .chain(&above)
                .filter_map(|h| {
                    let n = tree.node(*h)?;
                    let k = plain(n.kind().as_str());
                    if n.slot().is_some() || !allowed.contains(k) || claims.contains(&n.id()) {
                        return None;
                    }
                    // #9185: no part whose crew's place for it is kept off, while another part will do.
                    if avoid.contains(&(slot, n.id())) {
                        return None;
                    }
                    let tried = brought(&n.id());
                    if no_way.is_some_and(|no| tried || no.contains(&n.id())) {
                        return None;
                    }
                    let load = self.loads.get(k)?;
                    // A part already laid at this place needs its raising crew. Check
                    // privacy for everyone we would send, before naming any stock.
                    let up = lies_above(tree, n.id(), (plan, ground));
                    let raise = match up {
                        true => Ok(None),
                        false => self.raise_here(tree, ground, (plan, slot), n.id(), origin),
                    };
                    let geo = raise.as_ref().ok().and_then(Option::as_ref);
                    let takes = step_crew(load, geo);
                    if free
                        .iter()
                        .take(takes as usize)
                        .any(|h| private(tree, plan, n.id(), h.soul))
                    {
                        hidden = true;
                        return None;
                    }
                    let lies = n.place()?.position;
                    let pos = match up {
                        true => sim::ground::scene::xform_to(tree, *h, gh).ok()?.pos,
                        false => lies,
                    };
                    let low = free.iter().take(takes as usize).any(under);
                    let near = if no_way.is_some() {
                        spot
                    } else {
                        hangs.filter(|_| low)
                    };
                    let from = near.unwrap_or(origin);
                    let distance = (i128::from(from.x) - i128::from(pos.x))
                        .unsigned_abs()
                        .pow(2)
                        .saturating_add(
                            (i128::from(from.z) - i128::from(pos.z))
                                .unsigned_abs()
                                .pow(2),
                        );
                    // #9142: the part the crew walks to already stays its choice: nearest is by where the first of
                    // them is, and on its way to one end of a long part another may come to lie nearer.
                    let kept = self.choices.keeps(build, (slot, n.id()), lies, now)
                        || (self.hand_ups.get(&build)).is_some_and(|p| p.is((n.id(), slot)));
                    // #11082: one that the build set down on its way lies where the next would be carried, so of those
                    // that are alike it goes first.
                    let short =
                        spot.is_some_and(|to| self.choices.on_its_way(build, n.id(), pos, to));
                    // After a lay the carry's ordinary goal is over. Prefer stock already
                    // admitted for this raise over a second pickup.
                    // What lies on a floor of the build is fetched down when nothing else will do.
                    // #9242: one brought in vain goes after those that were not: they may lie on another side.
                    let order = (geo.is_none(), up, !kept, tried, !short, distance);
                    Some((order, n.id(), *h, load, takes, raise))
                })
                .collect();
            stock.sort_unstable_by_key(|(d, id, ..)| (*d, *id));
            let (mut picked, mut stood_on, mut blocked) = (None, None, None);
            for one in stock {
                let ((carried, up, ..), part, h, load, ..) = one;
                let who = tree
                    .node(h)
                    .and_then(|n| n.place())
                    .filter(|_| carried && !up)
                    .and_then(|p| {
                        *over
                            .entry(part)
                            .or_insert_with(|| in_way(part, (p.position, p.orientation), load))
                    });
                match who {
                    None => {
                        picked = Some(one);
                        break;
                    }
                    Some((_, true)) => {
                        stood_on.get_or_insert(one);
                    }
                    Some((who, false)) => {
                        blocked.get_or_insert_with(|| crate::assembly::Stated {
                            refusal: part_blocked(tree, &self.closed, who, part, "lifted"),
                            tested: (self.visible_beside(tree, build, who))
                                .then_some(sim::activity::Tested::Body(who)),
                        });
                    }
                }
            }
            let picked = picked.or(stood_on);
            let (_, part, h, load, takes, raise) = picked.ok_or_else(|| {
                blocked.unwrap_or_else(|| {
                    none_loose(slot, passed.map(|said| &said.refusal), hidden).into()
                })
            })?;
            // #6499: a part that stands only while held is not begun by too few to go on from there: everybody would end
            // up holding, with nobody free to build on and no holder able to leave.
            let lies = |place: u64| self.lies_for(&loose, parent.kind(), place, Some(part));
            let ours = |b: Id| members.iter().any(|m| m.body == b);
            let needs = asm.structure().hands_to_brace(tree, plan, slot, lies, ours);
            if let Some(needs) = needs.filter(|n| *n > members.len() as u64) {
                if members.iter().any(|m| private(tree, plan, part, m.soul)) {
                    return Err(refusal("object.private", "").into());
                }
                *yields = true;
                return Err(brace_short(part, needs, members.len()));
            }
            // #11082: nor while all that would brace it waits for somebody who stays: its holders would hold it for good.
            let shut = |place: &u64| {
                let who = asm.passed_over_for(plan, *place);
                who.is_some_and(|who| self.asked_aside.remains_there(build, who))
            };
            let open = |place: u64| lies(place).filter(|_| !shut(&place));
            if needs.is_some()
                && let Some(left) = ready.keys().find(|k| shut(k))
                && let Some(said) = asm.skipped(plan, *left)
                && (asm.structure().hands_to_brace(tree, plan, slot, open, ours)).is_none()
            {
                *yields = true;
                return Err(said.refusal.clone().into());
            }
            // #9142: a part whose place nobody reaches from the ground is taken over by as many on a floor of the
            // build. All of them stand at their places before it is lifted.
            let carry = takes as usize;
            // With too few to do it, as if one of them were as many as it takes: how many that is gets said.
            // The least of them, for whoever is still to come may be no larger, nor less tall than most.
            let first = members.iter().map(|m| m.body);
            let first = first.min_by_key(|m| (hand_up::is_short(b, *m), hand_up::frame_of(c, *m)));
            let most = carry + hand_up::MOST_ABOVE;
            let like_first: Vec<Id> = std::iter::repeat_n(first, most).flatten().collect();
            let who = free.iter().map(|m| m.body);
            let who: Vec<Id> = who.chain(like_first.iter().copied()).take(most).collect();
            let goes = matches!(raise, Ok(None))
                .then(|| self.handed_up(tree, b, (plan, slot), part, (carry, &who)))
                .flatten();
            if goes.is_some()
                && let Some(p) = self.hand_ups.get(&build)
                && let Some(hands) = free.get(..p.count())
                && !hands.iter().any(|m| private(tree, plan, part, m.soul))
            {
                let who: Vec<Id> = hands.iter().map(|m| m.body).collect();
                if let Some(places) = p.places((part, slot), (tree, ground), &who) {
                    return Ok((Some((part, slot)), places));
                }
            }
            // Where nobody takes it over, all who carry it reach it in its place. One that lies on a floor of the build is
            // fetched down first.
            let fetched = lies_above(tree, part, (plan, ground));
            if goes.is_none() && !fetched && matches!(raise, Ok(None)) {
                self.reached(tree, b, (plan, slot, part), carry, (members, free))?;
            }
            let up = match &goes {
                None => Vec::new(),
                Some(g) => {
                    let crew = crew_of(self.entries.get(plain(g.kind())))?;
                    let [[back, _], [front, _]] = carry_places(load, crew.as_ref())?;
                    let ends = (carry, [front, back]);
                    let by = |who: &[Id], n, g: &hand_up::Goes| {
                        self.hand_up((tree, b), (plan, n), g, ends, (who, members), now)
                    };
                    let above = |n, g: &hand_up::Goes| by(&who, n, g);
                    // The outer ones of a row go first, while there is a way into them: past the others there is none.
                    let outer = self.outer_of(tree, plan, &ready, slot).into_iter();
                    let mut outer = outer.filter(|n| {
                        let there = self.handed_up(tree, b, (plan, *n), part, (carry, &who));
                        there.is_some_and(|g| above(*n, &g).is_ok())
                    });
                    if let Some(n) = outer.next() {
                        *yields = true;
                        let first = format!("place {slot} waits for {:?}", [n]);
                        return Err(refusal(WAITS_FOR, first).into());
                    }
                    let got = above(slot, g);
                    // Where they find no place, or one that takes more than they are, as many like the least of them may do
                    // with fewer: with too few for that as well, that is how many it takes, whoever they are.
                    let too_few = |up: usize| carry + up > members.len();
                    let got = match got {
                        Err(None) => by(&like_first, slot, g)
                            .ok()
                            .filter(|up| too_few(up.len()))
                            .ok_or(None),
                        Ok(up) if too_few(up.len()) => Ok(by(&like_first, slot, g)
                            .ok()
                            .filter(|l| l.len() < up.len() && too_few(l.len()))
                            .unwrap_or(up)),
                        got => got,
                    };
                    got.map_err(|in_way| match in_way {
                        Some(who) => part_blocked(tree, &self.closed, who, part, "taken over"),
                        None => {
                            let mut said = format!(
                                "nobody on the ground reaches {} into its place, and no place on the floors here \
                                 serves to take it over from there",
                                show(part)
                            );
                            // Whoever of them does what, for each order of them is asked for: it takes somebody else.
                            let large = |m: &Id| hand_up::is_large(hand_up::frame_of(c, *m));
                            let short = |m: &Id| hand_up::is_short(b, *m);
                            let all = free.iter().map(|m| m.body);
                            let odd: Vec<Id> = all.filter(|m| large(m) || short(m)).take(2).collect();
                            let than = match (odd.iter().any(large), odd.iter().any(short)) {
                                (true, true) => "wider, taller or shorter",
                                (_, true) => "shorter",
                                _ => "wider or taller",
                            };
                            if !odd.is_empty() {
                                let odd = odd.iter().map(|m| seen_as(tree, &self.closed, *m));
                                let odd: Vec<String> = odd.collect();
                                said += &format!(
                                    "; next: one no {than} than most joins, or takes the place of {}",
                                    odd.join(" or ")
                                );
                            }
                            refusal(NOBODY_REACHES, said)
                        }
                    })?
                }
            };
            let takes = takes + up.len() as u64;
            let Some(hands) = free.get(..takes as usize) else {
                // Those who hold up what nothing braces yet get free by this work alone, once nobody else is at any.
                let held = self.hold_up(tree, plan, members);
                let held = if free.len() + held == members.len() {
                    held
                } else {
                    0
                };
                // Keep the same wait as when nobody was free. A changing count of
                // busy workers does not mean the build needs another member.
                if takes + held as u64 <= members.len() as u64 {
                    return Err(missing().into());
                }
                if members.iter().any(|m| private(tree, plan, part, m.soul)) {
                    return Err(refusal("object.private", "").into());
                }
                if !up.is_empty() {
                    self.hand_up_plans.takes_more();
                }
                return Err(crew_short(part, takes, (members.len(), held)));
            };
            if hands.iter().any(|m| private(tree, plan, part, m.soul)) {
                return Err(refusal("object.private", "").into());
            }
            let (hands, _) = hands.split_at(carry);
            asm.goal_admits(tree, &self.rules, plan, slot, Some(part))?;
            if fetched {
                let places =
                    self.fetch_places(tree, (b, now), (build, plan, ground), part, hands)?;
                return Ok((Some((part, slot)), places.ok_or_else(missing)?));
            }
            let n = tree
                .node(h)
                .ok_or_else(|| refusal("part-nowhere", show(part)))?;
            let pose = n
                .place()
                .ok_or_else(|| refusal("part-nowhere", show(part)))?;
            let k = plain(n.kind().as_str());
            let grips = self.grips.get(k).map_or(&[][..], Vec::as_slice);
            let bodies: Vec<_> = hands
                .iter()
                .map(|m| (m.body, body_class(c, m.body)))
                .collect();
            let center = pose
                .orientation
                .rotate(load.middle)
                .and_then(|v| pose.position.plus(v))
                .map_err(|_| invalid_station())?;
            let carry_stations = || {
                stations(
                    load,
                    grips,
                    (pose.position, pose.orientation),
                    &self.entries,
                    n.kind(),
                    &bodies,
                    |across, ends, own| {
                        // #9142: a part handed up is raised beside its place. Both stand on its line: off it, on either
                        // side, one of them would have to stand under the build.
                        if goes.is_some() {
                            return Some([[ends[1], 0], [ends[0], 0]]);
                        }
                        let ph = tree.handle(plan)?;
                        let turn = asm
                            .seating_turn(
                                n.kind().as_str(),
                                parent.kind().as_str(),
                                Some(slot),
                                pose.orientation,
                                parent.place()?.orientation,
                            )
                            .ok()?;
                        let at = sim::ground::scene::slot_point(tree, ph, slot)?;
                        let center = at.plus(turn.rotate(load.middle).ok()?).ok()?;
                        let axis = load.lies_along(turn).ok()??;
                        // Over every carrier's head, or under every foot: no side is preferred (#8145: each head
                        // where it is).
                        let rooms = [0, 1].map(|i: usize| body_room(c, bodies[i].0));
                        let span = [
                            center.y.checked_sub(load.half.y)?,
                            center.y.checked_add(load.half.y)?,
                        ];
                        if !rooms.iter().any(|r| r.at_height(0, span)) {
                            return None;
                        }
                        let solids = sim::ground::scene::solids_under(tree, ph, ph).ok()?;
                        // The one `along` the part each stands at, and its head.
                        let heads = [(ends[1], rooms[0].high), (ends[0], rooms[1].high)];
                        let preferred =
                            open_side(center, axis, load.half_length, across, heads, &solids);
                        let classes = [bodies[0].1, bodies[1].1];
                        let kept = preferred.map(|s| [[ends[1], s], [ends[0], s]]);
                        if classes.iter().all(|s| s.reach_more_mm() == 0) {
                            return kept;
                        }
                        let Some(contacts) = end_contacts(load) else {
                            return kept;
                        };
                        let Ok(world) = sim::ground::scene::xform_to(tree, ph, gh) else {
                            return kept;
                        };
                        let to = replica::pose::Frame {
                            node: plan,
                            slot: Some(slot),
                        };
                        let Ok(boxes) =
                            sim::ground::scene::site_boxes(tree, ph, part, to, Vec3::ZERO, turn)
                        else {
                            return kept;
                        };
                        let clear = |i: usize, place: [i64; 2]| {
                            let [dx, dz] = Load::stand_at([0, 0], axis, place);
                            let Ok(p) = Vec3::new(center.x, 0, center.z).plus(Vec3::new(dx, 0, dz))
                            else {
                                return false;
                            };
                            if check_delta(center, p).is_err() {
                                return false;
                            }
                            let room = rooms[i];
                            if boxes.iter().chain(&solids).any(|s| {
                                room.at_height(0, [s.y0, s.y1])
                                    && sim::ground::cut_round(&s.ring, [p.x, p.z], room.radius)
                            }) {
                                return false;
                            }
                            let Ok(at) = world.point(p) else {
                                return false;
                            };
                            members
                                .iter()
                                .filter(|m| self.activities.holder(m.body).is_some())
                                .all(|m| {
                                    stands(c, m.body).is_ok_and(|(g, feet)| {
                                        g != ground
                                            || (check_delta(feet, at).is_ok()
                                                && apart(feet, at)
                                                    >= classes[i].apart_mm(body_class(c, m.body))
                                                        * 1000)
                                    })
                                })
                        };
                        let pair = (contacts, ends, classes);
                        working_side(pair, (across, own), preferred, clear)
                    },
                )
            };
            let stations = match raise? {
                Some(geo) => {
                    raise::check_sides(&bodies)?;
                    raise::crew_places(&geo, grips, part, &bodies)?
                }
                None => carry_stations()?,
            };
            let mut places = hands
                .iter()
                .zip(stations)
                .map(|(m, point)| {
                    match stands(c, m.body) {
                        Ok((floor, feet)) if floor == ground => check_delta(feet, point)?,
                        // #9142: up on the build, or on the ladder there: its walk leads it down.
                        Ok((floor, _)) if on_build(tree, plan, floor) => {}
                        _ if c.carried(m.body) => {}
                        Ok(_) => return Err(missing()),
                        Err(r) => return Err(r),
                    }
                    check_delta(center, point)?;
                    let face =
                        sim::activity::carry::yaw_toward([center.x - point.x, center.z - point.z])?;
                    Ok((ground, point, face))
                })
                .collect::<R<Stations>>()?;
            places.extend(up);
            Ok((Some((part, slot)), places))
        };
        // #9142: what some go up for is gone on with: another place open again does not call them down.
        if let Some(slot) = self.hand_ups.get(&build).map(hand_up::Planned::slot)
            && ready.get(&slot).is_some_and(Vec::is_empty)
            && let Ok(work) = pick(false, slot, &mut false)
        {
            return Ok(work);
        }
        // #9242: a place that is open again, and that nobody of them found a way to with any of the parts, goes after the
        // others: the build goes on where it can.
        let places = self.rules.kinds.get(parent.kind().as_str());
        let in_vain = |slot: &u64| {
            let allowed = places.and_then(|k| k.slots.get(slot));
            let fits = (loose.iter()).filter(|(_, k, _)| allowed.is_some_and(|a| a.contains(*k)));
            asm.skipped(plan, *slot).is_none()
                && (self.failed).in_vain((plan, *slot), &sizes, fits.map(|(id, ..)| *id))
        };
        let mut first = ready.clone();
        first.retain(|slot, needs| !needs.is_empty() || !in_vain(slot));
        // (of no place at all it would say that there is nothing to do)
        if !first.is_empty()
            && first.len() < ready.len()
            && let Ok(work) =
                Self::select_candidate(&first, |slot, yields| pick(false, slot, yields))
        {
            return Ok(work);
        }
        let mut next = Self::select_candidate(&ready, |slot, yields| pick(false, slot, yields));
        if next.is_err() && ready.keys().any(|&slot| asm.stepped(plan, slot)) {
            next = Self::select_candidate(&ready, |slot, yields| pick(true, slot, yields));
        }
        // #11574: with nothing else to begin, the build's own part that lies in the way of one of them is taken aside.
        next.or_else(|why| {
            let own = self.own_in_the_way(tree, (plan, &ready), &loose, now);
            let work = own.and_then(|own| {
                self.takes_aside(tree, c, ground, own, free)
                    .filter(|(lies, ..)| in_way(own.1, lies.0, lies.1).is_none_or(|w| w.1))
            });
            work.map(|(_, work)| work).ok_or(why)
        })
    }

    /// #9142: whether each of the first `carry` of `free` reaches `part` in place `slot` of `plan`, from the ground. Nobody is
    /// sent to one over their reach: others who are free are asked for then, else the build waits for them, and with too
    /// few among its `members` it says so before anything is lifted.
    pub(super) fn reached(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (plan, slot, part): (Id, u64, Id),
        carry: usize,
        (members, free): (&[Member], &[&Member]),
    ) -> Result<(), crate::assembly::Stated> {
        let Some(high) = self.held_at(tree, (plan, slot), part) else {
            return Ok(());
        };
        let reaches = |m: &Member| b.slots.reach_of(m.body) >= high;
        // With too few of them at all, that is what the build says.
        if free.iter().take(carry).all(|m| reaches(m)) || members.len() < carry {
            return Ok(());
        }
        let those: Vec<Member> = members.iter().filter(|m| reaches(m)).cloned().collect();
        let ready = free.iter().filter(|m| reaches(m)).count();
        if ready >= carry {
            self.hand_up_plans.asks_for_taller();
        }
        // Those who hold up what nothing braces yet are waited for as long as somebody else is at work ([`crew_short`]).
        let held = self.hold_up(tree, plan, &those);
        let held = if ready + held == those.len() { held } else { 0 };
        if ready >= carry || carry + held <= those.len() {
            return Err(refusal(CREW_MISSING, "waiting for the required members").into());
        }
        Err(over_reach(part, (high, carry), (those.len(), held)))
    }

    /// #9142: the orders to ask `free` in for a part that those who come first find no way to hand up or down, or that
    /// takes more than they are, each as places in it; and how each of them comes in line. Who fits where it is raised,
    /// and who above, is not alike for a wide, a tall or a short one. None where no such part was asked for, or where no
    /// order was better a moment ago.
    pub(super) fn other_orders(
        &self,
        b: &crate::bodies::Bodies,
        plan: Id,
        free: &[&Member],
        now: Micros,
    ) -> Option<(Vec<hand_up::Asks>, Vec<Vec<usize>>)> {
        // Of those who may go up, the narrowest and then the lowest first, but who reaches less than most after all others.
        let of = |m: &&Member| {
            let short = hand_up::is_short(b, m.body);
            (short, hand_up::frame_of(&b.runner.controller, m.body))
        };
        let all: Vec<hand_up::Asks> = free.iter().map(of).collect();
        let asks =
            self.hand_up_plans.found_none() && self.hand_up_plans.asks_others(plan, &all, now);
        if !asks {
            return None;
        }
        let mut orders = hand_up::orders(&all);
        // Those who reach the highest first, for a place that is over the reach of some.
        if self.hand_up_plans.for_taller() {
            let mut order: Vec<usize> = (0..free.len()).collect();
            order.sort_by_key(|k| std::cmp::Reverse(b.slots.reach_of(free[*k].body)));
            orders.insert(0, order);
        }
        // Others for a place that some had no way to: the least first, and who is shorter than most last.
        if self.hand_up_plans.for_others() {
            orders.sort_by_key(|order| {
                let mut two: Vec<_> = order.iter().take(2).map(|k| all[*k]).collect();
                two.sort_unstable();
                two.reverse();
                two
            });
        }
        Some((all, orders))
    }

    /// #7793, a take-apart's next part and where its crew stands to take it: the last filled place that keeps no
    /// other filled ([`sim::structure::Structure::keeps`]), whose part lies along a line, is carried by two, is no
    /// other crew's and has an origin on this ground. Its two stand at its ends on its own line, as a crew that asks
    /// the unseat itself does. A place passed over does not hide an earlier one; the first reason is kept. #9142: a part
    /// the two do not reach is handed down to them by others on a floor of the build ([`Engine::hand_down`]), who come
    /// after them in the places.
    pub(super) fn take_stations(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan): (Id, Id),
        kind: &Name,
        (members, free): (&[Member], &[&Member]),
        now: Micros,
    ) -> R<Work> {
        // What a crew's part must be clear of in its hands is read anew every few seconds, not on every pass.
        self.take_round
            .retain(|_, (_, _, at)| now - *at <= TAKE_ROUND_KEPT);
        let read = std::cell::Cell::new(None);
        let work = self.take_work(
            tree,
            (b, now),
            (activity, plan),
            kind,
            (members, free),
            &read,
        );
        if let Some((part, fixed)) = read.take() {
            self.take_round.insert(activity, (part, fixed, now));
        }
        work
    }

    /// How far across its own line a crew stands to take `part`, both its carriers alike so it leaves its place
    /// parallel to itself: none at all where it is clear of everything installed in their hands there
    /// ([`sim::activity::carry::turn::stands_clear`]), else the least that is, away from the rest of the build first.
    /// `ends` is where the two stand for one such distance, when both keep clear of the others there and reach.
    /// #11082: where the ground there has no spot for one of them (`stood`), the nearest distance to it where it has one
    /// for both.
    fn take_side(
        &self,
        tree: &Tree,
        (activity, plan): (Id, Id),
        (ground, part, floor): (Id, Id, i64),
        load: &Load,
        (ends, stood): (
            impl Fn(i64) -> Option<(Vec3, Vec3)>,
            impl Fn(Vec3, Vec3) -> bool,
        ),
        read: &std::cell::Cell<Option<(Id, Arc<Fixed>)>>,
    ) -> Option<i64> {
        let kept = self.take_round.get(&activity).filter(|k| k.0 == part);
        let fixed = match kept {
            Some((_, fixed, _)) => fixed.clone(),
            None => {
                let (fixed, _) = installed(tree, &self.loads, ground, part)?;
                let fixed = Arc::new(fixed.seen_from(floor).into_owned());
                read.set(Some((part, fixed.clone())));
                fixed
            }
        };
        let gh = tree.handle(ground)?;
        let middle = sim::ground::scene::xform_to(tree, tree.handle(plan)?, gh)
            .ok()?
            .pos;
        let off =
            |across: i64| ends(across).map_or(0, |(f, k)| apart(f, middle) + apart(k, middle));
        let clear = |across: i64| {
            ends(across).filter(|(f, k)| {
                let at = ([f.x, f.z], [k.x, k.z]);
                sim::activity::carry::turn::stands_clear(load, &fixed, at)
            })
        };
        let least = (0..=5)
            .flat_map(|k: i64| {
                let (a, b) = (k * 100_000, -k * 100_000);
                if off(a) >= off(b) { [a, b] } else { [b, a] }
            })
            .find(|across| clear(*across).is_some())?;
        let mut near = (0..=8).flat_map(|k: i64| [least + k * 50_000, least - k * 50_000]);
        let there = |across: &i64| clear(*across).is_some_and(|(f, k)| stood(f, k));
        Some(near.find(there).unwrap_or(least))
    }

    fn take_work(
        &self,
        tree: &Tree,
        (b, now): (&crate::bodies::Bodies, Micros),
        (activity, plan): (Id, Id),
        kind: &Name,
        (members, free): (&[Member], &[&Member]),
        read: &std::cell::Cell<Option<(Id, Arc<Fixed>)>>,
    ) -> R<Work> {
        let c = &b.runner.controller;
        let missing = || refusal("member.crew-missing", "waiting for the required members");
        let roles = &self
            .kinds
            .iter()
            .find(|k| &k.name == kind)
            .ok_or_else(missing)?
            .roles;
        // By how many they are: one who left may have joined in any place, and the others go on in theirs. Whether they
        // are enough for a part, each part says.
        let least: usize = roles.iter().map(|r| r.least).sum();
        if members.len() < least {
            let more = least - members.len();
            return Err(refusal(
                CREW_MISSING,
                format!(
                    "{least} take it apart together, {} here; next: {more} more join",
                    members.len()
                ),
            ));
        }
        // #9142: the plan's own ground while one of them stands there or on the build, all of them maybe: from there
        // they are asked down.
        let site = tree.handle(plan).and_then(|h| tree.node(h)?.parent());
        let on = |m: &Member| stands(c, m.body).map(|(on, _)| on);
        let all = || free.iter().copied().chain(members);
        let there = |site: Id, on: Id| on == site || on_build(tree, plan, on);
        let below = site.filter(|site| all().any(|m| on(m).is_ok_and(|on| there(*site, on))));
        let one = free.first().copied().or(members.first());
        let ground = match below {
            Some(site) => site,
            None => on(one.ok_or_else(missing)?)?,
        };
        // The wait is read on the parent. Check everyone who could read it before naming
        // the plan or a part, including the case where a standing part needs holders.
        let visible = |part| {
            if members
                .iter()
                .any(|m| replica::who_may::private_to(tree, part, m.soul).is_some())
            {
                Err(refusal("object.private", ""))
            } else {
                Ok(())
            }
        };
        visible(plan)?;
        let unread = || refusal("member.plan-unread", show(plan));
        let gh = tree.handle(ground).ok_or_else(missing)?;
        let asm = self
            .asm
            .as_ref()
            .ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let keeps = asm.structure().keeps(tree, plan).ok_or_else(unread)?;
        let claims: BTreeSet<_> = self
            .activities
            .ids()
            .into_iter()
            .filter(|&a| member_parent(tree, a).is_some())
            .filter_map(|a| named_load(tree, a))
            .collect();
        let strangers: Vec<(Vec3, replica::kinds::sizes::Size)> = (c.bodies())
            .filter(|m| m.pose.frame.node == ground && m.linear == Vec3::ZERO)
            .filter(|m| !members.iter().any(|o| o.body == m.id))
            .map(|m| (m.pose.position, body_class(c, m.id)))
            .collect();
        let filled = || keeps.keys().copied();
        let of = (activity, plan, ground);
        let mut stays = self.stays_for(tree, c, of, filled(), &BTreeMap::new());
        // #11082: what somebody who keeps their place is in the way of, each with who that is; and what stays because of
        // them besides.
        let blocks = std::cell::RefCell::new(BTreeMap::new());
        let waits_too = std::cell::RefCell::new(BTreeSet::new());
        // Whether nothing else is left than to go where one has no place, and whether somebody from outside is waited for.
        let (last_resort, waits_for_one) =
            (std::cell::Cell::new(false), std::cell::Cell::new(false));
        let consider = |stays: &BTreeMap<u64, Refusal>, slot: u64| -> R<Work> {
            let part = crate::assembly::in_slot(tree, plan, slot).ok_or_else(unread)?;
            visible(part)?;
            let ph = tree.handle(part).ok_or_else(unread)?;
            let n = tree.node(ph).ok_or_else(unread)?;
            if claims.contains(&part) {
                return Err(refusal("member.part-assigned", show(part)));
            }
            let load = self
                .loads
                .get(plain(n.kind().as_str()))
                .ok_or_else(|| refusal("member.part-not-carried", show(part)))?;
            if !sim::activity::carry::origin(tree, part)
                .is_some_and(|o| o.frame.node == ground && o.frame.slot.is_none())
            {
                return Err(refusal(
                    "member.origin-missing",
                    format!("{} has no place on this ground it lay at", show(part)),
                ));
            }
            // #11082: taken from under nobody who is up there. Said before a crew goes there: it takes another meanwhile.
            if let Some(why) = stays.get(&slot) {
                return Err(why.clone());
            }
            if asm.structure().stands(n.kind().as_str()) {
                return self.stand_down_stations(
                    tree,
                    c,
                    (activity, plan),
                    (ground, part, slot),
                    free,
                );
            }
            let above = self.needs_floor_of(tree, (plan, ground), slot, (&keeps, stays));
            if let Some(above) = above {
                if stays.contains_key(&above) {
                    waits_too.borrow_mut().insert(slot);
                }
                return Err(refusal(
                    "member.floor-needed",
                    format!(
                        "place {slot} holds the floor that place {above} above it is taken out from"
                    ),
                ));
            }
            // #11082: nor before one higher up that would have to hold the build up without it.
            if let Some(above) = self.held_by_one_above(tree, (plan, ground), slot, &keeps) {
                if stays.contains_key(&above) {
                    waits_too.borrow_mut().insert(slot);
                }
                return Err(refusal(
                    "member.brace-needed",
                    format!("without place {slot}, place {above} above it could not come out"),
                ));
            }
            // #9142: one that nobody reaches from the ground is handed down to them from a floor of the build. With too
            // few to do it, as if one of them were as many as it takes: how many that is gets said, as a build says it.
            let least = members.iter().map(|m| m.body);
            let least = least.min_by_key(|m| (hand_up::is_short(b, *m), hand_up::frame_of(c, *m)));
            let most = 2 + hand_up::MOST_ABOVE;
            let who = free.iter().map(|m| m.body);
            let who: Vec<Id> = who
                .chain(std::iter::repeat_n(least, most).flatten())
                .take(most.max(free.len()))
                .collect();
            if load.crew == 2
                && let Some(goes) = self.handed_down(tree, b, (plan, slot), part, (2, &who))
            {
                // #11082: whoever comes down goes first: at the ladder's head the builders would shut each other's way.
                if let Some(who) = self.comes_down(tree, b, of) {
                    let said = |shown: String| {
                        let part = show(part);
                        format!(
                            "{shown} comes down first, then those who hand {part} down go up. The builders have nothing to do for this."
                        )
                    };
                    let name = "member.lets-pass";
                    let why = crate::assembly::in_the_way(name, tree, &self.closed, who, said);
                    return Err(why.refusal);
                }
                let count = self.hand_ups.get(&activity).map(hand_up::Planned::count);
                if let Some(planned) = self.hand_ups.get(&activity)
                    && let Some(who) = count.and_then(|n| who.get(..n))
                    && let Some(places) = planned.places((part, slot), (tree, ground), who)
                {
                    return Ok((Some((part, slot)), places));
                }
                // Where its crew stands with it in hand, as one that hands it up does: nearer than for one that lies.
                let crew = crew_of(self.entries.get(plain(goes.kind())))?;
                let [[back, _], [front, _]] = carry_places(load, crew.as_ref())?;
                let ends = (2, [front, back]);
                let got =
                    self.hand_down((tree, b), (plan, slot), &goes, ends, (&who, members), now);
                let places = got.map_err(|in_way| match in_way {
                    Some(who) => {
                        if self.asked_aside.keeps_there(activity, who, now) {
                            blocks.borrow_mut().insert(slot, who);
                        }
                        let said = |shown: String| {
                            let part = show(part);
                            let told = self.asked_aside.told(activity, who, &shown);
                            format!(
                                "{shown} stands where {part} would be handed down from.{told} Next, {shown} makes room."
                            )
                        };
                        let name = "member.part-blocked";
                        crate::assembly::in_the_way(name, tree, &self.closed, who, said).refusal
                    }
                    None => refusal(
                        NOBODY_REACHES,
                        format!(
                            "nobody on the ground reaches {} in its place, and no place on the floors here serves to \
                             hand it down from",
                            show(part)
                        ),
                    ),
                })?;
                if places.len() > free.len() {
                    self.hand_up_plans.takes_more();
                    return Err(too_few_free(part, places.len() as u64, free.len()));
                }
                return Ok((Some((part, slot)), places));
            }
            let hands = free
                .get(..load.crew as usize)
                .ok_or_else(|| too_few_free(part, load.crew, free.len()))?;
            if hands.len() != 2 {
                return Err(refusal(
                    "member.part-by-more",
                    format!(
                        "{} is carried by {}: not taken down yet",
                        show(part),
                        hands.len()
                    ),
                ));
            }
            self.reached(tree, b, (plan, slot, part), hands.len(), (members, free))
                .map_err(|said| said.refusal)?;
            let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| unread())?;
            // #11082: it comes straight down, over nobody. In its crew's hands it would hang there; in its place it is held.
            if let Some(who) = self.stands_beneath(c, (activity, ground), load, &world) {
                if self.asked_aside.keeps_there(activity, who, now) {
                    waits_too.borrow_mut().insert(slot);
                }
                let said = |shown: String| {
                    let (part, told) = (show(part), self.asked_aside.told(activity, who, &shown));
                    format!(
                        "{part} stays while {shown} stands where it comes down.{told} Next, {shown} steps aside."
                    )
                };
                let why = crate::assembly::in_the_way(STOOD_UNDER, tree, &self.closed, who, said);
                return Err(why.refusal);
            }
            let center = world.point(load.middle).map_err(|_| invalid_station())?;
            let Some(axis) = load.lies_along(world.rot)? else {
                return Err(invalid_station());
            };
            let [back, front] = load.places();
            // Where a member that holds a part stands too near a place, nobody else stands there.
            let clear = |m: &Member, p: Vec3| {
                let size = body_class(c, m.body);
                members
                    .iter()
                    .filter(|o| self.activities.holder(o.body).is_some())
                    .all(|o| {
                        stands(c, o.body).is_ok_and(|(g, at)| {
                            g != ground
                                || apart(at, p) >= size.apart_mm(body_class(c, o.body)) * 1000
                        })
                    })
            };
            let at = |along: i64, across: i64, y: i64| {
                let [x, z] = Load::stand_at([center.x, center.z], axis, [along, across]);
                Vec3::new(x, y, z)
            };
            // Never beyond a grip's reach of its own grip on the plan, as a take asks.
            let reaches =
                |grip: i64, p: Vec3| apart(at(grip, 0, p.y), p) <= sim::activity::carry::GRIP_REACH;
            // #11082: nor where anybody outside the build does, as long as there is a place where they still reach their grips
            // wherever by it their walks end. With none they go to the one that is taken, and say who is there.
            let surely = |grip: i64, p: Vec3| {
                let ends = apart(at(grip, 0, p.y), p) + skills::route::AT_SPOT;
                ends <= sim::activity::carry::GRIP_REACH
            };
            let free = |m: &Member, grip: i64, p: Vec3, all: bool| {
                let size = body_class(c, m.body);
                let room = |o: &(Vec3, replica::kinds::sizes::Size)| size.apart_mm(o.1) * 1000;
                let beside = || strangers.iter().all(|o| apart(o.0, p) >= room(o));
                clear(m, p)
                    && match all {
                        true => beside() && surely(grip, p),
                        false => reaches(grip, p),
                    }
            };
            let ends = [(front, load.grips[1]), (back, load.grips[0])];
            // #9142: one who is up on the build still, or on its ladder, is led down to its place.
            let feet_of = |m: &Member| -> R<Vec3> {
                match stands(c, m.body) {
                    Ok((floor, feet)) if floor == ground => Ok(feet),
                    Ok((floor, _)) if !on_build(tree, plan, floor) => Err(missing()),
                    Err(r) if !c.carried(m.body) => Err(r),
                    _ => {
                        let at = tree.handle(plan).and_then(|h| tree.node(h)?.place());
                        let level = at.ok_or_else(unread)?.position.y;
                        Ok(Vec3::new(center.x, level, center.z))
                    }
                }
            };
            let level = feet_of(hands[0])?.y;
            let both = |across: i64, all: bool| {
                let [f, k] = [0, 1].map(|i| {
                    let (along, grip) = ends[i];
                    let p = at(along, across, level);
                    free(hands[i], grip, p, all).then_some(p)
                });
                f.zip(k)
            };
            // #11082: whether one can stand there: a walk to any other place ends beside it, out of reach.
            let spot = |k: usize, p: Vec3| {
                let spot = |o| b.town.walk_spot(o, ground, p);
                surely(ends[k].1, p)
                    && c.body(hands[k].body).is_none_or(|o| {
                        spot(o).is_some_and(|q| apart(p, q) <= skills::route::AT_SPOT)
                    })
            };
            // Whether a walk there ends within reach of its grip, wherever by it that is.
            let arrives = |k: usize, p: Vec3| {
                let spot = |o| b.town.walk_spot(o, ground, p);
                let grip = at(ends[k].1, 0, p.y);
                let near = |q: Vec3| apart(grip, q) <= sim::activity::carry::GRIP_REACH;
                (c.body(hands[k].body)).is_none_or(|o| spot(o).is_some_and(near))
            };
            let side = |all: bool| {
                self.take_side(
                    tree,
                    (activity, plan),
                    (ground, part, level),
                    load,
                    (
                        |across| {
                            both(across, all).filter(|(f, k)| arrives(0, *f) && arrives(1, *k))
                        },
                        |f, k| spot(0, f) && spot(1, k),
                    ),
                    read,
                )
            };
            // Beside whoever stands there only where both can: a walk to any other place there ends out of reach.
            let both_stand = |across: &i64| {
                let ends = both(*across, true);
                ends.is_some_and(|(f, k)| spot(0, f) && spot(1, k))
            };
            let side = side(true).filter(both_stand).or_else(|| side(false));
            let places = (0..)
                .zip(hands)
                .zip(ends)
                .map(|((i, m), (along, grip))| {
                    let feet = feet_of(m)?;
                    // At its end on the part's own line, or both as far beside it; where neither will do, each at the
                    // nearest place across the line that is clear of who holds a part, within a step.
                    let across = |across: i64| at(along, across, feet.y);
                    let own = across(0);
                    let beside = |all: bool| {
                        let steps = (1..=5).flat_map(|k| [k * 100_000, -k * 100_000]);
                        let shut = !free(m, grip, own, all);
                        let ends = |p: &Vec3| if all { spot(i, *p) } else { arrives(i, *p) };
                        let stands = |p: &Vec3| free(m, grip, *p, all) && ends(p);
                        (steps.map(across)).find(|p| shut && stands(p))
                    };
                    // #11082: where one who holds a part stands on it, or the ground has no place there, nobody goes while
                    // there is another part to take, or somebody from outside to wait for.
                    let may = |p: &Vec3| last_resort.get() || clear(m, *p) && arrives(i, *p);
                    let there = || Some(own).filter(may);
                    let point = match side {
                        Some(side) => Some(across(side)),
                        None => (beside(true).or_else(|| beside(false))).or_else(there),
                    };
                    let point = point.ok_or_else(|| {
                        let (who, part) = (show(m.body), show(part));
                        refusal(
                            NO_PLACE_BESIDE,
                            format!(
                                "{who} has no place on the ground within reach of its end of {part}"
                            ),
                        )
                    })?;
                    check_delta(feet, point)?;
                    let face =
                        sim::activity::carry::yaw_toward([center.x - point.x, center.z - point.z])?;
                    Ok((ground, point, face))
                })
                .collect::<R<_>>()?;
            Ok((Some((part, slot)), places))
        };
        // #11082: a part whose working place somebody keeps a member off is left for another one while they stand there.
        let kept_from = |work: &Work| {
            let off = self.stations_off.get(&activity)?;
            (free.iter().zip(&work.1)).find_map(|(m, (node, at, _))| {
                let here = |s: &&StationOff| {
                    (s.node, s.at) == (*node, *at)
                        && s.kept.by.is_some_and(|w| !w.member)
                        && s.shuts(Some(m.body))
                        && !s.kept.due(now)
                };
                Some(off.iter().find(here)?.said.clone())
            })
        };
        let consider = |stays: &BTreeMap<u64, Refusal>, slot: u64| -> R<Work> {
            // #11082: and one that a crew was refused for a minute.
            if let Some(left) = self
                .takes_left
                .get(&(plan, slot))
                .filter(|l| l.up.is_none())
            {
                return Err(left.why.clone());
            }
            let work = consider(stays, slot)?;
            match kept_from(&work) {
                Some(said) => {
                    waits_for_one.set(true);
                    Err(said)
                }
                None => Ok(work),
            }
        };
        // While somebody who holds a part waits to leave, only that part comes out, and first what hangs in it.
        let only = self.goes_on_with(activity);
        // #11082: once more where somebody keeps a place that a part is handed down from: it stays like what they stand
        // on, with all that bears it, and the rest goes on without it.
        let mut again = false;
        let waiting = loop {
            let (mut waiting, mut no_place) = (None, false);
            waits_too.take();
            for (&slot, kept) in keeps.iter().rev() {
                if kept.is_empty() && only.is_none_or(|o| o.contains(&slot)) {
                    match consider(&stays, slot) {
                        Ok(job) => return Ok(job),
                        Err(r) => {
                            no_place |= r.name == NO_PLACE_BESIDE;
                            waiting.get_or_insert(r);
                        }
                    }
                }
            }
            let kept = blocks.take();
            if again || kept.is_empty() {
                if no_place && !waits_for_one.get() && !last_resort.replace(true) {
                    continue;
                }
                break waiting;
            }
            again = true;
            stays = self.stays_for(tree, c, of, filled(), &kept);
        };
        let waits_too = waits_too.take();
        // #11082: where all that could come out stays for somebody up there, a standing part that holds none of it up is
        // held all the same, so that what braces it comes out, and then it does.
        let all_stay = waiting.is_some()
            && only.is_none()
            && (keeps.iter()).all(|(slot, kept)| {
                !kept.is_empty() || stays.contains_key(slot) || waits_too.contains(slot)
            });
        let (slot, kept) = match (&waiting, keeps.iter().next_back()) {
            (Some(r), _) if !all_stay => return Err(r.clone()),
            (_, None) => return Ok((None, vec![])),
            (_, Some(last)) => last,
        };
        // Every filled place keeps another up: a part that stands and is held by fewer than hold it gets its holders,
        // two of the free members beside it, one at each end of it. Held, it no longer needs the parts that brace it.
        let kept_up = || {
            refusal(
                "member.part-kept",
                format!("place {slot} keeps {kept:?} up"),
            )
        };
        for (&slot, holds_up) in keeps.iter().rev() {
            if stays.contains_key(&slot) || holds_up.iter().any(|k| stays.contains_key(k)) {
                continue;
            }
            let Some(part) = crate::assembly::in_slot(tree, plan, slot) else {
                continue;
            };
            let Some(n) = tree.handle(part).and_then(|h| tree.node(h)) else {
                continue;
            };
            let k = n.kind().as_str();
            if !asm.structure().stands(k) {
                continue;
            }
            visible(part)?;
            let (held, formed) = self.member_holders(tree, activity, part);
            if held >= self.hold_count(k) {
                continue;
            }
            if formed {
                return Err(refusal(
                    "member.holder-missing",
                    format!("{} is held by {held}", show(part)),
                ));
            }
            let hands = free.get(..2).ok_or_else(missing)?;
            let places = self.holder_places(tree, c, (ground, plan), (part, slot), hands, None)?;
            return Ok((Some((part, slot)), places));
        }
        Err(waiting.unwrap_or_else(kept_up))
    }

    /// #11082: the first place of `keeps` higher up than `slot` whose part would have to hold the build up for good once
    /// the part in `slot` is out: it comes out first, with all that it holds.
    fn held_by_one_above(
        &self,
        tree: &Tree,
        (plan, ground): (Id, Id),
        slot: u64,
        keeps: &BTreeMap<u64, Vec<u64>>,
    ) -> Option<u64> {
        let gh = tree.handle(ground)?;
        let height = |k: u64| {
            let h = tree.handle(crate::assembly::in_slot(tree, plan, k)?)?;
            Some(sim::ground::scene::xform_to(tree, h, gh).ok()?.pos.y)
        };
        let from = height(slot)? + sim::ground::STEP * 1000;
        let mut above: Vec<(i64, u64)> = (keeps.keys())
            .filter_map(|k| Some((height(*k)?, *k)))
            .filter(|(y, _)| *y > from)
            .collect();
        above.sort_unstable_by(|a, b| b.cmp(a));
        let above: Vec<u64> = above.into_iter().map(|(_, k)| k).collect();
        let structure = self.asm.as_ref()?.structure();
        structure.leaves_to(tree, plan, slot, &above)
    }

    /// #9142: a filled place of `keeps` above the floors that the part in place `slot` holds: while there is one, that
    /// part stays, for what is above is taken out from there. By the underside: what goes past a floor from below it is
    /// not above it. #11082: nor does it wait for one that `stays` for somebody, and lies over another floor and not over
    /// this one: it comes out from that one once they have gone.
    fn needs_floor_of(
        &self,
        tree: &Tree,
        (plan, ground): (Id, Id),
        slot: u64,
        (keeps, stays): (&BTreeMap<u64, Vec<u64>>, &BTreeMap<u64, Refusal>),
    ) -> Option<u64> {
        let part = crate::assembly::in_slot(tree, plan, slot)?;
        let floors = sim::ground::scene::floors_held(tree, part, ground);
        let low = floors.iter().map(|f| f.y).min()?;
        let gh = tree.handle(ground)?;
        let elsewhere = |k: u64| {
            let h = tree.handle(crate::assembly::in_slot(tree, plan, k)?)?;
            let load = self.loads.get(plain(tree.node(h)?.kind().as_str()))?;
            let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
            let ([a, z], _) = middle_of_lay(&own_outline(load, &x)?);
            let along = |n: i64| [a.x + (z.x - a.x) / 10 * n, a.z + (z.z - a.z) / 10 * n];
            let over = |floors: &[sim::ground::scene::Surface]| {
                (floors.iter().filter(|f| f.y < x.pos.y)).any(|f| {
                    let on = |[px, pz]: [i64; 2]| Vec3::new(px, f.y, pz);
                    let mut points = (0..=10).map(|n| on(along(n)));
                    points.any(|p| sim::ground::scene::stood_on(std::slice::from_ref(f), p, 0))
                })
            };
            let others = keeps.keys().filter(|o| **o != slot && **o != k);
            let mut others = others.filter_map(|o| crate::assembly::in_slot(tree, plan, *o));
            let floors_of = |id: Id| sim::ground::scene::floors_held(tree, id, ground);
            Some(!over(&floors) && others.any(|id| over(&floors_of(id))))
        };
        keeps.keys().copied().filter(|k| *k != slot).find(|k| {
            let under = || {
                let h = tree.handle(crate::assembly::in_slot(tree, plan, *k)?)?;
                let load = self.loads.get(plain(tree.node(h)?.kind().as_str()))?;
                let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
                let half = load.half;
                let sides = [
                    Vec3::new(half.x, 0, 0),
                    Vec3::new(0, half.y, 0),
                    Vec3::new(0, 0, half.z),
                ];
                let mut low = x.point(load.middle).ok()?.y;
                for side in sides {
                    low -= x.rot.rotate(side).ok()?.y.abs();
                }
                Some(low)
            };
            under().is_some_and(|y| y > low + sim::ground::STEP * 1000)
                && !(stays.contains_key(k) && elsewhere(*k).unwrap_or(false))
        })
    }

    /// Where `hands` stand on `ground` to hold `part`, standing in place `slot` of `plan`: one at each end of it, or
    /// with one end held already (`held`, the sign of that end along the part's own x) at the other alone.
    pub(super) fn holder_places(
        &self,
        tree: &Tree,
        c: &Controller,
        (ground, plan): (Id, Id),
        (part, slot): (Id, u64),
        hands: &[&Member],
        held: Option<i64>,
    ) -> R<Vec<(Id, Vec3, Quat)>> {
        let missing = || refusal("member.crew-missing", "waiting for the required members");
        let unread = || refusal("member.plan-unread", show(plan));
        let asm = self
            .asm
            .as_ref()
            .ok_or_else(|| refusal("seating-off", "no part rule"))?;
        let gh = tree.handle(ground).ok_or_else(missing)?;
        let ph = tree.handle(part).ok_or_else(unread)?;
        let node = tree.node(ph).ok_or_else(unread)?;
        let k = node.kind().as_str();
        let half = self.loads.get(plain(k)).ok_or_else(unread)?.half;
        let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| unread())?;
        let plan_h = tree.handle(plan).ok_or_else(unread)?;
        let plan_node = tree.node(plan_h).ok_or_else(unread)?;
        let pk = plan_node.kind().as_str();
        let interchangeable = self.hold_count(k) == 1
            && asm.symmetric.contains(plain(k))
            && self
                .entries
                .get(plain(k))
                .is_some_and(|e| e.get("crew").and_then(|c| c.get("hold_mm")).is_none())
            && self
                .entries
                .get(plain(pk))
                .and_then(|e| e.get("slots"))
                .and_then(Json::obj)
                .and_then(|s| s.get(usize::try_from(slot.checked_sub(1)?).ok()?))
                .is_some_and(|(_, entry)| entry.get("approach_mdeg").is_none());
        let ends = match held {
            Some(side) => vec![-side],
            None if interchangeable => {
                let turn = crate::assembly::slot_turn(&asm.slot_turns, pk, slot)?;
                let part = sim::ground::scene::xform_to(tree, ph, plan_h).map_err(|_| unread())?;
                holder_ends(interchangeable, turn, part.rot).to_vec()
            }
            None => vec![-1, 1],
        };
        hands
            .iter()
            .zip(ends)
            .map(|(m, side)| {
                let (floor, feet) = stands(c, m.body)?;
                if floor != ground {
                    return Err(missing());
                }
                let hands = grips::HOLD_HANDS.map(|y| Vec3::new(side * half.x, y, 0));
                let hold = grips::Hold {
                    body: m.body,
                    grip: String::new(),
                    at: hands[0],
                    hands,
                };
                let p = grips::stance_for(&hold, body_class(c, m.body))
                    .and_then(|(at, _)| world.point(at).ok())
                    .ok_or_else(invalid_station)?;
                let point = Vec3::new(p.x, feet.y, p.z);
                check_delta(feet, point)?;
                let face = sim::activity::carry::yaw_toward([
                    world.pos.x - point.x,
                    world.pos.z - point.z,
                ])?;
                Ok((ground, point, face))
            })
            .collect()
    }

    /// How many take `part`, which stands, out of its place: as many as its entry says turn it, else carry it.
    fn standing_crew(&self, tree: &Tree, part: Id) -> Option<usize> {
        let node = tree.node(tree.handle(part)?)?;
        let kind = plain(node.kind().as_str());
        Some(match self.raise_specs.get(kind) {
            Some(spec) => (spec.crew as usize).max(2),
            None => self.loads.get(kind)?.crew as usize,
        })
    }

    /// #7794: the crew of take-apart `activity` formed on `part`, and the hands it has on it.
    pub(super) fn holding_crew(
        &self,
        tree: &Tree,
        activity: Id,
        part: Id,
    ) -> Option<(Id, Vec<grips::Hold>)> {
        self.activities.ids().into_iter().find_map(|a| {
            let on = tree.node(tree.handle(a)?)?.parent();
            if member_parent(tree, a) != Some(activity) || on != Some(part) {
                return None;
            }
            let held = holds_on(tree, a).filter(|h| h.load == part && h.phase == grips::HELD);
            Some((a, held.map_or(vec![], |h| h.holds)))
        })
    }

    /// #7794: `part` stands in place `slot` and keeps no other up any more: those who hold it take it out. Two take
    /// hold of one nobody holds; one held by too few to turn it (or to carry it, where nothing turns it) is given
    /// another at its other end, and then as many more as turn it (#9142); held by enough, no place is asked and it is
    /// their work.
    fn stand_down_stations(
        &self,
        tree: &Tree,
        c: &Controller,
        (activity, plan): (Id, Id),
        (ground, part, slot): (Id, Id, u64),
        free: &[&Member],
    ) -> R<Work> {
        let needs = self.standing_crew(tree, part).ok_or_else(invalid_station)?;
        let node = tree.handle(part).and_then(|h| tree.node(h));
        let turned = |k: &str| self.raise_specs.contains_key(plain(k));
        if needs > 2 && !node.is_some_and(|n| turned(n.kind().as_str())) {
            let part = show(part);
            return Err(refusal(
                "member.part-by-more",
                format!(
                    "{part} is carried out standing by {needs}, and nothing says where each holds it"
                ),
            ));
        }
        let formed = self.holding_crew(tree, activity, part);
        let joined = (formed.as_ref())
            .and_then(|(crew, _)| self.activities.members(*crew))
            .map_or(0, <[Member]>::len);
        if let Some((_, holds)) = &formed {
            // #9142: of a larger crew, two hold it up. One more who stopped short of its hold is of the crew all the
            // same: the lowering walks it to its very place ([`Engine::member_lays_down`]).
            if holds.is_empty() || holds.len() < joined.min(2) {
                return Err(refusal(
                    "member.holder-missing",
                    format!("{} is held by {} of {joined}", show(part), holds.len()),
                ));
            }
            if joined >= needs {
                return Ok((Some((part, slot)), vec![]));
            }
        }
        // #9142: nobody takes hold before there are enough to take it down, so nobody is left holding for want of others.
        let least = match &formed {
            None => needs.max(2),
            Some(_) => needs - joined,
        };
        let Some(hands) = free.get(..least) else {
            if formed.is_none() {
                return Err(too_few_free(part, least as u64, free.len()));
            }
            let (part, with, more) = (show(part), free.len(), least - free.len());
            return Err(refusal(
                CREW_MISSING,
                format!(
                    "{part} is taken down by {needs} together, {joined} have hold of it and {with} more have free hands; next: {more} more join, or who holds it leaves"
                ),
            ));
        };
        let at = (ground, plan);
        let places = match &formed {
            None => self.holder_places(tree, c, at, (part, slot), &hands[..2], None)?,
            Some((_, holds)) if joined == 1 => {
                let side = Some(holds[0].hands[0].x.signum());
                self.holder_places(tree, c, at, (part, slot), &hands[..1], side)?
            }
            Some((crew, holds)) => {
                self.beside_holders(tree, c, at, (part, slot), (*crew, holds), hands)?
            }
        };
        Ok((Some((part, slot)), places))
    }

    /// #11082: whether `part` stays in its place in `plan` for now ([`Engine::tried_where_it_is`]).
    pub(super) fn left_there(&self, tree: &Tree, plan: Id, part: Id) -> bool {
        let mut left = self.takes_left.range((plan, 0)..=(plan, u64::MAX));
        left.any(|(&(_, slot), _)| crate::assembly::in_slot(tree, plan, slot) == Some(part))
    }

    /// #9142: whether crew `crew` of a take-apart is at work on a part that still stands in its place in `plan`, with
    /// fewer than take it down: one of them has gone from the world. A leave takes the work off the crew by itself.
    pub(super) fn too_few_left(&self, tree: &Tree, plan: Id, crew: Id, part: Id) -> bool {
        let node = tree.handle(part).and_then(|h| tree.node(h));
        let stands = node.is_some_and(|n| n.parent() == Some(plan) && n.slot().is_some());
        let left = self.activities.members(crew).map_or(0, <[Member]>::len);
        stands
            && self.part_stands(tree, part)
            && !self.raising.contains_key(&crew)
            && holds_on(tree, crew).is_some_and(|h| h.load == part && h.phase == grips::HELD)
            && self.standing_crew(tree, part).is_some_and(|n| left < n)
    }

    /// #9142: which way standing `part`, in place `slot` of `plan`, is laid down first: toward where it lay when it was
    /// stood up there, on the plan, with how it is turned.
    pub(super) fn down_way(
        &self,
        tree: &Tree,
        ground: Id,
        (plan, slot): (Id, u64),
        part: Id,
    ) -> R<(Spec, [i64; 2])> {
        let node = tree.handle(part).and_then(|h| tree.node(h));
        let node = node.ok_or_else(invalid_station)?;
        let kind = plain(node.kind().as_str());
        let spec = *self.raise_specs.get(kind).ok_or_else(invalid_station)?;
        let load = self.loads.get(kind).ok_or_else(invalid_station)?;
        let ((_, lie), ..) = self.member_raise_lay(tree, ground, (plan, slot), kind, spec, load)?;
        let top = lie
            .rotate(Vec3::new(0, 1_000_000, 0))
            .map_err(|_| invalid_station())?;
        Ok((spec, [top.x, top.z]))
    }

    /// #9142: where the members `hands` stand who come to a crew that has hold of standing `part` with `holds` and is
    /// fewer than turn it: at the places nobody of it has yet of those it is laid down from ([`raise::down_stations`]),
    /// as near its ends as its holders stand. Where two of those places are too near each other for two who walk there
    /// at once, only the first comes now, to the one nearest the end, and the next once that one has hold of the part.
    fn beside_holders(
        &self,
        tree: &Tree,
        c: &Controller,
        (ground, plan): (Id, Id),
        (part, slot): (Id, u64),
        (crew, holds): (Id, &[grips::Hold]),
        hands: &[&Member],
    ) -> R<Vec<(Id, Vec3, Quat)>> {
        let (gh, ph) = (tree.handle(ground))
            .zip(tree.handle(part))
            .ok_or_else(invalid_station)?;
        let world = sim::ground::scene::xform_to(tree, ph, gh).map_err(|_| invalid_station())?;
        let (spec, [x, z]) = self.down_way(tree, ground, (plan, slot), part)?;
        let toward = match self.lay_tries.get(&crew).is_some_and(|t| t.other_way) {
            true => [-x, -z],
            false => [x, z],
        };
        let takers = who_takes(holds, self.activities.members(crew).unwrap_or(&[]), hands);
        let mut who = Vec::new();
        for (body, holds) in takers {
            let (floor, feet) = stands(c, body)?;
            if floor != ground {
                return Err(refusal(
                    "member.crew-missing",
                    "waiting for the required members",
                ));
            }
            check_delta(feet, world.pos)?;
            who.push((body_class(c, body), feet, holds));
        }
        let node = tree.node(ph).ok_or_else(invalid_station)?;
        let grips = self.grips.get(plain(node.kind().as_str()));
        let stations = raise::down_stations(
            (spec, grips.map_or(&[][..], Vec::as_slice)),
            (part, world.pos, world.rot),
            toward,
            &who,
        )?;
        // Each of `hands`, in their order: its place, how far that is from the part's own line, and its size.
        let mut to = Vec::new();
        let held = held_from(world, &spec, &stations, |k| who[k].0).ok_or_else(invalid_station)?;
        for (k, &(size, feet, _)) in who.iter().enumerate().skip(who.len() - hands.len()) {
            let station = held.iter().find(|s| s.0 == k);
            let &(_, own, p) = station.ok_or_else(invalid_station)?;
            let point = Vec3::new(p.x, feet.y, p.z);
            check_delta(feet, point)?;
            let face =
                sim::activity::carry::yaw_toward([world.pos.x - point.x, world.pos.z - point.z])?;
            to.push((own.z.abs(), size, (ground, point, face)));
        }
        let near = |i: usize, j: usize| {
            let ((_, a, (_, p, _)), (_, b, (_, q, _))) = (&to[i], &to[j]);
            apart(*p, *q) < sim::spots::still_room(*a, *b, false)
        };
        if (0..to.len()).any(|i| (0..i).any(|j| near(i, j))) {
            let first = to.iter().min_by_key(|t| t.0);
            return Ok(first.map(|t| t.2).into_iter().collect());
        }
        Ok(to.into_iter().map(|t| t.2).collect())
    }

    /// #7794: the free members `hands`, at their places beside standing `part`, join crew `crew` that holds it, as
    /// they would ask it themselves; none left to join, the part is named as that crew's work.
    pub(super) fn fill_crew(
        &mut self,
        tree: &mut Tree,
        b: &mut crate::bodies::Bodies,
        (crew, part): (Id, Id),
        hands: &[Member],
        now: Micros,
    ) -> R<()> {
        if hands.is_empty() {
            let part = Value::Array(vec![part.to_value()]);
            self.set_goal(tree, now, crew, vec![(sim::activity::carry::F_LOAD, part)])?;
            self.collect(None);
            return Ok(());
        }
        let revision = tree
            .handle(crew)
            .and_then(|h| tree.node(h))
            .and_then(|n| {
                self.kinds
                    .iter()
                    .find(|k| k.name.as_str() == n.kind().as_str())
            })
            .ok_or_else(|| refusal("activity-kind-unknown", show(crew)))?
            .revision;
        let any = Name::new(replica::activity::ANY).expect("any role");
        let ask = |m: &Member| Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        };
        let mut tr = tree.frozen();
        let start = self.activities.stream.len();
        self.activities.next = tr.next();
        let (c, town) = (&mut b.runner.controller, &b.town);
        for m in hands {
            // As its first members joined it ([`Engine::start_work`]): by their joins of the build, never by an act of
            // their own on it.
            let joined = self.activities.join(
                &mut tr,
                &mut self.mint,
                c,
                ask(m),
                m.body,
                crew,
                &any,
                revision,
            );
            if let Err(r) = joined {
                self.activities.stream.truncate(start);
                self.activities.next = tree.next();
                return Err(r);
            }
        }
        let first = ask(&hands[0]);
        let by = (now, Actor::Soul(first.soul), Cause::Intent(first.intent));
        let held = self.hold_on_part(&mut tr, (&*c, town), crew, &[], true, by);
        // They are of the crew from here on, whether or not their hands are on the part yet.
        *tree = tr;
        self.collect(None);
        held
    }

    /// A rejected candidate does not hide a later supported placement. Keep the first refusal if none work, but one that
    /// `consider` says yields only while no later place has a reason other than its hands (#9983): more who join would
    /// not help that one. #9142: one that nobody reaches, or that waits for another place, gives way to any other: that is
    /// what those here can see to.
    pub(super) fn select_candidate(
        ready: &BTreeMap<u64, Vec<u64>>,
        mut consider: impl FnMut(u64, &mut bool) -> Result<Work, crate::assembly::Stated>,
    ) -> Result<Work, crate::assembly::Stated> {
        let mut waiting: Option<(crate::assembly::Stated, bool)> = None;
        for (&slot, needs) in ready {
            if needs.is_empty() {
                let mut yields = false;
                match consider(slot, &mut yields) {
                    Ok(job) => return Ok(job),
                    Err(r) => {
                        let first = match &waiting {
                            None => true,
                            Some((said, _))
                                if [NOBODY_REACHES, WAITS_FOR].contains(&said.refusal.name) =>
                            {
                                true
                            }
                            Some((_, gives)) => *gives && !yields && r.refusal.name != CREW_MISSING,
                        };
                        // #10180: of two places that wait for more members, the one that needs fewer begins first.
                        // One that waits only for members at other work needs none.
                        let more = |s: &crate::assembly::Stated| match s.tested {
                            Some(sim::activity::Tested::Members { more }) => Some(more),
                            _ => (s.refusal.name == CREW_MISSING).then_some(0),
                        };
                        if first {
                            waiting = Some((r, yields));
                        } else if let Some((said, _)) = &mut waiting
                            && (more(said).zip(more(&r))).is_some_and(|(was, now)| now < was)
                        {
                            *said = r;
                        }
                    }
                }
            }
        }
        match waiting {
            Some((r, _)) => Err(r),
            None => match ready.first_key_value() {
                Some((slot, needs)) => Err(refusal(
                    "member.support-missing",
                    format!("place {slot} waits for {needs:?}"),
                )
                .into()),
                None => Ok((None, vec![])),
            },
        }
    }
}
