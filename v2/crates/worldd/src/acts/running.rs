//! Acts under way: what a tick does for them, their timers and their ends.

use super::*;

impl Acts {
    /// The forms' part of a tick at world time `now`: their walks, each one that stalled ended [`BLOCKED`] (C21), then
    /// every timer of theirs due by `now`. Whoever `stands` for something that goes by does not stall.
    pub fn tick(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        tick: u64,
        now: Micros,
        stands: impl Fn(Id) -> bool,
    ) {
        self.fired.clear();
        self.turning.start(&self.kinds, tree);
        self.turning.expire(now);
        let mut bodies = bodies;
        if let Some(b) = bodies.as_deref_mut()
            && let Some(drawn) = self.turning.changed()
        {
            b.turning = drawn;
        }
        self.judge_makes(bodies.as_deref());
        if !self.timed {
            self.timed = true;
            self.timers_from_state(tree);
        }
        let timers = self.timers.keys().copied().collect::<BTreeSet<Id>>();
        let mut watch = std::mem::take(&mut self.watch);
        let mut blocked = Vec::new();
        // Intents rule 10 (0.134 I4): a Soul's own walk replaces its open run. In the run's walk its claim on the legs
        // ends the run (`claim-taken`); a hand move holds no legs, so the run is left, at the move's next phase end
        // (its contact or its end: never mid-contact). A run started beside a walk of its Soul's (a point while walking)
        // is left only by a newer walk (#4171): before, the walk it was sent during left it at its first phase end.
        let walking: Vec<Id> = bodies.as_deref().map_or_else(Vec::new, |b| {
            b.runner
                .running_bodies()
                .into_iter()
                .filter(|body| {
                    self.forms.in_hand_move(*body)
                        && walk_driver(b, *body) != self.beside.get(body).copied()
                })
                .collect()
        });
        let mut stalled = Vec::new();
        // Each walk ended blocked: the body and its leg's end (#7637).
        let mut stopped: Vec<(Id, [i64; 2])> = Vec::new();
        let mut approached = std::mem::take(&mut self.approached);
        let mut came = std::mem::take(&mut self.came);
        let mut lines = std::mem::take(&mut self.lines);
        let made_way = self.made_way.clone();
        let fired = self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
            for body in walking {
                let _ = forms.leave(w, body, None, now);
            }
            forms.tick(w, now);
            let mut asked = std::mem::take(&mut *w.geometry.asked.borrow_mut());
            asked.retain(|body, _| !stands(*body));
            watch.keep(&asked.keys().copied().collect(), now);
            for (body, (node, here, aim, to, left)) in asked {
                // Its walk, by run and step: legs set aside resume only within it (#7686).
                let step = forms.at(body).unwrap_or(0);
                let approaching = forms.approaching(body);
                let run = forms.run_of(body).unwrap_or(0);
                watch.walk(body, [run, step as u64]);
                trodden(&mut came, body, run, node, here);
                lines.insert(body, (node, aim, to));
                if let Some(left) = left {
                    watch.way(body, to, left, now);
                }
                if !watch.seen(body, here, aim, to, now) {
                    continue;
                }
                // The only way blocked (A2-3's rule): a form's walk that stalls has the still bodies on its line
                // stepped aside once, below, before it ends `walk.blocked`.
                if !made_way.contains(&(body, step)) {
                    stalled.push((body, step, node, here, aim, to));
                    continue;
                }
                // #10315: one the crowd kept from its place before walks on to it for its time.
                if forms.stalled_in_crowd(w, body, now) {
                    watch.forget(body);
                } else if forms.stall(w, body, BLOCKED, now) {
                    let by = closers(w.controller, body, node, here, aim);
                    let placed = placed_closers(w.controller, body, node, here, aim);
                    blocked.push((body, by, placed, blocker(w.tree, node, here)));
                    if approaching {
                        approached.insert(body);
                    }
                    // Its walk is over: a later one starts a watch of its own, none of this one's legs set aside.
                    watch.forget(body);
                    stopped.push((body, to));
                }
            }
            let mut fired = Vec::new();
            while let Some(t) = w.due.fire(now) {
                if !forms.fire(w, &t) && timers.contains(&t.id) {
                    fired.push(t);
                }
            }
            fired
        });
        self.arrivals(tree, bodies.as_deref_mut(), tick, now);
        for (body, step, node, here, aim, to) in stalled {
            self.made_way.insert((body, step));
            let aside = bodies
                .as_deref_mut()
                .map(|b| b.make_way(body))
                .unwrap_or_default();
            if !aside.is_empty() {
                watch.forget(body);
                let at = bodies
                    .as_deref()
                    .and_then(|b| b.runner.controller.body(body))
                    .map_or(node, sim::walk::node_of);
                for (moved, from, to) in aside {
                    self.forms.out.push(crate::unstick::stepped_aside(
                        now, body, moved, at, from, to,
                    ));
                }
                continue;
            }
            let approaching = self.forms.approaching(body);
            let ended = self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
                if forms.stalled_in_crowd(w, body, now) {
                    watch.forget(body);
                    return None;
                }
                forms.stall(w, body, BLOCKED, now).then(|| {
                    let by = closers(w.controller, body, node, here, aim);
                    let placed = placed_closers(w.controller, body, node, here, aim);
                    (by, placed, blocker(w.tree, node, here))
                })
            });
            if let Some((by, placed, why)) = ended {
                // Its walk is over: none of its legs set aside resume.
                watch.forget(body);
                blocked.push((body, by, placed, why));
                if approaching {
                    approached.insert(body);
                }
                stopped.push((body, to));
            }
        }
        // #9248: one whose act ended as its walk did (its next move refused: what it walked to is out of its reach) too,
        // away from the nearest it is inside.
        if let Some(b) = bodies.as_deref() {
            for body in self.forms.take_walk_ended() {
                let Some(at) = b.runner.controller.body(body).map(|m| m.pose.position) else {
                    continue;
                };
                let here = [at.x, at.z];
                stopped.push((body, here));
                // #9344: stopped short of its line's end, it is told who stands on that line, not to go where it could not.
                if let Some(&(node, aim, to)) = lines.get(&body)
                    && (0..2).any(|k| (to[k] - here[k]).abs() > skills::route::AT_SPOT)
                {
                    let by = closers(&b.runner.controller, body, node, here, aim);
                    let placed = placed_closers(&b.runner.controller, body, node, here, aim);
                    if let Some(by) = way_closed(&self.closed, tree, body, by, placed) {
                        self.held_short.insert(body, by);
                    }
                }
            }
        }
        // #7637: a walk ended blocked inside another body's room steps back out of it (`Bodies::step_out_blocked`),
        // recorded by the ladder as a step aside, as a timed-out walk's is.
        if let Some(b) = bodies.as_deref_mut() {
            for (body, to) in stopped {
                let Some((on, y)) = b
                    .runner
                    .controller
                    .body(body)
                    .map(|m| (sim::walk::node_of(m), m.pose.position.y))
                else {
                    continue;
                };
                let way: Vec<Vec3> = came
                    .get(&body)
                    .filter(|(_, node, _)| *node == on)
                    .into_iter()
                    .flat_map(|(_, _, way)| way.iter().map(|p| Vec3::new(p[0], y, p[1])))
                    .collect();
                let _ = b.step_out_blocked(body, Vec3::new(to[0], y, to[1]), &way);
            }
        }
        // #9248: a form's last walk that got there leaves its body apart from the others there, before the form is done.
        for (run, body, thing) in self.forms.take_rested() {
            let how = self.settled(tree, bodies.as_deref_mut(), run, body, thing);
            self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
                forms.settle(w, run, how, now);
            });
        }
        // A body with no run any more keeps no step aside.
        let running: BTreeSet<Id> = self.forms.walks().keys().copied().collect();
        self.made_way
            .retain(|(b, _)| running.contains(b) || self.forms.at(*b).is_some());
        self.watch = watch;
        came.retain(|b, _| running.contains(b));
        self.came = came;
        lines.retain(|b, _| running.contains(b));
        self.lines = lines;
        // #9248: a Soul that closes the way is what is named, with what to do; else those in their places who do, or the
        // thing or the edge nearest (#10423).
        for (body, by, placed, thing) in blocked {
            let by = way_closed(&self.closed, tree, body, by, placed);
            self.blocked
                .insert(body, by.unwrap_or_else(|| stopped_by(&[], &thing)));
        }
        self.approached = approached;
        for t in fired {
            self.timer_fired(tree, bodies.as_deref_mut(), &t, tick);
        }
        // The walks' crossings, carried by the town's links as the bodies' own walks are (C17), past the same queue
        // (#7273).
        let mut staged = Staged::default();
        staged.crossings.append(&mut self.forms.crossings);
        if let Some(b) = bodies
            && !staged.crossings.is_empty()
        {
            let queued = b.runner.queued();
            let _ =
                sim::host::carry_past(&staged, &mut b.runner.controller, &mut b.town, now, &queued);
        }
    }

    /// Each body whose walk ended at the place its act takes (#9214): what the act needs of the thing is decided again on
    /// the thing as it is now, before the place is taken. One that no longer holds ends the act by the need's own reason,
    /// with what changed and what is open instead, and nothing of the act is done.
    fn arrivals(&mut self, tree: &Tree, bodies: Option<&mut Bodies>, tick: u64, now: Micros) {
        let arrivals = std::mem::take(&mut self.forms.arrivals);
        if arrivals.is_empty() {
            return;
        }
        let decided: Vec<_> = arrivals
            .into_iter()
            .map(|a| {
                let still = tree
                    .handle(a.node)
                    .and_then(|h| tree.node(h))
                    .and_then(|n| entry_in(&self.kinds, tree, &n))
                    .map_or(Ok(()), |entry| {
                        let entries = Entries::of(&self.kinds, &self.closed);
                        crate::needs::still(
                            tree,
                            bodies.as_deref(),
                            entries,
                            &self.forms.out,
                            a.body,
                            a.node,
                            &entry,
                            &a.form,
                            &a.args,
                            &a.empty,
                            now,
                        )?;
                        let pose = bodies
                            .as_deref()
                            .and_then(|b| b.runner.controller.body(a.body))
                            .map(|b| b.pose);
                        let me = body_where(tree, &self.kinds, a.body, pose.as_ref(), now);
                        let at = (me, node_where(tree, &self.kinds, a.node, now));
                        let world = (tree, entries, &self.forms.out[..]);
                        let who = (a.node, a.body);
                        let since = AskedAt::Since(&a.moved);
                        named_right(world, &entry, &a.form, &a.args, who, at, since, now)
                            .map_err(|r| moved_away(r, "while you were on your way"))
                    });
                (a, still)
            })
            .collect();
        self.with(tree, bodies, (tick, now), |forms, w| {
            for (a, still) in decided {
                forms.arrived(w, a, still, now);
            }
        });
    }

    /// The name a timer of `form` has on `node`: the form's, in the namespace of the node's kind; none where the node's entry
    /// has no such form.
    pub(super) fn timer_named(&self, tree: &Tree, node: Id, form: &str) -> Option<Name> {
        let n = tree.handle(node).and_then(|h| tree.node(h))?;
        let e = entry_as_written(&self.kinds, tree, &n)?;
        e.get("forms").and_then(|fs| fs.get(form))?;
        let kind = e.get("kind").and_then(Json::str);
        let ns = kind.and_then(|k| k.split_once(':'));
        Name::new(&format!("{}:{form}", ns.map_or("souls", |(ns, _)| ns)))
    }

    /// The forms' timers the tree holds (#3991): each pending timer whose node's entry has the form it names goes on
    /// the due list, as [`Acts::out`] puts one there when it is written. The tree carries them over a restart (a
    /// deploy, a sleeping world woken, effects.md rule 15) and the due list did not, so a timer pending then never fired
    /// and its thing stayed as it was (a bell ringing, a lamp lit). One already due fires in the first tick, at its
    /// due time. The sky's and the loose things' timers name no form of their node and are left to their own lists.
    fn timers_from_state(&mut self, tree: &Tree) {
        for (id, t) in tree.timers() {
            if self.timers.contains_key(id) {
                continue;
            }
            let Some((_, form)) = t.name.as_str().split_once(':') else {
                continue;
            };
            if self.timer_named(tree, t.node, form).as_ref() != Some(&t.name) {
                continue;
            }
            let timer = Timer {
                node: t.node,
                id: *id,
                due: t.due,
                name: t.name.clone(),
            };
            if self.due.set(timer).is_ok() {
                self.timers.insert(*id, (t.node, t.name.clone()));
            }
        }
    }

    /// The forms' things made where the body stands asked since the clock last sent them (#6520): each cursor's, once
    /// (twice when its body was moved off the first plan), with the pose it is planned from and its kinds in order.
    pub fn make_asks(&mut self) -> Vec<(MakeKey, replica::pose::Pose, Vec<Name>)> {
        let mut makes = self.makes.borrow_mut();
        makes
            .asked
            .iter_mut()
            .filter(|(_, a)| !a.sent)
            .map(|(k, a)| {
                a.sent = true;
                (*k, a.pose, a.kinds.clone())
            })
            .collect()
    }

    /// A cursor's places back from the edit checker's thread, or its refusal (#6520): judged at the next tick.
    pub fn made(&mut self, key: MakeKey, checked: R<crate::setdown::CheckedMakes>) {
        self.makes.borrow_mut().back.push((key, checked));
    }

    /// At the tick's start (#6520), each plan back from the checker is judged for the run that asked, as the bodies
    /// stand now. A run no longer at that cursor (ended, a restart) has its ask and its plan dropped. A body moved off
    /// the pose it was planned from (more than a walk's [`skills::route::AT_GOAL`], or onto another node) is asked for
    /// once more; a second miss is `setdown.no-room`. Else G2's kept guard judges the bodies (lookups only): unsafe, or
    /// the checker's refusal, is the run's ending by name, and nothing is written; safe, its places are kept for its
    /// next ask.
    pub(super) fn judge_makes(&mut self, bodies: Option<&Bodies>) {
        let context = self.forms.planning_context();
        let mut makes = self.makes.borrow_mut();
        let current = |k: &MakeKey| context.get(&k.body) == Some(&(k.intent, k.stage, k.step));
        makes.asked.retain(|k, _| current(k));
        makes.ready.retain(|k, _| current(k));
        // The bodies as they stand now, read only when a plan came back.
        let moving = (!makes.back.is_empty())
            .then(|| bodies.map(crate::buildsafe::moving))
            .flatten();
        for (key, checked) in std::mem::take(&mut makes.back) {
            let now = bodies.and_then(|b| b.runner.controller.body(key.body).map(|m| m.pose));
            let Some(asked) = makes.asked.get_mut(&key).filter(|a| a.sent) else {
                continue;
            };
            match judge_made(asked.pose, asked.again, now, checked, moving.as_deref()) {
                Judged::Again(pose) => {
                    asked.again = true;
                    asked.sent = false;
                    asked.pose = pose;
                }
                Judged::Plan(plan) => {
                    makes.ready.insert(key, plan);
                }
            }
        }
    }

    /// The earliest due time on the forms' due list (#3991): their timers, and their runs' moves and pauses. The world
    /// counts it with its other due lists, so it neither sleeps past a form's timer nor says it is still until later.
    pub fn next_due(&self) -> Option<Micros> {
        self.due.next_due()
    }

    /// A form's timer fired (C24): its clear is written, and its form is started on its node with the world as
    /// actor, keyed by the timer; its run or its refusal by name is kept in [`Acts::fired`]. Its needs are decided at
    /// its due time on the world's state then, as an act's are at commit (#3991): a bell already hushed is not faded
    /// again. A refusal is written as a [`TIMER_REFUSED`] entry on the thing, so why the thing never changed is seen.
    fn timer_fired(&mut self, tree: &Tree, bodies: Option<&mut Bodies>, t: &Timer, tick: u64) {
        let Some((node, form)) = self.timers.remove(&t.id) else {
            return;
        };
        // A timer the tree no longer holds went with its thing (a removal drops its timers) or was never written: it
        // has nothing to clear and no thing to write on, and an entry on a node gone would sink the tick's other world
        // entries with it.
        if !tree.timers().contains_key(&t.id) || tree.handle(node).is_none() {
            return;
        }
        self.forms.out.push(Effect {
            envelope: replica::effects::Envelope {
                sequence: 0,
                at: t.due,
                cause: replica::effects::Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node,
            },
            body: Body::Timers(vec![TimerRec::Clear { timer: t.id }]),
            events: None,
            rest: replica::effects::Rest::new(),
        });
        let name = form
            .as_str()
            .split_once(':')
            .map_or(form.as_str(), |(_, f)| f);
        let entry = tree
            .handle(node)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(&self.kinds, tree, &n).map(std::borrow::Cow::into_owned));
        let asked = match entry {
            None => Err(refusal("thing-missing", replica::world_model::show(node))),
            Some(entry) => {
                let intent = Intent {
                    id: t.id,
                    expiry: t.due,
                    actor: Actor::World,
                    digest: replica::ids::sha256(
                        &replica::encode::encode(&t.id.to_value()).unwrap_or_default(),
                    ),
                };
                let none = skills::form_runner::Args::new();
                let limits = limits(bodies.as_deref());
                match crate::needs::check(
                    tree,
                    bodies.as_deref(),
                    Entries::of(&self.kinds, &self.closed),
                    &self.forms.out,
                    node,
                    node,
                    &entry,
                    name,
                    &none,
                    t.due,
                ) {
                    Err(e) => Err(e.words_only()),
                    Ok(()) => self.with(tree, bodies, (tick, t.due), |forms, w| {
                        let steps = skills::form_runner::bind(&entry, name)?;
                        let effects = skills::form_runner::bind_effects(&entry, name)?;
                        forms.start(w, node, node, intent, steps, effects, limits, t.due)
                    }),
                }
            }
        };
        match &asked {
            Ok(Asked::Started(run) | Asked::Running(run)) => {
                self.runs.insert(*run, t.id);
                self.timer_runs.insert(t.id, (t.clone(), name.to_owned()));
            }
            Ok(_) => {}
            Err(e) => self.forms.out.push(timer_refused(t, node, name, e)),
        }
        self.fired.push((t.id, asked));
    }

    /// What the forms wrote, to be numbered and applied. The forms' timers set there go on the due list, and those
    /// cleared come off it (C24).
    pub fn out(&mut self) -> Vec<Effect> {
        let out = std::mem::take(&mut self.forms.out);
        self.effect_timers(&out);
        out
    }

    /// `r`, the refusal of act `intent`, without the names of those of `bodies` that its asker may not see.
    pub fn named_to(
        &self,
        tree: &Tree,
        intent: Id,
        mut r: Refusal,
        bodies: impl Iterator<Item = Id>,
    ) -> Refusal {
        let Some(asker) = self.forms.asker(intent) else {
            return r;
        };
        for body in bodies {
            if r.detail.contains(&replica::world_model::show(body))
                && !self.tells_of(tree, body, asker)
            {
                r.detail = crate::unstick::unnamed(&r.detail, body);
            }
        }
        r
    }

    /// Whether `body` may do the act that opens again what `out`, act `intent`'s, shuts (#11564), once `out` is written; else
    /// why not, in no words where whoever is told may not be told of `body`.
    pub fn opens(
        &self,
        world: (&Tree, Option<&Bodies>, &[Effect]),
        intent: Id,
        body: Id,
        by: &crate::follows::Opener,
        now: Micros,
    ) -> Result<(), String> {
        let told = (self.closed).tells_of(world.0, body, self.forms.asker(intent));
        self.may_open(world, body, by, now)
            .map_err(|why| if told { why } else { String::new() })
    }

    fn may_open(
        &self,
        (tree, bodies, out): (&Tree, Option<&Bodies>, &[Effect]),
        body: Id,
        by: &crate::follows::Opener,
        now: Micros,
    ) -> Result<(), String> {
        let node = by.node;
        if !self.tells_of(tree, node, body) {
            return Err("it is kept from it".into());
        }
        let entry = (tree.handle(node).and_then(|h| tree.node(h)))
            .and_then(|n| entry_in(&self.kinds, tree, &n))
            .ok_or("it is gone")?;
        let nobody = BTreeMap::<Id, BTreeSet<Id>>::new();
        self.forms
            .may_or_linking(tree, &nobody, &|_| None, body, node, &entry, &by.form)
            .map_err(|r| r.detail)?;
        let world = (tree, bodies, Entries::of(&self.kinds, &self.closed), out);
        crate::needs::once_written(world, body, node, (&entry, &by.form), now)
            .map_err(|t| t.refusal.detail)
    }

    /// Timer `t`'s run ended as `how`: refused for who or what stands or lies where its thing would, it is set again a
    /// while later (#11564), as nobody else asks for it.
    fn timer_over(&mut self, tree: &Tree, t: Timer, how: &str, now: Micros) {
        let key = (t.node, t.name.clone());
        let tries = self.again.get(&key).copied().unwrap_or(0);
        let (Some(wait), Some(_)) = (crate::follows::asks_again(how, tries), tree.handle(t.node))
        else {
            self.again.remove(&key);
            return;
        };
        let pending = tree
            .timers_on(t.node)
            .any(|(id, p)| id != t.id && p.name == t.name);
        let Ok(timer) = self.mint.mint() else { return };
        if pending {
            return;
        }
        self.again.insert(key, tries.saturating_add(1));
        self.forms.out.push(Effect {
            envelope: replica::effects::Envelope {
                sequence: 0,
                at: now,
                cause: replica::effects::Cause::World,
                actor: Actor::World,
                audience: replica::world_model::Audience::Everyone,
                node: t.node,
            },
            body: Body::Timers(vec![TimerRec::Set {
                timer,
                due: now.saturating_add(wait),
                name: t.name,
            }]),
            events: None,
            rest: replica::effects::Rest::new(),
        });
    }

    /// After a tick's commits, `effects`: the timers of the refills that are due and that nothing started
    /// ([`crate::refill`]), to be written by the world and handed back to [`Acts::effect_timers`].
    pub fn refills(&mut self, tree: &Tree, effects: &[Effect], now: Micros) -> Vec<Effect> {
        let entry = |n: &replica::tree::NodeRef<'_>| entry_as_written(&self.kinds, tree, n);
        (self.refills).due(tree, effects, &entry, &mut self.mint, now)
    }

    /// After a tick's commits, `effects`: the timers of the reactions they begin ([`crate::reacts`]), to be written by the
    /// world and handed back to [`Acts::effect_timers`].
    pub fn reactions(
        &mut self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        effects: &[Effect],
        now: Micros,
    ) -> Vec<Effect> {
        let entry = |n: &replica::tree::NodeRef<'_>| {
            entry_as_written(&self.kinds, tree, n).map(std::borrow::Cow::into_owned)
        };
        let ready = |node: Id, entry: &Json, form: &str| {
            let entries = Entries::of(&self.kinds, &self.closed);
            let (out, none) = (&self.forms.out, skills::form_runner::Args::new());
            crate::needs::check(
                tree, bodies, entries, out, node, node, entry, form, &none, now,
            )
            .is_ok()
        };
        let world = crate::reacts::Now {
            tree,
            bodies,
            closed: &self.closed,
            entry: &entry,
            ready: &ready,
            at: now,
        };
        self.reacts.due(&world, effects, &mut self.mint)
    }

    /// Install timers only once their effect group is accepted for writing.
    pub fn effect_timers(&mut self, effects: &[Effect]) {
        for e in effects {
            let Body::Timers(ts) = &e.body else { continue };
            for t in ts {
                match t {
                    TimerRec::Set { timer, due, name } => {
                        let set = self.due.set(Timer {
                            node: e.envelope.node,
                            id: *timer,
                            due: *due,
                            name: name.clone(),
                        });
                        if set.is_ok() {
                            self.timers.insert(*timer, (e.envelope.node, name.clone()));
                        }
                    }
                    TimerRec::Clear { timer } => {
                        if self.timers.remove(timer).is_some() {
                            let _ = self.due.clear(e.envelope.node, *timer);
                        }
                    }
                }
            }
        }
    }

    /// Entries [`Acts::out`] handed back that the world refused to write: the timers they set come off the due list.
    pub fn unwritten(&mut self, effects: &[Effect]) {
        for e in effects {
            let Body::Timers(ts) = &e.body else { continue };
            for t in ts {
                if let TimerRec::Set { timer, .. } = t
                    && self.timers.remove(timer).is_some()
                {
                    let _ = self.due.clear(e.envelope.node, *timer);
                }
            }
        }
    }

    /// Runs that started late since the last call (#4187: an act that waited on its body's posture step), each
    /// with its intent.
    pub fn started_late(&mut self) -> Vec<(Id, sim::forms::RunId)> {
        std::mem::take(&mut self.forms.late)
            .into_iter()
            .filter_map(|run| Some((*self.runs.get(&run)?, run)))
            .collect()
    }

    /// Runs that began to wait on a way out of a standing place since the last call (#7472), each with its intent and
    /// the reason, `way-out-blocked` and its words.
    pub fn waits(&mut self, tree: &Tree) -> Vec<(Id, sim::forms::RunId, &'static str, String)> {
        // #8853: each body standing still in a sit's way is told once, by the world's own entry, as a stalled walk
        // tells one (`souls:make-way`). Nobody learns of a body it may not see: with either kept from the other by
        // the one hiding rule, no entry is written and the one who waits reads "somebody".
        let mut words = BTreeMap::new();
        for w in std::mem::take(&mut self.forms.in_way) {
            let closed = &*self.closed;
            let told = closed.tells_both(tree, w.by, w.waiter);
            if w.tell && told {
                // #8941: the place's point, field 6, is public and logged ([`crate::unstick::place_shown`]).
                let thing = crate::unstick::thing_shown(closed, tree, w.thing);
                let shown = crate::unstick::place_shown(closed, tree, w.thing, w.to);
                self.forms
                    .out
                    .push(crate::unstick::in_way(&w, thing, shown));
            }
            words.insert(
                w.intent,
                crate::unstick::way_waits(w.thing, told.then_some(w.by)),
            );
        }
        std::mem::take(&mut self.forms.waits)
            .into_iter()
            .filter_map(|(run, r)| {
                let id = *self.runs.get(&run)?;
                let said = match words.remove(&id) {
                    Some(said) if r.name == sim::forms::WAY_WAITS => said,
                    _ => r.detail,
                };
                Some((id, run, r.name, said))
            })
            .collect()
    }

    /// How run `run` of `body`, whose last walk to `thing` got there, goes on (#9248): with both bodies' room from every
    /// other where it stands, or stepped to the nearest place that has it. A body that joins a role whose places are
    /// near the thing (`within_mm`) stays that near it. Where no step finds a place and a look at all of that ground,
    /// where it is no more than a step's length about the thing, finds none either ([`Bodies::full_about`]), the run is
    /// refused [`PLACE_FULL`], naming who is there; else it stays where its walk ended.
    fn settled(
        &self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        run: RunId,
        body: Id,
        thing: Id,
    ) -> Settle {
        let Some(b) = bodies else {
            return Settle::Here;
        };
        let about = b.runner.controller.body(body).and_then(|m| {
            let h = tree.handle(thing)?;
            let to = tree.handle(sim::walk::node_of(m))?;
            let at = xform_to(tree, h, to).ok()?.point(Vec3::ZERO).ok()?;
            let n = tree.node(h)?;
            let entry = entry_in(&self.kinds, tree, &n)?;
            let made = self.forms.links_made(run);
            let within = entry
                .get("roles")?
                .obj()?
                .iter()
                .filter(|(role, _)| {
                    let ty = replica::audience::link_type(n.kind().as_str(), role);
                    made.iter().any(|m| m.as_str() == ty)
                })
                .filter_map(|(role, _)| skills::form_runner::role_within(&entry, role))
                .min()?;
            Some((at, within))
        });
        match b.stand_apart(body, about) {
            sim::unstick::Rest::Stepping => return Settle::Stepping,
            sim::unstick::Rest::Room => return Settle::Here,
            sim::unstick::Rest::Crowded(_) => {}
        }
        let near = about.filter(|&(_, within)| within <= sim::unstick::BACK_MAX);
        let Some((by, within)) = near.and_then(|a| Some((b.full_about(body, a)?, a.1))) else {
            return Settle::Here;
        };
        let by: Vec<Option<Id>> = by
            .into_iter()
            .map(|id| self.tells_of(tree, id, body).then_some(id))
            .collect();
        Settle::Full(refusal(PLACE_FULL, place_full(thing, within, &by)))
    }

    /// Runs that ended since the last call: each one's intent, its ending's name and, for [`BLOCKED`], what blocked
    /// its walk, or for a step the world refused, the refusal's words (a move out of reach: how far, what reach).
    ///
    /// #8941: a sit refused at its wait's bound (`place-way-taken`) names the body then in its way; with either kept
    /// from the other by the one hiding rule (`tree`'s), its words say "somebody", as the wait's own words do.
    ///
    /// #11753: an act that found its source empty as it landed names the nearest that has some, as before a walk.
    pub fn ended(
        &mut self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        now: Micros,
    ) -> Vec<(Id, String, Option<String>)> {
        self.short.clear();
        self.stated.clear();
        let named = std::mem::take(&mut self.forms.way_named);
        std::mem::take(&mut self.forms.ended)
            .into_iter()
            .filter_map(|e| {
                let why = self.blocked.remove(&e.body);
                let held = self.held_short.remove(&e.body);
                let approach = self.approached.remove(&e.body);
                let why = why.filter(|_| e.how.as_str() == BLOCKED).or(e.why);
                let why = match named.get(&e.run) {
                    Some(&by)
                        if !self.tells_of(tree, by, e.body) || !self.tells_of(tree, e.body, by) =>
                    {
                        why.map(|w| crate::unstick::unnamed(&w, by))
                    }
                    _ => why,
                };
                // #9344: how far it is, then who stopped the walk, and no point to stand at past them.
                let held = held.filter(|_| e.how.as_str() == "out-of-reach");
                let next = e.next.filter(|_| held.is_none());
                let why = match (why, held) {
                    (Some(w), Some(by)) => Some(held_short(&w, &by)),
                    (why, held) => why.or(held),
                };
                let id = self.runs.remove(&e.run)?;
                let asked = self.sources.remove(&id);
                let asked =
                    asked.filter(|_| e.how.as_str() == sim::forms::amounts::NOTHING_TO_MOVE);
                let stocked =
                    asked.and_then(|of| self.stocked_since(tree, bodies, e.body, &of, now));
                let why = stocked.or(why);
                if let Some((t, _)) = self.timer_runs.remove(&id) {
                    self.timer_over(tree, t, e.how.as_str(), now);
                }
                // Known still: an effect of it is in the log.
                if approach && e.how.as_str() == BLOCKED && !self.forms.known(id) {
                    self.short.insert(id);
                }
                if next.is_some() || e.said.is_some() {
                    self.stated.insert(id, (next, e.said));
                }
                Some((id, e.how.as_str().to_owned(), why))
            })
            .collect()
    }

    /// #8122: the act of `intent` (`namespace:form`) and the thing it was done at, for the entry that ends it and that
    /// everyone gets: only an act all of which is everyone's ([`replica::rules::open_to_all`]), at a thing and with
    /// things kept from nobody as it began and as it is asked now ([`ToldAct::open`]). Asked once, as the act ends.
    pub(crate) fn tellable(&mut self, tree: &Tree, intent: Id) -> Option<(String, Id)> {
        let t = self.told.remove(&intent)?;
        t.open(tree, &self.closed).then_some((t.verb, t.node))
    }

    /// #9767: the seat `intent`'s act was given of several equally near, in words for the entry that ends it: the thing,
    /// its kind and the seat's name (`eden:bench ab:12, place right, one of several equally near`). Asked once, as the
    /// act ends.
    pub(crate) fn given_seat(&mut self, tree: &Tree, intent: Id) -> Option<String> {
        let (on, slot) = self.evenly.remove(&intent)?;
        let node = tree.node(tree.handle(on)?)?;
        Some(format!(
            "{} {}, place {}, one of several equally near",
            replica::world_model::plain(node.kind().as_str()),
            replica::world_model::show(on),
            slot_name(tree, &self.kinds, on, slot).unwrap_or_else(|| slot.to_string()),
        ))
    }

    /// Whether `intent`'s run, one of those the last [`Acts::ended`] gave, was cut short on its way: its approach walk
    /// ended [`BLOCKED`] before any effect of it, so another thing may be tried for it (#8276).
    pub fn stopped_short(&self, intent: Id) -> bool {
        self.short.contains(&intent)
    }

    /// What `intent`'s run, one of those the last [`Acts::ended`] gave, was refused with beside its words: the step
    /// (#9480) and the words in their parts.
    pub fn stated(&mut self, intent: Id) -> sim::forms::Stated {
        self.stated.remove(&intent).unwrap_or_default()
    }

    /// A timer's run whose entries the world refused to write at `at` (#3991): the [`TIMER_REFUSED`] entry naming why,
    /// on its thing, when `id` is a timer's run still going; none for any other.
    pub fn timer_unwritten(&self, id: Id, e: &Refusal, at: Micros) -> Option<Effect> {
        let (t, form) = self.timer_runs.get(&id)?;
        let mut entry = timer_refused(t, t.node, form, e);
        entry.envelope.at = at;
        Some(entry)
    }
}
