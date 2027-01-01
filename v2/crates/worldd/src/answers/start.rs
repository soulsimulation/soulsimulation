//! The answers' thread and its start.

use super::*;

/// The mappings a start applies, and the one in force, for its first tick to write (E7b).
pub(super) type Publish = (Vec<Mapping>, Mapping);

/// A part's check, seen by a debug build's test ([`Config::test_part_checked`]).
#[cfg(any(test, debug_assertions))]
pub(super) type PartCheckHook = Box<dyn Fn(&crate::assembly::Ready, bool) + Send>;

/// Called before the place classes judged again are answered ([`Config::test_places_judged`]).
#[cfg(any(test, debug_assertions))]
pub(super) type PlacesJudgedHook = Box<dyn Fn() + Send>;

/// Called as a set-down is planned ([`Config::test_set_down_planned`]).
#[cfg(any(test, debug_assertions))]
pub(super) type SetDownPlannedHook = Box<dyn Fn() + Send>;

#[cfg(any(test, debug_assertions))]
pub(super) fn part_maps_prepared(
    checked: &Result<Option<PartMaps>, crate::setdown::PartRefusal>,
) -> bool {
    matches!(checked, Ok(Some(part)) if part.maps.is_some())
}

/// The world's time line at a start (E7b, #3516): the first mapping (world time is real time), then each the log
/// holds; with a rate (`Config::rate`), a new mapping at real time `real0` when the last one's rate differs, on its
/// line, so world time does not jump. Gives the line, the mapping in force, and what the first tick writes: the
/// mappings this start applies, and the one in force, when either is new or the root's fields do not hold it.
/// The last mapping the world logged (E7b), if any.
fn logged_mapping(world: &Replica) -> Option<Mapping> {
    world.tree().time().iter().rev().find_map(|t| match t {
        TimeEffect::Mapping(m) => Some(*m),
        _ => None,
    })
}

fn timeline(
    world: &Replica,
    rate: Option<(i64, i64)>,
    real0: Micros,
    tick_us: Micros,
) -> R<(Timeline, Mapping, Option<Publish>)> {
    let first = Mapping::new(0, 0, 1, 1).map_err(time)?;
    let start = |m| -> R<Timeline> {
        let ticks = TickRate::new(0, 0, 1_000_000 / tick_us).map_err(time)?;
        Timeline::start(m, ticks, Tempo::per_minute(0, 0, 120).map_err(time)?).map_err(time)
    };
    let Some((num, den)) = rate else {
        return Ok((start(first)?, first, None));
    };
    let tree = world.tree();
    let logged: Vec<Mapping> = tree
        .time()
        .iter()
        .filter_map(|t| match t {
            TimeEffect::Mapping(m) => Some(*m),
            _ => None,
        })
        .collect();
    let mut line = start(logged.first().copied().unwrap_or(first))?;
    for m in logged.iter().skip(1) {
        line.apply(TimeEffect::Mapping(*m), m.world_us)
            .map_err(time)?;
    }
    let mut last = logged.last().copied().unwrap_or(first);
    let mut applied = if logged.is_empty() {
        vec![first]
    } else {
        Vec::new()
    };
    if last.rate() != Mapping::new(0, 0, num, den).map_err(time)?.rate() {
        let m = Mapping::new(last.world_at(real0).map_err(time)?, real0, num, den).map_err(time)?;
        line.apply(TimeEffect::Mapping(m), m.world_us)
            .map_err(time)?;
        applied.push(m);
        last = m;
    }
    let held = tree
        .node(tree.root())
        .and_then(|n| Mapping::from_fields(n.fields()));
    let publish = (!applied.is_empty() || held != Some(last)).then_some((applied, last));
    Ok((line, last, publish))
}

/// #7309: the thread that writes the served activities (`activities.json` at `path`) from the start's `entries`, the
/// creator's definitions and the activity kinds the clock sends; when several wait, only the newest is written.
/// Reading the move library and the entries takes about a tenth of a second, which never runs on the clock thread.
fn served_writer(
    (path, entries): (PathBuf, Entries),
) -> std::sync::mpsc::Sender<(Entries, Vec<replica::activity::ActivityKind>)> {
    let (tx, rx) = std::sync::mpsc::channel::<(Entries, Vec<replica::activity::ActivityKind>)>();
    let spawned = thread::Builder::new()
        .name("served-activities".into())
        .spawn(move || {
            while let Ok(mut next) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    next = newer;
                }
                let (definitions, kinds) = next;
                let all = [entries.as_slice(), definitions.as_slice()].concat();
                let moves = crate::moves::library().unwrap_or_default();
                let served = crate::activity_kinds::served_activities(&all, &kinds, &moves);
                let tmp = path.with_extension("json.tmp");
                if let Err(e) = std::fs::write(&tmp, served.to_json())
                    .and_then(|()| std::fs::rename(&tmp, &path))
                {
                    eprintln!("worldd: the activities were not served again: {e}");
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("worldd: the activities' writer did not start: {e}");
    }
    tx
}

/// Opens the log in `storage`, replays it onto `world` (the world as built, before any record), and starts the
/// clock, answers and checker threads. The bodies are made where the log last had them, standing or seated, and the
/// ticker resumes after the last tick logged.
///
/// With [`Config::checkpoints`], a restart starts from the newest checkpoint that verifies (K5): its tree and its
/// carry ([`Carry`]: kept answers, the next intent id, the bodies, the tick), with the log opened at the checkpoint's
/// durable place (K4b) and only the records after it replayed ([`World::restart`] says how many).
pub fn start<S: Storage + 'static>(
    mut world: Replica,
    mut rules: Rules,
    storage: S,
    mut cfg: Config,
) -> R<World> {
    let restored = match (&cfg.checkpoints, cfg.restoring.take()) {
        (Some(_), Some(read)) => read,
        (Some((dir, _)), None) if dir.exists() => restore(dir)?,
        _ => None,
    };
    for (name, why) in restored.iter().flat_map(|r| &r.rejected) {
        eprintln!("worldd: checkpoint {name} passed over: {why}");
    }
    let (log, found) = Log::open_at(
        storage,
        cfg.epoch,
        restored.as_ref().and_then(|r| r.root.log),
    )?;
    let mut sequences = Sequences::default();
    let mut receipts = Receipts::default();
    let mut next_intent = 1;
    let mut pending_setdowns = BTreeMap::new();
    // #8311: the acts taken and not answered as the log stands, by key and sequence ([`Reopened`]).
    let mut reopened: BTreeMap<(Vec<u8>, u64), Reopened> = BTreeMap::new();
    let mut answered_ids = BTreeSet::new();
    let mut placed = Placed::new();
    let mut held = HeldFrom::new();
    let mut last = None;
    let mut restart = Restart::default();
    let mut blobs = Blobs::default();
    let mut turns = LiftHistory::default();
    let mut order_records = Vec::new();
    // Who was asked to step out of whose room and has not yet.
    let (mut asks, mut asks_at) = (sim::unstick::Asks::new(), None);
    // B16: the wind-down's records and the Souls' acts replayed, to rebuild it.
    let mut wind_records: Vec<Effect> = Vec::new();
    // And what was done in the joint activities.
    let mut taking_part = crate::taking_part::TakingPart::default();
    // S6: when the wind-down began counting the bodies no record names, if a checkpoint carries it, and when each body
    // born in the log after the checkpoint was born (counted from then, not from the first start).
    let mut carried_since: Option<i64> = None;
    // #5378: whose clients were away as the checkpoint carried it, and the log's presence words after it.
    let mut carried_away: Option<Value> = None;
    let mut presence_log: Vec<(u64, Input)> = Vec::new();
    let mut births: BTreeMap<Id, Micros> = BTreeMap::new();
    // A compacted log (#3837) holds no records before its cut: only a checkpoint at or after it can start the world.
    let held_from = found.first;
    if held_from > restored.as_ref().map_or(0, |r| r.root.record) {
        return Err(Refusal {
            name: "log-compacted-past-checkpoint",
            detail: format!(
                "the log is kept from record {held_from}, and no checkpoint that verifies starts there or later"
            ),
        });
    }
    let records: &[Vec<u8>] = match restored {
        Some(r) => {
            let logged = found.first + found.records.len() as u64;
            if logged < r.root.record {
                // Not by K18c's rule (a checkpoint waits for the log's sync), but a log cut short by hand would.
                eprintln!(
                    "worldd: checkpoint at record {} is past the log's end ({logged}): its tree is kept",
                    r.root.record
                );
            }
            // #5983: the carried kinds stand beside the tree, not in the checkpoint: kept from the world it replaces.
            let carried = world.tree().carried_kinds().clone();
            world = Replica::restored(world.header().clone(), r.tree, r.root.version.sequence);
            world.tree_for_seal().set_carried_kinds(carried);
            if let Some(c) = Carry::read(&r.root.seed)? {
                for (actor, last_seq, kept) in c.sequences {
                    sequences.restore(&actor, last_seq, kept);
                }
                next_intent = c.next_intent.max(1);
                for e in c.pending_unread {
                    set_aside(&mut restart, Err(e));
                }
                for r in c.opened {
                    reopened.insert((r.key.clone(), r.sequence), r);
                }
                turns = c.turns;
                for context in c.pending_setdowns {
                    let added = add_setdown_answer(
                        &mut pending_setdowns,
                        context,
                        cfg.lineage,
                        next_intent,
                    );
                    set_aside(&mut restart, added);
                }
                placed = c.placed;
                held = c.held;
                if !c.orders.is_empty() {
                    let v = Value::Map(BTreeMap::from([
                        (1, Value::Bytes(world.header().hash().to_bytes())),
                        (2, Value::Array(c.orders)),
                    ]));
                    let bytes = encode(&v).map_err(|e| Refusal {
                        name: "encoding",
                        detail: e.to_string(),
                    })?;
                    order_records = Part::read(&bytes)?.effects;
                }
                last = (c.tick >= 0).then_some(c.tick);
                // S6: the wind-down as it was, before the records after the checkpoint.
                if !c.wind.is_empty() {
                    wind_records = carried_effects(world.header(), c.wind)?;
                    (asks, asks_at) = (crate::unstick::asks_carried(&wind_records), last);
                }
                carried_since = c.wind_since;
                carried_away = c.away;
            }
            restart.checkpoint = Some(r.root.record);
            blobs = r.blobs;
            found.after(r.root.record)
        }
        None => &found.records,
    };
    restart.read = records.len() as u64;
    let first = found.first + (found.records.len() - records.len()) as u64;
    for (n, record) in (first..).zip(records) {
        // The recorder's input records are what the world was handed, not what it did (K12): passed by, but for the
        // presence words (#5378), which rebuild whose clients are away below.
        if recorder::is_input(record) {
            if let Ok((tick, inputs)) = recorder::read(record) {
                // #5911: an intent the world was handed reserved its id, answered or not: a restart never mints it again.
                for input in &inputs {
                    if let Input::Intent { id, .. } = input
                        && id.scope() == cfg.lineage
                    {
                        next_intent = next_intent.max(id.counter() + 1);
                    }
                }
                presence_log.extend(
                    inputs
                        .into_iter()
                        .filter(|i| matches!(i, Input::Presence { .. }))
                        .map(|i| (tick, i)),
                );
            }
            continue;
        }
        // A record its reader refuses stops the restart, named with its place; the log is kept as written (#3765).
        let part = Part::read(record).map_err(|r| Refusal {
            name: "log-record-unreadable",
            detail: format!(
                "record {n} of the log: {r}; the log is kept as written, nothing is dropped or repaired"
            ),
        })?;
        if !part.effects.is_empty() {
            turns.replay(world.tree(), &part);
            world.apply(&part)?;
            let silent_from = taking_part.reads(world.tree(), &part).into_iter();
            wind_records.extend(silent_from.map(|(b, at)| skills::wind_down::part_taken(b, at)));
        }
        restart.applied += 1;
        if let Some(value) = part.rest.get(&PENDING_SETDOWNS) {
            for context in read_each_setdown(&mut restart, value) {
                let added =
                    add_setdown_answer(&mut pending_setdowns, context, cfg.lineage, next_intent);
                set_aside(&mut restart, added);
            }
        }
        if let Some(value) = part.rest.get(&OPENED) {
            for r in read_each_opened(&mut restart, value) {
                reopened.insert((r.key.clone(), r.sequence), r);
            }
        }
        receipts.index(&part.effects);
        remember_orders(&mut order_records, &part.effects);
        wind_records.extend(
            part.effects
                .iter()
                .filter(|e| {
                    matches!(e.envelope.actor, Actor::Soul(_))
                        || skills::wind_down::read(e).is_some()
                })
                .cloned(),
        );
        for e in &part.effects {
            if let Body::Changes(cs) = &e.body {
                for c in cs {
                    if let Change::Create { node, kind, .. } = &c.change
                        && replica::world_model::plain(kind.as_str()) == "souls:body"
                    {
                        births.insert(*node, e.envelope.at);
                    }
                }
            }
        }
        read_back(&part, &mut placed, &mut held, &mut last);
        if let Some(change) = part.rest.get(&ASKS) {
            crate::unstick::asks_read(&mut asks, change);
            asks_at = last;
        }
        // Nodes an edit placed took their ids on the intents' counter (G1b): never give one out again.
        for e in &part.effects {
            if let Body::Changes(cs) = &e.body {
                for c in cs {
                    if let Change::Create { node, .. } | Change::Link { link: node, .. } = c.change
                        && node.scope() == cfg.lineage
                    {
                        next_intent = next_intent.max(node.counter() + 1);
                    }
                }
            }
        }
        // An order the world made (0.135 G2: a follow's) took its intent id on the same counter, and its records
        // carry it in field 1 only: never give one out again.
        for ev in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            let n = ev.name.as_str();
            if (n == sim::host::restart::ORDER || n == sim::host::restart::ORDER_ENDED)
                && let Some(id) = ev
                    .fields
                    .get(&1)
                    .and_then(|v| replica::effects::read_id(v).ok())
                && id.scope() == cfg.lineage
            {
                next_intent = next_intent.max(id.counter() + 1);
            }
        }
        let Some(Value::Array(rows)) = part.rest.get(&ANSWERED) else {
            continue;
        };
        for row in rows {
            let Value::Map(m) = row else { continue };
            let retired = retire_setdown_answer(&mut pending_setdowns, m);
            set_aside(&mut restart, retired);
            if let (Some(Value::Bytes(key)), Some(Value::Uint(seq))) = (m.get(&1), m.get(&2)) {
                reopened.remove(&(key.clone(), *seq));
            }
            if let Some(id) = m.get(&3).and_then(|v| replica::effects::read_id(v).ok()) {
                answered_ids.insert(id);
            }
            if let (Some(Value::Bytes(key)), Some(Value::Uint(seq)), Some(Value::Bytes(frame))) =
                (m.get(&1), m.get(&2), m.get(&4))
            {
                sequences.answered(key, *seq, frame.clone());
            }
            if let Some(id) = m.get(&3).and_then(|v| replica::effects::read_id(v).ok()) {
                if id.scope() == cfg.lineage {
                    next_intent = next_intent.max(id.counter() + 1);
                }
                receipts.ended(id);
            }
        }
    }
    let ticks = i64::try_from(cfg.tick.as_micros()).unwrap_or(50_000).max(1);
    if last
        .zip(asks_at)
        .is_none_or(|(end, at)| (end - at).saturating_mul(ticks) > ASKS_OLD)
    {
        asks.clear();
    }
    // souls#7956: timers a checkpoint carried on nodes since gone (a restart once left their index empty, so a later
    // remove left them behind) are cleared once, named, as the world starts; the audit then finds none.
    let orphans = world.clear_orphan_timers();
    for (timer, node) in &orphans {
        eprintln!(
            "worldd: timer-orphan-cleared: timer {} on {}, a node not in the zone, cleared as the world starts",
            replica::world_model::show(*timer),
            replica::world_model::show(*node)
        );
    }
    // One already answered keeps its saved answer: it is set aside, never answered twice.
    pending_setdowns.retain(|_, p| {
        let kept = matches!(sequences.seen(&p.key, p.sequence), Seen::Kept(_));
        if kept {
            set_aside(
                &mut restart,
                Err(setdown_answer_error(
                    "a pending identity already has a saved terminal answer",
                )),
            );
        }
        !kept
    });
    // A leave kept waiting for its safe moment (the fifth order) keeps its request open across the restart: its answer
    // is the one its acceptance wrote (`engine::steps::F_PARKED_LEAVES`), checked against its leave. One already
    // answered, or a second claim on the same identity, is set aside by name.
    let mut resumed_open = BTreeMap::new();
    let mut resumed_in_flight = BTreeMap::new();
    let mut resumed_deadlines = Deadlines::default();
    let mut stale_leaves = Vec::new();
    for pending in engine::steps::pending_member_leave_answers(world.tree()) {
        let request = pending.request;
        let sequence = request.sequence;
        // Answered already (its answer kept, or replayed since the checkpoint): its row is cleared at the first tick.
        if matches!(sequences.seen(&pending.key, sequence), Seen::Kept(_))
            || answered_ids.contains(&pending.intent)
        {
            eprintln!(
                "worldd: member.leave-answer-context: a kept leave's request is already answered"
            );
            stale_leaves.push(pending.intent);
            continue;
        }
        if resumed_open.contains_key(&pending.intent)
            || resumed_in_flight.contains_key(&(pending.key.clone(), sequence))
        {
            eprintln!(
                "worldd: member.leave-answer-context: a kept leave's request is claimed twice"
            );
            continue;
        }
        let mut intent = request.to_value();
        keep_arg_names(&mut intent);
        resumed_deadlines.open(pending.body, pending.intent, request.expiry);
        resumed_in_flight.insert((pending.key.clone(), sequence), pending.intent);
        resumed_open.insert(
            pending.intent,
            Open {
                private_leave: None,
                actor: request.actor,
                key: pending.key,
                sequence,
                body: pending.body,
                expiry: request.expiry,
                intent,
                waiters: Vec::new(),
                stamps: Stamps::default(),
                check: false,
                untold: None,
                unheard: false,
            },
        );
    }
    // #8311: one answered already, or whose request a kept leave or a set-down holds open, is not taken again.
    reopened.retain(|(key, sequence), r| {
        !matches!(sequences.seen(key, *sequence), Seen::Kept(_) | Seen::Stale)
            && !resumed_in_flight.contains_key(&(key.clone(), *sequence))
            && !pending_setdowns.contains_key(&r.id)
            && r.id.scope() == cfg.lineage
    });
    // Active starts are carried by the checkpoint; later starts/ends have just replayed above.
    let order_parts = if order_records.is_empty() {
        Vec::new()
    } else {
        let value = Value::Map(BTreeMap::from([
            (1, Value::Bytes(world.header().hash().to_bytes())),
            (
                2,
                Value::Array(order_records.iter().map(Effect::to_value).collect()),
            ),
        ]));
        vec![Part::read(&encode(&value).map_err(|e| Refusal {
            name: "encoding",
            detail: e.to_string(),
        })?)?]
    };
    let zone = world.header().zone;
    let records = found.first + found.records.len() as u64;
    // Restored trees retain sealed hashes: their unchanged records will not be emitted by the next seal.
    // Keep the validated blobs for sync before the checkpoint writer takes ownership of them.
    let mut kept = Records::default();
    kept.extend(blobs.records());
    let mut checkpoints = match &cfg.checkpoints {
        Some((dir, every)) => Some(Checkpoints::open_keeping(
            dir,
            *every,
            blobs,
            cfg.first_checkpoint.clone(),
        )?),
        None => None,
    };
    let mut cfg = cfg;
    let tick_us = i64::try_from(cfg.tick.as_micros()).unwrap_or(50_000).max(1);
    if 1_000_000 % tick_us != 0 {
        return Err(Refusal {
            name: "tick-rate",
            detail: format!("a tick of {tick_us} µs is not a whole number of ticks a second"),
        });
    }
    let shared = Arc::new(Mutex::new(0));
    // The machine's clock as the world reads it: the threads beside the clock thread read it as [`World::real`].
    let mut real = Real::start();
    let mut pace: Box<dyn Pace + Send> = match (cfg.lockstep, cfg.clock.take()) {
        (true, _) => Box::new(Stepped(Arc::clone(&shared))),
        (false, Some(c)) => c,
        (false, None) => Box::new(real),
    };
    let mut real0 = pace.now();
    // O10 (#2806): a restart whose machine clock went back while it was down (a step) finds its last logged tick in
    // the clock's future, and once waited, ticking nothing, until the clock came round to it: a frozen world. It is
    // `clock.stepped`: its clock is carried ahead of the machine's by the step, so world time goes on from the last
    // tick logged, never back and never waiting, and the step is said by name and in `health.json`. The step is
    // measured on the logged time line, before a new rate's mapping is made at the start's real time.
    if let (Some(n), false) = (last, cfg.lockstep) {
        let logged_rate = cfg.rate.and_then(|_| {
            let rate = logged_mapping(&world)?.rate();
            Some((i64::from(rate.num()), i64::from(rate.den())))
        });
        let (line, mapping, _) = timeline(&world, logged_rate.or(cfg.rate), real0, tick_us)?;
        let logged = line.tick_start(n).map_err(time)?;
        let on = Line::new(mapping.real_us, mapping.world_us, mapping.rate());
        let behind = on.x_of(logged).map_err(time)? - real0;
        if behind > 0 {
            let ahead = behind;
            pace = Box::new(Ahead { pace, by: ahead });
            real = real.ahead(ahead);
            real0 = pace.now();
            measures::CLOCK_AHEAD_MS.store(ahead / 1000, std::sync::atomic::Ordering::Relaxed);
            eprintln!(
                "worldd: clock.stepped: the machine's clock is {} ms behind the last logged tick; world time goes on \
                 from it, {} ms ahead of the machine's clock",
                ahead / 1000,
                ahead / 1000
            );
        }
    }
    // #9986: after a restore, new words never take a number that was used before. They are numbered from this start's
    // real time in µs, which is past every number given so far (it is never behind the last logged tick, above, and
    // nobody is told a million things a second), or from past the highest in the words' own files if that is higher.
    // Read here once, before the first tick: a reference is then logged with its intent, so a replay of the log gives
    // the same one and reads no clock.
    if let Some(text) = &cfg.text {
        text.number_from(u64::try_from(real0).unwrap_or(0));
    }
    // World time starts as real time, µs from the Unix epoch (rate one); tick n starts at n ticks from it. The logged
    // mappings follow, and the configured rate's (E7b).
    let (line, mapping, publish) = timeline(&world, cfg.rate, real0, tick_us)?;
    // #5378: whose clients are away and since when, rebuilt as the checkpoint carried it and each presence word logged
    // after it, at its tick. The time it was down and loaded is taken off at the first tick (#10926, `Away::begins`).
    let mut away_state = crate::away::Away::after(cfg.gone_after);
    if let Some(a) = &carried_away
        && away_state.carried(a).is_none()
    {
        eprintln!("worldd: the checkpoint's away state does not read; nobody's presence is known");
    }
    for (tick, i) in &presence_log {
        let at = line
            .tick_start(i64::try_from(*tick).unwrap_or(i64::MAX))
            .map_err(time)?;
        away_state.apply(i, at);
    }
    if cfg.rate.is_some() {
        eprintln!(
            "worldd: clock world {} real {} rate {}/{}",
            mapping.world_us,
            mapping.real_us,
            mapping.rate().num(),
            mapping.rate().den()
        );
    }
    // A first start begins at the tick due now, not at the epoch's. The start's checkpoint carries the tick logged.
    let logged_last = last;
    let last = match (last, cfg.lockstep) {
        (Some(n), _) => Some(n),
        (None, true) => None,
        (None, false) => Some(
            line.tick_of(line.world_at(real0).map_err(time)?)
                .map_err(time)?
                - 1,
        ),
    };
    // Body time is the next world tick start, not the real-time deadline returned by Ticker::due.
    let body_start = line.tick_start(last.map_or(0, |n| n + 1)).map_err(time)?;
    // S6: when the wind-down counts a body no record names from: the first start's, carried by each start's checkpoint
    // (K20 below; a running checkpoint carries every body's own state instead).
    let wind_since = carried_since.unwrap_or(body_start);
    // K20 (#3395): a tree holding changes no checkpoint has (a first start from the log, or the log after the newest
    // checkpoint) is sealed and checkpointed here, before the clock and its watchdog start: hashing the whole tree is
    // never a tick's work, and from here each tick's state hash and each checkpoint hash only what changed.
    if let Some(c) = checkpoints.as_mut()
        && !world.tree().sealed()
    {
        let at = log.durable_mark().at();
        if at.record >= records {
            let mut carry = Carry::of(
                &sequences,
                next_intent,
                placed.clone(),
                logged_last.unwrap_or(-1),
                &order_records,
                &births
                    .iter()
                    .map(|(&b, &at)| skills::wind_down::WindDown::born(b, wind_since.max(at)))
                    .chain(wind_carry(&wind_records))
                    .chain(crate::unstick::asks_kept(&asks, 0))
                    .collect::<Vec<_>>(),
            );
            carry.wind_since = Some(wind_since);
            carry.away = Some(away_state.to_value());
            carry.turns = turns.clone();
            carry.pending_setdowns = pending_setdowns.values().cloned().collect();
            carry.opened = reopened.values().cloned().collect();
            carry.held = held.clone();
            let version = Version {
                lineage: cfg.lineage,
                zone,
                epoch: cfg.epoch,
                sequence: world.version(),
            };
            let minter = Minter::at(cfg.lineage, next_intent);
            let sealed = world.seal()?;
            kept.keep(&sealed);
            c.take_sealed(
                sealed,
                version,
                records,
                Some((at, &minter)),
                &carry.to_bytes(),
            )?;
        }
    }
    let make = cfg.bodies.take();
    let make_built = cfg.built_bodies.take();
    let recorded_builds = placed
        .keys()
        .filter_map(|&body| world.tree().handle(body).map(|_| body))
        .map(|body| {
            let node = world
                .tree()
                .node(world.tree().handle(body).expect("existing body"));
            // The preset its hash names, else its look's height (#7427), else the default body.
            let build = skills::wear::built(
                cfg.wear.as_ref().map(|w| &w.catalogue),
                node.as_ref().map_or(&BTreeMap::new(), |n| n.fields()),
            )
            .map_err(|name| Refusal {
                name,
                detail: "recorded body catalogue".into(),
            })?;
            Ok((body, build))
        })
        .collect::<R<BTreeMap<_, _>>>()?;
    // A world whose bodies are not class-aware takes recorded heights (a look's, #7427), never another class or hover.
    let default = skills::wear::DEFAULT;
    if make_built.is_none()
        && recorded_builds
            .values()
            .any(|build| (build.size, build.hover_mm) != (default.size, default.hover_mm))
    {
        return Err(Refusal {
            name: "body-class-unprepared",
            detail: "recorded builds require the class-aware bodies caller".into(),
        });
    }
    let tick = cfg.tick;
    let planner_wait = cfg.planner_wait;
    let (build, note) = (std::mem::take(&mut cfg.build), cfg.note.take());
    let (left_at, work) = (cfg.left_held.take(), cfg.work.clone());
    let late_at: BTreeMap<i64, Micros> = std::mem::take(&mut cfg.late)
        .into_iter()
        .map(|(tick, due)| {
            (
                i64::try_from(tick).unwrap_or(i64::MAX),
                i64::try_from(due).unwrap_or(i64::MAX),
            )
        })
        .collect();
    let planned_at: BTreeMap<Micros, u64> = std::mem::take(&mut cfg.planned)
        .into_iter()
        .map(|(at, n)| (i64::try_from(at).unwrap_or(i64::MAX), n))
        .collect();
    let beats = line.clone();
    let part_beats = line.clone();
    let mut ticker = Ticker::new(line, mapping, last, real0).map_err(time)?;
    let beat = Arc::new(Heartbeat::loading(real0));
    let tier = match cfg.views {
        true => Some(Arc::new(Tier::start(
            world.header().clone(),
            world.tree().to_state(),
            Redactions::new([]),
            log.durable_mark(),
        )?)),
        false => None,
    };
    let loose = Ends::start(
        world.tree(),
        crate::loose::lives(&rules.kinds),
        zone,
        world.version(),
    )?;
    let publisher = Arc::new(Publisher::new(&world));
    let timed = Arc::new(sim::timed::defaults_of(&rules.kinds));
    let (header, engine_header) = (world.header().clone(), world.header().clone());
    // The world holds its kind library once (M13, #5512): a form's `create` pinned here as the header pins it, as the
    // forms make things (#3703; no other reader of the entries reads it), and every holder keeps the one parsed copy.
    rules.kinds = Arc::new(acts::pin_made(
        Arc::unwrap_or_clone(rules.kinds),
        &header.kinds,
    ));
    let (kinds, library) = (Arc::clone(&rules.kinds), acts::library()?);
    let mut role_parts = crate::parts::Parts::read(&rules.kinds);
    // #7911: the timed places and role exits of the world's entries, and of the roles a creator defined.
    let mut entry_ends = crate::entry_ends::Ends::read(&rules.kinds);
    entry_ends.extend(&replica::rules::json::Value::Obj(
        crate::activity_kinds::definitions(world.tree()),
    ));
    // #7320: the activity kinds the world's definitions make at the start, every revision's: one an undo takes away
    // is withdrawn.
    let defined_kinds: BTreeSet<Name> =
        crate::activity_kinds::of_definitions(&crate::activity_kinds::revisions(world.tree()))
            .into_iter()
            .map(|a| a.name)
            .collect();
    // #7309: and the parts of the roles a creator defined, as a start's entries' (the clock adds later ones).
    role_parts.extend(crate::parts::Parts::read(
        &replica::rules::json::Value::Obj(crate::activity_kinds::definitions(world.tree())),
    ));
    let boot = Arc::clone(&rules.kinds);
    let catalog = engine::Physical::current(&boot, world.tree());
    if let Some((r, _)) = cfg.engine.as_mut() {
        catalog.install(world.tree(), r)?;
    }
    let (engine_entries, structure) = (catalog.entries, catalog.structure);
    // The ids the forms and the engine mint (links, transfers, things made): a scope of their own for each start,
    // from the zone and the version the world starts at, so ids minted before a restart are never minted again.
    let scope = |purpose: &str| {
        let h = replica::ids::sha256(
            format!(
                "souls/worldd/{purpose}/{}/{}",
                replica::world_model::show(world.header().zone),
                world.version()
            )
            .as_bytes(),
        );
        let mut s = [0u8; 16];
        s.copy_from_slice(&h[..16]);
        Scope(s)
    };
    let (forms_scope, engine_scope) = (scope("forms"), scope("engine"));
    // The nodes of the kinds this start defines (#4954, [`Clock::put_kinds`]).
    let kinds_scope = scope("kinds");
    let life = cfg.join.take().map(|j| {
        let entry = j.entry.0;
        Lives {
            life: Life::new(scope("life"), j.per_tick),
            ring: birth_ring(entry, j.entry),
            entry,
            at: j.entry,
            family: j.family,
            kind: j.kind,
            mint: Minter::new(scope("leave")),
            unborn: Vec::new(),
        }
    });
    // A birth in a body this world does not have is no birth: said at the start, not when its Soul comes.
    if let Some(w) = &cfg.wear
        && w.born.values().any(|hash| w.catalogue.get(hash).is_none())
    {
        return Err(Refusal {
            name: "body-unknown",
            detail: "unknown recorded birth body".into(),
        });
    }
    let engine_parts = cfg.engine.take();
    // The initial Town was cut from this same pure geometry projection. Resolve and validate its canonical
    // facts before starting the clock; it records them before admitting any restored body or first intent.
    let startup_solids = match &engine_parts {
        Some((engine_rules, engine_kinds)) => {
            let engine = Engine::new(
                engine_header.clone(),
                engine_rules.clone(),
                engine_kinds.clone(),
                engine_scope,
            )
            .with_loads(&engine_entries)
            .with_laid(&cfg.laid);
            let catalogue = cfg.wear.as_ref().map(|w| &w.catalogue);
            let at = (world.tree(), &engine_header, body_start);
            let mut effects = crate::decks::at_start(&engine, at, catalogue, &cfg.judged)?;
            for (k, effect) in effects.iter_mut().enumerate() {
                effect.envelope.sequence = world.version() + k as u64;
            }
            if !effects.is_empty() {
                world
                    .tree()
                    .frozen()
                    .apply(world.header(), &part_of(world.header(), &effects)?)?;
            }
            effects
        }
        None => Vec::new(),
    };
    // #7136: the loads, grips and raises the entries state, read once. One that does not read never stops the world:
    // it is said here by name, and its kind's carries are refused by that name.
    let stated = engine_parts
        .as_ref()
        .map(|_| crate::engine::Stated::for_tree(&engine_entries, world.tree()));
    for why in stated.iter().flat_map(|s| s.unread().values()) {
        eprintln!("worldd: {}: {}", why.name, why.detail);
    }
    let (events, rx) = channel();
    // The edit checker's thread checks edits (with a creator), wear, and set-downs (with the engine's rules, #3604).
    let editing = cfg.edits.is_some();
    let set_downs = engine_parts
        .as_ref()
        .map(|(r, _)| (r.clone(), Minter::new(scope("setdown"))));
    let walkers = (editing || cfg.wear.is_some() || set_downs.is_some())
        .then(|| Arc::new(buildsafe::Moving::default()));
    let creator = cfg.creator.take();
    let edits_of = EditsOf {
        named: cfg.edits.as_ref().map(|w| w.creator),
        record: creator.clone(),
    };
    // #7688: the served place classes go to the edit checker, which judges them again after each edit.
    let place_classes = cfg.place_classes.take().filter(|_| walkers.is_some());
    let judges_places = place_classes.is_some();
    let building_ids = buildsafe::ids_most(&rules.kinds);
    // #8919: the closed kinds, read here from the world's entries and nowhere else: what one holds stays out of other
    // Souls' sync answers (#3915), a walk never goes to it (#8513), and the creator is told of it as such (#8862).
    let closed = Arc::new(crate::closed::Closed::of(rules.kinds.obj().unwrap_or(&[])));
    let tries = (cfg.tries.take())
        .map(|base| {
            let read = (Arc::clone(&rules.kinds), Arc::clone(&closed));
            crate::tryout::start(base, Arc::clone(&publisher), read, events.clone())
        })
        .transpose()
        .map_err(io)?;
    let edits = walkers
        .clone()
        .map(|m| {
            edit_checker(
                cfg.edits.take(),
                set_downs,
                creator,
                Arc::clone(&publisher),
                Arc::clone(&m),
                events.clone(),
                (Arc::clone(&rules.kinds), Arc::clone(&closed)),
                // Lockstep waits for the bodies with no deadline (S10c); a free-running clock at most FRESH_WAIT.
                (!cfg.lockstep).then_some(FRESH_WAIT),
                // A world with births judges a creator's arrival place, from the town's entry (#5006).
                (life.is_some(), cfg.main_entry),
                place_classes,
                cfg.kept_ways.take(),
                #[cfg(any(test, debug_assertions))]
                cfg.part_checked.take(),
                #[cfg(any(test, debug_assertions))]
                cfg.places_judged.take(),
                #[cfg(any(test, debug_assertions))]
                cfg.set_down_planned.take(),
                check_jobs::Jobs {
                    #[cfg(any(test, debug_assertions))]
                    begins: cfg.check_begins.take(),
                },
            )
            .map(|tx| EditQueue {
                tx,
                parts: building_ids,
                walkers: m,
                offered: std::cell::Cell::new(0),
                // Only a world with bodies builds snapshots: in one without, a job never waits (`offered` stays 0).
                running: (cfg.lockstep && (make.is_some() || make_built.is_some()))
                    .then(|| std::cell::Cell::new(0)),
                held: cfg.lockstep.then(Default::default),
                gone: std::cell::Cell::new(false),
                waiting: std::cell::Cell::new(0),
                turns: Default::default(),
            })
        })
        .transpose()?;
    // The engine's lifts have their ways searched here, off the clock (0.135 R2).
    let ways = match engine_parts {
        Some(_) => Some(way_searcher(events.clone()).map_err(io)?),
        None => None,
    };
    #[cfg(not(test))]
    let hold = Duration::ZERO;
    #[cfg(test)]
    let hold = cfg.hold_check;
    let (acts, checked) =
        checkers::start_held(cfg.checkers, Arc::clone(&publisher), Arc::new(rules), hold);
    let fwd = events.clone();
    thread::Builder::new()
        .name("checked".into())
        .spawn(move || {
            for (a, c) in checked {
                if fwd.send(Event::Checked(Box::new((a, c)))).is_err() {
                    break;
                }
            }
        })
        .map_err(io)?;
    let (audit_out, audit_in) = sync_channel(cfg.audit_lines);
    AUDIT.limit(cfg.audit_lines);
    thread::Builder::new()
        .name("audit".into())
        .spawn(move || print_audit(audit_in))
        .map_err(io)?;
    let measures = cfg.measures.then(|| Arc::new(Measures::default()));
    if let (Some(m), Some(c)) = (&measures, &checkpoints) {
        let _ = m.checkpoints.set(c.progress());
    }
    if let (Some(m), Some(path)) = (&measures, cfg.health.take()) {
        measures::write_health(Arc::clone(m), path, measures::EVERY);
    }
    let text = match cfg.text.take() {
        Some(t) => t,
        None => Arc::new(crate::words::in_memory(cfg.lineage)?),
    };
    let wardrobe = worn::Wardrobe::open(&text, cfg.lineage);
    let follow = cfg.follow.take().map(|f| f(log.durable_mark()));
    let durable = log.durable_mark();
    let world_durable = log.durable_mark();
    let synced = cfg.synced.take();
    // #6893: the end of the clock's newest tick, raised after its records are sent to the answers thread.
    let ticked = Arc::new(std::sync::atomic::AtomicI64::new(Micros::MIN));
    let progress = cfg.synced_to.take().map(|to| (Arc::clone(&ticked), to));
    let served = cfg.served.take();
    // Seal any remaining changes before the clock runs. The sync thread (C16) starts from the sealed world and
    // one complete cache: restored records, the pre-clock checkpoint's records, and this seal's incremental records.
    let first = world.seal()?;
    kept.keep(&first);
    let syncs = syncs::start(
        world.frozen(),
        kept,
        (cfg.lineage, zone, cfg.epoch),
        Arc::clone(&cfg.public_names),
        Arc::clone(&cfg.library_words),
        Arc::clone(&text),
        crate::closed::Closed::clone(&closed),
        cfg.seal_clock.take(),
    )
    .map_err(io)?;
    let edited_before = edited(&sequences, &BTreeMap::new());
    let (kept_edits, filed) = match cfg.kept_edits.take() {
        Some(path) => {
            let fits = |f: &sim::edit::undo::Filed| {
                // Ahead of the world, or behind an edit that it took since: the history of another course of it.
                f.version <= world.version() && edited(&sequences, &f.taken).is_empty()
            };
            let (keeper, filed) = crate::kept_edits::open(path, zone, fits).map_err(io)?;
            (Some(keeper), filed)
        }
        None => (None, None),
    };
    let fresh = if cfg.checkpoints.is_some() {
        first.nodes
    } else {
        Vec::new()
    };
    let (answers, ticks) = channel();
    let answer_tier = tier.clone();
    let answer_measures = measures.clone();
    let answer_syncs = syncs.clone();
    let answer_text = Arc::clone(&text);
    let halted = cfg.halted.take();
    let batch_bytes = cfg.batch_bytes;
    let answer_lockstep = cfg.lockstep;
    let answering = thread::Builder::new()
        .name("answers".into())
        .spawn(move || {
            answer_loop(
                log,
                ticks,
                batch_bytes,
                answer_tier,
                answer_measures,
                synced,
                progress,
                served,
                follow,
                answer_syncs,
                answer_text,
                halted,
                answer_lockstep,
            )
        })
        .map_err(io)?;
    let mut sky = Heavens::of(&world, cfg.sky.take(), !cfg.sky_stand_in);
    // The rules of its own its root names stand until this start's first tick, for the weather of the time in between and the
    // walks taken up again.
    let cal = sky.as_ref().map(|h| &h.daylight.cfg.cal);
    let own = crate::addons::open(cfg.addons.take(), world.tree(), cal);
    if let Some(h) = &mut sky {
        h.daylight.set_rule(own.weather);
    }
    let define = Some((std::mem::take(&mut cfg.define), Minter::new(kinds_scope)));
    let served_activities = cfg.served_activities.take().map(served_writer);
    let clock_measures = measures.clone();
    // Built on the clock thread: skills (in the bodies) stay on the thread that steps them.
    let hatches = std::mem::take(&mut cfg.hatches);
    // #7353: the checker's thread judges a load's landing off the clock before it goes down.
    let judges = edits.is_some();
    let defined_seen = definition_basis(world.tree());
    let containers = crate::closed::Containers::of(&closed, world.tree());
    let closed_kinds = Arc::clone(&closed);
    let build = move || Clock {
        #[cfg(test)]
        let_go: Arc::clone(&cfg.let_go),
        #[cfg(test)]
        steps_held: Arc::clone(&cfg.steps_held),
        #[cfg(any(test, debug_assertions))]
        form_committed: cfg.form_committed.take(),
        replica: world,
        boot,
        structure,
        timed,
        publisher,
        acts,
        answers,
        sequences,
        receipts,
        deadlines: resumed_deadlines,
        open: resumed_open,
        in_flight: resumed_in_flight,
        next_intent,
        check_next: CHECK_IDS,
        checking: false,
        tries,
        trying: None,
        lineage: cfg.lineage,
        zone,
        epoch: cfg.epoch,
        deadline: cfg.deadline,
        arrivals: cfg.arrivals,
        roots: cfg.roots,
        unsealed: false,
        place_classes: judges_places,
        fresh,
        checked: Vec::new(),
        replies: Vec::new(),
        progress: Vec::new(),
        rows: Vec::new(),
        effects: Vec::new(),
        parts: Vec::new(),
        places_followed: 0,
        carried_read: false,
        places_edited: BTreeSet::new(),
        ground_due: Default::default(),
        ground_asked: BTreeSet::new(),
        bodies: None,
        moving: Vec::new(),
        walks: BTreeMap::new(),
        follows: BTreeMap::new(),
        carry_follows: BTreeMap::new(),
        carry_waits: BTreeMap::new(),
        #[cfg(test)]
        at_approach: cfg.at_approach,
        follow_walks: crate::follow_walks::Walks::default(),
        headings: BTreeMap::new(),
        besides_checked: false,
        down_late: BTreeMap::new(),
        away_next: None,
        passage_next: None,
        words_next: None,
        held_next: None,
        act_next: None,
        edits,
        editing,
        set_down: Vec::new(),
        aboard: None,
        set_down_out: BTreeMap::new(),
        asked_edits: BTreeMap::new(),
        set_down_again: cfg.set_down_again,
        made: Vec::new(),
        held: BTreeMap::new(),
        held_back: Vec::new(),
        several: None,
        last_map: None,
        maps_wait: false,
        ways_first: Vec::new(),
        owed: owed_map::Owing::default(),
        owed_back: Vec::new(),
        leaves_waiting: Vec::new(),
        seated: Vec::new(),
        ground_writes: GroundWrites::default(),
        begins: BTreeSet::new(),
        together: BTreeMap::new(),
        alone: BTreeSet::new(),
        failed_steps: check_jobs::Failed::default(),
        ways,
        ways_back: Vec::new(),
        drives_back: Vec::new(),
        ways_out: 0,
        ways_gone: false,
        edited: Vec::new(),
        history: {
            let history = sim::edit::undo::History::of(&kinds).after(edited_before);
            match filed {
                Some(f) => history.going_on(f),
                None => history,
            }
        },
        kept_edits,
        closed,
        containers,
        creator: edits_of,
        steps: BTreeMap::new(),
        undone: Vec::new(),
        walkers,
        forms: {
            let mut acts = Acts::pinned((kinds, closed_kinds), library, header, forms_scope);
            acts.defer_solids = judges;
            acts.stocks(Arc::clone(&cfg.stocks));
            acts.no_reach(Arc::clone(&cfg.no_reach));
            // Checked at boot by `serve` (`Acts::hatches` refuses a module by name); a refused one is not loaded.
            let _ = acts.hatches(&hatches);
            acts.rule = own.act;
            acts
        },
        forming: Vec::new(),
        by_kind: BTreeMap::new(),
        chosen: BTreeMap::new(),
        listed: BTreeMap::new(),
        taken: BTreeMap::new(),
        taking_part,
        silent_from: Vec::new(),
        engine: engine_parts
            .zip(stated)
            // 0.135 C2: a load is carried as its kind's entry states.
            .map(|((rules, kinds), stated)| {
                Engine::new(engine_header, rules, kinds, engine_scope)
                    .with_beats(beats)
                    .with_stated(&engine_entries, stated)
                    // 0.135 A2: crews seat parts by the joined-part rule of the world's entries.
                    .with_structure(&engine_entries)
                    .with_judges(judges)
                    .with_note(build, note, None, work)
            }),
        engine_acts: Vec::new(),
        engine_done: Vec::new(),
        ended_leaves: stale_leaves,
        interrupted_setdowns: pending_setdowns.values().cloned().collect(),
        pending_setdowns,
        new_setdown_answers: Vec::new(),
        opened: BTreeMap::new(),
        new_opened: Vec::new(),
        reopened,
        reopening: None,
        arriving: None,
        turns,
        order_records,
        asks,
        pose_rows: PoseRows::new(),
        pending: Vec::new(),
        scheduled: BTreeMap::new(),
        inputs: Vec::new(),
        outstanding: 0,
        lockstep: cfg.lockstep,
        state_every: match cfg.lockstep {
            true => 1,
            false => (cfg.state_every / tick_us).max(1),
        },
        stated: None,
        unstated: false,
        rechecks: Vec::new(),
        #[cfg(test)]
        hold_publish: cfg.hold_publish,
        edits_out: 0,
        newest_due: None,
        late_at,
        left_at,
        late_said: false,
        auditor: Auditor::new(),
        tally: Tally::default(),
        audit: cfg.audit,
        audit_out,
        faults: 0,
        checkpoints,
        records,
        since: 0,
        durable,
        unsynced: None,
        tick: last.unwrap_or(-1),
        measures: clock_measures,
        sky,
        define,
        served_activities,
        served_from: String::new(),
        defined_seen,
        placed: Default::default(),
        serve_again: None,
        defined_kinds,
        family_put: false,
        turn: cfg.turn.take(),
        turned: None,
        point_put: false,
        paces_asked: cfg.paces,
        addon: own.on,
        addon_next: own.sets,
        tick_us,
        text,
        put_off: BTreeMap::new(),
        clock: publish,
        life,
        wear: cfg.wear.take(),
        wardrobe,
        worn: Vec::new(),
        directory: None,
        told: BTreeSet::new(),
        paired_looks: BTreeMap::new(),
        states_to: Vec::new(),
        states: BTreeMap::new(),
        loose,
        roaming: Default::default(),
        unlinked: Vec::new(),
        away: away_state,
        presence: Vec::new(),
        scheduled_inputs: BTreeMap::new(),
        role_parts: (role_parts, part_beats, crate::parts::Kept::default()),
        entry_ends: (entry_ends, crate::entry_ends::Kept::default()),
    };
    let lockstep = cfg.lockstep;
    let asked_paces = cfg.paces;
    let thread_beat = Arc::clone(&beat);
    let quiet = Arc::new(Quiet::default());
    let thread_quiet = Arc::clone(&quiet);
    let thread_ticked = Arc::clone(&ticked);
    let clock_syncs = syncs.clone();
    let clock_end = crate::clock_end::ClockEnd::default();
    let thread_end = clock_end.clone();
    let clock = thread::Builder::new()
        .name("clock".into())
        .spawn(move || {
            mark_clock_thread();
            let _building = thread_end.guard();
            // A tick's parts fit its one log record: a write over the room left is refused `part.too-large` before
            // it reaches the live world (`sim::commit`), so the log never meets a record it refuses.
            sim::commit::open_room(sim::commit::TICK_PARTS_MOST);
            let beat = thread_beat;
            let mut c = build();
            // After `c`, so a panic drops it, and tells the end, before the world.
            let _ticking = thread_end.guard();
            // The exact unchanged pre-state was checked before spawn, so this cannot be refused. If it were, no body
            // is admitted against a projected map whose facts were not recorded: the clock ends by name, and in a
            // served world its watchdog ends the process (`clock-panicked`) for its supervisor to restart (#7101).
            if !startup_solids.is_empty()
                && let Err(reason) = c.try_own(startup_solids)
            {
                panic!("worldd: start-up geometry was not written: {reason:?}");
            }
            // The checkers' copy takes it now, not at the end of the first tick: a lockstep tick waits for that copy to
            // reach the live version before it runs. The parts stay in the first tick's, for the log and the view
            // tier's copies; the publisher skips a part its copy already stands past.
            if !c.parts.is_empty() {
                c.publisher.publish(c.parts.clone());
            }
            // With joins (C3), a body the log placed is stood again only while its node is in the tree: a retired
            // body's last row outlives it.
            let mut placed = placed;
            if c.life.is_some() {
                let tree = c.replica.tree();
                placed.retain(|id, _| tree.handle(*id).is_some());
            }
            let made = match (make_built, make) {
                (Some(make), _) => Some(make(&placed, &recorded_builds)),
                // The plain maker adds every body at the default build; each recorded height is admitted after.
                (None, Some(make)) => Some(make(&placed).and_then(|mut b| {
                    for (&body, &build) in &recorded_builds {
                        if b.runner
                            .controller
                            .build(body)
                            .is_some_and(|had| had != build)
                        {
                            b.admit_height(body, build)?;
                        }
                    }
                    Ok(b)
                })),
                _ => None,
            };
            if let Some(made) = made {
                match made {
                    Ok(mut b) => {
                        b.closed = Arc::clone(&c.closed);
                        // #8641: before any walk or follow of this start, those taken up again below included.
                        let paces =
                            asked_paces.unwrap_or_else(|| crate::paces::held(c.replica.tree()));
                        if paces != sim::gaits::Paces::default() {
                            println!("worldd: its own paces: {}", crate::paces::said(&paces));
                        }
                        b.set_paces(paces);
                        b.pace_rule = own.pace;
                        // #8844: a body seated in a place its thing lists no point for is where the engine's entries
                        // put it, as they are at each tick: a kind a creator re-places is read at once.
                        b.runner.slot_points = c.engine.as_ref().map(Engine::slot_points);
                        b.runner.controller.slot_points = b.runner.slot_points.clone();
                        b.town.kind_holds = c.engine.as_ref().map(Engine::kind_holds);
                        let at = body_start;
                        let engine = c.engine.as_ref().map(Engine::hand_rules);
                        let rules = engine.unwrap_or_else(|| c.forms.forms.rules());
                        b.hands_in(c.replica.tree(), rules);
                        b.begin(at);
                        // A free-running clock waits at most a tenth of a tick for each planner batch (K18b); a
                        // replay takes the batches where the recorder says the live run took them.
                        if !lockstep {
                            b.wait = Some(planner_wait.unwrap_or(tick / 10));
                        }
                        // Kept with any the bodies were made with (a test's late planner, W11 #4087); the log's win.
                        b.schedule.extend(planned_at);
                        // Those the log last had in a seat sit in it again, the seat held (K18c).
                        for (body, why) in b.seat_placed(&placed, &held, at) {
                            eprintln!(
                                "worldd: {} stands, not seated again: {why}",
                                replica::world_model::show(body)
                            );
                        }
                        if let Err(r) = crate::orders::resume(&mut b, &order_parts, at) {
                            eprintln!("worldd: standing orders were not restored: {r}");
                        }
                        // N2: a form's run open at the kill is ended `restart` in the first tick (`Acts::recover`).
                        c.forms.recover(c.replica.tree(), &wind_records, at);
                        b.wind_resume(
                            &wind_records,
                            |s| c.life.as_ref().and_then(|l| l.life.body_of(s)),
                            &placed,
                            at,
                            wind_since,
                            &births,
                        );
                        // #10989: written with the first tick's records.
                        let missing = b.wind.missing(c.replica.tree(), at);
                        b.wind_log.extend(missing);
                        if let Some(w) = &c.walkers {
                            w.offer_map(&b, c.replica.version(), 0);
                        }
                        // #9074: a too-narrow answer names the world's own presets, each in the class `wear <name>`
                        // gives (the catalogue may hold a name twice; `find` is what a wear by name finds). An empty
                        // list says no body fits.
                        b.set_presets(c.wear.iter().flat_map(|w| {
                            w.catalogue.presets().filter_map(|p| {
                                w.catalogue
                                    .find(&p.name)
                                    .map(|q| (p.name.clone(), q.build.size))
                            })
                        }));
                        c.bodies = Some(b);
                        if let Some(e) = c.engine.as_mut() {
                            c.turns.install(e);
                        }
                        // The activities the log holds, so their members speak in them and leave them again (E26).
                        if let (Some(e), Some(b)) = (c.engine.as_mut(), c.bodies.as_mut())
                            && let Err(r) =
                                e.restore(c.replica.tree(), &mut b.runner.controller, &mut b.slots)
                        {
                            eprintln!("worldd: the activities were not restored: {r}");
                        }
                        // #4932: and what somebody was driving goes on from where the log has it.
                        if let (Some(e), Some(b)) = (c.engine.as_mut(), c.bodies.as_mut()) {
                            let on = &b.runner.controller;
                            e.drives_restored(c.replica.tree(), on, &mut b.slots, &b.town, at);
                        }
                        // Who was asked to step out of another's room and had not yet looks in turn, and who was on its
                        // way goes on.
                        if let Some(b) = c.bodies.as_mut() {
                            let ladder = &mut b.unstuck.ladder;
                            ladder.asked_before(&mut b.runner, &b.town, &c.asks);
                        }
                        c.send_drives();
                    }
                    Err(e) => eprintln!("worldd: the bodies did not start, moves are refused: {e}"),
                }
            }
            // The state this start resumes from, bodies included: after a kill it equals the last logged tick's (C1).
            let state = c.state();
            eprintln!(
                "worldd: started at tick {} state {}",
                c.tick,
                replica::encode::to_hex(&state)
            );
            // Takes one event; false once the world is to stop.
            let take = |c: &mut Clock, e: Event| -> Option<Sender<Ran>> {
                match e {
                    Event::Arrival {
                        bytes,
                        reply,
                        mut stamps,
                        key,
                    } => {
                        // Taken off the queue by the clock thread (O4's `world.in` ends here); its act starts at the
                        // next tick.
                        if let Some(m) = &c.measures {
                            m.taken(key, &mut stamps);
                        }
                        // A sync request (R5b) sent past the door is handed to the sync thread (C16); it is not an
                        // intent and never reaches the recorder.
                        if let Some(ask) = syncs::ask_of(&bytes) {
                            let _ = clock_syncs.send(ToSync::Ask(ask, reply));
                        } else {
                            c.pending.push((bytes, reply, stamps))
                        }
                    }
                    Event::ArrivalAt { tick, bytes, reply } => {
                        c.scheduled.entry(tick).or_default().push((bytes, reply))
                    }
                    Event::Checked(k) => {
                        let (act, checks) = *k;
                        c.checks_back(act, checks);
                    }
                    Event::Edited(k) => {
                        c.edit_job_back();
                        if let Some(q) = &c.edits {
                            q.back();
                            q.turn_over(Turn::Edit(k.0));
                        }
                        c.edited.push(*k);
                    }
                    Event::Worn(k) => {
                        c.edit_job_back();
                        c.worn.push(*k);
                    }
                    Event::SetDown(k) => {
                        c.edit_job_back();
                        c.turn_over(Turn::SetDown(k.0));
                        c.set_down.push(*k);
                    }
                    Event::Held(k) => {
                        c.edit_job_back();
                        c.turn_over(Turn::Held(k.0));
                        c.held_back.push(*k);
                    }
                    Event::Several(k) => c.several_back(*k),
                    Event::Made(k) => {
                        c.edit_job_back();
                        c.made.push(*k);
                    }
                    Event::Owed(k) => {
                        c.owed_back(*k);
                    }
                    Event::Part(k) => {
                        c.edit_job_back();
                        if k.0.step != crate::assembly::Step::Probe {
                            c.turn_over(Turn::part(&k.0));
                        }
                        c.seated.push(*k);
                    }
                    // The way thread ended: the ways it had are never coming back, so lockstep waits no longer.
                    Event::WaysGone => {
                        c.outstanding = c.outstanding.saturating_sub(c.ways_out);
                        c.ways_out = 0;
                        c.ways = None;
                        c.ways_gone = true;
                    }
                    Event::Way(k) => {
                        c.ways_out = c.ways_out.saturating_sub(1);
                        c.outstanding = c.outstanding.saturating_sub(1);
                        c.ways_back.push(*k);
                    }
                    Event::DriveWay(k) => {
                        c.ways_out = c.ways_out.saturating_sub(1);
                        c.outstanding = c.outstanding.saturating_sub(1);
                        c.drives_back.push(*k);
                    }
                    Event::CrewWay(k) => {
                        c.ways_out = c.ways_out.saturating_sub(1);
                        c.outstanding = c.outstanding.saturating_sub(1);
                        if let Some(e) = c.engine.as_mut() {
                            e.route_back(c.replica.tree(), &k.0, k.1);
                        }
                    }
                    Event::Undone(k) => {
                        c.edit_job_back();
                        if let Some(q) = &c.edits {
                            q.back();
                            q.turn_over(Turn::Undo(k.0));
                        }
                        c.undone.push(*k);
                    }
                    Event::Tried(told) => c.tried(*told),
                    Event::PlacesNoneTake(changed) => {
                        c.edit_job_back();
                        if !changed.is_empty() {
                            c.forms.places_again(c.replica.tree(), &changed);
                        }
                        c.forms.places_back(false);
                    }
                    // The edit checker's thread ended: what it had is never coming back, so lockstep waits no longer.
                    Event::EditsGone => {
                        c.faults += 1;
                        if let Some(q) = &c.edits {
                            q.gone();
                        }
                        eprintln!(
                            "worldd: the edit checker's thread ended with {} jobs",
                            c.edits_out
                        );
                        c.outstanding = c.outstanding.saturating_sub(c.edits_out);
                        c.edits_out = 0;
                        c.line_gone();
                        c.owed_gone();
                        c.forms.places_back(true);
                    }
                    Event::PlaceClassesFailed(why) => {
                        c.faults += 1;
                        eprintln!("worldd: {}: {why}", crate::place_classes::FAULT);
                    }
                    Event::Directory(d) => {
                        let (d, reply) = *d;
                        c.told.extend(d.souls());
                        // #7561: the look a newly paired Soul's body is born wearing, when it is not born yet
                        c.paired_looks = d.looks.clone();
                        // #11034: nothing is kept of one retired for good.
                        let at = u64::try_from(super::now()).unwrap_or(0);
                        c.wardrobe.forget(&c.text, &d.retired, at);
                        c.directory = Some((d, reply));
                    }
                    Event::States(r) => {
                        let all: Vec<(Id, &'static str)> =
                            c.states.iter().map(|(s, w)| (*s, *w)).collect();
                        if r.send(states_frame(&all)).is_ok() {
                            c.states_to.push(r);
                        }
                    }
                    Event::Presence(conn, rows, whole) => {
                        let word = c.away.told(conn, rows, whole);
                        present(&clock_syncs, word.as_ref());
                        c.presence.extend(word);
                    }
                    Event::PresenceEnded(conn) => {
                        let word = c.away.ended(conn);
                        present(&clock_syncs, word.as_ref());
                        c.presence.extend(word);
                    }
                    Event::InputAt { tick, input } => {
                        c.scheduled_inputs.entry(tick).or_default().push(input)
                    }
                    Event::Stall(d) => thread::sleep(d),
                    Event::Ending(done) => c.stopping(Some(done)),
                    Event::Hold { held, release } => {
                        let _ = held.send(());
                        let _ = release.recv();
                    }
                    Event::RunTo { done, .. } => return Some(done),
                    Event::Stop => {}
                }
                None
            };
            // #8792: loaded. A tick is owed from here, by the clock the watchdog reads: what loading took is no stall.
            beat.begin(real.now_us());
            loop {
                if lockstep {
                    let Ok(e) = rx.recv() else { break };
                    let (to, done) = match e {
                        Event::Stop => break,
                        Event::RunTo { tick, done } => (tick, done),
                        e => {
                            take(&mut c, e);
                            continue;
                        }
                    };
                    let mut stop = false;
                    while ticker.next_tick() <= to && !stop {
                        // Every check back before the tick, so the same inputs commit at the same ticks.
                        while c.outstanding > 0 {
                            // #8822: a job an event gave the edit checker here goes now: between ticks no copy is
                            // published.
                            c.send_held();
                            // The edit checker waits on the bodies of a tick whose snapshot point passed unasked:
                            // built now, as they stood there (nothing has moved a body since), S10.
                            c.offer_asked();
                            match rx.recv_timeout(Duration::from_millis(2)) {
                                Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => {
                                    stop = true;
                                    break;
                                }
                                Ok(e) => {
                                    take(&mut c, e);
                                }
                                Err(RecvTimeoutError::Timeout) => {}
                            }
                        }
                        // And the checkers' copy caught up with the live tree: it is published on its own thread, and
                        // an act checked on a copy behind it is rechecked a tick later, so the commit tick (and the
                        // log) would depend on that thread's speed.
                        let live = c.replica.version();
                        c.publisher.wait_for(live, PUBLISHED_WAIT);
                        // And the words queued on the disk, so a Soul the directory told of waits for them, or is
                        // taken, at the same tick in every run (`notices`); only lockstep waits, a free-running clock
                        // never does (#4134).
                        let _ = c.text.wait(c.text.marks().0);
                        let Ok(due) = ticker.due() else { break };
                        *shared.lock().unwrap_or_else(|p| p.into_inner()) = due;
                        if let Err(e) = ticker.run_due(&mut *pace, &beat, &mut |n, s| {
                            c.tick(n, s);
                            // #8670: what the recording said of that tick is said of it alone. Kept, the next tick
                            // that started before it counted its acts' open time from there too, and recorded a
                            // `Late` input the recording did not hold.
                            c.newest_due = None;
                            thread_ticked
                                .fetch_max(handed_after(s), std::sync::atomic::Ordering::Release);
                        }) {
                            eprintln!("worldd: {}", e.name());
                            stop = true;
                        }
                    }
                    // Through the answers thread, behind the run's ticks: the report is an answer the caller holds.
                    let ran = Tick {
                        inputs: None,
                        record: None,
                        placed: None,
                        replies: Vec::new(),
                        started: None,
                        handed: None,
                        bare: Vec::new(),
                        words: 0,
                        ran: Some((done, c.ran())),
                        parts: Vec::new(),
                        size: 0,
                        to: None,
                    };
                    if let Err(e) = c.answers.send(ran)
                        && let Some((done, ran)) = e.0.ran
                    {
                        let _ = done.send(ran);
                    }
                    if stop {
                        break;
                    }
                    continue;
                }
                // One complete due tick, then one FIFO event: neither catch-up nor a busy queue starves the other.
                if let Err(e) = ticker.run_one_due(&mut *pace, &beat, &mut |n, s, newest| {
                    // #8614: how far the clock has got, for the acts this tick takes, by the reading that found the
                    // tick due (#8777).
                    c.newest_due = Some(newest);
                    c.tick(n, s);
                    thread_ticked.fetch_max(handed_after(s), std::sync::atomic::Ordering::Release);
                }) {
                    eprintln!("worldd: {}", e.name());
                    break;
                }
                if let Some(m) = &c.measures {
                    m.ticked(&ticker.stats);
                }
                thread_quiet.set(c.still(), c.next_due(), c.records);
                let Ok(due) = ticker.due() else { break };
                let wait = due - pace.now();
                match rx.recv_timeout(Duration::from_micros(wait.max(0) as u64)) {
                    Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(Event::RunTo { done, .. }) => {
                        let _ = done.send(c.ran());
                    }
                    Ok(e) => {
                        take(&mut c, e);
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }
            }
            c.stopping(None);
            drop(c);
            let _ = answering.join();
        })
        .map_err(io)?;
    Ok(World {
        events,
        syncs,
        beat,
        tier,
        measures,
        restart,
        durable: world_durable,
        clock_end,
        quiet,
        real,
        handover: Arc::default(),
        clock: Some(clock),
    })
}
