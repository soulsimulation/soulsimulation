//! Before a lift: who is ready, whose hold is kept, and what is checked.

use super::*;

impl Engine {
    /// Sets crew `activity`'s kept holders ([`sim::structure::F_KEPT`]) to `holding` on `tree`, its entry added to the
    /// activities' entries. With the first share kept of a hold, those said to be missing before are missing no more:
    /// they went from an earlier hold (#9776).
    pub(super) fn mark(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        audience: replica::world_model::Audience,
        holding: u64,
    ) -> R<()> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        if holding > 0 && kept_of(tree, activity) == 0 {
            self.missing.retain(|(a, _), _| *a != activity);
            self.back.retain(|(a, _), _| *a != activity);
        }
        let mut log =
            sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), tree.next());
        let set = Change::Set {
            node: activity,
            field: sim::structure::F_KEPT,
            to: Value::Uint(holding),
            by: None,
        };
        log.write(
            tree,
            now,
            vec![(
                activity,
                audience,
                Body::Changes(vec![ChangeRec {
                    change: set,
                    rest: Rest::new(),
                }]),
            )],
        )?;
        self.activities.stream.extend(log.parts.drain(..).flatten());
        self.activities.next = tree.next();
        Ok(())
    }

    /// Crew `activity`'s node, under the part it held, put where its members set that part down: at `position`, turned
    /// `orientation`, in the frame of `floor`, on the node a carry named there is made on ([`carry_ground`]: the open
    /// ground, over a building's floor too). Its entries are added to the activities' entries. A crew's node is there
    /// whenever it holds no part in its place, and its next take or lift moves it from there.
    pub(super) fn off_the_part(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        (activity, audience): (Id, replica::world_model::Audience),
        floor: Id,
        (position, orientation): (Vec3, replica::pose::Quat),
    ) -> R<()> {
        use replica::effects::{Body, TransferRec};
        use replica::pose::{Frame, Pose, Support};
        let missing = |id: Id| refusal("activity-missing", show(id));
        let at = |id: Id| tree.handle(id).ok_or_else(|| missing(id));
        let kind = tree
            .node(at(activity)?)
            .map(|n| n.kind().clone())
            .ok_or_else(|| missing(activity))?;
        let mut pose = Pose {
            frame: Frame {
                node: floor,
                slot: None,
            },
            position,
            orientation,
            support: Support::Surface {
                surface: floor,
                height: 0,
            },
        };
        let ground = carry_ground(tree, &self.rules, &kind, floor);
        if ground != floor {
            let x = sim::ground::scene::xform_to(tree, at(floor)?, at(ground)?)
                .map_err(|e| refusal("carry-pose", e))?;
            pose = sim::activity::carry::onto(&x, ground, pose)?;
        }
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        let leave = TransferRec::Leave {
            transfer,
            node: activity,
            lineage: self.header.lineage,
            zone: self.header.zone,
            pose,
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        };
        let mut log =
            sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), tree.next());
        let entries = vec![
            (activity, audience, Body::Transfer(leave)),
            (ground, audience, Body::Transfer(arrive)),
        ];
        log.write(tree, now, entries)?;
        self.activities.stream.extend(log.parts.drain(..).flatten());
        self.activities.next = tree.next();
        Ok(())
    }

    /// The lift's own checks (0.135 C2 to C5, #5067), written nothing: crew `activity`'s `crew` carriers, its front and
    /// back where they stand and its sides at `sides`, lifting `board` off `ground`. The load as it will be carried
    /// (turned round when the front stands at its − end), where it lay, and each carrier's hold to face; or the lift's
    /// refusal. #5412: a crew's `ready` is judged by these ([`Engine::ready_check`]). #8833: a carrier out of reach of
    /// its grip is told where to stand as a fact too when it is the one that asks, `asker` (its body, and the open
    /// ground, whose plan the words give alone); none asks for a check that only judges.
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    pub(super) fn lift_check(
        &self,
        c: &Controller,
        tree: &Tree,
        slots: &Slots,
        ground: Id,
        ((front, f), (back, k)): ((Id, Vec3), (Id, Vec3)),
        sides: &[(Id, Vec3)],
        crew: usize,
        board: Id,
        asker: Option<(Id, Id)>,
        now: Micros,
    ) -> Result<
        (
            Load,
            (Vec3, replica::pose::Quat),
            Option<(Vec<crate::assembly::Carrier>, (Vec3, replica::pose::Quat))>,
            bool,
        ),
        Told,
    > {
        // #8833: a carrier out of reach of its grip, with the place it stands at for the one that asks.
        let ends = ((front, f), (back, k));
        let no_lift = |n: NoLift| grip_told(n, ground, ends, sides, board, asker);
        // 0.135 C2: a load whose kind has an entry is checked as it states, before anything is written.
        let node = tree
            .handle(board)
            .and_then(|h| tree.node(h))
            .ok_or_else(|| refusal("lift-needs-a-thing", show(board)))?;
        // 0.135 C4: only a load, a kind whose entry states its grips and crew, is carried (#7136: and reads).
        self.readable(plain(node.kind().as_str()))?;
        let mut load = *self.loads.for_kind(node.kind().as_str()).ok_or_else(|| {
            refusal(
                "lift-not-a-load",
                format!("{} ({})", show(board), plain(node.kind().as_str())),
            )
        })?;
        // #8725: never from under a body that uses a place of it, or of a thing that rests on it.
        let by: Vec<Id> = [front, back]
            .into_iter()
            .chain(sides.iter().map(|s| s.0))
            .collect();
        slots.not_in_use(c, tree, board, &by)?;
        let pose = |e| refusal("carry-pose", format!("{e:?}"));
        load = for_ends(load, c, front, back)?;
        // Its middle, wherever its origin is (a laid-flat upright's is at its end).
        let (middle, axis, lay) = match (node.parent(), node.place()) {
            (Some(p), Some(at)) if p == ground => {
                let m = at.orientation.rotate(load.middle).map_err(pose)?;
                let middle = Vec3::new(at.position.x + m.x, 0, at.position.z + m.z);
                (
                    middle,
                    load.lies_along(at.orientation)?,
                    (at.position, at.orientation),
                )
            }
            _ => {
                // #12181: what one alone may carry too is carried one way at a time.
                if let Some(one) = sim::slots::hands::holder_of(c, tree, board) {
                    let (it, one) = (show(board), show(one));
                    return Err(refusal(
                        "carry-held-by-one",
                        format!(
                            "{one} has {it} in hand alone; next: {one} sets it down first (set-down {it} here), then \
                             both lift it"
                        ),
                    )
                    .into());
                }
                return Err(refusal(
                    "carry-grip-out-of-reach",
                    format!("{} is not on the floor its carriers stand on", show(board)),
                )
                .into());
            }
        };
        // Its grips along its own long axis; the front at its − end lifts it the other way round.
        let axis = match axis {
            Some(v)
                if i128::from(v[0]) * i128::from(f.x - k.x)
                    + i128::from(v[1]) * i128::from(f.z - k.z)
                    < 0 =>
            {
                load = load.reversed()?;
                Some([-v[0], -v[1]])
            }
            v => v,
        };
        let xz = |v: Vec3| [v.x, v.z];
        // E202: a refusal names the grip by its point name and where to stand for it.
        let names = self
            .grips
            .for_kind(node.kind().as_str())
            .map_or(&[][..], |g| &g[..]);
        load.lift_grips(crew, xz(f), xz(k), xz(middle), axis, names)
            .map_err(no_lift)?;
        let on_plan: Vec<(Id, [i64; 2])> = sides.iter().map(|(b, at)| (*b, xz(*at))).collect();
        load.side_grips(crew, xz(f), xz(k), xz(middle), axis, &on_plan, names)
            .map_err(no_lift)?;
        let mut facing = None;
        // #8486: held where it lies, off its carriers' middle, for on its way there it would go through one of them.
        let mut off_middle = None;
        // #5067: and each carrier within reach of the hold it will be said to have, the load lifted between
        // its front and its back: the lift admits no carrier a seating would then find out of reach.
        if let Some(grips) = self.grips.for_kind(node.kind().as_str()) {
            let stood = |body: Id, feet: Vec3| crate::assembly::Stood {
                body,
                feet,
                more: reach_more(c, body),
                reach: slots.reach_of(body),
            };
            let beside: Vec<_> = sides.iter().map(|(b, at)| stood(*b, *at)).collect();
            let lifted = crate::assembly::Crew {
                grips,
                load: &load,
                front: stood(front, f),
                back: stood(back, k),
                sides: &beside,
            };
            let holding = lifted.carriers(load.held()?)?;
            // #8800: each carrier, a side one too, with the hands its grip takes.
            hands_free(c, tree, &self.rules, board, needs(&holding))?;
            // E210: at the load's own height, its grips where a standing body holds it.
            let node = Carry::pose_at(f, k, load.carried)?;
            // #8446: by two opposed side holds the load is not brought between its carriers: it goes straight up
            // from where it lies, so each hand is judged at its own hold there and at carrying height, and nobody,
            // its carriers included, stands where it rises.
            let stations = match axis {
                Some(a) if crew == 2 => load.side_stations(names, xz(middle), a)?,
                _ => None,
            };
            let node = match stations {
                Some([back_at, front_at]) => {
                    let from = load.lying(lay)?;
                    let up = Carry::straight_up(from, node);
                    for at in [from, up] {
                        for h in &holding {
                            let Err(r) = crate::assembly::out_of_reach(std::slice::from_ref(h), at)
                            else {
                                continue;
                            };
                            let (who, to) = if h.body == front {
                                (sim::activity::carry::Holder::Front, front_at)
                            } else {
                                (sim::activity::carry::Holder::Back, back_at)
                            };
                            return Err(no_lift(NoLift::OffGrip(OffGrip {
                                name: "carry-grip-out-of-reach",
                                words: r.detail,
                                who,
                                to,
                            })));
                        }
                    }
                    let places_at = carry_room::places_at(tree, c, Some(&*self.slot_points()), now);
                    lift_room::bodies_clear(tree, c, ground, &load, [from, up], &places_at)?;
                    up
                }
                None => {
                    // The lift's own name, whichever check found it.
                    let named = |n: NoLift| match n {
                        NoLift::Refused(r) => {
                            NoLift::Refused(refusal("carry-grip-out-of-reach", r.detail))
                        }
                        NoLift::OffGrip(o) => NoLift::OffGrip(OffGrip {
                            name: "carry-grip-out-of-reach",
                            ..o
                        }),
                    };
                    lifted
                        .reach_told(load.held()?, node, xz(middle), axis)
                        .map_err(|n| no_lift(named(n)))?;
                    crate::assembly::out_of_reach(&holding, node)
                        .map_err(|r| refusal("carry-grip-out-of-reach", r.detail))?;
                    let from = load.lying(lay)?;
                    let ends = [(front, f), (back, k)];
                    let crew = holders_stand(c, ends.iter().chain(sides));
                    // One that stands turns flat between them: its turn is no track this can put right, so it is as it was.
                    let met = match axis {
                        Some(a) => sim::activity::carry::clear::meets(&load, &[from, node], &crew)?
                            .map(|met| (met, a)),
                        None => None,
                    };
                    match met {
                        None => node,
                        Some((met, line)) => {
                            // Straight up from where it lies, when every hand reaches it all the way.
                            let kept = load.held_as_it_lies(lay.1, node.1)?;
                            let holding = lifted.carriers(kept.held()?)?;
                            let from = kept.lying(lay)?;
                            let up = Carry::straight_up(from, node);
                            let reached = [from, up]
                                .iter()
                                .all(|at| crate::assembly::out_of_reach(&holding, *at).is_ok());
                            if !reached
                                || sim::activity::carry::clear::meets(&kept, &[from, up], &crew)?
                                    .is_some()
                            {
                                let places = load.places().map(|p| {
                                    Load::stand_at(xz(middle), line, [p, 0]).map(|v| v / 1000)
                                });
                                return Err(through_holder(board, met, ends, places).into());
                            }
                            lift_room::others_clear(
                                tree,
                                c,
                                ground,
                                &kept,
                                [from, up],
                                &crew,
                                Some(&*self.slot_points()),
                                now,
                            )?;
                            off_middle = Some((kept, holding));
                            up
                        }
                    }
                }
            };
            facing = Some((holding, node));
        }
        if let Some((kept, holding)) = off_middle {
            return Ok((kept, lay, facing.map(|(_, node)| (holding, node)), true));
        }
        Ok((load, lay, facing, false))
    }

    /// Whether a crew of `crew` lifts `board`, lying turned `lay` and read as `load`, by two opposed side holds
    /// (#8446, [`Load::side_holds`]): straight up from where it lies and held there off its carriers
    /// ([`Carry::lift_as`]), never brought to their middle.
    pub(super) fn by_side_holds(
        &self,
        tree: &Tree,
        board: Id,
        load: &Load,
        lay: replica::pose::Quat,
        crew: usize,
    ) -> R<bool> {
        let Some(names) = tree
            .handle(board)
            .and_then(|h| tree.node(h))
            .and_then(|n| self.grips.for_kind(n.kind().as_str()))
        else {
            return Ok(false);
        };
        Ok(crew == 2 && load.lies_along(lay)?.is_some() && load.side_holds(names)?.is_some())
    }

    /// The part or load crew `activity` was opened on (#5373, #5412): its node's parent, when that is a part or a load.
    pub(super) fn opened_on(&self, tree: &Tree, activity: Id) -> Option<Id> {
        let p = tree.handle(activity).and_then(|h| tree.node(h))?.parent()?;
        let kind = tree
            .handle(p)
            .and_then(|h| tree.node(h))?
            .kind()
            .as_str()
            .to_owned();
        let part = self.asm.as_ref().is_some_and(|s| s.is_part(&kind));
        (part || self.loads.for_kind(&kind).is_some()).then_some(p)
    }

    /// Whether activity `a` on `tree` is a crew: its kind has the slot a load rides in, for a thing (0.135 C4).
    pub(super) fn is_crew(&self, tree: &Tree, a: Id) -> bool {
        tree.handle(a)
            .and_then(|h| tree.node(h))
            .and_then(|n| self.rules.kinds.get(n.kind().as_str()))
            .is_some_and(|k| {
                k.owner == "activity"
                    && k.slots
                        .get(&sim::activity::carry::SLOT)
                        .is_some_and(|s| s.contains("thing"))
            })
    }

    /// Whether crew `activity` is ready (#5412, T3b.2), written nothing: every place its load needs is held and each
    /// holder stands where the load's next step takes it from, judged by that step's own checks against the crew's
    /// load: the part it holds, else the load it was opened on ([`Engine::opened_on`]), else its load field
    /// ([`named_load`]). A crew that holds or is taking its load already, is setting it in, or knows no load, is not
    /// ready, nor is one not started (the lift and the take both ask for that). The step is `part:take` for a part,
    /// judged by the take's checks (its crew's size, then [`crate::assembly::Assembly::take_check`]; a part seated in
    /// a bay is never ready, its unseat being judged by the structure rule at its commit), and `carry:lift` for any
    /// other load ([`Engine::lift_check`]). → the load and its step, or the refusal that step would get now.
    fn ready_check(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
        now: Micros,
    ) -> R<(Id, &'static str)> {
        let holds = crate::assembly::in_slot(tree, activity, sim::activity::carry::SLOT);
        if holds.is_some()
            || self.carries.contains_key(&activity)
            || self.taking.contains_key(&activity)
            || self.asm.as_ref().is_some_and(|s| s.busy(activity))
        {
            return Err(refusal("carry-lifted", show(activity)));
        }
        let load = self
            .opened_on(tree, activity)
            .or_else(|| named_load(tree, activity))
            .ok_or_else(|| refusal("crew.no-load", show(activity)))?;
        let members = by_holders(
            tree,
            activity,
            self.activities
                .members(activity)
                .ok_or_else(|| refusal("activity-missing", show(activity)))?,
        );
        let (front, back) = match members.as_slice() {
            [f, b, ..] => (f.body, b.body),
            _ => return Err(refusal("carry-needs-two", show(activity))),
        };
        // Both steps ask for a started crew: the lift itself, the take at its commit (`Seating::take`'s crew check).
        if !self.activities.started(activity) {
            return Err(refusal("activity-not-started", show(activity)));
        }
        let ((ground, f), (_, k)) = (stands(c, front)?, stands(c, back)?);
        let sides = members[2..]
            .iter()
            .map(|m| stands(c, m.body).map(|(_, at)| (m.body, at)))
            .collect::<R<Vec<_>>>()?;
        let kind = tree
            .handle(load)
            .and_then(|h| tree.node(h))
            .map(|n| plain(n.kind().as_str()).to_owned())
            .ok_or_else(|| refusal("crew.no-load", show(load)))?;
        self.readable(&kind)?;
        if self.held_boxes.contains(&kind) || crate::assembly::stored_held_box(tree, load) {
            return Err(crate::assembly::held_part_unproven(
                tree, activity, load, false, None,
            ));
        }
        let Some(asm) = self.asm.as_ref().filter(|s| s.is_part(&kind)) else {
            // It only judges whether the crew is ready: nobody is answered, so no place is made.
            self.lift_check(
                c,
                tree,
                slots,
                ground,
                ((front, f), (back, k)),
                &sides,
                members.len(),
                load,
                None,
                now,
            )
            .map_err(Told::words_only)?;
            return Ok((load, "carry:lift"));
        };
        // The take's own: as many as carry it and no more than its grips take (0.135 C5, C6), then the assembly's.
        if let Some(l) = self.loads.get(&kind) {
            let n = members.len();
            if (n as u64) < l.crew {
                return Err(refusal(
                    "carry-crew-too-small",
                    format!("{n}; it takes {}", l.crew),
                ));
            }
            if n > l.most() {
                return Err(refusal(
                    "carry-crew-too-large",
                    format!("{n}; its grips take {}", l.most()),
                ));
            }
        }
        let stood = |body: Id, feet: Vec3| crate::assembly::Stood {
            body,
            feet,
            more: reach_more(c, body),
            reach: slots.reach_of(body),
        };
        let beside: Vec<_> = sides.iter().map(|(b, at)| stood(*b, *at)).collect();
        let admitted = self
            .loads
            .get(&kind)
            .map(|l| for_ends(*l, c, front, back))
            .transpose()?;
        let crew = match (self.grips.get(&kind), admitted.as_ref()) {
            (Some(grips), Some(l)) => Some(crate::assembly::Crew {
                grips,
                load: l,
                front: stood(front, f),
                back: stood(back, k),
                sides: &beside,
            }),
            _ => None,
        };
        // A part seated in a bay is never said ready (#5412 review): its unseat is judged at its commit by the
        // structure rule (B18, `Seating::write`), which this check does not run; `take_check` refuses it
        // `part.seated`.
        let (taken, _) = asm.take_check(
            tree,
            &self.activities,
            activity,
            load,
            (f, k),
            ground,
            false,
            slots.shared_reach(&[front, back]),
            crew.as_ref(),
        )?;
        hands_free(c, tree, &self.rules, load, needs(&taken.carriers))?;
        Ok((load, "part:take"))
    }

    /// #5412 (T3b.2): each crew that has become ready ([`Engine::ready_check`]) says so once, the world's word
    /// `souls:activity-ready`, `{1: activity, 2: load, 3: the step it is ready for}`, to its members wherever they
    /// stand; it says it again only once it has stopped being ready and is ready again.
    pub(super) fn ready_tick(
        &mut self,
        live: &Tree,
        tree: &mut Option<Tree>,
        c: &Controller,
        slots: &Slots,
        now: Micros,
    ) {
        let crews: Vec<Id> = self
            .activities
            .ids()
            .into_iter()
            .filter(|a| self.is_crew(live, *a))
            .collect();
        self.ready.retain(|a| crews.contains(a));
        for a in crews {
            let Ok((load, step)) = self.ready_check(live, c, slots, a, now) else {
                self.ready.remove(&a);
                continue;
            };
            if self.ready.contains(&a) {
                continue;
            }
            let tr = tree.get_or_insert_with(|| live.frozen());
            self.activities.next = tr.next();
            let by = (now, Actor::World, Cause::World);
            // Kept as said only once written: a word not written is tried again at the next tick.
            match self
                .activities
                .load_word(tr, a, load, "souls:activity-ready", step, by)
            {
                Ok(()) => {
                    self.ready.insert(a);
                }
                Err(r) => eprintln!("worldd: {} did not say it is ready: {r}", show(a)),
            }
        }
    }

    /// Sets crew `activity`'s goal ([`sim::activity::carry::F_GOAL`], #5373) and, #5412, its load
    /// ([`sim::activity::carry::F_LOAD`]) to `sets` on `tree`, in one entry added to the activities' entries: the goal
    /// `[bay, slot]`, or `[]` once it is reached or its load is set down; the load `[load]` or `[]`.
    pub(super) fn set_goal(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        activity: Id,
        sets: Vec<(u64, Value)>,
    ) -> R<()> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        let audience = tree
            .handle(activity)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let mut log =
            sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), tree.next());
        let body = Body::Changes(
            sets.into_iter()
                .map(|(field, to)| ChangeRec {
                    change: Change::Set {
                        node: activity,
                        field,
                        to,
                        by: None,
                    },
                    rest: Rest::new(),
                })
                .collect(),
        );
        log.write(tree, now, vec![(activity, audience, body)])?;
        self.activities.stream.extend(log.parts.drain(..).flatten());
        self.activities.next = tree.next();
        Ok(())
    }

    /// A crew's step `a` asked again once it is done or under way (#5373, T3.4): answered by the world's word
    /// `souls:already-done`, `{1: activity, 2: load, 3: the step's verb}`, to the crew's audience, and nothing else is
    /// written. A take or a seating, answered at its commit otherwise, is answered with it.
    pub(super) fn already(
        &mut self,
        tree: &mut Tree,
        a: &Act,
        now: Micros,
        (activity, load): (Id, Id),
        step: &'static str,
    ) -> R<()> {
        self.activities.next = tree.next();
        let by = (now, Actor::Soul(a.soul), Cause::Intent(a.id));
        self.activities
            .load_word(tree, activity, load, "souls:already-done", step, by)?;
        if a.verb.deferred() {
            self.answered.push(a.id);
        }
        self.collect(Some((a.id, a.soul)));
        Ok(())
    }

    /// Another crew, `activity`, holds `part` now, or has taken or unseated it (0.135 A2): every kept hold on it (its
    /// last holder gone, [`Engine::holder_left`]) ends, its node removed and forgotten, for `ask`.
    /// #9110: crew `activity`, started on a standing part of an assembly (a hold crew made by an offer on it, a
    /// teardown's holders), says whose hands are on it: its holds, [`grips::HELD`], name each member whose hands are
    /// free for it and that stands within a grip's reach of its end, in join order, on the end of the part nearer where
    /// it stands, at a standing body's height ([`grips::standing`]). A member that joins later, its hands free and in
    /// reach, has its hold added; one whose hands are full, or that stands out of reach, holds nothing and is named by
    /// no hold: membership alone holds nothing. Holds a crew already says on the part in another phase (a raise's, a
    /// seating's) are its own steps' and are left to them; holds it let go ([`grips::RELEASED`]) stay let go, never
    /// taken again by a later member's join.
    ///
    /// A member out of reach is told so, not left believing it holds: for `asker` (the member whose act or whose
    /// walk's end this is), when it stands out of reach with its hands free, the world says `souls:hold-out-of-reach`
    /// on the crew, naming it and the point on its ground where it stands to hold its end
    /// ([`grips::stance_for`]), or, that one taken, the nearest clear one ([`holder_there::hold_from`], #9470). Its hold
    /// is taken when its own walk ends in reach ([`Engine::walk_ended`]).
    pub(super) fn hold_on_part(
        &mut self,
        tree: &mut Tree,
        (c, town): (&Controller, &sim::walk::town::Town),
        activity: Id,
        askers: &[Id],
        all: bool,
        by: (Micros, Actor, Cause),
    ) -> R<()> {
        if !self.activities.started(activity) {
            return Ok(());
        }
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let Some(n) = node(activity) else {
            return Ok(());
        };
        let crew = self
            .asm
            .as_ref()
            .is_some_and(|s| s.structure().is_crew(n.kind().as_str()));
        let Some(part) = n.parent().filter(|_| crew) else {
            return Ok(());
        };
        let Some(p) = node(part).filter(|p| p.slot().is_some()) else {
            return Ok(());
        };
        let kind = p.kind().as_str().to_owned();
        let Some(half) = self.half_width(tree, part) else {
            return Ok(());
        };
        let mut h = match holds_on(tree, activity) {
            Some(h) if h.load == part && h.phase == grips::HELD => h,
            Some(h) if h.load == part => return Ok(()),
            _ => grips::Holds {
                load: part,
                phase: grips::HELD.to_owned(),
                since: by.0,
                until: None,
                holds: Vec::new(),
            },
        };
        let grips_of = self.grips.for_kind(&kind).cloned().unwrap_or_default();
        let members: Vec<Id> = self
            .activities
            .members(activity)
            .unwrap_or_default()
            .iter()
            .map(|m| m.body)
            .collect();
        let before = h.holds.len();
        let mut stand_at = Vec::new();
        // #9142: in a crew of more than two, two on one end never hold one place: the later one's hands are as far below
        // as after a raise ([`grips::standing`]).
        let most_below = match members.len() {
            0..=2 => 0,
            n => n as i64,
        };
        for b in members {
            if h.holds.iter().any(|x| x.body == b) {
                continue;
            }
            let full = hands_free(c, tree, &self.rules, part, std::iter::once((b, 2))).is_err();
            // Its end of the part: the side of the part's own frame it stands on. Its hands go on that end only when it
            // stands within a grip's reach of them on the plan ([`sim::activity::carry::GRIP_REACH`], as a lift asks):
            // a member standing farther off, or one whose place is not known, holds nothing and is named by no hold.
            let found = c.body(b).and_then(|m| {
                let x = holding_stance::part_pose(tree, part, m.pose.frame.node)?;
                let side = if holding_stance::inverse(x, m.pose.position)?.x < 0 {
                    -1
                } else {
                    1
                };
                let below = |k: i64| {
                    let y = |y: i64| (y - k * grips::HOLD_BELOW).max(0);
                    grips::HOLD_HANDS.map(|at| Vec3::new(side * half.x, y(at), 0))
                };
                let taken = |k: &i64| h.holds.iter().any(|o| o.hands == below(*k));
                let hands = below((0..=most_below).find(|k| !taken(k)).unwrap_or(0));
                let at = [x.point(hands[0]).ok()?, x.point(hands[1]).ok()?];
                Some((
                    side,
                    hands,
                    stance_reaches(m.pose.position, &[], at),
                    (x, m.pose.frame.node),
                ))
            });
            let Some((side, hands, reaches, (x, ground))) = found else {
                continue;
            };
            if !reaches {
                // Out of reach: where it stands to hold its end, for the member this act or walk's end is of; at an
                // accept, for every member, each told of itself alone, once for that accept.
                if all || askers.contains(&b) {
                    let hold = grips::Hold {
                        body: b,
                        grip: String::new(),
                        at: hands[0],
                        hands,
                    };
                    let ends = [x.point(hands[0]), x.point(hands[1])];
                    if let Some((at, _)) = grips::stance_for(&hold, body_class(c, b))
                        && let Ok(at) = x.point(at)
                        && let [Ok(h), Ok(k)] = ends
                    {
                        // Its end is the one on the side it stands on: a point on the other side is the other end's.
                        let own = |p: Vec3| {
                            holding_stance::inverse(x, p).is_some_and(|q| (q.x < 0) == (side < 0))
                        };
                        let (at, by_way) =
                            holder_there::hold_from((c, town), (b, ground), at, [h, k], &own);
                        stand_at.push((b, ground, at, full, by_way));
                    }
                }
                continue;
            }
            // In reach with its hands full it holds nothing, and is named by no hold: told so as one out of reach is,
            // the point its own place (it frees its hands where it stands).
            if full {
                if (all || askers.contains(&b))
                    && let Some(m) = c.body(b)
                {
                    stand_at.push((b, ground, m.pose.position, true, None));
                }
                continue;
            }
            let grip = grips_of
                .iter()
                .filter(|g| g.at.x.signum() == side)
                .max_by_key(|g| g.at.x.abs())
                .or(grips_of.first());
            h.holds.push(grips::Hold {
                body: b,
                grip: grip.map_or("hold".to_owned(), |g| g.name.clone()),
                at: grip.map_or(hands[0], |g| g.at),
                hands,
            });
        }
        for (body, ground, at, full, by_way) in stand_at {
            // Its own word (#9552): acted by itself and, at a walk's end, caused by its own join, so whose act or walk
            // it came of is not in it.
            let own = self.activities.members(activity).unwrap_or_default();
            let own = own.iter().find(|m| m.body == body);
            let by = match own.map(|m| (Actor::Soul(m.soul), Cause::Intent(m.intent))) {
                Some((actor, join)) if actor != by.1 => {
                    (by.0, actor, if all { by.2 } else { join })
                }
                _ => by,
            };
            // One a member may not see is "somebody", never named (#9552).
            let named = |id: Id| self.told_of(tree, activity, id).then_some(id);
            let holders: Vec<Option<Id>> = h.holds.iter().map(|k| named(k.body)).collect();
            let by_way = by_way.map(named);
            self.activities.next = tree.next();
            self.activities.hold_out_of_reach(
                tree,
                activity,
                part,
                body,
                (ground, at, full, &holders, by_way),
                by,
            )?;
        }
        if h.holds.len() == before {
            return Ok(());
        }
        self.activities.next = tree.next();
        self.activities.carry_grips(tree, activity, &h, by)
    }

    /// `body`'s own walk ended (#9110): noted, for the holds taken once this tick ([`Engine::walk_ends_hold`]).
    pub fn walk_ended(&mut self, body: Id) {
        self.let_go.remove(&body);
        if !self.walk_ends.contains(&body) {
            self.walk_ends.push(body);
        }
    }

    /// The holds of the bodies whose own walks ended since the last call (#9110), taken once a tick: each started crew
    /// on a part of an assembly that one or more of them is a member of writes its holds once
    /// ([`Engine::hold_on_part`]), naming every member now within reach with its hands free, caused by the join of
    /// the first of them; each of them still out of reach is told where to stand. One write a crew, so two members
    /// whose walks end in one tick both hold (#9152: each on its own copy of the tree, the second write would have
    /// replaced the first). An event, never a scan: only a walk's end asks. The entries wait in [`Engine::out`].
    pub fn walk_ends_hold(
        &mut self,
        live: &Tree,
        c: &Controller,
        town: &sim::walk::town::Town,
        now: Micros,
    ) {
        let ended = std::mem::take(&mut self.walk_ends);
        if ended.is_empty() {
            return;
        }
        let crews: Vec<(Id, Id, Id, Vec<Id>)> = self
            .activities
            .memberships()
            .filter_map(|(a, _, ms)| {
                let of: Vec<Id> = ms
                    .iter()
                    .map(|m| m.body)
                    .filter(|b| ended.contains(b))
                    .collect();
                let first = ms.iter().find(|m| ended.contains(&m.body))?;
                Some((a, first.soul, first.intent, of))
            })
            .filter(|(a, _, _, _)| {
                // A crew on a seated part only: nothing else is read or copied for a walk's end.
                let node = |id: Id| live.handle(id).and_then(|h| live.node(h));
                self.activities.started(*a)
                    && node(*a)
                        .and_then(|n| n.parent())
                        .and_then(node)
                        .is_some_and(|p| p.slot().is_some())
            })
            .collect();
        for (activity, soul, intent, of) in crews {
            // The hands as this tick has left them so far (#9223).
            let mut tree = self.as_written(live).unwrap_or_else(|| live.frozen());
            let by = (now, Actor::Soul(soul), Cause::Intent(intent));
            match self.hold_on_part(&mut tree, (c, town), activity, &of, false, by) {
                Ok(()) => self.collect(Some((intent, soul))),
                Err(e) => eprintln!(
                    "worldd: {}'s holds at a walk's end were not said: {e}",
                    show(activity)
                ),
            }
        }
    }

    pub(super) fn unkeep(&mut self, tree: &mut Tree, part: Id, activity: Id, ask: Ask) -> R<()> {
        let kept: Vec<Id> = tree
            .handle(part)
            .and_then(|h| tree.children(h))
            .unwrap_or(&[])
            .iter()
            .filter_map(|h| tree.node(*h))
            .filter(|n| n.id() != activity)
            // Only a crew's node is a kept hold.
            .filter(|n| self.asm.as_ref().is_some_and(|s| s.structure().is_crew(n.kind().as_str())))
            .filter(|n| {
                matches!(n.fields().get(&sim::structure::F_KEPT), Some(Value::Uint(k)) if *k > 0)
            })
            .map(|n| n.id())
            .collect();
        for k in kept {
            self.activities.next = tree.next();
            self.activities.forget(tree, k, ask)?;
            if let Some(s) = self.asm.as_mut() {
                s.ended(k);
            }
        }
        Ok(())
    }

    /// The parts of `part`'s bay joined to it (B18's joints): each would hang by it.
    pub(super) fn joined_in_bay(&self, tree: &Tree, part: Id) -> Vec<Id> {
        let Some(s) = self.asm.as_ref().map(|a| a.structure()) else {
            return Vec::new();
        };
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let Some(ph) = tree.handle(part) else {
            return Vec::new();
        };
        let bay = node(part).and_then(|n| n.parent());
        let mut out = Vec::new();
        for e in tree.links_of(ph).unwrap_or(&[]) {
            if !s.joint_link(tree, e.link) {
                continue;
            }
            let Some((_, ends, _, _)) = tree.link(e.link) else {
                continue;
            };
            let other = if ends[0] == part { ends[1] } else { ends[0] };
            let in_bay =
                node(other).is_some_and(|n| s.is_part(n.kind().as_str()) && n.parent() == bay);
            if in_bay && !out.contains(&other) {
                out.push(other);
            }
        }
        out
    }

    /// The entries undoing `part`'s joints, each written by the node that owns the link (as an unseat undoes them).
    pub(super) fn joints_of(
        &self,
        tree: &Tree,
        part: Id,
        audience: replica::world_model::Audience,
    ) -> Vec<sim::slots::hands::Entry> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        let Some(s) = self.asm.as_ref().map(|a| a.structure()) else {
            return Vec::new();
        };
        let Some(ph) = tree.handle(part) else {
            return Vec::new();
        };
        tree.links_of(ph)
            .unwrap_or(&[])
            .iter()
            .filter(|e| s.joint_link(tree, e.link))
            .filter_map(|e| {
                let (_, ends, owner, _) = tree.link(e.link)?;
                let by = ends[usize::from(owner == replica::world_model::End::Second)];
                Some((
                    by,
                    audience,
                    Body::Changes(vec![ChangeRec {
                        change: Change::Unlink { link: e.link },
                        rest: Rest::new(),
                    }]),
                ))
            })
            .collect()
    }

    /// Where a retiring last holder `body` sets its seated `part` down on `ground` (0.135 A2): laid beside its bay
    /// when it is within reach and a side is free ([`Engine::lay_place`], `souls:holder-left`); else laid flat where
    /// it stands, as its entry lays it, when that resting outline is clear (`souls:holder-left-flat`); else left
    /// standing as it is (`souls:holder-left-standing`). Either of the last two rests on the part's own base, the
    /// ground under it (raised or sloped terrain included). Its load, the middle of its resting place at carrying
    /// height (C3's set-down takes it down from there), its turn, and why; `None` when it has no place on `ground`.
    pub(super) fn holder_rest(
        &self,
        tree: &Tree,
        c: &Controller,
        body: Id,
        part: Id,
        ground: Id,
    ) -> Option<(Load, Vec3, replica::pose::Quat, &'static str)> {
        if let Ok((_, place, yaw, load)) = self.lay_place(tree, c, body, part, true, &[]) {
            return Some((load, place, yaw, "souls:holder-left"));
        }
        let entry = tree
            .handle(part)
            .and_then(|h| tree.node(h))
            .and_then(|n| self.loads.for_kind(n.kind().as_str()).copied())
            .unwrap_or_else(Load::board);
        let st = tree
            .handle(part)
            .zip(tree.handle(ground))
            .and_then(|(p, g)| sim::ground::scene::xform_to(tree, p, g).ok())?;
        let ax = st
            .rot
            .rotate(Vec3::new(1_000_000, 0, 0))
            .map_or([1_000_000, 0], |v| [v.x, v.z]);
        let yaw = sim::activity::carry::yaw_toward(ax).unwrap_or(replica::pose::Quat::IDENTITY);
        let a = [
            (i128::from(ax[0]) * i128::from(entry.half_length) / 1_000_000) as i64,
            (i128::from(ax[1]) * i128::from(entry.half_length) / 1_000_000) as i64,
        ];
        let flat = sim::activity::carry::outline(
            [st.pos.x + a[0], st.pos.z + a[1]],
            [st.pos.x - a[0], st.pos.z - a[1]],
            &entry,
        );
        let over = Vec3::new(st.pos.x, st.pos.y + entry.carried, st.pos.z);
        if self.room_at(tree, c, ground, part, &flat, body) {
            return Some((entry, over, yaw, "souls:holder-left-flat"));
        }
        let standing = Load {
            turn: st.rot,
            middle: Vec3::ZERO,
            rest: 0,
            ..entry
        };
        Some((
            standing,
            over,
            replica::pose::Quat::IDENTITY,
            "souls:holder-left-standing",
        ))
    }
}
