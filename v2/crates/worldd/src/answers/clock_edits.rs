//! Edits the clock takes into the world, and their undoing.

use super::*;

impl Clock {
    pub(super) fn undos(&mut self, now: Micros) {
        let (mut kept, mut spent) = (Vec::new(), Vec::<Box<dyn Send>>::new());
        for (id, checked) in std::mem::take(&mut self.undone) {
            let mut checked = checked;
            let mut keep = |c: &mut Result<crate::undo::Checked, Refused>| {
                if let Ok(crate::undo::Checked {
                    maps: Some(maps), ..
                }) = c
                {
                    kept.push(std::mem::take(&mut maps.surfaces));
                }
            };
            let Some(o) = self.open.get(&id) else {
                spent.push(Box::new(checked));
                continue;
            };
            let (actor, sequence) = (o.actor, o.sequence);
            if expired(o.expiry, now) {
                spent.push(Box::new(checked));
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            // As an edit's (#10418): its bodies placed again, or looked at again whole.
            let maps = checked.as_mut().ok().and_then(|k| k.maps.as_mut());
            let walked = match (&self.bodies, maps) {
                (Some(b), Some(maps)) => b.check_map_or_walked(maps),
                _ => Ok(None),
            };
            let checked = match walked {
                Ok(Some(bases)) => {
                    let Ok(k) = checked else { unreachable!() };
                    if !self.places_bodies_again(id) {
                        spent.push(Box::new(k));
                        Err(never_still())
                    } else if self.goes_on(CheckJob::PlaceUndo(Box::new((id, k, bases)))) {
                        continue;
                    } else {
                        Err(no_checker())
                    }
                }
                Ok(None) => {
                    keep(&mut checked);
                    checked
                }
                Err(r) if map_changed(&r) && self.looks_again(id) => {
                    let Ok(k) = checked else { unreachable!() };
                    let crate::undo::Checked {
                        redo,
                        effects,
                        guard,
                        classes,
                        land,
                        souls,
                        maps,
                        places,
                        found,
                        defined,
                        would,
                    } = k;
                    let job = CheckJob::Undo(Box::new((id, actor, redo, would)));
                    let held = (guard, classes, land, souls, maps, places);
                    let rest = (effects, held, found, defined);
                    spent.push(Box::new(rest));
                    if self.asks_in_turn(job, true) {
                        continue;
                    }
                    Err(no_checker())
                }
                Err(r) => {
                    spent.push(Box::new(checked));
                    Err(r)
                }
            };
            let mut update = None;
            let (mut left, mut held) = (None, None);
            let done = checked.and_then(|k| {
                let crate::undo::Checked {
                    redo,
                    effects,
                    guard,
                    classes,
                    land,
                    souls,
                    maps,
                    places,
                    found,
                    defined,
                    would,
                } = k;
                let of = would.of();
                let over = (guard, classes, land, maps, Some(places), defined, would);
                let (guard, classes, land, maps, places, defined, _) = held.insert(over);
                let changes = effects.iter().flat_map(|e| match &e.body {
                    Body::Changes(cs) => cs.as_slice(),
                    _ => &[],
                });
                self.ends_there(changes.filter_map(|c| match &c.change {
                    Change::Remove { node } => Some((None, *node)),
                    _ => None,
                }))?;
                outside_lowering(self.engine.as_ref(), &self.replica, &effects, None, now)
                    .map_err(edit_lowering)?;
                // Nobody's place is taken from under them, as an edit's rule is (#10360).
                if let (Some(b), Some(places)) = (&self.bodies, &places) {
                    places.check(&b.slots, &b.runner.controller, self.replica.tree())?;
                }
                let sizes = self
                    .bodies
                    .as_ref()
                    .map(Bodies::classes)
                    .unwrap_or_default();
                let bodies = match &self.bodies {
                    Some(b) => buildsafe::judged(souls, &buildsafe::moving(b)),
                    None => souls,
                };
                let world = edit::World {
                    creator: match actor {
                        Actor::Creator(c) => c,
                        _ => self.zone,
                    },
                    kinds: BTreeMap::new(),
                };
                let (history, replica) = (&mut self.history, &mut self.replica);
                let mut write = || {
                    let mut rule = |live: &Replica, list: &[Effect]| {
                        if !crate::undo::same(list, &effects) {
                            return Err(Refused {
                                op: None,
                                name: "edit.stale",
                                detail: "the world changed since the undo was checked".into(),
                            });
                        }
                        // The claims as they stand now: one committed since the check still binds (#3727).
                        edit::claims::judge_effects(live, list)?;
                        self.closed
                            .open_to_operator(actor, live.tree(), list, true)?;
                        // What stands of its things (#11564) is what the check worked out, or it is checked again.
                        if crate::follows::missing(&self.boot, live.tree(), list, 0)
                            .map_or(true, |m| !m.is_empty())
                        {
                            return Err(Refused {
                                op: None,
                                name: "edit.stale",
                                detail: "a state it depends on changed since the undo was checked"
                                    .into(),
                            });
                        }
                        let mut preview = live.frozen();
                        let refused = |r: Refusal| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        };
                        preview
                            .apply(&crate::undo::part_on(live, list.to_vec())?)
                            .map_err(refused)?;
                        let then = definition_basis(preview.tree());
                        if definition_basis(live.tree()) != then {
                            // The check's reading of them, where they are the same ones still.
                            let read = defined.take().filter(|(of, _)| *of == then);
                            let catalog = read.map_or_else(
                                || engine::Physical::current(&self.boot, preview.tree()),
                                |(_, read)| read,
                            );
                            debug_assert!(
                                catalog
                                    .reads(&engine::Physical::current(&self.boot, preview.tree())),
                                "the check read the definitions otherwise"
                            );
                            catalog.preserves(&self.structure)?;
                            catalog
                                .structure
                                .activated(&self.structure, preview.tree())
                                .map_err(refused)?;
                            update = Some(catalog);
                        }
                        update
                            .as_ref()
                            .map_or(&self.structure, |u| &u.structure)
                            .check(live.tree(), list)
                            .map_err(refused)?;
                        crate::undo::judge(guard, classes, &sizes, &bodies)?;
                        if let Some(land) = &*land {
                            land.judge(&bodies)?;
                        }
                        if let Some(engine) = self.engine.as_ref() {
                            engine
                                .clear_of_loads(live.tree(), preview.tree(), list)
                                .map_err(edit_lowering)?;
                        }
                        Ok(())
                    };
                    let turn = (redo, of);
                    let r = history.turn(turn, replica, &world, actor, now, &found, &mut rule);
                    r.map(|r| {
                        let hidden =
                            |t: &replica::tree::Tree, id| self.closed.hidden_from_all(t, id);
                        let said =
                            crate::undo::said::said(replica.tree(), &self.boot, &hidden, &r, redo);
                        let whose = crate::undo::said::whose(&r.made, actor, now);
                        left = crate::undo::said::and(said, whose);
                        sim::edit::Committed {
                            part: r.part,
                            names: BTreeMap::new(),
                        }
                    })
                };
                let done = match (&mut self.bodies, maps) {
                    (Some(b), Some(maps)) => {
                        // Taken by a success alone, as the others: a refused one is let go of with them.
                        let done = b.commit_map(maps, write);
                        done.map(|c| (c, maps.checker.take()))
                    }
                    // Every edit a world with walkers commits reaches their town: none without its maps.
                    (Some(_), None) => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the undo".into(),
                    }),
                    (None, _) => write().map(|c| (c, None)),
                };
                done.map(|(c, mine)| (c, mine, places.take()))
            });
            if let Some(over) = held {
                spent.push(Box::new(over));
            }
            match done {
                Ok((c, mine, places)) => {
                    // The places of what it brought back, took away or moved, filed as an edit's are (#10360).
                    let replaced = places.as_ref().map(|p| p.things(&c.names));
                    let replaced = replaced.unwrap_or_default();
                    if let (Some(b), Some(places)) = (&mut self.bodies, places) {
                        match places.install(&mut b.slots, &c.names, Some(&mut b.town)) {
                            Ok(filed) => {
                                let tree = self.replica.tree();
                                for more in self.closed.filed_to_operator(actor, tree, filed) {
                                    left = crate::undo::said::and(left, more);
                                }
                            }
                            Err(e) => {
                                self.faults += 1;
                                eprintln!("worldd: undo places {}", e.name);
                            }
                        }
                        b.refile_seats(self.replica.tree(), &replaced);
                    }
                    self.places_edited.extend(replaced.iter().copied());
                    let mut touched = replaced;
                    touched.extend(c.part.effects.iter().map(|e| e.envelope.node));
                    self.unsealed = true;
                    // The edit checker's town installs the ground prepared for the undo, as it does an edit's (#8714).
                    if let Some(w) = &self.walkers {
                        w.committed(Arc::clone(&c.part), self.replica.version(), mine);
                    }
                    // #7688: what the undo or redo put back or took away, and the ground near it, judged again.
                    self.places_again(touched);
                    // An undo's entries name the edit it reverses as their cause, so the index by intent has none of
                    // them: its receipt lists its own (#8862). Of a large removal they are more than the 4096 nodes an
                    // edit may change, since each link that comes back is one too.
                    let entries = c.part.effects.iter().map(|e| e.envelope.sequence).collect();
                    // The timers of a thing it brought back fire again.
                    self.forms.effect_timers(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    let weather = sets_weather(&c.part);
                    self.keep_part(c.part);
                    self.keep_edits(actor, sequence);
                    // E209: an undo or redo changes what fills an assembly as an edit does.
                    if let Some(e) = self.engine.as_mut() {
                        e.edited(self.replica.tree());
                    }
                    // #7309: a definition the edit made, or its undo brought back, makes its activities.
                    self.define_activities(update);
                    if weather {
                        self.weather_back(now);
                    }
                    self.end(id, |_| {
                        edit_receipt((actor, sequence, id), entries, BTreeMap::new(), left)
                    });
                }
                Err(r) => self.end(id, |c| c.edit_refusal(actor, sequence, &r)),
            }
        }
        self.let_go(kept, spent);
    }

    /// Hands the history, with `actor`'s act `sequence` in it, to the thread that files it for the next start.
    fn keep_edits(&mut self, actor: Actor, sequence: u64) {
        if let (Some(k), Actor::Creator(id)) = (&mut self.kept_edits, actor) {
            k.keep(
                id,
                sequence,
                self.replica.version(),
                self.history.snapshot(),
            );
        }
    }

    /// A checked edit or undo back to the checker's thread, its bodies to be placed again: its turn goes on.
    fn goes_on(&mut self, job: CheckJob) -> bool {
        let on = self.edits.as_ref().is_some_and(|q| q.turn_goes_on(job));
        if on {
            self.edit_job_out();
        }
        on
    }

    /// Hands what the tick's edits and undos are done with to the edit checker's thread, to be dropped there (B12b,
    /// #10197).
    pub(super) fn let_go(
        &self,
        kept: Vec<sim::walk::town::RebindSurfaces>,
        spent: Vec<Box<dyn Send>>,
    ) {
        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::SeqCst;
            self.let_go.fetch_add(spent.len(), SeqCst);
            self.steps_held.store(self.steps.len(), SeqCst);
        }
        let Some(tx) = &self.edits else {
            return;
        };
        if !kept.is_empty() {
            let _ = tx.send(CheckJob::Release(kept));
        }
        if !spent.is_empty() {
            let _ = tx.send(CheckJob::Spent(spent));
        }
    }

    /// The tick's checked edits (G1b): each still open is committed through `sim::edit` on the live replica, as
    /// generic effects under its intent, and answered with a receipt carrying the map from names to ids; or refused
    /// whole, naming the failing operation. Placed nodes take their ids from the world's lineage, on the counter its
    /// intent ids use, so the two never meet.
    pub(super) fn edits(&mut self, now: Micros) {
        let (mut kept, mut spent) = (Vec::new(), Vec::<Box<dyn Send>>::new());
        let mut keep = |checked: &mut Result<Checked, Refused>| {
            if let Ok((.., Some(maps), _, _, _)) = checked {
                kept.push(std::mem::take(&mut maps.surfaces));
            }
        };
        for (id, mut checked, spot) in std::mem::take(&mut self.edited) {
            let Some(o) = self.open.get(&id) else {
                spent.push(Box::new(checked));
                continue;
            };
            let (actor, sequence, check) = (o.actor, o.sequence, o.check);
            if expired(o.expiry, now) {
                spent.push(Box::new(checked));
                self.end(id, |c| c.refusal(actor, sequence, "intent.expired"));
                continue;
            }
            // Every guard first; bodies that walked on, came or went send the same edit back to have them placed again
            // (B12b), and a map that changed meanwhile has it looked at again whole (#10418).
            let walked = match (&self.bodies, &mut checked) {
                (Some(b), Ok((.., Some(maps), _, _, _))) => b.check_map_or_walked(maps),
                _ => Ok(None),
            };
            let checked = match walked {
                Ok(Some(bases)) => {
                    let Ok(k) = checked else { unreachable!() };
                    if !self.places_bodies_again(id) {
                        spent.push(Box::new(k));
                        Err(never_still())
                    } else if self.goes_on(CheckJob::Reprepare(Box::new((id, k, bases)))) {
                        continue;
                    } else {
                        Err(no_checker())
                    }
                }
                Ok(None) => {
                    keep(&mut checked);
                    checked
                }
                Err(r) if map_changed(&r) && self.looks_again(id) => {
                    spent.push(Box::new(checked));
                    if self.edit_again(id) {
                        continue;
                    }
                    Err(no_checker())
                }
                Err(r) => {
                    spent.push(Box::new(checked));
                    Err(r)
                }
            };
            // #3695: a creator's weather (plain sets on the world node) is checked here and, once committed, written
            // through E6's weather (`sim::edit::weather::set`): its event and its timer follow the creator's record.
            let weather = match &checked {
                Ok((c, ..)) => self.weather_asked(&c.checked.edit.ops, now),
                Err(_) => Ok(None),
            };
            let (checked, weather) = match weather {
                Err(r) => {
                    spent.push(Box::new(checked));
                    (Err(r), None)
                }
                Ok(w) => (checked, w),
            };
            let stands: Result<(), Refused> = checked.as_ref().map_or(Ok(()), |prepared| {
                if prepared.6.0 != definition_basis(self.replica.tree()) {
                    return Err(Refused {
                        op: None,
                        name: "edit.stale",
                        detail: "definitions changed after preparation".into(),
                    });
                }
                let ops = prepared.0.checked.edit.ops.iter().enumerate();
                self.ends_there(ops.filter_map(|(i, op)| match op {
                    edit::Op::Remove {
                        node: edit::Ref::Node(gone),
                    } => Some((Some(i), *gone)),
                    _ => None,
                }))?;
                // What was in the open when it was checked may have been put away since.
                let (tree, ops) = (self.replica.tree(), &prepared.0.checked.edit.ops);
                self.closed.still_open(actor, tree, ops)?;
                if let Some(maps) = &prepared.4 {
                    outside_lowering(
                        self.engine.as_ref(),
                        &self.replica,
                        &maps.part.effects,
                        None,
                        now,
                    )
                    .map_err(edit_lowering)?;
                }
                if let Some(catalog) = &prepared.6.1 {
                    catalog
                        .structure
                        .activated(&self.structure, self.replica.tree())
                        .map_err(|r| Refused {
                            op: None,
                            name: r.name,
                            detail: r.detail,
                        })?;
                }
                Ok(())
            });
            let checked = match stands {
                Ok(()) => checked,
                Err(r) => {
                    spent.push(Box::new(checked));
                    Err(r)
                }
            };
            // #11587: what goes with what it takes away, read before it is written.
            let went = (checked.as_ref().ok())
                .and_then(|prepared| self.goes_with(&prepared.0.checked.edit.ops));
            // The edit itself and its maps, kept past its commit or its refusal to be let go off the clock.
            let mut held = None;
            // #8271: a check-only edit, judged by every guard below as its commit would be (the walkers' town's own
            // transaction among them, rolled back), and answered with what the commit would answer, a receipt with no
            // entries and no names; nothing is written, installed or kept for an undo.
            if check {
                let judged = checked.and_then(|prepared| {
                    let (c, souls, classes, mut reserved, maps, places, (_, update), said) =
                        prepared;
                    let (c, maps) = held.insert((c, maps));
                    let structure = update.as_ref().map_or(&self.structure, |u| &u.structure);
                    if let Some(b) = &self.bodies {
                        places.check(&b.slots, &b.runner.controller, self.replica.tree())?;
                    }
                    let current = self
                        .bodies
                        .as_ref()
                        .map(|b| buildsafe::judged(souls.clone(), &buildsafe::moving(b)));
                    let current_classes = self.bodies.as_ref().map(Bodies::classes);
                    let mut check = || {
                        sim::edit::check_guarded_classes_with(
                            &self.replica,
                            &mut reserved,
                            c,
                            current.as_deref().unwrap_or(&souls),
                            now,
                            structure,
                            current_classes.as_ref().unwrap_or(&classes),
                            &self.timed,
                            |live, effects| {
                                self.closed
                                    .open_to_operator(actor, live.tree(), effects, false)?;
                                outside_carries(self.engine.as_ref(), live, effects)
                            },
                        )
                    };
                    match (&mut self.bodies, maps) {
                        (Some(b), Some(maps)) => b.check_commit_map(maps, check),
                        (Some(_), None) => Err(Refused {
                            op: None,
                            name: "edit.map-unchecked",
                            detail: "no walkers' map was prepared for the edit".into(),
                        }),
                        (None, _) => check(),
                    }
                    .map(|_| (said, places))
                });
                if let Some(over) = held {
                    spent.push(Box::new(over));
                }
                self.steps.remove(&id);
                match judged {
                    Ok((said, places)) => {
                        // #11181: a thing it leaves farther off than a step, said before it is put there.
                        let tree = self.replica.tree();
                        let far = places.far_to_board(&|thing| {
                            self.closed.kept_from_operator(actor, tree, thing)
                        });
                        self.end(id, |_| {
                            let said = crate::undo::said::and(said, far);
                            let said = crate::went_with::and(said, went, true);
                            edit_receipt((actor, sequence, id), Vec::new(), BTreeMap::new(), said)
                        })
                    }
                    Err(r) => self.end(id, |k| k.no_room(actor, sequence, &r, spot)),
                }
                continue;
            }
            let committed = checked.and_then(|prepared| {
                let (c, souls, classes, mut reserved, maps, places, (_, update), said) = prepared;
                let (c, maps) = held.insert((c, maps));
                let structure = update.as_ref().map_or(&self.structure, |u| &u.structure);
                if let Some(b) = &self.bodies {
                    places.check(&b.slots, &b.runner.controller, self.replica.tree())?;
                }
                let current = self
                    .bodies
                    .as_ref()
                    .map(|b| buildsafe::judged(souls.clone(), &buildsafe::moving(b)));
                let current_classes = self.bodies.as_ref().map(Bodies::classes);
                // What the edit overwrites, kept for its undo (G4, #3694): read before it is written.
                let before = sim::edit::undo::Before::of(
                    self.replica.tree(),
                    c.checked.reads.iter().map(|(_, id)| *id),
                )
                .closing(self.replica.tree(), &|t, parent| {
                    self.closed.holds(t, parent)
                })
                .through(c.stood.clone());
                let running = (self.forms).running(self.replica.tree(), &c.checked.edit.ops);
                let mut commit = || {
                    sim::edit::commit_guarded_classes_with(
                        &mut self.replica,
                        &mut reserved,
                        c,
                        current.as_deref().unwrap_or(&souls),
                        now,
                        structure,
                        current_classes.as_ref().unwrap_or(&classes),
                        &self.timed,
                        |live, effects| {
                            self.closed
                                .open_to_operator(actor, live.tree(), effects, false)?;
                            outside_carries(self.engine.as_ref(), live, effects)
                        },
                    )
                };
                let done = match (&mut self.bodies, maps) {
                    (Some(b), Some(maps)) => {
                        // Taken by a success alone, as the others: a refused one is let go of with them.
                        let done = b.commit_map(maps, commit);
                        done.map(|c| (c, maps.checker.take()))
                    }
                    // Every edit a world with walkers commits reaches their town: none without its maps.
                    (Some(_), None) => Err(Refused {
                        op: None,
                        name: "edit.map-unchecked",
                        detail: "no walkers' map was prepared for the edit".into(),
                    }),
                    (None, _) => commit().map(|c| (c, None)),
                };
                done.map(|(c, mine)| (c, mine, places, (before, running), update, said))
            });
            if let Some(over) = held {
                spent.push(Box::new(over));
            }
            let step = self.steps.remove(&id);
            match committed {
                Ok((c, mine, places, (before, running), update, mut said)) => {
                    let part = Arc::clone(&c.part);
                    let replaced = places.things(&c.names);
                    if let Some(b) = &mut self.bodies {
                        match places.install(&mut b.slots, &c.names, Some(&mut b.town)) {
                            Ok(filed) => {
                                let tree = self.replica.tree();
                                for more in self.closed.filed_to_operator(actor, tree, filed) {
                                    said = crate::undo::said::and(said, more);
                                }
                            }
                            Err(e) => {
                                self.faults += 1;
                                eprintln!("worldd: edit places {}", e.name);
                            }
                        }
                        // A seat the edit made is found by a sit by kind too (#3178), and one it gave another entry by
                        // that one's (#4932).
                        b.refile_seats(self.replica.tree(), &replaced);
                    }
                    // #7688: the places the edit touched, and those near ground it cut again, judged again off the
                    // clock (handed to the checker after `committed` below, which its town installs first).
                    self.places_edited.extend(replaced.iter().copied());
                    let mut touched = replaced;
                    touched.extend(c.part.effects.iter().map(|e| e.envelope.node));
                    self.unsealed = true;
                    // The edit checker's town installs the ground prepared for this edit (#3743), or is built again
                    // from a copy with it (G1e).
                    if let Some(w) = &self.walkers {
                        w.committed(Arc::clone(&c.part), self.replica.version(), mine);
                    }
                    self.places_again(touched);
                    self.receipts.index(&c.part.effects);
                    self.effects.extend(c.part.effects.iter().cloned());
                    self.keep_part(c.part);
                    // E209: the assemblies' facts, written again at the next tick where the edit changed them.
                    if let Some(e) = self.engine.as_mut() {
                        e.edited(self.replica.tree());
                    }
                    // #7309: a definition the edit made, or its undo brought back, makes its activities.
                    self.define_activities(update);
                    if let Some(w) = weather {
                        self.put_weather(now, w);
                    }
                    // What ran on a thing it made anew runs on (#12143), written before its undo is kept too.
                    let tree = self.replica.tree();
                    let (timers, ended) = self.forms.runs_on(tree, running, &c.names, now);
                    self.set_timers(timers, "what runs on in a thing made anew");
                    said = crate::undo::said::and(said, ended);
                    // Kept for its undo after E6's write, so its inverse sets the weather's next change back too and
                    // the world node's hash it left is the one that write left (#5073 follow-up).
                    let closes = |t: &replica::tree::Tree, parent| self.closed.holds(t, parent);
                    self.history.record_told(
                        &before,
                        &self.replica,
                        &part,
                        step,
                        sim::edit::undo::When { at: now, actor },
                        &closes,
                    );
                    self.keep_edits(actor, sequence);
                    let said = crate::went_with::and(said, went, false);
                    self.end(id, |k| {
                        let entries = k.receipts.entries(id).to_vec();
                        edit_receipt((actor, sequence, id), entries, c.names, said)
                    });
                }
                Err(r) => self.end(id, |k| k.no_room(actor, sequence, &r, spot)),
            }
        }
        self.let_go(kept, spent);
    }
}
