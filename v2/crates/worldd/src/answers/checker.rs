//! The edit checker, beside the tick.

use super::*;

/// A physical load's resting geometry belongs to the creator's edit, before its map and body guard.
/// Resolve exact stored or same-batch definitions first; catalogue entries are only for admitted boot kinds.
/// `edit::check` still admits the definitions and the complete enriched batch together.
fn creator_resting_solids(
    edit: &mut edit::Edit,
    copy: &Replica,
    world: &edit::World,
    entries: &replica::rules::json::Value,
    structure: &sim::structure::Structure,
    parts: &BTreeSet<u64>,
) -> Result<(), Refused> {
    use replica::kinds::defined;
    use replica::rules::json::Value as Json;
    use sim::ground::scene::{F_SOLIDS, solids_for_entry};

    let boot = defined::namespaces(copy.header().kinds.iter().map(Name::as_str));
    let mut made = BTreeMap::new();
    for op in &edit.ops {
        if let edit::Op::Place { kind, fields, .. } = op
            && defined::is_definition(kind.as_str())
            && let Some(Value::Bytes(sent)) = fields.get(&defined::ENTRY)
            && let Ok(d) = defined::read(sent, &|ns| boot.contains(ns))
        {
            made.insert(d.full, d.entry);
        }
    }
    for (i, op) in edit.ops.iter_mut().enumerate() {
        let edit::Op::Place {
            name, kind, fields, ..
        } = op
        else {
            continue;
        };
        if parts.contains(name) {
            continue;
        }
        let exact = made
            .get(kind.as_str())
            .cloned()
            .or_else(|| defined::entry_named(copy.tree(), kind.as_str()));
        // A custom holder's pointed slots belong to this exact revision, just
        // like its solids. Ordinary holders need not be joining kinds.
        if let Some(rows) = exact.as_ref().and_then(engine::thing_slot_rows) {
            fields.entry(sim::ground::scene::F_SLOTS).or_insert(rows);
        }
        if fields.contains_key(&F_SOLIDS) {
            continue;
        }
        let entry = exact.as_ref().or_else(|| {
            world.kinds.get(kind.as_str())?;
            entries.obj()?.iter().find_map(|(_, e)| {
                (e.get("kind").and_then(Json::str)
                    == Some(replica::world_model::plain(kind.as_str())))
                .then_some(e)
            })
        });
        let Some(entry) = entry else { continue };
        // Plans describe a volume for the parts. Do not synthesize an enclosing
        // box from a creator's bounds when this plan declares no solids of its own.
        if exact.is_some()
            && structure.is_assembly(kind.as_str())
            && entry
                .get("geometry")
                .is_none_or(|g| g.get("solids_mm").is_none())
        {
            fields.insert(F_SOLIDS, Value::Array(Vec::new()));
            continue;
        }
        // Ordinary ways and building plans retain their existing normalization. Physical carry loads,
        // including loads which also declare a floor way, use the same geometry as startup.
        if sim::activity::carry::Load::of(entry).is_err()
            || buildsafe::rests_unboxed(entry, fields, structure)
        {
            continue;
        }
        if let Some(solids) = solids_for_entry(entry).map_err(|detail| Refused {
            op: Some(i),
            name: "part.geometry",
            detail,
        })? {
            fields.insert(F_SOLIDS, solids);
        }
    }
    Ok(())
}

/// A creator's definitions' forms (#3697) pass the entry checker content entries pass: the import check, and each form
/// that takes no arguments binds, its steps and its effects. Refused `kind.invalid`, naming the form.
fn definitions_form_checked(c: &edit::Checked) -> Result<(), Refused> {
    use replica::kinds::defined;
    for (i, op) in c.edit.ops.iter().enumerate() {
        let edit::Op::Place { kind, fields, .. } = op else {
            continue;
        };
        let Some(replica::encode::Value::Bytes(b)) = fields.get(&defined::ENTRY) else {
            continue;
        };
        // One defined by its pin alone has no record: its rules are the release's (#11113).
        if !defined::is_definition(kind.as_str()) || b.is_empty() {
            continue;
        }
        let no = |detail: String| Refused {
            op: Some(i),
            name: "kind.invalid",
            detail,
        };
        let d = defined::read_new(b, &|_| false).map_err(|(_, why)| no(why))?;
        // #7309: its roles make its activity as a start's entry's do, or it is refused by why they do not.
        crate::activity_kinds::activity_kinds(&[(
            replica::world_model::plain(&d.full).to_owned(),
            d.entry.clone(),
        )])
        .map_err(|why| no(format!("roles: {why}")))?;
        skills::form_runner::check(&d.entry)
            .map_err(|r| no(format!("{}: {}", r.name, r.detail)))?;
        for (form, f) in d
            .entry
            .get("forms")
            .and_then(replica::rules::json::Value::obj)
            .unwrap_or(&[])
        {
            // A form that takes no arguments binds its steps and its effects now, as its run would (#3697 review);
            // what `kind.effects` cannot see without the run's arguments is refused for that run alone.
            if f.get("takes").is_none() {
                skills::form_runner::bind(&d.entry, form)
                    .map_err(|r| no(format!("{form}: {}: {}", r.name, r.detail)))?;
                skills::form_runner::bind_effects(&d.entry, form)
                    .map_err(|r| no(format!("{form}: {}: {}", r.name, r.detail)))?;
                // #11112: and each of its stages.
                sim::forms::bind_stages(&d.entry, form)
                    .map_err(|r| no(format!("{form}: {}: {}", r.name, r.detail)))?;
            }
        }
    }
    Ok(())
}

/// The way thread (0.135 R2): each lift's way search ([`engine::WayAsk::search`]), off the clock, in the order asked;
/// each answer goes back to the clock as [`Event::Way`]. However the thread ends, the clock is told
/// ([`Event::WaysGone`]), so no lift waits for a way that never comes.
pub(super) fn way_searcher(events: Sender<Event>) -> std::io::Result<Sender<engine::Search>> {
    /// Says [`Event::WaysGone`] when the thread ends, by a return or by a panic.
    struct Gone(Sender<Event>);
    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = self.0.send(Event::WaysGone);
        }
    }
    let (tx, rx) = channel::<engine::Search>();
    thread::Builder::new()
        .name("carry-way".into())
        .spawn(move || {
            let _gone = Gone(events.clone());
            // A crew's search goes on a slice at a time, in turn with what else is asked, so none waits for a long one.
            let mut waiting: VecDeque<engine::Search> = VecDeque::new();
            loop {
                if waiting.is_empty() {
                    match rx.recv() {
                        Ok(ask) => waiting.push_back(ask),
                        Err(_) => break,
                    }
                }
                waiting.extend(rx.try_iter());
                let Some(ask) = waiting.pop_front() else {
                    continue;
                };
                // A panic in one search refuses that lift, or tells that crew that no way was proven, so that it sets its
                // part down and its place is passed over; the thread goes on.
                fn caught<T>(search: impl FnOnce() -> R<T>) -> R<T> {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(search)).unwrap_or_else(
                        |_| {
                            Err(Refusal {
                                name: "carry-unproven",
                                detail: "the way search failed".into(),
                            })
                        },
                    )
                }
                let back = match ask {
                    engine::Search::Lift(ask) => {
                        let way = caught(|| ask.search());
                        Event::Way(Box::new((*ask, way)))
                    }
                    engine::Search::Crew(mut ask) => {
                        let way =
                            caught(|| Ok(ask.go_on())).unwrap_or_else(|r| Some(Err((r, None))));
                        let Some(way) = way else {
                            waiting.push_back(engine::Search::Crew(ask));
                            continue;
                        };
                        Event::CrewWay(Box::new((*ask, way)))
                    }
                    engine::Search::Drive(mut ask) => {
                        let none = sim::courses::driven::Found::Unsure(None);
                        let found = caught(|| Ok(ask.go_on())).unwrap_or(Some(none));
                        let Some(found) = found else {
                            waiting.push_back(engine::Search::Drive(ask));
                            continue;
                        };
                        Event::DriveWay(Box::new((*ask, found)))
                    }
                };
                if events.send(back).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

/// The edit checker's thread (G1b): each edit is checked (`replica::edit::check`) and planned (`sim::edit::plan_on`,
/// G2's safety guard on the town, G2b) on the newest frozen copy that stands at the version it was planned against
/// (and after the last edit committed), or after a second whatever it stands at, never on the live tree. G2 is given
/// that copy's open ground and its Souls' bodies ([`crate::buildsafe`], G1c), with the bodies the controller holds as
/// the clock last handed them off, walkers and the next corner of each walker's line among them (G1d): the plan cuts
/// only what the edit can affect on the checker's own town ([`buildsafe::TownCopy`], G1e), and the commit judges the
/// bodies (lookups only), so an edit that would bury a Soul, cut it off or change what it uses is refused by name,
/// naming the Soul. While no edit waits, the town is built (again) ahead of the next. With `creator` (G1e), the
/// creator is the one it names now.
///
/// The same thread checks a Soul's set-down (#3604, [`crate::setdown::check`]) on the same town, with the engine's
/// rules: a world with the engine and no creator has the thread for set-downs alone, and refuses every edit.
///
/// `fresh_wait` bounds its wait for the bodies at a job's tick: [`FRESH_WAIT`] on a free-running clock, none in
/// lockstep (S10c).
///
/// With `kept_ways` (#9127), the list of the crossings kept open with no room for a whole body is made again on that town
/// while no edit waits, after each that changed it.
///
/// With `births`, a set of the world's arrival naming a place Souls born at could not walk away from is refused by name
/// (#5006, [`arrival_stands`]), judged from the town's `entry` when one is known. From it too, places are filed where a
/// start files them (#10384).
#[allow(clippy::too_many_arguments)]
pub(super) fn edit_checker(
    mut world: Option<edit::World>,
    mut set_downs: Option<(replica::tree::Rules, Minter)>,
    creator: Option<Arc<buildsafe::Creator>>,
    publisher: Arc<Publisher>,
    walkers: Arc<buildsafe::Moving>,
    events: Sender<Event>,
    (entries, closed): (Arc<replica::rules::json::Value>, Arc<crate::closed::Closed>),
    fresh_wait: Option<Duration>,
    (births, entry): (bool, Option<(Id, Vec3)>),
    mut place_classes: Option<crate::place_classes::Served>,
    mut kept_ways: Option<crate::kept_ways::List>,
    #[cfg(any(test, debug_assertions))] part_checked: Option<PartCheckHook>,
    #[cfg(any(test, debug_assertions))] places_judged: Option<PlacesJudgedHook>,
    #[cfg(any(test, debug_assertions))] set_down_planned: Option<SetDownPlannedHook>,
    jobs: check_jobs::Jobs,
) -> R<Sender<(u64, CheckJob)>> {
    let (tx, rx) = channel::<(u64, CheckJob)>();
    // The Souls' kinds: the edit world's, else the engine's rules' (a world checking set-downs alone, #3604).
    let kinds = match (&world, &set_downs) {
        (Some(w), _) => w.kinds.clone(),
        (None, Some((r, _))) => r.kinds.clone(),
        (None, None) => BTreeMap::new(),
    };
    // #9948: a set-down keeps clear of things that state a size and no boxes.
    if let Some((rules, _)) = &mut set_downs {
        rules.sizes = replica::tree::Sizes::all(&entries);
    }
    /// Says [`Event::EditsGone`] when the thread ends, by a return or by a panic (#8788).
    struct Gone(Sender<Event>);
    impl Drop for Gone {
        fn drop(&mut self) {
            let _ = self.0.send(Event::EditsGone);
        }
    }
    thread::Builder::new()
        .name("edit-check".into())
        .spawn(move || {
            // Dropped after `rx`: a job sent later is refused to its sender, so none is counted and never answered.
            let _gone = Gone(events.clone());
            let rx = rx;
            let mut town = buildsafe::TownCopy::new(kinds.clone());
            town.entry = entry;
            let mut catalog: Option<(Vec<String>, engine::Physical)> = None;
            // The kinds a form makes where a body stands, with their outlines (#6520), loaded as the forms load them.
            let mut made_kinds = acts::loaded(&entries);
            // #7820 A4: actor-to-stand reach for a legal endpoint at a place.
            let seat_reach = crate::moves::library()
                .map(|l| crate::edit_places::seat_reach(&l))
                .unwrap_or(replica::moves::REACH_MOST);
            // #11342: the points the forms of each kind walk to.
            let mut points = crate::shuts::Points::of(&entries);
            loop {
                // The tick whose bodies the job is checked against (S10).
                let (need, next) = match rx.recv_timeout(EDIT_IDLE) {
                    Ok((need, job)) => (need, Ok(job)),
                    Err(e) => (0, Err(e)),
                };
                let next = match next {
                    Err(RecvTimeoutError::Disconnected) => break,
                    Ok(CheckJob::Release(kept)) => {
                        drop(kept);
                        continue;
                    }
                    Ok(CheckJob::Spent(edits)) => {
                        drop(edits);
                        continue;
                    }
                    // #7688: the place classes judged again on this thread's town, with every committed edit
                    // installed; a panic or a failed write is the clock's fault by name, never the clock's stop.
                    Ok(CheckJob::PlaceClasses(job)) => {
                        let (now, touched) = *job;
                        town.add(walkers.take());
                        let copy = publisher.wait_for(walkers.edited(), Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        let Some(served) = place_classes.as_mut() else {
                            if events.send(Event::PlacesNoneTake(Vec::new())).is_err() {
                                break;
                            }
                            continue;
                        };
                        // #7681: which things no class could take any place of, before and after.
                        let before = served.fact.none_take(&now);
                        let judged = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            town.on(&copy, ground, false)
                                .map(|t| served.edited(t, &now, &touched))
                        }));
                        let changed: Vec<(Id, bool)> = served
                            .fact
                            .none_take(&now)
                            .into_iter()
                            .filter(|(t, none)| before.get(t) != Some(none))
                            .collect();
                        let failed = match judged {
                            Ok(Some(Ok(_)) | None) => None,
                            Ok(Some(Err(e))) => Some(format!("not written: {e}")),
                            Err(_) => {
                                town.reset();
                                Some("judging panicked".into())
                            }
                        };
                        if let Some(why) = failed
                            && events.send(Event::PlaceClassesFailed(why)).is_err()
                        {
                            break;
                        }
                        #[cfg(any(test, debug_assertions))]
                        if let Some(hook) = &places_judged {
                            hook();
                        }
                        // Last, and always: the clock counts this answer (#8788).
                        if events.send(Event::PlacesNoneTake(changed)).is_err() {
                            break;
                        }
                        continue;
                    }
                    // B12b: only placing, on the surfaces kept with the edit; no check, plan, rebuild or map.
                    Ok(CheckJob::Reprepare(job)) => {
                        let (id, mut checked, bases) = *job;
                        let placed = jobs.caught("reprepare", || match checked.4.as_mut() {
                            Some(maps) => maps.reprepare(&bases),
                            None => Err(Refused {
                                op: None,
                                name: "edit.body-stale",
                                detail: sim::controller::BODY_MOVED.into(),
                            }),
                        });
                        let placed = placed.unwrap_or_else(|| {
                            Err(Refused {
                                op: None,
                                name: EDIT_FAILED,
                                detail: check_jobs::PLACED.into(),
                            })
                        });
                        let result = placed.map(|()| checked);
                        if events.send(Event::Edited(Box::new((id, result, None)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    Ok(CheckJob::PlaceUndo(job)) => {
                        let (id, mut checked, bases) = *job;
                        let placed = jobs.caught("place-undo", || {
                            checked.maps.as_mut().map_or(Ok(()), |m| m.reprepare(&bases))
                        });
                        let placed = placed.unwrap_or_else(|| {
                            Err(Refused {
                                op: None,
                                name: EDIT_FAILED,
                                detail: check_jobs::PLACED.into(),
                            })
                        });
                        let result = placed.map(|()| checked);
                        if events.send(Event::Undone(Box::new((id, result)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    Ok(CheckJob::PlaceOwed(job)) => {
                        let (back, bases) = *job;
                        let failed = back.failed();
                        let back = jobs.caught("place-owed", || back.place_again(&bases));
                        let back = back.unwrap_or(failed);
                        if events.send(Event::Owed(Box::new(back))).is_err() {
                            break;
                        }
                        continue;
                    }
                    next => next,
                };
                // Each edit committed since, on the town; a copy that holds them all, for a town built whole.
                town.add(walkers.take());
                let edited = walkers.edited();
                let job = match next {
                    Ok(job) => job,
                    Err(_) => {
                        // #7688: a place-classes file whose write failed, written again.
                        if let Some(Err(e)) = place_classes.as_mut().and_then(|s| s.retry())
                            && events
                                .send(Event::PlaceClassesFailed(format!("not written: {e}")))
                                .is_err()
                        {
                            break;
                        }
                        let copy = publisher.wait_for(edited, Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        // Nobody asked for it: one that fails is said in the log.
                        let _: R<()> = jobs.on_town(&mut town, ("idle", ""), |town| {
                            town.on(&copy, ground, true);
                            Ok(())
                        });
                        #[cfg(debug_assertions)]
                        if let Some(own) = town.on(&copy, ground, true) {
                            owed_map::compare_own(&copy, edited, own);
                        }
                        // #9127: once no edit waits, never in an edit's own time. It only tells: a panic ends the
                        // telling, not the thread.
                        if let Some(list) = kept_ways.as_mut()
                            && let Some(own) = town.if_changed()
                        {
                            let said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                list.renew(own)
                            }));
                            match said {
                                Ok(line) => line.iter().for_each(|l| eprintln!("{l}")),
                                Err(_) => {
                                    town.reset();
                                    kept_ways = None;
                                    eprintln!(
                                        "worldd: the list of crossings with no room for a whole body panicked: not \
                                         made again until the next start"
                                    );
                                }
                            }
                        }
                        continue;
                    }
                };
                #[cfg(test)]
                while world.as_ref().is_some_and(|w| tests::held(w.creator)) {
                    thread::sleep(Duration::from_millis(1));
                }
                // The creator whose test is told when this job's result is on the clock's queue ([`tests::sent`]).
                #[cfg(test)]
                let sent_for = world.as_ref().map(|w| w.creator);
                let (id, (e, stood, through), reserved, reserved_end) = match job {
                    CheckJob::Edit(id, e, reserved, end) => {
                        let e = (e.edit.clone(), e.stood.clone(), e.through.clone());
                        (id, e, reserved, end)
                    }
                    // An undo or a redo (#3694): the creator, G2's rule and the maps on its previewed part.
                    CheckJob::Undo(job) => {
                        let (id, actor, redo, would) = *job;
                        // Its time by stage, as an edit's (#5216, #8714).
                        let stages = measures::EditStages::start();
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version));
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        stages.end(measures::EDIT_BASIS);
                        let who = match (&world, &creator) {
                            (None, _) => Ok(None),
                            (Some(w), c) => {
                                let own = Ok(Some(w.creator));
                                c.as_ref().map_or(own, |c| c.admits(actor))
                            }
                        };
                        // A panic in it is answered by name, as in an edit's (#3958).
                        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            #[cfg(test)]
                            if world.as_ref().is_some_and(|w| tests::breaks(w.creator)) {
                                panic!("a test's panic in an undo's check");
                            }
                            if late || copy.version() < needed {
                                return Err(Refused {
                                    op: None,
                                    name: "edit.stale",
                                    detail: if late {
                                        "the bodies at the job's tick were not built in time".into()
                                    } else {
                                        "the published copy has not reached the map basis".into()
                                    },
                                });
                            }
                            crate::undo::check(
                                crate::undo::Ask {
                                    actor,
                                    creator: who?,
                                    redo,
                                    would,
                                    copy: &copy,
                                    kinds: &kinds,
                                    entries: &entries,
                                    moving: &snapshot.bodies,
                                    sizes: &snapshot.classes,
                                    source: snapshot.map.as_deref(),
                                    movers: &snapshot.movers,
                                    stages: &stages,
                                    awaited: &|| walkers.awaited(id),
                                },
                                &mut town,
                            )
                        }))
                        .unwrap_or_else(|p| Err(check_panicked(&mut town, p.as_ref())));
                        measures::EDIT_CHECKS.checked(&stages);
                        if events.send(Event::Undone(Box::new((id, checked)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    // A Soul's set-down (#3604): E4's plan, part and G2's rule on the town, off the clock; and, for a
                    // thing walkers go round, the walkers' maps from the same basis an edit's are prepared from.
                    CheckJob::SetDown(a) => {
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(a.planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        let said = ("set-down", check_jobs::SET_DOWN);
                        let checked = jobs.on_town(&mut town, said, |town| {
                            #[cfg(any(test, debug_assertions))]
                            if let Some(hook) = &set_down_planned {
                                hook();
                            }
                            let checked = match &mut set_downs {
                                _ if late || copy.version() < needed => Err(Told::from(Refusal {
                                    name: "edit.stale",
                                    detail: if late {
                                        "the bodies at the job's tick were not built in time".into()
                                    } else {
                                        "the published copy has not reached the map basis".into()
                                    },
                                })),
                                Some((rules, mint)) => {
                                    let souls = buildsafe::souls(&copy, &kinds);
                                    let bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
                                    let t = town.on(&copy, ground, false);
                                    let classes = &snapshot.classes;
                                    let said = (&*entries, &*closed);
                                    crate::setdown::check(
                                        &a, &copy, said, t, rules, mint, &bodies, classes, souls,
                                    )
                                }
                                None => Err(Told::from(Refusal {
                                    name: "setdown-off",
                                    detail: String::new(),
                                })),
                            };
                            checked.and_then(|c| {
                                let maps = match (&snapshot.map, c.walk) {
                                    (Some(source), true) => {
                                        let p = sim::setdown::part(
                                            copy.header(),
                                            copy.version(),
                                            a.at,
                                            a.soul,
                                            Cause::Intent(a.id),
                                            c.entries.clone(),
                                        )?;
                                        let maps = buildsafe::PreparedMaps::prepare_part(
                                            &copy,
                                            Arc::new(p),
                                            source,
                                            &snapshot.movers,
                                        )
                                        .map_err(|r| Refusal {
                                            name: r.name,
                                            detail: r.detail,
                                        })?;
                                        Some(maps)
                                    }
                                    _ => None,
                                };
                                Ok((c, maps))
                            })
                        });
                        if events
                            .send(Event::SetDown(Box::new((a.id, checked))))
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                    // A form's things made where its body stands (#6520): E4's makes and G2's rule on the town, off
                    // the clock, as a set-down's; flat things only, so no walkers' maps.
                    // #7820: a form run's entries that move a thing walkers go round: the walkers' maps from their
                    // part, on the same basis a set-down's are prepared from.
                    CheckJob::Held(job) => {
                        let (id, mut effects, planned) = *job;
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let checked = jobs.caught("held", || if late || copy.version() < needed {
                            Err(Refusal {
                                name: "edit.stale",
                                detail: if late {
                                    "the bodies at the job's tick were not built in time".into()
                                } else {
                                    "the published copy has not reached the map basis".into()
                                },
                            })
                        } else {
                            for (k, e) in effects.iter_mut().enumerate() {
                                e.envelope.sequence = copy.version() + k as u64;
                            }
                            match &snapshot.map {
                                None => Ok(None),
                                Some(source) => {
                                    let of =
                                        (&snapshot.bodies[..], &snapshot.classes, &snapshot.locks);
                                    // What it changes of what stands is judged first (#11564): who is in the way is
                                    // named, and no map is cut for it.
                                    crate::follows::Judged::of(
                                        &copy,
                                        &mut town,
                                        (&kinds, &entries),
                                        of,
                                        &effects,
                                    )
                                    .and_then(|standing| {
                                        let p = part_of(copy.header(), &effects)?;
                                        let mut maps = buildsafe::PreparedMaps::prepare_part(
                                            &copy,
                                            Arc::new(p),
                                            source,
                                            &snapshot.movers,
                                        )
                                        .map_err(|r| Refusal {
                                            name: r.name,
                                            detail: r.detail,
                                        })?;
                                        maps.standing = standing.map(Box::new);
                                        Ok(Some(maps))
                                    })
                                }
                            }
                        });
                        let checked =
                            checked.unwrap_or_else(|| Err(check_jobs::failed(check_jobs::HELD)));
                        if events.send(Event::Held(Box::new((id, checked)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    // #10418: several of the last two, on one map.
                    CheckJob::Several(all) => {
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(several::asked_on(&all));
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let planned = || {
                            #[cfg(any(test, debug_assertions))]
                            if let Some(hook) = &set_down_planned {
                                hook();
                            }
                        };
                        let on = several::On {
                            copy: &copy,
                            snapshot: &snapshot,
                            kinds: &kinds,
                            entries: &entries,
                            closed: &closed,
                            jobs: &jobs,
                            planned: &planned,
                        };
                        let began = Instant::now();
                        let back = match late || copy.version() < needed {
                            true => several::unseen(all),
                            false => several::check(all, &on, &mut set_downs, &mut town),
                        };
                        measures::SHARED_MAPS.took(began.elapsed());
                        if events.send(Event::Several(Box::new(back))).is_err() {
                            break;
                        }
                        continue;
                    }
                    CheckJob::Make(job) => {
                        let (key, a) = *job;
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(a.planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let ground = buildsafe::open_ground(&copy);
                        let said = ("make", check_jobs::MAKE);
                        let checked = jobs.on_town(&mut town, said, |town| {
                        // Each kind as the world's header pins it, read as the one loaded here of its plain name.
                        for k in &a.kinds {
                            if made_kinds.get(k.as_str()).is_none()
                                && let Some(n) = made_kinds.admits().into_keys().find(|n| {
                                    replica::world_model::plain(n)
                                        == replica::world_model::plain(k.as_str())
                                })
                            {
                                made_kinds.also_named(k.as_str(), &n);
                            }
                        }
                        match &mut set_downs {
                            _ if late || copy.version() < needed => Err(Refusal {
                                name: "edit.stale",
                                detail: if late {
                                    "the bodies at the job's tick were not built in time".into()
                                } else {
                                    "the published copy has not reached the map basis".into()
                                },
                            }),
                            Some((rules, mint)) => {
                                let souls = buildsafe::souls(&copy, &kinds);
                                let bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
                                let t = town.on(&copy, ground, false);
                                crate::setdown::check_makes(
                                    &a,
                                    &copy,
                                    &entries,
                                    t,
                                    rules,
                                    &made_kinds,
                                    mint,
                                    &bodies,
                                    &snapshot.classes,
                                    souls,
                                )
                            }
                            None => Err(Refusal {
                                name: "setdown-off",
                                detail: String::new(),
                            }),
                        }
                        });
                        if events.send(Event::Made(Box::new((key, checked)))).is_err() {
                            break;
                        }
                        continue;
                    }
                    // A crew's take or seating (0.135 A2): the walkers' maps from its part, as a set-down's.
                    CheckJob::Part(job) => {
                        let (r, planned, mut times) = *job;
                        times.begun();
                        let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                            Ok(s) => (s, false),
                            Err(s) => (s, true),
                        };
                        let needed = snapshot
                            .map
                            .as_ref()
                            .map_or(edited, |m| edited.max(m.version))
                            .max(planned);
                        let copy = publisher.wait_for(needed, Duration::from_secs(1));
                        let mut unsafe_bodies = Vec::new();
                        let name = format!("part {:?}", r.step);
                        let said = (name.as_str(), check_jobs::of_step(r.step));
                        let checked = jobs.on_town(&mut town, said, |town| match &snapshot.map {
                            _ if late || copy.version() < needed => Err(Refusal {
                                name: "edit.stale",
                                detail: if late {
                                    "the bodies at the job's tick were not built in time".into()
                                } else {
                                    "the published copy has not reached the map basis".into()
                                },
                            }),
                            Some(source) => {
                                let mut effects = r.town_part();
                                for (k, e) in effects.iter_mut().enumerate() {
                                    e.envelope.sequence = copy.version() + k as u64;
                                }
                                // G2's rule on the seating as walkers see it, its guard kept for the commit.
                                let holders = crew_holders(&r);
                                let mut souls = buildsafe::souls(&copy, &kinds);
                                souls.retain(|w| !holders.contains(&w.body));
                                let mut bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
                                // The world's own step holds all: it is judged for each of their classes, and the
                                // clock leads those whom it shuts in clear of it ([`PartMaps::leads_out`]).
                                let forced = r.step == crate::assembly::Step::Forced;
                                bodies.retain(|w| forced || !holders.contains(&w.body));
                                part_of(copy.header(), &effects).and_then(|p| {
                                    let ground = buildsafe::open_ground(&copy);
                                    let t = town.on(&copy, ground, false).ok_or(Refusal {
                                        name: "part.no-ground",
                                        detail: "the zone has no open ground".into(),
                                    })?;
                                    let known = sim::edit::safety::Known::of(t);
                                    // #7230: each body on its own class's map, as the walkers' map cuts round it.
                                    let ((guard, class_guards, mut v), rebuilt) =
                                        sim::edit::safety::check_kept_classes(
                                            copy.tree(),
                                            copy.header(),
                                            &p,
                                            &bodies,
                                            &known,
                                            &snapshot.classes,
                                        )
                                        .map_err(|e| {
                                            Refusal {
                                                name: "part.unsafe-check",
                                                detail: e,
                                            }
                                        })?;
                                    if let Some(why) = rebuilt.why {
                                        eprintln!(
                                            "worldd: carry.ground-whole: the whole ground is cut for a crew's part: {why}"
                                        );
                                    }
                                    // The ground the guard built is the walkers' too, on the same basis (#9242).
                                    let kept =
                                        sim::edit::PlannedMap::of(p.clone(), &known, rebuilt);
                                    v.retain(|u| {
                                        let mut theirs = bodies.iter().filter(|w| w.soul == u.soul);
                                        !theirs.any(|w| holders.contains(&w.body))
                                    });
                                    // The bodies in the way are kept by name: a landing waits for them (#7128).
                                    if let Err(error) = crate::setdown::part_verdict(&v) {
                                        unsafe_bodies = error.unsafe_bodies;
                                        return Err(error.reason);
                                    }
                                    let mut ground_check =
                                        ground_put_clear(&copy, t.ground, &r, &p)?;
                                    if r.step == crate::assembly::Step::Probe {
                                        // The same mapless landing that supersedes
                                        // a ground put can invalidate this probe.
                                        ground_check = Some(GroundCheck::Put(copy.version()));
                                    }
                                    let p = Arc::new(p);
                                    let refused = |e: Refused| Refusal {
                                        name: e.name,
                                        detail: e.detail,
                                    };
                                    let maps = match buildsafe::PreparedMaps::prepare_kept(
                                        &copy,
                                        Arc::clone(&p),
                                        kept,
                                        source,
                                        &snapshot.movers,
                                    ) {
                                        Ok(maps) => Some(maps),
                                        // #7128: a landing's own holder left inside its footprint has no place on
                                        // the prepared ground. When every body off it is a holder (the ground is
                                        // prepared for the others), the part is written without prepared maps,
                                        // judged again at its commit, and the walkers' ground rebuilt from it,
                                        // which steps the holder out, as a set-down's always was.
                                        Err(e)
                                            if e.name == "off-surface" && !holders.is_empty() =>
                                        {
                                            let others: Vec<_> = snapshot
                                                .movers
                                                .iter()
                                                .filter(|m| !holders.contains(&m.moved.id))
                                                .cloned()
                                                .collect();
                                            buildsafe::PreparedMaps::prepare_part(
                                                &copy,
                                                Arc::clone(&p),
                                                source,
                                                &others,
                                            )
                                            .map_err(refused)?;
                                            None
                                        }
                                        Err(e) => return Err(refused(e)),
                                    };
                                    // A served test's landing written as one whose holder is inside its footprint.
                                    #[cfg(debug_assertions)]
                                    let maps = maps.filter(|_| {
                                        r.step != crate::assembly::Step::GenericLanding
                                            || std::env::var_os("WORLDD_TEST_UNMAPPED_LANDING")
                                                .is_none()
                                    });
                                    if maps.is_none()
                                        && r.step == crate::assembly::Step::GenericLanding
                                    {
                                        ground_check =
                                            Some(GroundCheck::UnmappedLanding(copy.version()));
                                    }
                                    Ok(Some(PartMaps {
                                        ground_check,
                                        maps,
                                        guard,
                                        class_guards,
                                        souls,
                                        holders,
                                    }))
                                })
                            }
                            // A seating changes what walkers go round: never written without their maps, as a set-down's.
                            None => Err(Refusal {
                                name: "edit.map-unchecked",
                                detail: "no walkers' map was prepared for the seating".into(),
                            }),
                        });
                        let checked = checked.map_err(|reason: Refusal| crate::setdown::PartRefusal {
                            reason,
                            unsafe_bodies,
                        });
                        #[cfg(any(test, debug_assertions))]
                        if let Some(hook) = &part_checked {
                            hook(&r, part_maps_prepared(&checked));
                        }
                        times.ended();
                        if events
                            .send(Event::Part(Box::new((r, checked, Some(times)))))
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                    CheckJob::Owed(ask) => {
                        // The snapshot first: the town then has every commit its map holds, and one more only makes
                        // the answer stale. Nothing is waited for here ([`owed_map::ask`]).
                        let snapshot = walkers.current();
                        town.add(walkers.take());
                        let needed = walkers.edited();
                        let copy = publisher.wait_for(needed, Duration::ZERO);
                        let ground = buildsafe::open_ground(&copy);
                        let own = if copy.version() < needed {
                            Err(owed_map::NoMap::stale(
                                "the world at the last edit is not published yet",
                            ))
                        } else {
                            jobs.on_town(&mut town, ("owed", check_jobs::PLACED), |town| match town
                                .on(&copy, ground, false)
                            {
                                Some(t) if owed_map::unseen(t, &ask) => {
                                    walkers.seed_again();
                                    Err(owed_map::NoMap::stale(
                                        "the checker's town is read from the walkers' again",
                                    ))
                                }
                                Some(t) => Ok(t.duplicate()),
                                None => Err(owed_map::NoMap::stale("no ground to add the load to")),
                            })
                        };
                        let souls = buildsafe::souls(&copy, &kinds);
                        if !owed_map::ask(*ask, own, souls, snapshot, &events) {
                            break;
                        }
                        continue;
                    }
                    CheckJob::Reprepare(_)
                    | CheckJob::PlaceUndo(_)
                    | CheckJob::PlaceOwed(_)
                    | CheckJob::Release(_)
                    | CheckJob::Spent(_)
                    | CheckJob::PlaceClasses(_) => {
                        continue;
                    }
                    CheckJob::Wear(request) => {
                        let request = *request;
                        let copy = publisher.wait_for(request.version, Duration::from_secs(1));
                        let result = jobs.caught("wear", || request.check(&copy));
                        let result =
                            result.unwrap_or_else(|| Err(check_jobs::failed(check_jobs::WEAR)));
                        if events
                            .send(Event::Worn(Box::new((request, result))))
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                };
                // Where the check's time goes, by stage (#5216): `edit_check` in `health.json`.
                let stages = measures::EditStages::start();
                let (snapshot, late) = match walkers.fresh(need, fresh_wait) {
                    Ok(s) => (s, false),
                    Err(s) => (s, true),
                };
                let source = snapshot.map.as_ref();
                let needed = source
                    .as_ref()
                    .map_or(edited, |m| edited.max(m.version))
                    .max(e.planned);
                let copy = publisher.wait_for(needed, Duration::from_secs(1));
                let ground = buildsafe::open_ground(&copy);
                stages.end(measures::EDIT_BASIS);
                let Some(world) = world.as_mut() else {
                    let r = Err(Refused {
                        op: None,
                        name: "edit.not-the-creator",
                        detail: "the world takes no edits".into(),
                    });
                    if events.send(Event::Edited(Box::new((id, r, None)))).is_err() {
                        break;
                    }
                    continue;
                };
                let own = Ok(Some(world.creator));
                let actor = e.actor;
                let who = creator.as_ref().map_or(own, |c| c.admits(actor));
                // An operator of the site changes what is in the open: the rest is not there for its edit.
                let mut e = e;
                let mut unseen = crate::closed::Unseen::default();
                let who = who.and_then(|c| {
                    if replica::operator::acts(e.actor) {
                        unseen = closed.unseen_to_operator(copy.tree(), &mut e.ops)?;
                    }
                    Ok(c)
                });
                // #5006: the place a set of the world's arrival names, judged once the check takes the edit.
                let arriving = births.then_some(entry).zip(arrival_named(&e));
                let mut spot = None;
                // #3958: a panic in the check or the plan answers the edit by name and keeps the thread (and every
                // edit after it) going, on a town built again.
                let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let checked = match who {
                        _ if late || copy.version() < needed => Err(Refused {
                            op: None,
                            name: "edit.stale",
                            detail: if late {
                                "the bodies at the job's tick were not built in time".into()
                            } else {
                                "the published copy has not reached the map basis".into()
                            },
                        }),
                        Err(refused) => Err(refused),
                        Ok(Some(c)) => {
                            let basis = definition_basis(copy.tree());
                            if catalog.as_ref().is_none_or(|(key, _)| key != &basis) {
                                catalog = Some((
                                    basis.clone(),
                                    engine::Physical::current(&entries, copy.tree()),
                                ));
                            }
                            let current = &catalog.as_ref().unwrap().1;
                            let update = current.after(&entries, copy.tree(), &e.ops)?;
                            let proposed = update.as_ref().unwrap_or(current);
                            let structure = Arc::clone(&proposed.structure);
                            let physical = Arc::clone(&proposed.entries);
                            world.creator = c;
                            let mut e = e;
                            // #9928: the edit as it was sent, before anything is added to it; one of somebody who may
                            // not edit is refused for that below, and told nothing of the thing.
                            let brought = if edit::claims::admits(&e, &copy, c) {
                                crate::state_values::judged(&mut e, &entries, copy.tree())?
                            } else {
                                None
                            };
                            buildsafe::with_buildings(&mut e, &entries, &world.kinds, copy.tree())
                                .and_then(|parts| {
                                    let entries = Arc::clone(&physical);
                                    buildsafe::stand_as_kinds(
                                        &mut e, &entries, &structure, &parts,
                                    )?;
                                    buildsafe::rest_as_kinds(&mut e, &entries, copy.tree(), &parts);
                                    // One that brings things in as they stood keeps the heights its file says (#11249).
                                    if stood.is_none() {
                                        buildsafe::float_as_kinds(
                                            &mut e,
                                            &entries,
                                            copy.tree(),
                                            ground,
                                        );
                                    }
                                    crate::assembly::turned_into_slots(
                                        &mut e,
                                        &entries,
                                        copy.tree(),
                                    );
                                    creator_resting_solids(
                                        &mut e, &copy, world, &entries, &structure, &parts,
                                    )?;
                                    crate::assembly::places_there(&e, &entries, copy.tree())?;
                                    crate::assembly::placed_in_slots(&mut e, copy.tree())?;
                                    // A part placed into a bay's slot joins as a Soul's put joins it (racks, lane C).
                                    crate::edit_joins::with_joins(
                                        &mut e, &copy, world, &structure,
                                    )?;
                                    // A thing laid along a line that is walked has its floor in the same edit (#11070).
                                    crate::decks::with_decks(
                                        &mut e,
                                        &copy,
                                        world,
                                        (&entries, ground),
                                    )?;
                                    // What stands of a thing follows its state in the same edit (#11564).
                                    crate::follows::with_follows(&mut e, &entries, copy.tree())?;
                                    let checked = edit::check(e, &copy, world)?;
                                    let checked = checked.with_stood(stood, c)?;
                                    let checked = checked.with_through(through, c)?;
                                    check_reservation(&checked.edit, &reserved, reserved_end)?;
                                    Ok(checked)
                                })
                                .and_then(|c| definitions_form_checked(&c).map(|()| c))
                                .and_then(|c| {
                                    crate::made_things::checked(&c.edit, &entries, copy.tree())
                                        .map(|()| c)
                                })
                                // No slot is left with more things than it holds (#11380).
                                .and_then(|c| {
                                    crate::slot_room::within(&c.edit, &physical, copy.tree())
                                        .map(|()| c)
                                })
                                .map(|c| (basis, update, physical, brought, c))
                        }
                        Ok(None) => Err(Refused {
                            op: None,
                            name: "edit.not-the-creator",
                            detail: "the world's record names no creator".into(),
                        }),
                    };
                    stages.end(measures::EDIT_CHECK);
                    checked
                        .and_then(|(basis, update, physical, brought, c)| {
                            let t = town.on(&copy, ground, false);
                            // #5006: a creator's arrival place Souls born at could walk away from, judged on the town.
                            if let (Some(t), Some((from, set))) = (t.as_deref(), arriving) {
                                arrival_stands(&copy, t, from, set)?;
                            }
                            let known = t.map(|t| Known::of(t));
                            stages.end(measures::EDIT_TOWN);
                            // Planned with the ids the commit will mint, so its guard's ground is the map's (#3743).
                            let planned = sim::edit::plan_classes(
                                c,
                                &copy,
                                ground,
                                known.as_ref(),
                                snapshot.classes.values().copied(),
                                reserved.clone(),
                            );
                            stages.end(measures::EDIT_PLAN);
                            planned.map(|p| (basis, update, physical, brought, p))
                        })
                        .and_then(|(basis, update, physical, brought, mut p)| {
                            let awaited = || walkers.awaited(id);
                            #[cfg(debug_assertions)]
                            test_look(&awaited);
                            if !awaited() {
                                return Err(crate::edit_places::ended());
                            }
                            let kept = p.take_map();
                            // #11642: joined parts may stand into each other, before the clock as on it; #11654: nothing goes
                            // through a build on purpose.
                            if let Some((_, current)) = &catalog {
                                p = p.joined_by(&update.as_ref().unwrap_or(current).structure);
                            }
                            let (mut places, places_part) =
                                crate::edit_places::Projection::prepare(
                                    &copy,
                                    &p,
                                    &entries,
                                    reserved.clone(),
                                )
                                .inspect_err(|r| {
                                    if r.name == sim::edit::safety::OVERLAPS {
                                        spot = p.instead(&sim::structure::Structure::default());
                                    }
                                })?;
                            let tree = buildsafe::souls(&copy, &world.kinds);
                            let souls = buildsafe::judged(tree, &snapshot.bodies);
                            // Nothing is placed onto a Soul: not inside a placed thing's bounds (racks, lane C).
                            buildsafe::bounds_clear(
                                &copy,
                                &p,
                                &physical,
                                &souls,
                                &|body| {
                                    let mut there = snapshot.movers.iter();
                                    there.any(|b| b.moved.id == body && b.free_on_its_feet())
                                },
                                reserved.clone(),
                            )?;
                            stages.end(measures::EDIT_PLACES);
                            let maps = source
                                .map(|source| {
                                    buildsafe::PreparedMaps::prepare_classes(
                                        &copy,
                                        &p,
                                        kept,
                                        reserved.clone(),
                                        &souls,
                                        source,
                                        &snapshot.classes,
                                        &snapshot.movers,
                                    )
                                })
                                .transpose()?;
                            // #7820 A4: final stand admission on this batch's geometry, including new doorways.
                            let live = maps.as_ref().and_then(|m| m.live.as_ref());
                            let mut after = None;
                            if let Some(t) = town.on(&copy, ground, false) {
                                let ground = crate::edit_places::Projection::ground_after;
                                match ground(t, &places_part, live) {
                                    Ok(t) => {
                                        let t = after.insert(t);
                                        places.stands_on(t, entry, Some(seat_reach), &awaited)?;
                                    }
                                    // No place needs it, and what the edit shuts off goes unsaid.
                                    Err(_) if places.no_places() => {}
                                    Err(e) => return Err(e),
                                }
                            }
                            stages.end(measures::EDIT_MAPS);
                            if let Some(live) = maps.as_ref().and_then(|m| m.live.as_ref()) {
                                let classes = live.whole_classes();
                                stages.ground(
                                    live.whole() || !classes.is_empty(),
                                    live.why.or_else(|| classes.iter().find_map(|(_, w)| *w)),
                                    live.squares(),
                                    live.buildings(),
                                );
                            }
                            // #11342: what it shuts off that was open: said, and never refused.
                            let mut said = values_brought(brought);
                            if let Some(after) = &mut after
                                && let Some(t) = town.on(&copy, ground, false)
                            {
                                let hidden = |id| {
                                    replica::operator::acts(actor)
                                        && closed.hidden_from_all(copy.tree(), id)
                                };
                                t.enter_anew(entry);
                                after.enter_anew(entry);
                                let guard = p.guard();
                                let shuts = crate::shuts::of(t, after, &guard, &entries, &mut points);
                                let ways = crate::shuts::ways(&shuts, t);
                                // #11654: where the one thing it puts would leave them open.
                                let clear = match ways.is_empty() {
                                    true => None,
                                    false => p.clear_of(&after.tree, after.ground, &ways),
                                };
                                let shuts = crate::shuts::said(
                                    &shuts,
                                    (&*t, &*after),
                                    &guard,
                                    &hidden,
                                    clear.as_ref(),
                                );
                                t.enter(None);
                                said = crate::undo::said::and(said, shuts);
                                // #11801: a window it puts where the wall stays shut: said, and never refused.
                                let (was, is) = (&t.tree, &after.tree);
                                let nothing = crate::opens_nothing::of(is, after.ground, &places_part, &entries);
                                let nothing = crate::opens_nothing::said(&nothing, (was, is), after.ground, &hidden);
                                said = crate::undo::said::and(said, nothing);
                                if let Some(said) = &mut said {
                                    said.next = clear;
                                }
                            }
                            stages.end(measures::EDIT_SHUTS);
                            Ok((
                                p,
                                souls,
                                snapshot.classes.clone(),
                                reserved,
                                maps,
                                places,
                                (basis, update),
                                said,
                            ))
                        })
                }))
                .unwrap_or_else(|p| Err(check_panicked(&mut town, p.as_ref())))
                .map_err(|r| unseen.as_sent(r));
                measures::EDIT_CHECKS.checked(&stages);
                if events.send(Event::Edited(Box::new((id, checked, spot)))).is_err() {
                    break;
                }
                #[cfg(test)]
                if let Some(creator) = sent_for {
                    tests::sent(creator);
                }
            }
        })
        .map_err(io)?;
    Ok(tx)
}

/// A debug build's long look (#10418): each edit is looked at for `$WORLDD_TEST_LOOK_MS` more, while somebody waits for
/// it. Unset, not at all; a release build has no such code.
#[cfg(debug_assertions)]
fn test_look(awaited: &dyn Fn() -> bool) {
    let ms = std::env::var("WORLDD_TEST_LOOK_MS").ok();
    let ms: u64 = ms.and_then(|ms| ms.parse().ok()).unwrap_or(0);
    for _ in 0..ms / 5 {
        if !awaited() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// No checker for an edit or an undo.
pub(super) fn no_checker() -> Refused {
    Refused {
        op: None,
        name: EDIT_NO_CHECKER,
        detail: "the world's edit checker is not running".into(),
    }
}

/// No checker for what else makes the walkers a new map.
pub(super) fn no_map() -> Refusal {
    Refusal {
        name: "edit.map-unchecked",
        detail: "no checker for the walkers' maps".into(),
    }
}

/// #10418: an edit, or an undo, among so many on foot that its bodies were placed [`PLACED_AGAIN`] times for nothing.
pub(super) fn never_still() -> Refused {
    Refused {
        op: None,
        name: "edit.body-stale",
        detail: format!(
            "somebody came, went or walked on where it changes the ground, each of the {PLACED_AGAIN} times it was \
             looked at; next: ask again once fewer are there"
        ),
    }
}

/// #10418: whether an edit was refused since the walkers' map is another one than it was looked at on: it is looked at
/// again, on the one they have now.
pub(super) fn map_changed(r: &Refused) -> bool {
    matches!(r.name, "edit.stale" | "body-class-unprepared")
}

/// #7820: how many times a form run's held entries are prepared again when their maps went stale.
pub(super) const HELD_TRIES: u8 = 8;

/// #7820: one intent's form entries that move a thing walkers go round, held until the walkers' maps are prepared
/// from them ([`Clock::hold_solids`]): the complete effect group and its stale-map retry count.
pub(super) struct Held {
    pub(super) first: Vec<Effect>,
    pub(super) tries: u8,
    /// When it began to wait for its map (#10418): its run is given that time back.
    pub(super) since: Micros,
}

/// #8271: a check-only edit that carries words (an event's): refused, since a check keeps none in the text store.
pub(super) const CHECK_WORDS: &str = "edit.check-has-words";

/// A job of the edit checker that could not be worked out (#3958 an edit, an undo or a redo, #10427 any other):
/// answered by this name.
pub(crate) const EDIT_FAILED: &str = "edit.failed";

/// An edit sent when the checker's thread is gone (#3958): answered by this name, never left open.
pub(super) const EDIT_NO_CHECKER: &str = "edit.no-checker";

/// What an edit, an undo or a redo whose check panicked is answered: `town` is built whole again for the next one, its
/// classes prepared (#6285).
fn check_panicked(town: &mut buildsafe::TownCopy, p: &(dyn std::any::Any + Send)) -> Refused {
    town.reset();
    Refused {
        op: None,
        name: EDIT_FAILED,
        detail: panic_text(p),
    }
}

/// A panic's message, as far as it has one.
pub(super) fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

/// `effects` numbered from the replica's next sequence, made one part and applied to it: the part, or the refusal.
/// `effects` as one part under `header`, unapplied (0.135 A2: a crew's part, for the walkers' maps).
pub(super) fn part_of(header: &replica::effects::Header, effects: &[Effect]) -> R<Part> {
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (
            2,
            Value::Array(effects.iter().map(Effect::to_value).collect()),
        ),
    ]));
    let bytes = encode(&v).map_err(|e| Refusal {
        name: "encoding",
        detail: e.to_string(),
    })?;
    Part::read(&bytes)
}
