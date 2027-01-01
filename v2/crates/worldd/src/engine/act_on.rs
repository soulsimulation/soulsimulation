//! One act on an activity, by its verb.

use super::*;

impl Engine {
    /// [`Engine::act`]'s steps.
    pub(super) fn act_on(
        &mut self,
        live: &Tree,
        c: &mut Controller,
        slots: &mut Slots,
        town: &sim::walk::town::Town,
        (a, near): (&Act, bool),
        now: Micros,
    ) -> R<()> {
        // #12146: the same offered back is a yes to the offer that is open already, held to all that a yes is.
        if let Some(back) = self.offered_back(a, now) {
            let r = self.act_on(live, c, slots, town, (&back.yes, near), now);
            return r.map_err(|r| back.refused(r));
        }
        // A way this act asked for, come back (a lift run again, [`Engine::way_back`]): taken here, so however the act
        // ends (refused before its way is read, say `carry-lifted`) nothing of it is kept.
        let found = self.found.remove(&a.id);
        if let Some(ask) = match a.verb {
            Verb::Steer => Some(crate::carrier::Ask::Steer),
            Verb::Land => Some(crate::carrier::Ask::Land),
            Verb::Stop => Some(crate::carrier::Ask::Stop),
            _ => None,
        } {
            if let Some(t) = a.target.filter(|t| self.is_driven(live, *t)) {
                return self.drive_act(live, c, slots, town, (a, t, ask), now);
            }
            let by = (Cause::Intent(a.id), Actor::Soul(a.soul));
            let entries = &self.entries;
            let about = crate::hulls::About { entries, town };
            let e = crate::carrier::act(
                live, about, slots, ask, a.body, a.target, &a.params, now, by,
            )
            .map_err(|r| crate::carrier::aground(live, entries, a.target, r))?;
            if let Some(t) = a.target {
                self.steered.insert(t);
            }
            self.out.push(e);
            return Ok(());
        }
        // #5521: no custom held-box kind may enter an unchecked track. Existing releases stay executable.
        if let Some(activity) = a.target
            && matches!(
                a.verb,
                Verb::Take
                    | Verb::Unseat
                    | Verb::Lift
                    | Verb::Put
                    | Verb::Turn
                    | Verb::Raise
                    | Verb::Lower
            )
            && self
                .activities
                .everyone(activity)
                .is_some_and(|ms| ms.iter().any(|m| m.body == a.body))
        {
            let held = crate::assembly::in_slot(live, activity, sim::activity::carry::SLOT);
            let part = match a.verb {
                Verb::Take | Verb::Unseat | Verb::Lift | Verb::Raise | Verb::Lower => a
                    .params
                    .get(&1)
                    .and_then(|v| read_id(v).ok())
                    .or(held)
                    .or_else(|| holds_on(live, activity).map(|h| h.load)),
                _ => held,
            };
            if let Some(part) = part.filter(|p| {
                live.handle(*p)
                    .and_then(|h| live.node(h))
                    .is_some_and(|n| self.held_boxes.contains(plain(n.kind().as_str())))
                    || crate::assembly::stored_held_box(live, *p)
            }) {
                let standing = self
                    .asm
                    .as_ref()
                    .is_some_and(|s| s.standing_release(live, activity, part))
                    .then_some(part);
                if !(a.verb == Verb::Unseat && standing.is_some()) {
                    return Err(crate::assembly::held_part_unproven(
                        live,
                        activity,
                        part,
                        held.is_some(),
                        standing,
                    ));
                }
            }
        }
        let mut tree = live.frozen();
        self.unmark(&mut tree, a, now);
        let target = |what| a.target.ok_or_else(|| refusal(what, "a target node"));
        let ask = Ask {
            soul: a.soul,
            intent: a.id,
            at: now,
        };
        self.activities.next = tree.next();
        let e = &mut self.activities;
        // Only the original parent joins may form a working crew. A new membership
        // link alone would count as support without the corresponding physical grip.
        if matches!(a.verb, Verb::Join | Verb::Accept)
            && let Some(child) = a.target
            && steps::member_parent(&tree, child).is_some()
            && !e.everyone(child).is_some_and(|ms| {
                ms.iter()
                    .any(|m| (m.soul, m.body, m.intent) == (a.soul, a.body, a.id))
            })
        {
            return Err(refusal("member.join-parent", show(child)));
        }
        match a.verb {
            Verb::Propose => {
                let kind = param_kind(&a.params, 1, "propose-needs-a-kind")?;
                let place =
                    carry_ground(&tree, &self.rules, &kind, target("propose-needs-a-place")?);
                e.propose(&mut tree, &mut self.mint, ask, &kind, place)?;
            }
            Verb::Offer => {
                let kind = param_kind(&a.params, 1, "offer-needs-a-kind")?;
                let role = param_name(&a.params, 2, "offer-needs-a-role")?;
                let asked: BTreeSet<Id> = match a.params.get(&3) {
                    Some(Value::Array(v)) => v.iter().filter_map(|x| read_id(x).ok()).collect(),
                    _ => BTreeSet::new(),
                };
                // #5434: a crew is opened by one who carries: its opener is its first carrier.
                if e.is_apart(&role) {
                    return Err(refusal(
                        "crew.opened-apart",
                        format!(
                            "{} is a role apart from the crew: one in it carries nothing and opens no crew; next: \
                             join a crew one of its carriers offered",
                            plain(role.as_str())
                        ),
                    ));
                }
                let place = carry_ground(&tree, &self.rules, &kind, target("offer-needs-a-place")?);
                // An activity its entry plays through forms on its own thing (a harvest's picks) is offered at a thing
                // of that kind: on the open ground no member would hold its role's link there, and every form refused.
                if let Some(at) = at_its_thing(&self.entries, &kind)
                    && tree
                        .handle(place)
                        .and_then(|h| tree.node(h))
                        .is_none_or(|n| plain(n.kind().as_str()) != at)
                {
                    return Err(refusal(
                        "together.at-its-thing",
                        format!(
                            "{} is played at a {at}, through its forms: offer it at one, not at {}",
                            plain(kind.as_str()),
                            show(place)
                        ),
                    ));
                }
                // A give (0.133 R4): 4 the thing the asker holds and hands over when the offer is accepted.
                let given = match a.params.get(&4) {
                    None => None,
                    Some(v) => Some(read_id(v).map_err(|_| Refusal {
                        name: "give-needs-a-thing",
                        detail: "parameter 4 is the thing given, an id".into(),
                    })?),
                };
                e.offer(
                    &mut tree,
                    &mut self.mint,
                    &mut self.due,
                    ask,
                    a.body,
                    &kind,
                    &role,
                    place,
                    asked,
                    given,
                )?;
            }
            Verb::Join => {
                // #5372: a place, or with none `souls:any`.
                let role = match a.params.get(&1) {
                    None => Name::new(replica::activity::ANY).expect("a name"),
                    Some(_) => param_name(&a.params, 1, "join-needs-a-role")?,
                };
                let revision = match a.params.get(&2) {
                    Some(Value::Uint(r)) => *r,
                    _ => 1,
                };
                let activity = target("join-needs-an-activity")?;
                // A resent join is answered from the node (#5372), before the checks below.
                let resent = e
                    .everyone(activity)
                    .is_some_and(|ms| ms.iter().any(|m| m.intent == a.id));
                // 0.135 C5: nobody joins a crew while its load is lifted; a replacement joins at a set-down. #7128:
                // nor while its lift or landing is being written, so a landing's holders are the crew it was lifted by.
                // #5434: but one of a role apart from the crew (it takes the load from another level) joins a crew
                // that is lifted: it is no carrier, and the lift's holders stay the crew it was lifted by. Not while
                // the crew's part is on a way in or back (`crew.setting-in`): who holds along that way is settled as
                // it begins.
                let stay = e.is_apart(&role);
                if !resent
                    && stay
                    && (self.set_held.contains_key(&activity)
                        || self.walk_back.iter().any(|(crew, ..)| *crew == activity))
                {
                    return Err(refusal(
                        "crew.setting-in",
                        format!(
                            "{} is setting its part in; next: join when the part is seated or back in its hands",
                            show(activity)
                        ),
                    ));
                }
                if !resent
                    && !stay
                    && carrying(
                        &self.carries,
                        &self.carry_commits,
                        &self.carry_landings,
                        activity,
                    )
                {
                    return Err(refusal("carry-lifted", show(activity)));
                }
                // #5372: anyone may join an open activity at a place or `any`, standing within its role's distance of
                // the opener, on one floor, as a dance's accept is checked. #9184: one that works on an assembly is
                // joined from near the assembly too, whichever is nearer: its opener walks about with the work.
                if let Some((opener, most)) = e.join_reach(activity, &role, now).filter(|_| !resent)
                    && opener != a.body
                {
                    // E106: one in a seat or a standing slot (a lecture's speaker at its lectern) is on the floor its
                    // seat stands on.
                    let from = join_place(&*c, &*slots, a.body);
                    let to = join_place(&*c, &*slots, opener);
                    let apart = match (to, from) {
                        // #5434: one apart from the crew stands on another level: how far it is from the opener in
                        // the opener's floor's frame, height included.
                        _ if stay => c.body(opener).zip(c.body(a.body)).and_then(|(o, m)| {
                            let ground = sim::index::place_of(o).0;
                            let (p, q) = (feet_on(&tree, ground, o)?, feet_on(&tree, ground, m)?);
                            let d = [q.x - p.x, q.y - p.y, q.z - p.z].map(i128::from);
                            Some((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).isqrt())
                        }),
                        (Some((n0, p0)), Some((n1, p1))) if n0 == n1 => Some(plan_gap(p0, p1)),
                        _ => None,
                    };
                    let far = |d: Option<i128>| d.is_none_or(|d| d > i128::from(most));
                    let site = far(apart)
                        .then(|| WorkSite::of(&tree, self.asm.as_ref(), town, activity))
                        .flatten();
                    let beside = site.as_ref().and_then(|s| s.gap(&tree, from?));
                    if far(apart) && far(beside) {
                        let gap = |d: Option<i128>| {
                            d.map_or("not on one floor".into(), |d| format!("{d} µm"))
                        };
                        let Some(site) = site else {
                            return Err(refusal(
                                "together.too-far",
                                format!(
                                    "{}: {} from its opener {}, its places are within {most} µm of it: walk over first",
                                    show(activity),
                                    gap(apart),
                                    show(opener),
                                ),
                            ));
                        };
                        let words = format!(
                            "{}: {} from {}, {} from its opener {}, joined within {most} µm of either; next: ",
                            show(activity),
                            gap(beside),
                            show(site.id),
                            gap(apart),
                            show(opener),
                        );
                        let bare = "walk nearer to it, then join again";
                        let ways = site
                            .ways((&self.rules, &self.loads), &tree)
                            .unwrap_or_default();
                        let Some(stand) = site.stand(town, c, a.body, from, most, &ways) else {
                            return Err(refusal("together.too-far", format!("{words}{bare}")));
                        };
                        let t = Told::at(
                            "together.too-far",
                            &words,
                            (stand, stand.on == town.ground),
                            ", then join again",
                            bare,
                            Some(site.id),
                        );
                        self.told = t.place;
                        return Err(t.refusal);
                    }
                }
                // #11933: one who rests where the activity's moves need its legs gets up first, as for an accept below.
                if let Some(part) = e.join_role(activity, &role, now).filter(|_| !resent)
                    && let Some(how) =
                        gets_up_for((&*c, &*slots), (&self.library, &tree), part, a.body)
                {
                    return Err(not_standing(how, false));
                }
                let joined = e.join(
                    &mut tree,
                    &mut self.mint,
                    c,
                    ask,
                    a.body,
                    activity,
                    &role,
                    revision,
                );
                // #9242: one a full build has no place for is told where to stand clear of it, when it stands where its
                // crews work.
                if let Err(r) = &joined
                    && r.name == "activity-full"
                    && let Some((site, on, at)) =
                        self.out_of_work(&tree, (&*c, town), a.body, activity)
                {
                    let stand = Stand {
                        on,
                        at: [at.x, at.y, at.z],
                        again: false,
                        carried: false,
                    };
                    let t = Told::at(
                        "activity-full",
                        &format!("{}; its crews work where you stand; next: ", r.detail),
                        (stand, on == town.ground),
                        ", clear of it",
                        "stand clear of it",
                        Some(site),
                    );
                    self.told = t.place;
                    return Err(t.refusal);
                }
                joined?;
            }
            Verb::Accept => {
                let offer = target("accept-needs-an-offer")?;
                // #12146: said by one who is in it with the asker already, or in what the asker joined instead.
                if let Some(on) = e.together_already(offer, a.body) {
                    e.say_already(&mut tree, ask, on, offer)?;
                    self.collect(Some((a.id, a.soul)));
                    return Ok(());
                }
                // 0.135 C5: nobody joins a crew's carry while its load is lifted; a replacement joins at a set-down.
                if carrying(
                    &self.carries,
                    &self.carry_commits,
                    &self.carry_landings,
                    offer,
                ) && e.offered(offer).is_some_and(|(k, _)| k.most > 2)
                {
                    return Err(refusal("carry-lifted", show(offer)));
                }
                // 0.134 T1: a touch starts only where its moves reach, read from the places the two will take when
                // it starts (0.135 G3), so two who walked up to each other touch: each steps to its place no farther
                // than the move reaches, and two farther apart are refused here, before anyone moves.
                // A dance (T3) touches nobody: its moves are at each member's own body. But its members take their
                // places together, within their role's `within` of the places' middle (0.135 G3), and one farther off
                // is left where it is: one who accepts from farther than twice that from the asker, or from another
                // floor, would be counted dancing while it stood 80 m off at a piano (trial of 25 Nov). It is
                // refused here, before anyone moves; it walks over and accepts again. One in a seat is on the floor its
                // seat stands on, as for a join (#11933).
                if let Some((kind, asker)) = e.offered(offer).filter(|(k, _)| k.beat)
                    && let Some(within) = e
                        .offered_roles(offer)
                        .and_then(|[_, other]| kind.role(other))
                        .and_then(|r| r.within)
                {
                    let at = |b: Id| join_place(&*c, &*slots, b);
                    let apart = match (at(asker), at(a.body)) {
                        (Some((n0, p0)), Some((n1, p1))) if n0 == n1 => Some(plan_gap(p0, p1)),
                        _ => None,
                    };
                    let most = i128::from(within) * 2;
                    if apart.is_none_or(|d| d > most) {
                        return Err(refusal(
                            "together.too-far",
                            format!(
                                "{}: {} from {}, its places are within {most} µm of each other: stand and walk over first",
                                plain(kind.name.as_str()),
                                apart.map_or("not on one floor".into(), |d| format!("{d} µm")),
                                show(asker),
                            ),
                        ));
                    }
                }
                // #11932: the places the two will take, on free ground; refused here, before anyone moves, where a thing
                // stands between them and there is none.
                let ahead = match (e.offered(offer), e.offered_roles(offer)) {
                    (Some((kind, asker)), Some(names)) => {
                        let step = step_of(&self.library, kind);
                        match names.map(|n| kind.role(n)) {
                            [Some(r0), Some(r1)] => {
                                let to_lay = (kind.across && e.lays_places(offer)).then_some(town);
                                laid_ahead(c, to_lay, kind, step, [(asker, r0), (a.body, r1)])?
                            }
                            _ => Vec::new(),
                        }
                    }
                    _ => Vec::new(),
                };
                if let Some((kind, asker)) = e.offered(offer).filter(|(k, _)| !k.beat) {
                    let mut feet = Feet::of(c, &tree, &self.entries, [asker, a.body], now);
                    let pair = [asker, a.body];
                    let mut steps = Vec::new();
                    for (b, p) in pair.into_iter().zip(ahead) {
                        // A seated member is placed where it sits (`Bodies::take_places`).
                        let seated = c.body(b).is_none_or(|m| m.pose.frame.slot.is_some());
                        if let (Some(p), false, Some((_, now))) = (p, seated, feet.0.get_mut(&b)) {
                            let (dx, dz) = (i128::from(now[0] - p.x), i128::from(now[1] - p.z));
                            steps.push((
                                b,
                                i64::try_from((dx * dx + dz * dz).isqrt()).unwrap_or(i64::MAX),
                            ));
                            *now = [p.x, p.z];
                        }
                    }
                    let all = kind.roles.iter();
                    for (mv, listed) in all.flat_map(|r| r.moves().map(|m| (m, r.at_own_place()))) {
                        let of = |m: &&Move| m.name == *mv && sim::moves::at_other(m, listed);
                        let Some(m) = self.library.iter().find(of) else {
                            continue;
                        };
                        if let Some((b, step)) = steps.iter().find(|(_, s)| *s > m.reach) {
                            return Err(refusal(
                                "together.too-far",
                                format!(
                                    "{}: {} stands {step} µm from its place, it steps at most {} µm: walk up first",
                                    mv.as_str(),
                                    show(*b),
                                    m.reach
                                ),
                            ));
                        }
                        let held = Effector::Held;
                        match feet.distance(asker, &held, None, a.body, &m.contact) {
                            Some(d) if d <= m.reach => {}
                            d => {
                                return Err(refusal(
                                    "together.too-far",
                                    format!(
                                        "{}: {} µm apart, it reaches {} µm: stand closer, facing each other",
                                        mv.as_str(),
                                        d.map_or("not on one floor".into(), |d| d.to_string()),
                                        m.reach
                                    ),
                                ));
                            }
                        }
                    }
                }
                // #11933: near enough, but one of the two rests where the activity's moves need its legs: said as it is,
                // to the one who answers first.
                if let (Some((kind, asker)), Some(names)) =
                    (e.offered(offer), e.offered_roles(offer))
                {
                    for (b, role) in [(a.body, names[1]), (asker, names[0])] {
                        if let Some(role) = kind.role(role)
                            && let Some(how) =
                                gets_up_for((&*c, &*slots), (&self.library, &tree), (kind, role), b)
                        {
                            return Err(not_standing(how, b != a.body));
                        }
                    }
                }
                let over = crossed::over_with(e, &self.library, offer, a.body);
                e.accept_instead(
                    &mut tree,
                    &mut self.mint,
                    c,
                    &mut self.due,
                    ask,
                    a.body,
                    offer,
                    &over,
                )?;
            }
            Verb::Decline => {
                let offer = target("decline-needs-an-offer")?;
                // #11082: whom a build asked aside says so that it stays. Invited to that build as well, it says no to
                // both: its asker hears it, and the offer waits for it no longer.
                let stays = self.asked_aside.stays(offer, a.body);
                let declined = e.decline(&mut tree, &mut self.due, ask, a.body, offer);
                if stays {
                    let by = (a.id, a.soul);
                    self.out
                        .push(crate::unstick::stays(now, by, (a.body, offer)));
                } else {
                    declined?;
                }
            }
            Verb::Start => e.start(&mut tree, c, ask, target("start-needs-an-activity")?)?,
            Verb::Leave => {
                if self.answered.contains(&a.id) {
                    return Ok(());
                }
                let request = target("leave-needs-an-activity")?;
                let activity = self.leave_child(&tree, a).unwrap_or(request);
                // A minute already owed to this pickup can fall due
                // before the build gets its turn on the same tick. Once
                // its return is committed, the leave waits behind it.
                if let Some(parent) = steps::member_parent(&tree, activity)
                    && self.lift_held_for(activity, now).is_some()
                    && self
                        .follower_join(&tree, a.body, a.soul)
                        .is_some_and(|(id, _)| id == activity)
                {
                    if self.kept.get(&activity).is_some_and(|x| x.0 == LIFT_RETURN) {
                        return self
                            .holder_leave_step(live, c, slots, town, activity, a, None, now);
                    }
                    if !self.kept_leaves.contains(&a.id)
                        && !self.kept.contains_key(&activity)
                        && goal_of(&tree, activity).is_some()
                        && self
                            .carries
                            .get(&activity)
                            .and_then(|k| k.hoist)
                            .is_some_and(|h| {
                                self.asm
                                    .as_ref()
                                    .is_some_and(|asm| asm.lift_due(activity, h.t0, now))
                            })
                    {
                        self.lift_waits(&mut tree, c, (parent, activity), now);
                        return self
                            .holder_leave_step(&tree, c, slots, town, activity, a, None, now);
                    }
                }
                // Keep a parent request on its own node, even if a separate leave later
                // releases the worker or removes the child altogether.
                if (activity != request
                    || (steps::member_parent(&tree, activity).is_some()
                        && self.activities.holder(a.body) == Some(activity)))
                    && self.working(c, activity, now)
                    // #9201: a lift a body holds has no end to wait for: the leave breaks it off, as below.
                    && self.lift_held_for(activity, now).is_none()
                {
                    return self.holder_leave_step(live, c, slots, town, activity, a, None, now);
                }
                // #7128: a member's leave cancels its crew's lift waiting for its commit (nothing of it is written);
                // a leave while the crew's landing waits for its commit runs again once it is written or refused.
                if self.carry_landings.contains_key(&activity) {
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    return Ok(());
                }
                if self.carry_commits.contains_key(&activity)
                    && self
                        .activities
                        .everyone(activity)
                        .is_some_and(|m| m.iter().any(|m| m.body == a.body))
                {
                    self.carry_commits.remove(&activity);
                    self.unhold(activity);
                }
                // The fifth order: a holder's kept leave waits while its crew's part is on its way, or its own safe step
                // waits for its commit; it is asked again each tick ([`Engine::holder_leave_step`]).
                // Its part stopped for a body in its arc (#8500) is asked down below instead, so the reason is said.
                let stopped = self.raise_waits_for(&tree, activity).is_some();
                if self.kept_leaves.contains(&a.id) && self.crew_busy(activity) && !stopped {
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    self.leave_waits.insert(a.id, request);
                    return Ok(());
                }
                // A member's leave while its crew's part turns is kept, and taken once it stands or lies, or (stopped
                // held) once the leave's own lowering has laid it down. While it waits for a body in its arc (#8500) that
                // lowering is refused, naming the body: that is why the leave waits, said on the crew.
                if self.raising.contains_key(&activity)
                    && self
                        .activities
                        .everyone(activity)
                        .is_some_and(|m| m.iter().any(|m| m.body == a.body))
                {
                    let step = (self.raise_parked(activity) || stopped).then_some(Verb::Lower);
                    return self.holder_leave_step(live, c, slots, town, activity, a, step, now);
                }
                // A return can wait for another worker to move. Keep a member's leave
                // on the original request until the load is safely back in the crew's hands.
                if self.asm.as_ref().is_some_and(|s| s.returning(activity))
                    && self.activities.everyone(activity).is_some_and(|members| {
                        members.iter().any(|m| m.body == a.body && m.soul == a.soul)
                    })
                {
                    return self.holder_leave_step(live, c, slots, town, activity, a, None, now);
                }
                // #9142: one apart from the crew who holds the part up on its way holds on until others have it.
                if self.leaves_once_handed_back(live, activity, a, now)? {
                    return Ok(());
                }
                // 0.135 A2: while a crew's part is on its way in or back, or its take or seating waits for its commit,
                // the crew is not left; at any other time a leave breaks its carry off, as any carry's. #9274: one apart
                // from the crew leaves on a way in: the rest of the way is judged again without it as the part goes on.
                let apart = self.activities.everyone(activity).is_some_and(|all| {
                    let own = all.iter().find(|m| m.body == a.body);
                    own.is_some_and(|m| self.activities.is_apart(&m.role))
                });
                if self.taking.contains_key(&activity)
                    || !apart && self.asm.as_ref().is_some_and(|s| s.busy(activity))
                {
                    return Err(refusal("crew.setting-in", show(activity)));
                }
                // #5067: the last member's leave waits while its carry's load is on its way down: the node holds it;
                // and (#7353) while its landing is judged, the load held.
                // #9352: the last real hand keeps the same request until
                // transfer even with other, empty-handed members present.
                // #9464: and while this build leaves the load held for good: somebody has to hold it. The leave that
                // waits has the set-down tried beside the clock ([`Engine::trials`]).
                let lowering = self.carries.get(&activity).is_some_and(Carry::lowering)
                    || self.held_for_good(activity)
                    || self.judging(activity, now);
                if self.activities.everyone(activity).is_some_and(|members| {
                    (lowering && members.len() == 1 && members[0].body == a.body)
                        || (members.iter().any(|m| m.body == a.body && m.soul == a.soul)
                            && self
                                .supported_return(&tree, activity)
                                .is_some_and(|g| g.holds.len() == 1 && g.of(a.body).is_some()))
                }) {
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    return Ok(());
                }
                // 0.135 C3: a carrier's leave breaks the carry off; its load is set down where it is (a lift's track
                // ended by name and gone back down, #5067). A side carrier's with the load's crew left does not (C5).
                // A leave B18 would refuse (`support.none`, `support.holders`: a part its crew holds up) changes nothing
                // here: the holds a carrier's leave would say without it are taken back with it (#5067), and the leave
                // is kept while the part is laid down first ([`Engine::holder_leave_step`]).
                // #7250: a leave that breaks a carry off never sets its load down on a body that does not hold it. It is
                // taken and waits, as the last member's leave waits above: the crew keeps holding, the world says why on
                // the crew ([`Engine::say_waiting`]), and the leave is asked again each tick ([`Engine::reruns`]) until
                // the place is clear.
                let in_way = if self.held_for_good(activity) {
                    BTreeSet::new()
                } else {
                    let work = self.work.clone();
                    let _on = self
                        .carries
                        .get(&activity)
                        .map(|k| work.on(activity, k.board));
                    self.leave_lands_on(c, &tree, activity, a.body, now)
                };
                if !in_way.is_empty() {
                    let w = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
                    let why = "souls:partner-left";
                    let load = self.carries.get(&activity).map_or(activity, |c| c.board);
                    let who = (Some(a.body), None);
                    let (said, before) = (
                        self.activities.stream.len(),
                        (
                            self.waiting_said.get(&activity).cloned(),
                            self.load_said.get(&activity).cloned(),
                        ),
                    );
                    let fresh = !self.kept_leaves.contains(&a.id);
                    if fresh {
                        self.load_wait_asked(activity);
                    }
                    self.say_waiting(
                        &mut tree,
                        (activity, load),
                        (replica::edit::BURIES, why),
                        who,
                        in_way,
                        w,
                    );
                    // The crew announces an unchanged blocker only once.
                    // A fresh request still needs a current explanation,
                    // without repeating identities or changing a stored wait.
                    if fresh
                        && self.activities.stream.len() == said
                        && self.required_leave(&tree, activity, a)
                    {
                        self.say_obstructed_leave(&mut tree, activity, a.body, now)?;
                    }
                    let explained = self.activities.stream.len() > said;
                    // Not kept, nothing of it is said.
                    if let Err(r) = self.keep_parked_leave(&mut tree, request, a, now) {
                        self.activities.stream.truncate(said);
                        match before.0 {
                            Some(b) => self.waiting_said.insert(activity, b),
                            None => self.waiting_said.remove(&activity),
                        };
                        match before.1 {
                            Some(b) => self.load_said.insert(activity, b),
                            None => self.load_said.remove(&activity),
                        };
                        return Err(r);
                    }
                    if explained {
                        self.departures.obstruction_said(a.id);
                    }
                    self.leave_waits.insert(a.id, request);
                    self.collect(Some((a.id, a.soul)));
                    return Ok(());
                }
                if self.required_leave(&tree, activity, a) {
                    return self.holder_leave_step(live, c, slots, town, activity, a, None, now);
                }
                // #9586: the last one's hands stay on a load nobody has judged a rest for yet (a place under it was
                // refused and those beside are still out, or none was asked): letting go now would leave it in the air
                // with nobody at it. Its leave is taken and waits, as above, the crew's node says why, and the load is
                // judged and brought down from the next tick ([`Engine::landing_owed`]); the leave is asked again each
                // tick, waits on while the load goes down, and goes through once it lies. Where every place near was
                // judged and none takes the load, the leave goes through as before, with its reason written.
                let owed = self.landing_owed(c, &tree, activity, a.body, None, now);
                if owed == lowering::Owed::Soon {
                    self.say_owed(&mut tree, activity, now);
                    self.keep_parked_leave(&mut tree, request, a, now)?;
                    self.leave_waits.insert(a.id, request);
                    self.collect(Some((a.id, a.soul)));
                    return Ok(());
                }
                self.leave_waits.remove(&a.id);
                self.waiting_said.remove(&activity);
                self.load_said.remove(&activity);
                let said = self.activities.stream.len();
                // #9201: what the leaver of a joined build's crew carried, and where it goes, as the leave finds them.
                let carried = (activity != request)
                    .then(|| {
                        self.carried_way(&tree, activity)
                            .or_else(|| self.released_way(&tree, activity, a))
                    })
                    .flatten();
                self.carrier_leaves(
                    c,
                    &mut tree,
                    activity,
                    a.body,
                    now,
                    (a.id, a.soul),
                    Departure::Member,
                )?;
                let joined = self
                    .follower_join(&tree, a.body, a.soul)
                    .is_some_and(|(id, _)| id == activity);
                // #9354: the clock can still be judging or lowering an ordinary
                // carry after a member goes. Publish the change with the leave
                // so a refused or parked leave never loses a hand.
                let next = self.activities.next;
                let left = self
                    .departing_grip(&mut tree, activity, a.body, ask)
                    .and_then(|()| self.leave_member(&mut tree, c, ask, a.body, activity));
                if let Err(r) = left {
                    self.activities.next = next;
                    self.activities.stream.truncate(said);
                    // The fifth order: a holder whose part would stand held by too few (B18) is not refused. Its leave
                    // is kept and the part is laid down first, under the leave, as its holder would lay it.
                    // #9983: once that was refused and its build brings what braces the part, it holds on instead.
                    if matches!(r.name, "support.none" | "support.holders") {
                        if self.leaves_once_braced(live, activity, a, now)? {
                            return Ok(());
                        }
                        let step = Some(Verb::Unseat);
                        return self
                            .holder_leave_step(live, c, slots, town, activity, a, step, now);
                    }
                    return Err(r);
                }
                // #7794: what one held standing, as it was before; not looked for while its leave waits.
                let carried = carried.or_else(|| {
                    let of_a_build = activity != request;
                    (of_a_build.then(|| self.stood_way(live, activity, a.body))).flatten()
                });
                // After a pre-pickup departure, a surviving child releases
                // its reservation. Replacement workers need a fresh start.
                if joined && named_load(&tree, activity).is_some() {
                    use sim::activity::carry::{F_GOAL, F_LOAD};
                    let empty = Value::Array(vec![]);
                    let clear = vec![(F_GOAL, empty.clone()), (F_LOAD, empty)];
                    self.set_goal(&mut tree, now, activity, clear)?;
                }
                let joined_as = self
                    .activities
                    .members(request)
                    .and_then(|ms| ms.iter().find(|m| m.body == a.body).map(|m| m.intent));
                if activity != request {
                    self.leave_member(&mut tree, c, ask, a.body, request)?;
                }
                self.clear_parked_leave(&mut tree, request, a, now);
                if let Some((ground, ways)) = carried
                    && let Some(join) = joined_as
                    && self.activities.members(request).is_some()
                    && let Some(to) = steps::step_clear_to(c, town, a.body, ground, &ways)
                    && let Some(from) = c.body(a.body).map(|m| m.pose.position)
                {
                    // Its leave's answer says the walk; the walk itself is under its join, as its other moves were.
                    self.say_stepping_clear(
                        &mut tree,
                        request,
                        a.body,
                        (ground, to.0, sim::spots::flat(from, to.0)),
                        (now, Actor::Soul(a.soul), Cause::Intent(a.id)),
                    )?;
                    let step =
                        steps::StepClear::new(request, (a.soul, join, a.id), ground, to, now);
                    self.step_clears.insert(a.body, step);
                }
                // A carry ends with its activity: what it carried stays where the last sample put it.
                if self.activities.members(activity).is_none() {
                    self.carries.remove(&activity);
                    self.unhold(activity);
                    if let Some(s) = self.asm.as_mut() {
                        s.ended(activity);
                    }
                }
            }
            Verb::Steer | Verb::Land | Verb::Stop => {}
            Verb::Goal => {
                // #5373: the crew's opener (its first to join) names the bay slot its load goes to: 1 the bay, 2 the
                // slot's number. Refused for a slot that is filled or does not admit the load; the same goal named
                // again is already done.
                let activity = target("goal-needs-a-crew")?;
                // A crew is an activity whose kind has the slot a load rides in, for a thing (as a lift's).
                let kind = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .map(|n| n.kind().as_str().to_owned())
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                if !self.rules.kinds.get(&kind).is_some_and(|k| {
                    k.owner == "activity"
                        && k.slots
                            .get(&sim::activity::carry::SLOT)
                            .is_some_and(|s| s.contains("thing"))
                }) {
                    return Err(refusal("not-a-carry", plain(&kind).to_owned()));
                }
                e.members(activity)
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                let opener = e.joined(activity).first().copied();
                if opener != Some(a.body) {
                    return Err(refusal(
                        "goal.not-the-opener",
                        format!(
                            "{} names {}'s goal, {} opened it",
                            show(a.body),
                            show(activity),
                            opener.map_or("nobody".into(), show)
                        ),
                    ));
                }
                let bay = param_id(&a.params, 1, "goal-needs-a-bay")?;
                let Some(Value::Uint(slot)) = a.params.get(&2) else {
                    return Err(refusal("goal-needs-a-slot", "parameter 2: a slot number"));
                };
                let goal = Value::Array(vec![bay.to_value(), Value::Uint(*slot)]);
                let held = crate::assembly::in_slot(&tree, activity, sim::activity::carry::SLOT);
                let named = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| n.fields().get(&sim::activity::carry::F_GOAL).cloned());
                // #5412: parameter 3 names the crew's load while it holds none and was opened on none (T3b.1).
                let asked = match a.params.get(&3) {
                    Some(v) => Some(
                        read_id(v).map_err(|_| refusal("goal-load", "parameter 3: a load's id"))?,
                    ),
                    None => None,
                };
                let known = held.or_else(|| self.opened_on(&tree, activity));
                let field = named_load(&tree, activity);
                if named.as_ref() == Some(&goal) && asked.is_none_or(|l| Some(l) == known.or(field))
                {
                    let load = known.or(field).unwrap_or(bay);
                    return self.already(&mut tree, a, now, (activity, load), "carry:goal");
                }
                if let Some(l) = asked {
                    if tree.handle(l).is_none() {
                        return Err(refusal("goal.load-unknown", show(l)));
                    }
                    if let Some(k) = known.filter(|k| *k != l) {
                        return Err(refusal(
                            "goal.load-not-the-crews",
                            format!(
                                "{} names {} as its load; it holds or was opened on {}",
                                show(activity),
                                show(l),
                                show(k)
                            ),
                        ));
                    }
                }
                let asm = self
                    .asm
                    .as_ref()
                    .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
                // The crew's load: the part it holds, else the part it was opened on, else (#5412) the load its goal
                // names; with none known, only a filled slot is refused (#5373, decision 7248553878 Q2).
                let load = known.or(asked).or(field);
                asm.goal_admits(&tree, &self.rules, bay, *slot, load)?;
                // #8910: whether it has held since, kept on its node through a restart.
                let since = Value::Array(held.iter().map(|_| Value::Uint(1)).collect());
                let mut sets = vec![
                    (sim::activity::carry::F_GOAL, goal),
                    (sim::activity::carry::F_HELD, since),
                ];
                if let (None, Some(l)) = (known, asked) {
                    sets.push((
                        sim::activity::carry::F_LOAD,
                        Value::Array(vec![l.to_value()]),
                    ));
                }
                self.set_goal(&mut tree, now, activity, sets)?;
                if let Some(asm) = self.asm.as_mut() {
                    asm.approaches.remove(&activity);
                }
                self.goals.insert(activity, held.is_some());
            }
            Verb::Raise | Verb::Lower => {
                return self.raise_act(&mut tree, c, slots, town, a, now);
            }
            Verb::Turn => {
                return self.turn_act(&mut tree, c, town, a, now);
            }
            Verb::Take | Verb::Unseat | Verb::Put => {
                // A lone holder of a seated part lays it down beside its bay (0.135 A2): it cannot carry it alone, and
                // B18 would keep it holding the part for good. Alone counts the members whose bodies are in the world
                // (a retired one leaves the crew, `Engine::holder_retired`; a body taken out at a restart has none).
                // #9084: a kept leave's lay-down counts only the members whose hands are on the part: a helper that
                // joined with its hands full is no holder, so the last holder lays the part down alone.
                let kept_step = self.leave_waits.contains_key(&a.id);
                // Where no member's hands are on it (a hold whose holds name nobody), every member present counts.
                let alone =
                    |activity: Id, members: &[replica::activity::Member], part: Option<Id>| {
                        let here: Vec<Id> = members
                            .iter()
                            .map(|m| m.body)
                            .filter(|b| c.body(*b).is_some())
                            .collect();
                        match part.and_then(|p| holders_on(&tree, activity, p)) {
                            Some(on) if kept_step && here.iter().any(|b| on.contains(b)) => {
                                here.into_iter().filter(|b| on.contains(b)).collect()
                            }
                            _ => here,
                        }
                    };
                if a.verb == Verb::Unseat
                    && let Some(activity) = a.target
                    && let Some(members) = self.activities.members(activity)
                    && let [m] =
                        alone(activity, members, param_id(&a.params, 1, "").ok()).as_slice()
                    && *m == a.body
                {
                    let part = param_id(&a.params, 1, "take-needs-a-part")?;
                    // #9477: asked for, so it ends with its act, unless that is a kept leave's own step
                    // (`crate::answers::asks_a_part`); the other lay-down is in `Engine::holder_retired`.
                    return self.lay_down(
                        &mut tree,
                        c,
                        (a.id, a.soul),
                        activity,
                        a.body,
                        part,
                        now,
                    );
                }
                // #5067 item 3: who still holds the crew's part, and where, for a put's reach.
                let carriers = match (a.verb, a.target) {
                    (Verb::Put, Some(t)) => self.reaches(&tree, c, slots, t),
                    _ => Vec::new(),
                };
                let joined_take = a.verb == Verb::Unseat
                    && a.target
                        .and_then(|crew| steps::member_parent(&tree, crew))
                        .and_then(|parent| tree.node(tree.handle(parent)?))
                        .is_some_and(|n| self.member_takes_apart(n.kind()));
                // #9142: a crew of a build takes a loose part off one of its floors as it would take a seated one out.
                let fetched = (a.verb == Verb::Unseat)
                    .then(|| {
                        let crew = a.target?;
                        steps::member_parent(&tree, crew)?;
                        let plan = goal_of(&tree, crew)?.0;
                        let ground = tree.node(tree.handle(plan)?)?.parent()?;
                        let part = param_id(&a.params, 1, "").ok()?;
                        steps::lies_above::lies_above(&tree, part, (plan, ground)).then_some(plan)
                    })
                    .flatten();
                let joined_take = joined_take || fetched.is_some();
                let asm = self
                    .asm
                    .as_mut()
                    .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
                let activity = target("part-needs-a-crew")?;
                let members = self
                    .activities
                    .members(activity)
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                if !members.iter().any(|m| m.body == a.body) {
                    return Err(not_a_carrier(&self.activities, activity, a.body));
                }
                // #9084, #9096: a part its crew holds is taken by its holders first, as B18 reads them
                // ([`grips::holders_first`]): its front and back are its first two holders, never a member that joined
                // holding nothing of it. A kept leave's lay-down is carried by its holders alone, never by a helper
                // (its hands may be full).
                let ordered: Vec<_>;
                let members = match param_id(&a.params, 1, "take-needs-a-part") {
                    Ok(part) if a.verb != Verb::Put => {
                        let holds = holds_on(&tree, activity);
                        let bodies: Vec<Id> = members.iter().map(|m| m.body).collect();
                        let on = grips::holders_of(holds.as_ref(), part).unwrap_or_default();
                        let only = a.verb == Verb::Unseat
                            && kept_step
                            && members.iter().any(|m| on.contains(&m.body));
                        ordered = grips::holders_first(&bodies, holds.as_ref(), part)
                            .into_iter()
                            .filter(|b| !only || on.contains(b))
                            .filter_map(|b| members.iter().find(|m| m.body == b).cloned())
                            .collect();
                        ordered.as_slice()
                    }
                    _ => members,
                };
                // A crew of any size the carry takes (0.135 C5): its first two are its front and back, its sides
                // walk beside the part.
                let (front, back) = match members {
                    [f, b, ..] => (f.body, b.body),
                    _ => {
                        return Err(refusal(
                            "crew.size",
                            format!("{} has {} members", show(activity), members.len()),
                        ));
                    }
                };
                let ((ground, f), (_, k)) = (stands(c, front)?, stands(c, back)?);
                // #8784: a take or an unseat lifts its part, so as a lift is: every member on one floor, one that
                // stays put; no position is read across frames.
                if matches!(a.verb, Verb::Take | Verb::Unseat)
                    && !self.carries.contains_key(&activity)
                {
                    one_floor(&tree, activity, ground, one_node(c, members))?;
                }
                let by = (a.id, a.soul);
                if a.verb == Verb::Put {
                    let Some(carry) = self.carries.get(&activity) else {
                        // #5373: the same put asked again, its part on its way in or seated there, is already done.
                        let to = a.params.get(&1).and_then(|v| read_id(v).ok());
                        let slot = match a.params.get(&2) {
                            Some(Value::Uint(n)) => Some(*n),
                            _ => None,
                        };
                        let part = holds_on(&tree, activity).map(|h| h.load);
                        let going = asm
                            .setting_to(activity)
                            .is_some_and(|t| Some(t) == to.map(|to| (to, slot)));
                        let seated = matches!((to, slot, part), (Some(to), Some(k), Some(p))
                            if crate::assembly::in_slot(&tree, to, k) == Some(p));
                        if let (true, Some(p)) = (going || seated, part) {
                            return self.already(&mut tree, a, now, (activity, p), "part:put");
                        }
                        return Err(self.not_held(activity));
                    };
                    // #5067: a put waits for the lift's track to end; none while the load goes down.
                    if carry.lifting() {
                        self.hold(activity, a);
                        return Ok(());
                    }
                    if carry.lowering() {
                        return Err(refusal("carry-setting-down", show(activity)));
                    }
                    let from = carry
                        .track
                        .last()
                        .map(|(_, p, q)| (*p, *q))
                        .ok_or_else(|| refusal("part.not-held", show(activity)))?;
                    let to = param_id(&a.params, 1, "part-needs-a-place")?;
                    let slot = match a.params.get(&2) {
                        Some(Value::Uint(n)) => Some(*n),
                        None => None,
                        _ => return Err(refusal("part-needs-a-place", "parameter 2: a slot")),
                    };
                    let point = param_point(&a.params, 3, "part-needs-a-place")?;
                    let joins = match a.params.get(&4) {
                        Some(Value::Array(v)) => Some(
                            v.iter()
                                .map(read_id)
                                .collect::<Result<Vec<_>, _>>()
                                .map_err(|_| refusal("part-joins", "parameter 4: ids"))?,
                        ),
                        None => None,
                        _ => return Err(refusal("part-joins", "parameter 4: ids")),
                    };
                    // #9186: one crew's search goes on in a tick, each in turn; any other put is worked on at once.
                    if asm.waits_turn(activity, (to, slot), from.0, &carriers, now) {
                        return Err(refusal(crate::assembly::SEARCHING, show(activity)));
                    }
                    let reach = slots.shared_reach(&[front, back]);
                    // #5067: a carrier may walk beside the part where every step of the straight way is ground its
                    // body stands on, and the world is not carrying it already.
                    let record = crate::assembly::search::Recording::default();
                    let bodies: &Controller = c;
                    let walkable = |body: Id, a: Vec3, b: Vec3| {
                        record.walk(a, b, None);
                        !bodies.carried(body) && way_is_ground(bodies, town, ground, body, a, b)
                    };
                    // FOR-FABLE 6: what a feed over the parts it rests on asks of the ground's fixed geometry, read
                    // only when the straight set-in is not admitted.
                    let load = carry.load;
                    let floor = from.0.y - load.carried;
                    let fixed = std::cell::OnceCell::new();
                    let loads = &self.loads;
                    let geometry = |t: &Tree| {
                        fixed.get_or_init(|| bay_fixed(t, loads, ground, to, activity, floor))
                    };
                    let clear = |t: &Tree,
                                 a: (Vec3, replica::pose::Quat),
                                 b: (Vec3, replica::pose::Quat)| {
                        record.load(&load, floor, a, Some(b));
                        match geometry(t) {
                            Some(fx) => sim::activity::carry::node_way(fx, &load, floor, a, b),
                            None => Err(refusal("carry-geometry", show(ground))),
                        }
                    };
                    // #8511: the straight set-in, judged as the way out of its place the other way round, against
                    // installed material as a carry's steps read it.
                    let material = std::cell::OnceCell::new();
                    let installed_at = |t: &Tree| {
                        material
                            .get_or_init(|| {
                                // The part is in its crew's hands, so no box of it is installed: nothing
                                // is left out (the crew's own id names no part).
                                installed(t, loads, ground, activity)
                                    .map(|(fx, parts)| (fx.seen_from(floor).into_owned(), parts))
                            })
                            .as_ref()
                    };
                    let straight =
                        |t: &Tree,
                         hands: (Vec3, replica::pose::Quat),
                         place: (Vec3, replica::pose::Quat)| {
                            let Some((fx, parts)) = installed_at(t) else {
                                return Err(refusal("carry-geometry", show(ground)));
                            };
                            match sim::assembly::straight(fx, &load, floor, place, hands)? {
                                None => Ok(()),
                                Some((k, at)) => Err(crate::assembly::way_blocked(
                                    None,
                                    format!(
                                        "would pass through {} on its way in, {}",
                                        met_words(
                                            fx,
                                            &Material {
                                                tree: t,
                                                loads,
                                                ground,
                                                floor,
                                                parts,
                                            },
                                            k
                                        ),
                                        undersides(&load, floor, at, place)
                                    ),
                                )
                                .refusal),
                            }
                        };
                    let planned = |t: &Tree,
                                   hands: (Vec3, replica::pose::Quat),
                                   place: (Vec3, replica::pose::Quat),
                                   reach: &dyn Fn((Vec3, replica::pose::Quat)) -> R<()>| {
                        let ask = sim::assembly::Ask {
                            fixed: &installed_at(t)?.0,
                            load: &load,
                            floor,
                            place,
                            hands,
                            held: None,
                            reach,
                        };
                        sim::assembly::into(&ask).ok().filter(|legs| legs.len() > 1)
                    };
                    let meets = |fx: &sim::activity::carry::Fixed, a, b| {
                        sim::activity::carry::node_way(fx, &load, floor, a, b)
                            .is_err_and(|r| r.name == crate::assembly::WAY_BLOCKED)
                    };
                    let bears = |t: &Tree, at: (Vec3, replica::pose::Quat)| {
                        record.load(&load, floor, at, None);
                        geometry(t).as_ref().is_some_and(|fx| {
                            sim::activity::carry::node_bears(fx, &load, floor, at).unwrap_or(false)
                        })
                    };
                    // A carrier walks beside a fed part over ground, and through no part of the holder at a body's
                    // height, its body of its own size class's radius (#7584). #9172: a seated part is its own boxes
                    // there ([`installed`]), so a carrier walks on between the posts of an open one.
                    let walk = |t: &Tree, body: Id, a: Vec3, b: Vec3| {
                        // A refused foothold already records the surface and body. Only a
                        // walk over ground consults the installed material beside it.
                        if !walkable(body, a, b) {
                            return false;
                        }
                        let radius = class_radius(bodies, body);
                        record.walk(a, b, Some(radius * 1000));
                        installed_at(t).is_some_and(|(fx, _)| walks_beside(fx, a, b, radius))
                    };
                    let radius = |b: Id| class_radius(bodies, b);
                    // #9131: the members apart from the crew, each where it stands in the carry's frame, and the
                    // part's grips as its node holds it: one apart takes a grip nobody holds once it reaches one, with
                    // its hands free for it.
                    let on = holds_on(&tree, activity).map_or(activity, |h| h.load);
                    let all = self.activities.everyone(activity).unwrap_or_default();
                    let stays = hand_down::stand_apart(
                        (&tree, bodies, &*slots, &self.rules),
                        (ground, on),
                        all.iter()
                            .map(|m| m.body)
                            .filter(|b| !members.iter().any(|k| k.body == *b)),
                    );
                    let grips_held = Self::grips_held(
                        [&self.grips, &self.hand_overs],
                        &self.loads,
                        &tree,
                        activity,
                    );
                    let grip_points: Vec<crate::held_way::Grip> =
                        grips_held.iter().map(|g| g.0.clone()).collect();
                    // #9142: how high its node is once it is over the heads of those who carry it.
                    let over = |crew: &[crate::assembly::Carrier], turn: replica::pose::Quat| {
                        hand_down::over_heads(bodies, &load, crew, turn)
                    };
                    let into =
                        |c: &crate::assembly::Carrier, a, b| goes_into(bodies, &load, c, [a, b]);
                    let reads = |t: &Tree| crate::assembly::Reads {
                        fixed: geometry(t).clone(),
                        ground: town.versions.of(ground),
                        carriers: carriers
                            .iter()
                            .map(|c| (body_class(bodies, c.body), bodies.carried(c.body)))
                            .collect(),
                    };
                    let feed = crate::assembly::Feed {
                        load: steps::member_parent(&tree, activity)
                            .is_none()
                            .then_some(&load),
                        most: 2 * load.half_length + crate::assembly::PUT_REACH,
                        half_length: load.half_length,
                        place: load.places()[1],
                        clear: &clear,
                        straight: &straight,
                        planned: &planned,
                        meets: &meets,
                        bears: &bears,
                        walk: &walk,
                        radius: &radius,
                        apart: &stays,
                        grips: &grip_points,
                        over: &over,
                        into: &into,
                        reads: &reads,
                    };
                    // #5612: what a put's step of its own carrier just clear of its part is judged against, read only
                    // when one is tried: how another body is, and the fixed geometry with every part seated on it.
                    let seated = std::cell::OnceCell::new();
                    let entries = self.entries.clone();
                    let around = crate::assembly::Around {
                        points: &|t, thing, slot| {
                            crate::edit_places::point_of(t, &entries, thing, slot)
                        },
                        level: &|w| level_pass(bodies, town, ground, w),
                        body: &|b| {
                            let lies = bodies.input(b)?.stance == sim::controller::Stance::Lie;
                            Some((lies, bodies.build(b)?))
                        },
                        clear: &|t, a, b, r| {
                            seated
                                .get_or_init(|| fixed_seated(t, loads, ground).ok())
                                .as_ref()
                                .is_some_and(|(f, _)| crate::assembly::walk_clear(f, a, b, r))
                        },
                    };
                    // #5528: each carrier's place, as a crew walk keeps it (`carry_follows`): from its carriers'
                    // middle, the front half the span ahead, the back half behind, each side where it stood at the
                    // take; #7579: in the frame of the node they hold off that middle, so where each stood from the
                    // part at the take (a crew of two classes takes it off its middle, each beyond its own cut).
                    let places: Vec<(Id, Vec3)> = members
                        .iter()
                        .enumerate()
                        .filter_map(|(n, m)| {
                            let p = match n {
                                0 => [carry.span / 2, 0],
                                1 => [-carry.span / 2, 0],
                                _ => carry.sides.iter().find(|(b, _)| *b == m.body)?.1,
                            };
                            Some(carry.place_from_node(p).map(|o| (m.body, o)))
                        })
                        .collect::<Result<_, _>>()?;
                    let world = crate::assembly::search::World {
                        record: &record,
                        load,
                        floor,
                        sizes: &|body| (bodies.build(body).map(|b| b.size), bodies.carried(body)),
                        surface: &|size| town.surfaces_for(size)?.get(&ground),
                        fixed: &|t| geometry(t).as_ref(),
                        installed: &|t| installed_at(t).map(|v| &v.0),
                    };
                    let put = asm.put_in(
                        &mut tree,
                        &self.activities,
                        &self.mint,
                        now,
                        by,
                        activity,
                        (to, slot, point),
                        joins,
                        reach,
                        from,
                        ground,
                        apart(f, k),
                        &carriers,
                        &places,
                        &walkable,
                        Some(&feed),
                        &around,
                        Some(&world),
                    );
                    asm.put_ended(activity, put.as_ref().err().map(|r| r.name));
                    let (effects, walks) = put?;
                    // Before any track, grip or transfer is installed, including a straight fit. #9097: each body in a
                    // place where its entry puts it, read once for the whole check.
                    let places_at = carry_room::places_at(
                        &tree,
                        bodies,
                        Some(&|t: &Tree, thing, slot| {
                            crate::edit_places::point_of(t, &entries, thing, slot)
                        }),
                        now,
                    );
                    // #9242: what a body it is refused for has to stand clear of.
                    let mut needs = None;
                    let fits = asm.check_fit(activity, |s, closed| {
                        fit_room::Fit::new(&tree, bodies, activity, &load, &places_at, closed)
                            .preview(s)
                            .inspect_err(|why| {
                                if let Some(sim::activity::Tested::Body(id)) = &why.tested {
                                    let ways = steps::put_ways(&tree, bodies, (activity, s), &load);
                                    needs = ways.map(|ways| (*id, ways));
                                }
                            })
                    });
                    self.put_needs.remove(&activity);
                    self.put_needs.extend(needs.map(|n| (activity, n)));
                    fits?;
                    if asm.feeding(activity)
                        && let Some(h) = holds_on(&tree, activity)
                    {
                        self.fed_holds.insert(activity, h);
                    }
                    let takes: Vec<(crate::held_way::Grip, grips::Hold)> = asm
                        .taking(activity)
                        .into_iter()
                        .filter_map(|(body, at)| {
                            let (grip, hold) = grips_held.iter().find(|g| g.0.at == at)?;
                            let hold = grips::Hold {
                                body,
                                ..hold.clone()
                            };
                            Some((grip.clone(), hold))
                        })
                        .collect();
                    if !takes.is_empty() {
                        self.fed_takes.insert(activity, takes);
                    }
                    for w in walks {
                        if let Err(r) =
                            walk_track(c, ground, &w).and_then(|track| c.carry(w.body, track))
                        {
                            eprintln!("worldd: {} did not walk beside its part: {r}", show(w.body));
                        }
                    }
                    if let Some(carry) = self.carries.remove(&activity) {
                        self.set_sides.insert(activity, carry.sides);
                        self.set_held
                            .insert(activity, (carry.load, carry.held, carry.across));
                    }
                    // Each carrier faces its hold as the part is set in.
                    face_holds(c, &carriers, from);
                    self.push(effects, Some(by));
                    // #5067: the set-in is a track as a lift's is, said `souls:fit` from now to its end; the holds stay
                    // carried on it, until the part is seated (`souls:fitted`, then held or let go).
                    let until = self.asm.as_ref().and_then(|s| {
                        s.tracks(now)
                            .into_iter()
                            .find(|t| t.activity == activity)
                            .map(|t| t.until)
                    });
                    let word = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
                    let part = holds_on(&tree, activity).map(|h| h.load);
                    if let (Some(t1), Some(part)) = (until, part) {
                        self.activities.next = tree.next();
                        if let Err(r) = self.activities.carry_track(
                            &mut tree,
                            activity,
                            part,
                            "souls:fit",
                            (now, t1),
                            None,
                            word,
                        ) {
                            eprintln!("worldd: a set-in's track was not said: {r}");
                        }
                    }
                } else {
                    let part = param_id(&a.params, 1, "take-needs-a-part")?;
                    // #5533: asked while the crew's part is on its way down (a carry broken off), it waits until the
                    // part rests, then takes it (before, it was answered already done and the part came to rest out of
                    // the crew's hands).
                    if self.carries.get(&activity).is_some_and(Carry::lowering) {
                        // [`Engine::hold`], by its field: the crew's assembly is borrowed here.
                        self.held.entry(activity).or_default().push(a.clone());
                        return Ok(());
                    }
                    let in_hands =
                        crate::assembly::in_slot(&tree, activity, sim::activity::carry::SLOT)
                            == Some(part);
                    // #5533: the part still in the crew's slot came to rest this tick ([`Engine::landed`]), its move to
                    // the ground not yet in the tree the act reads: run again next tick, once (it is cleared then).
                    if in_hands && self.landed.contains(&activity) {
                        self.rerun.push(a.clone());
                        return Ok(());
                    }
                    // #5373: the part already in the crew's hands (taken, or on its way there) is already done.
                    if in_hands {
                        let step = if a.verb == Verb::Unseat {
                            "part:unseat"
                        } else {
                            "part:take"
                        };
                        return self.already(&mut tree, a, now, (activity, part), step);
                    }
                    if self.carries.contains_key(&activity) {
                        return Err(refusal("carry-lifted", show(activity)));
                    }
                    // #7136: a part whose entry does not read is not taken ([`Engine::readable`]; the assembly is
                    // borrowed here, so its field is read).
                    let node = tree.handle(part).and_then(|h| tree.node(h));
                    if let Some(why) = node.and_then(|n| self.unread.get(plain(n.kind().as_str())))
                    {
                        return Err(why.clone());
                    }
                    // A part is taken by as many as carry it (0.135 C6: its `carry_crew`, else its hold crew) and by no
                    // more than its grips take (C5): a shade cloth by four to six. Refused before anyone moves.
                    if let Some(load) = tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| self.loads.for_kind(n.kind().as_str()).copied())
                    {
                        let n = members.len();
                        if (n as u64) < load.crew {
                            return Err(refusal(
                                "carry-crew-too-small",
                                format!("{n} taking {}; it takes {}", show(part), load.crew),
                            ));
                        }
                        if n > load.most() {
                            return Err(refusal(
                                "carry-crew-too-large",
                                format!(
                                    "{n} taking {}; its grips take {}",
                                    show(part),
                                    load.most()
                                ),
                            ));
                        }
                    }
                    // #5067: every carrier, where it stands, for its reach of the hold the carry's rule gives it.
                    let stood = |body: Id, feet: Vec3| crate::assembly::Stood {
                        body,
                        feet,
                        more: reach_more(c, body),
                        reach: slots.reach_of(body),
                    };
                    let beside = members[2..]
                        .iter()
                        .map(|m| stands(c, m.body).map(|(_, at)| stood(m.body, at)))
                        .collect::<R<Vec<_>>>()?;
                    let kind = tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .map(|n| plain(n.kind().as_str()).to_owned());
                    let admitted = kind
                        .as_deref()
                        .and_then(|k| self.loads.get(k))
                        .map(|l| for_ends(*l, c, front, back))
                        .transpose()?;
                    let crew_at = |f: Vec3, k: Vec3| {
                        kind.as_deref().and_then(|kind| {
                            Some(crate::assembly::Crew {
                                grips: self.grips.get(kind)?,
                                load: admitted.as_ref()?,
                                front: stood(front, f),
                                back: stood(back, k),
                                sides: &beside,
                            })
                        })
                    };
                    let reach = slots.shared_reach(&[front, back]);
                    // #9142: a part that those who carry it do not reach in its place is handed down to them by the
                    // members apart from them who do, on another level. It leaves its place from as high as those reach.
                    let above = match (a.verb, tree.handle(part).zip(tree.handle(ground))) {
                        (Verb::Unseat, Some((ph, gh)))
                            if fetched.is_none() && beside.is_empty() =>
                        {
                            let at = sim::ground::scene::xform_to(&tree, ph, gh);
                            let feet = (f.y + k.y) / 2;
                            let all = self.activities.everyone(activity).unwrap_or_default();
                            let apart = all.iter().map(|m| m.body);
                            let apart = apart.filter(|b| !members.iter().any(|m| m.body == *b));
                            let own = kind.as_deref().and_then(|k| self.grips.for_kind(k));
                            let grips: Vec<Vec3> = at.map_or_else(
                                |_| Vec::new(),
                                |at| {
                                    let there =
                                        |g: &Grip| at.pos.plus(at.rot.rotate(g.at).ok()?).ok();
                                    own.into_iter().flatten().filter_map(there).collect()
                                },
                            );
                            if hand_down::beyond(&grips, feet.saturating_add(reach)) {
                                let read = (&tree, &*c, &*slots, &self.rules);
                                hand_down::stand_apart(read, (ground, part), apart)
                            } else {
                                Vec::new()
                            }
                        }
                        _ => Vec::new(),
                    };
                    let reach = hand_down::reach_with(reach, (f.y + k.y) / 2, &above);
                    // #7310: an unseat's ends are squared onto the part's line, and one gripped at its place between
                    // what stands at the part's ends, with no way across the part's line, is walked out on its own line
                    // from its hold as the part comes out ([`crate::assembly::unseat_place`]); each walk is judged as a
                    // put's step of its own carrier is, and the take is judged from where they go, else taken from
                    // where they stand with no walk ([`crate::assembly::unseat_ends`]).
                    let mut out = Vec::new();
                    let original = [(front, f), (back, k)];
                    let mut stride = None;
                    let (f, k) = match (a.verb, crew_at(f, k)) {
                        (Verb::Unseat, Some(crew)) => {
                            let check = |(f, k): (Vec3, Vec3), crew: &crate::assembly::Crew| {
                                asm.take_check(
                                    &tree,
                                    &self.activities,
                                    activity,
                                    part,
                                    (f, k),
                                    ground,
                                    true,
                                    reach,
                                    Some(crew),
                                )
                            };
                            match check((f, k), &crew) {
                                // #9169: where the world refuses a part with no clear way, its carriers are
                                // judged where they stand, hands on the part before it moves: nobody is stepped
                                // anywhere first. #9142: nor are two who stand where they fetch a part off a floor.
                                Ok(_)
                                    if fetched.is_some()
                                        || !above.is_empty()
                                        || crate::assembly::way_refuses() =>
                                {
                                    (f, k)
                                }
                                Ok((t, _)) => {
                                    let (len, (dx, dz)) =
                                        (apart(f, k).max(1), (f.x - k.x, f.z - k.z));
                                    let side =
                                        crew.load.half_width + sim::activity::carry::SIDE_REACH;
                                    let across = [-dz * side / len, dx * side / len];
                                    // The part's middle and long axis where it is seated, for each end's own place.
                                    let (lay, load) = (t.lay, crew.load);
                                    let axis = load.lies_along(lay.1).ok().flatten();
                                    let middle = lay.1.rotate(load.middle).ok().map(|m| {
                                        Vec3::new(lay.0.x + m.x, lay.0.y + m.y, lay.0.z + m.z)
                                    });
                                    let wanted: Vec<_> = [front, back]
                                        .iter()
                                        .filter_map(|body| {
                                            let e = t.carriers.iter().find(|e| e.body == *body)?;
                                            let g = t.to.1.rotate(e.grip).ok()?;
                                            let hold = Vec3::new(t.to.0.x + g.x, 0, t.to.0.z + g.z);
                                            let place = match (middle, axis) {
                                                (Some(m), Some(a)) => crate::assembly::end_place(
                                                    hold,
                                                    m,
                                                    a,
                                                    load.reach(),
                                                    e.feet,
                                                ),
                                                _ => None,
                                            };
                                            let to = crate::assembly::unseat_place(
                                                e,
                                                t.to,
                                                place,
                                                across,
                                                &|p, q| way_is_ground(c, town, ground, *body, p, q),
                                            )?;
                                            Some((*e, to))
                                        })
                                        .collect();
                                    let walks = match wanted.is_empty() {
                                        true => Vec::new(),
                                        false => {
                                            let seated = std::cell::OnceCell::new();
                                            let loads = &self.loads;
                                            let bodies = &*c;
                                            let entries = self.entries.clone();
                                            let around = crate::assembly::Around {
                                                points: &|t, thing, slot| {
                                                    crate::edit_places::point_of(
                                                        t, &entries, thing, slot,
                                                    )
                                                },
                                                level: &|w| level_pass(bodies, town, ground, w),
                                                body: &|b| {
                                                    let lies = bodies.input(b)?.stance
                                                        == sim::controller::Stance::Lie;
                                                    Some((lies, bodies.build(b)?))
                                                },
                                                clear: &|t, a, b, r| {
                                                    seated
                                                        .get_or_init(|| {
                                                            fixed_seated(t, loads, ground).ok()
                                                        })
                                                        .as_ref()
                                                        .is_some_and(|(f, _)| {
                                                            crate::assembly::walk_clear(f, a, b, r)
                                                        })
                                                },
                                            };
                                            let walkable = |body: Id, p: Vec3, q: Vec3| {
                                                !bodies.carried(body)
                                                    && way_is_ground(
                                                        bodies, town, ground, body, p, q,
                                                    )
                                            };
                                            let crew_ids: Vec<Id> =
                                                members.iter().map(|m| m.body).collect();
                                            asm.unseat_steps(
                                                &tree,
                                                ground,
                                                now,
                                                &crew_ids,
                                                &t.carriers,
                                                t.to,
                                                &wanted,
                                                &walkable,
                                                &around,
                                            )
                                            .unwrap_or_default()
                                        }
                                    };
                                    let busy = c.carried(front) || c.carried(back);
                                    if joined_take {
                                        stride = unseat_stride(self.controller_tick, &walks);
                                    }
                                    let ([f, k], walks) = crate::assembly::unseat_ends(
                                        [(front, f), (back, k)],
                                        walks,
                                        busy,
                                        &mut |[f, k]| {
                                            crew_at(f, k).is_some_and(|crew| {
                                                check((f, k), &crew).is_ok_and(|(t, _)| {
                                                    !joined_take || ends_reach(&t, original, stride)
                                                })
                                            })
                                        },
                                    );
                                    out = walks;
                                    (f, k)
                                }
                                Err(_) => (f, k),
                            }
                        }
                        _ => (f, k),
                    };
                    // #9169: where the world refuses a part with no clear way, a part that rests on others is fed
                    // out by a crew of two: when the take is refused from where they stand, and they stand where
                    // the feed in would have left them, it is taken as from the ends they come to.
                    let take_from = |(f, k): (Vec3, Vec3)| {
                        let crew = crew_at(f, k);
                        asm.take_check(
                            &tree,
                            &self.activities,
                            activity,
                            part,
                            (f, k),
                            ground,
                            true,
                            reach,
                            crew.as_ref(),
                        )
                    };
                    let feeds_out = a.verb == Verb::Unseat
                        && (joined_take || crate::assembly::way_refuses())
                        && beside.is_empty()
                        && above.is_empty();
                    // #9142: two who fetch a part off a floor were sent to the ends of that way.
                    let mut fed_out = None;
                    if !above.is_empty()
                        && let (Some(l), Some(kind)) = (admitted.as_ref(), kind.as_deref())
                    {
                        let points = |slot| -> Vec<crate::held_way::Grip> {
                            let held = self
                                .grips
                                .for_kind(kind)
                                .and_then(|g| grips::assign(g, l, slot, front, back, &[]).ok());
                            let held = held.unwrap_or_default();
                            let grips = [&self.grips, &self.hand_overs];
                            let points = grip_points(grips, (kind, l), (part, slot), &held);
                            points.into_iter().map(|g| g.0).collect()
                        };
                        let read = (&tree, &self.loads, &*c);
                        let ends = [f, k];
                        let parts = (ground, part, l);
                        fed_out = Some(hand_down::handed_out(
                            read,
                            parts,
                            ends,
                            (&above, &points),
                            &take_from,
                        )?);
                    }
                    if feeds_out
                        && let Some(l) = admitted.as_ref()
                        && (fetched.is_some() || take_from((f, k)).is_err())
                    {
                        match kept_feed(
                            &mut self.feeds_kept,
                            activity,
                            (part, [(front, f), (back, k)], now),
                            || {
                                let ends = [(front, f), (back, k)];
                                feed_out(
                                    &tree,
                                    &self.loads,
                                    c,
                                    town,
                                    (ground, fetched),
                                    part,
                                    l,
                                    ends,
                                    &take_from,
                                )
                            },
                        ) {
                            Ok(plan) => fed_out = plan,
                            // One of its two stands in place for the feed out: the other is told where it stands.
                            Err((Some(n), _, placed)) if placed > 0 => {
                                let ends = ((front, f), (back, k));
                                let asker = Some((a.body, town.ground));
                                let t = grip_told(n, ground, ends, &[], part, asker);
                                self.told = t.place;
                                return Err(t.refusal);
                            }
                            Err(_) => {}
                        }
                    }
                    let stand = (f, k);
                    let (f, k) = fed_out.as_ref().map_or((f, k), |p| p.ends);
                    let crew = crew_at(f, k);
                    // #8800: as a lift's carriers, each with the hands its grip takes, before anything is written.
                    let checked = asm.take_check_told(
                        &tree,
                        &self.activities,
                        activity,
                        part,
                        (f, k),
                        ground,
                        a.verb == Verb::Unseat,
                        reach,
                        crew.as_ref(),
                    );
                    let (check, slot) = match checked {
                        Ok(v) => v,
                        // #8833: a carrier told where to stand for its grip: the place leaves with this act's
                        // refusal, a fact for the one that asked when it is the one out of reach.
                        Err(n) => {
                            let sides: Vec<(Id, Vec3)> =
                                beside.iter().map(|s| (s.body, s.feet)).collect();
                            let ends = ((front, f), (back, k));
                            let asker = Some((a.body, town.ground));
                            let t = grip_told(n, ground, ends, &sides, part, asker);
                            self.told = t.place;
                            return Err(t.refusal);
                        }
                    };
                    hands_free(c, &tree, &self.rules, part, needs(&check.carriers))?;
                    // #9169: each carrier reaches its grip where the part is seated before it moves; one who does
                    // not is told where to stand, as a take tells it.
                    if a.verb == Verb::Unseat
                        && (joined_take || crate::assembly::way_refuses())
                        && fed_out.is_none()
                        && let Some((body, o)) = off_seat(&check, front, back)
                    {
                        // One of its two already stands in place for a feed out: the other is told its place there.
                        if feeds_out
                            && let Some(l) = admitted.as_ref()
                            && let Err((Some(n), _, placed)) = kept_feed(
                                &mut self.feeds_kept,
                                activity,
                                (part, [(front, stand.0), (back, stand.1)], now),
                                || {
                                    let ends = [(front, stand.0), (back, stand.1)];
                                    feed_out(
                                        &tree,
                                        &self.loads,
                                        c,
                                        town,
                                        (ground, fetched),
                                        part,
                                        l,
                                        ends,
                                        &take_from,
                                    )
                                },
                            )
                            && placed > 0
                        {
                            let ends = ((front, stand.0), (back, stand.1));
                            let asker = Some((a.body, town.ground));
                            let t = grip_told(n, ground, ends, &[], part, asker);
                            self.told = t.place;
                            return Err(t.refusal);
                        }
                        let here = check
                            .carriers
                            .iter()
                            .find(|e| e.body == body)
                            .map(|e| e.feet);
                        let to = here.map(|h| Vec3::new(o.to[0], h.y, o.to[1]));
                        let clear = here
                            .zip(to)
                            .is_some_and(|(h, to)| way_is_ground(c, town, ground, body, h, to));
                        if !clear {
                            return Err(refusal(
                                o.name,
                                format!(
                                    "{}; it has no straight way on the ground to within reach of that grip; next: \
                                     carry leave {}",
                                    o.words,
                                    show(activity)
                                ),
                            ));
                        }
                        let sides: Vec<(Id, Vec3)> =
                            beside.iter().map(|s| (s.body, s.feet)).collect();
                        let ends = ((front, f), (back, k));
                        let asker = Some((a.body, town.ground));
                        let t = grip_told(NoLift::OffGrip(o), ground, ends, &sides, part, asker);
                        self.told = t.place;
                        return Err(t.refusal);
                    }
                    if joined_take && fed_out.is_none() {
                        crate::assembly::out_of_reach(&check.carriers, check.from)?;
                    }
                    // #8511: a seated part leaves its place on a way clear of installed material, or stays seated.
                    self.ways_out.remove(&activity);
                    let (mut off_middle, mut planned_out) = (false, None);
                    let seated_in = tree
                        .handle(part)
                        .and_then(|h| tree.node(h))
                        .and_then(|n| Some((n.parent()?, n.slot())));
                    if let (Some(p), Some((node, slot))) = (fed_out, seated_in) {
                        // #9169: fed out, each leg swept and every hold judged by the feed's own admission.
                        let frame = replica::pose::Frame { node, slot };
                        planned_out = Some((frame, vec![p.start], reach, Some(p.fed)));
                    } else if a.verb == Verb::Unseat
                        && let Some(l) = admitted.as_ref()
                    {
                        let way = match way_out(
                            &tree,
                            &self.loads,
                            ground,
                            (activity, part),
                            l,
                            &check,
                            (slot, joined_take),
                        ) {
                            Ok(way) => way,
                            // #9169: no clear way from where its crew stands, and it is fed out from elsewhere:
                            // the one out of place is told where it stands for that.
                            Err(r) if feeds_out => {
                                let fed = kept_feed(
                                    &mut self.feeds_kept,
                                    activity,
                                    (part, [(front, stand.0), (back, stand.1)], now),
                                    || {
                                        let ends = [(front, stand.0), (back, stand.1)];
                                        feed_out(
                                            &tree,
                                            &self.loads,
                                            c,
                                            town,
                                            (ground, fetched),
                                            part,
                                            l,
                                            ends,
                                            &take_from,
                                        )
                                    },
                                );
                                let mut o = match fed {
                                    Err((Some(NoLift::OffGrip(o)), ..)) => o,
                                    // Fed out from nowhere: why, before its next step.
                                    Err((None, no, _)) => {
                                        let (met, next) = r
                                            .detail
                                            .split_once("; next: ")
                                            .unwrap_or((&r.detail, ""));
                                        let met =
                                            met.split(", its underside").next().unwrap_or(met);
                                        return Err(refusal(
                                            r.name,
                                            format!("{met}; not fed out: {no}; next: {next}"),
                                        ));
                                    }
                                    _ => return Err(r),
                                };
                                let why = r.detail.split(", its underside").next().unwrap_or("");
                                o.words = format!("{why}; {}", o.words);
                                let ends = ((front, stand.0), (back, stand.1));
                                let asker = Some((a.body, town.ground));
                                let t =
                                    grip_told(NoLift::OffGrip(o), ground, ends, &[], part, asker);
                                self.told = t.place;
                                return Err(t.refusal);
                            }
                            Err(r) => return Err(r),
                        };
                        if joined_take {
                            let mut at = check.from;
                            for &to in &way.legs {
                                if !reach_leg(&check.carriers, original, stride, at, to) {
                                    return Err(crate::assembly::way_blocked(None, format!("{} needs a stance that keeps every grip in reach; next: carry leave {}",show(part),show(activity))).refusal);
                                }
                                at = to;
                            }
                        }
                        off_middle = way.held;
                        if let (true, Some((node, slot))) = (way.legs.len() > 1, seated_in) {
                            let frame = replica::pose::Frame { node, slot };
                            planned_out = Some((frame, way.legs, reach, None));
                        }
                    }
                    let mut taken = asm.take(
                        &mut tree,
                        &self.activities,
                        &mut self.mint,
                        now,
                        by,
                        activity,
                        part,
                        (f, k),
                        ground,
                        a.verb == Verb::Unseat,
                        reach,
                        crew.as_ref(),
                    )?;
                    // #8511: its way to its carriers' middle is blocked and they reach it over where it sat: held there.
                    taken.held |= off_middle;
                    // The take is written: its planned track is kept for the commit ([`Engine::ways_out`]).
                    if let Some(way) = planned_out {
                        self.ways_out.insert(activity, way);
                    }
                    // Both ends were free of any track ([`crate::assembly::unseat_ends`]): each is carried on its walk now.
                    for w in &out {
                        if let Err(r) =
                            walk_track(c, ground, w).and_then(|track| c.carry(w.body, track))
                        {
                            eprintln!(
                                "worldd: {} did not walk out of its place: {r}",
                                show(w.body)
                            );
                        }
                    }
                    let (at, turn) = taken.to;
                    // #6152: a take its carriers all reach straight up holds its part there; any other at their middle.
                    let held = match taken.held {
                        true => Carry::straight_up(taken.from, taken.to),
                        false => taken.to,
                    };
                    face_holds(c, &taken.carriers, held);
                    // A crew's sides (0.135 C5) carry beside the part from where they stand at the take.
                    let sides = beside
                        .iter()
                        .map(|s| (s.body, Carry::place_of(f, k, s.feet)))
                        .collect::<Vec<_>>();
                    self.taking.insert(
                        activity,
                        (
                            ground,
                            at,
                            turn,
                            apart(f, k),
                            sides,
                            taken.from,
                            taken.lay,
                            taken.rested,
                            admitted,
                            a.verb == Verb::Unseat,
                            taken.held,
                        ),
                    );
                }
            }
            Verb::Lift | Verb::SetDown => {
                let activity = target("carry-needs-an-activity")?;
                // 0.135 C4: a carry is an activity whose kind has the slot a load rides in, for a thing.
                let kind = tree
                    .handle(activity)
                    .and_then(|h| tree.node(h))
                    .map(|n| n.kind().as_str().to_owned())
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                let carries = is_carry(&self.rules, &kind);
                if !carries {
                    return Err(refusal("not-a-carry", plain(&kind).to_owned()));
                }
                let members = self
                    .activities
                    .members(activity)
                    .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                if !members.iter().any(|m| m.body == a.body) {
                    return Err(not_a_carrier(&self.activities, activity, a.body));
                }
                // R107: its front and back are its holders first, at the ends their holds have.
                let members = by_holders(&tree, activity, members);
                let crew = members.len();
                let (front, back) = match members.as_slice() {
                    [f, b, ..] => (f.body, b.body),
                    _ => return Err(refusal("carry-needs-two", show(activity))),
                };
                // 0.135 C5: the members after the first two carry beside the load, in join order. Only a lift reads
                // where they stand: a set-down never waits on a side whose body is gone.
                let side_bodies: Vec<Id> = members[2..].iter().map(|m| m.body).collect();
                let holders: Vec<Id> = members.iter().map(|m| m.body).collect();
                if !self.activities.started(activity) {
                    // Never without its reason: a member held by another activity, say, or no accept yet.
                    let why = self.activities.unstarted_why(activity).unwrap_or_default();
                    return Err(refusal(
                        "activity-not-started",
                        format!("{}: {why}", show(activity)),
                    ));
                }
                let ((ground, f), (_, k)) = (stands(c, front)?, stands(c, back)?);
                // #8784: a lift is made with every member on one floor, read in that floor's frame; and never on a
                // floor that may move (a deck on a course), whose frame a carry does not follow yet.
                if a.verb == Verb::Lift && !self.carries.contains_key(&activity) {
                    one_floor(&tree, activity, ground, self.members_floor(c, activity))?;
                }
                // #9122: a carry reads its members in its own frame, wherever each stands.
                let (ground, f, k) = match self.carries.get(&activity).map(|k| k.ground) {
                    Some(g) => (
                        g,
                        stands_on(&tree, c, g, front)?,
                        stands_on(&tree, c, g, back)?,
                    ),
                    None => (ground, f, k),
                };
                // #5067: a lift or a set-down asked while the load is on its way down waits until it rests; a set-down
                // asked during the lift waits for the lift's end. #11174: one that somebody holds up ends for it
                // ([`Engine::lifts_given_up`]); with no room for the load, it is told who stands there.
                if a.verb == Verb::SetDown && self.ended_with_no_room(activity) {
                    let by = self.waiting_said.get(&activity).filter(|by| !by.is_empty());
                    let (why, next) = match by {
                        Some(by) => (
                            format!(
                                "{} stand{} where its load would rest, and nowhere beside is clear",
                                named(&tree, by),
                                if by.len() == 1 { "s" } else { "" }
                            ),
                            "it comes down once they stand clear",
                        ),
                        None => (
                            "no ground below its load or beside it is clear".to_owned(),
                            "it comes down once there is room",
                        ),
                    };
                    return Err(refusal(
                        replica::edit::BURIES,
                        format!(
                            "{}: {why}; next: ask them to stand clear, {next}",
                            show(activity)
                        ),
                    ));
                }
                if let Some(c) = self.carries.get(&activity)
                    && (c.lowering() || (a.verb == Verb::SetDown && c.lifting()))
                {
                    // #5373: a set-down asked while the load is already on its way down is already done.
                    if a.verb == Verb::SetDown && c.lowering() {
                        let board = c.board;
                        return self.already(
                            &mut tree,
                            a,
                            now,
                            (activity, board),
                            "carry:set-down",
                        );
                    }
                    self.hold(activity, a);
                    return Ok(());
                }
                // #7128: a lift or a landing waiting for its commit through the walkers' maps holds the crew's next
                // lift or set-down until it is written or refused.
                if self.carry_commits.contains_key(&activity)
                    || self.carry_landings.contains_key(&activity)
                {
                    self.hold(activity, a);
                    return Ok(());
                }
                let transfer = self
                    .mint
                    .mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
                if a.verb == Verb::Lift {
                    if let Some(c) = self.carries.get(&activity) {
                        // #5373: the same lift asked again (by another member, say) is already done.
                        let board = c.board;
                        if a.params.get(&1).and_then(|v| read_id(v).ok()) == Some(board) {
                            return self.already(
                                &mut tree,
                                a,
                                now,
                                (activity, board),
                                "carry:lift",
                            );
                        }
                        return Err(refusal("carry-lifted", show(activity)));
                    }
                    let sides = side_bodies
                        .iter()
                        .map(|b| stands(c, *b).map(|(_, at)| (*b, at)))
                        .collect::<R<Vec<_>>>()?;
                    let board = param_id(&a.params, 1, "lift-needs-a-thing")?;
                    let to = param_point(&a.params, 2, "lift-destination")?;
                    // #5412: the lift's own checks, by which a crew's `ready` is judged too.
                    // #8833: a carrier told where to stand for its grip: the place leaves with this act's refusal.
                    let asker = Some((a.body, town.ground));
                    let checked = self.lift_check(
                        c,
                        &tree,
                        slots,
                        ground,
                        ((front, f), (back, k)),
                        &sides,
                        crew,
                        board,
                        asker,
                        now,
                    );
                    let (load, lay, facing, beside) = match checked {
                        Ok(v) => v,
                        Err(t) => {
                            self.told = t.place;
                            return Err(t.refusal);
                        }
                    };
                    let audience = tree
                        .handle(activity)
                        .and_then(|h| tree.node(h))
                        .map(|n| n.audience())
                        .ok_or_else(|| refusal("activity-missing", show(activity)))?;
                    // #8446: a load lifted by two opposed side holds keeps its own place and turn and goes straight up.
                    let by_sides = self.by_side_holds(&tree, board, &load, lay.1, crew)?;
                    // #8486: so does one whose way to its carriers' middle goes through one of them.
                    let kept = by_sides || beside;
                    if kept {
                        // It is never turned to its carriers' line, and a way to a destination is searched for a load
                        // held along that line: not proven for this one.
                        if to.is_some() {
                            return Err(refusal(
                                "carry-unproven",
                                format!(
                                    "{}: a load lifted from beside it is held where it lies and not turned, so its way \
                                     to a destination is not proven; next: carry:lift it with no destination, then \
                                     walk it",
                                    show(board)
                                ),
                            ));
                        }
                        // The whole rise before it changes hands: past every fixed thing and seated part of its
                        // ground, low ones too, read as its carriers' floor has them and as its steps will. Read with
                        // the load lifted on a private copy, so its own resting box is not over it (on a slope that box
                        // is measured from the ground under it, not from its carriers' feet).
                        let mut projected = tree.frozen();
                        let mut preview = Carry::new(
                            activity,
                            board,
                            ground,
                            audience,
                            self.header.clone(),
                            self.rules.clone(),
                        );
                        preview.load = load;
                        preview.lift_as(&mut projected, now, f, k, lay, transfer, true)?;
                        let fixed = fixed_seated(&projected, &self.loads, ground)
                            .map_err(|e| refusal("carry-geometry", e))?
                            .0;
                        let floor = (f.y + k.y) / 2;
                        let from = load.lying(lay)?;
                        let up = Carry::straight_up(from, Carry::pose_at(f, k, load.carried)?);
                        sim::activity::carry::rise_way(
                            &fixed.seen_from(floor),
                            &load,
                            from,
                            up,
                            floor,
                        )?;
                    }
                    // The scene a lift is read against, when it is: with a destination (its way) or as any lift not
                    // taken by its sides (#8885). #5571: the parts seated on the ground are in the load's way too, but
                    // never the load's own resting box (#6494: a creator's edit records it on a load it places).
                    // The lift is made on a private copy first, so the scene reads the load as carried, and
                    // every other obstacle stays; neither its effects nor that carry enter the engine.
                    let fixed = if to.is_some() || !kept {
                        let mut projected = tree.frozen();
                        let mut preview = Carry::new(
                            activity,
                            board,
                            ground,
                            audience,
                            self.header.clone(),
                            self.rules.clone(),
                        );
                        preview.load = load;
                        preview.lift(&mut projected, now, f, k, lay, transfer)?;
                        Some(
                            fixed_seated(&projected, &self.loads, ground)
                                .map_err(|e| refusal("carry-geometry", e))?
                                .0,
                        )
                    } else {
                        None
                    };
                    if let (false, Some(fixed)) = (kept, &fixed) {
                        // #8885: any other lift brings the load into its carriers' hands between them. As it is
                        // carried there it meets no fixed thing or seated part in the heights between its top where it
                        // lies and its top as carried (a ceiling or a shelf over a tall thing), or nothing is written:
                        // one outline, once a lift, read as its steps will read it. What it already meets where it
                        // lies is not counted. Here and not in the checks a crew's `ready` shares, which run more
                        // often than a lift and build no scene.
                        let floor = (f.y + k.y) / 2;
                        sim::activity::carry::lift_way(
                            &fixed.seen_from(floor),
                            &load,
                            load.lying(lay)?,
                            Carry::pose_at(f, k, load.carried)?,
                            floor,
                        )
                        .map_err(|r| refusal(r.name, format!("{}: {}", show(board), r.detail)))?;
                    }
                    let fixed = if to.is_some() { fixed } else { None };
                    let xz = |v: Vec3| [v.x, v.z];
                    // 0.135 R2, off the clock: the way to a destination is swept, and when the straight way clips one
                    // that turns the load is searched, on the way thread; the lift waits for it, nothing written, and
                    // runs again when it comes back. A way asked for other inputs (a carrier moved since, the ground
                    // changed) is asked again.
                    let way = match (to, fixed) {
                        (Some(to), Some(fixed)) => {
                            let ask = WayAsk {
                                intent: a.id,
                                load,
                                // #8784: read from its carriers' height, as its steps will read it.
                                fixed: Arc::new(fixed.seen_from((f.y + k.y) / 2).into_owned()),
                                front: xz(f),
                                back: xz(k),
                                to: xz(to),
                                back_to: None,
                            };
                            match found {
                                Some((asked, way)) if asked.same(&ask) => way?,
                                _ => {
                                    self.waiting.insert(a.id, a.clone());
                                    self.asked.push(ask);
                                    return Ok(());
                                }
                            }
                        }
                        _ => None,
                    };
                    let mut carry = Carry::new(
                        activity,
                        board,
                        ground,
                        audience,
                        self.header.clone(),
                        self.rules.clone(),
                    );
                    carry.load = load;
                    let out_start = self.out.len();
                    // #5067: the lift is a track from where the load lies up into its carriers' hands, said at once.
                    // #7128: it is written with the walkers' maps at the next tick, so it starts then; one written
                    // later starts when it is ([`Engine::lift_written`]).
                    let start = now + sim::activity::carry::HOIST_TICK;
                    // #8446: kept where it lies or brought to its carriers' middle, decided once above.
                    let times = carry.lift_as(&mut tree, start, f, k, lay, transfer, kept)?;
                    if beside {
                        carry.held_beside();
                    }
                    carry.sides = sides
                        .iter()
                        .map(|(b, at)| (*b, Carry::place_of(f, k, *at)))
                        .collect();
                    self.take(&mut carry, Some((a.id, a.soul)));
                    self.activities.next = tree.next();
                    let by = (start, Actor::Soul(a.soul), Cause::Intent(a.id));
                    self.activities.carry_track(
                        &mut tree,
                        activity,
                        board,
                        "souls:lift",
                        times,
                        None,
                        by,
                    )?;
                    // #5067: who holds which grip, said with the lift; and each carrier turns to face its hold.
                    self.grip(&mut tree, activity, board, &carry.sides, grips::CARRY, by);
                    if let Some((holding, node)) = &facing {
                        face_holds(c, holding, *node);
                    }
                    // 0.135 R2: a way that turns the load is kept on the carry and said to its carriers after the lift.
                    if let Some(way) = way {
                        self.activities
                            .carry_way(&mut tree, activity, board, &way, by)?;
                        carry.way = way;
                    }
                    // #7128: the lift takes the load off its ground, so it is written with the walkers' maps, as a
                    // crew's take is: prepared off the clock, then committed in one transaction. Its carry begins
                    // when it is written ([`Engine::lift_written`]); the intent is answered then.
                    self.collect(Some((a.id, a.soul)));
                    let effects = self.out.split_off(out_start);
                    self.carry_ready.push(crate::assembly::Ready {
                        by: Some((a.id, a.soul)),
                        activity,
                        step: crate::assembly::Step::GenericLift,
                        effects,
                        holders: self.holders(activity),
                    });
                    self.carry_commits
                        .insert(activity, (carry, Some((a.id, a.soul))));
                } else {
                    let waits = self.waits_for_break_off(activity);
                    let points = self.slot_points();
                    let Some(carry) = self.carries.get_mut(&activity) else {
                        // #5373: a load the crew has set down already (asked again, or set down as its carry broke
                        // off), out of its hands and lying on the ground its carriers stand on, is already done.
                        if let Some(h) = holds_on(&tree, activity)
                            && tree
                                .handle(h.load)
                                .and_then(|n| tree.node(n))
                                .and_then(|n| n.parent())
                                == Some(ground)
                        {
                            return self.already(
                                &mut tree,
                                a,
                                now,
                                (activity, h.load),
                                "carry:set-down",
                            );
                        }
                        return Err(refusal("not-carried", show(activity)));
                    };
                    // #6501: a carry the world broke off and keeps while its landing is judged (#7408) comes down by
                    // that break-off; a set-down asked meanwhile waits for it, then is already done.
                    if waits {
                        self.hold(activity, a);
                        return Ok(());
                    }
                    // #9464: this build ended itself on this load twice, the last time as its crew asked.
                    let board = carry.board;
                    let tried = self.left.get(&activity).map(|l| l.tried);
                    if let Some(tried) = tried.filter(|t| t.for_good()) {
                        return Err(refusal(
                            crate::stalled::TOO_LONG,
                            format!(
                                "{}: working out where {} can rest has ended the world, so it stays held; \
                                 next: activity:leave, done at once where the others can hold it without you; else \
                                 it waits until {}",
                                show(activity),
                                show(board),
                                leave_waits_for(tried)
                            ),
                        ));
                    }
                    let work = self.work.clone();
                    let _on = work.on(activity, board);
                    // #7129: a load never lands on a body that does not hold it. Refused by the safety rule's name
                    // before the load moves, naming who stands there and the next step; the crew keeps holding.
                    let level = (f.y + k.y) / 2;
                    let in_way = under(
                        c,
                        &tree,
                        (ground, level),
                        &carry.landing(f, k)?,
                        &holders,
                        carry_room::PlacesNow {
                            points: &*points,
                            now,
                        },
                    );
                    if !in_way.is_empty() {
                        return Err(refusal(
                            replica::edit::BURIES,
                            format!(
                                "{}: {} stand{} where its load would rest; next: ask them to stand clear, or carry it \
                                 elsewhere, then carry:set-down {} again",
                                show(activity),
                                named(&tree, &in_way),
                                if in_way.len() == 1 { "s" } else { "" },
                                show(activity)
                            ),
                        ));
                    }
                    let by = (a.id, a.soul);
                    // #7353: never where its landing would be refused (a Soul it would cut off): judged off the clock
                    // before the load goes down, the crew holding it meanwhile, and refused by the guard's rule if so.
                    let planned = carry.planning_copy();
                    let mut shift = [0, 0];
                    let mut judged = self.judge_landing(&tree, &planned, now, |p, t| {
                        p.set_down(t, now, ground, f, k, Some(by), transfer)
                            .map(|_| ())
                    });
                    if near
                        && self.judges
                        && judged
                            .as_ref()
                            .is_err_and(|r| r.name == sim::activity::carry::UNBALANCED)
                    {
                        let crew = self.reaches(&tree, c, slots, activity);
                        let fixed = Fixed::of(&tree, ground).ok();
                        if crew.len() == holders.len()
                            && !crew.is_empty()
                            && let Some(fixed) = fixed
                        {
                            let places = carry_room::PlacesNow {
                                points: &*points,
                                now,
                            };
                            let bodies = |q: &sim::activity::carry::Quad| {
                                under(c, &tree, (ground, level), q, &[], places)
                            };
                            let rests = |q: &sim::activity::carry::Quad, band: [i64; 2]| {
                                crate::setdown::landing_blockers(
                                    &tree,
                                    (&self.entries, now),
                                    c,
                                    ground,
                                    q,
                                    band,
                                )
                                .is_ok_and(|v| v.is_empty())
                            };
                            for d in planned
                                .near_asides(&fixed, bodies, rests, PROBE_PLACES)
                                .unwrap_or_default()
                            {
                                let choice = self.judge_landing(&tree, &planned, now, |p, t| {
                                    p.set_down_by(t, now, ground, (f, k), Some(by), transfer, d)?;
                                    let h = p.hoist.as_ref().ok_or_else(|| {
                                        refusal("carry.landing-state", "no set-down track")
                                    })?;
                                    // Two translations at fixed yaw. The distance to
                                    // each hand is bounded by the endpoints of each leg.
                                    let across = Vec3::new(h.to.0.x, h.from.0.y, h.to.0.z);
                                    for point in [h.from, (across, h.from.1), h.to] {
                                        crate::assembly::out_of_reach(&crew, point)?;
                                    }
                                    Ok(())
                                });
                                if matches!(choice, Ok(Judged::Pending | Judged::Clear)) {
                                    shift = d;
                                    judged = choice;
                                    break;
                                }
                            }
                        }
                        if shift == [0, 0] {
                            return Err(refusal(
                                sim::activity::carry::UNBALANCED,
                                "the load would tip here. The crew is holding it and will try again when the ground below is clear.",
                            ));
                        }
                    }
                    match judged {
                        Ok(Judged::Clear) | Err(_) => {}
                        Ok(Judged::Pending) => {
                            self.hold(activity, a);
                            return Ok(());
                        }
                        Ok(Judged::Failed) => {
                            return Err(refusal(
                                EDIT_FAILED,
                                format!(
                                    "{}: where its load would rest could not be worked out, so the crew keeps holding \
                                     it; next: carry it elsewhere, then carry:set-down {} again",
                                    show(activity),
                                    show(activity)
                                ),
                            ));
                        }
                        Ok(Judged::Refused(found)) => {
                            let who: BTreeSet<Id> = found.iter().map(|u| u.soul).collect();
                            let rule = found.first().map_or(replica::edit::BURIES, |u| u.name);
                            return Err(refusal(
                                rule,
                                format!(
                                    "{}: its load would rest where {} could not walk out; next: carry it elsewhere, or \
                                     ask them to come out first, then carry:set-down {} again",
                                    show(activity),
                                    named(&tree, &who),
                                    show(activity)
                                ),
                            ));
                        }
                    }
                    let Some(carry) = self.carries.get_mut(&activity) else {
                        return Err(refusal("not-carried", show(activity)));
                    };
                    // A set-down's track straight down to rest, said at once; the load leaves the slot at its end.
                    let times =
                        carry.set_down_by(&tree, now, ground, (f, k), Some(by), transfer, shift)?;
                    let board = carry.board;
                    // Answered when the load rests. A new way down is a new wait (#9914).
                    self.answering.insert(activity, a.id);
                    self.load_said.remove(&activity);
                    self.activities.next = tree.next();
                    let w = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
                    self.activities.carry_track(
                        &mut tree,
                        activity,
                        board,
                        "souls:set-down",
                        times,
                        None,
                        w,
                    )?;
                    // A crew's part set down is no longer its own (0.135 A2).
                    if let Some(s) = self.asm.as_mut() {
                        s.ended(activity);
                    }
                }
            }
        }
        // #9110: a crew started on a standing part says whose hands are on it, before any kept hold on it ends.
        if matches!(a.verb, Verb::Accept | Verb::Join | Verb::Start)
            && let Some(t) = a.target
        {
            self.hold_on_part(
                &mut tree,
                (c, town),
                t,
                &[a.body],
                a.verb == Verb::Accept,
                (now, Actor::Soul(a.soul), Cause::Intent(a.id)),
            )?;
        }
        // A crew started on a part ends the kept holds on it (0.135 A2).
        if a.verb == Verb::Accept
            && let Some(t) = a.target
            && self.activities.started(t)
            && let Some(part) = tree
                .handle(t)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent())
        {
            self.unkeep(&mut tree, part, t, ask)?;
        }
        self.begin_moves(&mut tree, c, now);
        self.collect(Some((a.id, a.soul)));
        Ok(())
    }
}
