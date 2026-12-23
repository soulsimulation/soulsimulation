use super::*;
fn prepare_put(tag: &str, stranger: bool) -> (Yard, Id, Id, Id, u64) {
    prepare_put_beside(tag, stranger, false)
}

/// [`prepare_put`]; `kept`: Soul 7's body is one no other Soul may see (#9545).
fn prepare_put_beside(tag: &str, stranger: bool, kept: bool) -> (Yard, Id, Id, Id, u64) {
    let (mut y, site, stock, slot) = supported(tag, false);
    if kept {
        y.walk(&[(6, (-4_000, -3_000))], "a body of its own");
        let stopped = kept_holds::stop(&mut y, &[]);
        let body = body_of(&y.w, y.w.souls[6]);
        plant(&y.w, &[body], replica::who_may::F_ACCESS, Value::Uint(2));
        kept_holds::start(&mut y, &stopped);
        pass(&y.w, Duration::from_secs(1));
        let (copy, _) = served_copy(&y.w);
        for carrier in [0, 5] {
            let private = replica::who_may::private_to(copy.tree(), body, y.w.souls[carrier]);
            assert!(private.is_some(), "SETUP: kept from Soul {}", carrier + 1);
        }
    }
    assert_eq!(
        where_is(&y.w, stock),
        (Some(y.w.ground), None, y.at(-4000, 0))
    );
    if stranger {
        y.walk(&[(6, (-100, 0))], "beside the empty seat");
    }
    y.walk(
        &[(0, (-4450, 850)), (5, (-3550, -850))],
        "ordinary pickup stations",
    );
    let crew = y.crew(0, &[5]);
    y.ok(0, "part:take", crew, Yard::part(stock), "stock taken");
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
    (y, crew, site, stock, slot)
}

fn begin_put(tag: &str, stranger: bool) -> (Yard, Id, Id, Id, u64) {
    let (mut y, crew, site, stock, slot) = prepare_put(tag, stranger);
    let put = BTreeMap::from([(1, site.to_value()), (2, Value::Uint(slot))]);
    y.hands[0].send("part:put", crew, put);
    pass(&y.w, Duration::from_secs(1));
    assert!(phase(&y.w, stock, "souls:fit"));
    (y, crew, site, stock, slot)
}

fn put_answer(y: &Yard, crew: Id, stock: Id) -> (Id, Got) {
    let log = logged_all(&y.w);
    let fit = log
        .iter()
        .flat_map(|p| &p.effects)
        .find(|e| {
            e.events.iter().flatten().any(|ev| {
                ev.name.as_str() == "souls:carry-track"
                    && ev.fields.get(&1) == Some(&crew.to_value())
                    && ev.fields.get(&2) == Some(&stock.to_value())
                    && matches!(ev.fields.get(&3),Some(Value::Text(s)) if s.as_str()=="souls:fit")
            })
        })
        .expect("explicit fit");
    assert_eq!(fit.envelope.actor, Actor::Soul(y.hands[0].soul));
    let replica::effects::Cause::Intent(id) = fit.envelope.cause else {
        panic!("fit cause")
    };
    (id, answer_once(&log, &y.hands[0], id))
}

fn answer_once(log: &[replica::effects::Part], hand: &Hand, id: Id) -> Got {
    let mut replies = vec![];
    let actor = Actor::Soul(hand.soul);
    let seq = hand.sequence;
    let Value::Map(expected) = (replica::intents::Answer::Accepted {
        actor,
        sequence: seq,
        intent: id,
    })
    .to_value() else {
        unreachable!()
    };
    let key = Value::Bytes(encode(&expected[&1]).unwrap());
    for p in log {
        let Some(Value::Array(rows)) = p.rest.get(&answers::ANSWERED) else {
            continue;
        };
        for r in rows {
            let Value::Map(fields) = r else {
                panic!("answer row")
            };
            let Value::Bytes(bytes) = &fields[&4] else {
                panic!("answer bytes")
            };
            if answers::is_progress(bytes) {
                continue;
            }
            let same_actor =
                fields.get(&1) == Some(&key) && fields.get(&2) == Some(&Value::Uint(seq));
            let same_intent = fields.get(&3) == Some(&id.to_value());
            assert_eq!(same_actor, same_intent);
            if same_intent {
                replies.push(read_answer(&decode(bytes).unwrap().value));
            }
        }
    }
    assert_eq!(replies.len(), 1, "one terminal for the request {replies:?}");
    replies.pop().unwrap()
}

fn unseated(y: &Yard, site: Id, stock: Id, slot: u64) {
    let (copy, _) = served_copy(&y.w);
    assert_eq!(worldd::assembly::in_slot(copy.tree(), site, slot), None);
    assert!(y.joined(stock).is_empty());
    assert!(!phase(&y.w, stock, "souls:fitted"));
}

#[test]
fn explicit_put_refused_after_a_stranger_steps_in() {
    let (mut y, crew, site, stock, slot) = begin_put("put-refused", true);
    y.walk(&[(6, (-500, 0))], "step into the seat during the fit");
    let reply = socket_end(&mut y.hands[0].s);
    assert_eq!(reply.reason, "site.occupied", "{reply:?}");
    pass(&y.w, Duration::from_secs(25));
    unseated(&y, site, stock, slot);
    assert_eq!(put_answer(&y, crew, stock).1.reason, reply.reason);
}

#[test]
fn explicit_put_cancelled_mid_fit_never_seats() {
    let (y, crew, site, stock, slot) = begin_put("put-cancel", false);
    cancel_fit(&y);
    pass(&y.w, Duration::from_secs(25));
    assert_eq!(put_answer(&y, crew, stock).1.reason, answers::STOPPED);
    unseated(&y, site, stock, slot);
}

fn cancel_fit(y: &Yard) {
    cancel_pending(y, 0);
}
fn cancel_pending(y: &Yard, index: usize) {
    let hand = &y.hands[index];
    // A world started again listens at "r".
    let [first, again] = ["s", "r"].map(|s| y.w.dir.with_file_name(s));
    let socket = if again.exists() { again } else { first };
    let mut cancel = Hand::new(&socket, &y.w, hand.soul);
    let i = Intent {
        actor: Actor::Soul(hand.soul),
        verb: Name::new("souls:cancel").unwrap(),
        target: None,
        parameters: BTreeMap::new(),
        sequence: hand.sequence + 1,
        basis: basis(hand.lineage, 0),
        expiry: answers::now() + 120_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: Some(hand.sequence),
        body: None,
        reflex: false,
    };
    let bytes = encode(&i.to_value()).unwrap();
    cancel
        .s
        .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    cancel.s.write_all(&bytes).unwrap();
    clock_sent(&cancel.s, cancel.clock.as_ref(), hand.soul, i.sequence);
    let stopped = socket_end(&mut cancel.s);
    assert_eq!(stopped.kind, 1, "{stopped:?}");
}

#[test]
fn interrupted_explicit_put_gets_one_restart_answer() {
    let (mut y, crew, site, stock, slot) = begin_put("put-restart", false);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    // The first tick queues the interruption. Listening can precede its log write.
    // Wait for both in either order, without sending the placement again.
    let hand = &y.hands[0];
    let actor = Value::Map(BTreeMap::from([
        (1, Value::Uint(1)),
        (2, hand.soul.to_value()),
    ]));
    let hash = replica::encode::to_hex(&replica::ids::sha256(&encode(&actor).unwrap()));
    let marker = format!(
        "worldd: join-delivery stage=log-durable actor-hash={hash} sequence={} kind=2 ",
        hand.sequence
    );
    y._s = serve_env(
        &y.w,
        &y.w.dir.with_file_name("r"),
        None,
        &[("SOULS_JOIN_DELIVERY_TRACE", "1")],
    );
    let end = Instant::now() + Duration::from_secs(120);
    let (mut listening, mut durable) = (false, false);
    while !(listening && durable) {
        let left = end
            .checked_duration_since(Instant::now())
            .expect("restart deadline");
        let line = y._s.lines.recv_timeout(left).unwrap_or_else(|_| {
            panic!("restart ended without both signals: listening={listening} durable={durable}")
        });
        listening |= line.starts_with("listening ");
        durable |= line.starts_with(&marker);
    }
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    assert_eq!(put_answer(&y, crew, stock).1.reason, "act.interrupted");
    unseated(&y, site, stock, slot);
}

#[test]
fn explicit_beam_put_answers_once_after_the_original_part_is_seated() {
    use replica::effects::{Cause, Part};
    use worldd::assembly::in_slot;
    let (mut y, crew, site, stock, slot) = begin_put("put-receipt", false);
    let (mut at_receipt, _) = served_copy(&y.w);
    assert_eq!(in_slot(at_receipt.tree(), site, slot), None);
    let begin = at_receipt.version();
    let actor = Actor::Soul(y.hands[0].soul);
    let reply = socket_end(&mut y.hands[0].s);
    assert_eq!(reply.kind, 1, "{reply:?}");
    pass(&y.w, Duration::from_secs(25));
    let (intent, recorded) = put_answer(&y, crew, stock);
    assert_eq!(
        (recorded.kind, recorded.version, &recorded.entries),
        (1, reply.version, &reply.entries)
    );
    let log = logged_all(&y.w);
    let (mut seats, mut fitted) = (Vec::new(), Vec::new());
    for part in &log {
        for effect in part
            .effects
            .iter()
            .filter(|e| e.envelope.cause == Cause::Intent(intent))
        {
            for event in effect.events.iter().flatten() {
                if event.name.as_str() == "souls:carry-track"
                    && matches!(event.fields.get(&3), Some(Value::Text(phase)) if phase.as_str() == "souls:fitted")
                {
                    assert_eq!(effect.envelope.actor, actor);
                    assert_eq!(event.fields[&1], crew.to_value());
                    assert_eq!(event.fields[&2], stock.to_value());
                    fitted.push(effect.envelope.at);
                }
            }
        }
        let effects: Vec<_> = part
            .effects
            .iter()
            .filter(|e| (begin..reply.version).contains(&e.envelope.sequence))
            .cloned()
            .collect();
        if effects.is_empty() {
            continue;
        }
        let before = in_slot(at_receipt.tree(), site, slot);
        let owned = effects
            .iter()
            .filter(|e| e.envelope.cause == Cause::Intent(intent));
        at_receipt
            .apply(&Part::of_effects(part.header.clone(), effects.clone()).unwrap())
            .unwrap();
        if before != Some(stock) && in_slot(at_receipt.tree(), site, slot) == Some(stock) {
            assert_eq!(before, None);
            seats.push(
                owned
                    .map(|e| {
                        assert_eq!(e.envelope.actor, actor);
                        assert!(reply.entries.contains(&e.envelope.sequence));
                        e.envelope.at
                    })
                    .max()
                    .expect("the Put owns the seating record"),
            );
        }
    }
    assert_eq!(at_receipt.version(), reply.version);
    let [seated] = seats.as_slice() else {
        panic!("expected one seating in the receipt")
    };
    let [said] = fitted.as_slice() else {
        panic!("expected one fitted announcement")
    };
    assert!(said >= seated);
    let tree = at_receipt.tree();
    assert_eq!(in_slot(tree, site, slot), Some(stock));
    let node = tree.node(tree.handle(stock).unwrap()).unwrap();
    assert_eq!(node.place().unwrap().support, Support::Slot);
    let mut ends: Vec<_> = tree
        .links_at(stock)
        .iter()
        .filter(|e| tree.ty(e).as_str() == "mars:joint")
        .filter_map(|e| tree.link(e.link))
        .flat_map(|(_, ends, ..)| ends)
        .filter(|&end| end != stock)
        .collect();
    ends.sort();
    assert_eq!(ends, frames(&y));
}

/// `hand` asks its crew's put into `place`, its request open until `expiry` in the world's time.
fn put_until(hand: &mut Hand, crew: Id, (site, slot): (Id, u64), expiry: i64) {
    hand.sequence += 1;
    let intent = Intent {
        actor: Actor::Soul(hand.soul),
        verb: Name::new("part:put").unwrap(),
        target: Some(Target::Node(crew)),
        parameters: BTreeMap::from([(1, site.to_value()), (2, Value::Uint(slot))]),
        sequence: hand.sequence,
        basis: basis(hand.lineage, 0),
        expiry,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let bytes = encode(&intent.to_value()).unwrap();
    hand.s
        .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    hand.s.write_all(&bytes).unwrap();
    clock_sent(&hand.s, hand.clock.as_ref(), hand.soul, intent.sequence);
}

#[test]
fn explicit_put_operator_expiry_during_fit_times_out_once_and_never_seats() {
    use replica::effects::{Body, TransferRec};
    let (mut y, crew, site, stock, slot) = prepare_put("put-hard-expiry", false);
    let now = world_tick(&y.w);
    assert!(now > 0 && clock_of(&y.w.dir).is_some());
    // Lockstep world micros, not epoch wall time. The original motion fits in about ten seconds.
    let expiry_tick = now + 3_000_000 / TICK_US;
    let expiry = expiry_tick * TICK_US;
    put_until(&mut y.hands[0], crew, (site, slot), expiry);

    pass(&y.w, Duration::from_secs(1));
    let tracks: Vec<_> = logged_all(&y.w)
        .into_iter()
        .flat_map(|p| p.effects)
        .flat_map(|e| e.events.into_iter().flatten())
        .filter(|e| {
            e.name.as_str() == "souls:carry-track"
                && e.fields[&1] == crew.to_value()
                && e.fields[&2] == stock.to_value()
                && matches!(&e.fields[&3], Value::Text(phase) if phase.as_str() == "souls:fit")
        })
        .collect();
    let [fit] = tracks.as_slice() else {
        panic!("expected one in-flight fit before expiry")
    };
    let (Value::Uint(start), Value::Uint(end)) = (&fit.fields[&4], &fit.fields[&5]) else {
        panic!("fit times")
    };
    let expiry_us = u64::try_from(expiry).unwrap();
    assert!(*start < expiry_us && expiry_us < *end);
    unseated(&y, site, stock, slot);
    let reply = socket_end(&mut y.hands[0].s);
    assert_eq!(
        (reply.kind, reply.reason.as_str()),
        (2, "act.timed-out"),
        "{reply:?}"
    );
    assert!((expiry_tick..=expiry_tick + 1).contains(&world_tick(&y.w)));
    pass(&y.w, Duration::from_secs(25));
    unseated(&y, site, stock, slot);
    assert_eq!(
        where_is(&y.w, stock).0,
        Some(crew),
        "the crew recovered its held stock"
    );
    y.ok(
        5,
        "carry:set-down",
        crew,
        BTreeMap::new(),
        "ordinary safe set-down after expiry",
    );
    pass(&y.w, Duration::from_secs(10));
    unseated(&y, site, stock, slot);
    assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground));
    assert!(
        !logged_all(&y.w).iter().flat_map(|p| &p.effects).any(|e| {
            matches!(&e.body,
            Body::Transfer(TransferRec::Leave { node, pose, .. })
                if *node == stock && pose.frame.node == site)
        }),
        "the original part never transferred to the site"
    );
    let (_, terminal) = put_answer(&y, crew, stock);
    assert_eq!((terminal.kind, terminal.reason), (reply.kind, reply.reason));
}

/// #8414: only the moving beam's middle passes this point. A worker walks
/// there after the fit starts. The held beam can come back, the original
/// put is answered once, and there is a real retry after the worker leaves.
#[test]
fn a_worker_entering_the_fit_stops_the_material_before_contact() {
    let (mut y, crew, site, stock, slot) = begin_put("fit-cross", true);
    y.walk(
        &[(6, (-1_800, 0))],
        "cross the beam after the put is admitted",
    );
    let outsider = body_of(&y.w, y.hands[6].soul);
    let p = body_at(&y.w, outsider);
    let got = socket_end(&mut y.hands[0].s);
    println!(
        "crossed at {p:?} result {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!(got.reason, "site.occupied", "{got:?}");
    for node in [stock, outsider] {
        assert!(got.detail.contains(&replica::world_model::show(node)));
    }
    pass(&y.w, Duration::from_secs(25));
    let unchanged = body_at(&y.w, outsider);
    assert_eq!(p, unchanged);
    assert_eq!(put_answer(&y, crew, stock).1.reason, got.reason);
    unseated(&y, site, stock, slot);
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
    y.walk(&[(6, (-1_800, -4_000))], "leave the crossing");
    let put = BTreeMap::from([(1, site.to_value()), (2, Value::Uint(slot))]);
    y.ok(0, "part:put", crew, put, "retry with the same held beam");
    assert_eq!(where_is(&y.w, stock).0, Some(site));
}

#[test]
fn a_blocked_return_waits_with_both_carriers_then_recovers_held() {
    blocked_return("fit-block-back", Departure::Stay, false);
}

/// #9545: the one in the way is a body the carriers may not see: they are told that somebody is.
#[test]
fn i9545_a_return_blocked_by_one_the_carriers_may_not_see_says_somebody() {
    blocked_return("fit-block-kept", Departure::Kept, false);
}
#[test]
fn a_straight_blocked_return_keeps_its_public_deadline_current() {
    blocked_return("fit-block-straight", Departure::Stay, true);
}

/// #9397: a supported direct release after a minute without a clear step.
#[test]
fn a_return_blocked_for_a_minute_is_given_up_and_the_part_set_down_by_name() {
    blocked_return("fit-block-long", Departure::Long, false);
}

#[test]
fn a_blocked_return_keeps_an_ordinary_leave_until_the_load_is_safe() {
    blocked_return("fit-block-leave", Departure::Leave, false);
}

#[test]
fn a_blocked_return_defers_a_disconnected_carriers_departure() {
    blocked_return("fit-block-gone", Departure::Gone, false);
}

/// The blocker asks to walk into the middle while the held return is waiting
/// for that very body to clear. A refused return must still occupy space.
#[test]
fn an_outsider_cannot_walk_into_the_paused_fit_return() {
    blocked_return("fit-block-cross", Departure::Probe, false);
}

// The carry slot is relative to its moving crew, with no furniture
// slot point. Compose that pose until the part returns to the ground.
fn beam_at(t: &replica::tree::Tree, stock: Id, ground: Id) -> sim::ground::scene::Xform {
    let part = t.node(t.handle(stock).unwrap()).unwrap();
    let slot = part.place().unwrap();
    let parent = t.handle(part.parent().unwrap()).unwrap();
    let frame = sim::ground::scene::xform_to(t, parent, t.handle(ground).unwrap()).unwrap();
    sim::ground::scene::Xform {
        pos: frame.point(slot.position).unwrap(),
        rot: frame.rot.then(slot.orientation).unwrap(),
    }
}

fn probe_paused_beam(y: &mut Yard, crew: Id, original: &sim::activity::carry::grips::Holds) {
    use sim::activity::carry::{Load, grips};

    let entry = json::parse(include_str!(
        "../../../../../content/kinds/construction/deck_beam.json"
    ))
    .unwrap();
    let load = Load::of(&entry).unwrap();
    let radius = sim::ground::HUMAN_RADIUS * 1000;
    let outsider = body_of(&y.w, y.hands[6].soul);
    let from = body_at(&y.w, outsider);
    let stock = original.load;
    let ground = y.w.ground;
    let sample = |t: &replica::tree::Tree| beam_at(t, stock, ground);
    let (mut view, _) = served_copy(&y.w);
    let cursor = logged_all(&y.w).len();
    let pose = sample(view.tree());
    let [w, x, qy, z] = pose.rot.parts();
    assert_eq!((x, z), (0, 0), "the paused beam is level");
    let inverse = Quat::new(w, -x, -qy, -z)
        .or_else(|_| Quat::new(-w, x, qy, z))
        .unwrap();
    let local = |feet: Vec3| {
        inverse
            .rotate(feet.minus(pose.pos).unwrap())
            .unwrap()
            .minus(load.middle)
            .unwrap()
    };
    let start = local(from);
    let side = start.x.signum();
    let room = |feet| {
        let p = local(feet);
        assert!(
            p.z.abs() + radius < load.half.z,
            "the probe must remain beside the beam's middle: {p:?}"
        );
        assert!(
            -p.y - load.half.y > 0
                && -p.y + load.half.y < replica::kinds::sizes::Build::STANDARD.height_mm * 1000,
            "the beam must overlap the upright walker's height: {p:?}"
        );
        side * p.x - load.half.x
    };
    assert!(room(from) >= radius, "walk starts outside the beam's cut");
    let middle = pose.point(load.middle).unwrap();
    let into_beam = v3(middle.x, from.y, middle.z);
    assert!(
        room(into_beam) < radius,
        "the requested endpoint intersects the beam"
    );
    y.hands[6].walk_to(ground, into_beam);
    let answer = socket_end(&mut y.hands[6].s);
    let end = body_at(&y.w, outsider);
    let mut minimum = room(from).min(room(end));
    for row in &logged_all(&y.w)[cursor..] {
        if !row.effects.is_empty() {
            view.apply(row).unwrap();
        }
        let held =
            worldd::engine::holds_on(view.tree(), crew).expect("the paused crew holds its load");
        assert_eq!((held.load, held.phase.as_str()), (stock, grips::RETURN));
        assert_eq!(held.holds, original.holds);
        let current = sample(view.tree());
        assert_eq!(
            (current.pos, current.rot),
            (pose.pos, pose.rot),
            "the original blocker still prevents return"
        );
        if let Some(Value::Array(poses)) = row.rest.get(&answers::BODIES) {
            for (_, pose, _) in poses
                .iter()
                .filter_map(worldd::bodies::read_row)
                .filter(|v| v.0 == outsider)
            {
                minimum = minimum.min(room(pose.position));
            }
        }
    }
    // Both ends of each straight tick must remain outside the same face,
    // so the walk cannot reach the beam between the recorded steps either.
    println!(
        "paused return outsider clearance: start={} min={minimum} end={} required={radius} µm",
        room(from),
        room(end)
    );
    assert!(
        minimum >= radius,
        "ordinary walk entered the paused beam's cut: smallest clearance {minimum} µm, radius {radius} µm, {answer:?}"
    );
    assert_eq!(
        answer.kind, 2,
        "walking to the occupied point must refuse: {answer:?}"
    );
}

#[test]
fn i9398_a_straight_return_waits_for_the_foot_below_then_recovers_held() {
    blocked_return("fit-back-reach", Departure::Held, true);
}
#[test]
fn i9397_withdrawing_the_parked_leave_keeps_both_hands_on_the_return() {
    blocked_return("fit-back-withdraw", Departure::Withdraw, false);
}
#[test]
fn i9397_restart_while_the_way_back_is_held_keeps_one_original_answer() {
    blocked_return("fit-back-restart", Departure::Restart, false);
}

enum Departure {
    Stay,
    /// #9545: as `Stay`, the one in the way kept from the carriers.
    Kept,
    Probe,
    Leave,
    Gone,
    Restart,
    Withdraw,
    Held,
    /// #9397: the blocker stays for more than a minute.
    Long,
}

fn blocked_return(tag: &str, departure: Departure, straight: bool) {
    use sim::activity::carry::grips;
    use worldd::engine::steps::pending_member_leave_answers;
    let kept = matches!(departure, Departure::Kept);
    let (mut y, crew, site, stock, slot) = prepare_put_beside(tag, false, kept);
    if straight {
        y.walk(
            &[(0, (-1_950, 850))],
            "bring the held stock within a straight fit",
        );
    }
    let soul = y.hands[5].soul;
    let body = body_of(&y.w, soul);
    let pickup = body_at(&y.w, body);
    let centre = y.at(0, 0);
    let approach = where_is(&y.w, crew).2;
    let x = (approach.x - centre.x) / 1000;
    println!(
        "RETURN approach={:?} x={x}",
        approach.minus(centre).unwrap()
    );
    let wait = if straight { 1_250 } else { 3_000 };
    y.walk(
        &[(
            6,
            if straight {
                (x - 700, 0)
            } else {
                (-4_000, -2_500)
            },
        )],
        "beside the held load",
    );
    let start = where_is(&y.w, crew).2;
    let put = BTreeMap::from([(1, site.to_value()), (2, Value::Uint(slot))]);
    y.hands[0].send("part:put", crew, put);
    pass(&y.w, Duration::from_millis(wait));
    assert!(phase(&y.w, stock, "souls:fit"));
    y.walk(&[(6, (x, 0))], "enter the now empty pickup place");
    let far = where_is(&y.w, crew).2;
    if straight {
        assert!(
            far.x > start.x && far.y < start.y && far.y > centre.y + 500_000,
            "straight track {start:?} to {far:?}"
        );
    }
    let before_cancel = logged_all(&y.w).len();
    let replay = straight.then(|| {
        let hands = [0, 5].map(|i| body_of(&y.w, y.hands[i].soul));
        (served_copy(&y.w).0, hands, hands.map(|b| body_at(&y.w, b)))
    });
    cancel_fit(&y);
    let held = |y: &Yard| worldd::engine::holds_on(served_copy(&y.w).0.tree(), crew).unwrap();
    let positions = |y: &Yard| {
        (
            where_is(&y.w, crew).2,
            [0, 5, 6].map(|i| body_at(&y.w, body_of(&y.w, y.hands[i].soul))),
        )
    };
    pass(&y.w, Duration::from_secs(10));
    let paused = positions(&y);
    println!("held return {start:?} from {far:?} waiting {paused:?}");
    assert!(start.x < paused.0.x && paused.0.x < far.x);
    assert!(paused.0.x - paused.1[2].x >= 280_000 + 25_500);
    let first = held(&y);
    let check_path = |y: &Yard| {
        let Some((mut view, hands, mut feet)) = replay else {
            return;
        };
        let mut moved = [0, 0];
        let mut returning = false;
        let mut peak = 0;
        let mut last = far;
        for row in &logged_all(&y.w)[before_cancel..] {
            if !row.effects.is_empty() {
                view.apply(row).unwrap();
            }
            if let Some(Value::Array(poses)) = row.rest.get(&answers::BODIES) {
                for (id, pose, _) in poses.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(i) = hands.iter().position(|b| *b == id) {
                        feet[i] = pose.position;
                    }
                }
            }
            let h = worldd::engine::holds_on(view.tree(), crew).unwrap();
            if h.phase != grips::RETURN {
                if returning {
                    break;
                }
                continue;
            }
            returning = true;
            let beam = beam_at(view.tree(), stock, y.w.ground);
            if beam.pos != last {
                moved[usize::from(beam.pos.x < paused.0.x)] += 1;
                last = beam.pos;
            }
            assert_eq!(h.holds, first.holds);
            for (body, foot) in hands.into_iter().zip(feet) {
                let contact = beam.point(h.of(body).unwrap().middle()).unwrap();
                let d = contact.minus(foot).unwrap();
                let r = i128::from(d.x).pow(2) + i128::from(d.z).pow(2);
                assert!(
                    r <= 700_000i128.pow(2) && d.y > -500_000 && d.y <= 2_060_000,
                    "grip {contact:?} feet {foot:?}"
                );
                peak = peak.max(r.isqrt());
            }
        }
        assert!(moved[0] > 1);
        if matches!(departure, Departure::Stay | Departure::Kept) {
            assert!(moved[1] > 1);
        }
        println!("straight return steps {moved:?}, farthest centre {peak} µm");
    };
    let began = world_tick(&y.w) * TICK_US;
    assert_eq!(first.phase, grips::RETURN);
    let pending = |y: &Yard| pending_member_leave_answers(served_copy(&y.w).0.tree());
    let check_wait = |y: &Yard| {
        let mut notes = Vec::new();
        for row in &logged_all(&y.w)[before_cancel..] {
            for e in &row.effects {
                for ev in e.events.iter().flatten().filter(|ev| {
                    ev.name.as_str() == "souls:member-waiting"
                        && ev.fields.get(&1) == Some(&crew.to_value())
                }) {
                    notes.push((e.envelope.at, ev.fields.clone()));
                }
            }
        }
        let blocker = body_of(&y.w, y.hands[6].soul);
        // The check's own reason speaks of who is there: one kept from them leaves the general one.
        let why = if kept {
            "part.way-back-held"
        } else {
            "site.occupied"
        };
        let why = Value::Bytes(why.as_bytes().to_vec());
        assert_eq!(notes[0].1[&2], why);
        assert_eq!(notes[0].1[&4], Value::Uint(1));
        // #9545: named only to a crew each of whom may see it.
        println!("K9545 {tag}: {:?}", notes[0].1);
        let somebody = Value::Text(Name::new("souls:somebody").unwrap());
        let who = if kept { somebody } else { blocker.to_value() };
        assert_eq!(notes[0].1[&5], who);
        let id = replica::world_model::show(blocker);
        for (_, f) in &notes {
            let Value::Bytes(words) = &f[&3] else {
                panic!("its words: {f:?}")
            };
            let named = String::from_utf8_lossy(words).contains(&id);
            assert!(!(kept && named), "its id is in no words: {f:?}");
            assert!(!kept || f.values().all(|v| *v != blocker.to_value()));
        }
        // Whose leave waits for it: one asked once the wait was said has it said again, by name.
        let leaves = matches!(departure, Departure::Leave | Departure::Withdraw);
        let again = leaves && !notes[0].1.contains_key(&9);
        assert_eq!(again, matches!(departure, Departure::Leave));
        let mut of = notes.iter().filter_map(|(_, f)| Some((&f[&2], f.get(&9)?)));
        if leaves {
            let leaver = Value::Array(vec![body.to_value()]);
            assert_eq!(of.next(), Some((&why, &leaver)));
            assert_eq!(of.next(), Some((&Value::Bytes(Vec::new()), &leaver)));
        }
        assert_eq!(of.next(), None);
        assert!(kept || (began..=began + 5_000_000).contains(&notes[0].0));
        assert_eq!(notes.last().unwrap().1[&2], Value::Bytes(Vec::new()));
        assert_eq!(
            notes
                .iter()
                .filter(|(_, f)| f.get(&2) == Some(&why))
                .count(),
            1 + usize::from(again)
        );
        (notes[0].0, notes.last().unwrap().0)
    };
    if matches!(departure, Departure::Long | Departure::Gone) {
        if matches!(departure, Departure::Gone) {
            disconnect(&mut y, crew, soul);
        }
        // Both carriers stay until the beam has been put safely down. The
        // blocked return expires before the world declares a carrier gone.
        let (mut view, _) = served_copy(&y.w);
        let cursor = logged_all(&y.w).len();
        pass(&y.w, Duration::from_secs(70));
        let (notice, clear) = check_wait(&y);
        assert!((50_000_000..=51_000_000).contains(&(clear - notice)));
        let rest = Vec3::new(paused.0.x, 0, paused.0.z);
        assert_eq!(where_is(&y.w, stock), (Some(y.w.ground), None, rest));
        assert_eq!(tree_members(&y.w, crew), Some(2));
        // No return walk may restart as the set-down takes over. Check
        // both carriers and the blocker from the pause through actual rest.
        let bodies = [0, 5, 6].map(|i| body_of(&y.w, y.hands[i].soul));
        assert_eq!(bodies.map(|b| body_at(&y.w, b)), paused.1);
        let beam = |t: &replica::tree::Tree| beam_at(t, stock, y.w.ground);
        let start = beam(view.tree());
        let mut last = start.pos;
        for row in &logged_all(&y.w)[cursor..] {
            if !row.effects.is_empty() {
                view.apply(row).unwrap();
                let step = beam(view.tree());
                let actual = worldd::engine::holds_on(view.tree(), crew).unwrap();
                assert_eq!(actual.holds, first.holds);
                for (i, b) in bodies[..2].iter().enumerate() {
                    let contact = step.point(actual.of(*b).unwrap().middle()).unwrap();
                    let d = contact.minus(paused.1[i]).unwrap();
                    assert!(
                        i128::from(d.x).pow(2) + i128::from(d.z).pow(2) <= 700_000i128.pow(2),
                        "contact {contact:?} out of reach at {:?}",
                        paused.1[i]
                    );
                }
                assert_eq!(
                    (step.pos.x, step.pos.z, step.rot),
                    (rest.x, rest.z, start.rot)
                );
                assert!(
                    (0..=50_001).contains(&(last.y - step.pos.y)),
                    "lowered from {last:?} to {:?}",
                    step.pos
                );
                last = step.pos;
            }
            if let Some(Value::Array(poses)) = row.rest.get(&answers::BODIES) {
                for (id, pose, _) in poses.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(i) = bodies.iter().position(|b| *b == id) {
                        assert_eq!(
                            pose.position, paused.1[i],
                            "walk resumed as the beam came down"
                        );
                    }
                }
            }
        }
        assert_eq!(last, rest);
        let tree = view.tree();
        let node = tree.node(tree.handle(stock).unwrap()).unwrap();
        let at = node.place().unwrap();
        let boxes = replica::kinds::solid::now(node.fields(), at.position, at.orientation).unwrap();
        assert!(boxes.iter().any(|b| b.y0 == 0 && b.y1 > 0));
        for b in boxes {
            for f in paused.1 {
                assert!(
                    !sim::ground::scene::within(
                        &b.ring,
                        [f.x, f.z],
                        sim::ground::HUMAN_RADIUS * 1000 - 1
                    ),
                    "beam on a body at {f:?}"
                );
            }
        }
        assert!(pending(&y).is_empty());
        assert!(
            logged(&y.w)
                .iter()
                .flat_map(|p| &p.effects)
                .flat_map(|e| e.events.iter().flatten())
                .any(|ev| ev.name.as_str() == "souls:carry-set-down"
                    && ev.fields.get(&1) == Some(&crew.to_value())
                    && ev.fields.get(&2) == Some(&stock.to_value())
                    && ev.fields.get(&3)
                        == Some(&Value::Text(Name::new("souls:way-back-held").unwrap())))
        );
        if matches!(departure, Departure::Gone) {
            // Keep the obstruction in place across the disconnect deadline,
            // then walk it away and give stale work a chance to resume.
            pass(
                &y.w,
                Duration::from_micros((worldd::away::GONE_AFTER - 70_000_000) as u64),
            );
            assert_eq!(tree_members(&y.w, crew), Some(1));
            y.walk(
                &[(6, (-5_500, 0))],
                "clear the original stock after departure",
            );
            pass(&y.w, Duration::from_secs(5));
            assert_eq!(where_is(&y.w, stock), (Some(y.w.ground), None, rest));
            check_left(&y, crew, stock, body, paused.1[1]);
            let mut gone = 0;
            for e in logged_all(&y.w).iter().flat_map(|p| &p.effects) {
                for ev in e.events.iter().flatten().filter(|ev| {
                    ev.name.as_str() == replica::activity::MEMBER_GONE
                        && ev.fields[&1] == crew.to_value()
                }) {
                    assert_eq!(e.envelope.actor, Actor::World);
                    assert_eq!(ev.fields[&2], body.to_value());
                    assert_eq!(ev.fields[&3], soul.to_value());
                    let Value::Uint(since) = ev.fields[&4] else {
                        panic!("away since")
                    };
                    let elapsed = e.envelope.at - since as i64;
                    println!("disconnected carrier out after {elapsed} us, beam at {rest:?}");
                    assert!(
                        (worldd::away::GONE_AFTER..=worldd::away::GONE_AFTER + TICK_US)
                            .contains(&elapsed)
                    );
                    gone += 1;
                }
            }
            assert_eq!(gone, 1);
        } else {
            y.ok(
                5,
                "activity:leave",
                crew,
                BTreeMap::new(),
                "a carrier leaves",
            );
        }
        assert_eq!(put_answer(&y, crew, stock).1.reason, answers::STOPPED);
        unseated(&y, site, stock, slot);
        return;
    }
    if matches!(departure, Departure::Withdraw) {
        y.hands[5].send("activity:leave", crew, BTreeMap::new());
        pass(&y.w, Duration::from_secs(5));
        let parked = pending(&y);
        assert_eq!(parked.len(), 1);
        let req = parked[0].intent;
        cancel_pending(&y, 5);
        assert_eq!(
            answer_once(&logged_all(&y.w), &y.hands[5], req).reason,
            answers::STOPPED
        );
        assert!(pending(&y).is_empty());
    }
    let mut stays = Duration::from_secs(if kept { 8 } else { 35 });
    if matches!(departure, Departure::Leave) {
        // The wait is said within five seconds: this one asks after that.
        pass(&y.w, Duration::from_secs(6));
        stays -= Duration::from_secs(6);
        y.hands[5].send("activity:leave", crew, BTreeMap::new());
    }
    pass(&y.w, stays);
    assert_eq!(positions(&y), paused);
    assert_eq!(tree_members(&y.w, crew), Some(2));
    let said = held(&y);
    assert_eq!(said.phase, grips::RETURN);
    assert!(said.of(body).is_some());
    let request = if matches!(departure, Departure::Leave) {
        let waiting = pending(&y);
        assert_eq!(waiting.len(), 1);
        let old = &waiting[0];
        assert_eq!(old.body, body);
        assert_eq!(old.request.actor, Actor::Soul(soul));
        assert_eq!(old.request.sequence, y.hands[5].sequence);
        assert_eq!(old.request.target, Some(Target::Node(crew)));
        Some(old.intent)
    } else {
        None
    };
    let now = world_tick(&y.w) * TICK_US;
    println!(
        "RETURN now={now} deadline={:?} first={:?}",
        said.until, first.until
    );
    assert!(said.until.is_some_and(|t| t > now) && said.until > first.until);
    // The one kept from them needed a restart: that world runs on the machine's clock, not the one read here.
    if !kept {
        assert_eq!(said.until.map(|t| t - now), first.until.map(|t| t - began));
    }
    assert_eq!(said.since, first.since);
    assert_eq!(said.holds, first.holds);
    if matches!(departure, Departure::Restart) {
        let tick = world_tick(&y.w);
        y._s.child.kill().unwrap();
        y._s.child.wait().unwrap();
        y._s = super::super::member_part::restart_on_time(&y.w, tick);
        y._s.line("listening ", 120);
        let start = Instant::now();
        while where_is(&y.w, stock).0 != Some(y.w.ground) {
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "restart did not recover"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(
            where_is(&y.w, stock).2,
            Vec3::new(paused.0.x, 0, paused.0.z)
        );
        assert_eq!(tree_members(&y.w, crew), Some(2));
        assert_eq!(put_answer(&y, crew, stock).1.reason, answers::STOPPED);
        unseated(&y, site, stock, slot);
        return;
    }
    if matches!(departure, Departure::Held) {
        pass(&y.w, Duration::from_secs(40));
        assert_eq!(positions(&y), paused);
        assert_eq!(held(&y).holds, first.holds);
        assert_eq!(held(&y).phase, grips::RETURN);
        assert!(
            reason(&y.w, "part.way-back-held")
                .is_some_and(|(a, w)| a == crew && w.contains("below"))
        );
        assert!(!phase(&y.w, stock, "souls:set-down"));
    }
    if matches!(departure, Departure::Probe) {
        let carriers = [0, 5].map(|i| body_of(&y.w, y.hands[i].soul));
        assert_eq!(first.load, stock);
        assert_eq!(first.holds.len(), 2);
        assert!(carriers.iter().all(|&id| first.of(id).is_some()));
        probe_paused_beam(&mut y, crew, &first);
        let after = positions(&y);
        assert_eq!(after.0, paused.0);
        assert_eq!(
            after.1[..2],
            paused.1[..2],
            "the same carriers stay with the paused beam"
        );
        let after = held(&y);
        assert_eq!(after.load, stock);
        assert_eq!(after.phase, grips::RETURN);
        assert_eq!(
            after.holds, first.holds,
            "both original grips remain throughout the pause"
        );
        unseated(&y, site, stock, slot);
    }
    y.walk(&[(6, (-5_500, 0))], "move away from the original stock");
    pass(&y.w, Duration::from_secs(5));
    check_wait(&y);
    check_path(&y);
    if matches!(
        departure,
        Departure::Stay
            | Departure::Kept
            | Departure::Probe
            | Departure::Withdraw
            | Departure::Held
    ) {
        assert_eq!(held(&y).phase, grips::CARRY);
        assert_eq!(where_is(&y.w, stock).0, Some(crew));
        if matches!(departure, Departure::Probe) {
            let recovered = held(&y);
            let grips = |h: &grips::Holds| {
                h.holds
                    .iter()
                    .map(|g| (g.body, g.grip.clone()))
                    .collect::<Vec<_>>()
            };
            assert_eq!(recovered.load, stock);
            assert_eq!(grips(&recovered), grips(&first));
            assert_eq!(
                where_is(&y.w, crew).2,
                start,
                "resume the same return to its origin"
            );
        }
    } else {
        check_left(&y, crew, stock, body, pickup);
        let id = request.expect("the ordinary leave was kept");
        let left = socket_end(&mut y.hands[5].s);
        assert_eq!(left.kind, 1, "{left:?}");
        assert_eq!(
            answer_once(&logged_all(&y.w), &y.hands[5], id).kind,
            left.kind
        );
    }
    assert_eq!(put_answer(&y, crew, stock).1.reason, answers::STOPPED);
    unseated(&y, site, stock, slot);
}

fn check_left(y: &Yard, crew: Id, stock: Id, body: Id, stopped: Vec3) {
    assert_eq!(tree_members(&y.w, crew), Some(1));
    assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground));
    assert_eq!(body_at(&y.w, body), stopped);
    assert!(
        worldd::engine::steps::pending_member_leave_answers(served_copy(&y.w).0.tree()).is_empty()
    );
    let rows = logged_all(&y.w);
    let left: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.effects.iter().any(|e| {
                e.envelope.node == crew
                    && e.events
                        .iter()
                        .flatten()
                        .any(|v| v.name.as_str() == "souls:activity-left")
            })
        })
        .map(|(i, _)| i)
        .collect();
    assert_eq!(left.len(), 1, "one recorded leave");
    let left = left[0];
    // The carrier stayed until the beam was safe. No stale track can move it afterwards.
    assert_eq!(last_row_in(&rows[..=left], body).unwrap().0, stopped);
    for p in &rows[left + 1..] {
        let Some(Value::Array(poses)) = p.rest.get(&answers::BODIES) else {
            continue;
        };
        for (_, pose, _) in poses
            .iter()
            .filter_map(worldd::bodies::read_row)
            .filter(|v| v.0 == body)
        {
            assert_eq!(pose.position, stopped);
        }
    }
}

fn disconnect(y: &mut Yard, crew: Id, soul: Id) {
    // The gateway's complete presence update leaves only the second carrier away.
    let clients = y
        .hands
        .iter()
        .map(|h| {
            let scope = replica::encode::to_hex(&h.soul.scope().0);
            (format!("soul-{scope}-{}", h.soul.counter()), h.soul != soul)
        })
        .collect::<Vec<_>>();
    let word = worldd::away::frame(&clients, true);
    let gateway = &mut y.hands[6].s;
    gateway
        .write_all(&u32::try_from(word.len()).unwrap().to_be_bytes())
        .unwrap();
    gateway.write_all(&word).unwrap();
    // A nonmember cannot park a leave. This request on the same connection also
    // ensures the test clock has received the presence word before the long run.
    let denied = y.hands[6].act("activity:leave", crew, BTreeMap::new());
    assert_eq!(denied.kind, 2, "{denied:?}");
    assert!(
        worldd::engine::steps::pending_member_leave_answers(served_copy(&y.w).0.tree()).is_empty()
    );
}

/// #9186: a put whose deadline passes while the world still looks for a place to set the part in from says so, and the
/// same put sent again has the search's answer.
#[test]
fn explicit_put_whose_search_outlasts_its_deadline_says_the_world_is_still_looking() {
    let (mut y, crew, site, stock, slot) = prepare_put("put-looking", false);
    // Beyond a standing frame, the beam in hand: the straight way to every place by the seat crosses it.
    for x in [-4_000, -500] {
        y.walk(
            &[(0, (x - 450, 5_850)), (5, (x + 450, 4_150))],
            "round to the frame's far side",
        );
    }
    let expiry = (world_tick(&y.w) + 3) * TICK_US;
    put_until(&mut y.hands[0], crew, (site, slot), expiry);
    pass(&y.w, Duration::from_secs(1));
    let late = socket_end(&mut y.hands[0].s);
    assert_eq!(
        (late.kind, late.reason.as_str(), late.detail.as_str()),
        (2, answers::TIMED_OUT, answers::STILL_LOOKING),
        "{late:?}"
    );
    let put = BTreeMap::from([(1, site.to_value()), (2, Value::Uint(slot))]);
    y.hands[0].send("part:put", crew, put);
    pass(&y.w, Duration::from_secs(5));
    let got = socket_end(&mut y.hands[0].s);
    println!("the same put again: {got:?}");
    assert_eq!((got.kind, got.reason.as_str()), (2, "part.out-of-reach"));
    unseated(&y, site, stock, slot);
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
}
