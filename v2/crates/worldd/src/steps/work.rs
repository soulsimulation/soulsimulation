//! Who works on what: work begun, crews that wait and what they wait for.

use super::*;

impl Engine {
    /// Prepare on a disposable tree. Until start succeeds there are no claims, and on
    /// refusal neither a partial crew nor its proposal can be seen by the next build.
    pub(super) fn start_work(
        &mut self,
        tree: &mut Tree,
        (c, town): (&mut Controller, &sim::walk::town::Town),
        kind: &Name,
        (parent, ground, plan, slot, part): (Id, Id, Id, Option<u64>, Id),
        (hands, above): (&[&Member], &[&Member]),
        now: Micros,
    ) -> R<()> {
        use sim::activity::carry::{F_GOAL, F_LOAD};
        let entry = self
            .kinds
            .iter()
            .find(|k| &k.name == kind)
            .ok_or_else(|| refusal("activity-kind-unknown", kind.as_str()))?;
        let revision = entry.revision;
        // #9142: those who take the part over on a floor above are in the crew, apart from those who carry it (#5434).
        let apart = entry
            .roles
            .iter()
            .find(|r| self.activities.is_apart(&r.name));
        let apart = apart.map(|r| r.name.clone());
        if apart.is_none() && !above.is_empty() {
            return Err(refusal("activity-role-unknown", kind.as_str()));
        }
        let ask = |m: &Member| Ask {
            soul: m.soul,
            intent: m.intent,
            at: now,
        };
        for a in self.activities.ids() {
            if member_parent(tree, a).is_some()
                && (named_load(tree, a) == Some(part)
                    || slot.is_some_and(|slot| goal_of(tree, a) == Some((plan, slot))))
            {
                return Err(refusal("member.part-assigned", show(part)));
            }
        }
        let first = ask(hands[0]);
        let mut tr = tree.frozen();
        let start = self.activities.stream.len();
        self.activities.next = tr.next();
        let child = self
            .activities
            .propose(&mut tr, &mut self.mint, first, kind, ground)?;
        let result = (|| {
            let mark = self.activities.stream.len();
            // #7793: a crew that takes a part out names its part and no place: a goal is a place to fill. A crew formed
            // on the part itself holds it and names nothing.
            let mut fields = vec![(F_MEMBER_ACTIVITY, parent.to_value())];
            if ground != part {
                fields.push((F_LOAD, Value::Array(vec![part.to_value()])));
            }
            if let Some(slot) = slot {
                let goal = Value::Array(vec![plan.to_value(), Value::Uint(slot)]);
                fields.insert(1, (F_GOAL, goal));
            }
            self.set_goal(&mut tr, now, child, fields)?;
            for e in &mut self.activities.stream[mark..] {
                e.envelope.cause = Cause::Intent(first.intent);
                e.envelope.actor = Actor::Soul(first.soul);
            }
            let any = Name::new(replica::activity::ANY).expect("any role");
            let e = &mut self.activities;
            let mint = &mut self.mint;
            for m in hands {
                e.join(&mut tr, mint, c, ask(m), m.body, child, &any, revision)?;
            }
            for (m, role) in above.iter().zip(apart.iter().cycle()) {
                e.join(&mut tr, mint, c, ask(m), m.body, child, role, revision)?;
            }
            self.activities.start(&mut tr, c, first, child)?;
            if ground == part {
                let by = (now, Actor::Soul(first.soul), Cause::Intent(first.intent));
                self.hold_on_part(&mut tr, (&*c, town), child, &[], true, by)?;
            }
            Ok(())
        })();
        if let Err(r) = result {
            self.activities.forgotten(child);
            self.activities.stream.truncate(start);
            self.activities.next = tree.next();
            return Err(r);
        }
        *tree = tr;
        if let Some(slot) = slot {
            self.goals.insert(child, false);
            // #11574: a part begun for a place that is not ready is only taken aside.
            let waits = self.asm.as_ref();
            let waits = waits.and_then(|a| a.structure().waits(tree, plan));
            if waits.is_some_and(|w| w.get(&slot).is_some_and(|w| !w.is_empty())) {
                self.own_way.takes(child);
            }
        }
        self.collect(None);
        Ok(())
    }

    /// The ordinary placement pass advances roles. A build only learns that a walk ended off its place.
    pub(crate) fn build_places_taken(
        &mut self,
        live: &Tree,
        b: &crate::bodies::Bodies,
        places: &[Place],
        joins: &BTreeMap<(Id, Id), Id>,
        taken: &mut crate::bodies::Taken,
        now: Micros,
    ) {
        if places.is_empty() {
            return;
        }
        // #9201: a step clear ends with its walk, on its point or off it; it is no place of the build's work.
        let mut stepped = BTreeSet::new();
        for key in taken.placed.iter().chain(&taken.off) {
            if self
                .step_clears
                .get(&key.1)
                .is_some_and(|s| s.build == key.0)
            {
                let step = self.step_clears.remove(&key.1);
                let at =
                    (b.runner.controller.body(key.1)).map(|m| (m.pose.frame.node, m.pose.position));
                let rest = (step.zip(at))
                    .filter(|(step, (on, _))| taken.off.contains(key) && *on == step.ground)
                    .and_then(|(step, (_, at))| step.short_of_it(at));
                self.step_clears.extend(rest.map(|step| (key.1, step)));
                stepped.insert(*key);
            }
        }
        let stepping = |key: &(Id, Id)| {
            stepped.contains(key)
                || places.iter().any(|p| (p.0, p.1) == *key)
                    && !self
                        .activities
                        .members(key.0)
                        .is_some_and(|ms| ms.iter().any(|m| m.body == key.1))
        };
        taken.placed.retain(|key| !stepping(key));
        taken.off.retain(|key| !stepping(key));
        let owns = |&(a, b): &(Id, Id)| places.iter().find(|p| p.0 == a && p.1 == b);
        taken.placed.retain(|key| owns(key).is_none());
        taken.off.retain(|key| {
            let Some(&(_, _, _, node, at, _)) = owns(key) else {
                return true;
            };
            if let Ok(mut tree) = self.member_tree(live) {
                let parent = member_parent(&tree, key.0);
                let build = parent.unwrap_or(key.0);
                let mut kept =
                    self.kept_off(&tree, b, (build, key.1), (node, at), now, parent.is_none());
                // #9185: a build does what needs another place meanwhile. A crew with its part has no other.
                if parent.is_none() {
                    let members = self.activities.members(build).unwrap_or_default();
                    let joins = members.iter().map(|m| m.intent).collect();
                    let was = (self.stations_off.get(&key.0))
                        .and_then(|off| off.iter().find(|s| (s.node, s.at) == (node, at)));
                    if let (Some(was), Some(who)) = (was, kept.by)
                        && self.asked_aside.keeps_there(build, who.body, now)
                    {
                        kept.again(&was.kept, now);
                    }
                    // #11082: one of the build itself who has nothing to do there stands back for it once nobody went in
                    // the other's stead ([`StationOff::lets_another`]): the same one is there again. Of the two neither
                    // would move.
                    let again = |w: &InTheWay| {
                        was.and_then(|s| s.kept.by)
                            .is_some_and(|b| b.body == w.body)
                    };
                    let idle = kept.by.filter(|w| {
                        w.member
                            && again(w)
                            && self.activities.holder(w.body).is_none()
                            && b.moving(w.body).is_none()
                            && !self.step_clears.contains_key(&w.body)
                    });
                    let c = &b.runner.controller;
                    let steps = (idle.zip(self.build_parent(&tree, build)))
                        .and_then(|(w, plan)| {
                            let who = members.iter().find(|m| m.body == w.body)?;
                            // One who sits or has its hands full is not sent.
                            (self.may_send(&tree, c, (plan, plan), who))
                                .then(|| self.stand_back(&tree, b, (build, plan), &[who], now))
                        })
                        .unwrap_or_default();
                    kept.back = !steps.is_empty();
                    self.step_clears.extend(steps);
                    let off = self.stations_off.entry(key.0).or_default();
                    off.retain(|s| (s.node, s.at) != (node, at) || !s.shuts(Some(key.1)));
                    off.push(StationOff {
                        body: key.1,
                        node,
                        at,
                        joins,
                        said: off_place(key.1, node, at, &kept),
                        kept: kept.clone(),
                    });
                }
                self.build_wait(
                    &mut tree,
                    key.0,
                    Some(BuildWait::Off {
                        join: joins[key],
                        body: key.1,
                        node,
                        at,
                        kept,
                    }),
                    now,
                );
            }
            false
        });
    }

    /// The crew of build `parent` that has a place to fill or a part of its own.
    pub(super) fn crew_at_work(&self, tree: &Tree, parent: Id) -> Option<Id> {
        self.activities.ids().into_iter().find(|&child| {
            member_parent(tree, child) == Some(parent)
                && (goal_of(tree, child).is_some()
                    || self.carries.contains_key(&child)
                    || named_load(tree, child).is_some())
        })
    }

    /// Those of `members` with nothing to do: in no crew, on their feet or among those who climb for the build
    /// (`climbs`), asked for nothing by their own Souls, and not `taken` for anything this pass.
    pub(super) fn idle<'m>(
        &self,
        b: &crate::bodies::Bodies,
        members: &'m [Member],
        taken: impl Fn(Id) -> bool,
        climbs: impl Fn(Id) -> bool,
    ) -> Vec<&'m Member> {
        let c = &b.runner.controller;
        let idle = |m: &&Member| {
            self.activities.holder(m.body).is_none()
                && (!c.carried(m.body) || climbs(m.body))
                && (c.body(m.body)).is_some_and(|b| b.pose.frame.slot.is_none())
                && !b.asking(m.body)
                && b.moving(m.body).is_none_or(|id| id == m.intent)
                && !taken(m.body)
        };
        members.iter().filter(idle).collect()
    }

    /// #9142: crew `crew`'s part held on its way back, or out of its place, by a body it would come down on or meet, or
    /// that stands where a carrier steps: the part, its ground, that body, and what it is to be clear of: the part
    /// where it hangs, over the length of its middle by half its width, and each carrier's walk.
    fn held_up_ways(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
    ) -> Option<(Id, Id, Id, Vec<Way>)> {
        let held = self.asm.as_ref()?.held_up(crew)?;
        let part = tree.node(tree.handle(held.part)?)?;
        let load = self.loads.get(plain(part.kind().as_str()))?;
        let (at, turn) = held.node;
        let node = sim::ground::scene::Xform { pos: at, rot: turn };
        let place = part.place()?;
        let hangs = sim::ground::scene::Xform {
            pos: node.point(place.position).ok()?,
            rot: turn.then(place.orientation).ok()?,
        };
        let under = match own_outline(load, &hangs) {
            Some(lay) => middle_of_lay(&lay),
            // It leans: as far as it reaches from its middle.
            None => {
                let middle = hangs.point(load.middle).ok()?;
                ([middle, middle], load.half_length)
            }
        };
        let walk = |w: &crate::assembly::Walk| ([w.from, w.to], class_radius(c, w.body) * 1000);
        let ways = [under].into_iter().chain(held.walks.iter().map(walk));
        Some((held.part, held.ground, held.by, ways.collect()))
    }

    /// #9142: take-apart crew `crew` has its part in hand and its leader has stood still for [`LED_SAID`]: the part, its
    /// ground, and what it needs clear to go on: the part where it would come down now and where it is to lie, each over
    /// the length of its middle by half its width, and each carrier's walk between.
    pub(super) fn laying_ways(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Vec<Way>)> {
        let tries = self.lay_tries.get(&crew)?;
        let (stood, _) = tries.stood.filter(|(_, since)| now - since >= LED_SAID)?;
        let k = self.carries.get(&crew)?;
        let [f, h, ..] = self.activities.members(crew)? else {
            return None;
        };
        // It has gone on since that was read.
        if apart(c.body(f.body)?.pose.position, stood) >= LED_NEARER {
            return None;
        }
        let feet = |m: &Member| stands_on(tree, c, k.ground, m.body).ok();
        let here = [feet(f)?, feet(h)?];
        let there = tries.pile.unwrap_or(here);
        let lies = |[a, z]: [Vec3; 2]| Some(middle_of_lay(&k.landing(a, z).ok()?));
        let mut ways = vec![lies(here)?, lies(there)?];
        for (m, i) in [(f, 0), (h, 1)] {
            ways.push(([here[i], there[i]], class_radius(c, m.body) * 1000));
        }
        Some((k.board, k.ground, ways))
    }

    /// #9242: a body has held crew `crew`'s lift for [`SETTLING_SAID`]: the part, its ground, that body, and what the lift
    /// needs clear: the part where it lies, over the length of its middle by half its width, and each lifter's place.
    fn held_lift_ways(
        &self,
        tree: &Tree,
        c: &Controller,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Id, Vec<Way>)> {
        let by = self.lift_held_by(crew)?;
        (self.lift_held_for(crew, now)?.ge(&SETTLING_SAID)).then_some(())?;
        let k = self.carries.get(&crew)?;
        let [f, h, ..] = self.activities.members(crew)? else {
            return None;
        };
        let feet = |m: &Member| stands_on(tree, c, k.ground, m.body).ok();
        let [a, z] = [feet(f)?, feet(h)?];
        let mut ways = vec![middle_of_lay(&k.landing(a, z).ok()?)];
        ways.extend([(f, a), (h, z)].map(|(m, p)| ([p, p], class_radius(c, m.body) * 1000)));
        Some((k.board, k.ground, by, ways))
    }

    /// Where crew `crew` gets no further with its part for want of room: the part, its ground, who stands in the way when
    /// a step was refused for somebody, and what is to be clear of them. Its part's way out or back with the two walks beside
    /// it, where a standing part comes down ([`Engine::lowering_held_by`]), a part let down level
    /// ([`Engine::held_up_ways`]), or where one is to be laid ([`Engine::laying_ways`]).
    pub(super) fn waits_for_room(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        crew: Id,
        now: Micros,
    ) -> Option<(Id, Id, Option<Id>, Vec<Way>)> {
        let c = &b.runner.controller;
        let paused = self.asm.as_ref().and_then(|asm| asm.paused_pass(crew));
        let walks = |p: crate::assembly::PausedPass| {
            let way = |w: &crate::assembly::Walk| {
                let from = c.body(w.body)?.pose.position;
                Some(([from, w.to], class_radius(c, w.body) * 1000))
            };
            let ways: Vec<Way> = p.walks.iter().filter_map(way).collect();
            (p.part, p.ground, p.by, ways)
        };
        let lowered = |(part, ground, by, way)| (part, ground, by, vec![way]);
        (paused.map(walks))
            .or_else(|| self.lowering_held_by(c, crew).map(lowered))
            .or_else(|| self.held_up_ways(tree, c, crew))
            .or_else(|| self.held_lift_ways(tree, c, crew, now))
            .map(|(part, ground, by, ways)| (part, ground, Some(by), ways))
            .or_else(|| {
                let (part, ground, ways) = self.laying_ways(tree, c, crew, now)?;
                Some((part, ground, None, ways))
            })
    }

    /// #7794: crew `crew` of build `parent` takes its part out, or back, walking beside it, or lets it down from standing,
    /// and one of the build's own stands in the way with nothing to do: it steps clear of their ways, or of where the
    /// part comes down ([`StepClear`]), and the crew goes on once it is past. Nothing else sends it anywhere. Nobody but
    /// a member of the same build is sent. #9142: so it is under a part that is let down level ([`Engine::held_up_ways`]),
    /// and so is each who stands where a crew that gets no further is to lay its part ([`Engine::laying_ways`]).
    pub(super) fn clear_pass(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (parent, plan, crew): (Id, Id, Id),
        free: &[&Member],
        now: Micros,
    ) {
        let c = &b.runner.controller;
        let Some((part, ground, by, ways)) = self.waits_for_room(tree, b, crew, now) else {
            return;
        };
        // Whoever the step was refused for, or else each who stands no further off than one steps clear.
        let there = |id: Id| match by {
            Some(by) => id == by,
            None => c.body(id).is_some_and(|m| {
                let more = class_radius(c, id) * 1000 + STEP_CLEAR_MORE;
                let near = |(way, by): &Way| off_way(m.pose.position, *way) < by + more;
                ways.iter().any(near)
            }),
        };
        let idle = |m: &&&Member| {
            there(m.body)
                && !self.step_clears.contains_key(&m.body)
                && self.may_send(tree, c, (plan, part), m)
        };
        // Clear of where they work beside the part as well, where there is such ground.
        let sent = free.iter().filter(idle).find_map(|m| {
            let to = [STEP_CLEAR_WORK, 0].into_iter().find_map(|least| {
                let wide = |(way, by): &Way| (*way, least.max(*by));
                let ways: Vec<Way> = ways.iter().map(wide).collect();
                step_clear_to(c, &b.town, m.body, ground, &ways)
            });
            Some((*m, to?.0))
        });
        let Some((m, to)) = sent else { return };
        let middle = (tree.handle(plan))
            .and_then(|h| tree.node(h)?.place())
            .map_or(to, |p| p.position);
        let step = StepClear::back(parent, m, (ground, to), middle, now);
        self.step_clears.insert(m.body, step);
    }

    /// Crew `crew` of build `parent` lifts its part, or its part goes down. A lift a body holds is said on the build past
    /// [`SETTLING_SAID`], naming the body (#9201), and is counted as a put refused for one is, in the same count (#9219,
    /// [`crate::assembly::Assembly::stalls`]): held for that long, the world ends it, the part goes down where it was
    /// taken up and its place is passed over until that body has moved. A lift that goes on ends the count, so one held
    /// by whoever only goes by costs nothing. An ordinary carry is never ended here: it is no build's.
    pub(in crate::engine) fn lift_waits(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        (parent, crew): (Id, Id),
        now: Micros,
    ) {
        use crate::assembly::{STALLED_CLEARABLE, Stall};
        // A lift ended already whose part cannot go down yet: its carry is still on the lift's track.
        if let Some(kept) = self.kept_lift(tree, (parent, crew)) {
            if kept.is_some() {
                self.build_wait(tree, parent, kept, now);
            }
            return;
        }
        let Some(held) = self.lift_held_for(crew, now) else {
            if self.carries.get(&crew).is_some_and(Carry::lifting)
                && let Some(asm) = self.asm.as_mut()
            {
                asm.unstalled(crew);
            }
            return;
        };
        let part = self.carries.get(&crew).map_or(crew, |k| k.board);
        let by = self.lift_held_by(crew);
        let members = self.activities.members(parent).unwrap_or_default();
        let member = members.iter().any(|m| Some(m.body) == by);
        let joins = members.iter().map(|m| m.intent).collect();
        let why = |words: &dyn Fn(String) -> String| {
            let name = "member.lift-held";
            match by {
                Some(by) => crate::assembly::in_the_way(name, tree, &self.closed, by, words),
                None => refusal(name, words("something".to_owned())).into(),
            }
        };
        let (crew_id, part) = (show(crew), show(part));
        let ended = why(&|who| {
            let s = held / 1_000_000;
            format!(
                "{crew_id}'s lift of {part} was held by {who} for {s} s and waits for a safe return"
            )
        });
        let waits = why(&|who| {
            let next = match by {
                Some(by) if !member => {
                    let told = self.asked_aside.told(parent, by, &who);
                    format!("{told} Next, {who} moves away.")
                }
                _ => String::new(),
            };
            format!("{crew_id}'s lift of {part} waits for {who} to stand clear of it.{next}")
        });
        let cause = match by {
            Some(_) => Stall::Body,
            None => Stall::Unstated,
        };
        let goal = goal_of(tree, crew);
        let lay = (self.lay_tries.get(&crew)).is_some_and(|t| t.taken_on > 0);
        let stays = by.filter(|_| !member);
        let bound = match stays.is_some_and(|id| self.asked_aside.does_without(parent, id, now)) {
            true => SETTLING_SAID,
            false => STALLED_CLEARABLE,
        };
        let Some(asm) = self.asm.as_mut() else { return };
        // The part has not left where it lay, so it has no distance from its place.
        let up = asm.stalls(crew, now, (cause, bound), i64::MAX, 0);
        if up && let Some(place) = goal {
            // As for a put (#8717 part 2): one of the build's own members is not waited for.
            let stood = by
                .filter(|_| !member)
                .and_then(|id| c.body(id))
                .map(|m| m.pose.position);
            let tested = ended.tested;
            asm.unstalled(crew);
            let said = asm.skip(tree, place, ended, joins, stood, now);
            self.end_lift(c, tree, crew, now);
            self.build_wait(tree, parent, Some(BuildWait::Refused(said, tested)), now);
        } else if up && lay {
            // #9142: out of its place already, it lay on the ground and was on its way to where it came from. It goes
            // down again and stays there.
            asm.unstalled(crew);
            self.lay_tries.entry(crew).or_default().taken_on = TAKEN_ON;
            self.end_lift(c, tree, crew, now);
            let said = BuildWait::Refused(ended.refusal, ended.tested);
            self.build_wait(tree, parent, Some(said), now);
        } else if held >= SETTLING_SAID {
            let wait = BuildWait::Refused(waits.refusal, waits.tested);
            self.build_wait(tree, parent, Some(wait), now);
        }
    }

    /// What build `parent` says while its crew `crew`, its carry broken off, still holds its part (#9219): who stands
    /// where the part would come down. None when the crew is not kept so; nothing to say while its landing is judged.
    pub(super) fn kept_lift(
        &self,
        tree: &Tree,
        (parent, crew): (Id, Id),
    ) -> Option<Option<BuildWait>> {
        let on = self.kept_from(crew)?.first().copied();
        if self.waiting_said.get(&crew).is_some_and(BTreeSet::is_empty)
            && self.kept.get(&crew).is_some_and(|r| r.0 == LIFT_RETURN)
        {
            return Some(Some(BuildWait::Refused(
                refusal(
                    "member.lift-held",
                    "the crew needs its original support and a checked return. Keep the landing clear",
                ),
                None,
            )));
        }
        let part = self.carries.get(&crew).map_or(crew, |k| k.board);
        let members = self.activities.members(parent).unwrap_or_default();
        Some(on.map(|on| {
            let name = replica::edit::BURIES;
            let said = crate::assembly::in_the_way(name, tree, &self.closed, on, |who| {
                let next = match members.iter().any(|m| m.body == on) {
                    true => String::new(),
                    false => {
                        let told = self.asked_aside.told(parent, on, &who);
                        format!("{told} Next, {who} moves away.")
                    }
                };
                format!(
                    "{} still holds {}: set down here, it would come to rest on {who} or shut {who} in.{next}",
                    show(crew),
                    show(part)
                )
            });
            BuildWait::Refused(said.refusal, said.tested)
        }))
    }

    /// A refused step of build `activity` as its wait (#8717): with what it was tested against, when one of the
    /// build's crews was given exactly this refusal with that fact ([`crate::assembly::Assembly::tested`]).
    pub(super) fn refused_wait(&self, tree: &Tree, activity: Id, r: Refusal) -> BuildWait {
        let tested = self.asm.as_ref().and_then(|asm| {
            self.activities
                .ids()
                .into_iter()
                .filter(|&a| a == activity || member_parent(tree, a) == Some(activity))
                .find_map(|a| asm.tested(a, &r))
                .or_else(|| asm.skipped_fact(self.build_parent(tree, activity)?, &r))
        });
        let tested = tested.or_else(|| {
            let off = self.stations_off.get(&activity)?;
            off.iter().find(|s| s.said == r)?.kept.tested()
        });
        BuildWait::Refused(self.with_asked(activity, r, tested), tested)
    }

    /// Who stands still beside the way of `crew`, whose leader has come no nearer its place for some seconds.
    pub(in crate::engine) fn held_up_beside(&self, crew: Id, now: Micros) -> Option<Id> {
        let (_, _, since) = *self.led_stalls.get(&crew)?;
        let near = self.led_near.get(&crew)?.named?;
        (now - since >= SETTLING_SAID).then_some(near.0)
    }

    /// Who stands where the part of the crew at work in build `activity` would come down, when that is why it is refused.
    pub(super) fn under_crew(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        activity: Id,
        r: &Refusal,
        now: Micros,
    ) -> Option<sim::activity::Tested> {
        let crew =
            (r.name == replica::edit::BURIES).then(|| self.crew_at_work(tree, activity))??;
        let there = self.beneath(tree, &b.runner.controller, crew, now);
        let seen = |id: &Id| self.visible_beside(tree, activity, *id);
        let who = there.into_iter().find(seen);
        who.map(sim::activity::Tested::Body)
    }

    /// #11082: what build `activity` says of somebody who stands where its crew's part would come down, for as long as that
    /// is so: not taken back between one asking to set it down and the next.
    pub(super) fn still_beneath(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        activity: Id,
        now: Micros,
    ) -> Option<BuildWait> {
        let BuildWait::Refused(r, who @ Some(_)) = self.build_waits.get(&activity)? else {
            return None;
        };
        (self.under_crew(tree, b, activity, r, now) == *who)
            .then(|| BuildWait::Refused(r.clone(), *who))
    }

    /// #11082: `r`, which build `activity` waits for, with whom it is for and that they were asked aside, where they were.
    pub(super) fn with_asked(
        &self,
        activity: Id,
        mut r: Refusal,
        tested: Option<sim::activity::Tested>,
    ) -> Refusal {
        let Some(sim::activity::Tested::Body(who)) = tested else {
            return r;
        };
        let shown = show(who);
        let told = self.asked_aside.told(activity, who, &shown);
        if !told.is_empty() && !r.detail.contains(&told) {
            if !r.detail.contains(&shown) {
                r.detail.push_str(&format!("; {shown} stands there."));
            } else if !r.detail.ends_with('.') {
                r.detail.push('.');
            }
            r.detail.push_str(&told);
        }
        r
    }

    /// Whether what build `activity` says it waits for is a body in the arc of its part on its way (#8500). A place
    /// passed over for such a body has the same reason, and that one stands: only its own pass takes it back.
    pub(super) fn waits_for_arc(&self, activity: Id, plan: Id) -> bool {
        matches!(self.build_waits.get(&activity),
            Some(BuildWait::Refused(r, _)) if r.name == super::super::raise::ARC_BLOCKED_REFUSAL
                && self.asm.as_ref().is_none_or(|asm| !asm.skipped_says(plan, r)))
    }

    /// Find a delivery on this plan, including a child awaiting its landing verdict.
    /// A refusal of the same name on another build or an ordinary station has no say.
    fn delivery_summary(
        &self,
        tree: &Tree,
        activity: Id,
        reason: &Refusal,
    ) -> Option<(u64, Refusal)> {
        let cause = match reason.name {
            "souls:carry-blocked" => "the load was blocked on the way",
            "souls:carriers-apart" => "the carriers moved too far apart",
            "member.place-unreachable" => "a carrier could not reach its working place",
            _ => return None,
        };
        let plan = self.build_parent(tree, activity)?;
        let asm = self.asm.as_ref()?;
        if let Some((slot, _)) = asm.skipped_for(plan, reason) {
            return Some((slot, self.in_short(tree, activity, reason, cause)));
        }
        self.activities.everyone(activity)?.iter().find_map(|m| {
            let crew = self.activities.holder(m.body)?;
            let (site, slot) = goal_of(tree, crew)?;
            (plan == site
                && member_parent(tree, crew) == Some(activity)
                && asm.stated_by(crew, reason))
            .then(|| (slot, refusal(reason.name, cause)))
        })
    }

    /// #9202. A passed-over place may be reported again after other work.
    /// Recheck access even when the obstacle has not moved. The durable
    /// account must still be safe after a later edit or a cold restart.
    fn write_build_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        now: Micros,
        reason: &Refusal,
        tested: Option<sim::activity::Tested>,
        keep: bool,
    ) -> R<()> {
        use sim::activity::Tested;
        // Its members are told it, and others read its node (#9545): nothing in it that one of them may not see.
        let (told, none) = (
            self.wait_told(tree, activity, reason, tested),
            BTreeSet::new(),
        );
        let Some((slot, summary)) = self.delivery_summary(tree, activity, reason) else {
            return self.say_wait(tree, activity, now, &told, &none, (keep, None));
        };
        let visible = match tested {
            Some(Tested::AtRest {
                thing: Some(id), ..
            }) => self.open_obstacle(tree, id),
            Some(Tested::Body(id)) => {
                self.open_obstacle(tree, id) && self.visible_beside(tree, activity, id)
            }
            _ => false,
        };
        let event = if visible {
            told
        } else {
            wait_told::Told::plain(summary.clone())
        };
        let kept = (keep, Some((slot, summary.detail.as_str())));
        self.say_wait(tree, activity, now, &event, &none, kept)
    }

    /// #10180: build `activity` on `plan` has too few members to begin at all: how many more it needs is said to those
    /// who are in already, and taken back once nothing waits for more. Looked at as somebody joins or leaves, and else
    /// once in [`COUNTED_AGAIN`]: such a build may stay open for days.
    pub(super) fn count_missing(
        &mut self,
        tree: &mut Tree,
        b: &crate::bodies::Bodies,
        (activity, kind, members): (Id, &Name, &[Member]),
        plan: Id,
        now: Micros,
    ) {
        let who: Vec<Id> = members.iter().map(|m| m.body).collect();
        let last = self.counted.get(&activity);
        if last.is_some_and(|(at, was)| *was == who && now - at < COUNTED_AGAIN) {
            return;
        }
        self.counted.insert(activity, (now, who));
        let free: Vec<_> = members.iter().collect();
        let all = (&BTreeSet::new(), None);
        let next = self.build_stations(
            tree,
            (b, now),
            (activity, plan),
            kind,
            (members, &free),
            all,
        );
        // With a plan for one of its places still to be made, the next pass looks again (#9142).
        if self.hand_up_plans.put_off() {
            self.counted.remove(&activity);
            return;
        }
        let wait = next
            .err()
            .filter(|s| matches!(s.tested, Some(sim::activity::Tested::Members { .. })))
            .map(|s| BuildWait::Refused(s.refusal, s.tested));
        // Its words name the part nearest the first member, who may walk about: another part alone is no news.
        let fact = |w: &BuildWait| {
            let (reason, tested) = w.said();
            (reason.name, tested)
        };
        if wait.is_none() || self.build_waits.get(&activity).map(fact) != wait.as_ref().map(fact) {
            self.build_wait(tree, activity, wait, now);
        }
    }

    pub(super) fn build_wait(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        next: Option<BuildWait>,
        now: Micros,
    ) {
        let next = next.map(|wait| self.no_way_out(activity, wait));
        // A wait written before a restart is on the node and not in memory (#8717): work that goes on empties it.
        let kept = || {
            let node = tree.handle(activity).and_then(|h| tree.node(h));
            node.and_then(|n| n.fields().get(&sim::activity::F_MEMBER_WAIT))
                .is_some_and(|v| !matches!(v, Value::Map(m) if m.is_empty()))
        };
        if self.build_waits.get(&activity) == next.as_ref() && (next.is_some() || !kept()) {
            return;
        }
        let said = next.as_ref().map(BuildWait::said);
        // The same words over the same fact are not said twice, whatever holds them.
        if said.is_some() && self.build_waits.get(&activity).map(BuildWait::said) == said {
            self.build_waits.extend(next.map(|wait| (activity, wait)));
            return;
        }
        let (reason, tested) = said.unwrap_or_else(|| (refusal("", ""), None));
        if self
            .write_build_wait(tree, activity, now, &reason, tested, true)
            .is_ok()
        {
            if let Some(wait) = next {
                self.build_waits.insert(activity, wait);
            } else {
                self.build_waits.remove(&activity);
            }
            self.collect(None);
        }
    }

    /// A self-ended carry has no pending order to answer. Record its second failure on
    /// the original build before it takes other work. Do not replace a different wait.
    pub(in crate::engine) fn count_set_down(
        &mut self,
        tree: &mut Tree,
        parent: Id,
        place: (Id, u64),
        why: (&'static str, Option<Id>),
        now: Micros,
    ) {
        if self
            .scope(tree, parent)
            .is_none_or(|(plan, _)| plan != place.0)
            || self.scope_leaving(tree, parent)
            || crate::assembly::in_slot(tree, place.0, place.1).is_some()
        {
            return;
        }
        let joins = self.build_joins(parent);
        let Some(said) = self
            .asm
            .as_mut()
            .and_then(|a| a.fell_short(tree, place, why, joins, now))
        else {
            return;
        };
        // The enclosing break-off collects these events alongside the set-down.
        let keep = !self.build_waits.contains_key(&parent);
        if self
            .write_build_wait(tree, parent, now, &said.refusal, said.tested, keep)
            .is_ok()
            && keep
        {
            self.build_waits
                .insert(parent, BuildWait::Refused(said.refusal, said.tested));
        }
    }

    /// A joined worker has already received the join receipt. Publish late
    /// physical refusals on the worker's current construction scope.
    pub(crate) fn member_refused(
        &mut self,
        live: &Tree,
        id: Id,
        r: &Refusal,
        now: Micros,
        c: Option<&Controller>,
    ) {
        let Ok(mut tree) = self.member_tree(live) else {
            return;
        };
        let work = self.activities.memberships().find_map(|(a, _, ms)| {
            let m = ms.first()?;
            if m.intent != id || self.follower_join(&tree, m.body, m.soul) != Some((a, id)) {
                return None;
            }
            Some((a, member_parent(&tree, a)?))
        });
        if let Some((crew, parent)) = work {
            // #8717: a crew that still holds its part (its carry is not kept while the part is on its way in) had its
            // put turned back.
            if let Some(asm) = self.asm.as_mut()
                && asm.held.contains_key(&crew)
            {
                let at = |body| stands_at(&tree, &self.entries, c?, body, now);
                asm.turned_back(crew, now, r.clone(), &at);
            }
            // A checked ground put was refused after its track ended. Its old place
            // is occupied. Try the next one once the same crew has its load back.
            if r.name == sim::edit::safety::OVERLAPS
                && let Some(tries) = self.lay_tries.get(&crew)
                && tries.tried < lay_places(tries).len()
            {
                self.next_lay_place(crew, tries.tried, Some(r.clone()));
            }
            let apart = tree.handle(parent).and_then(|h| tree.node(h));
            if let Some(plan) = self.build_parent(&tree, parent)
                && apart.is_some_and(|n| self.member_takes_apart(n.kind()))
            {
                // #11082: a part that cannot be written out of its place is one they do not take.
                let cut_off = || self.up_there(&tree, c?, (parent, plan));
                let up = (r.name == replica::edit::CUTS_OFF).then(cut_off).flatten();
                self.tried_where_it_is((&tree, plan), crew, (Some(r), up), now);
            }
            let wait = self.refused_wait(&tree, parent, r.clone());
            self.build_wait(&mut tree, parent, Some(wait), now);
        }
    }

    /// The parts that lie loose on ground `gh` or on a floor of the build, no crew has claimed and all `members` of the build at `plan` may see:
    /// each with its kind and how many carry it.
    pub(super) fn loose_stock<'a>(
        &'a self,
        tree: &Tree,
        gh: replica::tree::Handle,
        (plan, members): (Id, &[Member]),
        claims: &BTreeSet<Id>,
    ) -> Vec<(Id, &'a str, u64)> {
        let lying = tree.children(gh).unwrap_or(&[]).iter().copied();
        lying
            .chain(lies_above::on_floors(tree, plan))
            .filter_map(|h| {
                let n = tree.node(h)?;
                let (k, load) = self.loads.get_key_value(plain(n.kind().as_str()))?;
                let free = n.slot().is_none() && !claims.contains(&n.id());
                let mut all = members.iter();
                let free = free && !all.any(|m| private(tree, plan, n.id(), m.soul));
                free.then_some((n.id(), k.as_str(), load.crew))
            })
            .collect()
    }

    /// How many carry a part that lies ready for `place` of a plan of kind `plan`, of the `loose` ones but `not`.
    pub(super) fn lies_for(
        &self,
        loose: &[(Id, &str, u64)],
        plan: &Name,
        place: u64,
        not: Option<Id>,
    ) -> Option<u64> {
        let kinds = self.rules.kinds.get(plan.as_str())?.slots.get(&place)?;
        let fits = loose.iter();
        let fits = fits.filter(|(id, k, _)| Some(*id) != not && kinds.contains(*k));
        fits.map(|(.., crew)| *crew).min()
    }

    /// Pick stock for the first ready place that can be served. Within that place prefer the nearest
    /// loose admitted part on the members' ground that nobody else stands over (#8143): one a body stands
    /// over cannot be lifted now, so the next is taken, and with no other the place waits, naming the body. One
    /// somebody stands on, on a floor it holds, is taken when there is no other: they are walked off it, or named
    /// ([`Engine::member_stock_clearance`]).
    /// One that lies on a floor of the build is taken when there is no other: it is fetched down ([`lies_above`]).
    /// Re-read the plan and the stock on every pass.
    ///
    /// With too few members for the activity itself, how many more it needs is said (#10180): as many as the next step
    /// does, where that is more. A finished build waits for nobody, whoever has left it.
    pub(super) fn build_stations(
        &self,
        tree: &Tree,
        now: (&crate::bodies::Bodies, Micros),
        (build, plan): (Id, Id),
        kind: &Name,
        (members, free): (&[Member], &[&Member]),
        among: (&BTreeSet<(u64, Id)>, Option<&BTreeSet<u64>>),
    ) -> Result<Work, crate::assembly::Stated> {
        use sim::activity::Tested;
        let next = self.next_stations(tree, now, (build, plan), (members, free), among);
        let kind = self.kinds.iter().find(|k| &k.name == kind);
        let roles = kind.map_or(&[][..], |k| k.roles.as_slice());
        // By how many they are, a standing holder with them (#9142): one who is gone may have joined in any place, and the
        // others go on in theirs. Only the unoccupied may join the fresh child, whose roles are checked at start_work.
        let least: usize = roles.iter().map(|r| r.least).sum();
        let short = least.saturating_sub(members.len()) as u64;
        match next {
            next if short == 0 => next,
            Ok((None, places)) if places.is_empty() => Ok((None, places)),
            Err(s) if matches!(s.tested, Some(Tested::Members { more }) if more > short) => Err(s),
            _ => Err(crate::assembly::Stated {
                refusal: refusal(CREW_MISSING, "waiting for the required members"),
                tested: Some(Tested::Members { more: short }),
            }),
        }
    }

    /// How many of `members` hold up a standing part in a place of `plan` that nothing braces yet.
    pub(super) fn hold_up(&self, tree: &Tree, plan: Id, members: &[Member]) -> usize {
        let braced = self
            .asm
            .as_ref()
            .and_then(|a| a.structure().braced(tree, plan));
        let braced = braced.unwrap_or_default();
        let holds_up = |m: &&Member| {
            let holds = self
                .activities
                .holder(m.body)
                .and_then(|a| holds_on(tree, a));
            let holds = holds.filter(|h| h.phase == grips::HELD && h.of(m.body).is_some());
            let part = holds.and_then(|h| tree.node(tree.handle(h.load)?));
            part.is_some_and(|n| {
                n.parent() == Some(plan) && n.slot().is_some_and(|s| !braced.contains(&s))
            })
        };
        members.iter().filter(holds_up).count()
    }
}
